use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::organ_rotary_planner::{
    CommercialOrganPreset, DrawbarWheelMapping, PLANNER_DRAWBAR_COUNT, PLANNER_TONEWHEEL_COUNT,
    PlannerRotarySpeed, PlannerScannerMode, PlannerTonewheelTemperament, RotaryKinematicsPlan,
    TonewheelSpec, TubeCrossoverCurves, commercial_organ_presets, compute_tonewheel_table,
    evaluate_tube_crossover_curves, map_key_drawbar_wheels, predict_rotary_kinematics,
};
use crate::tonewheel_organ_model::{
    AbSlot, ORGAN_EXTRA_FIELD_KEY, ORGAN_SCHEMA_VERSION, OrganEngineState, OrganManualKind,
    OrganModelError, OrganStudioState, PercussionHarmonic, RotaryCabinetModel, RotarySpeedMode,
    ScannerVibratoMode, TonewheelModelKind,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganStudioHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub active_preset_id: u16,
    pub fingerprint_fnv1a64: u64,
    pub error_message: Option<String>,
}

pub fn load_project_organ_studio_state(
    project: &Project,
) -> Result<OrganStudioState, OrganModelError> {
    match OrganStudioState::load_from_project(project)? {
        Some(state) => Ok(state),
        None => Ok(OrganStudioState::default()),
    }
}

pub fn load_project_organ_studio_state_optional(
    project: &Project,
) -> Result<Option<OrganStudioState>, OrganModelError> {
    OrganStudioState::load_from_project(project)
}

pub fn save_project_organ_studio_state(
    project: &mut Project,
    state: &OrganStudioState,
) -> Result<u64, OrganModelError> {
    let envelope = state.to_envelope()?;
    let checksum = envelope.fnv1a_checksum;
    state.save_to_project(project)?;
    Ok(checksum)
}

pub fn store_project_organ_studio_optional(
    project: &mut Project,
    state: Option<&OrganStudioState>,
) -> Result<(), OrganModelError> {
    match state {
        Some(studio_state) => studio_state.save_to_project(project),
        None => {
            project.extra_fields.remove(ORGAN_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

pub fn project_organ_studio_fingerprint(project: &Project) -> Result<u64, OrganModelError> {
    let state = load_project_organ_studio_state(project)?;
    let envelope = state.to_envelope()?;
    Ok(envelope.fnv1a_checksum)
}

#[must_use]
pub fn organ_studio_health_check(project: &Project) -> OrganStudioHealthReport {
    let present_in_project = project.extra_fields.contains_key(ORGAN_EXTRA_FIELD_KEY);
    match load_project_organ_studio_state(project) {
        Ok(state) => match state.to_envelope() {
            Ok(env) => OrganStudioHealthReport {
                valid: env.schema_version == ORGAN_SCHEMA_VERSION && env.fnv1a_checksum != 0,
                present_in_project,
                extra_key: ORGAN_EXTRA_FIELD_KEY.to_owned(),
                schema_version: env.schema_version,
                active_preset_id: state.active_engine().active_preset_id,
                fingerprint_fnv1a64: env.fnv1a_checksum,
                error_message: None,
            },
            Err(err) => OrganStudioHealthReport {
                valid: false,
                present_in_project,
                extra_key: ORGAN_EXTRA_FIELD_KEY.to_owned(),
                schema_version: ORGAN_SCHEMA_VERSION,
                active_preset_id: 0,
                fingerprint_fnv1a64: 0,
                error_message: Some(err.to_string()),
            },
        },
        Err(err) => OrganStudioHealthReport {
            valid: false,
            present_in_project,
            extra_key: ORGAN_EXTRA_FIELD_KEY.to_owned(),
            schema_version: ORGAN_SCHEMA_VERSION,
            active_preset_id: 0,
            fingerprint_fnv1a64: 0,
            error_message: Some(err.to_string()),
        },
    }
}

#[must_use]
pub const fn map_tonewheel_model_to_temperament(
    model: TonewheelModelKind,
) -> PlannerTonewheelTemperament {
    match model {
        TonewheelModelKind::StudioModernEqual => PlannerTonewheelTemperament::ModernEqual,
        TonewheelModelKind::Vintage1958B3
        | TonewheelModelKind::Clean1965A100
        | TonewheelModelKind::MellowC3 => PlannerTonewheelTemperament::VintageGearRatio,
    }
}

#[must_use]
pub const fn map_rotary_speed_to_planner(speed: RotarySpeedMode) -> PlannerRotarySpeed {
    match speed {
        RotarySpeedMode::BrakeStop => PlannerRotarySpeed::BrakeStop,
        RotarySpeedMode::ChoraleSlow => PlannerRotarySpeed::ChoraleSlow,
        RotarySpeedMode::TremoloFast => PlannerRotarySpeed::TremoloFast,
    }
}

#[must_use]
pub const fn map_planner_speed_to_model(speed: PlannerRotarySpeed) -> RotarySpeedMode {
    match speed {
        PlannerRotarySpeed::BrakeStop => RotarySpeedMode::BrakeStop,
        PlannerRotarySpeed::ChoraleSlow => RotarySpeedMode::ChoraleSlow,
        PlannerRotarySpeed::TremoloFast => RotarySpeedMode::TremoloFast,
    }
}

#[must_use]
pub const fn map_planner_scanner_to_model(mode: PlannerScannerMode) -> ScannerVibratoMode {
    match mode {
        PlannerScannerMode::Off => ScannerVibratoMode::Off,
        PlannerScannerMode::Vibrato1 => ScannerVibratoMode::Vibrato1,
        PlannerScannerMode::Vibrato2 => ScannerVibratoMode::Vibrato2,
        PlannerScannerMode::Vibrato3 => ScannerVibratoMode::Vibrato3,
        PlannerScannerMode::Chorus1 => ScannerVibratoMode::Chorus1,
        PlannerScannerMode::Chorus2 => ScannerVibratoMode::Chorus2,
        PlannerScannerMode::Chorus3 => ScannerVibratoMode::Chorus3,
    }
}

#[must_use]
pub fn find_commercial_preset(preset_id: u16) -> Option<&'static CommercialOrganPreset> {
    commercial_organ_presets()
        .iter()
        .find(|preset| preset.id == preset_id)
}

pub fn apply_commercial_preset_to_engine(
    engine: &mut OrganEngineState,
    preset_id: u16,
) -> Option<&'static CommercialOrganPreset> {
    let preset = find_commercial_preset(preset_id)?;
    engine.active_preset_id = preset.id;
    engine.tonewheel_model = match preset.temperament {
        PlannerTonewheelTemperament::VintageGearRatio => TonewheelModelKind::Vintage1958B3,
        PlannerTonewheelTemperament::ModernEqual => TonewheelModelKind::StudioModernEqual,
    };
    engine.upper_drawbars = preset.upper_drawbars;
    engine.lower_drawbars = preset.lower_drawbars;
    engine.pedal_drawbars = preset.pedal_drawbars;
    engine.percussion.enabled = preset.percussion_enabled;
    engine.percussion.harmonic = if preset.percussion_third {
        PercussionHarmonic::Third
    } else {
        PercussionHarmonic::Second
    };
    engine.percussion.fast_decay = preset.percussion_fast;
    engine.percussion.soft_volume = preset.percussion_soft;
    engine.scanner_mode = map_planner_scanner_to_model(preset.scanner_mode);
    engine.scanner_upper_enabled = engine.scanner_mode != ScannerVibratoMode::Off;
    engine.rotary.speed_mode = map_planner_speed_to_model(preset.rotary_speed);
    engine.key_click_level = preset.key_click_level;
    engine.tonewheel_leakage = preset.tonewheel_leakage;
    engine.tube_drive_db = preset.tube_drive_db;
    engine.rotary.mic_angle_deg = preset.mic_angle_deg;
    engine.rotary.wet_mix = preset.wet_mix;
    engine.sanitize();
    Some(preset)
}

pub fn apply_commercial_preset_to_studio(
    studio: &mut OrganStudioState,
    preset_id: u16,
) -> Option<&'static CommercialOrganPreset> {
    apply_commercial_preset_to_engine(studio.active_engine_mut(), preset_id)
}

#[must_use]
pub fn evaluate_studio_tonewheel_table(
    engine: &OrganEngineState,
) -> [TonewheelSpec; PLANNER_TONEWHEEL_COUNT] {
    compute_tonewheel_table(map_tonewheel_model_to_temperament(engine.tonewheel_model))
}

#[must_use]
pub fn evaluate_studio_key_drawbar_wheels(
    engine: &OrganEngineState,
    manual: OrganManualKind,
    midi_note: u8,
) -> [DrawbarWheelMapping; PLANNER_DRAWBAR_COUNT] {
    let drawbars = match manual {
        OrganManualKind::Upper => engine.upper_drawbars,
        OrganManualKind::Lower => engine.lower_drawbars,
        OrganManualKind::Pedal => [
            engine.pedal_drawbars[0],
            0,
            engine.pedal_drawbars[1],
            0,
            0,
            0,
            0,
            0,
            0,
        ],
    };
    map_key_drawbar_wheels(midi_note, drawbars)
}

#[must_use]
pub fn predict_studio_rotary_kinematics(
    engine: &OrganEngineState,
    initial_horn_rpm: f32,
    initial_drum_rpm: f32,
    horizon_sec: f32,
) -> RotaryKinematicsPlan {
    let rotary = &engine.rotary;
    let target = map_rotary_speed_to_planner(rotary.speed_mode);
    let horn_tau = match rotary.speed_mode {
        RotarySpeedMode::TremoloFast => rotary.horn_accel_sec,
        RotarySpeedMode::ChoraleSlow | RotarySpeedMode::BrakeStop => rotary.horn_decel_sec,
    };
    let drum_tau = match rotary.speed_mode {
        RotarySpeedMode::TremoloFast => rotary.drum_accel_sec,
        RotarySpeedMode::ChoraleSlow | RotarySpeedMode::BrakeStop => rotary.drum_decel_sec,
    };
    predict_rotary_kinematics(
        initial_horn_rpm,
        initial_drum_rpm,
        target,
        rotary.horn_slow_rpm,
        rotary.horn_fast_rpm,
        rotary.drum_slow_rpm,
        rotary.drum_fast_rpm,
        horn_tau,
        drum_tau,
        horizon_sec,
    )
}

#[must_use]
pub fn evaluate_studio_tube_crossover_curves(engine: &OrganEngineState) -> TubeCrossoverCurves {
    evaluate_tube_crossover_curves(engine.tube_drive_db, engine.rotary.crossover_hz)
}

#[must_use]
pub fn showcase_organ_studio_state() -> OrganStudioState {
    let mut state = OrganStudioState {
        schema_version: ORGAN_SCHEMA_VERSION,
        active_slot: AbSlot::SlotA,
        slot_a: OrganEngineState::default(),
        slot_b: OrganEngineState::default(),
        active_manual: OrganManualKind::Upper,
        selected_drawbar: 2,
    };
    let _ = apply_commercial_preset_to_engine(&mut state.slot_a, 4);
    state.slot_a.upper_drawbars = [8, 8, 8, 6, 4, 5, 3, 2, 6];
    state.slot_a.rotary.model = RotaryCabinetModel::Classic122Wood;
    state.slot_a.rotary.speed_mode = RotarySpeedMode::TremoloFast;
    state.slot_a.rotary.crossover_hz = 800.0;
    state.slot_a.rotary.mic_angle_deg = 120.0;
    state.slot_a.tube_drive_db = 12.5;
    state.slot_a.key_click_level = 0.56;
    state.slot_a.tonewheel_leakage = 0.32;
    state.slot_a.scanner_mode = ScannerVibratoMode::Chorus3;
    state.slot_a.scanner_upper_enabled = true;
    state.slot_a.scanner_lower_enabled = true;
    state.slot_a.sanitize();

    let _ = apply_commercial_preset_to_engine(&mut state.slot_b, 0);
    state.slot_b.sanitize();
    state
}
