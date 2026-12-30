use crate::analog_filterbank_model::types::{
    ANAFILT_EXTRA_FIELD_KEY, ANAFILT_SCHEMA_VERSION, AnalogFilterModelError,
    AnalogFilterbankStudioState, PersistedAnalogFilterEnvelope,
};
use crate::autosave::fnv1a_64;
use crate::model::Project;

impl AnalogFilterbankStudioState {
    pub fn to_envelope(&self) -> Result<PersistedAnalogFilterEnvelope, AnalogFilterModelError> {
        self.validate()?;
        let mut normalized = self.clone();
        normalized.normalize_zeros();
        let payload_canonical_json = serde_json::to_string(&normalized)
            .map_err(|err| AnalogFilterModelError::SerializationFailed(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedAnalogFilterEnvelope {
            schema_version: ANAFILT_SCHEMA_VERSION,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(
        env: &PersistedAnalogFilterEnvelope,
    ) -> Result<Self, AnalogFilterModelError> {
        if env.schema_version != ANAFILT_SCHEMA_VERSION {
            return Err(AnalogFilterModelError::UnsupportedSchemaVersion(
                env.schema_version,
            ));
        }
        let actual = fnv1a_64(env.payload_canonical_json.as_bytes());
        if actual != env.fnv1a_checksum {
            return Err(AnalogFilterModelError::ChecksumMismatch {
                expected: env.fnv1a_checksum,
                actual,
            });
        }
        let state: Self = serde_json::from_str(&env.payload_canonical_json)
            .map_err(|_| AnalogFilterModelError::InvalidEnvelopeFormat)?;
        state.validate()?;
        Ok(state)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), AnalogFilterModelError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(envelope)
            .map_err(|err| AnalogFilterModelError::SerializationFailed(err.to_string()))?;
        project
            .extra_fields
            .insert(ANAFILT_EXTRA_FIELD_KEY.to_string(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, AnalogFilterModelError> {
        let Some(value) = project.extra_fields.get(ANAFILT_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedAnalogFilterEnvelope = serde_json::from_value(value.clone())
            .map_err(|_| AnalogFilterModelError::InvalidEnvelopeFormat)?;
        Self::from_envelope(&envelope).map(Some)
    }
}
