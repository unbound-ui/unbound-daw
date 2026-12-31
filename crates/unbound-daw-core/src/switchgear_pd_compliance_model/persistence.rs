use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::{
    COMPLIANCE_EXTRA_FIELD_KEY, COMPLIANCE_SCHEMA_VERSION, MaintenanceLedgerEntry,
    PdComplianceError,
};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PdComplianceLedgerSnapshot {
    pub schema_version: u32,
    pub selected_template_id: u16,
    pub entries: Vec<MaintenanceLedgerEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersistedComplianceLedgerEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

impl PdComplianceLedgerSnapshot {
    pub fn new(selected_template_id: u16) -> Self {
        Self {
            schema_version: COMPLIANCE_SCHEMA_VERSION,
            selected_template_id,
            entries: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), PdComplianceError> {
        if self.schema_version != COMPLIANCE_SCHEMA_VERSION {
            return Err(PdComplianceError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        for entry in &self.entries {
            if !entry.peak_charge_pc.is_finite()
                || !entry.max_delta_pc_per_day.is_finite()
                || entry.peak_charge_pc < 0.0
                || entry.max_delta_pc_per_day < 0.0
            {
                return Err(PdComplianceError::NonFiniteFeature);
            }
        }
        Ok(())
    }

    pub fn to_envelope(&self) -> Result<PersistedComplianceLedgerEnvelope, PdComplianceError> {
        self.validate()?;
        let payload_canonical_json = serde_json::to_string(self)
            .map_err(|err| PdComplianceError::InvalidJson(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedComplianceLedgerEnvelope {
            schema_version: COMPLIANCE_SCHEMA_VERSION,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(
        env: &PersistedComplianceLedgerEnvelope,
    ) -> Result<Self, PdComplianceError> {
        if env.schema_version != COMPLIANCE_SCHEMA_VERSION {
            return Err(PdComplianceError::UnsupportedSchemaVersion(
                env.schema_version,
            ));
        }
        let actual = fnv1a_64(env.payload_canonical_json.as_bytes());
        if actual != env.fnv1a_checksum {
            return Err(PdComplianceError::ChecksumMismatch {
                expected: env.fnv1a_checksum,
                actual,
            });
        }
        let snapshot: Self = serde_json::from_str(&env.payload_canonical_json)
            .map_err(|err| PdComplianceError::InvalidJson(err.to_string()))?;
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), PdComplianceError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(&envelope)
            .map_err(|err| PdComplianceError::InvalidJson(err.to_string()))?;
        project
            .extra_fields
            .insert(String::from(COMPLIANCE_EXTRA_FIELD_KEY), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, PdComplianceError> {
        let Some(raw) = project.extra_fields.get(COMPLIANCE_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedComplianceLedgerEnvelope = serde_json::from_value(raw.clone())
            .map_err(|err| PdComplianceError::InvalidJson(err.to_string()))?;
        Self::from_envelope(&envelope).map(Some)
    }
}
