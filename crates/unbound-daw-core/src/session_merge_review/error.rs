use thiserror::Error;

use crate::id::TrackId;
use crate::session_merge_review::types::AnnotationId;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SessionMergeReviewError {
    #[error("unsupported session review schema version {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("source track {} not found", .0.get())]
    SourceTrackNotFound(TrackId),
    #[error("unresolved merge conflict '{0}'")]
    UnresolvedConflict(String),
    #[error("unknown merge conflict id '{0}'")]
    UnknownConflict(String),
    #[error("empty annotation author or body")]
    EmptyAnnotationField,
    #[error("invalid annotation range: end_tick must be >= anchor_tick")]
    InvalidAnnotationRange,
    #[error("maximum review annotations exceeded ({0})")]
    MaxAnnotationsExceeded(usize),
    #[error("unknown annotation {}", .0.0)]
    UnknownAnnotation(AnnotationId),
    #[error("id allocation error: {0}")]
    IdAllocation(String),
    #[error("integrity checksum mismatch for '{0}'")]
    IntegrityMismatch(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}
