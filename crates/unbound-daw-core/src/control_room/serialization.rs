use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::state_machine::MonitorControllerState;
use super::types::{CONTROL_ROOM_EXTENSION_KEY, CONTROL_ROOM_SCHEMA_VERSION, ControlRoomError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlRoomEnvelopeV1 {
    pub schema_version: u32,
    pub state: MonitorControllerState,
    #[serde(flatten)]
    pub unknown_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for ControlRoomEnvelopeV1 {
    fn default() -> Self {
        Self {
            schema_version: CONTROL_ROOM_SCHEMA_VERSION,
            state: MonitorControllerState::default(),
            unknown_fields: BTreeMap::new(),
        }
    }
}

impl ControlRoomEnvelopeV1 {
    #[must_use]
    pub fn from_state(state: &MonitorControllerState) -> Self {
        Self {
            schema_version: CONTROL_ROOM_SCHEMA_VERSION,
            state: state.sanitized(),
            unknown_fields: BTreeMap::new(),
        }
    }
}

pub fn encode_control_room_json(
    state: &MonitorControllerState,
) -> Result<String, ControlRoomError> {
    let envelope = ControlRoomEnvelopeV1::from_state(state);
    serde_json::to_string(&envelope).map_err(|err| ControlRoomError::SerializationError {
        reason: err.to_string(),
    })
}

pub fn encode_control_room_value(
    state: &MonitorControllerState,
) -> Result<serde_json::Value, ControlRoomError> {
    let envelope = ControlRoomEnvelopeV1::from_state(state);
    serde_json::to_value(&envelope).map_err(|err| ControlRoomError::SerializationError {
        reason: err.to_string(),
    })
}

pub fn decode_control_room_json(raw: &str) -> Result<MonitorControllerState, ControlRoomError> {
    let envelope: ControlRoomEnvelopeV1 =
        serde_json::from_str(raw).map_err(|err| ControlRoomError::DeserializationError {
            reason: err.to_string(),
        })?;
    validate_and_sanitize_envelope(envelope)
}

pub fn decode_control_room_value(
    value: &serde_json::Value,
) -> Result<MonitorControllerState, ControlRoomError> {
    let envelope: ControlRoomEnvelopeV1 = serde_json::from_value(value.clone()).map_err(|err| {
        ControlRoomError::DeserializationError {
            reason: err.to_string(),
        }
    })?;
    validate_and_sanitize_envelope(envelope)
}

#[must_use]
pub fn decode_control_room_json_lenient(raw: &str) -> (MonitorControllerState, bool) {
    match decode_control_room_json(raw) {
        Ok(state) => (state, false),
        Err(_) => (MonitorControllerState::default(), true),
    }
}

pub fn load_project_control_room(
    project: &Project,
) -> Result<MonitorControllerState, ControlRoomError> {
    let Some(raw) = project.extra_fields.get(CONTROL_ROOM_EXTENSION_KEY) else {
        return Ok(MonitorControllerState::default());
    };
    decode_control_room_value(raw)
}

pub fn store_project_control_room(
    project: &mut Project,
    state: &MonitorControllerState,
) -> Result<(), ControlRoomError> {
    state.validate()?;
    let value = encode_control_room_value(state)?;
    project
        .extra_fields
        .insert(CONTROL_ROOM_EXTENSION_KEY.to_string(), value);
    Ok(())
}

fn validate_and_sanitize_envelope(
    envelope: ControlRoomEnvelopeV1,
) -> Result<MonitorControllerState, ControlRoomError> {
    if envelope.schema_version == 0 || envelope.schema_version > CONTROL_ROOM_SCHEMA_VERSION {
        return Err(ControlRoomError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            supported: CONTROL_ROOM_SCHEMA_VERSION,
        });
    }
    Ok(envelope.state.sanitized())
}
