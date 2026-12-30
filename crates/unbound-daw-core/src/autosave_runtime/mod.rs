use std::path::PathBuf;

use thiserror::Error;

use crate::autosave::AutosaveError;
use crate::persistence::PersistError;
use crate::recovery_guard::RecoveryGuardError;
use crate::snapshot_recovery::SnapshotRecoveryError;

pub mod lease;
pub mod runtime;

#[derive(Debug, Error)]
pub enum AutosaveRuntimeError {
    #[error("invalid autosave runtime config: {0}")]
    InvalidConfig(String),
    #[error(
        "workspace is locked by active session '{}' (pid {})",
        existing.session_id,
        existing.pid
    )]
    SessionLocked {
        existing: Box<lease::SessionLeaseRecord>,
    },
    #[error("stale session lease takeover is disallowed for session '{}'", existing.session_id)]
    StaleLeaseTakeoverDisallowed {
        existing: Box<lease::SessionLeaseRecord>,
    },
    #[error(transparent)]
    Autosave(#[from] AutosaveError),
    #[error(transparent)]
    Snapshot(#[from] SnapshotRecoveryError),
    #[error(transparent)]
    Persist(#[from] PersistError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    SecurityGuard(#[from] RecoveryGuardError),
    #[error("autosave runtime I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub use lease::{
    CrashDetectionReason, DEFAULT_HEARTBEAT_INTERVAL_MS, DEFAULT_LEASE_STALE_TIMEOUT_MS,
    LeaseAcquirePolicy, LeaseAcquireRequest, LeaseStatus, LocalProcessProbe, ProcessLivenessProbe,
    SESSION_LEASE_VERSION_V1, SESSION_LOCK_FILE_NAME, SessionLeaseRecord, acquire_session_lease,
    inspect_session_lease, read_session_lease, refresh_session_heartbeat,
    release_session_lease_clean,
};
pub use runtime::{
    AutosaveRuntime, AutosaveRuntimeConfig, AutosaveRuntimeOpenParams, AutosaveTickOutcome,
    AutosaveTriggerReason, CrashRecoveryInspection, DEFAULT_DEBOUNCE_MS, DEFAULT_MAX_INTERVAL_MS,
    DEFAULT_MIN_REVISION_DELTA, WorkspaceCrashRecoveryResult, inspect_workspace_recovery,
    recover_workspace_after_crash,
};
