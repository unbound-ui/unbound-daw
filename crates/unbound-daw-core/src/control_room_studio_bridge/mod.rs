use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::control_room::{
    CONTROL_ROOM_EXTENSION_KEY, CONTROL_ROOM_SCHEMA_VERSION, ControlRoomError, CrossfeedPreset,
    KScaleMode, MonitorControllerState, MonitorSlotId, SpeakerSimProfile,
    load_project_control_room, store_project_control_room,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlRoomHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub active_slot_index: u8,
    pub k_scale_code: String,
    pub fnv1a_checksum: u64,
    pub error_message: Option<String>,
}

const fn k_scale_code(scale: KScaleMode) -> &'static str {
    match scale {
        KScaleMode::K12 => "k12",
        KScaleMode::K14 => "k14",
        KScaleMode::K20 => "k20",
    }
}

const fn slot_index(slot: MonitorSlotId) -> u8 {
    match slot {
        MonitorSlotId::SpeakerA => 0,
        MonitorSlotId::SpeakerB => 1,
        MonitorSlotId::SpeakerC => 2,
        MonitorSlotId::Headphones => 3,
    }
}

pub fn compute_control_room_checksum(
    state: &MonitorControllerState,
) -> Result<u64, ControlRoomError> {
    state.validate()?;
    let payload =
        serde_json::to_string(state).map_err(|err| ControlRoomError::SerializationError {
            reason: err.to_string(),
        })?;
    Ok(fnv1a_64(payload.as_bytes()))
}

pub fn load_project_control_room_state(
    project: &Project,
) -> Result<Option<MonitorControllerState>, ControlRoomError> {
    if !project
        .extra_fields
        .contains_key(CONTROL_ROOM_EXTENSION_KEY)
    {
        return Ok(None);
    }
    load_project_control_room(project).map(Some)
}

#[must_use]
pub fn load_project_control_room_state_with_fallback(
    project: &Project,
) -> (MonitorControllerState, Option<ControlRoomError>) {
    match load_project_control_room_state(project) {
        Ok(Some(state)) => (state, None),
        Ok(None) => (MonitorControllerState::default(), None),
        Err(err) => (MonitorControllerState::default(), Some(err)),
    }
}

pub fn save_project_control_room_state(
    project: &mut Project,
    state: &MonitorControllerState,
) -> Result<u64, ControlRoomError> {
    state.validate()?;
    let checksum = compute_control_room_checksum(state)?;
    store_project_control_room(project, state)?;
    Ok(checksum)
}

pub fn store_project_control_room_optional(
    project: &mut Project,
    state: Option<&MonitorControllerState>,
) -> Result<(), ControlRoomError> {
    match state {
        Some(cfg) => {
            cfg.validate()?;
            store_project_control_room(project, cfg)
        }
        None => {
            project.extra_fields.remove(CONTROL_ROOM_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn project_control_room_checksum(project: &Project) -> Result<Option<u64>, ControlRoomError> {
    match load_project_control_room_state(project)? {
        Some(state) => Ok(Some(compute_control_room_checksum(&state)?)),
        None => Ok(None),
    }
}

#[must_use]
pub fn control_room_health_check(project: &Project) -> ControlRoomHealthReport {
    let present_in_project = project
        .extra_fields
        .contains_key(CONTROL_ROOM_EXTENSION_KEY);
    match load_project_control_room_state(project) {
        Ok(Some(state)) => {
            let checksum = compute_control_room_checksum(&state).unwrap_or(0);
            ControlRoomHealthReport {
                valid: checksum != 0,
                present_in_project,
                extra_key: CONTROL_ROOM_EXTENSION_KEY.to_owned(),
                schema_version: CONTROL_ROOM_SCHEMA_VERSION,
                active_slot_index: slot_index(state.active_slot),
                k_scale_code: k_scale_code(state.k_scale).to_owned(),
                fnv1a_checksum: checksum,
                error_message: None,
            }
        }
        Ok(None) => ControlRoomHealthReport {
            valid: true,
            present_in_project: false,
            extra_key: CONTROL_ROOM_EXTENSION_KEY.to_owned(),
            schema_version: CONTROL_ROOM_SCHEMA_VERSION,
            active_slot_index: 0,
            k_scale_code: k_scale_code(KScaleMode::K14).to_owned(),
            fnv1a_checksum: 0,
            error_message: None,
        },
        Err(err) => ControlRoomHealthReport {
            valid: false,
            present_in_project,
            extra_key: CONTROL_ROOM_EXTENSION_KEY.to_owned(),
            schema_version: CONTROL_ROOM_SCHEMA_VERSION,
            active_slot_index: 0,
            k_scale_code: k_scale_code(KScaleMode::K14).to_owned(),
            fnv1a_checksum: 0,
            error_message: Some(err.to_string()),
        },
    }
}

#[must_use]
pub fn showcase_control_room_state() -> MonitorControllerState {
    let mut state = MonitorControllerState {
        active_slot: MonitorSlotId::SpeakerA,
        master_level_db: -6.0,
        dim_amount_db: -20.0,
        k_scale: KScaleMode::K14,
        ..MonitorControllerState::default()
    };
    state
        .headphone_suite
        .apply_preset(CrossfeedPreset::StandardStudio);
    state.headphone_suite.speaker_sim = SpeakerSimProfile::NearfieldStudio;
    state.sanitized()
}
