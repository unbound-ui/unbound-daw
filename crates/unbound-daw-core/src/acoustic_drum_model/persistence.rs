use std::collections::BTreeMap;

use crate::acoustic_drum_model::types::{
    ACDRUM_EXTRA_FIELD_KEY, ACDRUM_SCHEMA_VERSION, AcousticDrumModelError, AcousticDrumStudioState,
    PersistedAcousticDrumEnvelope,
};
use crate::acoustic_drum_model::validation::validate_geometry;
use crate::autosave::fnv1a_64;

pub fn encode_envelope(
    state: &AcousticDrumStudioState,
) -> Result<PersistedAcousticDrumEnvelope, AcousticDrumModelError> {
    if state.schema_version != ACDRUM_SCHEMA_VERSION {
        return Err(AcousticDrumModelError::UnsupportedSchemaVersion {
            found: state.schema_version,
            expected: ACDRUM_SCHEMA_VERSION,
        });
    }
    validate_geometry(&state.slot_a.geometry)?;
    validate_geometry(&state.slot_b.geometry)?;
    let normalized = state.sanitized();
    let payload_json = serde_json::to_string(&normalized)
        .map_err(|err| AcousticDrumModelError::InvalidJson(err.to_string()))?;
    let checksum_fnv1a = fnv1a_64(payload_json.as_bytes());
    Ok(PersistedAcousticDrumEnvelope {
        schema_version: ACDRUM_SCHEMA_VERSION,
        checksum_fnv1a,
        payload_json,
    })
}

pub fn decode_envelope(
    envelope: &PersistedAcousticDrumEnvelope,
) -> Result<AcousticDrumStudioState, AcousticDrumModelError> {
    if envelope.schema_version != ACDRUM_SCHEMA_VERSION {
        return Err(AcousticDrumModelError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: ACDRUM_SCHEMA_VERSION,
        });
    }
    let actual = fnv1a_64(envelope.payload_json.as_bytes());
    if actual != envelope.checksum_fnv1a {
        return Err(AcousticDrumModelError::ChecksumMismatch {
            expected: envelope.checksum_fnv1a,
            actual,
        });
    }
    let state: AcousticDrumStudioState = serde_json::from_str(&envelope.payload_json)
        .map_err(|err| AcousticDrumModelError::InvalidJson(err.to_string()))?;
    if state.schema_version != ACDRUM_SCHEMA_VERSION {
        return Err(AcousticDrumModelError::UnsupportedSchemaVersion {
            found: state.schema_version,
            expected: ACDRUM_SCHEMA_VERSION,
        });
    }
    validate_geometry(&state.slot_a.geometry)?;
    validate_geometry(&state.slot_b.geometry)?;
    Ok(state.sanitized())
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    state: &AcousticDrumStudioState,
) -> Result<(), AcousticDrumModelError> {
    let envelope = encode_envelope(state)?;
    let value = serde_json::to_value(envelope)
        .map_err(|err| AcousticDrumModelError::InvalidJson(err.to_string()))?;
    extra_fields.insert(ACDRUM_EXTRA_FIELD_KEY.to_string(), value);
    Ok(())
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<AcousticDrumStudioState>, AcousticDrumModelError> {
    let Some(value) = extra_fields.get(ACDRUM_EXTRA_FIELD_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedAcousticDrumEnvelope = serde_json::from_value(value.clone())
        .map_err(|err| AcousticDrumModelError::InvalidJson(err.to_string()))?;
    decode_envelope(&envelope).map(Some)
}
