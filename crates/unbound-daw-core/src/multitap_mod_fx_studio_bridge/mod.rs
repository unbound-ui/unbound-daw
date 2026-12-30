use crate::model::Project;
use crate::multitap_delay_mod_model::{
    AnalogColorMode, AnalogColorSpec, DelayInterpolationMode, DelayTapSpec, DuckingSpec,
    FeedbackMatrixSpec, FeedbackTopology, LfoWaveform, MODFX_EXTENSION_KEY, MODFX_MAX_TAPS,
    MODFX_MOD_STAGE_COUNT, MODFX_SCHEMA_VERSION, ModEffectKind, ModFxModelError, ModFxProjectState,
    ModFxStudioPatch, ModInsertionPoint, ModStageSpec, SyncNoteDivision, TapTimeMode,
    load_from_project, save_to_project,
};
use crate::multitap_rhythm_mod_planner::{
    CompiledModFxPlan, MODFX_FACTORY_PRESET_COUNT, ModFxPlannerError, PlannerAnalogColorMode,
    PlannerAnalogColorSpec, PlannerDelayInterpolationMode, PlannerDelayTapSpec, PlannerDuckingSpec,
    PlannerFeedbackMatrixSpec, PlannerFeedbackTopology, PlannerLfoWaveform, PlannerModEffectKind,
    PlannerModFxPatch, PlannerModInsertionPoint, PlannerModStageSpec, PlannerSyncNoteDivision,
    PlannerTapTimeMode, RhythmGridRequest, compile_mod_fx_plan, factory_preset_bank_24,
    generate_rhythm_taps,
};

pub const DEFAULT_MODFX_TRACK_ID: u64 = 1;
pub const DEFAULT_MODFX_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_MODFX_BPM: f64 = 120.0;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ModFxStudioCommand {
    LoadFactoryPreset {
        preset_id: String,
    },
    LoadFactoryPresetByIndex {
        index: usize,
    },
    SetActiveSlotB {
        active_slot_b: bool,
    },
    CopySlotAToB,
    SetTap {
        tap_index: u8,
        spec: DelayTapSpec,
    },
    ApplyRhythmPattern {
        request: RhythmGridRequest,
    },
    SetFeedbackMatrix {
        feedback: FeedbackMatrixSpec,
    },
    SetAnalogColor {
        color: AnalogColorSpec,
    },
    SetModStage {
        stage_index: u8,
        stage: ModStageSpec,
    },
    SetDucking {
        ducking: DuckingSpec,
    },
    SetGlobalMix {
        stereo_width: f32,
        dry_wet_mix: f32,
        output_trim_db: f32,
    },
    ReplaceActivePatch {
        patch: ModFxStudioPatch,
    },
    SetTrackPatch {
        track_id: u64,
        patch: ModFxStudioPatch,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModFxStudioUndoRecord {
    pub previous_state: ModFxProjectState,
    pub next_state: ModFxProjectState,
}

#[derive(Clone, Debug, Default)]
pub struct ModFxUndoHistory {
    undo_stack: Vec<ModFxStudioUndoRecord>,
    redo_stack: Vec<ModFxStudioUndoRecord>,
}

impl ModFxUndoHistory {
    #[must_use]
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn execute(
        &mut self,
        state: &mut ModFxProjectState,
        cmd: &ModFxStudioCommand,
    ) -> Result<(), ModFxModelError> {
        let record = apply_mod_fx_command(state, cmd)?;
        self.undo_stack.push(record);
        self.redo_stack.clear();
        Ok(())
    }

    pub fn undo(&mut self, state: &mut ModFxProjectState) -> Result<bool, ModFxModelError> {
        let Some(record) = self.undo_stack.pop() else {
            return Ok(false);
        };
        undo_mod_fx_command(state, &record)?;
        self.redo_stack.push(record);
        Ok(true)
    }

    pub fn redo(&mut self, state: &mut ModFxProjectState) -> Result<bool, ModFxModelError> {
        let Some(record) = self.redo_stack.pop() else {
            return Ok(false);
        };
        redo_mod_fx_command(state, &record)?;
        self.undo_stack.push(record);
        Ok(true)
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModFxProjectHealthReport {
    pub extension_key: &'static str,
    pub schema_version: u32,
    pub active_slot_b: bool,
    pub track_patch_count: usize,
    pub factory_preset_count: usize,
    pub checksum_fnv1a64: u64,
    pub valid: bool,
}

#[must_use]
pub const fn active_patch(state: &ModFxProjectState) -> &ModFxStudioPatch {
    if state.active_slot_b {
        &state.slot_b
    } else {
        &state.slot_a
    }
}

pub fn active_patch_mut(state: &mut ModFxProjectState) -> &mut ModFxStudioPatch {
    if state.active_slot_b {
        &mut state.slot_b
    } else {
        &mut state.slot_a
    }
}

const fn map_time_mode_to_planner(mode: TapTimeMode) -> PlannerTapTimeMode {
    match mode {
        TapTimeMode::Milliseconds => PlannerTapTimeMode::Milliseconds,
        TapTimeMode::TempoSync => PlannerTapTimeMode::TempoSync,
    }
}

const fn map_time_mode_from_planner(mode: PlannerTapTimeMode) -> TapTimeMode {
    match mode {
        PlannerTapTimeMode::Milliseconds => TapTimeMode::Milliseconds,
        PlannerTapTimeMode::TempoSync => TapTimeMode::TempoSync,
    }
}

const fn map_division_to_planner(div: SyncNoteDivision) -> PlannerSyncNoteDivision {
    match div {
        SyncNoteDivision::Whole => PlannerSyncNoteDivision::Whole,
        SyncNoteDivision::HalfDotted => PlannerSyncNoteDivision::HalfDotted,
        SyncNoteDivision::Half => PlannerSyncNoteDivision::Half,
        SyncNoteDivision::HalfTriplet => PlannerSyncNoteDivision::HalfTriplet,
        SyncNoteDivision::QuarterDotted => PlannerSyncNoteDivision::QuarterDotted,
        SyncNoteDivision::Quarter => PlannerSyncNoteDivision::Quarter,
        SyncNoteDivision::QuarterTriplet => PlannerSyncNoteDivision::QuarterTriplet,
        SyncNoteDivision::EighthDotted => PlannerSyncNoteDivision::EighthDotted,
        SyncNoteDivision::Eighth => PlannerSyncNoteDivision::Eighth,
        SyncNoteDivision::EighthTriplet => PlannerSyncNoteDivision::EighthTriplet,
        SyncNoteDivision::SixteenthDotted => PlannerSyncNoteDivision::SixteenthDotted,
        SyncNoteDivision::Sixteenth => PlannerSyncNoteDivision::Sixteenth,
        SyncNoteDivision::SixteenthTriplet => PlannerSyncNoteDivision::SixteenthTriplet,
        SyncNoteDivision::ThirtySecond => PlannerSyncNoteDivision::ThirtySecond,
    }
}

const fn map_division_from_planner(div: PlannerSyncNoteDivision) -> SyncNoteDivision {
    match div {
        PlannerSyncNoteDivision::Whole => SyncNoteDivision::Whole,
        PlannerSyncNoteDivision::HalfDotted => SyncNoteDivision::HalfDotted,
        PlannerSyncNoteDivision::Half => SyncNoteDivision::Half,
        PlannerSyncNoteDivision::HalfTriplet => SyncNoteDivision::HalfTriplet,
        PlannerSyncNoteDivision::QuarterDotted => SyncNoteDivision::QuarterDotted,
        PlannerSyncNoteDivision::Quarter => SyncNoteDivision::Quarter,
        PlannerSyncNoteDivision::QuarterTriplet => SyncNoteDivision::QuarterTriplet,
        PlannerSyncNoteDivision::EighthDotted => SyncNoteDivision::EighthDotted,
        PlannerSyncNoteDivision::Eighth => SyncNoteDivision::Eighth,
        PlannerSyncNoteDivision::EighthTriplet => SyncNoteDivision::EighthTriplet,
        PlannerSyncNoteDivision::SixteenthDotted => SyncNoteDivision::SixteenthDotted,
        PlannerSyncNoteDivision::Sixteenth => SyncNoteDivision::Sixteenth,
        PlannerSyncNoteDivision::SixteenthTriplet => SyncNoteDivision::SixteenthTriplet,
        PlannerSyncNoteDivision::ThirtySecond => SyncNoteDivision::ThirtySecond,
    }
}

const fn map_interp_to_planner(mode: DelayInterpolationMode) -> PlannerDelayInterpolationMode {
    match mode {
        DelayInterpolationMode::LagrangeCubic => PlannerDelayInterpolationMode::LagrangeCubic,
        DelayInterpolationMode::ThiranAllpass => PlannerDelayInterpolationMode::ThiranAllpass,
    }
}

const fn map_interp_from_planner(mode: PlannerDelayInterpolationMode) -> DelayInterpolationMode {
    match mode {
        PlannerDelayInterpolationMode::LagrangeCubic => DelayInterpolationMode::LagrangeCubic,
        PlannerDelayInterpolationMode::ThiranAllpass => DelayInterpolationMode::ThiranAllpass,
    }
}

const fn map_color_mode_to_planner(mode: AnalogColorMode) -> PlannerAnalogColorMode {
    match mode {
        AnalogColorMode::CleanDigital => PlannerAnalogColorMode::CleanDigital,
        AnalogColorMode::VintageBbd => PlannerAnalogColorMode::VintageBbd,
        AnalogColorMode::AnalogTape => PlannerAnalogColorMode::AnalogTape,
        AnalogColorMode::TubeDrive => PlannerAnalogColorMode::TubeDrive,
    }
}

const fn map_color_mode_from_planner(mode: PlannerAnalogColorMode) -> AnalogColorMode {
    match mode {
        PlannerAnalogColorMode::CleanDigital => AnalogColorMode::CleanDigital,
        PlannerAnalogColorMode::VintageBbd => AnalogColorMode::VintageBbd,
        PlannerAnalogColorMode::AnalogTape => AnalogColorMode::AnalogTape,
        PlannerAnalogColorMode::TubeDrive => AnalogColorMode::TubeDrive,
    }
}

const fn map_topology_to_planner(topology: FeedbackTopology) -> PlannerFeedbackTopology {
    match topology {
        FeedbackTopology::StereoDual => PlannerFeedbackTopology::StereoDual,
        FeedbackTopology::PingPong => PlannerFeedbackTopology::PingPong,
        FeedbackTopology::CrossMatrix => PlannerFeedbackTopology::CrossMatrix,
    }
}

const fn map_topology_from_planner(topology: PlannerFeedbackTopology) -> FeedbackTopology {
    match topology {
        PlannerFeedbackTopology::StereoDual => FeedbackTopology::StereoDual,
        PlannerFeedbackTopology::PingPong => FeedbackTopology::PingPong,
        PlannerFeedbackTopology::CrossMatrix => FeedbackTopology::CrossMatrix,
    }
}

const fn map_insertion_to_planner(point: ModInsertionPoint) -> PlannerModInsertionPoint {
    match point {
        ModInsertionPoint::PreDelay => PlannerModInsertionPoint::PreDelay,
        ModInsertionPoint::InFeedback => PlannerModInsertionPoint::InFeedback,
        ModInsertionPoint::PostDelay => PlannerModInsertionPoint::PostDelay,
    }
}

const fn map_insertion_from_planner(point: PlannerModInsertionPoint) -> ModInsertionPoint {
    match point {
        PlannerModInsertionPoint::PreDelay => ModInsertionPoint::PreDelay,
        PlannerModInsertionPoint::InFeedback => ModInsertionPoint::InFeedback,
        PlannerModInsertionPoint::PostDelay => ModInsertionPoint::PostDelay,
    }
}

const fn map_mod_kind_to_planner(kind: ModEffectKind) -> PlannerModEffectKind {
    match kind {
        ModEffectKind::Bypass => PlannerModEffectKind::Bypass,
        ModEffectKind::PhaserAllpass => PlannerModEffectKind::PhaserAllpass,
        ModEffectKind::BbdChorusDimension => PlannerModEffectKind::BbdChorusDimension,
        ModEffectKind::StereoFlanger => PlannerModEffectKind::StereoFlanger,
    }
}

const fn map_mod_kind_from_planner(kind: PlannerModEffectKind) -> ModEffectKind {
    match kind {
        PlannerModEffectKind::Bypass => ModEffectKind::Bypass,
        PlannerModEffectKind::PhaserAllpass => ModEffectKind::PhaserAllpass,
        PlannerModEffectKind::BbdChorusDimension => ModEffectKind::BbdChorusDimension,
        PlannerModEffectKind::StereoFlanger => ModEffectKind::StereoFlanger,
    }
}

const fn map_lfo_to_planner(wf: LfoWaveform) -> PlannerLfoWaveform {
    match wf {
        LfoWaveform::Sine => PlannerLfoWaveform::Sine,
        LfoWaveform::Triangle => PlannerLfoWaveform::Triangle,
        LfoWaveform::SineExp => PlannerLfoWaveform::SineExp,
        LfoWaveform::RandomDrift => PlannerLfoWaveform::RandomDrift,
    }
}

const fn map_lfo_from_planner(wf: PlannerLfoWaveform) -> LfoWaveform {
    match wf {
        PlannerLfoWaveform::Sine => LfoWaveform::Sine,
        PlannerLfoWaveform::Triangle => LfoWaveform::Triangle,
        PlannerLfoWaveform::SineExp => LfoWaveform::SineExp,
        PlannerLfoWaveform::RandomDrift => LfoWaveform::RandomDrift,
    }
}

#[must_use]
pub fn planner_tap_to_model(tap: &PlannerDelayTapSpec) -> DelayTapSpec {
    let mut spec = DelayTapSpec {
        tap_index: tap.tap_index,
        enabled: tap.enabled,
        time_mode: map_time_mode_from_planner(tap.time_mode),
        delay_ms: tap.delay_ms,
        sync_division: map_division_from_planner(tap.sync_division),
        groove_offset_pct: tap.groove_offset_pct,
        gain_db: tap.gain_db,
        pan: tap.pan,
        invert_polarity: tap.invert_polarity,
        feedback_send: tap.feedback_send,
        high_cut_hz: tap.high_cut_hz,
        low_cut_hz: tap.low_cut_hz,
    };
    spec.sanitize();
    spec
}

#[must_use]
pub fn model_tap_to_planner(tap: &DelayTapSpec) -> PlannerDelayTapSpec {
    PlannerDelayTapSpec {
        tap_index: tap.tap_index,
        enabled: tap.enabled,
        time_mode: map_time_mode_to_planner(tap.time_mode),
        delay_ms: tap.delay_ms,
        sync_division: map_division_to_planner(tap.sync_division),
        groove_offset_pct: tap.groove_offset_pct,
        gain_db: tap.gain_db,
        pan: tap.pan,
        invert_polarity: tap.invert_polarity,
        feedback_send: tap.feedback_send,
        high_cut_hz: tap.high_cut_hz,
        low_cut_hz: tap.low_cut_hz,
    }
}

#[must_use]
pub fn model_patch_to_planner_patch(patch: &ModFxStudioPatch) -> PlannerModFxPatch {
    let mut clean = patch.clone();
    clean.sanitize();
    let taps = std::array::from_fn(|idx| model_tap_to_planner(&clean.taps[idx]));
    let mod_stages = std::array::from_fn(|idx| {
        let s = &clean.mod_stages[idx];
        PlannerModStageSpec {
            enabled: s.enabled,
            kind: map_mod_kind_to_planner(s.kind),
            insertion: map_insertion_to_planner(s.insertion),
            lfo_waveform: map_lfo_to_planner(s.lfo_waveform),
            tempo_sync: s.tempo_sync,
            rate_hz: s.rate_hz,
            sync_division: map_division_to_planner(s.sync_division),
            depth: s.depth,
            feedback: s.feedback,
            stereo_phase_deg: s.stereo_phase_deg,
            phaser_stages: s.phaser_stages,
            chorus_voices: s.chorus_voices,
            dimension_cross_mix: s.dimension_cross_mix,
            thru_zero_flange: s.thru_zero_flange,
            mix: s.mix,
        }
    });
    PlannerModFxPatch {
        schema_version: clean.schema_version,
        patch_id: clean.patch_id,
        patch_name_zh: clean.patch_name_zh,
        category_zh: clean.category_zh,
        interp_mode: map_interp_to_planner(clean.interp_mode),
        taps,
        feedback: PlannerFeedbackMatrixSpec {
            topology: map_topology_to_planner(clean.feedback.topology),
            matrix_ll: clean.feedback.matrix_ll,
            matrix_lr: clean.feedback.matrix_lr,
            matrix_rl: clean.feedback.matrix_rl,
            matrix_rr: clean.feedback.matrix_rr,
            feedback_high_cut_hz: clean.feedback.feedback_high_cut_hz,
            feedback_low_cut_hz: clean.feedback.feedback_low_cut_hz,
            feedback_resonance_q: clean.feedback.feedback_resonance_q,
            diffusion_amount: clean.feedback.diffusion_amount,
            diffusion_size_ms: clean.feedback.diffusion_size_ms,
        },
        color: PlannerAnalogColorSpec {
            mode: map_color_mode_to_planner(clean.color.mode),
            drive_db: clean.color.drive_db,
            bbd_stages: clean.color.bbd_stages,
            tape_wow_depth: clean.color.tape_wow_depth,
            tape_flutter_depth: clean.color.tape_flutter_depth,
            tape_age_damping: clean.color.tape_age_damping,
            noise_floor_db: clean.color.noise_floor_db,
        },
        mod_stages,
        ducking: PlannerDuckingSpec {
            enabled: clean.ducking.enabled,
            use_external_sidechain: clean.ducking.use_external_sidechain,
            threshold_db: clean.ducking.threshold_db,
            ratio: clean.ducking.ratio,
            max_depth_db: clean.ducking.max_depth_db,
            attack_ms: clean.ducking.attack_ms,
            release_ms: clean.ducking.release_ms,
            sidechain_hpf_hz: clean.ducking.sidechain_hpf_hz,
        },
        stereo_width: clean.stereo_width,
        dry_wet_mix: clean.dry_wet_mix,
        output_trim_db: clean.output_trim_db,
    }
}

#[must_use]
pub fn planner_patch_to_model_patch(patch: &PlannerModFxPatch) -> ModFxStudioPatch {
    let taps = std::array::from_fn(|idx| planner_tap_to_model(&patch.taps[idx]));
    let mod_stages = std::array::from_fn(|idx| {
        let s = &patch.mod_stages[idx];
        ModStageSpec {
            enabled: s.enabled,
            kind: map_mod_kind_from_planner(s.kind),
            insertion: map_insertion_from_planner(s.insertion),
            lfo_waveform: map_lfo_from_planner(s.lfo_waveform),
            tempo_sync: s.tempo_sync,
            rate_hz: s.rate_hz,
            sync_division: map_division_from_planner(s.sync_division),
            depth: s.depth,
            feedback: s.feedback,
            stereo_phase_deg: s.stereo_phase_deg,
            phaser_stages: s.phaser_stages,
            chorus_voices: s.chorus_voices,
            dimension_cross_mix: s.dimension_cross_mix,
            thru_zero_flange: s.thru_zero_flange,
            mix: s.mix,
        }
    });
    let mut model = ModFxStudioPatch {
        schema_version: MODFX_SCHEMA_VERSION,
        patch_id: patch.patch_id.clone(),
        patch_name_zh: patch.patch_name_zh.clone(),
        category_zh: patch.category_zh.clone(),
        interp_mode: map_interp_from_planner(patch.interp_mode),
        taps,
        feedback: FeedbackMatrixSpec {
            topology: map_topology_from_planner(patch.feedback.topology),
            matrix_ll: patch.feedback.matrix_ll,
            matrix_lr: patch.feedback.matrix_lr,
            matrix_rl: patch.feedback.matrix_rl,
            matrix_rr: patch.feedback.matrix_rr,
            feedback_high_cut_hz: patch.feedback.feedback_high_cut_hz,
            feedback_low_cut_hz: patch.feedback.feedback_low_cut_hz,
            feedback_resonance_q: patch.feedback.feedback_resonance_q,
            diffusion_amount: patch.feedback.diffusion_amount,
            diffusion_size_ms: patch.feedback.diffusion_size_ms,
        },
        color: AnalogColorSpec {
            mode: map_color_mode_from_planner(patch.color.mode),
            drive_db: patch.color.drive_db,
            bbd_stages: patch.color.bbd_stages,
            tape_wow_depth: patch.color.tape_wow_depth,
            tape_flutter_depth: patch.color.tape_flutter_depth,
            tape_age_damping: patch.color.tape_age_damping,
            noise_floor_db: patch.color.noise_floor_db,
        },
        mod_stages,
        ducking: DuckingSpec {
            enabled: patch.ducking.enabled,
            use_external_sidechain: patch.ducking.use_external_sidechain,
            threshold_db: patch.ducking.threshold_db,
            ratio: patch.ducking.ratio,
            max_depth_db: -patch.ducking.max_depth_db.abs(),
            attack_ms: patch.ducking.attack_ms,
            release_ms: patch.ducking.release_ms,
            sidechain_hpf_hz: patch.ducking.sidechain_hpf_hz,
        },
        stereo_width: patch.stereo_width,
        dry_wet_mix: patch.dry_wet_mix,
        output_trim_db: patch.output_trim_db,
    };
    model.sanitize();
    model
}

#[must_use]
pub fn factory_preset_model_patches_24() -> Vec<ModFxStudioPatch> {
    factory_preset_bank_24()
        .iter()
        .map(planner_patch_to_model_patch)
        .collect()
}

#[must_use]
pub fn factory_preset_model_by_id(preset_id: &str) -> Option<ModFxStudioPatch> {
    factory_preset_bank_24()
        .iter()
        .find(|p| p.patch_id == preset_id)
        .map(planner_patch_to_model_patch)
}

#[must_use]
pub fn factory_preset_model_by_index(index: usize) -> Option<ModFxStudioPatch> {
    let bank = factory_preset_bank_24();
    bank.get(index).map(planner_patch_to_model_patch)
}

pub fn compile_model_patch_plan(
    patch: &ModFxStudioPatch,
    bpm: f64,
    sample_rate: u32,
    transport_beat_pos: f64,
) -> Result<CompiledModFxPlan, ModFxPlannerError> {
    let planner_patch = model_patch_to_planner_patch(patch);
    compile_mod_fx_plan(&planner_patch, bpm, sample_rate, transport_beat_pos)
}

pub fn apply_mod_fx_command(
    state: &mut ModFxProjectState,
    cmd: &ModFxStudioCommand,
) -> Result<ModFxStudioUndoRecord, ModFxModelError> {
    let mut previous_state = state.clone();
    previous_state.sanitize();

    let mut next_state = previous_state.clone();
    match cmd {
        ModFxStudioCommand::LoadFactoryPreset { preset_id } => {
            let Some(preset) = factory_preset_model_by_id(preset_id) else {
                return Err(ModFxModelError::InvalidJson(format!(
                    "unknown_factory_preset:{preset_id}"
                )));
            };
            *active_patch_mut(&mut next_state) = preset;
        }
        ModFxStudioCommand::LoadFactoryPresetByIndex { index } => {
            let Some(preset) = factory_preset_model_by_index(*index) else {
                return Err(ModFxModelError::InvalidGlobalParam {
                    field: "preset_index",
                });
            };
            *active_patch_mut(&mut next_state) = preset;
        }
        ModFxStudioCommand::SetActiveSlotB { active_slot_b } => {
            next_state.active_slot_b = *active_slot_b;
        }
        ModFxStudioCommand::CopySlotAToB => {
            next_state.slot_b = next_state.slot_a.clone();
        }
        ModFxStudioCommand::SetTap { tap_index, spec } => {
            let idx = usize::from(*tap_index);
            if idx >= MODFX_MAX_TAPS {
                return Err(ModFxModelError::InvalidTapRange {
                    tap_index: idx,
                    field: "tap_index",
                });
            }
            let mut clean_tap = *spec;
            clean_tap.tap_index = *tap_index;
            clean_tap.sanitize();
            active_patch_mut(&mut next_state).taps[idx] = clean_tap;
        }
        ModFxStudioCommand::ApplyRhythmPattern { request } => {
            let planned_taps = generate_rhythm_taps(request)
                .map_err(|err| ModFxModelError::InvalidJson(err.to_string()))?;
            let patch = active_patch_mut(&mut next_state);
            for (idx, planned) in planned_taps.iter().enumerate() {
                patch.taps[idx] = planner_tap_to_model(planned);
            }
        }
        ModFxStudioCommand::SetFeedbackMatrix { feedback } => {
            let mut clean = *feedback;
            clean.sanitize();
            active_patch_mut(&mut next_state).feedback = clean;
        }
        ModFxStudioCommand::SetAnalogColor { color } => {
            let mut clean = *color;
            clean.sanitize();
            active_patch_mut(&mut next_state).color = clean;
        }
        ModFxStudioCommand::SetModStage { stage_index, stage } => {
            let idx = usize::from(*stage_index);
            if idx >= MODFX_MOD_STAGE_COUNT {
                return Err(ModFxModelError::InvalidModStageParam {
                    stage: idx,
                    field: "stage_index",
                });
            }
            let mut clean = *stage;
            clean.sanitize();
            active_patch_mut(&mut next_state).mod_stages[idx] = clean;
        }
        ModFxStudioCommand::SetDucking { ducking } => {
            let mut clean = *ducking;
            clean.sanitize();
            active_patch_mut(&mut next_state).ducking = clean;
        }
        ModFxStudioCommand::SetGlobalMix {
            stereo_width,
            dry_wet_mix,
            output_trim_db,
        } => {
            let patch = active_patch_mut(&mut next_state);
            patch.stereo_width = *stereo_width;
            patch.dry_wet_mix = *dry_wet_mix;
            patch.output_trim_db = *output_trim_db;
            patch.sanitize();
        }
        ModFxStudioCommand::ReplaceActivePatch { patch } => {
            let mut clean = patch.clone();
            clean.sanitize();
            *active_patch_mut(&mut next_state) = clean;
        }
        ModFxStudioCommand::SetTrackPatch { track_id, patch } => {
            let mut clean = patch.clone();
            clean.sanitize();
            next_state.track_patches.insert(*track_id, clean);
        }
    }

    next_state.sanitize();
    next_state.validate()?;
    *state = next_state.clone();
    Ok(ModFxStudioUndoRecord {
        previous_state,
        next_state,
    })
}

pub fn undo_mod_fx_command(
    state: &mut ModFxProjectState,
    record: &ModFxStudioUndoRecord,
) -> Result<(), ModFxModelError> {
    let mut restored = record.previous_state.clone();
    restored.sanitize();
    restored.validate()?;
    *state = restored;
    Ok(())
}

pub fn redo_mod_fx_command(
    state: &mut ModFxProjectState,
    record: &ModFxStudioUndoRecord,
) -> Result<(), ModFxModelError> {
    let mut restored = record.next_state.clone();
    restored.sanitize();
    restored.validate()?;
    *state = restored;
    Ok(())
}

pub fn load_or_default_mod_fx_project(
    project: &Project,
) -> Result<ModFxProjectState, ModFxModelError> {
    Ok(load_from_project(project)?.unwrap_or_default())
}

pub fn save_and_verify_mod_fx_project(
    project: &mut Project,
    state: &ModFxProjectState,
) -> Result<u64, ModFxModelError> {
    let mut normalized = state.clone();
    normalized.sanitize();
    normalized.validate()?;
    save_to_project(&normalized, project)?;
    let reloaded = load_from_project(project)?.ok_or_else(|| {
        ModFxModelError::InvalidJson(String::from("missing persisted multitap_bbd_mod_fx_v1"))
    })?;
    if reloaded.checksum_fnv1a64 != normalized.checksum_fnv1a64 {
        return Err(ModFxModelError::ChecksumMismatch {
            expected: normalized.checksum_fnv1a64,
            found: reloaded.checksum_fnv1a64,
        });
    }
    Ok(reloaded.checksum_fnv1a64)
}

pub fn apply_mod_fx_command_to_project(
    project: &mut Project,
    cmd: &ModFxStudioCommand,
) -> Result<ModFxStudioUndoRecord, ModFxModelError> {
    let mut state = load_or_default_mod_fx_project(project)?;
    let record = apply_mod_fx_command(&mut state, cmd)?;
    let _ = save_and_verify_mod_fx_project(project, &state)?;
    Ok(record)
}

#[must_use]
pub fn project_has_mod_fx_extension(project: &Project) -> bool {
    project.extra_fields.contains_key(MODFX_EXTENSION_KEY)
}

#[must_use]
pub fn mod_fx_project_health_check(project: &Project) -> ModFxProjectHealthReport {
    match load_from_project(project) {
        Ok(Some(state)) => ModFxProjectHealthReport {
            extension_key: MODFX_EXTENSION_KEY,
            schema_version: state.schema_version,
            active_slot_b: state.active_slot_b,
            track_patch_count: state.track_patches.len(),
            factory_preset_count: MODFX_FACTORY_PRESET_COUNT,
            checksum_fnv1a64: state.checksum_fnv1a64,
            valid: state.validate().is_ok(),
        },
        Ok(None) => ModFxProjectHealthReport {
            extension_key: MODFX_EXTENSION_KEY,
            schema_version: MODFX_SCHEMA_VERSION,
            active_slot_b: false,
            track_patch_count: 0,
            factory_preset_count: MODFX_FACTORY_PRESET_COUNT,
            checksum_fnv1a64: 0,
            valid: true,
        },
        Err(_) => ModFxProjectHealthReport {
            extension_key: MODFX_EXTENSION_KEY,
            schema_version: 0,
            active_slot_b: false,
            track_patch_count: 0,
            factory_preset_count: MODFX_FACTORY_PRESET_COUNT,
            checksum_fnv1a64: 0,
            valid: false,
        },
    }
}
