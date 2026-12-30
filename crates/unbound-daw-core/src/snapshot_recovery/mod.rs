use std::path::PathBuf;

use thiserror::Error;

use crate::persistence::PersistError;
use crate::recovery_guard::RecoveryGuardError;

pub mod codec;
pub mod journal;
pub mod recovery;
pub mod verify;

pub const SNAPSHOT_FORMAT_VERSION_V1: u32 = 1;
pub const MANIFEST_FILE_NAME: &str = "snapshot_manifest.json";
pub const FRAME_MAGIC: &[u8; 8] = b"UDSNAP01";
pub const COMPRESS_MAGIC: &[u8; 4] = b"UDCZ";
pub const COMPRESS_VERSION_V1: u8 = 1;
pub const SHA256_HEX_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotFrameKind {
    Base,
    Delta,
}

#[derive(Debug, Error)]
pub enum SnapshotRecoveryError {
    #[error("unsupported snapshot format version {found:?}; expected {supported}")]
    UnsupportedVersion { found: Option<u32>, supported: u32 },
    #[error("invalid snapshot frame magic")]
    MagicMismatch,
    #[error("truncated snapshot payload: expected at least {expected_min} bytes, got {actual}")]
    TruncatedPayload { expected_min: usize, actual: usize },
    #[error(
        "checksum mismatch at frame {frame_seq}: expected {expected}, got {actual} (last healthy: {last_healthy_seq:?})"
    )]
    ChecksumMismatch {
        frame_seq: u64,
        expected: String,
        actual: String,
        last_healthy_seq: Option<u64>,
    },
    #[error(
        "hash chain broken at frame {frame_seq}: expected parent {expected_parent:?}, got {actual_parent:?} (last healthy: {last_healthy_seq:?})"
    )]
    HashChainBroken {
        frame_seq: u64,
        expected_parent: Option<String>,
        actual_parent: Option<String>,
        last_healthy_seq: Option<u64>,
    },
    #[error(
        "sequence gap: expected {expected}, found {found} (last healthy: {last_healthy_seq:?})"
    )]
    SequenceGap {
        expected: u64,
        found: u64,
        last_healthy_seq: Option<u64>,
    },
    #[error("corrupt compressed stream: {reason}")]
    CorruptCompression { reason: String },
    #[error("failed to apply delta frame {frame_seq} at {path}: {reason}")]
    PatchApplyFailed {
        frame_seq: u64,
        path: String,
        reason: String,
    },
    #[error("no healthy checkpoint available")]
    NoHealthyCheckpoint,
    #[error("checkpoint {target_seq} not found or unhealthy")]
    CheckpointNotFound { target_seq: u64 },
    #[error("invalid retention policy: {reason}")]
    InvalidPolicy { reason: String },
    #[error("snapshot I/O failed at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Persist(#[from] PersistError),
    #[error(transparent)]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error(transparent)]
    SecurityGuard(#[from] RecoveryGuardError),
}

pub use codec::{
    DeltaKey, DeltaOp, SnapshotFrameHeader, apply_json_delta, canonicalize_json_value,
    compress_bytes, compute_json_delta, decompress_bytes, decompress_bytes_with_budget,
    encode_canonical_envelope_bytes, encode_frame_bytes,
};
pub use journal::{
    ManifestEntry, RetentionPolicy, SnapshotJournal, SnapshotManifest, read_manifest_file,
    write_manifest_file,
};
pub use recovery::{
    RecoveryReport, SelfHealedRecoveryReport, recover_and_commit_target, recover_latest_healthy,
    recover_latest_healthy_with_self_heal, recover_to_checkpoint, scan_healthy_checkpoints,
};
pub use verify::{
    ChainScanReport, DecodedFrame, FrameVerificationIssue, HealthyCheckpoint,
    ManifestRebuildReport, diagnose_checkpoint_chain, load_or_rebuild_manifest,
    parse_frame_file_name, rebuild_manifest_from_disk, verify_frame_bytes,
    verify_project_envelope_json,
};
