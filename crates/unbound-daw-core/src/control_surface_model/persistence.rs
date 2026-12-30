use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::{
    CONTROL_SURFACE_EXTENSION_KEY, CONTROL_SURFACE_SCHEMA_VERSION, ControlSurfaceError,
    ControlSurfaceState,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlSurfaceEnvelope {
    pub schema_version: u32,
    pub checksum_fnv1a_64: String,
    pub state: ControlSurfaceState,
}

#[derive(Serialize)]
struct CanonicalStatePayload<'a> {
    schema_version: u32,
    state: &'a ControlSurfaceState,
}

pub fn compute_state_checksum_u64(
    schema_version: u32,
    state: &ControlSurfaceState,
) -> Result<u64, ControlSurfaceError> {
    let normalized = state.normalized();
    let payload = CanonicalStatePayload {
        schema_version,
        state: &normalized,
    };
    let canonical =
        serde_json::to_string(&payload).map_err(|err| ControlSurfaceError::Serialization {
            message: err.to_string(),
        })?;
    Ok(fnv1a_64(canonical.as_bytes()))
}

pub fn compute_state_checksum_hex(
    schema_version: u32,
    state: &ControlSurfaceState,
) -> Result<String, ControlSurfaceError> {
    let hash = compute_state_checksum_u64(schema_version, state)?;
    Ok(format!("{hash:016x}"))
}

pub fn build_envelope(
    state: &ControlSurfaceState,
) -> Result<ControlSurfaceEnvelope, ControlSurfaceError> {
    let normalized = state.normalized();
    normalized.validate()?;
    let checksum_fnv1a_64 =
        compute_state_checksum_hex(CONTROL_SURFACE_SCHEMA_VERSION, &normalized)?;
    Ok(ControlSurfaceEnvelope {
        schema_version: CONTROL_SURFACE_SCHEMA_VERSION,
        checksum_fnv1a_64,
        state: normalized,
    })
}

pub fn encode_preset_json(state: &ControlSurfaceState) -> Result<String, ControlSurfaceError> {
    let envelope = build_envelope(state)?;
    serde_json::to_string(&envelope).map_err(|err| ControlSurfaceError::Serialization {
        message: err.to_string(),
    })
}

pub fn decode_preset_json(raw: &str) -> Result<ControlSurfaceState, ControlSurfaceError> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| ControlSurfaceError::Deserialization {
            message: err.to_string(),
        })?;
    decode_envelope_value(&value)
}

pub fn decode_envelope_value(
    value: &serde_json::Value,
) -> Result<ControlSurfaceState, ControlSurfaceError> {
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(ControlSurfaceError::MissingSchemaVersion)?;
    let version_u32 =
        u32::try_from(version).map_err(|_| ControlSurfaceError::UnsupportedSchemaVersion {
            found: u32::MAX,
            max_supported: CONTROL_SURFACE_SCHEMA_VERSION,
        })?;
    if version_u32 == 0 || version_u32 > CONTROL_SURFACE_SCHEMA_VERSION {
        return Err(ControlSurfaceError::UnsupportedSchemaVersion {
            found: version_u32,
            max_supported: CONTROL_SURFACE_SCHEMA_VERSION,
        });
    }

    let envelope: ControlSurfaceEnvelope =
        serde_json::from_value(value.clone()).map_err(|err| {
            ControlSurfaceError::Deserialization {
                message: err.to_string(),
            }
        })?;

    let expected = compute_state_checksum_hex(envelope.schema_version, &envelope.state)?;
    if envelope.checksum_fnv1a_64 != expected {
        return Err(ControlSurfaceError::ChecksumMismatch {
            expected,
            actual: envelope.checksum_fnv1a_64,
        });
    }

    let normalized = envelope.state.normalized();
    normalized.validate()?;
    Ok(normalized)
}

pub fn save_control_surface_to_project(
    project: &mut Project,
    state: &ControlSurfaceState,
) -> Result<(), ControlSurfaceError> {
    let envelope = build_envelope(state)?;
    let value =
        serde_json::to_value(&envelope).map_err(|err| ControlSurfaceError::Serialization {
            message: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(CONTROL_SURFACE_EXTENSION_KEY.to_owned(), value);
    Ok(())
}

pub fn load_control_surface_from_project(
    project: &Project,
) -> Result<Option<ControlSurfaceState>, ControlSurfaceError> {
    let Some(value) = project.extra_fields.get(CONTROL_SURFACE_EXTENSION_KEY) else {
        return Ok(None);
    };
    decode_envelope_value(value).map(Some)
}
