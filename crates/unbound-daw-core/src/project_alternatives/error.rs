use thiserror::Error;

use crate::project_alternatives::types::{AlternativeId, SnapshotId};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProjectAlternativesError {
    #[error("unsupported project alternatives schema version {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("empty label or branch name")]
    EmptyLabel,
    #[error("maximum alternative branches exceeded ({0})")]
    MaxBranchesExceeded(usize),
    #[error("maximum snapshots per branch exceeded ({0})")]
    MaxSnapshotsExceeded(usize),
    #[error("unknown alternative branch {}", .0.0)]
    UnknownBranch(AlternativeId),
    #[error("unknown snapshot {}", .0.0)]
    UnknownSnapshot(SnapshotId),
    #[error("branch {} has no head snapshot", .0.0)]
    EmptyBranch(AlternativeId),
    #[error("circular snapshot parent reference detected at snapshot {}", .0.0)]
    CircularReference(SnapshotId),
    #[error("missing content blob '{0}'")]
    MissingBlob(String),
    #[error("integrity checksum mismatch for '{0}'")]
    IntegrityMismatch(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}
