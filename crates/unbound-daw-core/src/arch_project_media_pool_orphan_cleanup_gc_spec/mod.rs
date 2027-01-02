use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(String);

impl AssetId {
    pub fn new(raw: impl Into<String>) -> Result<Self, GcError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(GcError::invalid_id("素材标识不能为空"));
        }
        if trimmed.len() > 128 {
            return Err(GcError::invalid_id("素材标识长度不能超过 128 字节"));
        }
        if trimmed.chars().any(char::is_control) {
            return Err(GcError::invalid_id("素材标识不能包含控制字符"));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReferenceId(String);

impl ReferenceId {
    pub fn new(raw: impl Into<String>) -> Result<Self, GcError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(GcError::invalid_id("引用标识不能为空"));
        }
        if trimmed.len() > 128 {
            return Err(GcError::invalid_id("引用标识长度不能超过 128 字节"));
        }
        if trimmed.chars().any(char::is_control) {
            return Err(GcError::invalid_id("引用标识不能包含控制字符"));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ReferenceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GcErrorKind {
    InvalidIdentifier,
    InvalidPath,
    InvalidPolicy,
    InvalidAsset,
    DuplicateAsset,
    DuplicateReference,
    AssetNotFound,
    ReferenceNotFound,
    TrashRecordNotFound,
    PlanValidationFailed,
    ReadOnlyProtected,
    QuotaExceeded,
    ClockRegression,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcError {
    kind: GcErrorKind,
    message: String,
}

impl GcError {
    pub fn new(kind: GcErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn invalid_id(message: impl Into<String>) -> Self {
        Self::new(GcErrorKind::InvalidIdentifier, message)
    }

    pub fn invalid_path(message: impl Into<String>) -> Self {
        Self::new(GcErrorKind::InvalidPath, message)
    }

    pub fn invalid_policy(message: impl Into<String>) -> Self {
        Self::new(GcErrorKind::InvalidPolicy, message)
    }

    pub fn invalid_asset(message: impl Into<String>) -> Self {
        Self::new(GcErrorKind::InvalidAsset, message)
    }

    pub fn kind(&self) -> &GcErrorKind {
        &self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for GcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for GcError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaKind {
    Audio,
    Midi,
    Video,
    ImpulseResponse,
    PeakCache,
    FreezeBounce,
    TempRecording,
    WaveformProxy,
    AutomationSidecar,
    Other,
}

impl MediaKind {
    pub fn is_rebuildable_cache(self) -> bool {
        matches!(self, Self::PeakCache | Self::WaveformProxy)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频素材",
            Self::Midi => "MIDI 素材",
            Self::Video => "视频素材",
            Self::ImpulseResponse => "脉冲响应",
            Self::PeakCache => "峰值缓存",
            Self::FreezeBounce => "冻结导出",
            Self::TempRecording => "临时录音",
            Self::WaveformProxy => "波形代理",
            Self::AutomationSidecar => "自动化旁路文件",
            Self::Other => "其他素材",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Midi => "midi",
            Self::Video => "video",
            Self::ImpulseResponse => "ir",
            Self::PeakCache => "peak_cache",
            Self::FreezeBounce => "freeze_bounce",
            Self::TempRecording => "temp_recording",
            Self::WaveformProxy => "waveform_proxy",
            Self::AutomationSidecar => "automation_sidecar",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaLocation {
    PoolManaged,
    ExternalLinked,
    SystemCache,
    TrashBin,
}

impl MediaLocation {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PoolManaged => "工程媒体池",
            Self::ExternalLinked => "外部链接",
            Self::SystemCache => "系统缓存",
            Self::TrashBin => "回收站",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::PoolManaged => "pool",
            Self::ExternalLinked => "external",
            Self::SystemCache => "cache",
            Self::TrashBin => "trash",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetPinReason {
    UserPinned,
    ActiveRecording,
    UndoHistory,
    FreezeBackup,
    TemplateAsset,
    ExportJob,
}

impl AssetPinReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserPinned => "用户手动锁定",
            Self::ActiveRecording => "正在录音写入",
            Self::UndoHistory => "撤销栈保护",
            Self::FreezeBackup => "轨道冻结备份",
            Self::TemplateAsset => "工程模板资源",
            Self::ExportJob => "导出任务占用",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceSourceKind {
    TimelineClip,
    SamplerZone,
    CompingTake,
    TrackFreeze,
    UndoStack,
    ArrangementVersion,
    ProjectSnapshot,
    AuxiliarySend,
    ExternalSidecar,
}

impl ReferenceSourceKind {
    pub fn is_undo_only_kind(self) -> bool {
        matches!(self, Self::UndoStack)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimelineClip => "时间线片段",
            Self::SamplerZone => "采样器音区",
            Self::CompingTake => "合轨选段",
            Self::TrackFreeze => "轨道冻结",
            Self::UndoStack => "撤销历史",
            Self::ArrangementVersion => "编排版本",
            Self::ProjectSnapshot => "工程快照",
            Self::AuxiliarySend => "辅助发送",
            Self::ExternalSidecar => "外部旁路",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaAsset {
    pub id: AssetId,
    pub display_name: String,
    pub relative_path: String,
    pub kind: MediaKind,
    pub location: MediaLocation,
    pub size_bytes: u64,
    pub content_hash: String,
    pub created_at_ms: u64,
    pub last_used_at_ms: u64,
    pub sample_rate_hz: Option<u32>,
    pub channel_count: Option<u16>,
    pub duration_ms: Option<u64>,
    pub pinned_reasons: BTreeSet<AssetPinReason>,
    pub read_only: bool,
    pub missing_on_disk: bool,
}

impl MediaAsset {
    pub fn validate(&self) -> Result<(), GcError> {
        if self.display_name.trim().is_empty() {
            return Err(GcError::invalid_asset("素材显示名称不能为空"));
        }
        validate_relative_path(&self.relative_path)?;
        if self.content_hash.trim().is_empty() {
            return Err(GcError::invalid_asset("素材内容哈希不能为空"));
        }
        if self.last_used_at_ms < self.created_at_ms {
            return Err(GcError::invalid_asset("素材最近使用时间不能早于创建时间"));
        }
        if let Some(sr) = self.sample_rate_hz
            && sr == 0
        {
            return Err(GcError::invalid_asset("音频采样率必须大于 0"));
        }
        if let Some(ch) = self.channel_count
            && ch == 0
        {
            return Err(GcError::invalid_asset("音频通道数必须大于 0"));
        }
        Ok(())
    }

    pub fn age_ms(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.last_used_at_ms)
    }

    pub fn is_pinned(&self) -> bool {
        !self.pinned_reasons.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetReference {
    pub id: ReferenceId,
    pub asset_id: AssetId,
    pub source_kind: ReferenceSourceKind,
    pub owner_id: String,
    pub active: bool,
    pub retained_by_undo: bool,
}

impl AssetReference {
    pub fn validate(&self) -> Result<(), GcError> {
        if self.owner_id.trim().is_empty() {
            return Err(GcError::invalid_asset("引用所属对象标识不能为空"));
        }
        Ok(())
    }

    pub fn is_undo_only(&self) -> bool {
        self.source_kind.is_undo_only_kind() || (!self.active && self.retained_by_undo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GcMode {
    DryRun,
    MoveToTrash,
    PermanentDelete,
}

impl GcMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DryRun => "仅预览不删除",
            Self::MoveToTrash => "移入回收站",
            Self::PermanentDelete => "永久删除",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::DryRun => "dry_run",
            Self::MoveToTrash => "trash",
            Self::PermanentDelete => "delete",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExternalAssetPolicy {
    SkipExternal,
    DetachOnly,
    IncludeIfMissing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CachePolicy {
    AlwaysReclaim,
    RespectGracePeriod,
    KeepPinned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcPolicy {
    pub mode: GcMode,
    pub grace_period_ms: u64,
    pub min_orphan_age_ms: u64,
    pub include_undo_references: bool,
    pub respect_pinned_assets: bool,
    pub external_policy: ExternalAssetPolicy,
    pub cache_policy: CachePolicy,
    pub detach_missing_records: bool,
    pub max_batch_items: usize,
    pub trash_retention_ms: u64,
    pub trash_quota_bytes: u64,
    pub auto_purge_expired_trash: bool,
    pub allow_delete_read_only: bool,
    pub require_content_hash_match: bool,
}

impl Default for GcPolicy {
    fn default() -> Self {
        Self {
            mode: GcMode::MoveToTrash,
            grace_period_ms: 86_400_000,
            min_orphan_age_ms: 300_000,
            include_undo_references: true,
            respect_pinned_assets: true,
            external_policy: ExternalAssetPolicy::SkipExternal,
            cache_policy: CachePolicy::RespectGracePeriod,
            detach_missing_records: false,
            max_batch_items: 512,
            trash_retention_ms: 604_800_000,
            trash_quota_bytes: 10_737_418_240,
            auto_purge_expired_trash: true,
            allow_delete_read_only: false,
            require_content_hash_match: true,
        }
    }
}

impl GcPolicy {
    pub fn validate(&self) -> Result<(), GcError> {
        if self.max_batch_items == 0 {
            return Err(GcError::invalid_policy("单批回收上限必须大于 0"));
        }
        if self.trash_retention_ms == 0 && self.mode == GcMode::MoveToTrash {
            return Err(GcError::invalid_policy("回收站保留时长必须大于 0"));
        }
        if self.min_orphan_age_ms > self.grace_period_ms && self.grace_period_ms > 0 {
            return Err(GcError::invalid_policy("最小孤立时长不能大于宽限保护时长"));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReachabilityStatus {
    LiveActive,
    LiveUndoOnly,
    Pinned,
    GracePeriodProtected,
    ExternalProtected,
    ReadOnlyProtected,
    MissingOnDisk,
    OrphanCandidate,
    OrphanEligible,
    TrashedActive,
    TrashedExpired,
}

impl ReachabilityStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LiveActive => "活跃引用中",
            Self::LiveUndoOnly => "仅撤销栈引用",
            Self::Pinned => "受锁定保护",
            Self::GracePeriodProtected => "宽限期内保护",
            Self::ExternalProtected => "外部链接保护",
            Self::ReadOnlyProtected => "只读属性保护",
            Self::MissingOnDisk => "磁盘文件缺失",
            Self::OrphanCandidate => "孤立候选",
            Self::OrphanEligible => "可回收孤立素材",
            Self::TrashedActive => "回收站保留中",
            Self::TrashedExpired => "回收站已过期",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::LiveActive => "live_active",
            Self::LiveUndoOnly => "live_undo",
            Self::Pinned => "pinned",
            Self::GracePeriodProtected => "grace",
            Self::ExternalProtected => "external",
            Self::ReadOnlyProtected => "readonly",
            Self::MissingOnDisk => "missing",
            Self::OrphanCandidate => "orphan_candidate",
            Self::OrphanEligible => "orphan_eligible",
            Self::TrashedActive => "trashed_active",
            Self::TrashedExpired => "trashed_expired",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetAuditEntry {
    pub asset_id: AssetId,
    pub kind: MediaKind,
    pub location: MediaLocation,
    pub size_bytes: u64,
    pub status: ReachabilityStatus,
    pub active_ref_count: usize,
    pub undo_ref_count: usize,
    pub age_ms: u64,
    pub blocking_reasons: BTreeSet<String>,
    pub duplicate_of: Option<AssetId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub content_hash: String,
    pub canonical_asset_id: AssetId,
    pub redundant_asset_ids: Vec<AssetId>,
    pub reclaimable_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcScanReport {
    pub scan_time_ms: u64,
    pub mode: GcMode,
    pub total_assets: usize,
    pub total_bytes: u64,
    pub live_active_count: usize,
    pub live_undo_count: usize,
    pub pinned_count: usize,
    pub grace_protected_count: usize,
    pub external_protected_count: usize,
    pub readonly_protected_count: usize,
    pub missing_count: usize,
    pub orphan_candidate_count: usize,
    pub eligible_count: usize,
    pub eligible_bytes: u64,
    pub trashed_active_count: usize,
    pub trashed_expired_count: usize,
    pub trashed_expired_bytes: u64,
    pub dangling_references: Vec<AssetReference>,
    pub entries: BTreeMap<AssetId, AssetAuditEntry>,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub digest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GcActionKind {
    Keep,
    MoveToTrash,
    PermanentDelete,
    PurgeExpiredTrash,
    DetachMissingRecord,
}

impl GcActionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Keep => "保留",
            Self::MoveToTrash => "移入回收站",
            Self::PermanentDelete => "永久删除",
            Self::PurgeExpiredTrash => "清理过期回收站",
            Self::DetachMissingRecord => "解除缺失记录",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::MoveToTrash => "move_trash",
            Self::PermanentDelete => "perm_delete",
            Self::PurgeExpiredTrash => "purge_trash",
            Self::DetachMissingRecord => "detach_missing",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcPlanItem {
    pub asset_id: AssetId,
    pub action: GcActionKind,
    pub reason_zh: String,
    pub size_bytes: u64,
    pub target_trash_path: Option<String>,
    pub content_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcExecutionPlan {
    pub plan_id: String,
    pub mode: GcMode,
    pub created_at_ms: u64,
    pub items: Vec<GcPlanItem>,
    pub estimated_reclaim_bytes: u64,
    pub estimated_trash_bytes: u64,
    pub skipped_count: usize,
    pub digest: String,
}

impl GcExecutionPlan {
    pub fn actionable_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.action != GcActionKind::Keep)
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashRecord {
    pub asset_id: AssetId,
    pub original_path: String,
    pub trash_path: String,
    pub size_bytes: u64,
    pub content_hash: String,
    pub trashed_at_ms: u64,
    pub expires_at_ms: u64,
    pub kind: MediaKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcExecutionResult {
    pub plan_id: String,
    pub executed_at_ms: u64,
    pub moved_to_trash: Vec<AssetId>,
    pub deleted_permanently: Vec<AssetId>,
    pub detached_records: Vec<AssetId>,
    pub purged_trash: Vec<AssetId>,
    pub skipped: BTreeMap<AssetId, String>,
    pub reclaimed_bytes: u64,
    pub trash_used_bytes: u64,
    pub remaining_assets: usize,
}

pub fn validate_relative_path(path: &str) -> Result<(), GcError> {
    if path.trim().is_empty() {
        return Err(GcError::invalid_path("素材相对路径不能为空"));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(GcError::invalid_path("素材路径必须为相对路径"));
    }
    if path.len() >= 2 && path.as_bytes()[1] == b':' {
        return Err(GcError::invalid_path("素材路径不能包含盘符前缀"));
    }
    if path.chars().any(char::is_control) {
        return Err(GcError::invalid_path("素材路径不能包含控制字符"));
    }
    let normalized = path.replace('\\', "/");
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(GcError::invalid_path("素材路径不能包含空段或越界段"));
        }
    }
    Ok(())
}

fn build_trash_path(asset_id: &AssetId, original_path: &str, now_ms: u64) -> String {
    let normalized = original_path.replace('\\', "/");
    let file_name = normalized.rsplit('/').next().unwrap_or("asset.bin");
    format!(".trash/{now_ms}_{}_{file_name}", asset_id.as_str())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_scan_digest(
    now_ms: u64,
    mode: GcMode,
    entries: &BTreeMap<AssetId, AssetAuditEntry>,
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, b"gc-scan-v1|");
    fnv1a_update(&mut hash, now_ms.to_le_bytes().as_slice());
    fnv1a_update(&mut hash, mode.tag().as_bytes());
    for (id, entry) in entries {
        fnv1a_update(&mut hash, b"|");
        fnv1a_update(&mut hash, id.as_str().as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, entry.kind.tag().as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, entry.location.tag().as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, entry.status.tag().as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, entry.size_bytes.to_le_bytes().as_slice());
    }
    format!("gc-v1:{hash:016x}")
}

fn compute_plan_digest(plan_id: &str, mode: GcMode, items: &[GcPlanItem]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, b"gc-plan-v1|");
    fnv1a_update(&mut hash, plan_id.as_bytes());
    fnv1a_update(&mut hash, b"|");
    fnv1a_update(&mut hash, mode.tag().as_bytes());
    for item in items {
        fnv1a_update(&mut hash, b"|");
        fnv1a_update(&mut hash, item.asset_id.as_str().as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, item.action.tag().as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, item.size_bytes.to_le_bytes().as_slice());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, item.content_hash.as_bytes());
    }
    format!("gc-plan-v1:{hash:016x}")
}

#[derive(Clone, Debug, Default)]
pub struct MediaPoolGcEngine {
    assets: BTreeMap<AssetId, MediaAsset>,
    references: BTreeMap<ReferenceId, AssetReference>,
    trash: BTreeMap<AssetId, TrashRecord>,
    history: Vec<GcExecutionResult>,
    last_clock_ms: u64,
    plan_sequence: u64,
}

impl MediaPoolGcEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn reference_count(&self) -> usize {
        self.references.len()
    }

    pub fn trash_count(&self) -> usize {
        self.trash.len()
    }

    pub fn trash_used_bytes(&self) -> u64 {
        self.trash
            .values()
            .fold(0u64, |acc, rec| acc.saturating_add(rec.size_bytes))
    }

    pub fn history(&self) -> &[GcExecutionResult] {
        &self.history
    }

    pub fn get_asset(&self, id: &AssetId) -> Option<&MediaAsset> {
        self.assets.get(id)
    }

    pub fn get_trash_record(&self, id: &AssetId) -> Option<&TrashRecord> {
        self.trash.get(id)
    }

    pub fn register_asset(&mut self, asset: MediaAsset) -> Result<(), GcError> {
        asset.validate()?;
        if self.assets.contains_key(&asset.id) {
            return Err(GcError::new(
                GcErrorKind::DuplicateAsset,
                format!("素材已存在于媒体池：{}", asset.id),
            ));
        }
        if asset.location == MediaLocation::TrashBin {
            return Err(GcError::invalid_asset("不能直接以回收站位置注册新素材记录"));
        }
        self.assets.insert(asset.id.clone(), asset);
        Ok(())
    }

    pub fn remove_asset_record(&mut self, id: &AssetId) -> Result<MediaAsset, GcError> {
        self.assets.remove(id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::AssetNotFound,
                format!("未找到指定素材记录：{}", id),
            )
        })
    }

    pub fn pin_asset(&mut self, id: &AssetId, reason: AssetPinReason) -> Result<(), GcError> {
        let asset = self.assets.get_mut(id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::AssetNotFound,
                format!("未找到待锁定素材：{}", id),
            )
        })?;
        asset.pinned_reasons.insert(reason);
        Ok(())
    }

    pub fn unpin_asset(&mut self, id: &AssetId, reason: AssetPinReason) -> Result<bool, GcError> {
        let asset = self.assets.get_mut(id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::AssetNotFound,
                format!("未找到待解锁素材：{}", id),
            )
        })?;
        Ok(asset.pinned_reasons.remove(&reason))
    }

    pub fn add_reference(&mut self, reference: AssetReference) -> Result<(), GcError> {
        reference.validate()?;
        if self.references.contains_key(&reference.id) {
            return Err(GcError::new(
                GcErrorKind::DuplicateReference,
                format!("引用记录已存在：{}", reference.id),
            ));
        }
        self.references.insert(reference.id.clone(), reference);
        Ok(())
    }

    pub fn remove_reference(&mut self, id: &ReferenceId) -> Result<AssetReference, GcError> {
        self.references.remove(id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::ReferenceNotFound,
                format!("未找到指定引用记录：{}", id),
            )
        })
    }

    pub fn set_reference_active(
        &mut self,
        id: &ReferenceId,
        active: bool,
        now_ms: u64,
    ) -> Result<(), GcError> {
        let reference = self.references.get_mut(id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::ReferenceNotFound,
                format!("未找到指定引用记录：{}", id),
            )
        })?;
        reference.active = active;
        if let Some(asset) = self.assets.get_mut(&reference.asset_id)
            && now_ms >= asset.last_used_at_ms
        {
            asset.last_used_at_ms = now_ms;
        }
        Ok(())
    }

    pub fn find_duplicate_groups(&self) -> Vec<DuplicateGroup> {
        let mut by_hash: BTreeMap<String, Vec<&MediaAsset>> = BTreeMap::new();
        for asset in self.assets.values() {
            if asset.location == MediaLocation::TrashBin || asset.missing_on_disk {
                continue;
            }
            by_hash
                .entry(asset.content_hash.clone())
                .or_default()
                .push(asset);
        }

        let mut groups = Vec::new();
        for (content_hash, mut members) in by_hash {
            if members.len() < 2 {
                continue;
            }
            members.sort_by(|a, b| {
                a.created_at_ms
                    .cmp(&b.created_at_ms)
                    .then_with(|| a.id.cmp(&b.id))
            });
            let canonical = members[0].id.clone();
            let mut redundant = Vec::new();
            let mut reclaimable_bytes = 0u64;
            for item in members.iter().skip(1) {
                redundant.push(item.id.clone());
                reclaimable_bytes = reclaimable_bytes.saturating_add(item.size_bytes);
            }
            groups.push(DuplicateGroup {
                content_hash,
                canonical_asset_id: canonical,
                redundant_asset_ids: redundant,
                reclaimable_bytes,
            });
        }
        groups
    }

    fn collect_ref_counts(&self) -> (BTreeMap<AssetId, (usize, usize)>, Vec<AssetReference>) {
        let mut counts: BTreeMap<AssetId, (usize, usize)> = BTreeMap::new();
        let mut dangling = Vec::new();
        for reference in self.references.values() {
            if !self.assets.contains_key(&reference.asset_id) {
                dangling.push(reference.clone());
                continue;
            }
            let entry = counts.entry(reference.asset_id.clone()).or_insert((0, 0));
            if reference.is_undo_only() {
                entry.1 += 1;
            } else if reference.active {
                entry.0 += 1;
            }
        }
        (counts, dangling)
    }

    fn classify_asset(
        &self,
        asset: &MediaAsset,
        active_refs: usize,
        undo_refs: usize,
        now_ms: u64,
        policy: &GcPolicy,
    ) -> (ReachabilityStatus, BTreeSet<String>) {
        let mut blockers = BTreeSet::new();
        if let Some(trash_rec) = self.trash.get(&asset.id) {
            if now_ms >= trash_rec.expires_at_ms {
                return (ReachabilityStatus::TrashedExpired, blockers);
            }
            blockers.insert("回收站尚未到期".to_string());
            return (ReachabilityStatus::TrashedActive, blockers);
        }

        if asset.missing_on_disk {
            blockers.insert("磁盘文件缺失".to_string());
            return (ReachabilityStatus::MissingOnDisk, blockers);
        }

        if active_refs > 0 {
            blockers.insert("存在活跃工程引用".to_string());
            return (ReachabilityStatus::LiveActive, blockers);
        }

        if undo_refs > 0 && policy.include_undo_references {
            blockers.insert("受撤销栈引用保护".to_string());
            return (ReachabilityStatus::LiveUndoOnly, blockers);
        }

        if asset.is_pinned() && policy.respect_pinned_assets {
            for reason in &asset.pinned_reasons {
                blockers.insert(reason.label_zh().to_string());
            }
            if !asset.kind.is_rebuildable_cache() || policy.cache_policy == CachePolicy::KeepPinned
            {
                return (ReachabilityStatus::Pinned, blockers);
            }
            blockers.clear();
        }

        if asset.location == MediaLocation::ExternalLinked {
            match policy.external_policy {
                ExternalAssetPolicy::SkipExternal => {
                    blockers.insert("外部链接素材默认跳过".to_string());
                    return (ReachabilityStatus::ExternalProtected, blockers);
                }
                ExternalAssetPolicy::IncludeIfMissing => {
                    blockers.insert("外部链接文件仍存在".to_string());
                    return (ReachabilityStatus::ExternalProtected, blockers);
                }
                ExternalAssetPolicy::DetachOnly => {}
            }
        }

        if asset.read_only && !policy.allow_delete_read_only {
            blockers.insert("只读素材禁止自动清理".to_string());
            return (ReachabilityStatus::ReadOnlyProtected, blockers);
        }

        let age = asset.age_ms(now_ms);
        let skip_grace =
            asset.kind.is_rebuildable_cache() && policy.cache_policy == CachePolicy::AlwaysReclaim;
        if !skip_grace && age < policy.min_orphan_age_ms {
            blockers.insert("未达到最小孤立时长".to_string());
            return (ReachabilityStatus::OrphanCandidate, blockers);
        }
        if !skip_grace && age < policy.grace_period_ms {
            blockers.insert("处于孤立宽限保护期".to_string());
            return (ReachabilityStatus::GracePeriodProtected, blockers);
        }

        (ReachabilityStatus::OrphanEligible, blockers)
    }

    pub fn scan(&self, now_ms: u64, policy: &GcPolicy) -> Result<GcScanReport, GcError> {
        policy.validate()?;
        let (ref_counts, dangling_references) = self.collect_ref_counts();
        let duplicate_groups = self.find_duplicate_groups();
        let mut duplicate_map: BTreeMap<AssetId, AssetId> = BTreeMap::new();
        for group in &duplicate_groups {
            for dup_id in &group.redundant_asset_ids {
                duplicate_map.insert(dup_id.clone(), group.canonical_asset_id.clone());
            }
        }

        let mut report = GcScanReport {
            scan_time_ms: now_ms,
            mode: policy.mode,
            total_assets: self.assets.len(),
            total_bytes: 0,
            live_active_count: 0,
            live_undo_count: 0,
            pinned_count: 0,
            grace_protected_count: 0,
            external_protected_count: 0,
            readonly_protected_count: 0,
            missing_count: 0,
            orphan_candidate_count: 0,
            eligible_count: 0,
            eligible_bytes: 0,
            trashed_active_count: 0,
            trashed_expired_count: 0,
            trashed_expired_bytes: 0,
            dangling_references,
            entries: BTreeMap::new(),
            duplicate_groups,
            digest: String::new(),
        };

        for (id, asset) in &self.assets {
            report.total_bytes = report.total_bytes.saturating_add(asset.size_bytes);
            let (active_refs, undo_refs) = ref_counts.get(id).copied().unwrap_or((0, 0));
            let (status, blocking_reasons) =
                self.classify_asset(asset, active_refs, undo_refs, now_ms, policy);
            match status {
                ReachabilityStatus::LiveActive => report.live_active_count += 1,
                ReachabilityStatus::LiveUndoOnly => report.live_undo_count += 1,
                ReachabilityStatus::Pinned => report.pinned_count += 1,
                ReachabilityStatus::GracePeriodProtected => report.grace_protected_count += 1,
                ReachabilityStatus::ExternalProtected => report.external_protected_count += 1,
                ReachabilityStatus::ReadOnlyProtected => report.readonly_protected_count += 1,
                ReachabilityStatus::MissingOnDisk => report.missing_count += 1,
                ReachabilityStatus::OrphanCandidate => report.orphan_candidate_count += 1,
                ReachabilityStatus::OrphanEligible => {
                    report.eligible_count += 1;
                    report.eligible_bytes = report.eligible_bytes.saturating_add(asset.size_bytes);
                }
                ReachabilityStatus::TrashedActive => report.trashed_active_count += 1,
                ReachabilityStatus::TrashedExpired => {
                    report.trashed_expired_count += 1;
                    report.trashed_expired_bytes = report
                        .trashed_expired_bytes
                        .saturating_add(asset.size_bytes);
                }
            }
            report.entries.insert(
                id.clone(),
                AssetAuditEntry {
                    asset_id: id.clone(),
                    kind: asset.kind,
                    location: asset.location,
                    size_bytes: asset.size_bytes,
                    status,
                    active_ref_count: active_refs,
                    undo_ref_count: undo_refs,
                    age_ms: asset.age_ms(now_ms),
                    blocking_reasons,
                    duplicate_of: duplicate_map.get(id).cloned(),
                },
            );
        }

        report.digest = compute_scan_digest(now_ms, policy.mode, &report.entries);
        Ok(report)
    }

    pub fn build_plan(
        &mut self,
        now_ms: u64,
        policy: &GcPolicy,
    ) -> Result<GcExecutionPlan, GcError> {
        let report = self.scan(now_ms, policy)?;
        self.plan_sequence = self.plan_sequence.saturating_add(1);
        let plan_id = format!("gc-plan-{:06}", self.plan_sequence);

        let mut items = Vec::new();
        let mut actionable_added = 0usize;
        let mut estimated_reclaim_bytes = 0u64;
        let mut estimated_trash_bytes = 0u64;
        let mut skipped_count = 0usize;

        for (id, entry) in &report.entries {
            let Some(asset) = self.assets.get(id) else {
                continue;
            };
            let within_batch = actionable_added < policy.max_batch_items;
            let (action, reason_zh, target_trash_path) = match entry.status {
                ReachabilityStatus::OrphanEligible if within_batch => match policy.mode {
                    GcMode::DryRun => (
                        GcActionKind::Keep,
                        "仅预览模式：符合回收条件".to_string(),
                        None,
                    ),
                    GcMode::MoveToTrash => (
                        GcActionKind::MoveToTrash,
                        "孤立素材已过宽限期，计划移入回收站".to_string(),
                        Some(build_trash_path(id, &asset.relative_path, now_ms)),
                    ),
                    GcMode::PermanentDelete => (
                        GcActionKind::PermanentDelete,
                        "孤立素材已过宽限期，计划永久删除".to_string(),
                        None,
                    ),
                },
                ReachabilityStatus::OrphanEligible => (
                    GcActionKind::Keep,
                    "超出单批回收上限，顺延至下次执行".to_string(),
                    None,
                ),
                ReachabilityStatus::TrashedExpired
                    if policy.auto_purge_expired_trash && within_batch =>
                {
                    if policy.mode == GcMode::DryRun {
                        (
                            GcActionKind::Keep,
                            "仅预览模式：回收站记录已过期".to_string(),
                            None,
                        )
                    } else {
                        (
                            GcActionKind::PurgeExpiredTrash,
                            "回收站保留时长已届满，计划彻底清理".to_string(),
                            None,
                        )
                    }
                }
                ReachabilityStatus::MissingOnDisk
                    if policy.detach_missing_records && within_batch =>
                {
                    if policy.mode == GcMode::DryRun {
                        (
                            GcActionKind::Keep,
                            "仅预览模式：磁盘文件缺失待解除记录".to_string(),
                            None,
                        )
                    } else {
                        (
                            GcActionKind::DetachMissingRecord,
                            "磁盘文件缺失，计划解除媒体池引用记录".to_string(),
                            None,
                        )
                    }
                }
                _ => {
                    let reason = entry
                        .blocking_reasons
                        .iter()
                        .next()
                        .cloned()
                        .unwrap_or_else(|| entry.status.label_zh().to_string());
                    (GcActionKind::Keep, reason, None)
                }
            };

            match action {
                GcActionKind::MoveToTrash => {
                    actionable_added += 1;
                    estimated_trash_bytes = estimated_trash_bytes.saturating_add(asset.size_bytes);
                }
                GcActionKind::PermanentDelete | GcActionKind::PurgeExpiredTrash => {
                    actionable_added += 1;
                    estimated_reclaim_bytes =
                        estimated_reclaim_bytes.saturating_add(asset.size_bytes);
                }
                GcActionKind::DetachMissingRecord => {
                    actionable_added += 1;
                }
                GcActionKind::Keep => {
                    skipped_count += 1;
                }
            }

            items.push(GcPlanItem {
                asset_id: id.clone(),
                action,
                reason_zh,
                size_bytes: asset.size_bytes,
                target_trash_path,
                content_hash: asset.content_hash.clone(),
            });
        }

        let digest = compute_plan_digest(&plan_id, policy.mode, &items);
        Ok(GcExecutionPlan {
            plan_id,
            mode: policy.mode,
            created_at_ms: now_ms,
            items,
            estimated_reclaim_bytes,
            estimated_trash_bytes,
            skipped_count,
            digest,
        })
    }

    pub fn execute_plan(
        &mut self,
        plan: &GcExecutionPlan,
        now_ms: u64,
        policy: &GcPolicy,
    ) -> Result<GcExecutionResult, GcError> {
        policy.validate()?;
        if now_ms < self.last_clock_ms {
            return Err(GcError::new(
                GcErrorKind::ClockRegression,
                "执行时间不能早于上一次回收时钟",
            ));
        }
        let expected_digest = compute_plan_digest(&plan.plan_id, plan.mode, &plan.items);
        if expected_digest != plan.digest {
            return Err(GcError::new(
                GcErrorKind::PlanValidationFailed,
                "回收执行计划摘要校验失败，拒绝执行",
            ));
        }

        let mut result = GcExecutionResult {
            plan_id: plan.plan_id.clone(),
            executed_at_ms: now_ms,
            moved_to_trash: Vec::new(),
            deleted_permanently: Vec::new(),
            detached_records: Vec::new(),
            purged_trash: Vec::new(),
            skipped: BTreeMap::new(),
            reclaimed_bytes: 0,
            trash_used_bytes: 0,
            remaining_assets: 0,
        };

        if plan.mode == GcMode::DryRun {
            result.trash_used_bytes = self.trash_used_bytes();
            result.remaining_assets = self.assets.len();
            self.last_clock_ms = now_ms;
            self.history.push(result.clone());
            return Ok(result);
        }

        let (ref_counts, _) = self.collect_ref_counts();
        for item in &plan.items {
            if item.action == GcActionKind::Keep {
                result
                    .skipped
                    .insert(item.asset_id.clone(), item.reason_zh.clone());
                continue;
            }
            let Some(asset) = self.assets.get(&item.asset_id).cloned() else {
                result
                    .skipped
                    .insert(item.asset_id.clone(), "素材记录已不存在".to_string());
                continue;
            };
            if policy.require_content_hash_match && asset.content_hash != item.content_hash {
                result.skipped.insert(
                    item.asset_id.clone(),
                    "素材内容哈希已变更，跳过处理".to_string(),
                );
                continue;
            }
            let (active_refs, undo_refs) =
                ref_counts.get(&item.asset_id).copied().unwrap_or((0, 0));
            let (current_status, _) =
                self.classify_asset(&asset, active_refs, undo_refs, now_ms, policy);

            match item.action {
                GcActionKind::MoveToTrash => {
                    if current_status != ReachabilityStatus::OrphanEligible {
                        result.skipped.insert(
                            item.asset_id.clone(),
                            "执行前状态已变化，取消移入回收站".to_string(),
                        );
                        continue;
                    }
                    let trash_path = item.target_trash_path.clone().unwrap_or_else(|| {
                        build_trash_path(&asset.id, &asset.relative_path, now_ms)
                    });
                    let expires_at_ms = now_ms.saturating_add(policy.trash_retention_ms);
                    self.trash.insert(
                        asset.id.clone(),
                        TrashRecord {
                            asset_id: asset.id.clone(),
                            original_path: asset.relative_path.clone(),
                            trash_path: trash_path.clone(),
                            size_bytes: asset.size_bytes,
                            content_hash: asset.content_hash.clone(),
                            trashed_at_ms: now_ms,
                            expires_at_ms,
                            kind: asset.kind,
                        },
                    );
                    if let Some(target) = self.assets.get_mut(&asset.id) {
                        target.location = MediaLocation::TrashBin;
                        target.relative_path = trash_path;
                    }
                    result.moved_to_trash.push(asset.id);
                }
                GcActionKind::PermanentDelete => {
                    if current_status != ReachabilityStatus::OrphanEligible {
                        result.skipped.insert(
                            item.asset_id.clone(),
                            "执行前状态已变化，取消永久删除".to_string(),
                        );
                        continue;
                    }
                    if asset.read_only && !policy.allow_delete_read_only {
                        return Err(GcError::new(
                            GcErrorKind::ReadOnlyProtected,
                            format!("只读素材受保护，拒绝删除：{}", asset.id),
                        ));
                    }
                    self.assets.remove(&asset.id);
                    result.reclaimed_bytes =
                        result.reclaimed_bytes.saturating_add(asset.size_bytes);
                    result.deleted_permanently.push(asset.id);
                }
                GcActionKind::PurgeExpiredTrash => {
                    if current_status != ReachabilityStatus::TrashedExpired {
                        result
                            .skipped
                            .insert(item.asset_id.clone(), "回收站项目尚未过期".to_string());
                        continue;
                    }
                    self.trash.remove(&asset.id);
                    self.assets.remove(&asset.id);
                    result.reclaimed_bytes =
                        result.reclaimed_bytes.saturating_add(asset.size_bytes);
                    result.purged_trash.push(asset.id);
                }
                GcActionKind::DetachMissingRecord => {
                    if current_status != ReachabilityStatus::MissingOnDisk {
                        result.skipped.insert(
                            item.asset_id.clone(),
                            "文件状态已恢复，取消解除".to_string(),
                        );
                        continue;
                    }
                    self.assets.remove(&asset.id);
                    self.references.retain(|_, r| r.asset_id != asset.id);
                    result.detached_records.push(asset.id);
                }
                GcActionKind::Keep => {}
            }
        }

        result.trash_used_bytes = self.trash_used_bytes();
        result.remaining_assets = self.assets.len();
        self.last_clock_ms = now_ms;
        self.history.push(result.clone());
        Ok(result)
    }

    pub fn restore_from_trash(
        &mut self,
        asset_id: &AssetId,
        now_ms: u64,
    ) -> Result<MediaAsset, GcError> {
        let record = self.trash.remove(asset_id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::TrashRecordNotFound,
                format!("回收站中未找到素材：{}", asset_id),
            )
        })?;
        let asset = self.assets.get_mut(asset_id).ok_or_else(|| {
            GcError::new(
                GcErrorKind::AssetNotFound,
                format!("媒体池中未找到待恢复素材记录：{}", asset_id),
            )
        })?;
        asset.location = MediaLocation::PoolManaged;
        asset.relative_path = record.original_path;
        if now_ms >= asset.last_used_at_ms {
            asset.last_used_at_ms = now_ms;
        }
        Ok(asset.clone())
    }

    pub fn purge_expired_trash(&mut self, now_ms: u64) -> Result<Vec<AssetId>, GcError> {
        if now_ms < self.last_clock_ms {
            return Err(GcError::new(
                GcErrorKind::ClockRegression,
                "清理时间不能早于上一次回收时钟",
            ));
        }
        let expired: Vec<AssetId> = self
            .trash
            .iter()
            .filter(|(_, rec)| now_ms >= rec.expires_at_ms)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &expired {
            self.trash.remove(id);
            self.assets.remove(id);
        }
        self.last_clock_ms = now_ms;
        Ok(expired)
    }

    pub fn enforce_trash_quota(
        &mut self,
        quota_bytes: u64,
        now_ms: u64,
    ) -> Result<Vec<AssetId>, GcError> {
        if now_ms < self.last_clock_ms {
            return Err(GcError::new(
                GcErrorKind::ClockRegression,
                "配额裁剪时间不能早于上一次回收时钟",
            ));
        }
        let mut used = self.trash_used_bytes();
        if used <= quota_bytes {
            return Ok(Vec::new());
        }
        let mut order: Vec<(u64, AssetId, u64)> = self
            .trash
            .values()
            .map(|r| (r.trashed_at_ms, r.asset_id.clone(), r.size_bytes))
            .collect();
        order.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let mut evicted = Vec::new();
        for (_, id, size) in order {
            if used <= quota_bytes {
                break;
            }
            self.trash.remove(&id);
            self.assets.remove(&id);
            used = used.saturating_sub(size);
            evicted.push(id);
        }
        self.last_clock_ms = now_ms;
        Ok(evicted)
    }

    pub fn export_report_fingerprint(
        &self,
        now_ms: u64,
        policy: &GcPolicy,
    ) -> Result<String, GcError> {
        let report = self.scan(now_ms, policy)?;
        Ok(report.digest)
    }
}

#[cfg(test)]
mod tests;
