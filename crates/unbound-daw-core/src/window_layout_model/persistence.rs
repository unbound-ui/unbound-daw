use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::{WindowLayoutError, WindowLayoutState};

pub const STUDIO_WINDOW_LAYOUT_EXTENSION_KEY: &str = "studio_window_layout_v1";
pub const STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowLayoutEnvelope {
    pub schema_version: u32,
    pub checksum_fnv1a_64: String,
    pub state: WindowLayoutState,
}

#[derive(Serialize)]
struct CanonicalLayoutPayload<'a> {
    schema_version: u32,
    state: &'a WindowLayoutState,
}

pub fn compute_layout_checksum_u64(
    schema_version: u32,
    state: &WindowLayoutState,
) -> Result<u64, WindowLayoutError> {
    let normalized = state.normalized();
    let payload = CanonicalLayoutPayload {
        schema_version,
        state: &normalized,
    };
    let canonical =
        serde_json::to_string(&payload).map_err(|err| WindowLayoutError::Serialization {
            message: err.to_string(),
        })?;
    Ok(fnv1a_64(canonical.as_bytes()))
}

pub fn compute_layout_checksum_hex(
    schema_version: u32,
    state: &WindowLayoutState,
) -> Result<String, WindowLayoutError> {
    let hash = compute_layout_checksum_u64(schema_version, state)?;
    Ok(format!("{hash:016x}"))
}

pub fn build_layout_envelope(
    state: &WindowLayoutState,
) -> Result<WindowLayoutEnvelope, WindowLayoutError> {
    let normalized = state.normalized();
    normalized.validate()?;
    let checksum_fnv1a_64 =
        compute_layout_checksum_hex(STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION, &normalized)?;
    Ok(WindowLayoutEnvelope {
        schema_version: STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION,
        checksum_fnv1a_64,
        state: normalized,
    })
}

pub fn encode_layout_json(state: &WindowLayoutState) -> Result<String, WindowLayoutError> {
    let envelope = build_layout_envelope(state)?;
    serde_json::to_string(&envelope).map_err(|err| WindowLayoutError::Serialization {
        message: err.to_string(),
    })
}

pub fn decode_layout_json(raw: &str) -> Result<WindowLayoutState, WindowLayoutError> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| WindowLayoutError::Deserialization {
            message: err.to_string(),
        })?;
    decode_layout_envelope_value(&value)
}

pub fn decode_layout_envelope_value(
    value: &serde_json::Value,
) -> Result<WindowLayoutState, WindowLayoutError> {
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(WindowLayoutError::MissingSchemaVersion)?;
    let version_u32 =
        u32::try_from(version).map_err(|_| WindowLayoutError::UnsupportedSchemaVersion {
            found: u32::MAX,
            max_supported: STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION,
        })?;
    if version_u32 == 0 || version_u32 > STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION {
        return Err(WindowLayoutError::UnsupportedSchemaVersion {
            found: version_u32,
            max_supported: STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION,
        });
    }

    let envelope: WindowLayoutEnvelope = serde_json::from_value(value.clone()).map_err(|err| {
        WindowLayoutError::Deserialization {
            message: err.to_string(),
        }
    })?;

    let expected = compute_layout_checksum_hex(envelope.schema_version, &envelope.state)?;
    if envelope.checksum_fnv1a_64 != expected {
        return Err(WindowLayoutError::ChecksumMismatch {
            expected,
            actual: envelope.checksum_fnv1a_64,
        });
    }

    let normalized = envelope.state.normalized();
    normalized.validate()?;
    Ok(normalized)
}

pub fn save_window_layout_to_project(
    project: &mut Project,
    state: &WindowLayoutState,
) -> Result<(), WindowLayoutError> {
    let envelope = build_layout_envelope(state)?;
    let value =
        serde_json::to_value(&envelope).map_err(|err| WindowLayoutError::Serialization {
            message: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(STUDIO_WINDOW_LAYOUT_EXTENSION_KEY.to_owned(), value);
    Ok(())
}

pub fn load_window_layout_from_project(
    project: &Project,
) -> Result<Option<WindowLayoutState>, WindowLayoutError> {
    let Some(value) = project.extra_fields.get(STUDIO_WINDOW_LAYOUT_EXTENSION_KEY) else {
        return Ok(None);
    };
    decode_layout_envelope_value(value).map(Some)
}
