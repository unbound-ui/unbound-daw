use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::model::{PerspectiveError, WorkspacePerspectiveState};

pub const WORKSPACE_PERSPECTIVE_EXTENSION_KEY: &str = "workspace_perspective_v1";
pub const WORKSPACE_PERSPECTIVE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacePerspectiveEnvelope {
    pub schema_version: u32,
    pub checksum_fnv1a_64: String,
    pub state: WorkspacePerspectiveState,
}

#[derive(Serialize)]
struct CanonicalPerspectivePayload<'a> {
    schema_version: u32,
    state: &'a WorkspacePerspectiveState,
}

pub fn compute_workspace_perspective_checksum_u64(
    schema_version: u32,
    state: &WorkspacePerspectiveState,
) -> Result<u64, PerspectiveError> {
    let normalized = state.normalized();
    let payload = CanonicalPerspectivePayload {
        schema_version,
        state: &normalized,
    };
    let canonical =
        serde_json::to_string(&payload).map_err(|err| PerspectiveError::Serialization {
            message: err.to_string(),
        })?;
    Ok(fnv1a_64(canonical.as_bytes()))
}

pub fn compute_workspace_perspective_checksum_hex(
    schema_version: u32,
    state: &WorkspacePerspectiveState,
) -> Result<String, PerspectiveError> {
    let hash = compute_workspace_perspective_checksum_u64(schema_version, state)?;
    Ok(format!("{hash:016x}"))
}

pub fn build_workspace_perspective_envelope(
    state: &WorkspacePerspectiveState,
) -> Result<WorkspacePerspectiveEnvelope, PerspectiveError> {
    let normalized = state.normalized();
    let checksum_fnv1a_64 = compute_workspace_perspective_checksum_hex(
        WORKSPACE_PERSPECTIVE_SCHEMA_VERSION,
        &normalized,
    )?;
    Ok(WorkspacePerspectiveEnvelope {
        schema_version: WORKSPACE_PERSPECTIVE_SCHEMA_VERSION,
        checksum_fnv1a_64,
        state: normalized,
    })
}

pub fn encode_workspace_perspective_json(
    state: &WorkspacePerspectiveState,
) -> Result<String, PerspectiveError> {
    let envelope = build_workspace_perspective_envelope(state)?;
    serde_json::to_string(&envelope).map_err(|err| PerspectiveError::Serialization {
        message: err.to_string(),
    })
}

pub fn decode_workspace_perspective_json(
    raw: &str,
) -> Result<WorkspacePerspectiveState, PerspectiveError> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| PerspectiveError::Deserialization {
            message: err.to_string(),
        })?;
    decode_workspace_perspective_value(&value)
}

pub fn decode_workspace_perspective_value(
    value: &serde_json::Value,
) -> Result<WorkspacePerspectiveState, PerspectiveError> {
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(PerspectiveError::MissingField {
            field: "schema_version",
        })?;
    let found = u32::try_from(version).unwrap_or(u32::MAX);
    if found != WORKSPACE_PERSPECTIVE_SCHEMA_VERSION {
        return Err(PerspectiveError::UnsupportedSchemaVersion {
            found,
            expected: WORKSPACE_PERSPECTIVE_SCHEMA_VERSION,
        });
    }

    let envelope: WorkspacePerspectiveEnvelope =
        serde_json::from_value(value.clone()).map_err(|err| PerspectiveError::Deserialization {
            message: err.to_string(),
        })?;

    let actual =
        compute_workspace_perspective_checksum_hex(envelope.schema_version, &envelope.state)?;
    if actual != envelope.checksum_fnv1a_64 {
        return Err(PerspectiveError::ChecksumMismatch {
            expected: envelope.checksum_fnv1a_64,
            actual,
        });
    }
    Ok(envelope.state.normalized())
}

pub fn save_workspace_perspective_to_project(
    project: &mut Project,
    state: &WorkspacePerspectiveState,
) -> Result<String, PerspectiveError> {
    let envelope = build_workspace_perspective_envelope(state)?;
    let value = serde_json::to_value(&envelope).map_err(|err| PerspectiveError::Serialization {
        message: err.to_string(),
    })?;
    project
        .extra_fields
        .insert(WORKSPACE_PERSPECTIVE_EXTENSION_KEY.to_owned(), value);
    Ok(envelope.checksum_fnv1a_64)
}

pub fn load_workspace_perspective_from_project(
    project: &Project,
) -> Result<Option<WorkspacePerspectiveState>, PerspectiveError> {
    let Some(value) = project
        .extra_fields
        .get(WORKSPACE_PERSPECTIVE_EXTENSION_KEY)
    else {
        return Ok(None);
    };
    decode_workspace_perspective_value(value).map(Some)
}

#[must_use]
pub fn load_workspace_perspective_or_default(project: &Project) -> WorkspacePerspectiveState {
    match load_workspace_perspective_from_project(project) {
        Ok(Some(state)) => state,
        Ok(None) | Err(_) => WorkspacePerspectiveState::default(),
    }
}
