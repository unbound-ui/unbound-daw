use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::algorithmic_polyrhythm_model::{
    AlgorithmicPolyrhythmStudioState, LSystemRule, MarkovOrder as CoreMarkovOrder,
    PolymeterRatio as CorePolymeterRatio, RatchetSpec, ScaleMode,
    VariationSlotId as CoreVariationSlotId,
};
use unbound_daw_core::id::ClipId;
use unbound_daw_core::model::MidiClip;
use unbound_daw_core::polyrhythm_studio_bridge::{
    PolyrhythmBridgeError, PolyrhythmPlannedSession, bake_studio_to_midi_clip, plan_studio_bars,
};
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_dsp::polyrhythm_midi_gen_dsp::{
    CompiledStudioSnapshot, MAX_LANES, PolyrhythmMidiGenProcessor, PolyrhythmTelemetryFrame,
};
use unbound_daw_dsp::polyrhythm_studio_adapter::compile_dsp_snapshot_from_studio;

use crate::views::euclidean_polyrhythm_wheel_ui::{
    EuclideanLaneDto, EuclideanWheelAction, EuclideanWheelProps, MAX_WHEEL_LANES,
    PolymeterRatioDto, apply_wheel_action,
};
use crate::views::markov_lsystem_studio_ui::{
    LSystemRuleVm, MAX_MARKOV_STATES, MarkovLSystemAction, MarkovLSystemProps, MarkovOrderMode,
    SeedFreezeMaskVm, VariationSlotId as UiVariationSlotId, apply_markov_lsystem_action,
};

fn core_slot_to_u8(slot: CoreVariationSlotId) -> u8 {
    match slot {
        CoreVariationSlotId::A => 0,
        CoreVariationSlotId::B => 1,
        CoreVariationSlotId::C => 2,
        CoreVariationSlotId::D => 3,
    }
}

fn u8_to_core_slot(idx: u8) -> CoreVariationSlotId {
    match idx {
        0 => CoreVariationSlotId::A,
        1 => CoreVariationSlotId::B,
        2 => CoreVariationSlotId::C,
        _ => CoreVariationSlotId::D,
    }
}

fn core_slot_to_ui(slot: CoreVariationSlotId) -> UiVariationSlotId {
    match slot {
        CoreVariationSlotId::A => UiVariationSlotId::A,
        CoreVariationSlotId::B => UiVariationSlotId::B,
        CoreVariationSlotId::C => UiVariationSlotId::C,
        CoreVariationSlotId::D => UiVariationSlotId::D,
    }
}

fn ui_slot_to_core(slot: UiVariationSlotId) -> CoreVariationSlotId {
    match slot {
        UiVariationSlotId::A => CoreVariationSlotId::A,
        UiVariationSlotId::B => CoreVariationSlotId::B,
        UiVariationSlotId::C => CoreVariationSlotId::C,
        UiVariationSlotId::D => CoreVariationSlotId::D,
    }
}

fn pitch_to_note_label(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let note = NAMES[usize::from(pitch % 12)];
    let octave = i32::from(pitch / 12) - 1;
    format!("{note}{octave}")
}

fn scale_index_to_mode(index: usize) -> ScaleMode {
    match index % 4 {
        0 => ScaleMode::Dorian,
        1 => ScaleMode::NaturalMinor,
        2 => ScaleMode::Major,
        _ => ScaleMode::PentatonicMinor,
    }
}

fn scale_mode_to_index(mode: ScaleMode) -> usize {
    match mode {
        ScaleMode::Dorian => 0,
        ScaleMode::NaturalMinor | ScaleMode::HarmonicMinor | ScaleMode::Phrygian => 1,
        ScaleMode::Major | ScaleMode::Lydian | ScaleMode::Mixolydian => 2,
        ScaleMode::PentatonicMajor
        | ScaleMode::PentatonicMinor
        | ScaleMode::Chromatic
        | ScaleMode::Custom => 3,
    }
}

struct AtomicPolyrhythmTelemetrySlot {
    lane_current_step: [AtomicU8; MAX_LANES],
    lane_phase_bits: [AtomicU32; MAX_LANES],
    lane_hit_mask: AtomicU8,
    markov_state_index: AtomicU8,
    lsystem_cursor: AtomicU16,
    active_voice_count: AtomicU8,
    total_notes_triggered: AtomicU64,
    transport_frame: AtomicU64,
    is_playing: AtomicBool,
}

impl AtomicPolyrhythmTelemetrySlot {
    fn new() -> Self {
        Self {
            lane_current_step: core::array::from_fn(|_| AtomicU8::new(0)),
            lane_phase_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            lane_hit_mask: AtomicU8::new(0),
            markov_state_index: AtomicU8::new(0),
            lsystem_cursor: AtomicU16::new(0),
            active_voice_count: AtomicU8::new(0),
            total_notes_triggered: AtomicU64::new(0),
            transport_frame: AtomicU64::new(0),
            is_playing: AtomicBool::new(false),
        }
    }

    fn store(&self, frame: &PolyrhythmTelemetryFrame) {
        for idx in 0..MAX_LANES {
            self.lane_current_step[idx].store(frame.lane_current_step[idx], Ordering::Relaxed);
            self.lane_phase_bits[idx].store(frame.lane_phase[idx].to_bits(), Ordering::Relaxed);
        }
        self.lane_hit_mask
            .store(frame.lane_hit_mask, Ordering::Relaxed);
        self.markov_state_index
            .store(frame.markov_state_index, Ordering::Relaxed);
        self.lsystem_cursor
            .store(frame.lsystem_cursor, Ordering::Relaxed);
        self.active_voice_count
            .store(frame.active_voice_count, Ordering::Relaxed);
        self.total_notes_triggered
            .store(frame.total_notes_triggered, Ordering::Relaxed);
        self.transport_frame
            .store(frame.transport_frame, Ordering::Relaxed);
        self.is_playing.store(frame.is_playing, Ordering::Relaxed);
    }

    fn load(&self) -> PolyrhythmTelemetryFrame {
        let mut lane_current_step = [0_u8; MAX_LANES];
        let mut lane_phase = [0.0_f32; MAX_LANES];
        for idx in 0..MAX_LANES {
            lane_current_step[idx] = self.lane_current_step[idx].load(Ordering::Relaxed);
            lane_phase[idx] = f32::from_bits(self.lane_phase_bits[idx].load(Ordering::Relaxed));
        }
        PolyrhythmTelemetryFrame {
            lane_current_step,
            lane_phase,
            lane_hit_mask: self.lane_hit_mask.load(Ordering::Relaxed),
            markov_state_index: self.markov_state_index.load(Ordering::Relaxed),
            lsystem_cursor: self.lsystem_cursor.load(Ordering::Relaxed),
            active_voice_count: self.active_voice_count.load(Ordering::Relaxed),
            total_notes_triggered: self.total_notes_triggered.load(Ordering::Relaxed),
            transport_frame: self.transport_frame.load(Ordering::Relaxed),
            is_playing: self.is_playing.load(Ordering::Relaxed),
        }
    }
}

pub struct PolyrhythmLockFreeBridge {
    snapshot_generation: AtomicU64,
    applied_generation: AtomicU64,
    pending_snapshot: Mutex<Option<CompiledStudioSnapshot>>,
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicPolyrhythmTelemetrySlot; 2],
}

impl Default for PolyrhythmLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyrhythmLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            snapshot_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            pending_snapshot: Mutex::new(None),
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [
                AtomicPolyrhythmTelemetrySlot::new(),
                AtomicPolyrhythmTelemetrySlot::new(),
            ],
        }
    }

    pub fn publish_snapshot(&self, snapshot: CompiledStudioSnapshot) -> u64 {
        let next_gen = self
            .snapshot_generation
            .load(Ordering::Acquire)
            .saturating_add(1);
        let mut stamped = snapshot;
        stamped.revision = next_gen;
        if let Ok(mut guard) = self.pending_snapshot.lock() {
            *guard = Some(stamped);
        }
        self.snapshot_generation.store(next_gen, Ordering::Release);
        next_gen
    }

    pub fn publish_studio_state(
        &self,
        studio: &AlgorithmicPolyrhythmStudioState,
        tempo_map: &TempoMap,
        bpm: f64,
    ) -> Result<(u64, PolyrhythmPlannedSession), PolyrhythmBridgeError> {
        let planned = plan_studio_bars(studio, 0, 0, tempo_map)?;
        let next_rev = self
            .snapshot_generation
            .load(Ordering::Acquire)
            .saturating_add(1);
        let snapshot =
            compile_dsp_snapshot_from_studio(studio, &planned.compiled_table, bpm, next_rev);
        let generation = self.publish_snapshot(snapshot);
        Ok((generation, planned))
    }

    pub fn apply_pending_snapshot_rt(&self, processor: &mut PolyrhythmMidiGenProcessor) -> bool {
        let target_gen = self.snapshot_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        let Ok(mut guard) = self.pending_snapshot.try_lock() else {
            return false;
        };
        let Some(snapshot) = guard.take() else {
            return false;
        };
        processor.load_snapshot(snapshot);
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, frame: &PolyrhythmTelemetryFrame) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(frame);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> PolyrhythmTelemetryFrame {
        let active = self.telemetry_active_slot.load(Ordering::Acquire) & 1;
        self.telemetry_slots[usize::from(active)].load()
    }

    #[must_use]
    pub fn snapshot_generation(&self) -> u64 {
        self.snapshot_generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_generation.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyrhythmDispatchOutcome {
    pub session: PolyrhythmPlannedSession,
    pub snapshot_generation: u64,
    pub baked_clip: Option<MidiClip>,
}

pub fn sync_views_from_studio_state(
    studio: &AlgorithmicPolyrhythmStudioState,
    wheel: &mut EuclideanWheelProps,
    markov: &mut MarkovLSystemProps,
) {
    wheel.variation_slot = core_slot_to_u8(studio.active_slot);
    let lane_count = studio.lanes.len().min(MAX_WHEEL_LANES);
    if wheel.lanes.len() != lane_count {
        wheel.lanes.clear();
        for (idx, lane) in studio.lanes.iter().take(lane_count).enumerate() {
            let mut dto = EuclideanLaneDto::new_default(
                idx,
                &lane.name,
                usize::from(lane.euclidean.steps),
                usize::from(lane.euclidean.pulses),
                usize::from(lane.euclidean.rotation),
                PolymeterRatioDto::new(
                    lane.euclidean.polymeter.numerator,
                    lane.euclidean.polymeter.denominator,
                ),
                &pitch_to_note_label(lane.base_pitch),
            );
            dto.muted = lane.muted;
            dto.solo = lane.solo;
            dto.default_probability = lane.euclidean.base_probability;
            wheel.lanes.push(dto);
        }
    } else {
        for (idx, lane) in studio.lanes.iter().take(lane_count).enumerate() {
            if let Some(dto) = wheel.lanes.get_mut(idx) {
                dto.name = lane.name.clone();
                dto.steps = usize::from(lane.euclidean.steps);
                dto.pulses = usize::from(lane.euclidean.pulses);
                dto.rotation = usize::from(lane.euclidean.rotation);
                dto.ratio = PolymeterRatioDto::new(
                    lane.euclidean.polymeter.numerator,
                    lane.euclidean.polymeter.denominator,
                );
                dto.default_probability = lane.euclidean.base_probability;
                dto.muted = lane.muted;
                dto.solo = lane.solo;
                dto.pitch_label = pitch_to_note_label(lane.base_pitch);
                dto.ensure_step_buffers();
                for (&step, &prob) in &lane.euclidean.step_probabilities.overrides {
                    if let Some(slot) = dto.step_probabilities.get_mut(usize::from(step)) {
                        *slot = prob.clamp(0.0, 1.0);
                    }
                }
                if let Some(first_ratchet) = lane.euclidean.step_ratchets.values().next() {
                    dto.ratchet = first_ratchet.multiplier.clamp(1, 4);
                }
            }
        }
    }

    if !wheel.lanes.is_empty() {
        wheel.selected_lane = wheel.selected_lane.min(wheel.lanes.len() - 1);
    }

    markov.master_seed = studio.master_seed;
    markov.variation_slot = core_slot_to_ui(studio.active_slot);
    markov.harmony_snap_enabled = studio.scale.enabled;
    markov.active_scale_index = scale_mode_to_index(studio.scale.mode);

    if let Some(primary) = studio
        .lanes
        .get(wheel.selected_lane)
        .or_else(|| studio.lanes.first())
    {
        markov.markov_order = match primary.markov.order {
            CoreMarkovOrder::FirstOrder => MarkovOrderMode::FirstOrder,
            CoreMarkovOrder::SecondOrder => MarkovOrderMode::SecondOrder,
        };
        markov.temperature = primary.markov.temperature.clamp(0.05, 4.0);
        let state_count = usize::from(primary.markov.state_count).min(MAX_MARKOV_STATES);
        for (r, dst_row) in markov
            .matrix_weights
            .iter_mut()
            .enumerate()
            .take(state_count)
        {
            if let Ok(norm) = primary.markov.normalize_row(r as u8) {
                for (c, &w) in norm.iter().enumerate().take(MAX_MARKOV_STATES) {
                    dst_row[c] = w;
                }
            }
        }
        markov.lsystem_axiom = primary.lsystem.axiom.clone();
        markov.lsystem_depth = primary.lsystem.depth.clamp(1, 6);
        markov.lsystem_rules = primary
            .lsystem
            .rules
            .iter()
            .map(|r| LSystemRuleVm {
                predecessor: r.predecessor,
                successor: r.successor.clone(),
                probability: r.probability,
                enabled: r.enabled,
            })
            .collect();
        markov.freeze_mask = SeedFreezeMaskVm {
            freeze_rhythm: primary.freeze_mask.freeze_rhythm,
            freeze_pitch: primary.freeze_mask.freeze_pitch,
            freeze_velocity: primary.freeze_mask.freeze_velocity,
            freeze_probability: primary.freeze_mask.freeze_probability,
        };
        markov.mutation_rate = primary.evolution.mutation_amount.clamp(0.0, 1.0);
        markov.evolution_cycle_bars = primary.evolution.evolution_cycle_bars.clamp(1, 16) as u8;
    }
}

pub fn feed_telemetry_to_studio_views(
    frame: &PolyrhythmTelemetryFrame,
    wheel: &mut EuclideanWheelProps,
    markov: &mut MarkovLSystemProps,
) {
    wheel.playing = frame.is_playing;
    wheel.active_note_count = u16::from(frame.active_voice_count);
    for (idx, lane) in wheel.lanes.iter_mut().enumerate().take(MAX_LANES) {
        let step_count = lane.steps.max(1);
        lane.current_step = usize::from(frame.lane_current_step[idx]) % step_count;
        let phase = frame.lane_phase[idx];
        lane.normalized_phase = if phase.is_finite() {
            phase.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let hit = ((frame.lane_hit_mask >> idx) & 1) != 0;
        lane.pulse_hit_flash = if hit {
            1.0
        } else {
            (lane.pulse_hit_flash * 0.72).max(0.0)
        };
    }
    if let Some(first_phase) = frame.lane_phase.first().copied()
        && first_phase.is_finite()
    {
        wheel.master_phase = first_phase.clamp(0.0, 1.0);
    }
    let prev_to = markov.active_to_state;
    let next_state = usize::from(frame.markov_state_index) % MAX_MARKOV_STATES;
    if next_state != prev_to {
        markov.active_from_state = prev_to;
        markov.active_to_state = next_state;
    }
    if !markov.expanded_contour.is_empty() {
        markov.lsystem_cursor_index =
            usize::from(frame.lsystem_cursor) % markov.expanded_contour.len();
    }
}

pub fn dispatch_wheel_action_bridged(
    studio: &mut AlgorithmicPolyrhythmStudioState,
    wheel: &mut EuclideanWheelProps,
    markov: &mut MarkovLSystemProps,
    bridge: &PolyrhythmLockFreeBridge,
    tempo_map: &TempoMap,
    bpm: f64,
    action: EuclideanWheelAction,
) -> Result<PolyrhythmDispatchOutcome, PolyrhythmBridgeError> {
    apply_wheel_action(wheel, action.clone());
    match action {
        EuclideanWheelAction::SetSteps { lane_index, steps } => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                let s = (steps as u8).clamp(1, 64);
                lane.euclidean.steps = s;
                lane.euclidean.pulses = lane.euclidean.pulses.min(s);
                lane.euclidean.rotation %= s;
            }
        }
        EuclideanWheelAction::SetPulses { lane_index, pulses } => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                lane.euclidean.pulses = (pulses as u8).min(lane.euclidean.steps);
            }
        }
        EuclideanWheelAction::SetRotation {
            lane_index,
            rotation,
        } => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                let s = lane.euclidean.steps.max(1);
                lane.euclidean.rotation = (rotation as u8) % s;
            }
        }
        EuclideanWheelAction::SetStepProbability {
            lane_index,
            step_index,
            probability,
        } => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                let p = if probability.is_finite() {
                    probability.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                lane.euclidean
                    .step_probabilities
                    .overrides
                    .insert(step_index as u8, p);
            }
        }
        EuclideanWheelAction::CycleStepProbability {
            lane_index,
            step_index,
        } => {
            if let (Some(lane), Some(dto)) = (
                studio.lanes.get_mut(lane_index),
                wheel.lanes.get(lane_index),
            ) {
                let p = dto.step_probability(step_index);
                lane.euclidean
                    .step_probabilities
                    .overrides
                    .insert(step_index as u8, p);
            }
        }
        EuclideanWheelAction::SetPolymeterRatio {
            lane_index,
            numerator,
            denominator,
        } => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                lane.euclidean.polymeter = CorePolymeterRatio {
                    numerator: numerator.clamp(1, 32),
                    denominator: denominator.clamp(1, 32),
                };
            }
        }
        EuclideanWheelAction::SetRatchet {
            lane_index,
            ratchet,
        } => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                let mult = ratchet.clamp(1, 4);
                let step = wheel.selected_step as u8;
                if mult <= 1 {
                    lane.euclidean.step_ratchets.remove(&step);
                } else {
                    lane.euclidean.step_ratchets.insert(
                        step,
                        RatchetSpec {
                            multiplier: mult,
                            ..RatchetSpec::default()
                        },
                    );
                }
            }
        }
        EuclideanWheelAction::ToggleMute(lane_index) => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                lane.muted = !lane.muted;
            }
        }
        EuclideanWheelAction::ToggleSolo(lane_index) => {
            if let Some(lane) = studio.lanes.get_mut(lane_index) {
                lane.solo = !lane.solo;
            }
        }
        EuclideanWheelAction::SelectVariationSlot(slot) => {
            studio.active_slot = u8_to_core_slot(slot);
        }
        EuclideanWheelAction::SelectLane(_) | EuclideanWheelAction::SelectStep { .. } => {}
    }

    sync_views_from_studio_state(studio, wheel, markov);
    let (snapshot_generation, session) = bridge.publish_studio_state(studio, tempo_map, bpm)?;
    Ok(PolyrhythmDispatchOutcome {
        session,
        snapshot_generation,
        baked_clip: None,
    })
}

pub fn dispatch_markov_action_bridged(
    studio: &mut AlgorithmicPolyrhythmStudioState,
    wheel: &mut EuclideanWheelProps,
    markov: &mut MarkovLSystemProps,
    bridge: &PolyrhythmLockFreeBridge,
    tempo_map: &TempoMap,
    bpm: f64,
    action: &MarkovLSystemAction,
) -> Result<PolyrhythmDispatchOutcome, PolyrhythmBridgeError> {
    apply_markov_lsystem_action(markov, action);
    let target_lane_idx = wheel
        .selected_lane
        .min(studio.lanes.len().saturating_sub(1));

    studio.master_seed = markov.master_seed;
    studio.active_slot = ui_slot_to_core(markov.variation_slot);
    studio.scale.enabled = markov.harmony_snap_enabled;
    studio.scale.mode = scale_index_to_mode(markov.active_scale_index);

    if let Some(lane) = studio.lanes.get_mut(target_lane_idx) {
        lane.markov.order = match markov.markov_order {
            MarkovOrderMode::FirstOrder => CoreMarkovOrder::FirstOrder,
            MarkovOrderMode::SecondOrder => CoreMarkovOrder::SecondOrder,
        };
        lane.markov.temperature = markov.temperature.clamp(0.05, 4.0);
        let state_count = usize::from(lane.markov.state_count).min(MAX_MARKOV_STATES);
        for (r, src_row) in markov.matrix_weights.iter().enumerate().take(state_count) {
            let mut row_map = BTreeMap::new();
            for (c, &w) in src_row.iter().enumerate().take(state_count) {
                row_map.insert(c as u8, w);
            }
            lane.markov.transitions.insert(r as u8, row_map);
        }
        lane.lsystem.depth = markov.lsystem_depth.clamp(1, 6);
        lane.lsystem.axiom = markov.lsystem_axiom.clone();
        lane.lsystem.rules = markov
            .lsystem_rules
            .iter()
            .map(|r| LSystemRule {
                predecessor: r.predecessor,
                successor: r.successor.clone(),
                probability: r.probability.clamp(0.0, 1.0),
                enabled: r.enabled,
            })
            .collect();
        lane.freeze_mask.freeze_rhythm = markov.freeze_mask.freeze_rhythm;
        lane.freeze_mask.freeze_pitch = markov.freeze_mask.freeze_pitch;
        lane.freeze_mask.freeze_velocity = markov.freeze_mask.freeze_velocity;
        lane.freeze_mask.freeze_probability = markov.freeze_mask.freeze_probability;
        lane.evolution.mutation_amount = markov.mutation_rate.clamp(0.0, 1.0);
        lane.evolution.evolution_cycle_bars = u16::from(markov.evolution_cycle_bars.clamp(1, 16));
    }

    let baked_clip = if matches!(action, MarkovLSystemAction::BakeToMidiClip) {
        let bars = u32::from(markov.evolution_cycle_bars.max(1));
        Some(bake_studio_to_midi_clip(
            studio,
            ClipId::new(u64::from(markov.baked_clip_count.max(1))),
            "算法复节奏烘焙片段",
            0,
            bars,
            tempo_map,
        )?)
    } else {
        None
    };

    sync_views_from_studio_state(studio, wheel, markov);
    let (snapshot_generation, session) = bridge.publish_studio_state(studio, tempo_map, bpm)?;
    Ok(PolyrhythmDispatchOutcome {
        session,
        snapshot_generation,
        baked_clip,
    })
}
