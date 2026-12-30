use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::persistence::write_bytes_atomic;
use crate::recovery_guard::{
    DEFAULT_MAX_JSON_DEPTH, DEFAULT_MAX_LEASE_BYTES, RecoveryGuardError, check_json_bytes_depth,
    read_sandboxed_file_bounded,
};

use super::AutosaveRuntimeError;

pub const SESSION_LOCK_FILE_NAME: &str = "session.lock.json";
pub const SESSION_LEASE_VERSION_V1: u32 = 1;
pub const DEFAULT_HEARTBEAT_INTERVAL_MS: u64 = 5_000;
pub const DEFAULT_LEASE_STALE_TIMEOUT_MS: u64 = 15_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLeaseRecord {
    pub lease_version: u32,
    pub session_id: String,
    pub project_key: String,
    pub pid: u32,
    pub host_os: String,
    pub started_at_unix_ms: u64,
    pub heartbeat_unix_ms: u64,
    pub clean_shutdown: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrashDetectionReason {
    ProcessNotAlive,
    HeartbeatExpired,
    SameProcessRestart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LeaseStatus {
    Clean,
    ActiveConflict {
        existing: SessionLeaseRecord,
    },
    UncleanCrash {
        previous: SessionLeaseRecord,
        reason: CrashDetectionReason,
    },
    CorruptLockFile {
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseAcquirePolicy {
    pub stale_timeout_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub allow_takeover_stale: bool,
    pub force_takeover_active: bool,
}

impl Default for LeaseAcquirePolicy {
    fn default() -> Self {
        Self {
            stale_timeout_ms: DEFAULT_LEASE_STALE_TIMEOUT_MS,
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            allow_takeover_stale: true,
            force_takeover_active: false,
        }
    }
}

pub trait ProcessLivenessProbe {
    fn is_pid_alive(&self, pid: u32) -> bool;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LocalProcessProbe;

impl ProcessLivenessProbe for LocalProcessProbe {
    fn is_pid_alive(&self, pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        if pid == std::process::id() {
            return true;
        }
        #[cfg(target_os = "linux")]
        {
            Path::new(&format!("/proc/{pid}")).exists()
        }
        #[cfg(not(target_os = "linux"))]
        {
            true
        }
    }
}

pub fn session_lock_path(workspace_dir: &Path) -> PathBuf {
    workspace_dir.join(SESSION_LOCK_FILE_NAME)
}

pub fn read_session_lease(
    workspace_dir: &Path,
) -> Result<Option<SessionLeaseRecord>, AutosaveRuntimeError> {
    let bytes = match read_sandboxed_file_bounded(
        workspace_dir,
        SESSION_LOCK_FILE_NAME,
        DEFAULT_MAX_LEASE_BYTES,
    ) {
        Ok(bytes) => bytes,
        Err(RecoveryGuardError::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            return Ok(None);
        }
        Err(err) => return Err(AutosaveRuntimeError::SecurityGuard(err)),
    };
    check_json_bytes_depth(&bytes, DEFAULT_MAX_JSON_DEPTH)?;
    let record: SessionLeaseRecord = serde_json::from_slice(&bytes)?;
    Ok(Some(record))
}

pub fn inspect_session_lease(
    workspace_dir: &Path,
    current_session_id: Option<&str>,
    current_pid: Option<u32>,
    stale_timeout_ms: u64,
    now_unix_ms: u64,
    probe: &dyn ProcessLivenessProbe,
) -> Result<LeaseStatus, AutosaveRuntimeError> {
    let bytes = match read_sandboxed_file_bounded(
        workspace_dir,
        SESSION_LOCK_FILE_NAME,
        DEFAULT_MAX_LEASE_BYTES,
    ) {
        Ok(bytes) => bytes,
        Err(RecoveryGuardError::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            return Ok(LeaseStatus::Clean);
        }
        Err(err) => return Err(AutosaveRuntimeError::SecurityGuard(err)),
    };
    check_json_bytes_depth(&bytes, DEFAULT_MAX_JSON_DEPTH)?;

    let existing: SessionLeaseRecord = match serde_json::from_slice(&bytes) {
        Ok(record) => record,
        Err(err) => {
            return Ok(LeaseStatus::CorruptLockFile {
                reason: err.to_string(),
            });
        }
    };

    if existing.clean_shutdown {
        return Ok(LeaseStatus::Clean);
    }

    if current_session_id.is_some_and(|sid| sid == existing.session_id) {
        return Ok(LeaseStatus::Clean);
    }

    let heartbeat_age_ms = now_unix_ms.saturating_sub(existing.heartbeat_unix_ms);
    if heartbeat_age_ms >= stale_timeout_ms {
        return Ok(LeaseStatus::UncleanCrash {
            previous: existing,
            reason: CrashDetectionReason::HeartbeatExpired,
        });
    }

    if !probe.is_pid_alive(existing.pid) {
        return Ok(LeaseStatus::UncleanCrash {
            previous: existing,
            reason: CrashDetectionReason::ProcessNotAlive,
        });
    }

    if current_pid.is_some_and(|pid| pid == existing.pid) {
        return Ok(LeaseStatus::UncleanCrash {
            previous: existing,
            reason: CrashDetectionReason::SameProcessRestart,
        });
    }

    Ok(LeaseStatus::ActiveConflict { existing })
}

pub struct LeaseAcquireRequest<'a> {
    pub session_id: &'a str,
    pub project_key: &'a str,
    pub pid: u32,
    pub policy: LeaseAcquirePolicy,
    pub now_unix_ms: u64,
}

pub fn acquire_session_lease(
    workspace_dir: &Path,
    request: &LeaseAcquireRequest<'_>,
    probe: &dyn ProcessLivenessProbe,
) -> Result<(SessionLeaseRecord, LeaseStatus), AutosaveRuntimeError> {
    if request.session_id.trim().is_empty() {
        return Err(AutosaveRuntimeError::InvalidConfig(
            "session_id must not be empty".to_owned(),
        ));
    }
    if request.project_key.trim().is_empty() {
        return Err(AutosaveRuntimeError::InvalidConfig(
            "project_key must not be empty".to_owned(),
        ));
    }

    fs::create_dir_all(workspace_dir).map_err(|source| AutosaveRuntimeError::Io {
        path: workspace_dir.to_path_buf(),
        source,
    })?;

    let status = inspect_session_lease(
        workspace_dir,
        Some(request.session_id),
        Some(request.pid),
        request.policy.stale_timeout_ms,
        request.now_unix_ms,
        probe,
    )?;

    match &status {
        LeaseStatus::ActiveConflict { existing } if !request.policy.force_takeover_active => {
            return Err(AutosaveRuntimeError::SessionLocked {
                existing: Box::new(existing.clone()),
            });
        }
        LeaseStatus::UncleanCrash { previous, .. } if !request.policy.allow_takeover_stale => {
            return Err(AutosaveRuntimeError::StaleLeaseTakeoverDisallowed {
                existing: Box::new(previous.clone()),
            });
        }
        _ => {}
    }

    let record = SessionLeaseRecord {
        lease_version: SESSION_LEASE_VERSION_V1,
        session_id: request.session_id.to_owned(),
        project_key: request.project_key.to_owned(),
        pid: request.pid,
        host_os: std::env::consts::OS.to_owned(),
        started_at_unix_ms: request.now_unix_ms,
        heartbeat_unix_ms: request.now_unix_ms,
        clean_shutdown: false,
    };

    write_session_lease_atomic(workspace_dir, &record)?;
    Ok((record, status))
}

pub fn refresh_session_heartbeat(
    workspace_dir: &Path,
    record: &mut SessionLeaseRecord,
    now_unix_ms: u64,
) -> Result<(), AutosaveRuntimeError> {
    record.heartbeat_unix_ms = now_unix_ms;
    record.clean_shutdown = false;
    write_session_lease_atomic(workspace_dir, record)
}

pub fn release_session_lease_clean(
    workspace_dir: &Path,
    record: &mut SessionLeaseRecord,
    now_unix_ms: u64,
) -> Result<(), AutosaveRuntimeError> {
    record.heartbeat_unix_ms = now_unix_ms;
    record.clean_shutdown = true;
    write_session_lease_atomic(workspace_dir, record)
}

fn write_session_lease_atomic(
    workspace_dir: &Path,
    record: &SessionLeaseRecord,
) -> Result<(), AutosaveRuntimeError> {
    let mut bytes = serde_json::to_vec_pretty(record)?;
    bytes.push(b'\n');
    let path = session_lock_path(workspace_dir);
    write_bytes_atomic(&path, &bytes).map_err(|source| AutosaveRuntimeError::Io { path, source })
}
