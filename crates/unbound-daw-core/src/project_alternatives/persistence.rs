use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::project_alternatives::error::ProjectAlternativesError;
use crate::project_alternatives::types::{
    PROJECT_ALTERNATIVES_EXTENSION_KEY, PROJECT_ALTERNATIVES_SCHEMA_VERSION,
    ProjectAlternativesDocument,
};

pub const PROJECT_ALTERNATIVES_CHECKSUM_FIELD: &str = "fnv1a_64";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedAlternativesEnvelope {
    schema_version: u32,
    fnv1a_64: u64,
    document: ProjectAlternativesDocument,
}

pub fn load_project_alternatives(
    project: &Project,
) -> Result<Option<ProjectAlternativesDocument>, ProjectAlternativesError> {
    let Some(raw) = project.extra_fields.get(PROJECT_ALTERNATIVES_EXTENSION_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedAlternativesEnvelope = serde_json::from_value(raw.clone())
        .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;
    if envelope.schema_version != PROJECT_ALTERNATIVES_SCHEMA_VERSION {
        return Err(ProjectAlternativesError::UnsupportedSchemaVersion(
            envelope.schema_version,
        ));
    }
    let canonical = serde_json::to_vec(&envelope.document)
        .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;
    let expected = fnv1a_64(&canonical);
    if envelope.fnv1a_64 != expected {
        return Err(ProjectAlternativesError::IntegrityMismatch(
            PROJECT_ALTERNATIVES_EXTENSION_KEY.to_string(),
        ));
    }
    envelope.document.validate_integrity()?;
    Ok(Some(envelope.document))
}

pub fn save_project_alternatives(
    project: &mut Project,
    doc: &ProjectAlternativesDocument,
) -> Result<(), ProjectAlternativesError> {
    doc.validate_integrity()?;
    let canonical = serde_json::to_vec(doc)
        .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;
    let checksum = fnv1a_64(&canonical);
    let envelope = PersistedAlternativesEnvelope {
        schema_version: PROJECT_ALTERNATIVES_SCHEMA_VERSION,
        fnv1a_64: checksum,
        document: doc.clone(),
    };
    let val = serde_json::to_value(&envelope)
        .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;
    project
        .extra_fields
        .insert(PROJECT_ALTERNATIVES_EXTENSION_KEY.to_string(), val);
    Ok(())
}
