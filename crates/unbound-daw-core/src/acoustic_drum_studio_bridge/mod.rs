use serde::{Deserialize, Serialize};

use crate::acoustic_drum_model::{
    ACDRUM_EXTRA_FIELD_KEY, ACDRUM_PIECE_COUNT, ACDRUM_SCHEMA_VERSION, AcousticDrumEngineState,
    AcousticDrumModelError, AcousticDrumStudioState, DrumPieceId, RoomProfileKind,
    ShellMaterialKind, encode_envelope, load_from_extra_fields, save_to_extra_fields,
    validate_geometry,
};
use crate::acoustic_drum_planner::{
    ACDRUM_PRESET_COUNT, ACDRUM_SPECTRUM_POINTS, CommercialDrumPreset, ModalSpectrumPoint,
    StudioPropagationPlan, commercial_acdrum_presets, evaluate_drum_modal_spectrum_64,
    find_acdrum_preset, solve_studio_mic_propagation,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcousticDrumExtensionHealth {
    pub extension_key: String,
    pub schema_version: u32,
    pub present: bool,
    pub checksum_valid: bool,
    pub active_preset_id: String,
    pub checksum_fnv1a: u64,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GmDrumMidiMapping {
    pub piece: DrumPieceId,
    pub hihat_openness_override: Option<f32>,
    pub choke_hihat: bool,
}

#[must_use]
pub const fn shell_material_from_index(index: u8) -> ShellMaterialKind {
    match index {
        0 => ShellMaterialKind::Maple,
        1 => ShellMaterialKind::Birch,
        2 => ShellMaterialKind::Mahogany,
        3 => ShellMaterialKind::Brass,
        _ => ShellMaterialKind::Steel,
    }
}

#[must_use]
pub const fn shell_material_to_index(material: ShellMaterialKind) -> u8 {
    match material {
        ShellMaterialKind::Maple => 0,
        ShellMaterialKind::Birch => 1,
        ShellMaterialKind::Mahogany => 2,
        ShellMaterialKind::Brass => 3,
        ShellMaterialKind::Steel => 4,
    }
}

#[must_use]
pub const fn room_profile_from_index(index: u8) -> RoomProfileKind {
    match index {
        0 => RoomProfileKind::DryBooth,
        1 => RoomProfileKind::WoodStudio,
        2 => RoomProfileKind::StoneLiveRoom,
        _ => RoomProfileKind::ConcertHall,
    }
}

#[must_use]
pub const fn room_profile_to_index(profile: RoomProfileKind) -> u8 {
    match profile {
        RoomProfileKind::DryBooth => 0,
        RoomProfileKind::WoodStudio => 1,
        RoomProfileKind::StoneLiveRoom => 2,
        RoomProfileKind::ConcertHall => 3,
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
pub const fn gm_midi_note_to_drum_piece(note: u8) -> Option<GmDrumMidiMapping> {
    match note {
        35 | 36 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::Kick,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        37 | 38 | 40 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::Snare,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        42 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::HiHat,
            hihat_openness_override: Some(0.05),
            choke_hihat: true,
        }),
        44 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::HiHat,
            hihat_openness_override: Some(0.02),
            choke_hihat: true,
        }),
        46 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::HiHat,
            hihat_openness_override: Some(0.85),
            choke_hihat: false,
        }),
        48 | 50 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::HighTom,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        45 | 47 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::MidTom,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        41 | 43 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::FloorTom,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        49 | 55 | 57 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::Crash,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        51 | 53 | 59 => Some(GmDrumMidiMapping {
            piece: DrumPieceId::Ride,
            hihat_openness_override: None,
            choke_hihat: false,
        }),
        _ => None,
    }
}

#[must_use]
pub fn preset_by_index_or_first(preset_index: usize) -> &'static CommercialDrumPreset {
    let bank = commercial_acdrum_presets();
    &bank[preset_index % ACDRUM_PRESET_COUNT]
}

#[must_use]
pub fn preset_index_by_id(preset_id: &str) -> usize {
    let bank = commercial_acdrum_presets();
    bank.iter()
        .position(|preset| preset.id == preset_id)
        .unwrap_or(0)
}

pub fn apply_preset_ref_to_engine(
    engine: &mut AcousticDrumEngineState,
    preset: &CommercialDrumPreset,
) {
    let material = shell_material_from_index(preset.shell_material_index);
    for idx in 0..ACDRUM_PIECE_COUNT {
        let piece = &mut engine.pieces[idx];
        piece.tuning_hz = preset.tuning_hz[idx];
        piece.damping = preset.damping[idx];
        piece.strike_radius = preset.strike_radius[idx];
        if !is_cymbal_piece(piece.piece_id) {
            piece.shell_material = material;
        }
        if piece.piece_id == DrumPieceId::Snare {
            piece.snare_wire_tension = preset.snare_wire_tension;
            piece.snare_sympathetic_gain = preset.snare_sympathetic_gain;
        }
    }
    engine.geometry.overhead_height_m = preset.overhead_height_m;
    engine.geometry.overhead_spread_m = preset.overhead_spread_m;
    engine.geometry.room_distance_m = preset.room_distance_m;
    engine.geometry.room_width_m = preset.room_width_m;
    engine.geometry.room_profile = room_profile_from_index(preset.room_profile_index);
    engine.global_bleed_scale = preset.global_bleed_scale;
    engine.master_drive = preset.master_drive;
}

pub fn apply_commercial_preset_to_engine(
    engine: &mut AcousticDrumEngineState,
    preset_id: &str,
) -> Result<&'static CommercialDrumPreset, AcousticDrumModelError> {
    let preset = find_acdrum_preset(preset_id).ok_or_else(|| {
        AcousticDrumModelError::InvalidJson(format!("unknown acoustic drum preset: {preset_id}"))
    })?;
    apply_preset_ref_to_engine(engine, preset);
    Ok(preset)
}

pub fn apply_commercial_preset_to_studio(
    studio: &mut AcousticDrumStudioState,
    preset_id: &str,
) -> Result<&'static CommercialDrumPreset, AcousticDrumModelError> {
    let preset = apply_commercial_preset_to_engine(studio.active_engine_mut(), preset_id)?;
    studio.active_preset_id = preset.id.to_owned();
    *studio = studio.sanitized();
    Ok(preset)
}

pub fn apply_commercial_preset_by_index_to_studio(
    studio: &mut AcousticDrumStudioState,
    preset_index: usize,
) -> &'static CommercialDrumPreset {
    let preset = preset_by_index_or_first(preset_index);
    apply_preset_ref_to_engine(studio.active_engine_mut(), preset);
    studio.active_preset_id = preset.id.to_owned();
    *studio = studio.sanitized();
    preset
}

#[must_use]
pub fn solve_propagation_for_studio(
    studio: &AcousticDrumStudioState,
    sample_rate_hz: f32,
) -> StudioPropagationPlan {
    let engine = studio.active_engine();
    let g = &engine.geometry;
    solve_studio_mic_propagation(
        g.overhead_height_m,
        g.overhead_spread_m,
        g.room_distance_m,
        g.room_width_m,
        room_profile_to_index(g.room_profile),
        engine.global_bleed_scale.clamp(0.0, 1.0),
        sample_rate_hz,
    )
}

#[must_use]
pub fn evaluate_piece_modal_spectrum(
    studio: &AcousticDrumStudioState,
    piece_id: DrumPieceId,
) -> [ModalSpectrumPoint; ACDRUM_SPECTRUM_POINTS] {
    let piece = studio.active_engine().piece(piece_id);
    evaluate_drum_modal_spectrum_64(
        piece.tuning_hz,
        shell_material_to_index(piece.shell_material),
        piece.damping,
        piece.strike_radius,
        is_cymbal_piece(piece_id),
    )
}

#[must_use]
pub fn evaluate_selected_piece_modal_spectrum(
    studio: &AcousticDrumStudioState,
) -> [ModalSpectrumPoint; ACDRUM_SPECTRUM_POINTS] {
    evaluate_piece_modal_spectrum(studio, studio.selected_piece)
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

pub fn save_and_verify_acoustic_drum_project(
    project: &mut Project,
    state: &AcousticDrumStudioState,
) -> Result<u64, AcousticDrumModelError> {
    validate_acoustic_drum_studio_state(state)?;
    let expected = encode_envelope(state)?;
    save_to_extra_fields(&mut project.extra_fields, state)?;
    let reloaded = load_from_extra_fields(&project.extra_fields)?
        .ok_or_else(|| AcousticDrumModelError::InvalidJson("missing persisted state".to_owned()))?;
    let actual = encode_envelope(&reloaded)?;
    if expected.checksum_fnv1a != actual.checksum_fnv1a {
        return Err(AcousticDrumModelError::ChecksumMismatch {
            expected: expected.checksum_fnv1a,
            actual: actual.checksum_fnv1a,
        });
    }
    Ok(actual.checksum_fnv1a)
}

pub fn load_or_default_acoustic_drum_project(
    project: &Project,
) -> Result<AcousticDrumStudioState, AcousticDrumModelError> {
    Ok(load_from_extra_fields(&project.extra_fields)?.unwrap_or_default())
}

pub fn store_project_acoustic_drum_optional(
    project: &mut Project,
    state: Option<&AcousticDrumStudioState>,
) -> Result<(), AcousticDrumModelError> {
    match state {
        Some(value) => save_to_extra_fields(&mut project.extra_fields, value),
        None => {
            project.extra_fields.remove(ACDRUM_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

#[must_use]
pub fn project_has_acoustic_drum_extension(project: &Project) -> bool {
    project.extra_fields.contains_key(ACDRUM_EXTRA_FIELD_KEY)
}

#[must_use]
pub fn acoustic_drum_health_check(project: &Project) -> AcousticDrumExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|k| k.as_str() != ACDRUM_EXTRA_FIELD_KEY)
        .cloned()
        .collect();

    if !project_has_acoustic_drum_extension(project) {
        return AcousticDrumExtensionHealth {
            extension_key: ACDRUM_EXTRA_FIELD_KEY.to_owned(),
            schema_version: ACDRUM_SCHEMA_VERSION,
            present: false,
            checksum_valid: true,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_from_extra_fields(&project.extra_fields) {
        Ok(Some(state)) => match encode_envelope(&state) {
            Ok(env) => AcousticDrumExtensionHealth {
                extension_key: ACDRUM_EXTRA_FIELD_KEY.to_owned(),
                schema_version: state.schema_version,
                present: true,
                checksum_valid: true,
                active_preset_id: state.active_preset_id,
                checksum_fnv1a: env.checksum_fnv1a,
                coexisting_other_keys,
                diagnostic: None,
            },
            Err(err) => AcousticDrumExtensionHealth {
                extension_key: ACDRUM_EXTRA_FIELD_KEY.to_owned(),
                schema_version: state.schema_version,
                present: true,
                checksum_valid: false,
                active_preset_id: state.active_preset_id,
                checksum_fnv1a: 0,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            },
        },
        Ok(None) => AcousticDrumExtensionHealth {
            extension_key: ACDRUM_EXTRA_FIELD_KEY.to_owned(),
            schema_version: ACDRUM_SCHEMA_VERSION,
            present: false,
            checksum_valid: true,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        },
        Err(err) => AcousticDrumExtensionHealth {
            extension_key: ACDRUM_EXTRA_FIELD_KEY.to_owned(),
            schema_version: ACDRUM_SCHEMA_VERSION,
            present: true,
            checksum_valid: false,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}
