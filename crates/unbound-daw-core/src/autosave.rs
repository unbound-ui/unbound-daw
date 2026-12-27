use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::ProjectRevision;
use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::persistence::{LoadOutcome, PersistError};

pub const AUTOSAVE_MANIFEST_VERSION_V1: u32 = 1;
pub const DEFAULT_AUTOSAVE_MAX_SLOTS: usize = 8;
pub const MAX_AUTOSAVE_SLOTS: usize = 64;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosavePolicy {
    pub max_slots: usize,
    pub min_interval_secs: u64,
    pub min_revisions_delta: u64,
    pub enabled: bool,
}

impl Default for AutosavePolicy {
    fn default() -> Self {
        Self {
            max_slots: DEFAULT_AUTOSAVE_MAX_SLOTS,
            min_interval_secs: 60,
            min_revisions_delta: 1,
            enabled: true,
        }
    }
}

impl AutosavePolicy {
    pub fn validate(&self) -> Result<(), AutosaveError> {
        if self.max_slots == 0 || self.max_slots > MAX_AUTOSAVE_SLOTS {
            return Err(AutosaveError::InvalidPolicy(format!(
                "max_slots {} must be within 1..={MAX_AUTOSAVE_SLOTS}",
                self.max_slots
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveSlotEntry {
    pub slot_id: u64,
    pub sequence: u64,
    pub project_revision: ProjectRevision,
    pub saved_at_unix_ms: u64,
    pub byte_len: u64,
    pub fnv1a_64_checksum: u64,
    pub relative_file_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveManifest {
    pub manifest_version: u32,
    pub project_key: String,
    pub project_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_project_path: Option<PathBuf>,
    pub clean_shutdown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_clean_revision: Option<ProjectRevision>,
    pub next_sequence: u64,
    pub slots: Vec<AutosaveSlotEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryCandidate {
    pub slot_id: u64,
    pub sequence: u64,
    pub project_key: String,
    pub project_name: String,
    pub project_revision: ProjectRevision,
    pub saved_at_unix_ms: u64,
    pub slot_path: PathBuf,
    pub skipped_corrupt_slots: usize,
    pub slot: AutosaveSlotEntry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryAction {
    Recover,
    Discard,
    KeepBackup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryOutcome {
    Recovered {
        outcome: Box<LoadOutcome>,
        slot: AutosaveSlotEntry,
    },
    Discarded {
        removed_slots: usize,
    },
    BackedUp {
        backup_path: PathBuf,
        removed_slots: usize,
    },
}

#[derive(Debug, Error)]
pub enum AutosaveError {
    #[error("invalid autosave policy: {0}")]
    InvalidPolicy(String),
    #[error("invalid project key: {0}")]
    InvalidProjectKey(String),
    #[error("unsupported autosave manifest version {found:?}; expected {supported}")]
    UnsupportedManifestVersion { found: Option<u32>, supported: u32 },
    #[error("no healthy autosave recovery candidate found")]
    NoRecoveryCandidate,
    #[error(transparent)]
    Persist(#[from] PersistError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("autosave I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("autosave operation is not yet implemented")]
    NotImplemented,
}

pub const fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
        index += 1;
    }
    hash
}

pub fn write_autosave_slot(
    _slot_dir: &Path,
    _project_key: &str,
    _source_project_path: Option<&Path>,
    _project: &Project,
    _policy: &AutosavePolicy,
    _now_unix_ms: u64,
) -> Result<AutosaveSlotEntry, AutosaveError> {
    Err(AutosaveError::NotImplemented)
}

pub fn mark_clean_shutdown(
    _slot_dir: &Path,
    _clean_revision: ProjectRevision,
) -> Result<(), AutosaveError> {
    Err(AutosaveError::NotImplemented)
}

pub fn detect_recovery_candidate(
    _slot_dir: &Path,
    _registry: &dyn NodeRegistry,
) -> Result<Option<RecoveryCandidate>, AutosaveError> {
    Err(AutosaveError::NotImplemented)
}

pub fn apply_recovery_action(
    _slot_dir: &Path,
    _action: RecoveryAction,
    _registry: &dyn NodeRegistry,
) -> Result<RecoveryOutcome, AutosaveError> {
    Err(AutosaveError::NotImplemented)
}
