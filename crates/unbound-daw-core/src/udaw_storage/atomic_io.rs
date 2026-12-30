use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::container::encode_envelope_to_container;
use super::error::UdawStorageError;
use super::migration::DocumentAccessMode;
use crate::persistence::{AtomicWriteRetryPolicy, ProjectEnvelope, is_transient_file_lock_error};

pub const DEFAULT_MAX_READ_BYTES: u64 = 256 * 1024 * 1024;
pub const DEFAULT_KEEP_ROLLING_BACKUPS: usize = 3;

static STORAGE_TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UdawStoragePolicy {
    pub max_read_bytes: u64,
    pub require_strict_fsync: bool,
    pub keep_rolling_backups: usize,
    pub allow_forward_readonly: bool,
    pub retry_policy: AtomicWriteRetryPolicy,
}

impl Default for UdawStoragePolicy {
    fn default() -> Self {
        Self {
            max_read_bytes: DEFAULT_MAX_READ_BYTES,
            require_strict_fsync: true,
            keep_rolling_backups: DEFAULT_KEEP_ROLLING_BACKUPS,
            allow_forward_readonly: true,
            retry_policy: AtomicWriteRetryPolicy::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AtomicCommitWarning {
    PostSyncDeferred {
        path: PathBuf,
        attempts: usize,
        reason: String,
    },
    BackupCleanupDeferred {
        backup_path: PathBuf,
        reason: String,
    },
    ParentDirSyncDeferred {
        parent_dir: PathBuf,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicCommitJournal {
    pub target_path: PathBuf,
    pub staged_temp_path: PathBuf,
    pub rolling_backup_created: Option<PathBuf>,
    pub bytes_written: u64,
    pub replace_attempts: usize,
    pub sync_attempts: usize,
    pub strict_fsync_enforced: bool,
    pub warnings: Vec<AtomicCommitWarning>,
}

pub trait StorageIoOps {
    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    fn file_len(&self, path: &Path) -> std::io::Result<u64>;
    fn exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn list_dir(&self, dir: &Path) -> std::io::Result<Vec<PathBuf>>;
    fn stage_temp_file(&mut self, tmp_path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove_file(&mut self, path: &Path) -> std::io::Result<()>;
    fn sync_file(&mut self, path: &Path) -> std::io::Result<()>;
    fn sync_parent_dir(&mut self, parent: &Path) -> std::io::Result<()>;
    fn sleep(&mut self, delay: Duration);
}

#[derive(Debug, Default)]
pub struct StdStorageIoOps;

impl StorageIoOps for StdStorageIoOps {
    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn file_len(&self, path: &Path) -> std::io::Result<u64> {
        fs::metadata(path).map(|meta| meta.len())
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn list_dir(&self, dir: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            entries.push(entry.path());
        }
        entries.sort();
        Ok(entries)
    }

    fn stage_temp_file(&mut self, tmp_path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(tmp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()
    }

    fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()> {
        fs::rename(from, to)
    }

    fn remove_file(&mut self, path: &Path) -> std::io::Result<()> {
        fs::remove_file(path)
    }

    fn sync_file(&mut self, path: &Path) -> std::io::Result<()> {
        let file = OpenOptions::new().write(true).open(path)?;
        file.sync_all()
    }

    fn sync_parent_dir(&mut self, parent: &Path) -> std::io::Result<()> {
        sync_parent_dir_impl(parent)
    }

    fn sleep(&mut self, delay: Duration) {
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
    }
}

pub fn rolling_backup_path(target: &Path, slot: usize) -> PathBuf {
    let parent = target_parent(target);
    let name = target_file_name(target);
    parent.join(format!(".{name}.bak.{slot}"))
}

pub fn pre_migration_backup_path(target: &Path, from_schema_version: u32) -> PathBuf {
    let parent = target_parent(target);
    let name = target_file_name(target);
    parent.join(format!(".{name}.pre-migration.v{from_schema_version}.bak"))
}

pub fn save_container_atomic(
    path: &Path,
    envelope: &ProjectEnvelope,
    policy: UdawStoragePolicy,
) -> Result<AtomicCommitJournal, UdawStorageError> {
    save_container_atomic_with_access_mode(path, envelope, DocumentAccessMode::ReadWrite, policy)
}

pub fn save_container_atomic_with_access_mode(
    path: &Path,
    envelope: &ProjectEnvelope,
    access_mode: DocumentAccessMode,
    policy: UdawStoragePolicy,
) -> Result<AtomicCommitJournal, UdawStorageError> {
    let mut ops = StdStorageIoOps;
    let use_two_phase = cfg!(not(unix));
    save_container_atomic_with_ops(path, envelope, access_mode, policy, use_two_phase, &mut ops)
}

pub fn save_container_atomic_with_ops<O: StorageIoOps>(
    path: &Path,
    envelope: &ProjectEnvelope,
    access_mode: DocumentAccessMode,
    policy: UdawStoragePolicy,
    use_two_phase_replace: bool,
    ops: &mut O,
) -> Result<AtomicCommitJournal, UdawStorageError> {
    if let DocumentAccessMode::ReadOnlyForwardDegraded {
        source_schema_version,
        supported_schema_version,
    } = access_mode
    {
        return Err(UdawStorageError::ForwardVersionWriteBlocked {
            found: source_schema_version,
            current: supported_schema_version,
        });
    }

    let encoded = encode_envelope_to_container(envelope)?;
    save_bytes_atomic_with_ops(path, &encoded, policy, use_two_phase_replace, ops)
}

pub fn save_bytes_atomic_with_ops<O: StorageIoOps>(
    path: &Path,
    bytes: &[u8],
    policy: UdawStoragePolicy,
    use_two_phase_replace: bool,
    ops: &mut O,
) -> Result<AtomicCommitJournal, UdawStorageError> {
    let parent = target_parent(path);
    let file_name = target_file_name(path);
    let pid = std::process::id();
    let seq = STORAGE_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));

    let rolling_backup_created =
        if policy.keep_rolling_backups > 0 && ops.exists(path) && !ops.is_dir(path) {
            Some(rotate_rolling_backups_with_ops(
                path,
                policy,
                use_two_phase_replace,
                ops,
            )?)
        } else {
            None
        };

    if let Err(source) = ops.stage_temp_file(&tmp_path, bytes) {
        let _ = ops.remove_file(&tmp_path);
        return Err(UdawStorageError::Io {
            path: tmp_path,
            source,
        });
    }

    let mut warnings = Vec::new();
    let replace_result = if use_two_phase_replace {
        let ctx = TwoPhaseContext {
            tmp_path: &tmp_path,
            target: path,
            parent,
            file_name,
            pid,
            seq,
        };
        replace_two_phase_with_ops(&ctx, policy.retry_policy, ops, &mut warnings)
    } else {
        replace_direct_with_ops(&tmp_path, path, policy.retry_policy, ops)
    };

    let replace_attempts = match replace_result {
        Ok(attempts) => attempts,
        Err(source) => {
            let _ = ops.remove_file(&tmp_path);
            return Err(UdawStorageError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    let sync_attempts = post_replace_sync_with_ops(path, policy, ops, &mut warnings)?;

    if let Err(err) = ops.sync_parent_dir(parent) {
        if policy.require_strict_fsync {
            return Err(UdawStorageError::StrictSyncFailed {
                path: parent.to_path_buf(),
                reason: err.to_string(),
            });
        }
        if is_transient_file_lock_error(&err) {
            warnings.push(AtomicCommitWarning::ParentDirSyncDeferred {
                parent_dir: parent.to_path_buf(),
                reason: err.to_string(),
            });
        } else {
            return Err(UdawStorageError::Io {
                path: parent.to_path_buf(),
                source: err,
            });
        }
    }

    Ok(AtomicCommitJournal {
        target_path: path.to_path_buf(),
        staged_temp_path: tmp_path,
        rolling_backup_created,
        bytes_written: bytes.len() as u64,
        replace_attempts,
        sync_attempts,
        strict_fsync_enforced: policy.require_strict_fsync,
        warnings,
    })
}

pub fn save_pre_migration_backup_with_ops<O: StorageIoOps>(
    target: &Path,
    from_schema_version: u32,
    raw_bytes: &[u8],
    policy: UdawStoragePolicy,
    use_two_phase_replace: bool,
    ops: &mut O,
) -> Result<PathBuf, UdawStorageError> {
    let backup_path = pre_migration_backup_path(target, from_schema_version);
    if ops.exists(&backup_path) && !ops.is_dir(&backup_path) {
        return Ok(backup_path);
    }
    let backup_policy = UdawStoragePolicy {
        keep_rolling_backups: 0,
        ..policy
    };
    let _journal = save_bytes_atomic_with_ops(
        &backup_path,
        raw_bytes,
        backup_policy,
        use_two_phase_replace,
        ops,
    )?;
    Ok(backup_path)
}

fn rotate_rolling_backups_with_ops<O: StorageIoOps>(
    target: &Path,
    policy: UdawStoragePolicy,
    use_two_phase_replace: bool,
    ops: &mut O,
) -> Result<PathBuf, UdawStorageError> {
    let existing_len = ops
        .file_len(target)
        .map_err(|source| UdawStorageError::Io {
            path: target.to_path_buf(),
            source,
        })?;
    if existing_len > policy.max_read_bytes {
        return Err(UdawStorageError::PayloadTooLarge {
            actual: existing_len,
            limit: policy.max_read_bytes,
        });
    }
    let existing_bytes = ops
        .read_file(target)
        .map_err(|source| UdawStorageError::Io {
            path: target.to_path_buf(),
            source,
        })?;

    let max_slots = policy.keep_rolling_backups;
    for slot in (2..=max_slots).rev() {
        let src = rolling_backup_path(target, slot - 1);
        let dst = rolling_backup_path(target, slot);
        if ops.exists(&src) && !ops.is_dir(&src) {
            if use_two_phase_replace && ops.exists(&dst) {
                let _ = ops.remove_file(&dst);
            }
            retry_transient_io(policy.retry_policy, ops, |inner| inner.rename(&src, &dst))
                .map_err(|source| UdawStorageError::Io {
                    path: dst.clone(),
                    source,
                })?;
        }
    }

    let slot1 = rolling_backup_path(target, 1);
    let slot_policy = UdawStoragePolicy {
        keep_rolling_backups: 0,
        ..policy
    };
    let _journal = save_bytes_atomic_with_ops(
        &slot1,
        &existing_bytes,
        slot_policy,
        use_two_phase_replace,
        ops,
    )?;
    Ok(slot1)
}

fn target_parent(path: &Path) -> &Path {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

fn target_file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project.udaw")
}

fn retry_transient_io<O, T, F>(
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
    mut op: F,
) -> std::io::Result<(T, usize)>
where
    O: StorageIoOps,
    F: FnMut(&mut O) -> std::io::Result<T>,
{
    let max_attempts = policy.effective_max_attempts();
    let mut elapsed_ms = 0_u64;
    let mut attempt = 0_usize;

    loop {
        attempt += 1;
        match op(ops) {
            Ok(val) => return Ok((val, attempt)),
            Err(err) => {
                if attempt >= max_attempts || !is_transient_file_lock_error(&err) {
                    return Err(err);
                }
                let delay_ms = policy.delay_for_retry(attempt - 1, elapsed_ms);
                elapsed_ms = elapsed_ms.saturating_add(delay_ms);
                ops.sleep(Duration::from_millis(delay_ms));
            }
        }
    }
}

fn replace_direct_with_ops<O: StorageIoOps>(
    tmp_path: &Path,
    target: &Path,
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
) -> std::io::Result<usize> {
    retry_transient_io(policy, ops, |inner| inner.rename(tmp_path, target))
        .map(|(_, attempts)| attempts)
}

struct TwoPhaseContext<'a> {
    tmp_path: &'a Path,
    target: &'a Path,
    parent: &'a Path,
    file_name: &'a str,
    pid: u32,
    seq: u64,
}

fn replace_two_phase_with_ops<O: StorageIoOps>(
    ctx: &TwoPhaseContext<'_>,
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
    warnings: &mut Vec<AtomicCommitWarning>,
) -> std::io::Result<usize> {
    let max_attempts = policy.effective_max_attempts();
    let mut total_attempts = 0_usize;

    match retry_transient_io(policy, ops, |inner| inner.rename(ctx.tmp_path, ctx.target)) {
        Ok(((), attempts)) => return Ok(attempts),
        Err(first_err) => {
            total_attempts = total_attempts.saturating_add(max_attempts);
            if !ops.exists(ctx.target) || ops.is_dir(ctx.target) {
                return Err(first_err);
            }
        }
    }

    let orphan_backup = ctx
        .parent
        .join(format!(".{}.bak.{}.{}", ctx.file_name, ctx.pid, ctx.seq));
    let (_, backup_attempts) = retry_transient_io(policy, ops, |inner| {
        inner.rename(ctx.target, &orphan_backup)
    })?;
    total_attempts = total_attempts.saturating_add(backup_attempts);

    match retry_transient_io(policy, ops, |inner| inner.rename(ctx.tmp_path, ctx.target)) {
        Ok(((), swap_attempts)) => {
            total_attempts = total_attempts.saturating_add(swap_attempts);
            if let Err(cleanup_err) =
                retry_transient_io(policy, ops, |inner| inner.remove_file(&orphan_backup))
            {
                warnings.push(AtomicCommitWarning::BackupCleanupDeferred {
                    backup_path: orphan_backup,
                    reason: cleanup_err.to_string(),
                });
            }
            Ok(total_attempts)
        }
        Err(swap_err) => {
            let _ = retry_transient_io(policy, ops, |inner| {
                inner.rename(&orphan_backup, ctx.target)
            });
            Err(swap_err)
        }
    }
}

fn post_replace_sync_with_ops<O: StorageIoOps>(
    path: &Path,
    policy: UdawStoragePolicy,
    ops: &mut O,
    warnings: &mut Vec<AtomicCommitWarning>,
) -> Result<usize, UdawStorageError> {
    match retry_transient_io(policy.retry_policy, ops, |inner| inner.sync_file(path)) {
        Ok(((), attempts)) => Ok(attempts),
        Err(err) if policy.require_strict_fsync => Err(UdawStorageError::StrictSyncFailed {
            path: path.to_path_buf(),
            reason: err.to_string(),
        }),
        Err(err) if is_transient_file_lock_error(&err) => {
            let attempts = policy.retry_policy.effective_max_attempts();
            warnings.push(AtomicCommitWarning::PostSyncDeferred {
                path: path.to_path_buf(),
                attempts,
                reason: err.to_string(),
            });
            Ok(attempts)
        }
        Err(err) => Err(UdawStorageError::Io {
            path: path.to_path_buf(),
            source: err,
        }),
    }
}

#[cfg(unix)]
fn sync_parent_dir_impl(parent: &Path) -> std::io::Result<()> {
    let dir = fs::File::open(parent)?;
    dir.sync_all()
}

#[cfg(not(unix))]
fn sync_parent_dir_impl(parent: &Path) -> std::io::Result<()> {
    if parent.exists() && parent.is_dir() {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "parent directory does not exist",
        ))
    }
}
