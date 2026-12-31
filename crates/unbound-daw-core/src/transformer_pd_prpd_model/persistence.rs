use super::types::{
    PD_PRPD_EXTRA_FIELD_KEY, PD_PRPD_SCHEMA_VERSION, PdMeasurementSession, PdModelError,
    PersistedPdSessionEnvelope,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

impl PdMeasurementSession {
    pub fn to_envelope(&self) -> Result<PersistedPdSessionEnvelope, PdModelError> {
        self.validate()?;
        let payload_canonical_json = serde_json::to_string(self)
            .map_err(|err| PdModelError::InvalidJson(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedPdSessionEnvelope {
            schema_version: PD_PRPD_SCHEMA_VERSION,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(env: &PersistedPdSessionEnvelope) -> Result<Self, PdModelError> {
        if env.schema_version != PD_PRPD_SCHEMA_VERSION {
            return Err(PdModelError::UnsupportedSchemaVersion(env.schema_version));
        }

        let actual = fnv1a_64(env.payload_canonical_json.as_bytes());
        if actual != env.fnv1a_checksum {
            return Err(PdModelError::ChecksumMismatch {
                expected: env.fnv1a_checksum,
                actual,
            });
        }

        let session: Self = serde_json::from_str(&env.payload_canonical_json)
            .map_err(|err| PdModelError::InvalidJson(err.to_string()))?;
        session.validate()?;
        Ok(session)
    }

    pub fn save_to_project(&self, project: &mut crate::model::Project) -> Result<(), PdModelError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(envelope)
            .map_err(|err| PdModelError::InvalidJson(err.to_string()))?;
        project
            .extra_fields
            .insert(String::from(PD_PRPD_EXTRA_FIELD_KEY), value);
        Ok(())
    }

    pub fn load_from_project(
        project: &crate::model::Project,
    ) -> Result<Option<Self>, PdModelError> {
        let Some(raw) = project.extra_fields.get(PD_PRPD_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedPdSessionEnvelope = serde_json::from_value(raw.clone())
            .map_err(|err| PdModelError::InvalidJson(err.to_string()))?;
        let session = Self::from_envelope(&envelope)?;
        Ok(Some(session))
    }
}
