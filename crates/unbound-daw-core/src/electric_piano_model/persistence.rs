use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::types::{
    ElectricPianoModelError, ElectricPianoStudioState, PersistedElectricPianoEnvelope,
};
use super::{EPNO_EXTRA_FIELD_KEY, EPNO_SCHEMA_VERSION};

impl ElectricPianoStudioState {
    pub fn to_envelope(&self) -> Result<PersistedElectricPianoEnvelope, ElectricPianoModelError> {
        self.validate()?;
        let mut canonical = self.clone();
        canonical.sanitize();
        let payload_canonical_json = serde_json::to_string(&canonical)
            .map_err(|err| ElectricPianoModelError::SerializationFailed(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedElectricPianoEnvelope {
            schema_version: EPNO_SCHEMA_VERSION,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(
        envelope: &PersistedElectricPianoEnvelope,
    ) -> Result<Self, ElectricPianoModelError> {
        if envelope.schema_version != EPNO_SCHEMA_VERSION {
            return Err(ElectricPianoModelError::UnsupportedSchemaVersion(
                envelope.schema_version,
            ));
        }
        let actual = fnv1a_64(envelope.payload_canonical_json.as_bytes());
        if actual != envelope.fnv1a_checksum {
            return Err(ElectricPianoModelError::ChecksumMismatch {
                expected: envelope.fnv1a_checksum,
                actual,
            });
        }
        let state: Self = serde_json::from_str(&envelope.payload_canonical_json)
            .map_err(|_| ElectricPianoModelError::InvalidEnvelopeFormat)?;
        state.validate()?;
        Ok(state)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), ElectricPianoModelError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(&envelope)
            .map_err(|err| ElectricPianoModelError::SerializationFailed(err.to_string()))?;
        project
            .extra_fields
            .insert(EPNO_EXTRA_FIELD_KEY.to_owned(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, ElectricPianoModelError> {
        let Some(value) = project.extra_fields.get(EPNO_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedElectricPianoEnvelope = serde_json::from_value(value.clone())
            .map_err(|_| ElectricPianoModelError::InvalidEnvelopeFormat)?;
        Self::from_envelope(&envelope).map(Some)
    }
}
