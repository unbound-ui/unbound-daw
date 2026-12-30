use crate::electric_piano_model::{
    AbSlot, EPNO_EXTRA_FIELD_KEY, EPNO_KEY_COUNT, EPNO_MAX_POLYPHONY, EPNO_SCHEMA_VERSION,
    ElectricPianoEngineState, ElectricPianoModelError, ElectricPianoModelKind,
    ElectricPianoStudioState, PickupSwitchMode, TremoloMode,
};
use crate::electric_piano_planner::{
    EPNO_COMMERCIAL_PRESET_COUNT, EPNO_HARMONIC_COUNT, EPNO_PICKUP_CURVE_POINTS,
    EPNO_PLANNER_KEY_COUNT, EPNO_VELOCITY_CURVE_POINTS, EpnoCommercialPreset, KeyModalSpec,
    PickupTransferProfile, PlannerEpnoModel, PlannerPickupSwitch, PlannerTremoloMode,
    build_key_modal_table, commercial_epno_presets, evaluate_pickup_transfer,
    evaluate_velocity_curve_32, find_preset_by_id,
};
use crate::model::Project;

pub const EPNO_BRIDGE_COMMERCIAL_PRESET_COUNT: usize = EPNO_COMMERCIAL_PRESET_COUNT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElectricPianoStudioBridgeHealth {
    pub extra_key: &'static str,
    pub schema_version: u32,
    pub present_in_project: bool,
    pub valid: bool,
    pub checksum_fnv1a64: u64,
    pub active_slot: AbSlot,
    pub active_preset_id: u16,
    pub commercial_preset_count: usize,
    pub key_count: usize,
    pub max_polyphony: usize,
}

#[must_use]
pub const fn map_model_to_planner(kind: ElectricPianoModelKind) -> PlannerEpnoModel {
    match kind {
        ElectricPianoModelKind::Stage1973Tine => PlannerEpnoModel::Stage1973Tine,
        ElectricPianoModelKind::MarkI1978Bark => PlannerEpnoModel::MarkI1978Bark,
        ElectricPianoModelKind::Reed200AClassic => PlannerEpnoModel::Reed200AClassic,
        ElectricPianoModelKind::ClavinetD6Funk => PlannerEpnoModel::ClavinetD6Funk,
    }
}

#[must_use]
pub const fn map_planner_to_model(kind: PlannerEpnoModel) -> ElectricPianoModelKind {
    match kind {
        PlannerEpnoModel::Stage1973Tine => ElectricPianoModelKind::Stage1973Tine,
        PlannerEpnoModel::MarkI1978Bark => ElectricPianoModelKind::MarkI1978Bark,
        PlannerEpnoModel::Reed200AClassic => ElectricPianoModelKind::Reed200AClassic,
        PlannerEpnoModel::ClavinetD6Funk => ElectricPianoModelKind::ClavinetD6Funk,
    }
}

#[must_use]
pub const fn map_switch_to_planner(mode: PickupSwitchMode) -> PlannerPickupSwitch {
    match mode {
        PickupSwitchMode::FullPass => PlannerPickupSwitch::FullPass,
        PickupSwitchMode::LowCut => PlannerPickupSwitch::LowCut,
        PickupSwitchMode::MidScoop => PlannerPickupSwitch::MidScoop,
        PickupSwitchMode::BrightBoost => PlannerPickupSwitch::BrightBoost,
    }
}

#[must_use]
pub const fn map_planner_to_switch(mode: PlannerPickupSwitch) -> PickupSwitchMode {
    match mode {
        PlannerPickupSwitch::FullPass => PickupSwitchMode::FullPass,
        PlannerPickupSwitch::LowCut => PickupSwitchMode::LowCut,
        PlannerPickupSwitch::MidScoop => PickupSwitchMode::MidScoop,
        PlannerPickupSwitch::BrightBoost => PickupSwitchMode::BrightBoost,
    }
}

#[must_use]
pub const fn map_tremolo_to_planner(mode: TremoloMode) -> PlannerTremoloMode {
    match mode {
        TremoloMode::Off => PlannerTremoloMode::Off,
        TremoloMode::MonoBiasTremolo => PlannerTremoloMode::MonoBiasTremolo,
        TremoloMode::StereoAutoPan => PlannerTremoloMode::StereoAutoPan,
        TremoloMode::HarmonicTremolo => PlannerTremoloMode::HarmonicTremolo,
    }
}

#[must_use]
pub const fn map_planner_to_tremolo(mode: PlannerTremoloMode) -> TremoloMode {
    match mode {
        PlannerTremoloMode::Off => TremoloMode::Off,
        PlannerTremoloMode::MonoBiasTremolo => TremoloMode::MonoBiasTremolo,
        PlannerTremoloMode::StereoAutoPan => TremoloMode::StereoAutoPan,
        PlannerTremoloMode::HarmonicTremolo => TremoloMode::HarmonicTremolo,
    }
}

#[must_use]
pub fn commercial_preset_bank() -> &'static [EpnoCommercialPreset; EPNO_COMMERCIAL_PRESET_COUNT] {
    commercial_epno_presets()
}

#[must_use]
pub fn commercial_preset_by_index(index: usize) -> EpnoCommercialPreset {
    let bank = commercial_epno_presets();
    bank[index % bank.len()]
}

#[must_use]
pub fn engine_state_from_preset(preset: &EpnoCommercialPreset) -> ElectricPianoEngineState {
    let mut engine = ElectricPianoEngineState {
        model: map_planner_to_model(preset.model),
        active_preset_id: preset.id,
        ..ElectricPianoEngineState::default()
    };
    engine.pickup.horizontal_offset = preset.horizontal_offset;
    engine.pickup.vertical_distance = preset.vertical_distance;
    engine.pickup.pickup_bias = preset.pickup_bias;
    engine.pickup.switch_mode = map_planner_to_switch(preset.switch_mode);
    engine.action.hammer_hardness = preset.hammer_hardness;
    engine.action.bell_mix = preset.bell_mix;
    engine.action.damper_noise_level = preset.damper_noise_level;
    engine.preamp.drive_db = preset.drive_db;
    engine.preamp.bass_db = preset.bass_db;
    engine.preamp.treble_db = preset.treble_db;
    engine.preamp.tremolo_mode = map_planner_to_tremolo(preset.tremolo_mode);
    engine.preamp.tremolo_rate_hz = preset.tremolo_rate_hz;
    engine.preamp.tremolo_depth = preset.tremolo_depth;
    engine
}

pub fn apply_commercial_preset_to_state(
    state: &mut ElectricPianoStudioState,
    preset_id: u16,
) -> Option<EpnoCommercialPreset> {
    let preset = find_preset_by_id(preset_id)?;
    let engine = engine_state_from_preset(preset);
    *state.active_engine_mut() = engine;
    state.sanitize();
    Some(*preset)
}

#[must_use]
pub fn default_commercial_studio_state() -> ElectricPianoStudioState {
    let mut state = ElectricPianoStudioState::default();
    let preset_a = commercial_preset_by_index(0);
    let preset_b = commercial_preset_by_index(1);
    state.slot_a = engine_state_from_preset(&preset_a);
    state.slot_b = engine_state_from_preset(&preset_b);
    state.sanitize();
    state
}

#[must_use]
pub fn build_state_modal_table(
    engine: &ElectricPianoEngineState,
) -> [KeyModalSpec; EPNO_PLANNER_KEY_COUNT] {
    build_key_modal_table(map_model_to_planner(engine.model), engine.tuning_cents)
}

#[must_use]
pub fn evaluate_state_pickup_profile(engine: &ElectricPianoEngineState) -> PickupTransferProfile {
    evaluate_pickup_transfer(
        engine.pickup.horizontal_offset,
        engine.pickup.vertical_distance,
    )
}

#[must_use]
pub fn evaluate_state_velocity_curve(
    engine: &ElectricPianoEngineState,
) -> [f32; EPNO_VELOCITY_CURVE_POINTS] {
    evaluate_velocity_curve_32(engine.action.velocity_curve)
}

pub fn load_project_electric_piano_state(
    project: &Project,
) -> Result<Option<ElectricPianoStudioState>, ElectricPianoModelError> {
    ElectricPianoStudioState::load_from_project(project)
}

#[must_use]
pub fn load_or_default_electric_piano_state(project: &Project) -> ElectricPianoStudioState {
    match ElectricPianoStudioState::load_from_project(project) {
        Ok(Some(mut state)) => {
            state.sanitize();
            state
        }
        Ok(None) | Err(_) => default_commercial_studio_state(),
    }
}

pub fn save_project_electric_piano_state(
    project: &mut Project,
    state: &ElectricPianoStudioState,
) -> Result<u64, ElectricPianoModelError> {
    let mut clean = state.clone();
    clean.sanitize();
    let envelope = clean.to_envelope()?;
    clean.save_to_project(project)?;
    Ok(envelope.fnv1a_checksum)
}

pub fn store_project_electric_piano_optional(
    project: &mut Project,
    state: Option<&ElectricPianoStudioState>,
) -> Result<(), ElectricPianoModelError> {
    match state {
        Some(studio_state) => {
            let mut clean = studio_state.clone();
            clean.sanitize();
            clean.save_to_project(project)
        }
        None => {
            project.extra_fields.remove(EPNO_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

#[must_use]
pub fn electric_piano_health_check(project: &Project) -> ElectricPianoStudioBridgeHealth {
    let present_in_project = project.extra_fields.contains_key(EPNO_EXTRA_FIELD_KEY);
    match ElectricPianoStudioState::load_from_project(project) {
        Ok(Some(state)) => {
            let checksum_fnv1a64 = state
                .to_envelope()
                .map(|env| env.fnv1a_checksum)
                .unwrap_or(0);
            let valid = state.schema_version == EPNO_SCHEMA_VERSION
                && state.validate().is_ok()
                && checksum_fnv1a64 != 0;
            ElectricPianoStudioBridgeHealth {
                extra_key: EPNO_EXTRA_FIELD_KEY,
                schema_version: state.schema_version,
                present_in_project,
                valid,
                checksum_fnv1a64,
                active_slot: state.active_slot,
                active_preset_id: state.active_engine().active_preset_id,
                commercial_preset_count: EPNO_COMMERCIAL_PRESET_COUNT,
                key_count: EPNO_KEY_COUNT,
                max_polyphony: EPNO_MAX_POLYPHONY,
            }
        }
        Ok(None) => ElectricPianoStudioBridgeHealth {
            extra_key: EPNO_EXTRA_FIELD_KEY,
            schema_version: EPNO_SCHEMA_VERSION,
            present_in_project: false,
            valid: true,
            checksum_fnv1a64: 0,
            active_slot: AbSlot::SlotA,
            active_preset_id: 0,
            commercial_preset_count: EPNO_COMMERCIAL_PRESET_COUNT,
            key_count: EPNO_KEY_COUNT,
            max_polyphony: EPNO_MAX_POLYPHONY,
        },
        Err(_) => ElectricPianoStudioBridgeHealth {
            extra_key: EPNO_EXTRA_FIELD_KEY,
            schema_version: 0,
            present_in_project,
            valid: false,
            checksum_fnv1a64: 0,
            active_slot: AbSlot::SlotA,
            active_preset_id: 0,
            commercial_preset_count: EPNO_COMMERCIAL_PRESET_COUNT,
            key_count: EPNO_KEY_COUNT,
            max_polyphony: EPNO_MAX_POLYPHONY,
        },
    }
}

pub const fn epno_pickup_curve_points() -> usize {
    EPNO_PICKUP_CURVE_POINTS
}

pub const fn epno_harmonic_count() -> usize {
    EPNO_HARMONIC_COUNT
}
