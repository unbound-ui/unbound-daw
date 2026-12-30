use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::error::WalError;

pub const WAL_LEASE_FILE_NAME: &str = "wal.lease";

static LEASE_SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WalLeaseRecord {
    pub pid: u32,
    pub session_id: String,
    pub acquired_at_ms: u64,
}

#[derive(Debug)]
pub struct WalLeaseGuard {
    lease_path: PathBuf,
    record: WalLeaseRecord,
    release_on_drop: bool,
}

impl WalLeaseGuard {
    pub fn acquire(wal_dir: &Path, session_id: Option<String>) -> Result<Self, WalError> {
        let lease_path = wal_dir.join(WAL_LEASE_FILE_NAME);
        let record = build_lease_record(session_id);
        let encoded = serde_json::to_vec(&record)?;

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lease_path)
        {
            Ok(mut file) => {
                file.write_all(&encoded).map_err(|source| WalError::Io {
                    path: lease_path.clone(),
                    source,
                })?;
                file.sync_all().map_err(|source| WalError::Io {
                    path: lease_path.clone(),
                    source,
                })?;
                Ok(Self {
                    lease_path,
                    record,
                    release_on_drop: true,
                })
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = inspect_lease(wal_dir)?.unwrap_or(WalLeaseRecord {
                    pid: 0,
                    session_id: "unknown".to_owned(),
                    acquired_at_ms: 0,
                });
                Err(WalError::LeaseConflict {
                    holder_pid: existing.pid,
                    holder_session_id: existing.session_id,
                    lease_path,
                })
            }
            Err(source) => Err(WalError::Io {
                path: lease_path,
                source,
            }),
        }
    }

    pub fn take_over_stale(
        wal_dir: &Path,
        session_id: Option<String>,
    ) -> Result<(Self, Option<WalLeaseRecord>), WalError> {
        let prior = inspect_lease(wal_dir)?;
        let lease_path = wal_dir.join(WAL_LEASE_FILE_NAME);
        if prior.is_some() {
            match fs::remove_file(&lease_path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(WalError::Io {
                        path: lease_path,
                        source,
                    });
                }
            }
        }
        let guard = Self::acquire(wal_dir, session_id)?;
        Ok((guard, prior))
    }

    pub fn record(&self) -> &WalLeaseRecord {
        &self.record
    }

    pub fn path(&self) -> &Path {
        &self.lease_path
    }

    pub fn release(mut self) -> Result<(), WalError> {
        self.release_on_drop = false;
        match fs::remove_file(&self.lease_path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(WalError::Io {
                path: self.lease_path.clone(),
                source,
            }),
        }
    }

    pub fn abandon_for_crash_simulation(&mut self) {
        self.release_on_drop = false;
    }
}

impl Drop for WalLeaseGuard {
    fn drop(&mut self) {
        if self.release_on_drop {
            let _ = fs::remove_file(&self.lease_path);
        }
    }
}

pub fn inspect_lease(wal_dir: &Path) -> Result<Option<WalLeaseRecord>, WalError> {
    let lease_path = wal_dir.join(WAL_LEASE_FILE_NAME);
    let bytes = match fs::read(&lease_path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(WalError::Io {
                path: lease_path,
                source,
            });
        }
    };
    match serde_json::from_slice::<WalLeaseRecord>(&bytes) {
        Ok(record) => Ok(Some(record)),
        Err(_) => Ok(Some(WalLeaseRecord {
            pid: 0,
            session_id: "corrupt-lease".to_owned(),
            acquired_at_ms: 0,
        })),
    }
}

fn build_lease_record(session_id: Option<String>) -> WalLeaseRecord {
    let pid = std::process::id();
    let seq = LEASE_SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
    let acquired_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0);
    let resolved_session = session_id.unwrap_or_else(|| format!("pid-{pid}-seq-{seq}"));
    WalLeaseRecord {
        pid,
        session_id: resolved_session,
        acquired_at_ms,
    }
}
