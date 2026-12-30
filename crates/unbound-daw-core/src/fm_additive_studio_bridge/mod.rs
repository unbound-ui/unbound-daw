use crate::fm_additive_synth_model::{
    ADDITIVE_HARMONIC_COUNT, AdditiveHarmonicTemplate, FM_ADDITIVE_EXTRA_KEY,
    FM_ADDITIVE_SCHEMA_VERSION, FM_OPERATOR_COUNT, FmAdditiveModelError, FmAdditivePatch,
    FmAdditiveProjectState, FmModulationMode, FmOperatorSpec, FmRoutingMatrix, MSEG_CHANNEL_COUNT,
    MSEG_MAX_POINTS, MsegChannelSpec, MsegLoopMode, MsegPoint, MsegTarget, OperatorFreqMode,
    OperatorWaveform, OversampleFactor,
};
use crate::fm_harmonic_resynth_planner::{
    CompiledFmAdditivePlan, FACTORY_PRESET_COUNT, PlannerAdditiveHarmonicTemplate,
    PlannerFmOperatorSpec, PlannerFmPatch, PlannerFmRoutingMatrix, PlannerModulationMode,
    PlannerMsegChannelSpec, PlannerMsegLoopMode, PlannerMsegPoint, PlannerMsegTarget,
    PlannerOperatorFreqMode, PlannerOperatorWaveform, PlannerOversampleFactor,
    compile_fm_additive_plan, factory_preset_bank,
};
use crate::model::Project;

pub const DEFAULT_FM_ADDITIVE_TRACK_ID: u64 = 1;
pub const FM_ADDITIVE_FACTORY_PRESET_COUNT: usize = FACTORY_PRESET_COUNT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmAdditiveHealthReport {
    pub extra_key: &'static str,
    pub schema_version: u32,
    pub track_count: usize,
    pub factory_preset_count: usize,
    pub valid: bool,
    pub checksum_fnv1a64: u64,
    pub invalid_track_ids: Vec<u64>,
}

#[must_use]
pub fn model_patch_to_planner_patch(patch: &FmAdditivePatch) -> PlannerFmPatch {
    let mut clean = patch.clone();
    clean.sanitize();

    let operators = std::array::from_fn(|idx| {
        let op = clean.operators[idx];
        PlannerFmOperatorSpec {
            enabled: op.enabled,
            waveform: map_waveform_to_planner(op.waveform),
            mod_mode: map_mod_mode_to_planner(op.mod_mode),
            freq_mode: map_freq_mode_to_planner(op.freq_mode),
            ratio: op.ratio,
            fixed_hz: op.fixed_hz,
            detune_cents: op.detune_cents,
            phase_offset_norm: op.phase_offset_norm,
            output_level: op.output_level,
            pan: op.pan,
            self_feedback: op.self_feedback,
            feedback_damping: ((op.feedback_damping - 0.5) / 2.0).clamp(0.0, 1.0),
            velocity_sensitivity: op.velocity_sensitivity,
            key_tracking: op.key_tracking,
        }
    });

    let matrix = PlannerFmRoutingMatrix {
        mod_depths: clean.matrix.mod_depths,
        carrier_mix: clean.matrix.carrier_mix,
    };

    let additive = PlannerAdditiveHarmonicTemplate {
        enabled: clean.additive.enabled,
        mix_level: clean.additive.mix_level,
        amplitudes: clean.additive.amplitudes,
        phases_norm: clean.additive.phases_norm,
        prism_amount: clean.additive.prism_amount,
        inharmonicity: clean.additive.inharmonicity,
        formant_shift_semitones: clean.additive.formant_shift_semitones,
        formant_q: clean.additive.formant_q,
        tilt_db_per_oct: clean.additive.tilt_db_per_oct,
        odd_even_balance: clean.additive.odd_even_balance,
    };

    let mseg_channels = std::array::from_fn(|idx| {
        let ch = &clean.mseg_channels[idx];
        let points = std::array::from_fn(|pidx| {
            let pt = ch.points[pidx];
            PlannerMsegPoint {
                time_sec: pt.time_sec,
                level: pt.level,
                tension: pt.tension,
            }
        });
        PlannerMsegChannelSpec {
            enabled: ch.enabled,
            loop_mode: map_loop_mode_to_planner(ch.loop_mode),
            tempo_sync: ch.tempo_sync,
            point_count: ch.point_count,
            loop_start_idx: ch.loop_start_idx,
            loop_end_idx: ch.loop_end_idx,
            release_idx: ch.release_idx,
            points,
            target: map_mseg_target_to_planner(ch.target),
            depth: ch.depth,
        }
    });

    let mut out = PlannerFmPatch {
        schema_version: FM_ADDITIVE_SCHEMA_VERSION,
        patch_id: clean.patch_id,
        patch_name: clean.patch_name,
        category: clean.category,
        oversample: map_oversample_to_planner(clean.oversample),
        polyphony_limit: clean.polyphony_limit,
        master_gain_db: clean.master_gain_db,
        operators,
        matrix,
        additive,
        mseg_channels,
        morph_position: clean.morph_position,
    };
    out.sanitize();
    out
}

#[must_use]
pub fn planner_patch_to_model_patch(patch: &PlannerFmPatch) -> FmAdditivePatch {
    let clean = patch.sanitized();

    let operators = std::array::from_fn(|idx| {
        let op = clean.operators[idx];
        FmOperatorSpec {
            enabled: op.enabled,
            waveform: map_waveform_from_planner(op.waveform),
            mod_mode: map_mod_mode_from_planner(op.mod_mode),
            freq_mode: map_freq_mode_from_planner(op.freq_mode),
            ratio: op.ratio,
            fixed_hz: op.fixed_hz,
            detune_cents: op.detune_cents,
            phase_offset_norm: op.phase_offset_norm,
            output_level: op.output_level,
            pan: op.pan,
            self_feedback: op.self_feedback,
            feedback_damping: (0.5 + op.feedback_damping.clamp(0.0, 1.0) * 2.0).clamp(0.5, 2.5),
            velocity_sensitivity: op.velocity_sensitivity,
            key_tracking: op.key_tracking.clamp(0.0, 1.0),
        }
    });

    let matrix = FmRoutingMatrix {
        mod_depths: clean.matrix.mod_depths,
        carrier_mix: std::array::from_fn(|idx| clean.matrix.carrier_mix[idx].clamp(0.0, 1.0)),
    };

    let additive = AdditiveHarmonicTemplate {
        enabled: clean.additive.enabled,
        mix_level: clean.additive.mix_level.clamp(0.0, 1.0),
        amplitudes: clean.additive.amplitudes,
        phases_norm: clean.additive.phases_norm,
        prism_amount: clean.additive.prism_amount,
        inharmonicity: clean.additive.inharmonicity,
        formant_shift_semitones: clean.additive.formant_shift_semitones,
        formant_q: clean.additive.formant_q,
        tilt_db_per_oct: clean.additive.tilt_db_per_oct,
        odd_even_balance: clean.additive.odd_even_balance,
    };

    let mseg_channels = std::array::from_fn(|idx| {
        let ch = &clean.mseg_channels[idx];
        let points = std::array::from_fn(|pidx| {
            let pt = ch.points[pidx];
            MsegPoint {
                time_sec: pt.time_sec,
                level: pt.level,
                tension: pt.tension,
            }
        });
        MsegChannelSpec {
            enabled: ch.enabled,
            loop_mode: map_loop_mode_from_planner(ch.loop_mode),
            tempo_sync: ch.tempo_sync,
            point_count: ch.point_count,
            loop_start_idx: ch.loop_start_idx,
            loop_end_idx: ch.loop_end_idx,
            release_idx: ch.release_idx,
            points,
            target: map_mseg_target_from_planner(ch.target),
            depth: ch.depth.clamp(-1.0, 1.0),
        }
    });

    let mut out = FmAdditivePatch {
        schema_version: FM_ADDITIVE_SCHEMA_VERSION,
        patch_id: clean.patch_id,
        patch_name: clean.patch_name,
        category: clean.category,
        oversample: map_oversample_from_planner(clean.oversample),
        polyphony_limit: clean.polyphony_limit,
        master_gain_db: clean.master_gain_db,
        operators,
        matrix,
        additive,
        mseg_channels,
        morph_position: clean.morph_position,
    };
    out.sanitize();
    out
}

#[must_use]
pub fn compile_model_patch(patch: &FmAdditivePatch, sample_rate: u32) -> CompiledFmAdditivePlan {
    let planner_patch = model_patch_to_planner_patch(patch);
    compile_fm_additive_plan(&planner_patch, sample_rate)
}

#[must_use]
pub fn factory_fm_additive_presets() -> Vec<FmAdditivePatch> {
    factory_preset_bank()
        .iter()
        .map(planner_patch_to_model_patch)
        .collect()
}

#[must_use]
pub fn factory_fm_additive_preset_by_index(index: usize) -> FmAdditivePatch {
    let bank = factory_preset_bank();
    if bank.is_empty() {
        return FmAdditivePatch::default();
    }
    let idx = index % bank.len();
    planner_patch_to_model_patch(&bank[idx])
}

#[must_use]
pub fn factory_fm_additive_preset_by_id(preset_id: &str) -> Option<FmAdditivePatch> {
    factory_preset_bank()
        .iter()
        .find(|p| p.patch_id == preset_id)
        .map(planner_patch_to_model_patch)
}

#[must_use]
pub fn default_factory_fm_additive_patch() -> FmAdditivePatch {
    factory_fm_additive_preset_by_index(0)
}

pub fn load_project_fm_additive_state(
    project: &Project,
) -> Result<FmAdditiveProjectState, FmAdditiveModelError> {
    match FmAdditiveProjectState::load_from_project(project)? {
        Some(state) => Ok(state),
        None => Ok(FmAdditiveProjectState::default()),
    }
}

pub fn save_project_fm_additive_state(
    project: &mut Project,
    state: &FmAdditiveProjectState,
) -> Result<u64, FmAdditiveModelError> {
    let mut clean = state.clone();
    clean.sanitize();
    clean.save_to_project(project)?;
    Ok(clean.checksum_fnv1a64)
}

pub fn store_project_fm_additive_optional(
    project: &mut Project,
    state: Option<&FmAdditiveProjectState>,
) -> Result<(), FmAdditiveModelError> {
    match state {
        Some(s) => s.save_to_project(project),
        None => {
            project.extra_fields.remove(FM_ADDITIVE_EXTRA_KEY);
            Ok(())
        }
    }
}

pub fn load_track_fm_additive_patch(
    project: &Project,
    track_id: u64,
) -> Result<FmAdditivePatch, FmAdditiveModelError> {
    let state = load_project_fm_additive_state(project)?;
    if let Some(patch) = state.track_patches.get(&track_id) {
        let mut clean = patch.clone();
        clean.sanitize();
        return Ok(clean);
    }
    Ok(default_factory_fm_additive_patch())
}

pub fn save_track_fm_additive_patch(
    project: &mut Project,
    track_id: u64,
    patch: &FmAdditivePatch,
) -> Result<u64, FmAdditiveModelError> {
    let mut clean = patch.clone();
    clean.sanitize();
    clean.validate()?;
    let mut state = load_project_fm_additive_state(project)?;
    state.track_patches.insert(track_id, clean);
    state.sanitize();
    state.save_to_project(project)?;
    Ok(state.checksum_fnv1a64)
}

pub fn apply_factory_preset_to_track(
    project: &mut Project,
    track_id: u64,
    preset_id: &str,
) -> Result<FmAdditivePatch, FmAdditiveModelError> {
    let Some(mut preset) = factory_fm_additive_preset_by_id(preset_id) else {
        return Err(FmAdditiveModelError::InvalidJson(format!(
            "unknown_factory_preset:{preset_id}"
        )));
    };
    preset.sanitize();
    preset.validate()?;
    let _ = save_track_fm_additive_patch(project, track_id, &preset)?;
    Ok(preset)
}

#[must_use]
pub fn fm_additive_health_check(project: &Project) -> FmAdditiveHealthReport {
    match load_project_fm_additive_state(project) {
        Ok(state) => {
            let mut invalid_track_ids = Vec::new();
            for (&track_id, patch) in &state.track_patches {
                if patch.validate().is_err() {
                    invalid_track_ids.push(track_id);
                }
            }
            let valid = state.schema_version == FM_ADDITIVE_SCHEMA_VERSION
                && state.validate().is_ok()
                && invalid_track_ids.is_empty();
            FmAdditiveHealthReport {
                extra_key: FM_ADDITIVE_EXTRA_KEY,
                schema_version: state.schema_version,
                track_count: state.track_patches.len(),
                factory_preset_count: FM_ADDITIVE_FACTORY_PRESET_COUNT,
                valid,
                checksum_fnv1a64: state.checksum_fnv1a64,
                invalid_track_ids,
            }
        }
        Err(_) => FmAdditiveHealthReport {
            extra_key: FM_ADDITIVE_EXTRA_KEY,
            schema_version: 0,
            track_count: 0,
            factory_preset_count: FM_ADDITIVE_FACTORY_PRESET_COUNT,
            valid: false,
            checksum_fnv1a64: 0,
            invalid_track_ids: Vec::new(),
        },
    }
}

pub const fn fm_operator_count() -> usize {
    FM_OPERATOR_COUNT
}

pub const fn fm_additive_harmonic_count() -> usize {
    ADDITIVE_HARMONIC_COUNT
}

pub const fn fm_mseg_channel_count() -> usize {
    MSEG_CHANNEL_COUNT
}

pub const fn fm_mseg_max_points() -> usize {
    MSEG_MAX_POINTS
}

const fn map_oversample_to_planner(v: OversampleFactor) -> PlannerOversampleFactor {
    match v {
        OversampleFactor::X1 => PlannerOversampleFactor::X1,
        OversampleFactor::X2 => PlannerOversampleFactor::X2,
        OversampleFactor::X4 => PlannerOversampleFactor::X4,
    }
}

const fn map_oversample_from_planner(v: PlannerOversampleFactor) -> OversampleFactor {
    match v {
        PlannerOversampleFactor::X1 => OversampleFactor::X1,
        PlannerOversampleFactor::X2 => OversampleFactor::X2,
        PlannerOversampleFactor::X4 => OversampleFactor::X4,
    }
}

const fn map_waveform_to_planner(v: OperatorWaveform) -> PlannerOperatorWaveform {
    match v {
        OperatorWaveform::Sine => PlannerOperatorWaveform::Sine,
        OperatorWaveform::BandlimitedSaw => PlannerOperatorWaveform::BandlimitedSaw,
        OperatorWaveform::BandlimitedSquare => PlannerOperatorWaveform::BandlimitedSquare,
        OperatorWaveform::Triangle => PlannerOperatorWaveform::Triangle,
        OperatorWaveform::HalfSine => PlannerOperatorWaveform::HalfSine,
        OperatorWaveform::AbsSine => PlannerOperatorWaveform::AbsSine,
        OperatorWaveform::EvenHarmonicSine => PlannerOperatorWaveform::EvenHarmonicSine,
        OperatorWaveform::OddHarmonicPulse => PlannerOperatorWaveform::OddHarmonicPulse,
    }
}

const fn map_waveform_from_planner(v: PlannerOperatorWaveform) -> OperatorWaveform {
    match v {
        PlannerOperatorWaveform::Sine => OperatorWaveform::Sine,
        PlannerOperatorWaveform::BandlimitedSaw => OperatorWaveform::BandlimitedSaw,
        PlannerOperatorWaveform::BandlimitedSquare => OperatorWaveform::BandlimitedSquare,
        PlannerOperatorWaveform::Triangle => OperatorWaveform::Triangle,
        PlannerOperatorWaveform::HalfSine => OperatorWaveform::HalfSine,
        PlannerOperatorWaveform::AbsSine => OperatorWaveform::AbsSine,
        PlannerOperatorWaveform::EvenHarmonicSine => OperatorWaveform::EvenHarmonicSine,
        PlannerOperatorWaveform::OddHarmonicPulse => OperatorWaveform::OddHarmonicPulse,
    }
}

const fn map_mod_mode_to_planner(v: FmModulationMode) -> PlannerModulationMode {
    match v {
        FmModulationMode::PhaseMod => PlannerModulationMode::PhaseMod,
        FmModulationMode::ThruZeroLinearFm => PlannerModulationMode::ThruZeroLinearFm,
        FmModulationMode::RingMod => PlannerModulationMode::RingMod,
    }
}

const fn map_mod_mode_from_planner(v: PlannerModulationMode) -> FmModulationMode {
    match v {
        PlannerModulationMode::PhaseMod => FmModulationMode::PhaseMod,
        PlannerModulationMode::ThruZeroLinearFm => FmModulationMode::ThruZeroLinearFm,
        PlannerModulationMode::RingMod => FmModulationMode::RingMod,
    }
}

const fn map_freq_mode_to_planner(v: OperatorFreqMode) -> PlannerOperatorFreqMode {
    match v {
        OperatorFreqMode::Ratio => PlannerOperatorFreqMode::Ratio,
        OperatorFreqMode::FixedHz => PlannerOperatorFreqMode::FixedHz,
    }
}

const fn map_freq_mode_from_planner(v: PlannerOperatorFreqMode) -> OperatorFreqMode {
    match v {
        PlannerOperatorFreqMode::Ratio => OperatorFreqMode::Ratio,
        PlannerOperatorFreqMode::FixedHz => OperatorFreqMode::FixedHz,
    }
}

const fn map_loop_mode_to_planner(v: MsegLoopMode) -> PlannerMsegLoopMode {
    match v {
        MsegLoopMode::OneShot => PlannerMsegLoopMode::OneShot,
        MsegLoopMode::SustainLoop => PlannerMsegLoopMode::SustainLoop,
        MsegLoopMode::FreeLoop => PlannerMsegLoopMode::FreeLoop,
    }
}

const fn map_loop_mode_from_planner(v: PlannerMsegLoopMode) -> MsegLoopMode {
    match v {
        PlannerMsegLoopMode::OneShot => MsegLoopMode::OneShot,
        PlannerMsegLoopMode::SustainLoop => MsegLoopMode::SustainLoop,
        PlannerMsegLoopMode::FreeLoop => MsegLoopMode::FreeLoop,
    }
}

const fn map_mseg_target_to_planner(v: MsegTarget) -> PlannerMsegTarget {
    match v {
        MsegTarget::OperatorLevel(idx) => PlannerMsegTarget::OperatorLevel(idx),
        MsegTarget::OperatorPitch(idx) => PlannerMsegTarget::OperatorPitch(idx),
        MsegTarget::MatrixDepth { src, dst } => PlannerMsegTarget::MatrixDepth { src, dst },
        MsegTarget::AdditiveMix => PlannerMsegTarget::AdditiveMix,
        MsegTarget::HarmonicPrism => PlannerMsegTarget::HarmonicPrism,
        MsegTarget::FormantShift => PlannerMsegTarget::FormantShift,
        MsegTarget::MasterGain => PlannerMsegTarget::MasterGain,
    }
}

const fn map_mseg_target_from_planner(v: PlannerMsegTarget) -> MsegTarget {
    match v {
        PlannerMsegTarget::OperatorLevel(idx) => MsegTarget::OperatorLevel(idx),
        PlannerMsegTarget::OperatorPitch(idx) => MsegTarget::OperatorPitch(idx),
        PlannerMsegTarget::MatrixDepth { src, dst } => MsegTarget::MatrixDepth { src, dst },
        PlannerMsegTarget::AdditiveMix => MsegTarget::AdditiveMix,
        PlannerMsegTarget::HarmonicPrism => MsegTarget::HarmonicPrism,
        PlannerMsegTarget::FormantShift => MsegTarget::FormantShift,
        PlannerMsegTarget::MasterGain => MsegTarget::MasterGain,
    }
}
