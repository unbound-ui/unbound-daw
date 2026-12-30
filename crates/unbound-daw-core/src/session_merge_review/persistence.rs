use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::session_merge_review::error::SessionMergeReviewError;
use crate::session_merge_review::types::{
    SESSION_REVIEW_EXTENSION_KEY, SESSION_REVIEW_SCHEMA_VERSION, SessionReviewDocument,
};

pub const SESSION_REVIEW_CHECKSUM_FIELD: &str = "fnv1a_64";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedReviewEnvelope {
    schema_version: u32,
    fnv1a_64: u64,
    document: SessionReviewDocument,
}

pub fn load_session_review(
    project: &Project,
) -> Result<Option<SessionReviewDocument>, SessionMergeReviewError> {
    let Some(raw) = project.extra_fields.get(SESSION_REVIEW_EXTENSION_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedReviewEnvelope = serde_json::from_value(raw.clone())
        .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))?;
    if envelope.schema_version != SESSION_REVIEW_SCHEMA_VERSION {
        return Err(SessionMergeReviewError::UnsupportedSchemaVersion(
            envelope.schema_version,
        ));
    }
    let canonical = serde_json::to_vec(&envelope.document)
        .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))?;
    let expected = fnv1a_64(&canonical);
    if envelope.fnv1a_64 != expected {
        return Err(SessionMergeReviewError::IntegrityMismatch(
            SESSION_REVIEW_EXTENSION_KEY.to_string(),
        ));
    }
    Ok(Some(envelope.document))
}

pub fn save_session_review(
    project: &mut Project,
    doc: &SessionReviewDocument,
) -> Result<(), SessionMergeReviewError> {
    if doc.schema_version != SESSION_REVIEW_SCHEMA_VERSION {
        return Err(SessionMergeReviewError::UnsupportedSchemaVersion(
            doc.schema_version,
        ));
    }
    let canonical = serde_json::to_vec(doc)
        .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))?;
    let checksum = fnv1a_64(&canonical);
    let envelope = PersistedReviewEnvelope {
        schema_version: SESSION_REVIEW_SCHEMA_VERSION,
        fnv1a_64: checksum,
        document: doc.clone(),
    };
    let val = serde_json::to_value(&envelope)
        .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))?;
    project
        .extra_fields
        .insert(SESSION_REVIEW_EXTENSION_KEY.to_string(), val);
    Ok(())
}
