use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::algorithmic_polyrhythm_model::{
    AlgorithmicLaneSpec, AlgorithmicPolyrhythmStudioState, ChordProgressionSlot,
    LSystemGrammarSpec, MarkovMatrixSpec, MarkovOrder as ModelMarkovOrder, ModelValidationError,
    ScaleConstraintSpec, ScaleMode, VariationSlotId as ModelVariationSlotId,
};
use crate::algorithmic_variation_solver::clip_baker::{
    BakedMidiEvent, CompiledPolyrhythmTable, bake_to_midi_events, compile_pattern_table,
    fingerprint_baked_events,
};
use crate::algorithmic_variation_solver::{
    AlgorithmicPatternSolver, ChordSlotInput, EuclideanRingInput, EvolutionInput, HumanizeInput,
    LSystemInput, LSystemRuleInput, MarkovChainInput, MarkovOrder as SolverMarkovOrder,
    PolymeterRatio as SolverPolymeterRatio, ScaleConstraintInput,
    SeedFreezeMask as SolverSeedFreezeMask, SolvedLanePattern, SolverError, SolverLaneInput,
    SolverStudioInput, VariationSlotId as SolverVariationSlotId,
};
use crate::id::{ClipId, NoteId};
use crate::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, Project};
use crate::patch::NonEmptyString;
use crate::tempo_map::TempoMap;
use crate::timebase::{BarBeatTick, PPQ, Tick, TickDuration};

pub const DEFAULT_POLYRHYTHM_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PolyrhythmBridgeError {
    #[error(transparent)]
    Model(#[from] ModelValidationError),
    #[error(transparent)]
    Solver(#[from] SolverError),
    #[error("invalid bar count: {0}")]
    InvalidBarCount(u32),
    #[error("invalid clip name: {0}")]
    InvalidClipName(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyrhythmPlannedSession {
    pub solver_input: SolverStudioInput,
    pub patterns: Vec<SolvedLanePattern>,
    pub baked_events: Vec<BakedMidiEvent>,
    pub compiled_table: CompiledPolyrhythmTable,
    pub events_fingerprint: u64,
}

#[must_use]
pub fn scale_mode_intervals(mode: ScaleMode, custom: &BTreeSet<u8>) -> BTreeSet<u8> {
    match mode {
        ScaleMode::Major => [0, 2, 4, 5, 7, 9, 11].into_iter().collect(),
        ScaleMode::NaturalMinor => [0, 2, 3, 5, 7, 8, 10].into_iter().collect(),
        ScaleMode::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11].into_iter().collect(),
        ScaleMode::Dorian => [0, 2, 3, 5, 7, 9, 10].into_iter().collect(),
        ScaleMode::Phrygian => [0, 1, 3, 5, 7, 8, 10].into_iter().collect(),
        ScaleMode::Lydian => [0, 2, 4, 6, 7, 9, 11].into_iter().collect(),
        ScaleMode::Mixolydian => [0, 2, 4, 5, 7, 9, 10].into_iter().collect(),
        ScaleMode::PentatonicMajor => [0, 2, 4, 7, 9].into_iter().collect(),
        ScaleMode::PentatonicMinor => [0, 3, 5, 7, 10].into_iter().collect(),
        ScaleMode::Chromatic => (0..12).collect(),
        ScaleMode::Custom => {
            if custom.is_empty() {
                [0, 2, 4, 5, 7, 9, 11].into_iter().collect()
            } else {
                custom.iter().map(|pc| pc % 12).collect()
            }
        }
    }
}

#[must_use]
pub fn scale_constraint_to_solver(spec: &ScaleConstraintSpec) -> ScaleConstraintInput {
    let intervals = scale_mode_intervals(spec.mode, &spec.custom_pitch_classes);
    let mut chord_tones = BTreeSet::new();
    for candidate in [0_u8, 4, 3, 7, 10, 11] {
        if intervals.contains(&candidate) && chord_tones.len() < 3 {
            chord_tones.insert(candidate);
        }
    }
    if chord_tones.is_empty() {
        chord_tones.insert(0);
    }
    ScaleConstraintInput {
        root_pitch_class: spec.root_pitch_class % 12,
        intervals,
        chord_tones,
        chord_tone_weight: spec.chord_tone_weight.clamp(0.0, 1.0),
        enabled: spec.enabled,
    }
}

#[must_use]
pub fn variation_slot_to_solver(slot: ModelVariationSlotId) -> SolverVariationSlotId {
    match slot {
        ModelVariationSlotId::A => SolverVariationSlotId::A,
        ModelVariationSlotId::B => SolverVariationSlotId::B,
        ModelVariationSlotId::C => SolverVariationSlotId::C,
        ModelVariationSlotId::D => SolverVariationSlotId::D,
    }
}

fn build_markov_chain_input(
    spec: &MarkovMatrixSpec,
) -> Result<Option<MarkovChainInput>, ModelValidationError> {
    if spec.transitions.is_empty() && spec.second_order_transitions.is_empty() {
        return Ok(None);
    }
    let count = usize::from(spec.state_count);
    let mut state_values = Vec::with_capacity(count);
    for idx in 0..count {
        let centered = (idx as i32) - ((count as i32) / 2);
        state_values.push((centered * 2).clamp(-24, 24) as i8);
    }

    let mut transition_matrix: BTreeMap<Vec<usize>, Vec<f64>> = BTreeMap::new();
    let order = match spec.order {
        ModelMarkovOrder::FirstOrder => SolverMarkovOrder::First,
        ModelMarkovOrder::SecondOrder => SolverMarkovOrder::Second,
    };

    for row in 0..spec.state_count {
        let normalized = spec.normalize_row(row)?;
        let row_f64: Vec<f64> = normalized.into_iter().map(f64::from).collect();
        transition_matrix.insert(vec![usize::from(row)], row_f64);
    }

    if matches!(spec.order, ModelMarkovOrder::SecondOrder) {
        for &(prev, curr) in spec.second_order_transitions.keys() {
            let normalized = spec.normalize_second_order_row(prev, curr)?;
            let row_f64: Vec<f64> = normalized.into_iter().map(f64::from).collect();
            transition_matrix.insert(vec![usize::from(prev), usize::from(curr)], row_f64);
        }
    }

    let locked_states = spec.locked_states.iter().map(|s| usize::from(*s)).collect();

    Ok(Some(MarkovChainInput {
        order,
        state_values,
        transition_matrix,
        temperature: f64::from(spec.temperature).clamp(0.05, 4.0),
        locked_states,
    }))
}

fn build_lsystem_input(spec: &LSystemGrammarSpec, lane: &AlgorithmicLaneSpec) -> LSystemInput {
    let base_duration_ticks =
        ((f64::from(spec.turtle.base_duration_beats) * (PPQ as f64)).round() as u64).max(1);
    let accent_boost = ((lane.euclidean.accent_velocity_boost * 32.0).round() as u8).min(48);
    LSystemInput {
        axiom: spec.axiom.clone(),
        rules: spec
            .rules
            .iter()
            .map(|r| LSystemRuleInput {
                predecessor: r.predecessor,
                successor: r.successor.clone(),
                enabled: r.enabled,
            })
            .collect(),
        depth: usize::from(spec.depth),
        base_pitch: lane.base_pitch.min(127),
        step_semitones: spec.turtle.degree_step.clamp(-12, 12),
        base_duration_ticks,
        base_velocity: lane.base_velocity.clamp(1, 127),
        accent_boost,
    }
}

fn expand_chord_slots(slots: &[ChordProgressionSlot]) -> Vec<ChordSlotInput> {
    let mut expanded = Vec::new();
    for slot in slots {
        for offset in 0..slot.duration_bars {
            expanded.push(ChordSlotInput {
                bar_offset: u32::from(slot.bar_offset).saturating_add(u32::from(offset)),
                root_pitch_class: slot.root_pitch_class % 12,
                intervals: slot.chord_intervals.clone(),
            });
        }
    }
    expanded
}

pub fn build_solver_input_from_studio_state(
    state: &AlgorithmicPolyrhythmStudioState,
    sample_rate_hz: u32,
) -> Result<SolverStudioInput, ModelValidationError> {
    let clean = state.normalized()?;
    let global_scale = scale_constraint_to_solver(&clean.scale);
    let chord_progression = expand_chord_slots(&clean.chord_progression);
    let variation_slot = variation_slot_to_solver(clean.active_slot);

    let mut lanes = Vec::with_capacity(clean.lanes.len());
    for lane in &clean.lanes {
        let mut accent_mask = BTreeSet::new();
        if lane.euclidean.accent_every_n > 0 {
            let stride = usize::from(lane.euclidean.accent_every_n);
            let mut step = 0usize;
            while step < usize::from(lane.euclidean.steps) {
                accent_mask.insert(step);
                step = step.saturating_add(stride);
            }
        }
        let probability_overrides: BTreeMap<usize, f32> = lane
            .euclidean
            .step_probabilities
            .overrides
            .iter()
            .map(|(&s, &p)| (usize::from(s), p))
            .collect();
        let ratchets: BTreeMap<usize, u8> = lane
            .euclidean
            .step_ratchets
            .iter()
            .map(|(&s, r)| (usize::from(s), r.multiplier))
            .collect();

        let euclidean = EuclideanRingInput {
            steps: usize::from(lane.euclidean.steps),
            pulses: usize::from(lane.euclidean.pulses),
            rotation: usize::from(lane.euclidean.rotation),
            ratio: SolverPolymeterRatio::new(
                lane.euclidean.polymeter.numerator,
                lane.euclidean.polymeter.denominator,
            ),
            accent_mask,
            probability_overrides,
            ratchets,
        };

        let markov = build_markov_chain_input(&lane.markov)?;
        let has_active_lsystem_rule = lane.lsystem.rules.iter().any(|r| r.enabled);
        let lsystem = if has_active_lsystem_rule {
            Some(build_lsystem_input(&lane.lsystem, lane))
        } else {
            None
        };

        let velocity_jitter = ((lane.humanize.velocity_jitter * 32.0).round() as u8).min(64);

        lanes.push(SolverLaneInput {
            lane_index: lane.lane_id,
            name: lane.name.clone(),
            muted: lane.muted || !lane.enabled,
            solo: lane.solo,
            euclidean,
            markov,
            lsystem,
            base_pitch: lane.base_pitch.min(127),
            min_pitch: clean.scale.min_pitch.min(clean.scale.max_pitch),
            max_pitch: clean.scale.max_pitch.min(127),
            base_velocity: lane.base_velocity.clamp(1, 127),
            default_gate_ticks: (PPQ / 4).max(1),
            base_probability: lane.euclidean.base_probability,
            scale: global_scale.clone(),
            freeze: SolverSeedFreezeMask {
                freeze_rhythm: lane.freeze_mask.freeze_rhythm,
                freeze_pitch: lane.freeze_mask.freeze_pitch,
                freeze_velocity: lane.freeze_mask.freeze_velocity,
                freeze_probability: lane.freeze_mask.freeze_probability,
            },
            evolution: EvolutionInput {
                mutation_amount: lane.evolution.mutation_amount,
                evolution_cycle_bars: u32::from(lane.evolution.evolution_cycle_bars),
                drift_strength: lane.evolution.mutation_amount * 0.5,
            },
            humanize: HumanizeInput {
                swing_amount: lane.humanize.swing_amount,
                micro_timing_ms: f64::from(lane.humanize.micro_timing_ms),
                velocity_jitter,
            },
            variation_slot,
        });
    }

    Ok(SolverStudioInput {
        lanes,
        global_scale,
        chord_progression,
        default_sample_rate: sample_rate_hz.max(8_000),
    })
}

pub fn plan_studio_bars(
    state: &AlgorithmicPolyrhythmStudioState,
    start_bar: u32,
    end_bar: u32,
    tempo_map: &TempoMap,
) -> Result<PolyrhythmPlannedSession, PolyrhythmBridgeError> {
    let solver_input =
        build_solver_input_from_studio_state(state, DEFAULT_POLYRHYTHM_SAMPLE_RATE_HZ)?;
    let patterns = AlgorithmicPatternSolver::solve_bar_range(
        &solver_input,
        state.master_seed,
        start_bar,
        end_bar,
        tempo_map,
    )?;
    let baked_events = bake_to_midi_events(&patterns);
    let events_fingerprint = fingerprint_baked_events(&baked_events);
    let compiled_table = compile_pattern_table(&solver_input, &patterns, state.master_seed);
    Ok(PolyrhythmPlannedSession {
        solver_input,
        patterns,
        baked_events,
        compiled_table,
        events_fingerprint,
    })
}

pub fn bake_studio_to_midi_clip(
    state: &AlgorithmicPolyrhythmStudioState,
    clip_id: ClipId,
    clip_name: &str,
    start_bar: u32,
    bar_count: u32,
    tempo_map: &TempoMap,
) -> Result<MidiClip, PolyrhythmBridgeError> {
    if bar_count == 0 {
        return Err(PolyrhythmBridgeError::InvalidBarCount(0));
    }
    let end_bar = start_bar.saturating_add(bar_count - 1);
    let session = plan_studio_bars(state, start_bar, end_bar, tempo_map)?;

    let clip_start_tick = tempo_map
        .bar_beat_tick_to_tick(BarBeatTick {
            bar: u64::from(start_bar).saturating_add(1),
            beat: 1,
            tick: 0,
        })
        .unwrap_or(Tick::new(0));
    let clip_end_tick = tempo_map
        .bar_beat_tick_to_tick(BarBeatTick {
            bar: u64::from(end_bar).saturating_add(2),
            beat: 1,
            tick: 0,
        })
        .unwrap_or(Tick::new(clip_start_tick.get().saturating_add(PPQ * 4)));
    let clip_len = clip_end_tick
        .get()
        .saturating_sub(clip_start_tick.get())
        .max(1);

    let mut notes: BTreeMap<NoteId, MidiNote> = BTreeMap::new();
    let mut next_note_id = 1_u64;

    for pattern in &session.patterns {
        for ev in &pattern.events {
            if !ev.probability_hit {
                continue;
            }
            let rel_tick = ev.tick.get().saturating_sub(clip_start_tick.get());
            let Ok(pitch) = MidiPitch::new(ev.pitch.min(127)) else {
                continue;
            };
            let Ok(velocity) = MidiVelocity::new(ev.velocity.clamp(1, 127)) else {
                continue;
            };
            let note_id = NoteId::new(next_note_id);
            next_note_id = next_note_id.saturating_add(1);
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: Tick::new(rel_tick),
                    duration: ev.duration_ticks,
                    pitch,
                    velocity,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
    }

    let safe_name = if clip_name.trim().is_empty() {
        "算法复节奏烘焙片段"
    } else {
        clip_name
    };
    let name = NonEmptyString::new(safe_name)
        .map_err(|err| PolyrhythmBridgeError::InvalidClipName(err.to_string()))?;
    let duration = TickDuration::new(clip_len)
        .map_err(|_| PolyrhythmBridgeError::InvalidBarCount(bar_count))?;

    Ok(MidiClip {
        id: clip_id,
        name,
        start: clip_start_tick,
        duration,
        notes,
        extra_fields: BTreeMap::new(),
    })
}

pub fn save_and_verify_polyrhythm_project(
    project: &mut Project,
    state: &AlgorithmicPolyrhythmStudioState,
) -> Result<u64, ModelValidationError> {
    let clean = state.normalized()?;
    clean.write_to_project(project)?;
    let reloaded = AlgorithmicPolyrhythmStudioState::read_from_project(project)?;
    let expected = clean.canonical_state_fingerprint()?;
    let actual = reloaded.canonical_state_fingerprint()?;
    if expected != actual {
        return Err(ModelValidationError::SerializationError(format!(
            "digest mismatch after roundtrip: {expected:#x} != {actual:#x}"
        )));
    }
    Ok(actual)
}

pub fn load_or_default_polyrhythm_project(
    project: &Project,
) -> Result<AlgorithmicPolyrhythmStudioState, ModelValidationError> {
    AlgorithmicPolyrhythmStudioState::read_from_project(project)
}
