use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::autosave::{
    AutosavePolicy, AutosaveSlotEntry, mark_clean_shutdown, write_autosave_slot,
};
use crate::id::ProjectRevision;
use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::persistence::{
    OrphanBackupCandidate, detect_orphan_backups, encode_envelope_json, write_bytes_atomic,
};
use crate::recovery_guard::validate_no_nul_bytes;
use crate::snapshot_recovery::{
    FrameVerificationIssue, ManifestEntry, RetentionPolicy, SelfHealedRecoveryReport,
    SnapshotFrameKind, SnapshotJournal, diagnose_checkpoint_chain, load_or_rebuild_manifest,
    recover_latest_healthy_with_self_heal,
};

use super::AutosaveRuntimeError;
use super::lease::{
    DEFAULT_HEARTBEAT_INTERVAL_MS, DEFAULT_LEASE_STALE_TIMEOUT_MS, LeaseAcquirePolicy,
    LeaseAcquireRequest, LeaseStatus, ProcessLivenessProbe, SessionLeaseRecord,
    acquire_session_lease, inspect_session_lease, refresh_session_heartbeat,
    release_session_lease_clean,
};

pub const DEFAULT_DEBOUNCE_MS: u64 = 3_000;
pub const DEFAULT_MAX_INTERVAL_MS: u64 = 30_000;
pub const DEFAULT_MIN_REVISION_DELTA: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveRuntimeConfig {
    pub debounce_ms: u64,
    pub max_interval_ms: u64,
    pub min_revision_delta: u64,
    pub heartbeat_interval_ms: u64,
    pub lease_stale_timeout_ms: u64,
    pub journal_retention: RetentionPolicy,
    pub legacy_autosave_policy: AutosavePolicy,
    pub sync_legacy_slot_on_base: bool,
    pub enabled: bool,
}

impl Default for AutosaveRuntimeConfig {
    fn default() -> Self {
        Self {
            debounce_ms: DEFAULT_DEBOUNCE_MS,
            max_interval_ms: DEFAULT_MAX_INTERVAL_MS,
            min_revision_delta: DEFAULT_MIN_REVISION_DELTA,
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            lease_stale_timeout_ms: DEFAULT_LEASE_STALE_TIMEOUT_MS,
            journal_retention: RetentionPolicy::default(),
            legacy_autosave_policy: AutosavePolicy::default(),
            sync_legacy_slot_on_base: true,
            enabled: true,
        }
    }
}

impl AutosaveRuntimeConfig {
    pub fn validate(&self) -> Result<(), AutosaveRuntimeError> {
        if self.max_interval_ms < self.debounce_ms {
            return Err(AutosaveRuntimeError::InvalidConfig(format!(
                "max_interval_ms ({}) must be >= debounce_ms ({})",
                self.max_interval_ms, self.debounce_ms
            )));
        }
        if self.heartbeat_interval_ms == 0 {
            return Err(AutosaveRuntimeError::InvalidConfig(
                "heartbeat_interval_ms must be > 0".to_owned(),
            ));
        }
        if self.lease_stale_timeout_ms < self.heartbeat_interval_ms {
            return Err(AutosaveRuntimeError::InvalidConfig(format!(
                "lease_stale_timeout_ms ({}) must be >= heartbeat_interval_ms ({})",
                self.lease_stale_timeout_ms, self.heartbeat_interval_ms
            )));
        }
        self.journal_retention.validate()?;
        self.legacy_autosave_policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutosaveTriggerReason {
    DebounceElapsed,
    MaxIntervalElapsed,
    ManualCheckpoint,
    ForcedFlush,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveTickOutcome {
    Idle,
    Deferred {
        next_due_unix_ms: u64,
    },
    HeartbeatOnly,
    Saved {
        entry: ManifestEntry,
        trigger: AutosaveTriggerReason,
        synced_legacy_slot: Option<AutosaveSlotEntry>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashRecoveryInspection {
    pub lease_status: LeaseStatus,
    pub needs_recovery: bool,
    pub manifest_rebuilt: bool,
    pub latest_healthy_seq: Option<u64>,
    pub skipped_corrupt_frames: Vec<FrameVerificationIssue>,
    pub orphan_backups: Vec<OrphanBackupCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceCrashRecoveryResult {
    pub healed: SelfHealedRecoveryReport,
    pub committed_target_path: Option<PathBuf>,
}

pub struct AutosaveRuntime {
    workspace_dir: PathBuf,
    project_key: String,
    source_project_path: Option<PathBuf>,
    config: AutosaveRuntimeConfig,
    lease: SessionLeaseRecord,
    initial_lease_status: LeaseStatus,
    journal: SnapshotJournal,
    first_dirty_unix_ms: Option<u64>,
    last_dirty_unix_ms: Option<u64>,
    dirty_revision: Option<ProjectRevision>,
    last_saved_revision: Option<ProjectRevision>,
    last_saved_unix_ms: Option<u64>,
    last_heartbeat_unix_ms: u64,
}

pub struct AutosaveRuntimeOpenParams<'a> {
    pub workspace_dir: PathBuf,
    pub project_key: String,
    pub source_project_path: Option<PathBuf>,
    pub session_id: String,
    pub pid: u32,
    pub config: AutosaveRuntimeConfig,
    pub now_unix_ms: u64,
    pub probe: &'a dyn ProcessLivenessProbe,
}

impl AutosaveRuntime {
    pub fn open(params: AutosaveRuntimeOpenParams<'_>) -> Result<Self, AutosaveRuntimeError> {
        params.config.validate()?;
        let lease_policy = LeaseAcquirePolicy {
            stale_timeout_ms: params.config.lease_stale_timeout_ms,
            heartbeat_interval_ms: params.config.heartbeat_interval_ms,
            allow_takeover_stale: true,
            force_takeover_active: false,
        };
        let lease_request = LeaseAcquireRequest {
            session_id: &params.session_id,
            project_key: &params.project_key,
            pid: params.pid,
            policy: lease_policy,
            now_unix_ms: params.now_unix_ms,
        };
        let (lease, initial_lease_status) =
            acquire_session_lease(&params.workspace_dir, &lease_request, params.probe)?;
        let mut journal =
            SnapshotJournal::open(&params.workspace_dir, params.config.journal_retention)?;
        journal.set_project_key(params.project_key.clone());

        Ok(Self {
            workspace_dir: params.workspace_dir,
            project_key: params.project_key,
            source_project_path: params.source_project_path,
            config: params.config,
            lease,
            initial_lease_status,
            journal,
            first_dirty_unix_ms: None,
            last_dirty_unix_ms: None,
            dirty_revision: None,
            last_saved_revision: None,
            last_saved_unix_ms: None,
            last_heartbeat_unix_ms: params.now_unix_ms,
        })
    }

    pub fn workspace_dir(&self) -> &Path {
        &self.workspace_dir
    }

    pub fn lease(&self) -> &SessionLeaseRecord {
        &self.lease
    }

    pub fn initial_lease_status(&self) -> &LeaseStatus {
        &self.initial_lease_status
    }

    pub fn journal(&self) -> &SnapshotJournal {
        &self.journal
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty_revision.is_some()
    }

    pub fn mark_dirty(&mut self, revision: ProjectRevision, now_unix_ms: u64) {
        if self.first_dirty_unix_ms.is_none() {
            self.first_dirty_unix_ms = Some(now_unix_ms);
        }
        self.last_dirty_unix_ms = Some(now_unix_ms);
        self.dirty_revision = Some(revision);
    }

    pub fn tick(
        &mut self,
        project: &Project,
        now_unix_ms: u64,
    ) -> Result<AutosaveTickOutcome, AutosaveRuntimeError> {
        let mut heartbeat_refreshed = false;
        if now_unix_ms.saturating_sub(self.last_heartbeat_unix_ms)
            >= self.config.heartbeat_interval_ms
        {
            refresh_session_heartbeat(&self.workspace_dir, &mut self.lease, now_unix_ms)?;
            self.last_heartbeat_unix_ms = now_unix_ms;
            heartbeat_refreshed = true;
        }

        if !self.config.enabled {
            return Ok(if heartbeat_refreshed {
                AutosaveTickOutcome::HeartbeatOnly
            } else {
                AutosaveTickOutcome::Idle
            });
        }

        let Some(first_dirty) = self.first_dirty_unix_ms else {
            return Ok(if heartbeat_refreshed {
                AutosaveTickOutcome::HeartbeatOnly
            } else {
                AutosaveTickOutcome::Idle
            });
        };
        let last_dirty = self.last_dirty_unix_ms.unwrap_or(first_dirty);

        let rev_delta = match self.last_saved_revision {
            Some(saved_rev) => project.revision.get().saturating_sub(saved_rev.get()),
            None => self.config.min_revision_delta.max(1),
        };
        if rev_delta < self.config.min_revision_delta {
            return Ok(if heartbeat_refreshed {
                AutosaveTickOutcome::HeartbeatOnly
            } else {
                AutosaveTickOutcome::Idle
            });
        }

        let debounce_due = last_dirty.saturating_add(self.config.debounce_ms);
        let max_interval_due = first_dirty.saturating_add(self.config.max_interval_ms);
        let trigger = if now_unix_ms >= max_interval_due {
            Some(AutosaveTriggerReason::MaxIntervalElapsed)
        } else if now_unix_ms >= debounce_due {
            Some(AutosaveTriggerReason::DebounceElapsed)
        } else {
            None
        };

        let Some(trigger_reason) = trigger else {
            let next_due_unix_ms = debounce_due.min(max_interval_due);
            return Ok(AutosaveTickOutcome::Deferred { next_due_unix_ms });
        };

        self.commit_snapshot(project, now_unix_ms, trigger_reason, false)
    }

    pub fn flush_now(
        &mut self,
        project: &Project,
        now_unix_ms: u64,
    ) -> Result<AutosaveTickOutcome, AutosaveRuntimeError> {
        self.commit_snapshot(
            project,
            now_unix_ms,
            AutosaveTriggerReason::ForcedFlush,
            false,
        )
    }

    pub fn checkpoint_before_manual_save(
        &mut self,
        project: &Project,
        now_unix_ms: u64,
    ) -> Result<AutosaveTickOutcome, AutosaveRuntimeError> {
        self.commit_snapshot(
            project,
            now_unix_ms,
            AutosaveTriggerReason::ManualCheckpoint,
            true,
        )
    }

    pub fn shutdown_cleanly(
        &mut self,
        clean_revision: ProjectRevision,
        now_unix_ms: u64,
    ) -> Result<(), AutosaveRuntimeError> {
        self.journal.mark_clean_shutdown(now_unix_ms)?;
        mark_clean_shutdown(&self.workspace_dir, clean_revision)?;
        release_session_lease_clean(&self.workspace_dir, &mut self.lease, now_unix_ms)?;
        self.first_dirty_unix_ms = None;
        self.last_dirty_unix_ms = None;
        self.dirty_revision = None;
        self.last_saved_revision = Some(clean_revision);
        self.last_saved_unix_ms = Some(now_unix_ms);
        self.last_heartbeat_unix_ms = now_unix_ms;
        Ok(())
    }

    fn commit_snapshot(
        &mut self,
        project: &Project,
        now_unix_ms: u64,
        trigger: AutosaveTriggerReason,
        force_legacy_sync: bool,
    ) -> Result<AutosaveTickOutcome, AutosaveRuntimeError> {
        let entry = self.journal.commit_project_at(project, now_unix_ms)?;
        let should_sync_legacy = force_legacy_sync
            || (self.config.sync_legacy_slot_on_base && entry.kind == SnapshotFrameKind::Base);
        let synced_legacy_slot = if should_sync_legacy {
            Some(write_autosave_slot(
                &self.workspace_dir,
                &self.project_key,
                self.source_project_path.as_deref(),
                project,
                &self.config.legacy_autosave_policy,
                now_unix_ms,
            )?)
        } else {
            None
        };

        refresh_session_heartbeat(&self.workspace_dir, &mut self.lease, now_unix_ms)?;
        self.last_heartbeat_unix_ms = now_unix_ms;
        self.first_dirty_unix_ms = None;
        self.last_dirty_unix_ms = None;
        self.dirty_revision = None;
        self.last_saved_revision = Some(project.revision);
        self.last_saved_unix_ms = Some(now_unix_ms);

        Ok(AutosaveTickOutcome::Saved {
            entry,
            trigger,
            synced_legacy_slot,
        })
    }
}

pub fn inspect_workspace_recovery(
    workspace_dir: &Path,
    source_project_path: Option<&Path>,
    stale_timeout_ms: u64,
    now_unix_ms: u64,
    probe: &dyn ProcessLivenessProbe,
) -> Result<CrashRecoveryInspection, AutosaveRuntimeError> {
    let lease_status = inspect_session_lease(
        workspace_dir,
        None,
        None,
        stale_timeout_ms,
        now_unix_ms,
        probe,
    )?;

    let (manifest_rebuilt, latest_healthy_seq, skipped_corrupt_frames, manifest_unclean) =
        match load_or_rebuild_manifest(workspace_dir) {
            Ok(rebuild) => {
                let mut scan = diagnose_checkpoint_chain(workspace_dir, &rebuild.manifest);
                for issue in rebuild.skipped_corrupt_files {
                    if !scan
                        .corrupt_issues
                        .iter()
                        .any(|e| e.seq == issue.seq && e.file_name == issue.file_name)
                    {
                        scan.corrupt_issues.push(issue);
                    }
                }
                scan.corrupt_issues.sort_by_key(|i| i.seq);
                (
                    rebuild.rebuilt_from_disk,
                    scan.latest_healthy_seq,
                    scan.corrupt_issues,
                    !rebuild.manifest.clean_shutdown,
                )
            }
            Err(_) => (false, None, Vec::new(), false),
        };

    let orphan_backups = match source_project_path {
        Some(target) => {
            detect_orphan_backups(target).map_err(|source| AutosaveRuntimeError::Io {
                path: target.to_path_buf(),
                source,
            })?
        }
        None => Vec::new(),
    };

    let lease_indicates_crash = matches!(
        lease_status,
        LeaseStatus::UncleanCrash { .. } | LeaseStatus::CorruptLockFile { .. }
    );
    let needs_recovery =
        (lease_indicates_crash || manifest_unclean) && latest_healthy_seq.is_some();

    Ok(CrashRecoveryInspection {
        lease_status,
        needs_recovery,
        manifest_rebuilt,
        latest_healthy_seq,
        skipped_corrupt_frames,
        orphan_backups,
    })
}

pub fn recover_workspace_after_crash(
    workspace_dir: &Path,
    target_project_path: Option<&Path>,
    persist_rebuilt_manifest: bool,
    registry: &dyn NodeRegistry,
) -> Result<WorkspaceCrashRecoveryResult, AutosaveRuntimeError> {
    let healed =
        recover_latest_healthy_with_self_heal(workspace_dir, persist_rebuilt_manifest, registry)?;

    let committed_target_path = if let Some(target) = target_project_path {
        validate_no_nul_bytes(target)?;
        let envelope = healed.recovery.outcome.clone().into_envelope();
        let json = encode_envelope_json(&envelope)?;
        write_bytes_atomic(target, json.as_bytes()).map_err(|source| AutosaveRuntimeError::Io {
            path: target.to_path_buf(),
            source,
        })?;
        Some(target.to_path_buf())
    } else {
        None
    };

    Ok(WorkspaceCrashRecoveryResult {
        healed,
        committed_target_path,
    })
}
