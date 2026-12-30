use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::error::VocalHarmonyError;
use super::types::VocalHarmonyStudioState;

pub const VOCAL_HARMONY_SCHEMA_KEY: &str = "vocal_harmony_studio_v1";
pub const VOCAL_HARMONY_SCHEMA_VERSION: u32 = 1;

pub fn encode_vocal_harmony_json(
    state: &VocalHarmonyStudioState,
) -> Result<String, VocalHarmonyError> {
    let canonical = state.clamped();
    let value =
        serde_json::to_value(&canonical).map_err(|err| VocalHarmonyError::SerializationFailed {
            reason: err.to_string(),
        })?;
    serde_json::to_string(&value).map_err(|err| VocalHarmonyError::SerializationFailed {
        reason: err.to_string(),
    })
}

pub fn decode_vocal_harmony_json(raw: &str) -> Result<VocalHarmonyStudioState, VocalHarmonyError> {
    let mut state: VocalHarmonyStudioState =
        serde_json::from_str(raw).map_err(|err| VocalHarmonyError::DeserializationFailed {
            reason: err.to_string(),
        })?;
    if state.schema_version != VOCAL_HARMONY_SCHEMA_VERSION {
        return Err(VocalHarmonyError::UnsupportedSchemaVersion {
            version: state.schema_version,
        });
    }
    state.clamp_valid();
    Ok(state)
}

pub fn vocal_harmony_fingerprint(
    state: &VocalHarmonyStudioState,
) -> Result<u64, VocalHarmonyError> {
    let canonical_json = encode_vocal_harmony_json(state)?;
    Ok(fnv1a_64(canonical_json.as_bytes()))
}

pub fn save_vocal_harmony_to_project(
    project: &mut Project,
    state: &VocalHarmonyStudioState,
) -> Result<u64, VocalHarmonyError> {
    let canonical = state.clamped();
    let canonical_json = encode_vocal_harmony_json(&canonical)?;
    let fingerprint = fnv1a_64(canonical_json.as_bytes());
    let value: serde_json::Value = serde_json::from_str(&canonical_json).map_err(|err| {
        VocalHarmonyError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    project
        .extra_fields
        .insert(VOCAL_HARMONY_SCHEMA_KEY.to_string(), value);
    Ok(fingerprint)
}

pub fn load_vocal_harmony_from_project(
    project: &Project,
) -> Result<VocalHarmonyStudioState, VocalHarmonyError> {
    let Some(raw_value) = project.extra_fields.get(VOCAL_HARMONY_SCHEMA_KEY) else {
        return Ok(VocalHarmonyStudioState::default());
    };
    let mut state: VocalHarmonyStudioState =
        serde_json::from_value(raw_value.clone()).map_err(|err| {
            VocalHarmonyError::DeserializationFailed {
                reason: err.to_string(),
            }
        })?;
    if state.schema_version != VOCAL_HARMONY_SCHEMA_VERSION {
        return Err(VocalHarmonyError::UnsupportedSchemaVersion {
            version: state.schema_version,
        });
    }
    state.clamp_valid();
    Ok(state)
}
