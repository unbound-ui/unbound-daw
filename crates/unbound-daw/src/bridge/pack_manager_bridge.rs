use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;
use unbound_daw_core::content_pack::{
    ContentPackError, PackCategory, PackManifestV1, PackUnpackLimits, PackVersion,
    SignatureTrustLevel, TrustedKeyring, VerifiedPackArchive, parse_and_verify_pack,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::pack_registry::{
    ArchiveMigrationEngine, ConflictResolutionPolicy, DiskQuotaConfig, DiskQuotaStatus,
    InstalledPackRecord, MigrationItemStatus, MigrationPlan, PackConflictReport,
    PackInstallOutcome, PackInstallRequest, PackRegistryError, PackRegistryIndexV1,
};

use crate::views::pack_manager::copy::{
    COPY_STATUS_BLOCKED, COPY_STATUS_CONFLICT_UPDATED, COPY_STATUS_INSTALLED,
    COPY_STATUS_NO_ROLLBACK, COPY_STATUS_READY, COPY_STATUS_ROLLED_BACK, COPY_STATUS_UNINSTALLED,
};
use crate::views::pack_manager::state::{
    PackCategoryFilter, PackConflictChoice, PackListItemVm, PackManagerAction,
    PackManagerViewState, PackTrustBadge, apply_pack_manager_action,
};

const COPY_STATUS_VERIFIED: &str = "扩展内容包签名校验通过，可以安全安装";
const COPY_STATUS_RECOVERY_READY: &str = "已完成工程扩展包依赖核对";
const COPY_STATUS_RECOVERY_APPLIED: &str = "已应用内置白盒音色恢复方案";
const COPY_STATUS_QUOTA_EXCEEDED: &str = "已达最大存储配额，请先卸载部分扩展包";
const COPY_STATUS_BUILTIN_PROTECTED: &str = "内置只读音色受保护，无法被扩展包覆盖";
const COPY_STATUS_FAILED: &str = "操作未完成，请检查扩展内容包状态后重试";

const COPY_RECOVERY_EXACT: &str = "已精确匹配";
const COPY_RECOVERY_COMPATIBLE: &str = "兼容新版已满足";
const COPY_RECOVERY_MISSING: &str = "需离线导入扩展包";
const COPY_RECOVERY_FALLBACK: &str = "可降级至内置白盒音色";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackBridgePhase {
    Idle,
    Verified,
    Installed,
    RolledBack,
    Uninstalled,
    RestoredFromMigration,
    Blocked,
    Failed,
}

#[derive(Debug, Error)]
pub enum PackBridgeError {
    #[error("content pack error: {0}")]
    ContentPack(#[from] ContentPackError),
    #[error("pack registry error: {0}")]
    Registry(#[from] PackRegistryError),
    #[error("pack id must not be empty")]
    EmptyPackId,
    #[error("pack '{0}' was not accepted due to untrusted signature state")]
    SignatureRejected(String),
    #[error("no pending asset recovery plan available")]
    NoRecoveryPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackVerificationSummary {
    pub pack_id: String,
    pub semver: PackVersion,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub category: PackCategory,
    pub tags_zh: BTreeSet<String>,
    pub trust_level: SignatureTrustLevel,
    pub trust_badge: PackTrustBadge,
    pub manifest_sha256_hex: String,
    pub asset_count: usize,
    pub total_uncompressed_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetRecoveryItemStatus {
    ExactMatch,
    CompatibleUpgrade,
    MissingRequiresInstall,
    FallbackWhiteboxReady,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRecoveryItemVm {
    pub pack_id: String,
    pub required_min_semver: PackVersion,
    pub installed_semver: Option<PackVersion>,
    pub status: AssetRecoveryItemStatus,
    pub status_label_zh: &'static str,
    pub normalized_paths: Vec<String>,
    pub fallback_builtin_preset_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRecoveryReport {
    pub items: Vec<AssetRecoveryItemVm>,
    pub matched_count: usize,
    pub compatible_upgrade_count: usize,
    pub missing_pack_count: usize,
    pub fallback_ready_count: usize,
    pub all_resolved: bool,
}

#[must_use]
pub const fn map_trust_level_to_badge(level: SignatureTrustLevel) -> PackTrustBadge {
    match level {
        SignatureTrustLevel::OfficialVerified => PackTrustBadge::Official,
        SignatureTrustLevel::UserTrustedPublisher => PackTrustBadge::TrustedPublisher,
        SignatureTrustLevel::UnsignedRejected | SignatureTrustLevel::TamperedRejected => {
            PackTrustBadge::Blocked
        }
    }
}

#[must_use]
pub const fn map_pack_category_to_filter(category: PackCategory) -> PackCategoryFilter {
    match category {
        PackCategory::Synth | PackCategory::MixedBundle => PackCategoryFilter::Synth,
        PackCategory::FxChain => PackCategoryFilter::FxChain,
        PackCategory::DrumKit => PackCategoryFilter::DrumKit,
        PackCategory::ProjectTemplate => PackCategoryFilter::ProjectTemplate,
    }
}

#[must_use]
pub const fn map_conflict_choice_to_policy(choice: PackConflictChoice) -> ConflictResolutionPolicy {
    match choice {
        PackConflictChoice::Skip => ConflictResolutionPolicy::SkipConflicting,
        PackConflictChoice::RenameCopy => ConflictResolutionPolicy::KeepRenamedCopy,
        PackConflictChoice::Overwrite => ConflictResolutionPolicy::OverwriteExisting,
    }
}

#[must_use]
pub const fn map_policy_to_conflict_choice(policy: ConflictResolutionPolicy) -> PackConflictChoice {
    match policy {
        ConflictResolutionPolicy::SkipConflicting => PackConflictChoice::Skip,
        ConflictResolutionPolicy::KeepRenamedCopy => PackConflictChoice::RenameCopy,
        ConflictResolutionPolicy::OverwriteExisting => PackConflictChoice::Overwrite,
    }
}

#[must_use]
pub const fn map_migration_status(status: MigrationItemStatus) -> AssetRecoveryItemStatus {
    match status {
        MigrationItemStatus::MatchedExact => AssetRecoveryItemStatus::ExactMatch,
        MigrationItemStatus::CompatibleUpgrade => AssetRecoveryItemStatus::CompatibleUpgrade,
        MigrationItemStatus::NeedsPackInstall => AssetRecoveryItemStatus::MissingRequiresInstall,
        MigrationItemStatus::FallbackToBuiltinWhitebox => {
            AssetRecoveryItemStatus::FallbackWhiteboxReady
        }
    }
}

#[must_use]
pub const fn asset_recovery_status_label(status: AssetRecoveryItemStatus) -> &'static str {
    match status {
        AssetRecoveryItemStatus::ExactMatch => COPY_RECOVERY_EXACT,
        AssetRecoveryItemStatus::CompatibleUpgrade => COPY_RECOVERY_COMPATIBLE,
        AssetRecoveryItemStatus::MissingRequiresInstall => COPY_RECOVERY_MISSING,
        AssetRecoveryItemStatus::FallbackWhiteboxReady => COPY_RECOVERY_FALLBACK,
    }
}

#[must_use]
pub fn pack_manifest_to_item_vm(
    manifest: &PackManifestV1,
    trust_level: SignatureTrustLevel,
    installed: bool,
    disk_bytes: u64,
    rollback_versions: Vec<String>,
) -> PackListItemVm {
    PackListItemVm {
        pack_id: manifest.pack_id.clone(),
        display_name_zh: manifest.display_name_zh.clone(),
        publisher_zh: manifest.publisher_zh.clone(),
        version_label: manifest.semver.to_string(),
        category: map_pack_category_to_filter(manifest.category),
        tags_zh: manifest.tags_zh.clone(),
        trust_badge: map_trust_level_to_badge(trust_level),
        installed,
        disk_bytes,
        rollback_versions,
    }
}

fn build_install_request(
    archive: &VerifiedPackArchive,
    installed_at_unix_ms: u64,
) -> PackInstallRequest {
    let asset_ids = archive
        .manifest
        .entries
        .iter()
        .map(|entry| entry.asset_id.clone())
        .collect();
    PackInstallRequest {
        pack_id: archive.manifest.pack_id.clone(),
        display_name_zh: archive.manifest.display_name_zh.clone(),
        publisher_zh: archive.manifest.publisher_zh.clone(),
        semver: archive.manifest.semver,
        manifest_sha256: archive.manifest_sha256_hex.clone(),
        installed_at_unix_ms,
        disk_bytes: archive.total_uncompressed_bytes as u64,
        asset_ids,
    }
}

fn record_to_item_vm(
    record: &InstalledPackRecord,
    cached: Option<&PackVerificationSummary>,
) -> PackListItemVm {
    let rollback_versions = record
        .rollback_history
        .iter()
        .map(|snap| snap.semver.to_string())
        .collect();
    let (category, tags_zh, trust_badge) = match cached {
        Some(summary) => (
            map_pack_category_to_filter(summary.category),
            summary.tags_zh.clone(),
            summary.trust_badge,
        ),
        None => (
            PackCategoryFilter::Synth,
            BTreeSet::new(),
            PackTrustBadge::TrustedPublisher,
        ),
    };
    PackListItemVm {
        pack_id: record.pack_id.clone(),
        display_name_zh: record.display_name_zh.clone(),
        publisher_zh: record.publisher_zh.clone(),
        version_label: record.active.semver.to_string(),
        category,
        tags_zh,
        trust_badge,
        installed: true,
        disk_bytes: record.total_disk_bytes(),
        rollback_versions,
    }
}

fn migration_plan_to_recovery_report(plan: &MigrationPlan) -> AssetRecoveryReport {
    let mut matched_count = 0_usize;
    let mut compatible_upgrade_count = 0_usize;
    let mut items = Vec::with_capacity(plan.items.len());

    for item in &plan.items {
        let status = map_migration_status(item.status);
        match status {
            AssetRecoveryItemStatus::ExactMatch => matched_count += 1,
            AssetRecoveryItemStatus::CompatibleUpgrade => compatible_upgrade_count += 1,
            AssetRecoveryItemStatus::MissingRequiresInstall
            | AssetRecoveryItemStatus::FallbackWhiteboxReady => {}
        }
        items.push(AssetRecoveryItemVm {
            pack_id: item.pack_id.clone(),
            required_min_semver: item.required_min_semver,
            installed_semver: item.installed_semver,
            status,
            status_label_zh: asset_recovery_status_label(status),
            normalized_paths: item.normalized_paths.clone(),
            fallback_builtin_preset_id: item.fallback_builtin_preset_id.clone(),
        });
    }

    let all_resolved = plan.missing_pack_count == 0;
    AssetRecoveryReport {
        items,
        matched_count,
        compatible_upgrade_count,
        missing_pack_count: plan.missing_pack_count,
        fallback_ready_count: plan.fallback_ready_count,
        all_resolved,
    }
}

pub struct PackManagerBridge {
    registry: PackRegistryIndexV1,
    keyring: TrustedKeyring,
    limits: PackUnpackLimits,
    verified_cache: BTreeMap<String, PackVerificationSummary>,
    blocked_items: BTreeMap<String, PackListItemVm>,
    last_migration_plan: Option<MigrationPlan>,
    last_recovery_report: Option<AssetRecoveryReport>,
    phase: PackBridgePhase,
    last_status_zh: &'static str,
}

impl Default for PackManagerBridge {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl PackManagerBridge {
    #[must_use]
    pub fn new(
        keyring: TrustedKeyring,
        quota: DiskQuotaConfig,
        builtin_preset_ids: BTreeSet<String>,
    ) -> Self {
        Self {
            registry: PackRegistryIndexV1::new(quota, builtin_preset_ids),
            keyring,
            limits: PackUnpackLimits::default(),
            verified_cache: BTreeMap::new(),
            blocked_items: BTreeMap::new(),
            last_migration_plan: None,
            last_recovery_report: None,
            phase: PackBridgePhase::Idle,
            last_status_zh: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn with_defaults() -> Self {
        Self::new(
            TrustedKeyring::new(),
            DiskQuotaConfig::default(),
            BTreeSet::new(),
        )
    }

    #[must_use]
    pub fn with_limits(mut self, limits: PackUnpackLimits) -> Self {
        self.limits = limits;
        self
    }

    #[must_use]
    pub fn registry(&self) -> &PackRegistryIndexV1 {
        &self.registry
    }

    #[must_use]
    pub fn keyring(&self) -> &TrustedKeyring {
        &self.keyring
    }

    #[must_use]
    pub fn phase(&self) -> PackBridgePhase {
        self.phase
    }

    #[must_use]
    pub fn last_status_zh(&self) -> &'static str {
        self.last_status_zh
    }

    #[must_use]
    pub fn quota_status(&self) -> DiskQuotaStatus {
        self.registry.quota_status()
    }

    #[must_use]
    pub fn last_recovery_report(&self) -> Option<&AssetRecoveryReport> {
        self.last_recovery_report.as_ref()
    }

    #[must_use]
    pub fn verified_summary(&self, pack_id: &str) -> Option<&PackVerificationSummary> {
        self.verified_cache.get(pack_id)
    }

    pub fn verify_archive(
        &mut self,
        archive_bytes: &[u8],
    ) -> Result<PackVerificationSummary, PackBridgeError> {
        let verified = match parse_and_verify_pack(archive_bytes, &self.keyring, &self.limits) {
            Ok(v) => v,
            Err(err) => {
                self.phase = PackBridgePhase::Blocked;
                self.last_status_zh = COPY_STATUS_BLOCKED;
                return Err(PackBridgeError::ContentPack(err));
            }
        };

        let summary = self.record_verification(&verified)?;
        Ok(summary)
    }

    fn record_verification(
        &mut self,
        verified: &VerifiedPackArchive,
    ) -> Result<PackVerificationSummary, PackBridgeError> {
        let trust_badge = map_trust_level_to_badge(verified.trust_level);
        let summary = PackVerificationSummary {
            pack_id: verified.manifest.pack_id.clone(),
            semver: verified.manifest.semver,
            display_name_zh: verified.manifest.display_name_zh.clone(),
            publisher_zh: verified.manifest.publisher_zh.clone(),
            category: verified.manifest.category,
            tags_zh: verified.manifest.tags_zh.clone(),
            trust_level: verified.trust_level,
            trust_badge,
            manifest_sha256_hex: verified.manifest_sha256_hex.clone(),
            asset_count: verified.manifest.entries.len(),
            total_uncompressed_bytes: verified.total_uncompressed_bytes,
        };

        if trust_badge == PackTrustBadge::Blocked {
            let blocked_vm = pack_manifest_to_item_vm(
                &verified.manifest,
                verified.trust_level,
                false,
                verified.total_uncompressed_bytes as u64,
                Vec::new(),
            );
            self.blocked_items
                .insert(verified.manifest.pack_id.clone(), blocked_vm);
            self.phase = PackBridgePhase::Blocked;
            self.last_status_zh = COPY_STATUS_BLOCKED;
            return Err(PackBridgeError::SignatureRejected(
                verified.manifest.pack_id.clone(),
            ));
        }

        self.blocked_items.remove(&verified.manifest.pack_id);
        self.verified_cache
            .insert(summary.pack_id.clone(), summary.clone());
        self.phase = PackBridgePhase::Verified;
        self.last_status_zh = COPY_STATUS_VERIFIED;
        Ok(summary)
    }

    #[must_use]
    pub fn preview_conflicts(
        &self,
        archive: &VerifiedPackArchive,
        installed_at_unix_ms: u64,
    ) -> PackConflictReport {
        let request = build_install_request(archive, installed_at_unix_ms);
        self.registry.scan_conflicts(&request)
    }

    pub fn install_verified(
        &mut self,
        archive: &VerifiedPackArchive,
        choice: PackConflictChoice,
        installed_at_unix_ms: u64,
    ) -> Result<PackInstallOutcome, PackBridgeError> {
        let _ = self.record_verification(archive)?;
        let request = build_install_request(archive, installed_at_unix_ms);
        let policy = map_conflict_choice_to_policy(choice);
        match self.registry.install_or_upgrade(request, policy) {
            Ok(outcome) => {
                self.phase = PackBridgePhase::Installed;
                self.last_status_zh = COPY_STATUS_INSTALLED;
                Ok(outcome)
            }
            Err(err) => {
                self.phase = PackBridgePhase::Failed;
                self.last_status_zh = match &err {
                    PackRegistryError::DiskQuotaExceeded { .. } => COPY_STATUS_QUOTA_EXCEEDED,
                    PackRegistryError::BuiltinPresetProtected(_) => COPY_STATUS_BUILTIN_PROTECTED,
                    _ => COPY_STATUS_FAILED,
                };
                Err(PackBridgeError::Registry(err))
            }
        }
    }

    pub fn verify_and_install(
        &mut self,
        archive_bytes: &[u8],
        choice: PackConflictChoice,
        installed_at_unix_ms: u64,
    ) -> Result<PackInstallOutcome, PackBridgeError> {
        let verified = match parse_and_verify_pack(archive_bytes, &self.keyring, &self.limits) {
            Ok(v) => v,
            Err(err) => {
                self.phase = PackBridgePhase::Blocked;
                self.last_status_zh = COPY_STATUS_BLOCKED;
                return Err(PackBridgeError::ContentPack(err));
            }
        };
        self.install_verified(&verified, choice, installed_at_unix_ms)
    }

    pub fn rollback_previous(&mut self, pack_id: &str) -> Result<PackVersion, PackBridgeError> {
        if pack_id.trim().is_empty() {
            return Err(PackBridgeError::EmptyPackId);
        }
        match self.registry.rollback_to_previous(pack_id) {
            Ok(version) => {
                self.phase = PackBridgePhase::RolledBack;
                self.last_status_zh = COPY_STATUS_ROLLED_BACK;
                Ok(version)
            }
            Err(err) => {
                self.phase = PackBridgePhase::Failed;
                self.last_status_zh = COPY_STATUS_NO_ROLLBACK;
                Err(PackBridgeError::Registry(err))
            }
        }
    }

    pub fn rollback_to_version(
        &mut self,
        pack_id: &str,
        target_version: PackVersion,
    ) -> Result<PackVersion, PackBridgeError> {
        if pack_id.trim().is_empty() {
            return Err(PackBridgeError::EmptyPackId);
        }
        match self.registry.rollback_to_version(pack_id, target_version) {
            Ok(version) => {
                self.phase = PackBridgePhase::RolledBack;
                self.last_status_zh = COPY_STATUS_ROLLED_BACK;
                Ok(version)
            }
            Err(err) => {
                self.phase = PackBridgePhase::Failed;
                self.last_status_zh = COPY_STATUS_NO_ROLLBACK;
                Err(PackBridgeError::Registry(err))
            }
        }
    }

    pub fn uninstall(&mut self, pack_id: &str) -> Result<u64, PackBridgeError> {
        if pack_id.trim().is_empty() {
            return Err(PackBridgeError::EmptyPackId);
        }
        match self.registry.uninstall(pack_id) {
            Ok(freed) => {
                self.verified_cache.remove(pack_id);
                self.phase = PackBridgePhase::Uninstalled;
                self.last_status_zh = COPY_STATUS_UNINSTALLED;
                Ok(freed)
            }
            Err(err) => {
                self.phase = PackBridgePhase::Failed;
                self.last_status_zh = COPY_STATUS_FAILED;
                Err(PackBridgeError::Registry(err))
            }
        }
    }

    pub fn plan_asset_recovery(
        &mut self,
        project: &Project,
        allow_builtin_fallback: bool,
    ) -> Result<AssetRecoveryReport, PackBridgeError> {
        let plan =
            ArchiveMigrationEngine::plan_migration(project, &self.registry, allow_builtin_fallback)
                .map_err(|err| {
                    self.phase = PackBridgePhase::Failed;
                    self.last_status_zh = COPY_STATUS_FAILED;
                    PackBridgeError::Registry(err)
                })?;
        let report = migration_plan_to_recovery_report(&plan);
        self.last_migration_plan = Some(plan);
        self.last_recovery_report = Some(report.clone());
        self.last_status_zh = COPY_STATUS_RECOVERY_READY;
        Ok(report)
    }

    pub fn apply_asset_recovery_fallbacks(
        &mut self,
        project: &mut Project,
    ) -> Result<usize, PackBridgeError> {
        let Some(plan) = self.last_migration_plan.as_ref() else {
            return Err(PackBridgeError::NoRecoveryPlan);
        };
        let applied = ArchiveMigrationEngine::apply_builtin_whitebox_fallback(project, plan)?;
        self.phase = PackBridgePhase::RestoredFromMigration;
        self.last_status_zh = COPY_STATUS_RECOVERY_APPLIED;
        Ok(applied)
    }

    pub fn sync_view_state(&self, view: &mut PackManagerViewState) {
        let mut items = Vec::with_capacity(self.registry.packs.len() + self.blocked_items.len());
        for (pack_id, record) in &self.registry.packs {
            let cached = self.verified_cache.get(pack_id);
            items.push(record_to_item_vm(record, cached));
        }
        for blocked in self.blocked_items.values() {
            items.push(blocked.clone());
        }

        let quota = self.registry.quota_status();
        view.items = items;
        view.used_bytes = quota.used_bytes;
        view.soft_quota_bytes = quota.soft_warn_bytes;
        view.hard_quota_bytes = quota.hard_limit_bytes;
        view.status_message = self.last_status_zh;
        let filtered_len = view.filtered_indices().len();
        if filtered_len == 0 {
            view.selected_index = 0;
            view.scroll_offset = 0;
        } else {
            view.selected_index = view.selected_index.min(filtered_len - 1);
            let max_off = filtered_len.saturating_sub(view.visible_rows.max(1));
            view.scroll_offset = view.scroll_offset.min(max_off);
        }
    }

    pub fn dispatch_view_action(
        &mut self,
        view: &mut PackManagerViewState,
        action: PackManagerAction,
    ) {
        match action {
            PackManagerAction::RollbackSelected => {
                let target_id = view.selected_item().map(|item| item.pack_id.clone());
                if let Some(pack_id) = target_id {
                    let _ = self.rollback_previous(&pack_id);
                    self.sync_view_state(view);
                } else {
                    self.last_status_zh = COPY_STATUS_NO_ROLLBACK;
                    view.status_message = COPY_STATUS_NO_ROLLBACK;
                }
            }
            PackManagerAction::ConfirmUninstall => {
                let target_id = view.selected_item().map(|item| item.pack_id.clone());
                if let Some(pack_id) = target_id {
                    let _ = self.uninstall(&pack_id);
                    view.uninstall_confirm_open = false;
                    self.sync_view_state(view);
                }
            }
            PackManagerAction::SetConflictChoice(choice) => {
                apply_pack_manager_action(view, PackManagerAction::SetConflictChoice(choice));
                self.last_status_zh = COPY_STATUS_CONFLICT_UPDATED;
                view.status_message = self.last_status_zh;
            }
            other => {
                apply_pack_manager_action(view, other);
            }
        }
    }

    pub fn to_verified_registry_json(&mut self) -> Result<String, PackBridgeError> {
        Ok(self.registry.to_verified_json()?)
    }

    pub fn load_registry_json(&mut self, raw: &str) -> Result<(), PackBridgeError> {
        let parsed = PackRegistryIndexV1::from_verified_json(raw)?;
        self.registry = parsed;
        self.phase = PackBridgePhase::Idle;
        self.last_status_zh = COPY_STATUS_READY;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::content_pack::{
        PackAssetInput, PackAssetKind, PackMetadataDraft, PackPayloadEncoding, TrustedKeyEntry,
        build_signed_pack, ed25519_public_key_from_seed,
    };
    use unbound_daw_core::pack_registry::PackDependencyRef;

    fn make_keyring(seed: [u8; 32], key_id: &str, is_official: bool) -> TrustedKeyring {
        let mut keyring = TrustedKeyring::new();
        keyring.insert(TrustedKeyEntry {
            key_id: key_id.to_string(),
            publisher_zh: "无界测试工坊".to_string(),
            public_key: ed25519_public_key_from_seed(&seed),
            is_official,
        });
        keyring
    }

    fn make_signed_archive(
        seed: [u8; 32],
        key_id: &str,
        pack_id: &str,
        version: PackVersion,
        category: PackCategory,
        asset_id: &str,
        payload_len: usize,
    ) -> Result<Vec<u8>, ContentPackError> {
        let draft = PackMetadataDraft {
            pack_id: pack_id.to_string(),
            semver: version,
            display_name_zh: format!("测试音色包 {version}"),
            publisher_zh: "无界测试工坊".to_string(),
            description_zh: "纯白盒参数测试包".to_string(),
            category,
            tags_zh: BTreeSet::from(["合成器".to_string()]),
            min_daw_version: PackVersion::new(1, 0, 0),
            license_notice_zh: "纯内置引擎生成，零外部采样版权限制".to_string(),
        };
        let payload = vec![b'a'; payload_len];
        let inputs = vec![PackAssetInput {
            asset_id: asset_id.to_string(),
            rel_path: "presets/lead.json".to_string(),
            kind: PackAssetKind::SynthPatch,
            encoding: PackPayloadEncoding::RawJson,
            payload,
        }];
        build_signed_pack(&draft, &inputs, key_id, &seed, &PackUnpackLimits::default())
    }

    #[test]
    fn maps_trust_levels_and_categories_consistently() {
        assert_eq!(
            map_trust_level_to_badge(SignatureTrustLevel::OfficialVerified),
            PackTrustBadge::Official
        );
        assert_eq!(
            map_trust_level_to_badge(SignatureTrustLevel::UserTrustedPublisher),
            PackTrustBadge::TrustedPublisher
        );
        assert_eq!(
            map_trust_level_to_badge(SignatureTrustLevel::UnsignedRejected),
            PackTrustBadge::Blocked
        );
        assert_eq!(
            map_trust_level_to_badge(SignatureTrustLevel::TamperedRejected),
            PackTrustBadge::Blocked
        );
        assert_eq!(
            map_pack_category_to_filter(PackCategory::Synth),
            PackCategoryFilter::Synth
        );
        assert_eq!(
            map_pack_category_to_filter(PackCategory::FxChain),
            PackCategoryFilter::FxChain
        );
        assert_eq!(
            map_pack_category_to_filter(PackCategory::DrumKit),
            PackCategoryFilter::DrumKit
        );
        assert_eq!(
            map_pack_category_to_filter(PackCategory::ProjectTemplate),
            PackCategoryFilter::ProjectTemplate
        );
        assert_eq!(
            map_pack_category_to_filter(PackCategory::MixedBundle),
            PackCategoryFilter::Synth
        );
    }

    #[test]
    fn maps_conflict_policies_bidirectionally() {
        for choice in PackConflictChoice::ALL {
            let policy = map_conflict_choice_to_policy(choice);
            let roundtrip = map_policy_to_conflict_choice(policy);
            assert_eq!(roundtrip, choice);
        }
    }

    #[test]
    fn maps_migration_statuses_to_chinese_labels() {
        assert_eq!(
            map_migration_status(MigrationItemStatus::MatchedExact),
            AssetRecoveryItemStatus::ExactMatch
        );
        assert_eq!(
            asset_recovery_status_label(AssetRecoveryItemStatus::ExactMatch),
            COPY_RECOVERY_EXACT
        );
        assert_eq!(
            map_migration_status(MigrationItemStatus::CompatibleUpgrade),
            AssetRecoveryItemStatus::CompatibleUpgrade
        );
        assert_eq!(
            map_migration_status(MigrationItemStatus::NeedsPackInstall),
            AssetRecoveryItemStatus::MissingRequiresInstall
        );
        assert_eq!(
            map_migration_status(MigrationItemStatus::FallbackToBuiltinWhitebox),
            AssetRecoveryItemStatus::FallbackWhiteboxReady
        );
    }

    #[test]
    fn verify_and_install_signed_official_pack() -> Result<(), Box<dyn std::error::Error>> {
        let seed = [7_u8; 32];
        let keyring = make_keyring(seed, "official-key-1", true);
        let bytes = make_signed_archive(
            seed,
            "official-key-1",
            "official.analog_lead",
            PackVersion::new(1, 0, 0),
            PackCategory::Synth,
            "preset.lead.01",
            128,
        )?;
        let mut bridge =
            PackManagerBridge::new(keyring, DiskQuotaConfig::default(), BTreeSet::new());

        let summary = bridge.verify_archive(&bytes)?;
        assert_eq!(bridge.phase(), PackBridgePhase::Verified);
        assert_eq!(summary.trust_badge, PackTrustBadge::Official);
        assert_eq!(summary.asset_count, 1);

        let outcome = bridge.verify_and_install(&bytes, PackConflictChoice::Skip, 1_000)?;
        assert_eq!(bridge.phase(), PackBridgePhase::Installed);
        assert_eq!(outcome.pack_id, "official.analog_lead");
        assert_eq!(outcome.active_version, PackVersion::new(1, 0, 0));
        assert_eq!(bridge.quota_status().used_bytes, 128);
        Ok(())
    }

    #[test]
    fn tampered_archive_is_blocked_with_chinese_status() -> Result<(), Box<dyn std::error::Error>> {
        let seed = [11_u8; 32];
        let keyring = make_keyring(seed, "official-key-1", true);
        let mut bytes = make_signed_archive(
            seed,
            "official-key-1",
            "official.tampered",
            PackVersion::new(1, 0, 0),
            PackCategory::FxChain,
            "preset.fx.01",
            64,
        )?;
        if let Some(last) = bytes.last_mut() {
            *last ^= 0xFF;
        }
        let mut bridge =
            PackManagerBridge::new(keyring, DiskQuotaConfig::default(), BTreeSet::new());
        let res = bridge.verify_and_install(&bytes, PackConflictChoice::Skip, 1_000);
        assert!(res.is_err());
        assert_eq!(bridge.phase(), PackBridgePhase::Blocked);
        assert_eq!(bridge.last_status_zh(), COPY_STATUS_BLOCKED);
        assert!(bridge.registry().packs.is_empty());
        Ok(())
    }

    #[test]
    fn upgrade_rollback_and_uninstall_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
        let seed = [3_u8; 32];
        let keyring = make_keyring(seed, "partner-key", false);
        let mut bridge =
            PackManagerBridge::new(keyring, DiskQuotaConfig::default(), BTreeSet::new());

        let v1 = make_signed_archive(
            seed,
            "partner-key",
            "partner.drums",
            PackVersion::new(1, 0, 0),
            PackCategory::DrumKit,
            "kit.01",
            100,
        )?;
        let v2 = make_signed_archive(
            seed,
            "partner-key",
            "partner.drums",
            PackVersion::new(1, 1, 0),
            PackCategory::DrumKit,
            "kit.01",
            120,
        )?;
        let v3 = make_signed_archive(
            seed,
            "partner-key",
            "partner.drums",
            PackVersion::new(1, 2, 0),
            PackCategory::DrumKit,
            "kit.01",
            140,
        )?;

        let _ = bridge.verify_and_install(&v1, PackConflictChoice::Skip, 100)?;
        let _ = bridge.verify_and_install(&v2, PackConflictChoice::Skip, 200)?;
        let _ = bridge.verify_and_install(&v3, PackConflictChoice::Skip, 300)?;
        assert_eq!(bridge.quota_status().used_bytes, 360);

        let rolled = bridge.rollback_previous("partner.drums")?;
        assert_eq!(rolled, PackVersion::new(1, 1, 0));
        assert_eq!(bridge.phase(), PackBridgePhase::RolledBack);

        let rolled_v1 = bridge.rollback_to_version("partner.drums", PackVersion::new(1, 0, 0))?;
        assert_eq!(rolled_v1, PackVersion::new(1, 0, 0));

        let freed = bridge.uninstall("partner.drums")?;
        assert_eq!(freed, 100);
        assert_eq!(bridge.phase(), PackBridgePhase::Uninstalled);
        assert_eq!(bridge.quota_status().used_bytes, 0);
        Ok(())
    }

    #[test]
    fn quota_hard_limit_and_builtin_protection_block_install()
    -> Result<(), Box<dyn std::error::Error>> {
        let seed = [5_u8; 32];
        let keyring = make_keyring(seed, "official-key", true);
        let builtins = BTreeSet::from(["builtin.factory_piano".to_string()]);
        let quota = DiskQuotaConfig {
            soft_warn_bytes: 120,
            hard_limit_bytes: 150,
        };
        let mut bridge = PackManagerBridge::new(keyring, quota, builtins);

        let builtin_collision = make_signed_archive(
            seed,
            "official-key",
            "official.collision",
            PackVersion::new(1, 0, 0),
            PackCategory::Synth,
            "builtin.factory_piano",
            64,
        )?;
        let err_builtin =
            bridge.verify_and_install(&builtin_collision, PackConflictChoice::Overwrite, 1_000);
        assert!(err_builtin.is_err());
        assert_eq!(bridge.phase(), PackBridgePhase::Failed);
        assert_eq!(bridge.last_status_zh(), COPY_STATUS_BUILTIN_PROTECTED);

        let oversized = make_signed_archive(
            seed,
            "official-key",
            "official.oversized",
            PackVersion::new(1, 0, 0),
            PackCategory::ProjectTemplate,
            "tpl.01",
            256,
        )?;
        let err_quota = bridge.verify_and_install(&oversized, PackConflictChoice::Skip, 1_000);
        assert!(err_quota.is_err());
        assert_eq!(bridge.last_status_zh(), COPY_STATUS_QUOTA_EXCEEDED);
        assert!(bridge.registry().packs.is_empty());
        Ok(())
    }

    #[test]
    fn asset_recovery_plans_and_applies_whitebox_fallback() -> Result<(), Box<dyn std::error::Error>>
    {
        let seed = [9_u8; 32];
        let keyring = make_keyring(seed, "official-key", true);
        let builtins = BTreeSet::from(["builtin.whitebox.pad".to_string()]);
        let mut bridge = PackManagerBridge::new(keyring, DiskQuotaConfig::default(), builtins);

        let bytes = make_signed_archive(
            seed,
            "official-key",
            "official.installed",
            PackVersion::new(1, 2, 0),
            PackCategory::Synth,
            "preset.pad",
            64,
        )?;
        let outcome = bridge.verify_and_install(&bytes, PackConflictChoice::Skip, 100)?;
        let installed_sha = bridge
            .registry()
            .packs
            .get(&outcome.pack_id)
            .map(|r| r.active.manifest_sha256.clone())
            .unwrap_or_default();

        let mut project = Project::default();
        ArchiveMigrationEngine::write_pack_dependencies(
            &mut project,
            vec![
                PackDependencyRef {
                    pack_id: "official.installed".to_string(),
                    min_semver: PackVersion::new(1, 2, 0),
                    asset_ids: BTreeSet::from(["preset.pad".to_string()]),
                    manifest_sha256: installed_sha,
                    relative_asset_paths: vec!["presets\\pad.json".to_string()],
                },
                PackDependencyRef {
                    pack_id: "missing.pack".to_string(),
                    min_semver: PackVersion::new(1, 0, 0),
                    asset_ids: BTreeSet::from(["preset.missing".to_string()]),
                    manifest_sha256: "0000".to_string(),
                    relative_asset_paths: vec!["presets\\missing.json".to_string()],
                },
            ],
        )?;

        let report_strict = bridge.plan_asset_recovery(&project, false)?;
        assert!(!report_strict.all_resolved);
        assert_eq!(report_strict.matched_count, 1);
        assert_eq!(report_strict.missing_pack_count, 1);
        assert_eq!(
            report_strict.items[0].normalized_paths,
            vec!["presets/pad.json".to_string()]
        );

        let report_fallback = bridge.plan_asset_recovery(&project, true)?;
        assert!(report_fallback.all_resolved);
        assert_eq!(report_fallback.fallback_ready_count, 1);

        let applied = bridge.apply_asset_recovery_fallbacks(&mut project)?;
        assert_eq!(applied, 1);
        assert_eq!(bridge.phase(), PackBridgePhase::RestoredFromMigration);
        assert_eq!(bridge.last_status_zh(), COPY_STATUS_RECOVERY_APPLIED);
        Ok(())
    }

    #[test]
    fn sync_view_state_and_dispatch_actions_work_end_to_end()
    -> Result<(), Box<dyn std::error::Error>> {
        let seed = [13_u8; 32];
        let keyring = make_keyring(seed, "official-key", true);
        let mut bridge =
            PackManagerBridge::new(keyring, DiskQuotaConfig::default(), BTreeSet::new());

        let v1 = make_signed_archive(
            seed,
            "official-key",
            "official.synth_pack",
            PackVersion::new(1, 0, 0),
            PackCategory::Synth,
            "s.1",
            80,
        )?;
        let v2 = make_signed_archive(
            seed,
            "official-key",
            "official.synth_pack",
            PackVersion::new(1, 1, 0),
            PackCategory::Synth,
            "s.1",
            96,
        )?;
        let _ = bridge.verify_and_install(&v1, PackConflictChoice::Skip, 10)?;
        let _ = bridge.verify_and_install(&v2, PackConflictChoice::Skip, 20)?;

        let mut view = PackManagerViewState::demo();
        bridge.sync_view_state(&mut view);
        assert_eq!(view.items.len(), 1);
        assert_eq!(view.items[0].version_label, "1.1.0");
        assert_eq!(view.items[0].rollback_versions, vec!["1.0.0".to_string()]);
        assert_eq!(view.used_bytes, 176);

        bridge.dispatch_view_action(&mut view, PackManagerAction::RollbackSelected);
        assert_eq!(view.items[0].version_label, "1.0.0");

        bridge.dispatch_view_action(&mut view, PackManagerAction::RequestUninstall);
        assert!(view.uninstall_confirm_open);

        bridge.dispatch_view_action(&mut view, PackManagerAction::ConfirmUninstall);
        assert!(view.items.is_empty());
        assert_eq!(view.used_bytes, 0);
        Ok(())
    }

    #[test]
    fn registry_json_roundtrip_and_tamper_detection() -> Result<(), Box<dyn std::error::Error>> {
        let seed = [19_u8; 32];
        let keyring = make_keyring(seed, "official-key", true);
        let mut bridge =
            PackManagerBridge::new(keyring, DiskQuotaConfig::default(), BTreeSet::new());

        let v1 = make_signed_archive(
            seed,
            "official-key",
            "official.persist",
            PackVersion::new(1, 0, 0),
            PackCategory::FxChain,
            "fx.persist",
            50,
        )?;
        let _ = bridge.verify_and_install(&v1, PackConflictChoice::Skip, 42)?;
        let json = bridge.to_verified_registry_json()?;

        let mut restored = PackManagerBridge::with_defaults();
        restored.load_registry_json(&json)?;
        assert_eq!(restored.registry().packs.len(), 1);
        assert_eq!(restored.quota_status().used_bytes, 50);

        let tampered = json.replace("official.persist", "official.hacked");
        assert!(restored.load_registry_json(&tampered).is_err());
        Ok(())
    }
}
