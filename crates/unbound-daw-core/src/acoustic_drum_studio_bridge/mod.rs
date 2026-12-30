use crate::acoustic_drum_model::{
    ACDRUM_EXTRA_FIELD_KEY, ACDRUM_PIECE_COUNT, ACDRUM_SCHEMA_VERSION, AbSlot,
    AcousticDrumEngineState, AcousticDrumModelError, AcousticDrumStudioState, DrumPieceId,
    RoomProfileKind, ShellMaterialKind, load_from_extra_fields, save_to_extra_fields,
    validate_geometry,
};
use crate::acoustic_drum_planner::{
    ACDRUM_PRESET_COUNT, ACDRUM_SPECTRUM_POINTS, CommercialDrumPreset, ModalSpectrumPoint,
    StudioPropagationPlan, commercial_acdrum_presets, evaluate_drum_modal_spectrum_64,
    find_acdrum_preset, solve_studio_mic_propagation,
};
use crate::model::Project;

pub const DEFAULT_PLANNER_SAMPLE_RATE_HZ: f32 = 48_000.0;

#[must_use]
pub const fn shell_material_index(material: ShellMaterialKind) -> u8 {
    match material {
        ShellMaterialKind::Maple => 0,
        ShellMaterialKind::Birch => 1,
        ShellMaterialKind::Mahogany => 2,
        ShellMaterialKind::Brass => 3,
        ShellMaterialKind::Steel => 4,
    }
}

#[must_use]
pub const fn shell_material_from_index(idx: u8) -> ShellMaterialKind {
    match idx {
        0 => ShellMaterialKind::Maple,
        1 => ShellMaterialKind::Birch,
        2 => ShellMaterialKind::Mahogany,
        3 => ShellMaterialKind::Brass,
        _ => ShellMaterialKind::Steel,
    }
}

#[must_use]
pub const fn room_profile_index(profile: RoomProfileKind) -> u8 {
    match profile {
        RoomProfileKind::DryBooth => 0,
        RoomProfileKind::WoodStudio => 1,
        RoomProfileKind::StoneLiveRoom => 2,
        RoomProfileKind::ConcertHall => 3,
    }
}

#[must_use]
pub const fn room_profile_from_index(idx: u8) -> RoomProfileKind {
    match idx {
        0 => RoomProfileKind::DryBooth,
        1 => RoomProfileKind::WoodStudio,
        2 => RoomProfileKind::StoneLiveRoom,
        _ => RoomProfileKind::ConcertHall,
    }
}

#[must_use]
pub const fn is_cymbal_piece(piece: DrumPieceId) -> bool {
    matches!(
        piece,
        DrumPieceId::HiHat | DrumPieceId::Crash | DrumPieceId::Ride
    )
}

#[must_use]
pub const fn gm_midi_note_to_drum_piece(midi_note: u8) -> Option<(DrumPieceId, Option<f32>)> {
    match midi_note {
        35 | 36 => Some((DrumPieceId::Kick, None)),
        37 | 38 | 40 => Some((DrumPieceId::Snare, None)),
        42 => Some((DrumPieceId::HiHat, Some(0.08))),
        44 => Some((DrumPieceId::HiHat, Some(0.05))),
        46 => Some((DrumPieceId::HiHat, Some(0.90))),
        48 | 50 => Some((DrumPieceId::HighTom, None)),
        45 | 47 => Some((DrumPieceId::MidTom, None)),
        41 | 43 => Some((DrumPieceId::FloorTom, None)),
        49 | 52 | 55 | 57 => Some((DrumPieceId::Crash, None)),
        51 | 53 | 59 => Some((DrumPieceId::Ride, None)),
        _ => None,
    }
}

pub fn validate_acoustic_drum_studio_state(
    state: &AcousticDrumStudioState,
) -> Result<(), AcousticDrumModelError> {
    if state.schema_version != ACDRUM_SCHEMA_VERSION {
        return Err(AcousticDrumModelError::UnsupportedSchemaVersion {
            found: state.schema_version,
            expected: ACDRUM_SCHEMA_VERSION,
        });
    }
    validate_geometry(&state.slot_a.geometry)?;
    validate_geometry(&state.slot_b.geometry)?;
    Ok(())
}

pub fn load_project_acoustic_drum_studio(
    project: &Project,
) -> Result<Option<AcousticDrumStudioState>, AcousticDrumModelError> {
    load_from_extra_fields(&project.extra_fields)
}

#[must_use]
pub fn load_project_acoustic_drum_studio_or_default(project: &Project) -> AcousticDrumStudioState {
    match load_project_acoustic_drum_studio(project) {
        Ok(Some(state)) => state.sanitized(),
        Ok(None) | Err(_) => AcousticDrumStudioState::default_studio(),
    }
}

pub fn store_project_acoustic_drum_studio(
    project: &mut Project,
    state: &AcousticDrumStudioState,
) -> Result<(), AcousticDrumModelError> {
    validate_acoustic_drum_studio_state(state)?;
    save_to_extra_fields(&mut project.extra_fields, state)
}

pub fn store_project_acoustic_drum_studio_optional(
    project: &mut Project,
    state: Option<&AcousticDrumStudioState>,
) -> Result<(), AcousticDrumModelError> {
    match state {
        Some(value) => store_project_acoustic_drum_studio(project, value),
        None => {
            project.extra_fields.remove(ACDRUM_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

pub fn apply_commercial_preset_to_engine(
    engine: &mut AcousticDrumEngineState,
    preset: &CommercialDrumPreset,
) {
    let shell_material = shell_material_from_index(preset.shell_material_index);
    let room_profile = room_profile_from_index(preset.room_profile_index);

    for idx in 0..ACDRUM_PIECE_COUNT {
        if let Some(piece_id) = DrumPieceId::from_index(idx) {
            let piece = engine.piece_mut(piece_id);
            piece.tuning_hz = preset.tuning_hz[idx];
            if !is_cymbal_piece(piece_id) {
                piece.shell_material = shell_material;
            }
            piece.damping = preset.damping[idx];
            piece.strike_radius = preset.strike_radius[idx];
            if piece_id == DrumPieceId::Snare {
                piece.snare_wire_tension = preset.snare_wire_tension;
                piece.snare_sympathetic_gain = preset.snare_sympathetic_gain;
            }
        }
    }

    engine.geometry.overhead_height_m = preset.overhead_height_m;
    engine.geometry.overhead_spread_m = preset.overhead_spread_m;
    engine.geometry.room_distance_m = preset.room_distance_m;
    engine.geometry.room_width_m = preset.room_width_m;
    engine.geometry.room_profile = room_profile;
    engine.geometry.room_decay_s = match room_profile {
        RoomProfileKind::DryBooth => 0.35,
        RoomProfileKind::WoodStudio => 0.85,
        RoomProfileKind::StoneLiveRoom => 1.35,
        RoomProfileKind::ConcertHall => 2.10,
    };
    engine.global_bleed_scale = preset.global_bleed_scale;
    engine.master_drive = preset.master_drive;
}

pub fn apply_preset_by_id(state: &mut AcousticDrumStudioState, preset_id: &str) -> bool {
    let Some(preset) = find_acdrum_preset(preset_id) else {
        return false;
    };
    state.active_preset_id = preset.id.to_string();
    apply_commercial_preset_to_engine(state.active_engine_mut(), preset);
    *state = state.sanitized();
    true
}

pub fn apply_preset_by_index(state: &mut AcousticDrumStudioState, preset_index: usize) -> bool {
    let presets = commercial_acdrum_presets();
    if presets.is_empty() {
        return false;
    }
    let idx = preset_index % ACDRUM_PRESET_COUNT.min(presets.len());
    let Some(preset) = presets.get(idx) else {
        return false;
    };
    state.active_preset_id = preset.id.to_string();
    apply_commercial_preset_to_engine(state.active_engine_mut(), preset);
    *state = state.sanitized();
    true
}

#[must_use]
pub fn active_preset_index(state: &AcousticDrumStudioState) -> usize {
    let presets = commercial_acdrum_presets();
    presets
        .iter()
        .position(|preset| preset.id == state.active_preset_id)
        .unwrap_or(0)
}

#[must_use]
pub fn plan_studio_propagation(
    engine: &AcousticDrumEngineState,
    sample_rate_hz: f32,
) -> StudioPropagationPlan {
    let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
        sample_rate_hz
    } else {
        DEFAULT_PLANNER_SAMPLE_RATE_HZ
    };
    solve_studio_mic_propagation(
        engine.geometry.overhead_height_m,
        engine.geometry.overhead_spread_m,
        engine.geometry.room_distance_m,
        engine.geometry.room_width_m,
        room_profile_index(engine.geometry.room_profile),
        engine.global_bleed_scale,
        sr,
    )
}

#[must_use]
pub fn evaluate_piece_modal_spectrum(
    engine: &AcousticDrumEngineState,
    piece_id: DrumPieceId,
) -> [ModalSpectrumPoint; ACDRUM_SPECTRUM_POINTS] {
    let piece = engine.piece(piece_id);
    evaluate_drum_modal_spectrum_64(
        piece.tuning_hz,
        shell_material_index(piece.shell_material),
        piece.damping,
        piece.strike_radius,
        is_cymbal_piece(piece_id),
    )
}

#[must_use]
pub fn showcase_acoustic_drum_studio_state() -> AcousticDrumStudioState {
    let mut state = AcousticDrumStudioState::default_studio();
    state.active_slot = AbSlot::SlotA;
    state.selected_piece = DrumPieceId::Snare;
    let _ = apply_preset_by_index(&mut state, 0);
    state.switch_slot(AbSlot::SlotB);
    let _ = apply_preset_by_index(&mut state, 4);
    state.switch_slot(AbSlot::SlotA);
    state.sanitized()
}
