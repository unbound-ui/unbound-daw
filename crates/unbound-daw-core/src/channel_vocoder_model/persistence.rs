use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::types::{PersistedVocoderEnvelope, VocoderModelError, VocoderStudioState};
use super::{VOCODER_EXTRA_FIELD_KEY, VOCODER_SCHEMA_VERSION};

impl VocoderStudioState {
    pub fn to_envelope(&self) -> Result<PersistedVocoderEnvelope, VocoderModelError> {
        self.validate()?;
        let mut canonical = self.clone();
        canonical.sanitize();
        let payload_canonical_json = serde_json::to_string(&canonical)
            .map_err(|err| VocoderModelError::InvalidJson(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedVocoderEnvelope {
            schema_version: VOCODER_SCHEMA_VERSION,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(envelope: &PersistedVocoderEnvelope) -> Result<Self, VocoderModelError> {
        if envelope.schema_version != VOCODER_SCHEMA_VERSION {
            return Err(VocoderModelError::UnsupportedSchemaVersion(
                envelope.schema_version,
            ));
        }
        let actual = fnv1a_64(envelope.payload_canonical_json.as_bytes());
        if actual != envelope.fnv1a_checksum {
            return Err(VocoderModelError::ChecksumMismatch {
                expected: envelope.fnv1a_checksum,
                actual,
            });
        }
        let state: Self = serde_json::from_str(&envelope.payload_canonical_json)
            .map_err(|err| VocoderModelError::InvalidJson(err.to_string()))?;
        state.validate()?;
        Ok(state)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), VocoderModelError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(&envelope)
            .map_err(|err| VocoderModelError::InvalidJson(err.to_string()))?;
        project
            .extra_fields
            .insert(VOCODER_EXTRA_FIELD_KEY.to_owned(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, VocoderModelError> {
        let Some(value) = project.extra_fields.get(VOCODER_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedVocoderEnvelope = serde_json::from_value(value.clone())
            .map_err(|err| VocoderModelError::InvalidJson(err.to_string()))?;
        Self::from_envelope(&envelope).map(Some)
    }
}
