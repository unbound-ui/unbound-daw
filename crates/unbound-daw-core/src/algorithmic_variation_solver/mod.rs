pub mod bjorklund;
pub mod clip_baker;
pub mod harmony_humanizer;
pub mod lsystem_engine;
pub mod markov_walker;
pub mod variation_mutator;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::tempo_map::TempoMap;
use crate::timebase::{BarBeatTick, Tick, TickDuration};

pub const MAX_POLYRHYTHM_LANES: usize = 8;
pub const MAX_EUCLIDEAN_STEPS: usize = 64;
pub const MAX_MARKOV_STATES: usize = 16;
pub const MAX_LSYSTEM_RULES: usize = 16;
pub const MAX_LSYSTEM_DEPTH: usize = 6;
pub const MAX_LSYSTEM_EXPANDED_SYMBOLS: usize = 2048;
pub const MAX_MICRO_TIMING_MS: f64 = 35.0;
pub const MIN_TEMPERATURE: f64 = 0.05;
pub const MAX_TEMPERATURE: f64 = 4.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SolverError {
    #[error("invalid euclidean steps: {steps}")]
    InvalidSteps { steps: usize },
    #[error("invalid euclidean pulses {pulses} for steps {steps}")]
    InvalidPulses { pulses: usize, steps: usize },
    #[error("invalid polymeter ratio: {numerator}/{denominator}")]
    InvalidPolymeterRatio { numerator: u8, denominator: u8 },
    #[error("invalid pitch range: {min_pitch}..={max_pitch}")]
    InvalidPitchRange { min_pitch: u8, max_pitch: u8 },
    #[error("invalid markov temperature: {value}")]
    InvalidTemperature { value: f64 },
    #[error("invalid bar range: {start_bar}..={end_bar}")]
    InvalidBarRange { start_bar: u32, end_bar: u32 },
    #[error("too many lanes: {count} (max {max})")]
    TooManyLanes { count: usize, max: usize },
    #[error("too many l-system rules: {count} (max {max})")]
    InvalidRuleCount { count: usize, max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolymeterRatio {
    pub numerator: u8,
    pub denominator: u8,
}

impl PolymeterRatio {
    pub const fn new(numerator: u8, denominator: u8) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub fn validate(self) -> Result<(), SolverError> {
        if self.numerator == 0
            || self.numerator > 32
            || self.denominator == 0
            || self.denominator > 32
        {
            return Err(SolverError::InvalidPolymeterRatio {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn normalized(self) -> Self {
        if self.numerator == 0 || self.denominator == 0 {
            return Self {
                numerator: 1,
                denominator: 1,
            };
        }
        let g = bjorklund::gcd_u64(u64::from(self.numerator), u64::from(self.denominator));
        Self {
            numerator: (u64::from(self.numerator) / g) as u8,
            denominator: (u64::from(self.denominator) / g) as u8,
        }
    }
}

impl Default for PolymeterRatio {
    fn default() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EuclideanRingInput {
    pub steps: usize,
    pub pulses: usize,
    pub rotation: usize,
    pub ratio: PolymeterRatio,
    pub accent_mask: BTreeSet<usize>,
    pub probability_overrides: BTreeMap<usize, f32>,
    pub ratchets: BTreeMap<usize, u8>,
}

impl EuclideanRingInput {
    pub fn simple(steps: usize, pulses: usize, rotation: usize) -> Self {
        Self {
            steps,
            pulses,
            rotation,
            ratio: PolymeterRatio::default(),
            accent_mask: BTreeSet::new(),
            probability_overrides: BTreeMap::new(),
            ratchets: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkovOrder {
    First,
    Second,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkovChainInput {
    pub order: MarkovOrder,
    pub state_values: Vec<i8>,
    pub transition_matrix: BTreeMap<Vec<usize>, Vec<f64>>,
    pub temperature: f64,
    pub locked_states: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LSystemRuleInput {
    pub predecessor: char,
    pub successor: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LSystemInput {
    pub axiom: String,
    pub rules: Vec<LSystemRuleInput>,
    pub depth: usize,
    pub base_pitch: u8,
    pub step_semitones: i8,
    pub base_duration_ticks: u64,
    pub base_velocity: u8,
    pub accent_boost: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScaleConstraintInput {
    pub root_pitch_class: u8,
    pub intervals: BTreeSet<u8>,
    pub chord_tones: BTreeSet<u8>,
    pub chord_tone_weight: f32,
    pub enabled: bool,
}

impl Default for ScaleConstraintInput {
    fn default() -> Self {
        Self {
            root_pitch_class: 0,
            intervals: [0, 2, 4, 5, 7, 9, 11].into_iter().collect(),
            chord_tones: [0, 4, 7].into_iter().collect(),
            chord_tone_weight: 0.5,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordSlotInput {
    pub bar_offset: u32,
    pub root_pitch_class: u8,
    pub intervals: BTreeSet<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SeedFreezeMask {
    pub freeze_rhythm: bool,
    pub freeze_pitch: bool,
    pub freeze_velocity: bool,
    pub freeze_probability: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum VariationSlotId {
    #[default]
    A,
    B,
    C,
    D,
}

impl VariationSlotId {
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
            Self::D => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct EvolutionInput {
    pub mutation_amount: f32,
    pub evolution_cycle_bars: u32,
    pub drift_strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct HumanizeInput {
    pub swing_amount: f32,
    pub micro_timing_ms: f64,
    pub velocity_jitter: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolverLaneInput {
    pub lane_index: u8,
    pub name: String,
    pub muted: bool,
    pub solo: bool,
    pub euclidean: EuclideanRingInput,
    pub markov: Option<MarkovChainInput>,
    pub lsystem: Option<LSystemInput>,
    pub base_pitch: u8,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub base_velocity: u8,
    pub default_gate_ticks: u64,
    pub base_probability: f32,
    pub scale: ScaleConstraintInput,
    pub freeze: SeedFreezeMask,
    pub evolution: EvolutionInput,
    pub humanize: HumanizeInput,
    pub variation_slot: VariationSlotId,
}

impl SolverLaneInput {
    pub fn simple(lane_index: u8, steps: usize, pulses: usize, base_pitch: u8) -> Self {
        Self {
            lane_index,
            name: format!("lane-{lane_index}"),
            muted: false,
            solo: false,
            euclidean: EuclideanRingInput::simple(steps, pulses, 0),
            markov: None,
            lsystem: None,
            base_pitch: base_pitch.min(127),
            min_pitch: 24,
            max_pitch: 96,
            base_velocity: 100,
            default_gate_ticks: 240,
            base_probability: 1.0,
            scale: ScaleConstraintInput::default(),
            freeze: SeedFreezeMask::default(),
            evolution: EvolutionInput::default(),
            humanize: HumanizeInput::default(),
            variation_slot: VariationSlotId::A,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolverStudioInput {
    pub lanes: Vec<SolverLaneInput>,
    pub global_scale: ScaleConstraintInput,
    pub chord_progression: Vec<ChordSlotInput>,
    pub default_sample_rate: u32,
}

impl SolverStudioInput {
    pub fn new(lanes: Vec<SolverLaneInput>) -> Self {
        Self {
            lanes,
            global_scale: ScaleConstraintInput::default(),
            chord_progression: Vec::new(),
            default_sample_rate: 48_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedNoteEvent {
    pub lane_index: u8,
    pub bar_index: u32,
    pub step_index: usize,
    pub tick: Tick,
    pub duration_ticks: TickDuration,
    pub pitch: u8,
    pub velocity: u8,
    pub ratchet_index: u8,
    pub ratchet_count: u8,
    pub probability_hit: bool,
    pub micro_offset_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedLanePattern {
    pub lane_index: u8,
    pub steps: usize,
    pub pulses: Vec<bool>,
    pub accents: Vec<bool>,
    pub events: Vec<SolvedNoteEvent>,
    pub seed_used: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AlgorithmicPatternSolver;

impl AlgorithmicPatternSolver {
    pub fn solve_bar(
        input: &SolverStudioInput,
        master_seed: u64,
        bar_index: u32,
        tempo_map: &TempoMap,
    ) -> Result<Vec<SolvedLanePattern>, SolverError> {
        if input.lanes.len() > MAX_POLYRHYTHM_LANES {
            return Err(SolverError::TooManyLanes {
                count: input.lanes.len(),
                max: MAX_POLYRHYTHM_LANES,
            });
        }

        let any_solo = input.lanes.iter().any(|l| l.solo);
        let bar_start = tempo_map
            .bar_beat_tick_to_tick(BarBeatTick {
                bar: u64::from(bar_index).saturating_add(1),
                beat: 1,
                tick: 0,
            })
            .unwrap_or(Tick::new(0));
        let bar_ts = tempo_map.time_signature_at(bar_start);
        let bar_ticks = bar_ts.ticks_per_bar();
        let bpm = tempo_map.bpm_at(bar_start);
        let chord = input
            .chord_progression
            .iter()
            .find(|c| c.bar_offset == bar_index);

        let mut results = Vec::with_capacity(input.lanes.len());
        for lane in &input.lanes {
            if lane.min_pitch > lane.max_pitch || lane.max_pitch > 127 {
                return Err(SolverError::InvalidPitchRange {
                    min_pitch: lane.min_pitch,
                    max_pitch: lane.max_pitch,
                });
            }
            lane.euclidean.ratio.validate()?;

            let active_lane = if any_solo {
                lane.solo && !lane.muted
            } else {
                !lane.muted
            };

            let evo_bar = variation_mutator::effective_evolution_bar(
                bar_index,
                lane.evolution.evolution_cycle_bars,
            );
            let seed_used = variation_mutator::derive_lane_seed(
                master_seed,
                lane.lane_index,
                evo_bar,
                lane.variation_slot,
            );
            let mut rng = markov_walker::SplitMix64::new(seed_used);

            let base_pulses = bjorklund::bjorklund_rotated(
                lane.euclidean.pulses,
                lane.euclidean.steps,
                lane.euclidean.rotation,
            )?;
            let mutation_amt = variation_mutator::effective_mutation_amount(
                lane.evolution.mutation_amount,
                bar_index,
                &lane.evolution,
            );
            let mutated_pulses = variation_mutator::mutate_rhythm_pattern(
                &base_pulses,
                mutation_amt,
                lane.freeze.freeze_rhythm,
                &mut rng,
            );
            let accents =
                bjorklund::compute_accent_mask(&mutated_pulses, &lane.euclidean.accent_mask);

            if !active_lane {
                results.push(SolvedLanePattern {
                    lane_index: lane.lane_index,
                    steps: lane.euclidean.steps,
                    pulses: mutated_pulses,
                    accents,
                    events: Vec::new(),
                    seed_used,
                });
                continue;
            }

            let active_scale = if lane.scale.enabled {
                &lane.scale
            } else {
                &input.global_scale
            };

            let mut events = Vec::new();
            let step_count = lane.euclidean.steps.max(1) as u64;
            let norm_ratio = lane.euclidean.ratio.normalized();
            let scaled_bar_ticks = (bar_ticks as f64)
                * (f64::from(norm_ratio.numerator) / f64::from(norm_ratio.denominator));
            let step_ticks = ((scaled_bar_ticks / (step_count as f64)).round() as u64).max(1);

            let mut walker = if let Some(ref mc) = lane.markov {
                Some(markov_walker::MarkovWalker::new(mc)?)
            } else {
                None
            };

            let ls_events = if let Some(ref ls) = lane.lsystem {
                let expanded = lsystem_engine::expand_lsystem(&ls.axiom, &ls.rules, ls.depth)?;
                lsystem_engine::interpret_lsystem(&expanded, ls, lane.min_pitch, lane.max_pitch)
            } else {
                Vec::new()
            };
            let mut ls_cursor = 0usize;

            for (step_idx, is_pulse) in mutated_pulses.iter().copied().enumerate() {
                if !is_pulse {
                    continue;
                }

                let raw_prob = lane
                    .euclidean
                    .probability_overrides
                    .get(&step_idx)
                    .copied()
                    .unwrap_or(lane.base_probability);
                let prob = variation_mutator::mutate_probability(
                    raw_prob,
                    mutation_amt,
                    lane.freeze.freeze_probability,
                    &mut rng,
                );
                let prob_hit = if prob >= 1.0 {
                    true
                } else if prob <= 0.0 {
                    false
                } else {
                    rng.next_f32_unit() < prob
                };

                let base_step_tick = bar_start
                    .get()
                    .saturating_add((step_idx as u64).saturating_mul(step_ticks));
                let micro_offset = if lane.freeze.freeze_rhythm {
                    0
                } else {
                    let swing = harmony_humanizer::swing_offset_ticks(
                        step_idx,
                        step_ticks,
                        lane.humanize.swing_amount,
                    );
                    let bipolar_ms = (rng.next_f64_unit() * 2.0 - 1.0)
                        * lane.humanize.micro_timing_ms.abs().min(MAX_MICRO_TIMING_MS);
                    swing.saturating_add(harmony_humanizer::ms_to_tick_delta(bipolar_ms, bpm))
                };
                let final_tick = if micro_offset >= 0 {
                    base_step_tick.saturating_add(micro_offset as u64)
                } else {
                    base_step_tick.saturating_sub(micro_offset.unsigned_abs())
                };

                let mut raw_pitch = i32::from(lane.base_pitch);
                let mut gate_ticks = lane.default_gate_ticks.max(1);
                let mut base_vel = lane.base_velocity.clamp(1, 127);

                if let Some(ref mut mc_walker) = walker
                    && let Some(ref mc) = lane.markov
                    && !mc.state_values.is_empty()
                {
                    let state_idx = mc_walker.sample_next(&mut rng)?;
                    if let Some(offset) = mc.state_values.get(state_idx) {
                        raw_pitch = raw_pitch.saturating_add(i32::from(*offset));
                    }
                } else if !ls_events.is_empty() {
                    let ls_ev = &ls_events[ls_cursor % ls_events.len()];
                    ls_cursor += 1;
                    raw_pitch = i32::from(ls_ev.pitch);
                    gate_ticks = ls_ev.duration_ticks.max(1);
                    base_vel = ls_ev.velocity.clamp(1, 127);
                }

                let pitch_delta = variation_mutator::mutate_pitch_offset(
                    mutation_amt,
                    lane.freeze.freeze_pitch,
                    &mut rng,
                );
                let snapped_pitch = harmony_humanizer::snap_pitch_to_harmony(
                    raw_pitch.saturating_add(pitch_delta),
                    active_scale,
                    chord,
                    lane.min_pitch,
                    lane.max_pitch,
                    &mut rng,
                );

                if accents.get(step_idx).copied().unwrap_or(false) {
                    base_vel = base_vel.saturating_add(16).min(127);
                }
                let mutated_vel = variation_mutator::mutate_velocity(
                    base_vel,
                    mutation_amt,
                    lane.freeze.freeze_velocity,
                    &mut rng,
                );
                let final_vel = harmony_humanizer::apply_velocity_jitter(
                    mutated_vel,
                    lane.humanize.velocity_jitter,
                    &mut rng,
                );

                let duration_ticks = TickDuration::new(gate_ticks)
                    .unwrap_or(TickDuration::from_non_zero(NonZeroU64::MIN));
                let base_event = SolvedNoteEvent {
                    lane_index: lane.lane_index,
                    bar_index,
                    step_index: step_idx,
                    tick: Tick::new(final_tick),
                    duration_ticks,
                    pitch: snapped_pitch,
                    velocity: final_vel,
                    ratchet_index: 0,
                    ratchet_count: 1,
                    probability_hit: prob_hit,
                    micro_offset_ticks: micro_offset,
                };

                let ratchet_count = lane
                    .euclidean
                    .ratchets
                    .get(&step_idx)
                    .copied()
                    .unwrap_or(1)
                    .clamp(1, 4);
                let expanded = harmony_humanizer::expand_ratchet(&base_event, ratchet_count);
                events.extend(expanded);
            }

            results.push(SolvedLanePattern {
                lane_index: lane.lane_index,
                steps: lane.euclidean.steps,
                pulses: mutated_pulses,
                accents,
                events,
                seed_used,
            });
        }

        Ok(results)
    }

    pub fn solve_bar_range(
        input: &SolverStudioInput,
        master_seed: u64,
        start_bar: u32,
        end_bar: u32,
        tempo_map: &TempoMap,
    ) -> Result<Vec<SolvedLanePattern>, SolverError> {
        if end_bar < start_bar {
            return Err(SolverError::InvalidBarRange { start_bar, end_bar });
        }
        let mut all = Vec::new();
        for bar in start_bar..=end_bar {
            let solved = Self::solve_bar(input, master_seed, bar, tempo_map)?;
            all.extend(solved);
        }
        Ok(all)
    }
}
