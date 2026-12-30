use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{ModelError, Project};
use crate::patch::NodeRegistry;
use crate::udaw_storage::{
    AtomicCommitJournal, AtomicCommitWarning, FallbackLoadOutcome, MigrationRegistry,
    UdawStorageError, UdawStoragePolicy, load_container_with_fallback, save_container_atomic,
};

pub const SCHEMA_VERSION_V1: u32 = 1;
pub const DEFAULT_ATOMIC_RETRY_MAX_ATTEMPTS: usize = 6;
pub const DEFAULT_ATOMIC_RETRY_INITIAL_DELAY_MS: u64 = 5;
pub const DEFAULT_ATOMIC_RETRY_MAX_DELAY_MS: u64 = 160;
pub const DEFAULT_ATOMIC_RETRY_MAX_TOTAL_DELAY_MS: u64 = 350;

const WIN_ERROR_ACCESS_DENIED: i32 = 5;
const WIN_ERROR_SHARING_VIOLATION: i32 = 32;
const WIN_ERROR_LOCK_VIOLATION: i32 = 33;

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicWriteRetryPolicy {
    pub max_attempts: usize,
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_total_delay_ms: u64,
}

impl Default for AtomicWriteRetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: DEFAULT_ATOMIC_RETRY_MAX_ATTEMPTS,
            initial_delay_ms: DEFAULT_ATOMIC_RETRY_INITIAL_DELAY_MS,
            max_delay_ms: DEFAULT_ATOMIC_RETRY_MAX_DELAY_MS,
            max_total_delay_ms: DEFAULT_ATOMIC_RETRY_MAX_TOTAL_DELAY_MS,
        }
    }
}

impl AtomicWriteRetryPolicy {
    pub const fn zero_delay(max_attempts: usize) -> Self {
        Self {
            max_attempts,
            initial_delay_ms: 0,
            max_delay_ms: 0,
            max_total_delay_ms: 0,
        }
    }

    pub fn effective_max_attempts(&self) -> usize {
        self.max_attempts.max(1)
    }

    pub fn delay_for_retry(&self, retry_index: usize, elapsed_ms: u64) -> u64 {
        if self.initial_delay_ms == 0 || self.max_total_delay_ms == 0 {
            return 0;
        }
        let remaining = self.max_total_delay_ms.saturating_sub(elapsed_ms);
        if remaining == 0 {
            return 0;
        }
        let shift = u32::try_from(retry_index).unwrap_or(u32::MAX).min(30);
        let scaled = self.initial_delay_ms.saturating_mul(1_u64 << shift);
        let capped = if self.max_delay_ms > 0 {
            scaled.min(self.max_delay_ms)
        } else {
            scaled
        };
        capped.min(remaining)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WriteWarning {
    PostSyncDeferred {
        path: PathBuf,
        attempts: usize,
        reason: String,
    },
    BackupCleanupDeferred {
        backup_path: PathBuf,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicWriteOutcome {
    pub bytes_written: u64,
    pub replace_attempts: usize,
    pub sync_attempts: usize,
    pub warnings: Vec<WriteWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanBackupCandidate {
    pub target_path: PathBuf,
    pub backup_path: PathBuf,
    pub byte_len: u64,
}

pub trait AtomicFileOps {
    fn stage_temp_file(&mut self, tmp_path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove_file(&mut self, path: &Path) -> std::io::Result<()>;
    fn exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn sync_file_write_handle(&mut self, path: &Path) -> std::io::Result<()>;
    fn sync_parent_dir(&mut self, parent: &Path) -> std::io::Result<()>;
    fn sleep(&mut self, delay: Duration);
}

#[derive(Debug, Default)]
pub struct StdAtomicFileOps;

impl AtomicFileOps for StdAtomicFileOps {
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

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn sync_file_write_handle(&mut self, path: &Path) -> std::io::Result<()> {
        let file = OpenOptions::new().write(true).open(path)?;
        file.sync_all()
    }

    fn sync_parent_dir(&mut self, parent: &Path) -> std::io::Result<()> {
        sync_parent_dir(parent)
    }

    fn sleep(&mut self, delay: Duration) {
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
    }
}

pub fn is_transient_file_lock_error(err: &std::io::Error) -> bool {
    if matches!(
        err.kind(),
        std::io::ErrorKind::PermissionDenied
            | std::io::ErrorKind::WouldBlock
            | std::io::ErrorKind::Interrupted
    ) {
        return true;
    }
    matches!(
        err.raw_os_error(),
        Some(WIN_ERROR_ACCESS_DENIED | WIN_ERROR_SHARING_VIOLATION | WIN_ERROR_LOCK_VIOLATION)
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectEnvelope {
    pub schema_version: u32,
    pub project: Project,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl ProjectEnvelope {
    pub fn v1(project: Project) -> Self {
        Self {
            schema_version: SCHEMA_VERSION_V1,
            project,
            extra_fields: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoadWarning {
    UnknownField { path: String, key: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadOutcome {
    pub project: Project,
    pub envelope_extra_fields: BTreeMap<String, serde_json::Value>,
    pub warnings: Vec<LoadWarning>,
}

impl LoadOutcome {
    pub fn into_envelope(self) -> ProjectEnvelope {
        ProjectEnvelope {
            schema_version: SCHEMA_VERSION_V1,
            project: self.project,
            extra_fields: self.envelope_extra_fields,
        }
    }
}

#[derive(Debug, Error)]
pub enum PersistError {
    #[error("unsupported schema_version {found:?}; expected {supported}")]
    UnsupportedSchemaVersion { found: Option<u32>, supported: u32 },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("failed to read project file '{}': {source}", path.display())]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("atomic write to '{}' failed: {source}", target.display())]
    AtomicWrite {
        target: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub fn encode_json(project: &Project) -> Result<String, PersistError> {
    let envelope = ProjectEnvelope::v1(project.clone());
    encode_envelope_json(&envelope)
}

pub fn encode_envelope_json(envelope: &ProjectEnvelope) -> Result<String, PersistError> {
    if envelope.schema_version != SCHEMA_VERSION_V1 {
        return Err(PersistError::UnsupportedSchemaVersion {
            found: Some(envelope.schema_version),
            supported: SCHEMA_VERSION_V1,
        });
    }
    let mut json = serde_json::to_string_pretty(envelope)?;
    json.push('\n');
    Ok(json)
}

pub fn decode_json(input: &str, registry: &dyn NodeRegistry) -> Result<LoadOutcome, PersistError> {
    let raw_value: serde_json::Value = serde_json::from_str(input)?;
    let root_obj = raw_value.as_object().ok_or_else(|| {
        serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "project envelope root must be a JSON object",
        ))
    })?;

    let version_val =
        root_obj
            .get("schema_version")
            .ok_or(PersistError::UnsupportedSchemaVersion {
                found: None,
                supported: SCHEMA_VERSION_V1,
            })?;

    let parsed_version = version_val.as_u64().and_then(|v| u32::try_from(v).ok());
    if parsed_version != Some(SCHEMA_VERSION_V1) {
        return Err(PersistError::UnsupportedSchemaVersion {
            found: parsed_version,
            supported: SCHEMA_VERSION_V1,
        });
    }

    let envelope: ProjectEnvelope = serde_json::from_value(raw_value)?;
    envelope.project.validate(registry)?;

    let mut warnings = Vec::new();
    collect_unknown_fields("$", &envelope.extra_fields, &mut warnings);
    collect_unknown_fields("$.project", &envelope.project.extra_fields, &mut warnings);
    collect_unknown_fields(
        "$.project.id_allocator",
        &envelope.project.id_allocator.extra_fields,
        &mut warnings,
    );

    for (asset_id, asset) in &envelope.project.audio_assets {
        let asset_path = format!("$.project.audio_assets.{}", asset_id.get());
        collect_unknown_fields(&asset_path, &asset.extra_fields, &mut warnings);
    }

    for (bus_id, meta) in &envelope.project.group_bus_meta {
        let meta_path = format!("$.project.group_bus_meta.{}", bus_id.get());
        collect_unknown_fields(&meta_path, &meta.extra_fields, &mut warnings);
    }

    for (track_id, track) in &envelope.project.tracks {
        let track_path = format!("$.project.tracks.{}", track_id.get());
        collect_unknown_fields(&track_path, &track.extra_fields, &mut warnings);

        let patch_path = format!("{track_path}.patch");
        collect_unknown_fields(&patch_path, &track.patch.extra_fields, &mut warnings);

        for (node_id, node) in &track.patch.nodes {
            let node_path = format!("{patch_path}.nodes.{}", node_id.get());
            collect_unknown_fields(&node_path, &node.extra_fields, &mut warnings);
        }
        for (edge_id, edge) in &track.patch.edges {
            let edge_path = format!("{patch_path}.edges.{}", edge_id.get());
            collect_unknown_fields(&edge_path, &edge.extra_fields, &mut warnings);
        }
        for (clip_id, clip) in &track.clips {
            let clip_path = format!("{track_path}.clips.{}", clip_id.get());
            collect_unknown_fields(&clip_path, &clip.extra_fields, &mut warnings);

            for (note_id, note) in &clip.notes {
                let note_path = format!("{clip_path}.notes.{}", note_id.get());
                collect_unknown_fields(&note_path, &note.extra_fields, &mut warnings);
            }
        }
        for (audio_clip_id, audio_clip) in &track.audio_clips {
            let audio_clip_path = format!("{track_path}.audio_clips.{}", audio_clip_id.get());
            collect_unknown_fields(&audio_clip_path, &audio_clip.extra_fields, &mut warnings);
        }
    }

    warnings.sort();

    Ok(LoadOutcome {
        project: envelope.project,
        envelope_extra_fields: envelope.extra_fields,
        warnings,
    })
}

pub fn save_atomic(path: &Path, project: &Project) -> Result<(), PersistError> {
    let envelope = ProjectEnvelope::v1(project.clone());
    save_envelope_atomic(path, &envelope)
}

pub fn save_envelope_atomic(path: &Path, envelope: &ProjectEnvelope) -> Result<(), PersistError> {
    let _outcome =
        save_envelope_atomic_with_report(path, envelope, AtomicWriteRetryPolicy::default())?;
    Ok(())
}

pub fn save_envelope_atomic_with_report(
    path: &Path,
    envelope: &ProjectEnvelope,
    policy: AtomicWriteRetryPolicy,
) -> Result<AtomicWriteOutcome, PersistError> {
    if envelope.schema_version != SCHEMA_VERSION_V1 {
        return Err(PersistError::UnsupportedSchemaVersion {
            found: Some(envelope.schema_version),
            supported: SCHEMA_VERSION_V1,
        });
    }
    let storage_policy = UdawStoragePolicy {
        retry_policy: policy,
        ..UdawStoragePolicy::default()
    };
    let journal = save_container_atomic(path, envelope, storage_policy)
        .map_err(|err| map_storage_write_error(path, err))?;
    Ok(map_commit_journal(journal))
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let _outcome = write_bytes_atomic_with_policy(path, bytes, AtomicWriteRetryPolicy::default())?;
    Ok(())
}

pub fn write_bytes_atomic_with_policy(
    path: &Path,
    bytes: &[u8],
    policy: AtomicWriteRetryPolicy,
) -> std::io::Result<AtomicWriteOutcome> {
    let mut ops = StdAtomicFileOps;
    let use_two_phase = cfg!(not(unix));
    write_bytes_atomic_with_ops(path, bytes, policy, use_two_phase, &mut ops)
}

pub fn write_bytes_atomic_with_ops<O: AtomicFileOps>(
    path: &Path,
    bytes: &[u8],
    policy: AtomicWriteRetryPolicy,
    use_two_phase_replace: bool,
    ops: &mut O,
) -> std::io::Result<AtomicWriteOutcome> {
    let parent = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project.json");
    let pid = std::process::id();
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));

    if let Err(source) = ops.stage_temp_file(&tmp_path, bytes) {
        let _ = ops.remove_file(&tmp_path);
        return Err(source);
    }

    let mut warnings = Vec::new();
    let replace_result = if use_two_phase_replace {
        let replace_ctx = TwoPhaseReplaceContext {
            tmp_path: &tmp_path,
            target: path,
            parent,
            file_name,
            pid,
            seq,
        };
        replace_file_two_phase_with_ops(&replace_ctx, policy, ops, &mut warnings)
    } else {
        replace_file_direct_with_ops(&tmp_path, path, policy, ops)
    };

    let replace_attempts = match replace_result {
        Ok(attempts) => attempts,
        Err(source) => {
            let _ = ops.remove_file(&tmp_path);
            return Err(source);
        }
    };

    let sync_attempts = post_replace_sync_with_ops(path, policy, ops, &mut warnings)?;

    if let Err(err) = ops.sync_parent_dir(parent)
        && !is_transient_file_lock_error(&err)
    {
        return Err(err);
    }

    Ok(AtomicWriteOutcome {
        bytes_written: bytes.len() as u64,
        replace_attempts,
        sync_attempts,
        warnings,
    })
}

pub fn sync_file_write_handle(path: &Path) -> std::io::Result<()> {
    let _attempts = sync_file_write_handle_with_policy(path, AtomicWriteRetryPolicy::default())?;
    Ok(())
}

pub fn sync_file_write_handle_with_policy(
    path: &Path,
    policy: AtomicWriteRetryPolicy,
) -> std::io::Result<usize> {
    let mut ops = StdAtomicFileOps;
    sync_file_write_handle_with_ops(path, policy, &mut ops)
}

pub fn sync_file_write_handle_with_ops<O: AtomicFileOps>(
    path: &Path,
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
) -> std::io::Result<usize> {
    retry_transient_io(policy, ops, |inner_ops| {
        inner_ops.sync_file_write_handle(path)
    })
    .map(|(_, attempts)| attempts)
}

pub fn detect_orphan_backups(target: &Path) -> std::io::Result<Vec<OrphanBackupCandidate>> {
    let parent = match target.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let Some(file_name) = target.file_name().and_then(|name| name.to_str()) else {
        return Ok(Vec::new());
    };
    let prefix = format!(".{file_name}.bak.");
    let mut candidates = Vec::new();

    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };

    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with(&prefix) {
            continue;
        }
        let metadata = entry.metadata()?;
        if !metadata.is_file() {
            continue;
        }
        candidates.push(OrphanBackupCandidate {
            target_path: target.to_path_buf(),
            backup_path: entry.path(),
            byte_len: metadata.len(),
        });
    }

    candidates.sort_by(|a, b| a.backup_path.cmp(&b.backup_path));
    Ok(candidates)
}

pub fn load_file(path: &Path, registry: &dyn NodeRegistry) -> Result<LoadOutcome, PersistError> {
    let migrations = MigrationRegistry::new(SCHEMA_VERSION_V1);
    let outcome = load_file_with_storage(path, UdawStoragePolicy::default(), &migrations, registry)?;
    Ok(LoadOutcome {
        project: outcome.project,
        envelope_extra_fields: outcome.envelope.extra_fields,
        warnings: outcome.report.warnings,
    })
}

pub fn load_file_with_storage(
    path: &Path,
    policy: UdawStoragePolicy,
    migration_registry: &MigrationRegistry,
    registry: &dyn NodeRegistry,
) -> Result<FallbackLoadOutcome, PersistError> {
    load_container_with_fallback(path, policy, migration_registry, registry)
        .map_err(|err| map_storage_read_error(path, err))
}

fn map_commit_journal(journal: AtomicCommitJournal) -> AtomicWriteOutcome {
    let warnings = journal
        .warnings
        .into_iter()
        .filter_map(|warning| match warning {
            AtomicCommitWarning::PostSyncDeferred {
                path,
                attempts,
                reason,
            } => Some(WriteWarning::PostSyncDeferred {
                path,
                attempts,
                reason,
            }),
            AtomicCommitWarning::BackupCleanupDeferred {
                backup_path,
                reason,
            } => Some(WriteWarning::BackupCleanupDeferred {
                backup_path,
                reason,
            }),
            AtomicCommitWarning::ParentDirSyncDeferred { .. } => None,
        })
        .collect();
    AtomicWriteOutcome {
        bytes_written: journal.bytes_written,
        replace_attempts: journal.replace_attempts,
        sync_attempts: journal.sync_attempts,
        warnings,
    }
}

fn map_storage_write_error(target: &Path, err: UdawStorageError) -> PersistError {
    match err {
        UdawStorageError::UnsupportedSchemaVersion { found, current } => {
            PersistError::UnsupportedSchemaVersion {
                found: Some(found),
                supported: current,
            }
        }
        UdawStorageError::MissingSchemaVersion => PersistError::UnsupportedSchemaVersion {
            found: None,
            supported: SCHEMA_VERSION_V1,
        },
        UdawStorageError::Json(source) => PersistError::Json(source),
        UdawStorageError::Model(source) => PersistError::Model(source),
        UdawStorageError::Io { path, source } => PersistError::AtomicWrite {
            target: path,
            source,
        },
        other => PersistError::AtomicWrite {
            target: target.to_path_buf(),
            source: std::io::Error::other(other.to_string()),
        },
    }
}

fn map_storage_read_error(path: &Path, err: UdawStorageError) -> PersistError {
    match err {
        UdawStorageError::UnsupportedSchemaVersion { found, current } => {
            PersistError::UnsupportedSchemaVersion {
                found: Some(found),
                supported: current,
            }
        }
        UdawStorageError::MissingSchemaVersion | UdawStorageError::InvalidSchemaVersion { .. } => {
            PersistError::UnsupportedSchemaVersion {
                found: None,
                supported: SCHEMA_VERSION_V1,
            }
        }
        UdawStorageError::Json(source) => PersistError::Json(source),
        UdawStorageError::Model(source) => PersistError::Model(source),
        UdawStorageError::Io { path, source } => PersistError::ReadFile { path, source },
        other => PersistError::ReadFile {
            path: path.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, other.to_string()),
        },
    }
}

fn collect_unknown_fields(
    path: &str,
    fields: &BTreeMap<String, serde_json::Value>,
    warnings: &mut Vec<LoadWarning>,
) {
    for key in fields.keys() {
        warnings.push(LoadWarning::UnknownField {
            path: path.to_owned(),
            key: key.clone(),
        });
    }
}

fn retry_transient_io<O, T, F>(
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
    mut op: F,
) -> std::io::Result<(T, usize)>
where
    O: AtomicFileOps,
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

fn replace_file_direct_with_ops<O: AtomicFileOps>(
    tmp_path: &Path,
    target: &Path,
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
) -> std::io::Result<usize> {
    retry_transient_io(policy, ops, |inner_ops| inner_ops.rename(tmp_path, target))
        .map(|(_, attempts)| attempts)
}

struct TwoPhaseReplaceContext<'a> {
    tmp_path: &'a Path,
    target: &'a Path,
    parent: &'a Path,
    file_name: &'a str,
    pid: u32,
    seq: u64,
}

fn replace_file_two_phase_with_ops<O: AtomicFileOps>(
    ctx: &TwoPhaseReplaceContext<'_>,
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
    warnings: &mut Vec<WriteWarning>,
) -> std::io::Result<usize> {
    let max_attempts = policy.effective_max_attempts();
    let mut total_attempts = 0_usize;

    match retry_transient_io(policy, ops, |inner_ops| {
        inner_ops.rename(ctx.tmp_path, ctx.target)
    }) {
        Ok(((), attempts)) => return Ok(attempts),
        Err(first_err) => {
            total_attempts = total_attempts.saturating_add(max_attempts);
            if !ops.exists(ctx.target) || ops.is_dir(ctx.target) {
                return Err(first_err);
            }
        }
    }

    let backup_path = ctx
        .parent
        .join(format!(".{}.bak.{}.{}", ctx.file_name, ctx.pid, ctx.seq));
    let (_, backup_attempts) = retry_transient_io(policy, ops, |inner_ops| {
        inner_ops.rename(ctx.target, &backup_path)
    })?;
    total_attempts = total_attempts.saturating_add(backup_attempts);

    match retry_transient_io(policy, ops, |inner_ops| {
        inner_ops.rename(ctx.tmp_path, ctx.target)
    }) {
        Ok(((), swap_attempts)) => {
            total_attempts = total_attempts.saturating_add(swap_attempts);
            if let Err(cleanup_err) =
                retry_transient_io(policy, ops, |inner_ops| inner_ops.remove_file(&backup_path))
            {
                warnings.push(WriteWarning::BackupCleanupDeferred {
                    backup_path,
                    reason: cleanup_err.to_string(),
                });
            }
            Ok(total_attempts)
        }
        Err(second_err) => {
            let _ = retry_transient_io(policy, ops, |inner_ops| {
                inner_ops.rename(&backup_path, ctx.target)
            });
            Err(second_err)
        }
    }
}

fn post_replace_sync_with_ops<O: AtomicFileOps>(
    path: &Path,
    policy: AtomicWriteRetryPolicy,
    ops: &mut O,
    warnings: &mut Vec<WriteWarning>,
) -> std::io::Result<usize> {
    match sync_file_write_handle_with_ops(path, policy, ops) {
        Ok(attempts) => Ok(attempts),
        Err(err) if is_transient_file_lock_error(&err) => {
            let attempts = policy.effective_max_attempts();
            warnings.push(WriteWarning::PostSyncDeferred {
                path: path.to_path_buf(),
                attempts,
                reason: err.to_string(),
            });
            Ok(attempts)
        }
        Err(err) => Err(err),
    }
}

#[cfg(unix)]
fn sync_parent_dir(parent: &Path) -> std::io::Result<()> {
    let dir = fs::File::open(parent)?;
    dir.sync_all()
}

#[cfg(not(unix))]
fn sync_parent_dir(_parent: &Path) -> std::io::Result<()> {
    Ok(())
}
