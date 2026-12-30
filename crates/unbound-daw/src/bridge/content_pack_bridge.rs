use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::content_pack::{PackCategory, PackVersion, SignatureTrustLevel};
use unbound_daw_core::pack_registry::{
    DEFAULT_HARD_QUOTA_BYTES, DEFAULT_SOFT_QUOTA_BYTES, DiskQuotaConfig, DiskQuotaStatus,
    PackRegistryIndexV1,
};

pub const MAX_INSTALL_HISTORY: usize = 16;
pub const MAX_MISSING_RESOURCES_PER_PACK: usize = 64;
pub const MAX_TAGS_PER_PACK: usize = 16;

const COPY_TRUST_OFFICIAL: &str = "官方签名认证";
const COPY_TRUST_USER: &str = "已信任发布者";
const COPY_TRUST_REJECTED: &str = "签名校验未通过，已阻止加载";

const COPY_CAT_SYNTH: &str = "合成器音色";
const COPY_CAT_FX: &str = "效果器链";
const COPY_CAT_DRUM: &str = "程序化鼓组";
const COPY_CAT_TEMPLATE: &str = "工程模板";
const COPY_CAT_MIXED: &str = "综合扩展包";

const COPY_STAGE_IDLE: &str = "等待选择扩展内容包";
const COPY_STAGE_READING: &str = "正在读取扩展内容包文件";
const COPY_STAGE_VERIFYING: &str = "正在校验发布者签名与内容完整性";
const COPY_STAGE_UNPACKING: &str = "正在安全解压资源文件";
const COPY_STAGE_CONFLICTS: &str = "正在检查本地预设冲突与存储空间";
const COPY_STAGE_REGISTERING: &str = "正在更新本地内容包索引";
const COPY_STAGE_COMPLETED: &str = "扩展内容包安装完成，可立即使用";
const COPY_STAGE_FAILED: &str = "安装校验未通过，已安全中止并清理临时文件";
const COPY_STAGE_CANCELLED: &str = "已取消本次安装校验";

const COPY_RELINK_SUGGESTION: &str = "请重新指定本地资源目录，或切换为内置白盒音色继续打开工程";
const COPY_RELINK_DONE: &str = "已成功重新关联本地资源";
const COPY_RELINK_FALLBACK: &str = "已安全回退至内置白盒音色";

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ContentPackBridgeError {
    #[error("扩展包编号不能为空")]
    EmptyPackId,
    #[error("未找到对应的扩展内容包：{0}")]
    PackNotFound(String),
    #[error("预设编号不能为空")]
    EmptyPresetId,
    #[error("未找到需要重链的缺失资源：{0}")]
    MissingAssetNotFound(String),
    #[error("资源重链路径不能为空")]
    EmptyRelinkPath,
    #[error("安装任务编号不匹配或当前无进行中的任务")]
    NoActiveInstallTask,
    #[error("扩展包签名状态不可信，已拒绝加入索引：{0}")]
    UntrustedSignature(String),
    #[error("缺失资源数量已达上限")]
    TooManyMissingAssets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallVerificationStage {
    Idle,
    ReadingArchive,
    CheckingSignature,
    UnpackingSandbox,
    CheckingConflicts,
    RegisteringIndex,
    Completed,
    Failed,
    Cancelled,
}

impl InstallVerificationStage {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => COPY_STAGE_IDLE,
            Self::ReadingArchive => COPY_STAGE_READING,
            Self::CheckingSignature => COPY_STAGE_VERIFYING,
            Self::UnpackingSandbox => COPY_STAGE_UNPACKING,
            Self::CheckingConflicts => COPY_STAGE_CONFLICTS,
            Self::RegisteringIndex => COPY_STAGE_REGISTERING,
            Self::Completed => COPY_STAGE_COMPLETED,
            Self::Failed => COPY_STAGE_FAILED,
            Self::Cancelled => COPY_STAGE_CANCELLED,
        }
    }

    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    #[must_use]
    pub const fn default_progress_percent(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::ReadingArchive => 15,
            Self::CheckingSignature => 35,
            Self::UnpackingSandbox => 60,
            Self::CheckingConflicts => 80,
            Self::RegisteringIndex => 92,
            Self::Completed => 100,
            Self::Failed | Self::Cancelled => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelinkResolution {
    Pending,
    RelinkedToLocalPath,
    FallbackToWhitebox,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingAssetRelinkPrompt {
    pub pack_id: String,
    pub asset_id: String,
    pub asset_name_zh: String,
    pub expected_rel_path: String,
    pub resolution: RelinkResolution,
    pub resolved_path: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentPackIndexEntry {
    pub pack_id: String,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub version: PackVersion,
    pub category: PackCategory,
    pub trust_level: SignatureTrustLevel,
    pub tags_zh: BTreeSet<String>,
    pub preset_ids: BTreeSet<String>,
    pub disk_bytes: u64,
    pub installed_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentPackFilterQuery {
    pub keyword: String,
    pub category: Option<PackCategory>,
    pub required_tags: BTreeSet<String>,
    pub favorites_only: bool,
    pub missing_only: bool,
    pub official_only: bool,
}

impl Default for ContentPackFilterQuery {
    fn default() -> Self {
        Self {
            keyword: String::new(),
            category: None,
            required_tags: BTreeSet::new(),
            favorites_only: false,
            missing_only: false,
            official_only: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentPackSummaryView {
    pub pack_id: String,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub version_label: String,
    pub category_label_zh: String,
    pub trust_label_zh: String,
    pub tags_zh: Vec<String>,
    pub preset_count: usize,
    pub favorite_preset_count: usize,
    pub pending_missing_count: usize,
    pub disk_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallVerificationProgress {
    pub pack_id: String,
    pub display_name_zh: String,
    pub stage: InstallVerificationStage,
    pub processed_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub message_zh: String,
    pub error_detail_zh: Option<String>,
}

impl Default for InstallVerificationProgress {
    fn default() -> Self {
        Self {
            pack_id: String::new(),
            display_name_zh: String::new(),
            stage: InstallVerificationStage::Idle,
            processed_bytes: 0,
            total_bytes: 0,
            percent: 0,
            message_zh: COPY_STAGE_IDLE.to_owned(),
            error_detail_zh: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoritePresetSnapshot {
    pub favorite_preset_ids: BTreeSet<String>,
    pub favorites_by_pack: BTreeMap<String, Vec<String>>,
    pub total_favorite_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentPackIndexSnapshot {
    pub total_packs: usize,
    pub total_presets: usize,
    pub total_favorite_presets: usize,
    pub pending_missing_assets: usize,
    pub category_counts: BTreeMap<PackCategory, usize>,
    pub tag_counts: BTreeMap<String, usize>,
    pub quota_status: DiskQuotaStatus,
    pub active_install: InstallVerificationProgress,
    pub packs: Vec<ContentPackSummaryView>,
    pub relink_prompts: Vec<MissingAssetRelinkPrompt>,
    pub favorites: FavoritePresetSnapshot,
}

#[derive(Debug, Clone)]
pub struct ContentPackBridge {
    entries: BTreeMap<String, ContentPackIndexEntry>,
    missing_assets: BTreeMap<(String, String), MissingAssetRelinkPrompt>,
    favorite_presets: BTreeSet<String>,
    quota: DiskQuotaConfig,
    active_install: InstallVerificationProgress,
    install_history: Vec<InstallVerificationProgress>,
}

impl Default for ContentPackBridge {
    fn default() -> Self {
        Self::new(DiskQuotaConfig {
            soft_warn_bytes: DEFAULT_SOFT_QUOTA_BYTES,
            hard_limit_bytes: DEFAULT_HARD_QUOTA_BYTES,
        })
    }
}

impl ContentPackBridge {
    #[must_use]
    pub fn new(quota: DiskQuotaConfig) -> Self {
        Self {
            entries: BTreeMap::new(),
            missing_assets: BTreeMap::new(),
            favorite_presets: BTreeSet::new(),
            quota,
            active_install: InstallVerificationProgress::default(),
            install_history: Vec::new(),
        }
    }

    pub fn upsert_pack(
        &mut self,
        mut entry: ContentPackIndexEntry,
    ) -> Result<(), ContentPackBridgeError> {
        let trimmed_id = entry.pack_id.trim();
        if trimmed_id.is_empty() {
            return Err(ContentPackBridgeError::EmptyPackId);
        }
        if !is_trusted_signature(entry.trust_level) {
            return Err(ContentPackBridgeError::UntrustedSignature(
                trimmed_id.to_owned(),
            ));
        }
        entry.pack_id = trimmed_id.to_owned();
        entry.tags_zh = entry
            .tags_zh
            .into_iter()
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .take(MAX_TAGS_PER_PACK)
            .collect();
        self.entries.insert(entry.pack_id.clone(), entry);
        Ok(())
    }

    pub fn remove_pack(
        &mut self,
        pack_id: &str,
    ) -> Result<ContentPackIndexEntry, ContentPackBridgeError> {
        let trimmed_id = pack_id.trim();
        let removed = self
            .entries
            .remove(trimmed_id)
            .ok_or_else(|| ContentPackBridgeError::PackNotFound(trimmed_id.to_owned()))?;
        self.missing_assets.retain(|(pid, _), _| pid != trimmed_id);
        for preset_id in &removed.preset_ids {
            self.favorite_presets.remove(preset_id);
        }
        Ok(removed)
    }

    #[must_use]
    pub fn get_pack(&self, pack_id: &str) -> Option<&ContentPackIndexEntry> {
        self.entries.get(pack_id.trim())
    }

    #[must_use]
    pub fn sync_from_registry(&mut self, registry: &PackRegistryIndexV1) -> usize {
        self.quota = registry.quota;
        let mut updated = 0usize;
        for (pack_id, rec) in &registry.packs {
            if let Some(existing) = self.entries.get_mut(pack_id) {
                existing.display_name_zh = rec.display_name_zh.clone();
                existing.publisher_zh = rec.publisher_zh.clone();
                existing.version = rec.active.semver;
                existing.disk_bytes = rec.total_disk_bytes();
                existing.preset_ids = rec.active.asset_ids.clone();
                existing.installed_at_unix_ms = rec.active.installed_at_unix_ms;
                updated += 1;
            }
        }
        updated
    }

    pub fn register_missing_asset(
        &mut self,
        pack_id: &str,
        asset_id: &str,
        asset_name_zh: &str,
        expected_rel_path: &str,
    ) -> Result<(), ContentPackBridgeError> {
        let pid = pack_id.trim();
        if pid.is_empty() {
            return Err(ContentPackBridgeError::EmptyPackId);
        }
        if !self.entries.contains_key(pid) {
            return Err(ContentPackBridgeError::PackNotFound(pid.to_owned()));
        }
        let aid = asset_id.trim();
        if aid.is_empty() {
            return Err(ContentPackBridgeError::EmptyPresetId);
        }
        let existing_for_pack = self
            .missing_assets
            .keys()
            .filter(|(k_pid, _)| k_pid == pid)
            .count();
        let key = (pid.to_owned(), aid.to_owned());
        if !self.missing_assets.contains_key(&key)
            && existing_for_pack >= MAX_MISSING_RESOURCES_PER_PACK
        {
            return Err(ContentPackBridgeError::TooManyMissingAssets);
        }
        let normalized_path = normalize_rel_path(expected_rel_path);
        let prompt = MissingAssetRelinkPrompt {
            pack_id: pid.to_owned(),
            asset_id: aid.to_owned(),
            asset_name_zh: asset_name_zh.trim().to_owned(),
            expected_rel_path: normalized_path.clone(),
            resolution: RelinkResolution::Pending,
            resolved_path: None,
            message_zh: format!(
                "资源“{}”缺失（原路径：{}），{}",
                asset_name_zh.trim(),
                normalized_path,
                COPY_RELINK_SUGGESTION
            ),
        };
        self.missing_assets.insert(key, prompt);
        Ok(())
    }

    pub fn resolve_missing_asset_relink(
        &mut self,
        pack_id: &str,
        asset_id: &str,
        new_path: &str,
    ) -> Result<MissingAssetRelinkPrompt, ContentPackBridgeError> {
        let trimmed_path = new_path.trim();
        if trimmed_path.is_empty() {
            return Err(ContentPackBridgeError::EmptyRelinkPath);
        }
        let key = (pack_id.trim().to_owned(), asset_id.trim().to_owned());
        let prompt = self
            .missing_assets
            .get_mut(&key)
            .ok_or_else(|| ContentPackBridgeError::MissingAssetNotFound(asset_id.to_owned()))?;
        let normalized = normalize_rel_path(trimmed_path);
        prompt.resolution = RelinkResolution::RelinkedToLocalPath;
        prompt.resolved_path = Some(normalized.clone());
        prompt.message_zh = format!("{}：{}", COPY_RELINK_DONE, normalized);
        Ok(prompt.clone())
    }

    pub fn apply_whitebox_fallback(
        &mut self,
        pack_id: &str,
        asset_id: &str,
    ) -> Result<MissingAssetRelinkPrompt, ContentPackBridgeError> {
        let key = (pack_id.trim().to_owned(), asset_id.trim().to_owned());
        let prompt = self
            .missing_assets
            .get_mut(&key)
            .ok_or_else(|| ContentPackBridgeError::MissingAssetNotFound(asset_id.to_owned()))?;
        prompt.resolution = RelinkResolution::FallbackToWhitebox;
        prompt.resolved_path = None;
        prompt.message_zh = format!("“{}”{}", prompt.asset_name_zh, COPY_RELINK_FALLBACK);
        Ok(prompt.clone())
    }

    #[must_use]
    pub fn pending_relink_prompts(&self) -> Vec<MissingAssetRelinkPrompt> {
        self.missing_assets
            .values()
            .filter(|p| p.resolution == RelinkResolution::Pending)
            .cloned()
            .collect()
    }

    pub fn begin_install_verification(
        &mut self,
        pack_id: &str,
        display_name_zh: &str,
        total_bytes: u64,
    ) -> Result<InstallVerificationProgress, ContentPackBridgeError> {
        let pid = pack_id.trim();
        if pid.is_empty() {
            return Err(ContentPackBridgeError::EmptyPackId);
        }
        self.active_install = InstallVerificationProgress {
            pack_id: pid.to_owned(),
            display_name_zh: display_name_zh.trim().to_owned(),
            stage: InstallVerificationStage::ReadingArchive,
            processed_bytes: 0,
            total_bytes,
            percent: InstallVerificationStage::ReadingArchive.default_progress_percent(),
            message_zh: COPY_STAGE_READING.to_owned(),
            error_detail_zh: None,
        };
        Ok(self.active_install.clone())
    }

    pub fn advance_install_verification(
        &mut self,
        stage: InstallVerificationStage,
        processed_bytes: u64,
    ) -> Result<InstallVerificationProgress, ContentPackBridgeError> {
        if self.active_install.pack_id.is_empty() || self.active_install.stage.is_terminal() {
            return Err(ContentPackBridgeError::NoActiveInstallTask);
        }
        let clamped_bytes = if self.active_install.total_bytes > 0 {
            processed_bytes.min(self.active_install.total_bytes)
        } else {
            processed_bytes
        };
        let byte_percent = if self.active_install.total_bytes > 0 {
            let ratio = clamped_bytes.saturating_mul(100) / self.active_install.total_bytes;
            ratio.min(100) as u8
        } else {
            stage.default_progress_percent()
        };
        let next_percent = match stage {
            InstallVerificationStage::Completed => 100,
            InstallVerificationStage::Failed | InstallVerificationStage::Cancelled => {
                self.active_install.percent
            }
            _ => byte_percent.max(stage.default_progress_percent()).min(99),
        };
        self.active_install.stage = stage;
        self.active_install.processed_bytes = clamped_bytes;
        self.active_install.percent = next_percent;
        self.active_install.message_zh = stage.label_zh().to_owned();
        if stage.is_terminal() {
            self.push_install_history(self.active_install.clone());
        }
        Ok(self.active_install.clone())
    }

    pub fn fail_install_verification(
        &mut self,
        reason_zh: &str,
    ) -> Result<InstallVerificationProgress, ContentPackBridgeError> {
        if self.active_install.pack_id.is_empty() || self.active_install.stage.is_terminal() {
            return Err(ContentPackBridgeError::NoActiveInstallTask);
        }
        let detail = reason_zh.trim();
        self.active_install.stage = InstallVerificationStage::Failed;
        self.active_install.message_zh = COPY_STAGE_FAILED.to_owned();
        self.active_install.error_detail_zh = if detail.is_empty() {
            None
        } else {
            Some(detail.to_owned())
        };
        self.push_install_history(self.active_install.clone());
        Ok(self.active_install.clone())
    }

    pub fn cancel_install_verification(
        &mut self,
    ) -> Result<InstallVerificationProgress, ContentPackBridgeError> {
        if self.active_install.pack_id.is_empty() || self.active_install.stage.is_terminal() {
            return Err(ContentPackBridgeError::NoActiveInstallTask);
        }
        self.active_install.stage = InstallVerificationStage::Cancelled;
        self.active_install.message_zh = COPY_STAGE_CANCELLED.to_owned();
        self.push_install_history(self.active_install.clone());
        Ok(self.active_install.clone())
    }

    #[must_use]
    pub fn active_install_progress(&self) -> &InstallVerificationProgress {
        &self.active_install
    }

    #[must_use]
    pub fn install_history(&self) -> &[InstallVerificationProgress] {
        &self.install_history
    }

    pub fn toggle_favorite_preset(
        &mut self,
        preset_id: &str,
    ) -> Result<bool, ContentPackBridgeError> {
        let trimmed = preset_id.trim();
        if trimmed.is_empty() {
            return Err(ContentPackBridgeError::EmptyPresetId);
        }
        let is_now_fav = if self.favorite_presets.contains(trimmed) {
            self.favorite_presets.remove(trimmed);
            false
        } else {
            self.favorite_presets.insert(trimmed.to_owned());
            true
        };
        Ok(is_now_fav)
    }

    pub fn set_favorite_preset(
        &mut self,
        preset_id: &str,
        favorite: bool,
    ) -> Result<(), ContentPackBridgeError> {
        let trimmed = preset_id.trim();
        if trimmed.is_empty() {
            return Err(ContentPackBridgeError::EmptyPresetId);
        }
        if favorite {
            self.favorite_presets.insert(trimmed.to_owned());
        } else {
            self.favorite_presets.remove(trimmed);
        }
        Ok(())
    }

    #[must_use]
    pub fn favorite_snapshot(&self) -> FavoritePresetSnapshot {
        let mut favorites_by_pack: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (pack_id, entry) in &self.entries {
            let favs: Vec<String> = entry
                .preset_ids
                .iter()
                .filter(|pid| self.favorite_presets.contains(*pid))
                .cloned()
                .collect();
            if !favs.is_empty() {
                favorites_by_pack.insert(pack_id.clone(), favs);
            }
        }
        FavoritePresetSnapshot {
            total_favorite_count: self.favorite_presets.len(),
            favorite_preset_ids: self.favorite_presets.clone(),
            favorites_by_pack,
        }
    }

    pub fn restore_favorite_snapshot(&mut self, snapshot: &FavoritePresetSnapshot) {
        self.favorite_presets = snapshot
            .favorite_preset_ids
            .iter()
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect();
    }

    #[must_use]
    pub fn quota_status(&self) -> DiskQuotaStatus {
        let used_bytes = self
            .entries
            .values()
            .fold(0u64, |acc, item| acc.saturating_add(item.disk_bytes));
        DiskQuotaStatus {
            used_bytes,
            soft_warn_bytes: self.quota.soft_warn_bytes,
            hard_limit_bytes: self.quota.hard_limit_bytes,
            soft_exceeded: used_bytes >= self.quota.soft_warn_bytes,
            hard_exceeded: used_bytes > self.quota.hard_limit_bytes,
        }
    }

    #[must_use]
    pub fn filter_packs(&self, query: &ContentPackFilterQuery) -> Vec<ContentPackSummaryView> {
        let kw = query.keyword.trim().to_lowercase();
        self.entries
            .values()
            .filter(|entry| {
                if let Some(cat) = query.category
                    && entry.category != cat
                {
                    return false;
                }
                if query.official_only && entry.trust_level != SignatureTrustLevel::OfficialVerified
                {
                    return false;
                }
                if !query.required_tags.is_empty()
                    && !query
                        .required_tags
                        .iter()
                        .all(|req| entry.tags_zh.contains(req))
                {
                    return false;
                }
                let fav_count = entry
                    .preset_ids
                    .iter()
                    .filter(|pid| self.favorite_presets.contains(*pid))
                    .count();
                if query.favorites_only && fav_count == 0 {
                    return false;
                }
                let missing_count = self.count_pending_missing_for_pack(&entry.pack_id);
                if query.missing_only && missing_count == 0 {
                    return false;
                }
                if !kw.is_empty() {
                    let hay = format!(
                        "{} {} {} {}",
                        entry.pack_id.to_lowercase(),
                        entry.display_name_zh.to_lowercase(),
                        entry.publisher_zh.to_lowercase(),
                        entry
                            .tags_zh
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .to_lowercase()
                    );
                    if !hay.contains(&kw) {
                        return false;
                    }
                }
                true
            })
            .map(|entry| self.build_summary_view(entry))
            .collect()
    }

    #[must_use]
    pub fn snapshot(&self, query: &ContentPackFilterQuery) -> ContentPackIndexSnapshot {
        let mut category_counts: BTreeMap<PackCategory, usize> = BTreeMap::new();
        let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut total_presets = 0usize;
        for entry in self.entries.values() {
            *category_counts.entry(entry.category).or_insert(0) += 1;
            total_presets = total_presets.saturating_add(entry.preset_ids.len());
            for tag in &entry.tags_zh {
                *tag_counts.entry(tag.clone()).or_insert(0) += 1;
            }
        }
        let relink_prompts: Vec<MissingAssetRelinkPrompt> =
            self.missing_assets.values().cloned().collect();
        let pending_missing_assets = relink_prompts
            .iter()
            .filter(|p| p.resolution == RelinkResolution::Pending)
            .count();
        let favorites = self.favorite_snapshot();
        ContentPackIndexSnapshot {
            total_packs: self.entries.len(),
            total_presets,
            total_favorite_presets: favorites.total_favorite_count,
            pending_missing_assets,
            category_counts,
            tag_counts,
            quota_status: self.quota_status(),
            active_install: self.active_install.clone(),
            packs: self.filter_packs(query),
            relink_prompts,
            favorites,
        }
    }

    fn count_pending_missing_for_pack(&self, pack_id: &str) -> usize {
        self.missing_assets
            .values()
            .filter(|p| p.pack_id == pack_id && p.resolution == RelinkResolution::Pending)
            .count()
    }

    fn build_summary_view(&self, entry: &ContentPackIndexEntry) -> ContentPackSummaryView {
        let favorite_preset_count = entry
            .preset_ids
            .iter()
            .filter(|pid| self.favorite_presets.contains(*pid))
            .count();
        let pending_missing_count = self.count_pending_missing_for_pack(&entry.pack_id);
        ContentPackSummaryView {
            pack_id: entry.pack_id.clone(),
            display_name_zh: entry.display_name_zh.clone(),
            publisher_zh: entry.publisher_zh.clone(),
            version_label: format!("版本 {}", entry.version),
            category_label_zh: category_label_zh(entry.category).to_owned(),
            trust_label_zh: trust_label_zh(entry.trust_level).to_owned(),
            tags_zh: entry.tags_zh.iter().cloned().collect(),
            preset_count: entry.preset_ids.len(),
            favorite_preset_count,
            pending_missing_count,
            disk_bytes: entry.disk_bytes,
        }
    }

    fn push_install_history(&mut self, item: InstallVerificationProgress) {
        self.install_history.push(item);
        if self.install_history.len() > MAX_INSTALL_HISTORY {
            let overflow = self.install_history.len() - MAX_INSTALL_HISTORY;
            self.install_history.drain(0..overflow);
        }
    }
}

#[must_use]
pub const fn is_trusted_signature(level: SignatureTrustLevel) -> bool {
    matches!(
        level,
        SignatureTrustLevel::OfficialVerified | SignatureTrustLevel::UserTrustedPublisher
    )
}

#[must_use]
pub const fn trust_label_zh(level: SignatureTrustLevel) -> &'static str {
    match level {
        SignatureTrustLevel::OfficialVerified => COPY_TRUST_OFFICIAL,
        SignatureTrustLevel::UserTrustedPublisher => COPY_TRUST_USER,
        SignatureTrustLevel::UnsignedRejected | SignatureTrustLevel::TamperedRejected => {
            COPY_TRUST_REJECTED
        }
    }
}

#[must_use]
pub const fn category_label_zh(category: PackCategory) -> &'static str {
    match category {
        PackCategory::Synth => COPY_CAT_SYNTH,
        PackCategory::FxChain => COPY_CAT_FX,
        PackCategory::DrumKit => COPY_CAT_DRUM,
        PackCategory::ProjectTemplate => COPY_CAT_TEMPLATE,
        PackCategory::MixedBundle => COPY_CAT_MIXED,
    }
}

#[must_use]
pub fn normalize_rel_path(raw: &str) -> String {
    raw.trim().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pack(
        pack_id: &str,
        name: &str,
        category: PackCategory,
        trust: SignatureTrustLevel,
        tags: &[&str],
        presets: &[&str],
        disk_bytes: u64,
    ) -> ContentPackIndexEntry {
        ContentPackIndexEntry {
            pack_id: pack_id.to_owned(),
            display_name_zh: name.to_owned(),
            publisher_zh: "官方音色工坊".to_owned(),
            version: PackVersion::new(1, 0, 0),
            category,
            trust_level: trust,
            tags_zh: tags.iter().map(|s| (*s).to_owned()).collect(),
            preset_ids: presets.iter().map(|s| (*s).to_owned()).collect(),
            disk_bytes,
            installed_at_unix_ms: 1_700_000_000_000,
        }
    }

    #[test]
    fn test_index_upsert_remove_and_quota() {
        let mut bridge = ContentPackBridge::new(DiskQuotaConfig {
            soft_warn_bytes: 1000,
            hard_limit_bytes: 2000,
        });
        let p1 = sample_pack(
            "pack-synth-01",
            "暖色模拟合成",
            PackCategory::Synth,
            SignatureTrustLevel::OfficialVerified,
            &["模拟", "温暖"],
            &["preset-a", "preset-b"],
            600,
        );
        let p2 = sample_pack(
            "pack-drum-01",
            "电子打击组",
            PackCategory::DrumKit,
            SignatureTrustLevel::UserTrustedPublisher,
            &["鼓组", "现代"],
            &["drum-a"],
            500,
        );
        assert!(bridge.upsert_pack(p1).is_ok());
        assert!(bridge.upsert_pack(p2).is_ok());
        let quota = bridge.quota_status();
        assert_eq!(quota.used_bytes, 1100);
        assert!(quota.soft_exceeded);
        assert!(!quota.hard_exceeded);
        assert!(bridge.remove_pack("pack-synth-01").is_ok());
        assert_eq!(bridge.quota_status().used_bytes, 500);
        assert!(bridge.get_pack("pack-synth-01").is_none());
    }

    #[test]
    fn test_reject_untrusted_and_empty_pack_id() {
        let mut bridge = ContentPackBridge::default();
        let bad_id = sample_pack(
            "   ",
            "空编号包",
            PackCategory::Synth,
            SignatureTrustLevel::OfficialVerified,
            &[],
            &[],
            100,
        );
        assert_eq!(
            bridge.upsert_pack(bad_id),
            Err(ContentPackBridgeError::EmptyPackId)
        );
        let untrusted = sample_pack(
            "pack-unsigned",
            "未签名包",
            PackCategory::FxChain,
            SignatureTrustLevel::UnsignedRejected,
            &[],
            &[],
            100,
        );
        assert_eq!(
            bridge.upsert_pack(untrusted),
            Err(ContentPackBridgeError::UntrustedSignature(
                "pack-unsigned".to_owned()
            ))
        );
        assert!(bridge.get_pack("pack-unsigned").is_none());
    }

    #[test]
    fn test_multi_tag_keyword_and_category_filtering() {
        let mut bridge = ContentPackBridge::default();
        let _ = bridge.upsert_pack(sample_pack(
            "p1",
            "午夜合成垫音",
            PackCategory::Synth,
            SignatureTrustLevel::OfficialVerified,
            &["氛围", "温暖"],
            &["s1"],
            100,
        ));
        let _ = bridge.upsert_pack(sample_pack(
            "p2",
            "城市鼓组律动",
            PackCategory::DrumKit,
            SignatureTrustLevel::UserTrustedPublisher,
            &["鼓组", "温暖"],
            &["d1"],
            200,
        ));
        let mut query = ContentPackFilterQuery::default();
        query.required_tags.insert("温暖".to_owned());
        assert_eq!(bridge.filter_packs(&query).len(), 2);
        query.required_tags.insert("氛围".to_owned());
        let res = bridge.filter_packs(&query);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].pack_id, "p1");
        let official_query = ContentPackFilterQuery {
            official_only: true,
            ..ContentPackFilterQuery::default()
        };
        assert_eq!(bridge.filter_packs(&official_query).len(), 1);
        let kw_query = ContentPackFilterQuery {
            keyword: "律动".to_owned(),
            category: Some(PackCategory::DrumKit),
            ..ContentPackFilterQuery::default()
        };
        let kw_res = bridge.filter_packs(&kw_query);
        assert_eq!(kw_res.len(), 1);
        assert_eq!(kw_res[0].pack_id, "p2");
    }

    #[test]
    fn test_missing_asset_relink_prompt_normalization() {
        let mut bridge = ContentPackBridge::default();
        let _ = bridge.upsert_pack(sample_pack(
            "p1",
            "主模板包",
            PackCategory::ProjectTemplate,
            SignatureTrustLevel::OfficialVerified,
            &["模板"],
            &["tpl-1"],
            300,
        ));
        assert!(
            bridge
                .register_missing_asset("p1", "a1", "主音合成预设", r"presets\lead\warm.dat")
                .is_ok()
        );
        let pending = bridge.pending_relink_prompts();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].expected_rel_path, "presets/lead/warm.dat");
        assert!(pending[0].message_zh.contains("重新指定本地资源目录"));
        assert!(
            bridge
                .resolve_missing_asset_relink("p1", "a1", r"D:\audio\lead\warm.dat")
                .is_ok()
        );
        assert!(bridge.pending_relink_prompts().is_empty());
    }

    #[test]
    fn test_missing_asset_whitebox_fallback_and_errors() {
        let mut bridge = ContentPackBridge::default();
        let _ = bridge.upsert_pack(sample_pack(
            "p1",
            "母带效果链",
            PackCategory::FxChain,
            SignatureTrustLevel::OfficialVerified,
            &["母带"],
            &["fx-1"],
            120,
        ));
        let _ = bridge.register_missing_asset("p1", "fx-missing", "暖色压限器", "fx/comp.dat");
        assert_eq!(
            bridge.resolve_missing_asset_relink("p1", "fx-missing", "   "),
            Err(ContentPackBridgeError::EmptyRelinkPath)
        );
        let fb = bridge.apply_whitebox_fallback("p1", "fx-missing");
        assert!(fb.is_ok());
        if let Ok(item) = fb {
            assert_eq!(item.resolution, RelinkResolution::FallbackToWhitebox);
            assert!(item.message_zh.contains("内置白盒音色"));
        }
        assert_eq!(
            bridge.apply_whitebox_fallback("p1", "unknown"),
            Err(ContentPackBridgeError::MissingAssetNotFound(
                "unknown".to_owned()
            ))
        );
    }

    #[test]
    fn test_install_verification_progress_full_flow() {
        let mut bridge = ContentPackBridge::default();
        assert!(
            bridge
                .begin_install_verification("p-new", "极光音色合集", 1000)
                .is_ok()
        );
        let s1 =
            bridge.advance_install_verification(InstallVerificationStage::CheckingSignature, 300);
        assert!(s1.is_ok());
        if let Ok(p) = s1 {
            assert_eq!(p.stage, InstallVerificationStage::CheckingSignature);
            assert_eq!(p.percent, 35);
        }
        let s2 =
            bridge.advance_install_verification(InstallVerificationStage::UnpackingSandbox, 700);
        assert!(s2.is_ok());
        if let Ok(p) = s2 {
            assert_eq!(p.percent, 70);
        }
        let s3 = bridge.advance_install_verification(InstallVerificationStage::Completed, 1500);
        assert!(s3.is_ok());
        if let Ok(p) = s3 {
            assert_eq!(p.processed_bytes, 1000);
            assert_eq!(p.percent, 100);
            assert_eq!(p.stage, InstallVerificationStage::Completed);
        }
        assert_eq!(bridge.install_history().len(), 1);
    }

    #[test]
    fn test_install_verification_failure_and_cancel() {
        let mut bridge = ContentPackBridge::default();
        assert_eq!(
            bridge.cancel_install_verification(),
            Err(ContentPackBridgeError::NoActiveInstallTask)
        );
        let _ = bridge.begin_install_verification("p-fail", "异常扩展包", 500);
        let failed = bridge.fail_install_verification("文件校验不一致");
        assert!(failed.is_ok());
        if let Ok(p) = failed {
            assert_eq!(p.stage, InstallVerificationStage::Failed);
            assert_eq!(p.error_detail_zh.as_deref(), Some("文件校验不一致"));
        }
        assert_eq!(
            bridge.advance_install_verification(InstallVerificationStage::RegisteringIndex, 500),
            Err(ContentPackBridgeError::NoActiveInstallTask)
        );
        let _ = bridge.begin_install_verification("p-cancel", "临时扩展包", 500);
        let cancelled = bridge.cancel_install_verification();
        assert!(cancelled.is_ok());
        if let Ok(p) = cancelled {
            assert_eq!(p.stage, InstallVerificationStage::Cancelled);
        }
        assert_eq!(bridge.install_history().len(), 2);
    }

    #[test]
    fn test_favorite_preset_toggle_and_snapshot_restore() {
        let mut bridge = ContentPackBridge::default();
        let _ = bridge.upsert_pack(sample_pack(
            "p1",
            "星尘合成器",
            PackCategory::Synth,
            SignatureTrustLevel::OfficialVerified,
            &["明亮"],
            &["pre-1", "pre-2"],
            128,
        ));
        assert_eq!(bridge.toggle_favorite_preset("pre-1"), Ok(true));
        assert_eq!(bridge.toggle_favorite_preset("pre-2"), Ok(true));
        assert_eq!(bridge.toggle_favorite_preset("pre-1"), Ok(false));
        let snap = bridge.favorite_snapshot();
        assert_eq!(snap.total_favorite_count, 1);
        assert_eq!(snap.favorites_by_pack.get("p1").map(Vec::len), Some(1));
        let mut restored = ContentPackBridge::default();
        let _ = restored.upsert_pack(sample_pack(
            "p1",
            "星尘合成器",
            PackCategory::Synth,
            SignatureTrustLevel::OfficialVerified,
            &["明亮"],
            &["pre-1", "pre-2"],
            128,
        ));
        restored.restore_favorite_snapshot(&snap);
        assert_eq!(restored.favorite_snapshot().total_favorite_count, 1);
        assert_eq!(
            restored.toggle_favorite_preset("   "),
            Err(ContentPackBridgeError::EmptyPresetId)
        );
    }

    #[test]
    fn test_snapshot_aggregates_and_favorites_filter() {
        let mut bridge = ContentPackBridge::default();
        let _ = bridge.upsert_pack(sample_pack(
            "p1",
            "柔和电钢",
            PackCategory::MixedBundle,
            SignatureTrustLevel::OfficialVerified,
            &["温暖", "键盘"],
            &["ep-1", "ep-2"],
            256,
        ));
        let _ = bridge.upsert_pack(sample_pack(
            "p2",
            "空间混响链",
            PackCategory::FxChain,
            SignatureTrustLevel::UserTrustedPublisher,
            &["温暖", "空间"],
            &["rv-1"],
            128,
        ));
        let _ = bridge.set_favorite_preset("ep-1", true);
        let _ = bridge.register_missing_asset("p2", "rv-1", "厅堂混响参数", "fx/hall.dat");
        let snap = bridge.snapshot(&ContentPackFilterQuery::default());
        assert_eq!(snap.total_packs, 2);
        assert_eq!(snap.total_presets, 3);
        assert_eq!(snap.total_favorite_presets, 1);
        assert_eq!(snap.pending_missing_assets, 1);
        assert_eq!(snap.tag_counts.get("温暖"), Some(&2));
        let fav_only = ContentPackFilterQuery {
            favorites_only: true,
            ..ContentPackFilterQuery::default()
        };
        let fav_packs = bridge.filter_packs(&fav_only);
        assert_eq!(fav_packs.len(), 1);
        assert_eq!(fav_packs[0].pack_id, "p1");
        let miss_only = ContentPackFilterQuery {
            missing_only: true,
            ..ContentPackFilterQuery::default()
        };
        let miss_packs = bridge.filter_packs(&miss_only);
        assert_eq!(miss_packs.len(), 1);
        assert_eq!(miss_packs[0].pack_id, "p2");
    }

    #[test]
    fn test_chinese_labels_and_zero_internal_jargon() {
        let samples = [
            trust_label_zh(SignatureTrustLevel::OfficialVerified),
            trust_label_zh(SignatureTrustLevel::UserTrustedPublisher),
            trust_label_zh(SignatureTrustLevel::UnsignedRejected),
            category_label_zh(PackCategory::Synth),
            category_label_zh(PackCategory::FxChain),
            category_label_zh(PackCategory::DrumKit),
            category_label_zh(PackCategory::ProjectTemplate),
            category_label_zh(PackCategory::MixedBundle),
            InstallVerificationStage::Idle.label_zh(),
            InstallVerificationStage::CheckingSignature.label_zh(),
            InstallVerificationStage::UnpackingSandbox.label_zh(),
            InstallVerificationStage::Completed.label_zh(),
            InstallVerificationStage::Failed.label_zh(),
            InstallVerificationStage::Cancelled.label_zh(),
        ];
        let banned = [
            "Ed25519", "SHA-256", "Merkle", "JSON", "Sandbox", "Panic", "Lease",
        ];
        for text in samples {
            assert!(!text.is_empty());
            for word in banned {
                assert!(!text.contains(word));
            }
        }
    }
}
