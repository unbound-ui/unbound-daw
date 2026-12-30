use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::autosave_runtime::AutosaveRuntimeError;
use crate::project_doctor::ProjectDoctorError;

pub const DEFAULT_ORPHAN_RETENTION_DAYS: u64 = 14;
pub const DEFAULT_RECOVERY_QUOTA_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryIssueCategory {
    CleanWorkspace,
    UncleanCrashSession,
    CorruptProjectFile,
    OrphanSnapshotsAvailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepairComparisonView {
    pub original_sha256: String,
    pub repaired_sha256: Option<String>,
    pub was_corrupted: bool,
    pub repaired: bool,
    pub tracks_before: usize,
    pub tracks_after: usize,
    pub clips_before: usize,
    pub clips_after: usize,
    pub notes_before: usize,
    pub notes_after: usize,
    pub audio_clips_before: usize,
    pub audio_clips_after: usize,
    pub degraded_node_count: usize,
    pub finding_count: usize,
    pub salvage_ratio: f64,
    pub quarantine_backup_path: Option<PathBuf>,
    pub quarantine_sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrphanArtifactKind {
    SnapshotFrame,
    OrphanBackup,
    QuarantineArchive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanSnapshotCandidate {
    pub path: PathBuf,
    pub byte_len: u64,
    pub age_days: u64,
    pub kind: OrphanArtifactKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanSnapshotItem {
    pub path: PathBuf,
    pub byte_len: u64,
    pub age_days: u64,
    pub kind: OrphanArtifactKind,
    pub protected_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanSnapshotPolicy {
    pub max_retention_days: u64,
    pub max_total_bytes: u64,
}

impl Default for OrphanSnapshotPolicy {
    fn default() -> Self {
        Self {
            max_retention_days: DEFAULT_ORPHAN_RETENTION_DAYS,
            max_total_bytes: DEFAULT_RECOVERY_QUOTA_BYTES,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanSnapshotPlan {
    pub reclaimable_items: Vec<OrphanSnapshotItem>,
    pub protected_items: Vec<OrphanSnapshotItem>,
    pub total_reclaimable_bytes: u64,
    pub total_protected_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanCleanupOutcome {
    pub removed_files: usize,
    pub reclaimed_bytes: u64,
    pub protected_preserved: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryWizardSnapshot {
    pub category: RecoveryIssueCategory,
    pub needs_recovery: bool,
    pub latest_healthy_seq: Option<u64>,
    pub skipped_corrupt_frame_count: usize,
    pub repair_comparison: Option<RepairComparisonView>,
    pub orphan_plan: OrphanSnapshotPlan,
}

#[derive(Debug, Error)]
pub enum RecoveryOrchestratorError {
    #[error(transparent)]
    Autosave(#[from] AutosaveRuntimeError),
    #[error(transparent)]
    Doctor(#[from] ProjectDoctorError),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
