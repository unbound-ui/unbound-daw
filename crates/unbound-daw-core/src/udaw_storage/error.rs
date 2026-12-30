use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::ModelError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CandidateSource {
    Primary { path: PathBuf },
    OrphanBackup { path: PathBuf },
    RollingBackup { slot: usize, path: PathBuf },
}

impl CandidateSource {
    pub fn path(&self) -> &std::path::Path {
        match self {
            Self::Primary { path }
            | Self::OrphanBackup { path }
            | Self::RollingBackup { path, .. } => path.as_path(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateFailureRecord {
    pub source: CandidateSource,
    pub reason: String,
}

#[derive(Debug, Error)]
pub enum UdawStorageError {
    #[error("invalid .udaw container magic bytes: {found:02x?}")]
    InvalidMagic { found: [u8; 8] },
    #[error("unsupported .udaw container version {found}; expected {supported}")]
    UnsupportedContainerVersion { found: u16, supported: u16 },
    #[error("reserved container header field must be zero, found {found}")]
    InvalidReservedHeaderField { found: u16 },
    #[error("container header truncated: got {actual} bytes, need at least {required}")]
    HeaderTruncated { actual: usize, required: usize },
    #[error("container header CRC32C mismatch: expected {expected:#010x}, actual {actual:#010x}")]
    HeaderChecksumMismatch { expected: u32, actual: u32 },
    #[error("container payload truncated: expected {expected} bytes, actual {actual} bytes")]
    PayloadTruncated { expected: u64, actual: u64 },
    #[error("container has trailing bytes: expected {expected} payload bytes, actual {actual}")]
    TrailingBytes { expected: u64, actual: u64 },
    #[error("container size {actual} exceeds maximum allowed {limit} bytes")]
    PayloadTooLarge { actual: u64, limit: u64 },
    #[error(
        "container payload integrity check failed: crc32c expected {expected_crc32c:#010x} actual {actual_crc32c:#010x}"
    )]
    ChecksumMismatch {
        expected_crc32c: u32,
        actual_crc32c: u32,
        expected_sha256: [u8; 32],
        actual_sha256: [u8; 32],
    },
    #[error("missing schema_version field in project payload")]
    MissingSchemaVersion,
    #[error("invalid schema_version value: {raw}")]
    InvalidSchemaVersion { raw: String },
    #[error("unsupported schema_version {found}; current supported version is {current}")]
    UnsupportedSchemaVersion { found: u32, current: u32 },
    #[error(
        "refusing to overwrite forward-version document (schema_version {found} > supported {current})"
    )]
    ForwardVersionWriteBlocked { found: u32, current: u32 },
    #[error("invalid migration step from v{from} to v{to}: target must be greater than source")]
    InvalidMigrationStep { from: u32, to: u32 },
    #[error("duplicate migration step registered for source schema_version v{from}")]
    DuplicateMigrationStep { from: u32 },
    #[error("migration cycle detected while advancing from v{from} to v{to}")]
    MigrationCycleDetected { from: u32, to: u32 },
    #[error("no migration path from schema_version v{from} to target v{target}")]
    MigrationStepMissing { from: u32, target: u32 },
    #[error("migration step v{from} -> v{to} failed: {reason}")]
    MigrationFailed { from: u32, to: u32, reason: String },
    #[error("project payload root must be a JSON object")]
    InvalidPayloadRoot,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("strict fsync failed for '{}': {reason}", path.display())]
    StrictSyncFailed { path: PathBuf, reason: String },
    #[error("storage I/O error on '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "all storage candidates failed for '{}' ({} attempts)",
        target.display(),
        attempts.len()
    )]
    AllCandidatesCorrupted {
        target: PathBuf,
        attempts: Vec<CandidateFailureRecord>,
    },
}
