use serde::{Deserialize, Serialize};

use crate::harmonic_exciter_planner::{
    COMMERCIAL_PRESET_COUNT, CommercialSaturatorPreset, PlannerTopology, ThdPredictionReport,
    commercial_preset_bank, find_preset_by_id, predict_thd_and_transfer,
};
use crate::model::Project;
use crate::multiband_saturator_model::{
    CrossoverPhaseMode, SATURATOR_BAND_COUNT, SATURATOR_EXTRA_FIELD_KEY, SATURATOR_SCHEMA_VERSION,
    SaturationTopology, SaturatorEngineState, SaturatorModelError, SaturatorStudioState,
};

pub const DEFAULT_SATURATOR_INPUT_AMP: f32 = 0.707_106_77;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaturatorExtensionHealth {
    pub extension_key: String,
    pub schema_version: u32,
    pub present: bool,
    pub checksum_valid: bool,
    pub active_preset_id: u16,
    pub checksum_fnv1a: u64,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[must_use]
pub const fn topology_core_to_planner(topology: SaturationTopology) -> PlannerTopology {
    match topology {
        SaturationTopology::Triode => PlannerTopology::Triode,
        SaturationTopology::Pentode => PlannerTopology::Pentode,
        SaturationTopology::Jfet => PlannerTopology::Jfet,
        SaturationTopology::Transformer => PlannerTopology::Transformer,
        SaturationTopology::Wavefolder => PlannerTopology::Wavefolder,
        SaturationTopology::Bitcrusher => PlannerTopology::Bitcrusher,
    }
}

#[must_use]
pub const fn topology_planner_to_core(topology: PlannerTopology) -> SaturationTopology {
    match topology {
        PlannerTopology::Triode => SaturationTopology::Triode,
        PlannerTopology::Pentode => SaturationTopology::Pentode,
        PlannerTopology::Jfet => SaturationTopology::Jfet,
        PlannerTopology::Transformer => SaturationTopology::Transformer,
        PlannerTopology::Wavefolder => SaturationTopology::Wavefolder,
        PlannerTopology::Bitcrusher => SaturationTopology::Bitcrusher,
    }
}

#[must_use]
pub fn preset_by_id_or_first(preset_id: u16) -> &'static CommercialSaturatorPreset {
    if let Some(preset) = find_preset_by_id(preset_id) {
        return preset;
    }
    let bank = commercial_preset_bank();
    let wrapped = usize::from(preset_id.saturating_sub(1)) % COMMERCIAL_PRESET_COUNT;
    &bank[wrapped]
}

pub fn apply_commercial_preset_to_engine(
    engine: &mut SaturatorEngineState,
    preset_id: u16,
) -> Result<&'static CommercialSaturatorPreset, SaturatorModelError> {
    let preset = find_preset_by_id(preset_id).ok_or(SaturatorModelError::NonFiniteParameter)?;
    engine.split_hz = preset.split_hz;
    engine.crossover_mode = if preset.linear_phase {
        CrossoverPhaseMode::LinearPhaseFirLr4
    } else {
        CrossoverPhaseMode::MinimumPhaseLr4
    };
    engine.auto_level_compensation = preset.auto_level_comp;
    engine.active_preset_id = preset.id;
    for idx in 0..SATURATOR_BAND_COUNT {
        let band = &mut engine.bands[idx];
        band.topology = topology_planner_to_core(preset.band_topologies[idx]);
        band.drive_db = preset.band_drive_db[idx];
        band.bias_dc = preset.band_bias_dc[idx];
        band.dynamics_depth = preset.band_dynamics_depth[idx];
        band.ms_ratio = preset.band_ms_ratio[idx];
        band.band_mix = preset.band_mix[idx];
        band.bypass = false;
        band.mute = false;
        band.solo = false;
    }
    Ok(preset)
}

pub fn apply_commercial_preset_to_studio(
    studio: &mut SaturatorStudioState,
    preset_id: u16,
) -> Result<&'static CommercialSaturatorPreset, SaturatorModelError> {
    let preset = apply_commercial_preset_to_engine(studio.active_engine_mut(), preset_id)?;
    studio.sanitize();
    Ok(preset)
}

#[must_use]
pub fn predict_band_thd_report(
    studio: &SaturatorStudioState,
    band_index: usize,
    input_amp: f32,
) -> ThdPredictionReport {
    let safe_band = band_index.min(SATURATOR_BAND_COUNT - 1);
    let band = &studio.active_engine().bands[safe_band];
    let safe_amp = if input_amp.is_finite() {
        input_amp.clamp(0.05, 1.5)
    } else {
        DEFAULT_SATURATOR_INPUT_AMP
    };
    predict_thd_and_transfer(
        topology_core_to_planner(band.topology),
        band.drive_db,
        band.bias_dc,
        safe_amp,
    )
}

#[must_use]
pub fn predict_selected_band_thd_report(
    studio: &SaturatorStudioState,
    input_amp: f32,
) -> ThdPredictionReport {
    predict_band_thd_report(studio, usize::from(studio.selected_band), input_amp)
}

pub fn save_and_verify_saturator_project(
    project: &mut Project,
    state: &SaturatorStudioState,
) -> Result<u64, SaturatorModelError> {
    state.validate()?;
    let expected_envelope = state.to_envelope()?;
    state.save_to_project(project)?;
    let reloaded = SaturatorStudioState::load_from_project(project)?
        .ok_or_else(|| SaturatorModelError::InvalidJson("missing persisted state".to_owned()))?;
    let actual_envelope = reloaded.to_envelope()?;
    if expected_envelope.fnv1a_checksum != actual_envelope.fnv1a_checksum {
        return Err(SaturatorModelError::ChecksumMismatch {
            expected: expected_envelope.fnv1a_checksum,
            actual: actual_envelope.fnv1a_checksum,
        });
    }
    Ok(actual_envelope.fnv1a_checksum)
}

pub fn load_or_default_saturator_project(
    project: &Project,
) -> Result<SaturatorStudioState, SaturatorModelError> {
    Ok(SaturatorStudioState::load_from_project(project)?.unwrap_or_default())
}

pub fn store_project_saturator_optional(
    project: &mut Project,
    state: Option<&SaturatorStudioState>,
) -> Result<(), SaturatorModelError> {
    match state {
        Some(value) => value.save_to_project(project),
        None => {
            project.extra_fields.remove(SATURATOR_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

#[must_use]
pub fn project_has_saturator_extension(project: &Project) -> bool {
    project.extra_fields.contains_key(SATURATOR_EXTRA_FIELD_KEY)
}

#[must_use]
pub fn saturator_health_check(project: &Project) -> SaturatorExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|k| k.as_str() != SATURATOR_EXTRA_FIELD_KEY)
        .cloned()
        .collect();

    if !project_has_saturator_extension(project) {
        return SaturatorExtensionHealth {
            extension_key: SATURATOR_EXTRA_FIELD_KEY.to_owned(),
            schema_version: SATURATOR_SCHEMA_VERSION,
            present: false,
            checksum_valid: true,
            active_preset_id: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match SaturatorStudioState::load_from_project(project) {
        Ok(Some(state)) => match state.to_envelope() {
            Ok(env) => SaturatorExtensionHealth {
                extension_key: SATURATOR_EXTRA_FIELD_KEY.to_owned(),
                schema_version: state.schema_version,
                present: true,
                checksum_valid: true,
                active_preset_id: state.active_engine().active_preset_id,
                checksum_fnv1a: env.fnv1a_checksum,
                coexisting_other_keys,
                diagnostic: None,
            },
            Err(err) => SaturatorExtensionHealth {
                extension_key: SATURATOR_EXTRA_FIELD_KEY.to_owned(),
                schema_version: state.schema_version,
                present: true,
                checksum_valid: false,
                active_preset_id: state.active_engine().active_preset_id,
                checksum_fnv1a: 0,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            },
        },
        Ok(None) => SaturatorExtensionHealth {
            extension_key: SATURATOR_EXTRA_FIELD_KEY.to_owned(),
            schema_version: SATURATOR_SCHEMA_VERSION,
            present: false,
            checksum_valid: true,
            active_preset_id: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        },
        Err(err) => SaturatorExtensionHealth {
            extension_key: SATURATOR_EXTRA_FIELD_KEY.to_owned(),
            schema_version: SATURATOR_SCHEMA_VERSION,
            present: true,
            checksum_valid: false,
            active_preset_id: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}
