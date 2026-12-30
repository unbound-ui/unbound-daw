use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::content_pack::PackVersion;

pub const PACK_REGISTRY_SCHEMA_VERSION_V1: u32 = 1;
pub const MAX_ROLLBACK_VERSIONS: usize = 3;
pub const DEFAULT_SOFT_QUOTA_BYTES: u64 = 256 * 1024 * 1024;
pub const DEFAULT_HARD_QUOTA_BYTES: u64 = 512 * 1024 * 1024;
pub const M12_PACK_DEPENDENCIES_KEY: &str = "m12_pack_dependencies";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskQuotaConfig {
    pub soft_warn_bytes: u64,
    pub hard_limit_bytes: u64,
}

impl Default for DiskQuotaConfig {
    fn default() -> Self {
        Self {
            soft_warn_bytes: DEFAULT_SOFT_QUOTA_BYTES,
            hard_limit_bytes: DEFAULT_HARD_QUOTA_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskQuotaStatus {
    pub used_bytes: u64,
    pub soft_warn_bytes: u64,
    pub hard_limit_bytes: u64,
    pub soft_exceeded: bool,
    pub hard_exceeded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolutionPolicy {
    SkipConflicting,
    KeepRenamedCopy,
    OverwriteExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackConflictKind {
    DuplicateSameVersion,
    DowngradeAttempt,
    BuiltinPresetProtected,
    InstalledPresetCollision,
    DiskQuotaExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackConflictItem {
    pub kind: PackConflictKind,
    pub asset_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackConflictReport {
    pub conflicts: Vec<PackConflictItem>,
    pub projected_used_bytes: u64,
    pub quota_overflow_bytes: u64,
}

impl PackConflictReport {
    #[must_use]
    pub fn has_blocking_conflicts(&self) -> bool {
        self.conflicts.iter().any(|item| {
            matches!(
                item.kind,
                PackConflictKind::BuiltinPresetProtected | PackConflictKind::DiskQuotaExceeded
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackVersionSnapshot {
    pub semver: PackVersion,
    pub manifest_sha256: String,
    pub installed_at_unix_ms: u64,
    pub disk_bytes: u64,
    pub asset_ids: BTreeSet<String>,
    pub rollback_dir_rel: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledPackRecord {
    pub pack_id: String,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub active: PackVersionSnapshot,
    pub rollback_history: Vec<PackVersionSnapshot>,
}

impl InstalledPackRecord {
    #[must_use]
    pub fn total_disk_bytes(&self) -> u64 {
        let history_bytes: u64 = self.rollback_history.iter().map(|s| s.disk_bytes).sum();
        self.active.disk_bytes.saturating_add(history_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackInstallRequest {
    pub pack_id: String,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub semver: PackVersion,
    pub manifest_sha256: String,
    pub installed_at_unix_ms: u64,
    pub disk_bytes: u64,
    pub asset_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackInstallOutcome {
    pub pack_id: String,
    pub active_version: PackVersion,
    pub resolved_asset_ids: BTreeSet<String>,
    pub skipped_asset_ids: BTreeSet<String>,
    pub renamed_assets: BTreeMap<String, String>,
    pub quota_status: DiskQuotaStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackRegistryIndexV1 {
    pub schema_version: u32,
    pub packs: BTreeMap<String, InstalledPackRecord>,
    pub builtin_preset_ids: BTreeSet<String>,
    pub quota: DiskQuotaConfig,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackDependencyRef {
    pub pack_id: String,
    pub min_semver: PackVersion,
    pub asset_ids: BTreeSet<String>,
    pub manifest_sha256: String,
    pub relative_asset_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectPackDependenciesV1 {
    pub schema_version: u32,
    pub dependencies: Vec<PackDependencyRef>,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationItemStatus {
    MatchedExact,
    CompatibleUpgrade,
    NeedsPackInstall,
    FallbackToBuiltinWhitebox,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationPlanItem {
    pub pack_id: String,
    pub required_min_semver: PackVersion,
    pub installed_semver: Option<PackVersion>,
    pub status: MigrationItemStatus,
    pub normalized_paths: Vec<String>,
    pub fallback_builtin_preset_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationPlan {
    pub items: Vec<MigrationPlanItem>,
    pub missing_pack_count: usize,
    pub fallback_ready_count: usize,
}

#[derive(Debug, Error)]
pub enum PackRegistryError {
    #[error("pack '{0}' is not installed")]
    PackNotInstalled(String),
    #[error("pack '{0}' has no rollback history available")]
    NoRollbackAvailable(String),
    #[error("rollback version {version} not found for pack '{pack_id}'")]
    RollbackVersionNotFound {
        pack_id: String,
        version: PackVersion,
    },
    #[error("builtin read-only preset '{0}' cannot be overwritten")]
    BuiltinPresetProtected(String),
    #[error("disk quota exceeded by {overflow_bytes} bytes (limit {hard_limit_bytes})")]
    DiskQuotaExceeded {
        overflow_bytes: u64,
        hard_limit_bytes: u64,
    },
    #[error("checksum mismatch: expected {expected:#018x}, got {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("unsupported schema version {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
