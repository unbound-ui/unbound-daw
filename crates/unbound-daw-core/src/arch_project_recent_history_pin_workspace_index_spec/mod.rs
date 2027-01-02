use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_RECENT_ENTRIES: usize = 128;
const DEFAULT_MAX_PINNED_ENTRIES: usize = 24;
const DEFAULT_MAX_PATH_BYTES: usize = 512;
const DEFAULT_CACHE_TTL_MS: u64 = 600_000;
const DEFAULT_MISSING_RETENTION_MS: u64 = 604_800_000;
const DEFAULT_MAX_MISSING_STRIKES: u32 = 3;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_ALLOWED_RECENT_ENTRIES: usize = 4096;
const MAX_ALLOWED_PINNED_ENTRIES: usize = 256;
const MAX_ALLOWED_PATH_BYTES: usize = 4096;
const MIN_ALLOWED_PATH_BYTES: usize = 8;
const MAX_ALLOWED_GROUP_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceIndexError {
    InvalidConfig {
        detail: String,
    },
    EmptyProjectId,
    EmptyCanonicalPath,
    PathTooLong {
        length: usize,
        limit: usize,
    },
    InvalidPathFormat {
        path: String,
    },
    DuplicateProjectId {
        project_id: String,
    },
    DuplicateCanonicalPath {
        canonical_path: String,
    },
    ProjectNotFound {
        project_id: String,
    },
    PinLimitExceeded {
        current: usize,
        limit: usize,
    },
    InvalidPinSlot {
        slot: usize,
        limit: usize,
    },
    PinLocked {
        project_id: String,
    },
    InvalidGroupName {
        name: String,
    },
    MetadataCorrupted {
        project_id: String,
        reason: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBitDepth {
        bit_depth: u16,
    },
    InvalidBpmMilli {
        bpm_milli: u32,
    },
    InvalidTimestamp {
        field: String,
        value: u64,
    },
    RelinkTargetConflict {
        project_id: String,
        target_path: String,
    },
    IndexCapacityExceeded {
        current: usize,
        limit: usize,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for WorkspaceIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => {
                write!(f, "工作区索引配置无效：{detail}")
            }
            Self::EmptyProjectId => write!(f, "工程标识符不能为空"),
            Self::EmptyCanonicalPath => write!(f, "工程规范路径不能为空"),
            Self::PathTooLong { length, limit } => {
                write!(f, "工程路径长度 {length} 字节超过上限 {limit} 字节")
            }
            Self::InvalidPathFormat { path } => {
                write!(f, "工程路径格式非法：{path}")
            }
            Self::DuplicateProjectId { project_id } => {
                write!(f, "工程标识符已存在：{project_id}")
            }
            Self::DuplicateCanonicalPath { canonical_path } => {
                write!(f, "工程规范路径已存在：{canonical_path}")
            }
            Self::ProjectNotFound { project_id } => {
                write!(f, "未找到指定工程记录：{project_id}")
            }
            Self::PinLimitExceeded { current, limit } => {
                write!(f, "置顶工程数量已达上限：当前 {current}，上限 {limit}")
            }
            Self::InvalidPinSlot { slot, limit } => {
                write!(f, "置顶槽位编号越界：槽位 {slot}，允许范围 0..{limit}")
            }
            Self::PinLocked { project_id } => {
                write!(f, "工程置顶已锁定，无法解除置顶或移除：{project_id}")
            }
            Self::InvalidGroupName { name } => {
                write!(f, "置顶分组名称非法：{name}")
            }
            Self::MetadataCorrupted { project_id, reason } => {
                write!(f, "工程元数据缓存损坏（{project_id}）：{reason}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率参数无效：{sample_rate_hz} Hz")
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(f, "位深参数无效：{bit_depth} 位")
            }
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(f, "速度参数无效：{bpm_milli} 毫拍每分")
            }
            Self::InvalidTimestamp { field, value } => {
                write!(f, "时间戳字段 {field} 数值无效：{value}")
            }
            Self::RelinkTargetConflict {
                project_id,
                target_path,
            } => {
                write!(
                    f,
                    "工程 {project_id} 重链目标路径与现有记录冲突：{target_path}"
                )
            }
            Self::IndexCapacityExceeded { current, limit } => {
                write!(f, "最近工程索引容量已满：当前 {current}，上限 {limit}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "索引完整性校验失败：期望校验和 0x{expected:016x}，实际 0x{actual:016x}"
                )
            }
        }
    }
}

impl Error for WorkspaceIndexError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionPolicy {
    LeastRecentlyOpened,
    LowestFrecency,
    OldestUnpinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecentSortMode {
    PinnedThenLastOpened,
    PinnedThenFrecency,
    PinnedThenTitle,
    PinnedThenModified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProjectVolumeKind {
    LocalFixed,
    ExternalRemovable,
    NetworkShare,
    CloudSynced,
}

impl ProjectVolumeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LocalFixed => "本地固定磁盘",
            Self::ExternalRemovable => "外部移动存储",
            Self::NetworkShare => "网络共享目录",
            Self::CloudSynced => "云端同步目录",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkProbeResult {
    OnlineValid,
    MissingFile,
    PermissionDenied,
    VolumeOffline,
    CorruptedHeader,
    ReadTimeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkHealthState {
    Healthy,
    TemporarilyUnavailable,
    Missing,
    Corrupted,
    Relinked,
}

impl LinkHealthState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::TemporarilyUnavailable => "暂时不可用",
            Self::Missing => "断链缺失",
            Self::Corrupted => "文件头损坏",
            Self::Relinked => "已重新链接",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CacheStatus {
    Fresh,
    StaleByTtl,
    StaleByMtime,
    StaleBySize,
    Invalidated,
}

impl CacheStatus {
    pub fn is_fresh(self) -> bool {
        self == Self::Fresh
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fresh => "有效",
            Self::StaleByTtl => "超出有效期",
            Self::StaleByMtime => "修改时间变更",
            Self::StaleBySize => "文件大小变更",
            Self::Invalidated => "已手动失效",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceIndexConfig {
    pub max_recent_entries: usize,
    pub max_pinned_entries: usize,
    pub max_path_bytes: usize,
    pub cache_ttl_ms: u64,
    pub missing_retention_ms: u64,
    pub max_missing_strikes: u32,
    pub eviction_policy: EvictionPolicy,
    pub sort_mode: RecentSortMode,
    pub auto_prune_missing: bool,
    pub case_insensitive_dedup: bool,
}

impl Default for WorkspaceIndexConfig {
    fn default() -> Self {
        Self {
            max_recent_entries: DEFAULT_MAX_RECENT_ENTRIES,
            max_pinned_entries: DEFAULT_MAX_PINNED_ENTRIES,
            max_path_bytes: DEFAULT_MAX_PATH_BYTES,
            cache_ttl_ms: DEFAULT_CACHE_TTL_MS,
            missing_retention_ms: DEFAULT_MISSING_RETENTION_MS,
            max_missing_strikes: DEFAULT_MAX_MISSING_STRIKES,
            eviction_policy: EvictionPolicy::LeastRecentlyOpened,
            sort_mode: RecentSortMode::PinnedThenLastOpened,
            auto_prune_missing: false,
            case_insensitive_dedup: true,
        }
    }
}

impl WorkspaceIndexConfig {
    pub fn validate(&self) -> Result<(), WorkspaceIndexError> {
        if self.max_recent_entries == 0 || self.max_recent_entries > MAX_ALLOWED_RECENT_ENTRIES {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: format!(
                    "最近工程上限必须在 1..={MAX_ALLOWED_RECENT_ENTRIES} 范围内，当前为 {}",
                    self.max_recent_entries
                ),
            });
        }
        if self.max_pinned_entries > MAX_ALLOWED_PINNED_ENTRIES {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: format!(
                    "置顶工程上限不能超过 {MAX_ALLOWED_PINNED_ENTRIES}，当前为 {}",
                    self.max_pinned_entries
                ),
            });
        }
        if self.max_pinned_entries > self.max_recent_entries {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: String::from("置顶工程上限不能大于最近工程总上限"),
            });
        }
        if self.max_path_bytes < MIN_ALLOWED_PATH_BYTES
            || self.max_path_bytes > MAX_ALLOWED_PATH_BYTES
        {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: format!(
                    "路径最大字节数必须在 {MIN_ALLOWED_PATH_BYTES}..={MAX_ALLOWED_PATH_BYTES} 范围内"
                ),
            });
        }
        if self.max_missing_strikes == 0 {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: String::from("断链连续失败阈值至少为 1"),
            });
        }
        if self.cache_ttl_ms == 0 {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: String::from("元数据缓存有效期必须大于 0 毫秒"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPathKey {
    pub display_path: String,
    pub dedup_key: String,
    pub file_name: String,
}

pub fn normalize_project_path(
    raw_path: &str,
    max_path_bytes: usize,
    case_insensitive_dedup: bool,
) -> Result<NormalizedPathKey, WorkspaceIndexError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(WorkspaceIndexError::EmptyCanonicalPath);
    }
    if trimmed.len() > max_path_bytes {
        return Err(WorkspaceIndexError::PathTooLong {
            length: trimmed.len(),
            limit: max_path_bytes,
        });
    }
    if trimmed
        .chars()
        .any(|ch| ch == '\0' || ch == '\r' || ch == '\n')
    {
        return Err(WorkspaceIndexError::InvalidPathFormat {
            path: trimmed.to_string(),
        });
    }

    let unified = trimmed.replace('\\', "/");
    let has_leading_slash = unified.starts_with('/');
    let mut prefix = String::new();
    let mut rest = unified.as_str();

    let bytes = rest.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        prefix.push(drive);
        prefix.push(':');
        rest = &rest[2..];
        if rest.starts_with('/') {
            prefix.push('/');
            rest = rest.trim_start_matches('/');
        } else {
            return Err(WorkspaceIndexError::InvalidPathFormat {
                path: trimmed.to_string(),
            });
        }
    } else if has_leading_slash {
        prefix.push('/');
        rest = rest.trim_start_matches('/');
    }

    let mut segments: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if segments.pop().is_none() {
                return Err(WorkspaceIndexError::InvalidPathFormat {
                    path: trimmed.to_string(),
                });
            }
            continue;
        }
        segments.push(seg);
    }

    if segments.is_empty() {
        return Err(WorkspaceIndexError::InvalidPathFormat {
            path: trimmed.to_string(),
        });
    }

    let display_path = format!("{prefix}{}", segments.join("/"));
    if display_path.len() > max_path_bytes {
        return Err(WorkspaceIndexError::PathTooLong {
            length: display_path.len(),
            limit: max_path_bytes,
        });
    }
    let file_name = segments.last().copied().unwrap_or_default().to_string();
    let dedup_key = if case_insensitive_dedup {
        display_path.to_ascii_lowercase()
    } else {
        display_path.clone()
    };

    Ok(NormalizedPathKey {
        display_path,
        dedup_key,
        file_name,
    })
}

fn validate_project_id(project_id: &str) -> Result<String, WorkspaceIndexError> {
    let trimmed = project_id.trim();
    if trimmed.is_empty() {
        return Err(WorkspaceIndexError::EmptyProjectId);
    }
    Ok(trimmed.to_string())
}

fn validate_group_name(name: &str) -> Result<String, WorkspaceIndexError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_ALLOWED_GROUP_BYTES
        || trimmed.chars().any(|ch| ch.is_control())
    {
        return Err(WorkspaceIndexError::InvalidGroupName {
            name: name.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLinkDiagnosis {
    pub state: LinkHealthState,
    pub last_probe_ms: u64,
    pub last_healthy_ms: Option<u64>,
    pub consecutive_failures: u32,
    pub last_probe_result: LinkProbeResult,
    pub last_error_detail: Option<String>,
    pub suggested_relink_paths: Vec<String>,
    pub should_prune: bool,
}

impl BrokenLinkDiagnosis {
    pub fn initial_healthy(now_ms: u64) -> Self {
        Self {
            state: LinkHealthState::Healthy,
            last_probe_ms: now_ms,
            last_healthy_ms: Some(now_ms),
            consecutive_failures: 0,
            last_probe_result: LinkProbeResult::OnlineValid,
            last_error_detail: None,
            suggested_relink_paths: Vec::new(),
            should_prune: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinSlotEntry {
    pub slot: usize,
    pub group_name: String,
    pub pinned_at_ms: u64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinState {
    Unpinned,
    Pinned(PinSlotEntry),
}

impl PinState {
    pub fn is_pinned(&self) -> bool {
        matches!(self, Self::Pinned(_))
    }

    pub fn is_locked(&self) -> bool {
        match self {
            Self::Pinned(entry) => entry.locked,
            Self::Unpinned => false,
        }
    }

    pub fn slot(&self) -> Option<usize> {
        match self {
            Self::Pinned(entry) => Some(entry.slot),
            Self::Unpinned => None,
        }
    }

    pub fn group_name(&self) -> Option<&str> {
        match self {
            Self::Pinned(entry) => Some(entry.group_name.as_str()),
            Self::Unpinned => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMetadataSnapshot {
    pub title: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub bpm_milli: u32,
    pub track_count: u32,
    pub duration_ms: u64,
    pub file_size_bytes: u64,
    pub schema_version: u32,
    pub modified_at_ms: u64,
    pub content_digest: u64,
    pub tags: BTreeSet<String>,
}

impl ProjectMetadataSnapshot {
    pub fn validate(&self, project_id: &str) -> Result<(), WorkspaceIndexError> {
        if self.title.trim().is_empty() {
            return Err(WorkspaceIndexError::MetadataCorrupted {
                project_id: project_id.to_string(),
                reason: String::from("工程标题为空"),
            });
        }
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(WorkspaceIndexError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.bit_depth != 16 && self.bit_depth != 24 && self.bit_depth != 32 {
            return Err(WorkspaceIndexError::InvalidBitDepth {
                bit_depth: self.bit_depth,
            });
        }
        if self.bpm_milli < 10_000 || self.bpm_milli > 999_000 {
            return Err(WorkspaceIndexError::InvalidBpmMilli {
                bpm_milli: self.bpm_milli,
            });
        }
        if self.schema_version == 0 {
            return Err(WorkspaceIndexError::MetadataCorrupted {
                project_id: project_id.to_string(),
                reason: String::from("工程结构版本号不能为 0"),
            });
        }
        Ok(())
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = hash_str(h, &self.title);
        h = hash_u32(h, self.sample_rate_hz);
        h = hash_u16(h, self.bit_depth);
        h = hash_u32(h, self.bpm_milli);
        h = hash_u32(h, self.track_count);
        h = hash_u64(h, self.duration_ms);
        h = hash_u64(h, self.file_size_bytes);
        h = hash_u32(h, self.schema_version);
        h = hash_u64(h, self.modified_at_ms);
        h = hash_u64(h, self.content_digest);
        for tag in &self.tags {
            h = hash_str(h, tag);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataCacheEntry {
    pub snapshot: ProjectMetadataSnapshot,
    pub cached_at_ms: u64,
    pub source_modified_at_ms: u64,
    pub source_file_size_bytes: u64,
    pub hit_count: u64,
    pub status: CacheStatus,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceIndexEntry {
    pub project_id: String,
    pub display_title: String,
    pub canonical_path: String,
    pub dedup_key: String,
    pub file_name: String,
    pub volume_kind: ProjectVolumeKind,
    pub first_opened_at_ms: u64,
    pub last_opened_at_ms: u64,
    pub open_count: u64,
    pub pin_state: PinState,
    pub link_diagnosis: BrokenLinkDiagnosis,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentQuery {
    pub keyword: Option<String>,
    pub group_name: Option<String>,
    pub only_pinned: bool,
    pub include_missing: bool,
    pub volume_kind: Option<ProjectVolumeKind>,
    pub required_tags: BTreeSet<String>,
    pub limit: Option<usize>,
}

impl Default for RecentQuery {
    fn default() -> Self {
        Self {
            keyword: None,
            group_name: None,
            only_pinned: false,
            include_missing: true,
            volume_kind: None,
            required_tags: BTreeSet::new(),
            limit: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryResultItem {
    pub project_id: String,
    pub display_title: String,
    pub canonical_path: String,
    pub volume_kind: ProjectVolumeKind,
    pub is_pinned: bool,
    pub pin_slot: Option<usize>,
    pub pin_group: Option<String>,
    pub pin_locked: bool,
    pub link_state: LinkHealthState,
    pub cache_status: Option<CacheStatus>,
    pub frecency_score: u64,
    pub last_opened_at_ms: u64,
    pub open_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchProbeResult {
    pub probed_count: usize,
    pub healthy_count: usize,
    pub missing_count: usize,
    pub unavailable_count: usize,
    pub corrupted_count: usize,
    pub pruned_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceIndexAuditReport {
    pub total_entries: usize,
    pub pinned_count: usize,
    pub locked_pin_count: usize,
    pub healthy_count: usize,
    pub missing_count: usize,
    pub unavailable_count: usize,
    pub corrupted_count: usize,
    pub relinked_count: usize,
    pub fresh_cache_count: usize,
    pub stale_cache_count: usize,
    pub missing_cache_count: usize,
    pub total_cache_hits: u64,
    pub health_score_bps: u32,
    pub checksum: u64,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceRecentIndex {
    config: WorkspaceIndexConfig,
    entries: BTreeMap<String, WorkspaceIndexEntry>,
    path_to_id: BTreeMap<String, String>,
    metadata_cache: BTreeMap<String, MetadataCacheEntry>,
    pin_slots: BTreeMap<usize, String>,
    pin_groups: BTreeMap<String, BTreeSet<String>>,
    revision: u64,
}

impl Default for WorkspaceRecentIndex {
    fn default() -> Self {
        Self {
            config: WorkspaceIndexConfig::default(),
            entries: BTreeMap::new(),
            path_to_id: BTreeMap::new(),
            metadata_cache: BTreeMap::new(),
            pin_slots: BTreeMap::new(),
            pin_groups: BTreeMap::new(),
            revision: 0,
        }
    }
}

impl WorkspaceRecentIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_config(config: WorkspaceIndexConfig) -> Result<Self, WorkspaceIndexError> {
        config.validate()?;
        Ok(Self {
            config,
            entries: BTreeMap::new(),
            path_to_id: BTreeMap::new(),
            metadata_cache: BTreeMap::new(),
            pin_slots: BTreeMap::new(),
            pin_groups: BTreeMap::new(),
            revision: 0,
        })
    }

    pub fn config(&self) -> &WorkspaceIndexConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn pinned_count(&self) -> usize {
        self.pin_slots.len()
    }

    pub fn get_entry(&self, project_id: &str) -> Option<&WorkspaceIndexEntry> {
        self.entries.get(project_id)
    }

    pub fn record_open(
        &mut self,
        project_id: &str,
        raw_path: &str,
        display_title: &str,
        volume_kind: ProjectVolumeKind,
        opened_at_ms: u64,
    ) -> Result<Option<String>, WorkspaceIndexError> {
        let id = validate_project_id(project_id)?;
        let path_key = normalize_project_path(
            raw_path,
            self.config.max_path_bytes,
            self.config.case_insensitive_dedup,
        )?;
        let title = if display_title.trim().is_empty() {
            path_key.file_name.clone()
        } else {
            display_title.trim().to_string()
        };

        if let Some(existing_id_by_path) = self.path_to_id.get(&path_key.dedup_key) {
            if existing_id_by_path != &id {
                return Err(WorkspaceIndexError::DuplicateCanonicalPath {
                    canonical_path: path_key.display_path,
                });
            }
        }

        if let Some(existing) = self.entries.get_mut(&id) {
            if opened_at_ms < existing.first_opened_at_ms {
                return Err(WorkspaceIndexError::InvalidTimestamp {
                    field: String::from("opened_at_ms"),
                    value: opened_at_ms,
                });
            }
            if existing.dedup_key != path_key.dedup_key {
                let old_key = existing.dedup_key.clone();
                self.path_to_id.remove(&old_key);
                existing.canonical_path = path_key.display_path;
                existing.dedup_key = path_key.dedup_key.clone();
                existing.file_name = path_key.file_name;
                self.path_to_id.insert(path_key.dedup_key, id);
            }
            existing.display_title = title;
            existing.volume_kind = volume_kind;
            existing.last_opened_at_ms = existing.last_opened_at_ms.max(opened_at_ms);
            existing.open_count = existing.open_count.saturating_add(1);
            existing.link_diagnosis = BrokenLinkDiagnosis::initial_healthy(opened_at_ms);
            self.revision = self.revision.saturating_add(1);
            return Ok(None);
        }

        let mut evicted = None;
        if self.entries.len() >= self.config.max_recent_entries {
            evicted = Some(self.evict_one_unpinned(opened_at_ms)?);
        }

        let entry = WorkspaceIndexEntry {
            project_id: id.clone(),
            display_title: title,
            canonical_path: path_key.display_path,
            dedup_key: path_key.dedup_key.clone(),
            file_name: path_key.file_name,
            volume_kind,
            first_opened_at_ms: opened_at_ms,
            last_opened_at_ms: opened_at_ms,
            open_count: 1,
            pin_state: PinState::Unpinned,
            link_diagnosis: BrokenLinkDiagnosis::initial_healthy(opened_at_ms),
            tags: BTreeSet::new(),
        };
        self.path_to_id.insert(path_key.dedup_key, id.clone());
        self.entries.insert(id, entry);
        self.revision = self.revision.saturating_add(1);
        Ok(evicted)
    }

    pub fn remove_entry(
        &mut self,
        project_id: &str,
        force_locked: bool,
    ) -> Result<WorkspaceIndexEntry, WorkspaceIndexError> {
        let Some(existing) = self.entries.get(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        if existing.pin_state.is_locked() && !force_locked {
            return Err(WorkspaceIndexError::PinLocked {
                project_id: project_id.to_string(),
            });
        }
        let Some(removed) = self.entries.remove(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        self.path_to_id.remove(&removed.dedup_key);
        self.metadata_cache.remove(project_id);
        if let PinState::Pinned(pin) = &removed.pin_state {
            self.pin_slots.remove(&pin.slot);
            if let Some(group_set) = self.pin_groups.get_mut(&pin.group_name) {
                group_set.remove(project_id);
                if group_set.is_empty() {
                    self.pin_groups.remove(&pin.group_name);
                }
            }
            self.compact_pin_slots();
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn clear_unpinned(&mut self) -> usize {
        let unpinned_ids: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| !entry.pin_state.is_pinned())
            .map(|(id, _)| id.clone())
            .collect();
        let removed_count = unpinned_ids.len();
        for id in unpinned_ids {
            if let Some(entry) = self.entries.remove(&id) {
                self.path_to_id.remove(&entry.dedup_key);
                self.metadata_cache.remove(&id);
            }
        }
        if removed_count > 0 {
            self.revision = self.revision.saturating_add(1);
        }
        removed_count
    }

    pub fn pin_project(
        &mut self,
        project_id: &str,
        group_name: &str,
        preferred_slot: Option<usize>,
        locked: bool,
        pinned_at_ms: u64,
    ) -> Result<usize, WorkspaceIndexError> {
        let valid_group = validate_group_name(group_name)?;
        if !self.entries.contains_key(project_id) {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        }

        let already_pinned = self
            .entries
            .get(project_id)
            .is_some_and(|e| e.pin_state.is_pinned());
        if !already_pinned && self.pin_slots.len() >= self.config.max_pinned_entries {
            return Err(WorkspaceIndexError::PinLimitExceeded {
                current: self.pin_slots.len(),
                limit: self.config.max_pinned_entries,
            });
        }

        if let Some(slot) = preferred_slot {
            if slot >= self.config.max_pinned_entries {
                return Err(WorkspaceIndexError::InvalidPinSlot {
                    slot,
                    limit: self.config.max_pinned_entries,
                });
            }
        }

        if already_pinned {
            self.detach_pin_internal(project_id);
        }

        let mut ordered: Vec<String> = self.pin_slots.values().cloned().collect();
        let target_slot = match preferred_slot {
            Some(slot) if slot <= ordered.len() => slot,
            _ => ordered.len(),
        };
        ordered.insert(target_slot, project_id.to_string());
        self.rebuild_pin_slots(&ordered);

        if let Some(entry) = self.entries.get_mut(project_id) {
            entry.pin_state = PinState::Pinned(PinSlotEntry {
                slot: target_slot,
                group_name: valid_group.clone(),
                pinned_at_ms,
                locked,
            });
        }
        self.pin_groups
            .entry(valid_group)
            .or_default()
            .insert(project_id.to_string());
        self.revision = self.revision.saturating_add(1);
        Ok(target_slot)
    }

    pub fn unpin_project(
        &mut self,
        project_id: &str,
        force_locked: bool,
    ) -> Result<(), WorkspaceIndexError> {
        let Some(entry) = self.entries.get(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        if !entry.pin_state.is_pinned() {
            return Ok(());
        }
        if entry.pin_state.is_locked() && !force_locked {
            return Err(WorkspaceIndexError::PinLocked {
                project_id: project_id.to_string(),
            });
        }
        self.detach_pin_internal(project_id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn move_pin_slot(
        &mut self,
        project_id: &str,
        target_slot: usize,
    ) -> Result<(), WorkspaceIndexError> {
        let Some(entry) = self.entries.get(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        if !entry.pin_state.is_pinned() {
            return Err(WorkspaceIndexError::InvalidPinSlot {
                slot: target_slot,
                limit: self.pin_slots.len(),
            });
        }
        let mut ordered: Vec<String> = self
            .pin_slots
            .values()
            .filter(|id| id.as_str() != project_id)
            .cloned()
            .collect();
        if target_slot > ordered.len() {
            return Err(WorkspaceIndexError::InvalidPinSlot {
                slot: target_slot,
                limit: ordered.len() + 1,
            });
        }
        ordered.insert(target_slot, project_id.to_string());
        self.rebuild_pin_slots(&ordered);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_pin_locked(
        &mut self,
        project_id: &str,
        locked: bool,
    ) -> Result<(), WorkspaceIndexError> {
        let Some(entry) = self.entries.get_mut(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        if let PinState::Pinned(pin) = &mut entry.pin_state {
            pin.locked = locked;
            self.revision = self.revision.saturating_add(1);
            return Ok(());
        }
        Err(WorkspaceIndexError::InvalidConfig {
            detail: format!("工程尚未置顶，无法修改锁定状态：{project_id}"),
        })
    }

    pub fn assign_pin_group(
        &mut self,
        project_id: &str,
        new_group_name: &str,
    ) -> Result<(), WorkspaceIndexError> {
        let valid_group = validate_group_name(new_group_name)?;
        let Some(entry) = self.entries.get_mut(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        let PinState::Pinned(pin) = &mut entry.pin_state else {
            return Err(WorkspaceIndexError::InvalidConfig {
                detail: format!("工程尚未置顶，无法分配置顶分组：{project_id}"),
            });
        };
        let old_group = pin.group_name.clone();
        if old_group == valid_group {
            return Ok(());
        }
        if let Some(set) = self.pin_groups.get_mut(&old_group) {
            set.remove(project_id);
            if set.is_empty() {
                self.pin_groups.remove(&old_group);
            }
        }
        pin.group_name = valid_group.clone();
        self.pin_groups
            .entry(valid_group)
            .or_default()
            .insert(project_id.to_string());
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn probe_entry(
        &mut self,
        project_id: &str,
        result: LinkProbeResult,
        now_ms: u64,
        error_detail: Option<String>,
    ) -> Result<LinkHealthState, WorkspaceIndexError> {
        let Some(entry) = self.entries.get_mut(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        let diag = &mut entry.link_diagnosis;
        diag.last_probe_ms = now_ms;
        diag.last_probe_result = result;

        match result {
            LinkProbeResult::OnlineValid => {
                diag.state = LinkHealthState::Healthy;
                diag.last_healthy_ms = Some(now_ms);
                diag.consecutive_failures = 0;
                diag.last_error_detail = None;
                diag.suggested_relink_paths.clear();
                diag.should_prune = false;
            }
            LinkProbeResult::MissingFile => {
                diag.consecutive_failures = diag.consecutive_failures.saturating_add(1);
                diag.state = LinkHealthState::Missing;
                diag.last_error_detail =
                    error_detail.or_else(|| Some(String::from("工程文件在目标路径不存在")));
                let retention_exceeded = diag
                    .last_healthy_ms
                    .is_some_and(|t| now_ms.saturating_sub(t) >= self.config.missing_retention_ms);
                diag.should_prune = !entry.pin_state.is_pinned()
                    && diag.consecutive_failures >= self.config.max_missing_strikes
                    && retention_exceeded;
            }
            LinkProbeResult::VolumeOffline
            | LinkProbeResult::ReadTimeout
            | LinkProbeResult::PermissionDenied => {
                diag.consecutive_failures = diag.consecutive_failures.saturating_add(1);
                diag.state = LinkHealthState::TemporarilyUnavailable;
                diag.last_error_detail = error_detail.or_else(|| {
                    Some(match result {
                        LinkProbeResult::VolumeOffline => String::from("工程所在卷当前离线"),
                        LinkProbeResult::ReadTimeout => String::from("探测工程路径超时"),
                        _ => String::from("访问工程路径权限不足"),
                    })
                });
                diag.should_prune = false;
            }
            LinkProbeResult::CorruptedHeader => {
                diag.consecutive_failures = diag.consecutive_failures.saturating_add(1);
                diag.state = LinkHealthState::Corrupted;
                diag.last_error_detail =
                    error_detail.or_else(|| Some(String::from("工程文件头校验异常，疑似已损坏")));
                diag.should_prune = false;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(diag.state)
    }

    pub fn batch_probe(
        &mut self,
        probes: &BTreeMap<String, LinkProbeResult>,
        now_ms: u64,
    ) -> Result<BatchProbeResult, WorkspaceIndexError> {
        let mut out = BatchProbeResult {
            probed_count: 0,
            healthy_count: 0,
            missing_count: 0,
            unavailable_count: 0,
            corrupted_count: 0,
            pruned_ids: Vec::new(),
        };
        for (id, probe) in probes {
            let state = self.probe_entry(id, *probe, now_ms, None)?;
            out.probed_count += 1;
            match state {
                LinkHealthState::Healthy | LinkHealthState::Relinked => out.healthy_count += 1,
                LinkHealthState::Missing => out.missing_count += 1,
                LinkHealthState::TemporarilyUnavailable => out.unavailable_count += 1,
                LinkHealthState::Corrupted => out.corrupted_count += 1,
            }
        }
        if self.config.auto_prune_missing {
            out.pruned_ids = self.prune_expired_missing();
        }
        Ok(out)
    }

    pub fn suggest_relink_candidates(
        &mut self,
        project_id: &str,
        candidate_paths: &[String],
    ) -> Result<Vec<String>, WorkspaceIndexError> {
        let Some(entry) = self.entries.get(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        let target_name = entry.file_name.to_ascii_lowercase();
        let current_dedup = entry.dedup_key.clone();
        let mut matches = Vec::new();
        let mut seen = BTreeSet::new();

        for candidate in candidate_paths {
            let Ok(key) = normalize_project_path(
                candidate,
                self.config.max_path_bytes,
                self.config.case_insensitive_dedup,
            ) else {
                continue;
            };
            if key.dedup_key == current_dedup {
                continue;
            }
            if key.file_name.to_ascii_lowercase() == target_name
                && seen.insert(key.dedup_key.clone())
            {
                matches.push(key.display_path);
            }
        }

        if let Some(entry_mut) = self.entries.get_mut(project_id) {
            entry_mut.link_diagnosis.suggested_relink_paths = matches.clone();
            self.revision = self.revision.saturating_add(1);
        }
        Ok(matches)
    }

    pub fn relink_project(
        &mut self,
        project_id: &str,
        new_raw_path: &str,
        new_volume_kind: ProjectVolumeKind,
        now_ms: u64,
    ) -> Result<(), WorkspaceIndexError> {
        let new_key = normalize_project_path(
            new_raw_path,
            self.config.max_path_bytes,
            self.config.case_insensitive_dedup,
        )?;
        if let Some(owner_id) = self.path_to_id.get(&new_key.dedup_key) {
            if owner_id != project_id {
                return Err(WorkspaceIndexError::RelinkTargetConflict {
                    project_id: project_id.to_string(),
                    target_path: new_key.display_path,
                });
            }
        }
        let Some(entry) = self.entries.get_mut(project_id) else {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        };
        let old_dedup = entry.dedup_key.clone();
        self.path_to_id.remove(&old_dedup);
        entry.canonical_path = new_key.display_path;
        entry.dedup_key = new_key.dedup_key.clone();
        entry.file_name = new_key.file_name;
        entry.volume_kind = new_volume_kind;
        entry.link_diagnosis.state = LinkHealthState::Relinked;
        entry.link_diagnosis.last_probe_ms = now_ms;
        entry.link_diagnosis.last_healthy_ms = Some(now_ms);
        entry.link_diagnosis.consecutive_failures = 0;
        entry.link_diagnosis.last_probe_result = LinkProbeResult::OnlineValid;
        entry.link_diagnosis.last_error_detail = None;
        entry.link_diagnosis.suggested_relink_paths.clear();
        entry.link_diagnosis.should_prune = false;
        self.path_to_id
            .insert(new_key.dedup_key, project_id.to_string());
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn prune_expired_missing(&mut self) -> Vec<String> {
        let prune_ids: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.link_diagnosis.should_prune && !entry.pin_state.is_pinned())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &prune_ids {
            if let Some(entry) = self.entries.remove(id) {
                self.path_to_id.remove(&entry.dedup_key);
                self.metadata_cache.remove(id);
            }
        }
        if !prune_ids.is_empty() {
            self.revision = self.revision.saturating_add(1);
        }
        prune_ids
    }

    pub fn upsert_metadata_cache(
        &mut self,
        project_id: &str,
        snapshot: ProjectMetadataSnapshot,
        now_ms: u64,
    ) -> Result<u64, WorkspaceIndexError> {
        if !self.entries.contains_key(project_id) {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        }
        snapshot.validate(project_id)?;
        let fingerprint = snapshot.compute_fingerprint();
        let entry = MetadataCacheEntry {
            source_modified_at_ms: snapshot.modified_at_ms,
            source_file_size_bytes: snapshot.file_size_bytes,
            snapshot,
            cached_at_ms: now_ms,
            hit_count: 0,
            status: CacheStatus::Fresh,
            fingerprint,
        };
        if let Some(index_entry) = self.entries.get_mut(project_id) {
            index_entry.display_title = entry.snapshot.title.clone();
            index_entry.tags = entry.snapshot.tags.clone();
        }
        self.metadata_cache.insert(project_id.to_string(), entry);
        self.revision = self.revision.saturating_add(1);
        Ok(fingerprint)
    }

    pub fn get_metadata_cache(
        &mut self,
        project_id: &str,
        now_ms: u64,
        observed_modified_at_ms: Option<u64>,
        observed_file_size_bytes: Option<u64>,
    ) -> Result<Option<&MetadataCacheEntry>, WorkspaceIndexError> {
        if !self.entries.contains_key(project_id) {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        }
        let Some(cache) = self.metadata_cache.get_mut(project_id) else {
            return Ok(None);
        };
        let actual_fp = cache.snapshot.compute_fingerprint();
        if actual_fp != cache.fingerprint {
            return Err(WorkspaceIndexError::MetadataCorrupted {
                project_id: project_id.to_string(),
                reason: String::from("缓存快照指纹不匹配"),
            });
        }

        if cache.status != CacheStatus::Invalidated {
            if let Some(mtime) = observed_modified_at_ms {
                if mtime != cache.source_modified_at_ms {
                    cache.status = CacheStatus::StaleByMtime;
                }
            }
            if cache.status == CacheStatus::Fresh {
                if let Some(size) = observed_file_size_bytes {
                    if size != cache.source_file_size_bytes {
                        cache.status = CacheStatus::StaleBySize;
                    }
                }
            }
            if cache.status == CacheStatus::Fresh
                && now_ms.saturating_sub(cache.cached_at_ms) >= self.config.cache_ttl_ms
            {
                cache.status = CacheStatus::StaleByTtl;
            }
        }

        if cache.status == CacheStatus::Fresh {
            cache.hit_count = cache.hit_count.saturating_add(1);
        }
        Ok(self.metadata_cache.get(project_id))
    }

    pub fn invalidate_metadata_cache(
        &mut self,
        project_id: &str,
    ) -> Result<(), WorkspaceIndexError> {
        if !self.entries.contains_key(project_id) {
            return Err(WorkspaceIndexError::ProjectNotFound {
                project_id: project_id.to_string(),
            });
        }
        if let Some(cache) = self.metadata_cache.get_mut(project_id) {
            cache.status = CacheStatus::Invalidated;
            self.revision = self.revision.saturating_add(1);
        }
        Ok(())
    }

    pub fn refresh_cache_statuses(&mut self, now_ms: u64) -> usize {
        let mut newly_stale = 0usize;
        for cache in self.metadata_cache.values_mut() {
            if cache.status == CacheStatus::Fresh
                && now_ms.saturating_sub(cache.cached_at_ms) >= self.config.cache_ttl_ms
            {
                cache.status = CacheStatus::StaleByTtl;
                newly_stale += 1;
            }
        }
        if newly_stale > 0 {
            self.revision = self.revision.saturating_add(1);
        }
        newly_stale
    }

    pub fn compute_frecency_score(entry: &WorkspaceIndexEntry, now_ms: u64) -> u64 {
        let age_ms = now_ms.saturating_sub(entry.last_opened_at_ms);
        let recency_weight = if age_ms <= 3_600_000 {
            100
        } else if age_ms <= 86_400_000 {
            70
        } else if age_ms <= 604_800_000 {
            40
        } else if age_ms <= 2_592_000_000 {
            20
        } else {
            5
        };
        let pin_bonus: u64 = if entry.pin_state.is_pinned() {
            10_000
        } else {
            0
        };
        let freq_part = entry.open_count.saturating_mul(recency_weight);
        pin_bonus.saturating_add(freq_part)
    }

    pub fn query(&self, filter: &RecentQuery, now_ms: u64) -> Vec<QueryResultItem> {
        let kw_lower = filter
            .keyword
            .as_deref()
            .map(|k| k.trim().to_ascii_lowercase())
            .filter(|k| !k.is_empty());

        let mut items: Vec<QueryResultItem> = self
            .entries
            .values()
            .filter(|entry| {
                if filter.only_pinned && !entry.pin_state.is_pinned() {
                    return false;
                }
                if !filter.include_missing && entry.link_diagnosis.state == LinkHealthState::Missing
                {
                    return false;
                }
                if let Some(vol) = filter.volume_kind {
                    if entry.volume_kind != vol {
                        return false;
                    }
                }
                if let Some(ref req_group) = filter.group_name {
                    if entry.pin_state.group_name() != Some(req_group.as_str()) {
                        return false;
                    }
                }
                if !filter.required_tags.is_empty()
                    && !filter
                        .required_tags
                        .iter()
                        .all(|tag| entry.tags.contains(tag))
                {
                    return false;
                }
                if let Some(ref kw) = kw_lower {
                    let title_hit = entry.display_title.to_ascii_lowercase().contains(kw);
                    let path_hit = entry.canonical_path.to_ascii_lowercase().contains(kw);
                    let tag_hit = entry
                        .tags
                        .iter()
                        .any(|tag| tag.to_ascii_lowercase().contains(kw));
                    if !title_hit && !path_hit && !tag_hit {
                        return false;
                    }
                }
                true
            })
            .map(|entry| {
                let cache_status = self.metadata_cache.get(&entry.project_id).map(|c| c.status);
                QueryResultItem {
                    project_id: entry.project_id.clone(),
                    display_title: entry.display_title.clone(),
                    canonical_path: entry.canonical_path.clone(),
                    volume_kind: entry.volume_kind,
                    is_pinned: entry.pin_state.is_pinned(),
                    pin_slot: entry.pin_state.slot(),
                    pin_group: entry.pin_state.group_name().map(str::to_string),
                    pin_locked: entry.pin_state.is_locked(),
                    link_state: entry.link_diagnosis.state,
                    cache_status,
                    frecency_score: Self::compute_frecency_score(entry, now_ms),
                    last_opened_at_ms: entry.last_opened_at_ms,
                    open_count: entry.open_count,
                }
            })
            .collect();

        items.sort_by(|a, b| {
            let pin_cmp = b.is_pinned.cmp(&a.is_pinned);
            if pin_cmp != std::cmp::Ordering::Equal {
                return pin_cmp;
            }
            if a.is_pinned && b.is_pinned {
                let slot_cmp = a.pin_slot.cmp(&b.pin_slot);
                if slot_cmp != std::cmp::Ordering::Equal {
                    return slot_cmp;
                }
            }
            match self.config.sort_mode {
                RecentSortMode::PinnedThenLastOpened => b
                    .last_opened_at_ms
                    .cmp(&a.last_opened_at_ms)
                    .then_with(|| a.project_id.cmp(&b.project_id)),
                RecentSortMode::PinnedThenFrecency => b
                    .frecency_score
                    .cmp(&a.frecency_score)
                    .then_with(|| b.last_opened_at_ms.cmp(&a.last_opened_at_ms))
                    .then_with(|| a.project_id.cmp(&b.project_id)),
                RecentSortMode::PinnedThenTitle => a
                    .display_title
                    .to_ascii_lowercase()
                    .cmp(&b.display_title.to_ascii_lowercase())
                    .then_with(|| a.project_id.cmp(&b.project_id)),
                RecentSortMode::PinnedThenModified => {
                    let am = self
                        .metadata_cache
                        .get(&a.project_id)
                        .map(|c| c.snapshot.modified_at_ms)
                        .unwrap_or(a.last_opened_at_ms);
                    let bm = self
                        .metadata_cache
                        .get(&b.project_id)
                        .map(|c| c.snapshot.modified_at_ms)
                        .unwrap_or(b.last_opened_at_ms);
                    bm.cmp(&am).then_with(|| a.project_id.cmp(&b.project_id))
                }
            }
        });

        if let Some(limit) = filter.limit {
            items.truncate(limit);
        }
        items
    }

    pub fn compute_index_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = hash_u64(h, self.revision);
        for (id, entry) in &self.entries {
            h = hash_str(h, id);
            h = hash_str(h, &entry.canonical_path);
            h = hash_u64(h, entry.last_opened_at_ms);
            h = hash_u64(h, entry.open_count);
            h = hash_u8(h, entry.pin_state.is_pinned() as u8);
            if let Some(slot) = entry.pin_state.slot() {
                h = hash_u64(h, slot as u64);
            }
            h = hash_u8(h, entry.link_diagnosis.state as u8);
            if let Some(cache) = self.metadata_cache.get(id) {
                h = hash_u64(h, cache.fingerprint);
                h = hash_u8(h, cache.status as u8);
            }
        }
        h
    }

    pub fn verify_index_integrity(
        &self,
        expected_checksum: u64,
    ) -> Result<(), WorkspaceIndexError> {
        let actual = self.compute_index_checksum();
        if actual != expected_checksum {
            return Err(WorkspaceIndexError::ChecksumMismatch {
                expected: expected_checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn build_audit_report(&self) -> WorkspaceIndexAuditReport {
        let total_entries = self.entries.len();
        let mut pinned_count = 0usize;
        let mut locked_pin_count = 0usize;
        let mut healthy_count = 0usize;
        let mut missing_count = 0usize;
        let mut unavailable_count = 0usize;
        let mut corrupted_count = 0usize;
        let mut relinked_count = 0usize;
        let mut fresh_cache_count = 0usize;
        let mut stale_cache_count = 0usize;
        let mut missing_cache_count = 0usize;
        let mut total_cache_hits = 0u64;
        let mut warnings_zh = Vec::new();

        for (id, entry) in &self.entries {
            if entry.pin_state.is_pinned() {
                pinned_count += 1;
                if entry.pin_state.is_locked() {
                    locked_pin_count += 1;
                }
            }
            match entry.link_diagnosis.state {
                LinkHealthState::Healthy => healthy_count += 1,
                LinkHealthState::Missing => missing_count += 1,
                LinkHealthState::TemporarilyUnavailable => unavailable_count += 1,
                LinkHealthState::Corrupted => corrupted_count += 1,
                LinkHealthState::Relinked => relinked_count += 1,
            }
            match self.metadata_cache.get(id) {
                Some(cache) => {
                    total_cache_hits = total_cache_hits.saturating_add(cache.hit_count);
                    if cache.status.is_fresh() {
                        fresh_cache_count += 1;
                    } else {
                        stale_cache_count += 1;
                    }
                }
                None => missing_cache_count += 1,
            }
        }

        if missing_count > 0 {
            warnings_zh.push(format!("检测到 {missing_count} 个断链缺失工程"));
        }
        if corrupted_count > 0 {
            warnings_zh.push(format!("检测到 {corrupted_count} 个文件头损坏工程"));
        }
        if stale_cache_count > 0 {
            warnings_zh.push(format!("有 {stale_cache_count} 项元数据缓存需要刷新"));
        }

        let health_score_bps = if total_entries == 0 {
            10_000
        } else {
            let good = healthy_count + relinked_count;
            let raw = (good as u64)
                .saturating_mul(10_000)
                .checked_div(total_entries as u64)
                .unwrap_or(10_000);
            raw as u32
        };

        WorkspaceIndexAuditReport {
            total_entries,
            pinned_count,
            locked_pin_count,
            healthy_count,
            missing_count,
            unavailable_count,
            corrupted_count,
            relinked_count,
            fresh_cache_count,
            stale_cache_count,
            missing_cache_count,
            total_cache_hits,
            health_score_bps,
            checksum: self.compute_index_checksum(),
            warnings_zh,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let report = self.build_audit_report();
        format!(
            "最近工程索引汇总：共 {} 项（置顶 {} / 锁定 {}），健康 {}，已重链 {}，断链 {}，暂时不可用 {}，损坏 {}；缓存有效 {} / 过期 {} / 缺失 {}，健康评分 {} bps，校验和 0x{:016x}",
            report.total_entries,
            report.pinned_count,
            report.locked_pin_count,
            report.healthy_count,
            report.relinked_count,
            report.missing_count,
            report.unavailable_count,
            report.corrupted_count,
            report.fresh_cache_count,
            report.stale_cache_count,
            report.missing_cache_count,
            report.health_score_bps,
            report.checksum,
        )
    }

    fn detach_pin_internal(&mut self, project_id: &str) {
        let mut group_to_clean = None;
        if let Some(entry) = self.entries.get_mut(project_id) {
            if let PinState::Pinned(pin) = &entry.pin_state {
                self.pin_slots.remove(&pin.slot);
                group_to_clean = Some(pin.group_name.clone());
            }
            entry.pin_state = PinState::Unpinned;
        }
        if let Some(group) = group_to_clean {
            if let Some(set) = self.pin_groups.get_mut(&group) {
                set.remove(project_id);
                if set.is_empty() {
                    self.pin_groups.remove(&group);
                }
            }
        }
        self.compact_pin_slots();
    }

    fn compact_pin_slots(&mut self) {
        let ordered: Vec<String> = self.pin_slots.values().cloned().collect();
        self.rebuild_pin_slots(&ordered);
    }

    fn rebuild_pin_slots(&mut self, ordered: &[String]) {
        self.pin_slots.clear();
        for (slot, id) in ordered.iter().enumerate() {
            self.pin_slots.insert(slot, id.clone());
            if let Some(entry) = self.entries.get_mut(id) {
                if let PinState::Pinned(pin) = &mut entry.pin_state {
                    pin.slot = slot;
                }
            }
        }
    }

    fn evict_one_unpinned(&mut self, now_ms: u64) -> Result<String, WorkspaceIndexError> {
        let candidate = self
            .entries
            .values()
            .filter(|entry| !entry.pin_state.is_pinned())
            .min_by(|a, b| match self.config.eviction_policy {
                EvictionPolicy::LeastRecentlyOpened => a
                    .last_opened_at_ms
                    .cmp(&b.last_opened_at_ms)
                    .then_with(|| a.project_id.cmp(&b.project_id)),
                EvictionPolicy::LowestFrecency => Self::compute_frecency_score(a, now_ms)
                    .cmp(&Self::compute_frecency_score(b, now_ms))
                    .then_with(|| a.last_opened_at_ms.cmp(&b.last_opened_at_ms))
                    .then_with(|| a.project_id.cmp(&b.project_id)),
                EvictionPolicy::OldestUnpinned => a
                    .first_opened_at_ms
                    .cmp(&b.first_opened_at_ms)
                    .then_with(|| a.project_id.cmp(&b.project_id)),
            })
            .map(|e| e.project_id.clone());

        let Some(evict_id) = candidate else {
            return Err(WorkspaceIndexError::IndexCapacityExceeded {
                current: self.entries.len(),
                limit: self.config.max_recent_entries,
            });
        };
        if let Some(removed) = self.entries.remove(&evict_id) {
            self.path_to_id.remove(&removed.dedup_key);
            self.metadata_cache.remove(&evict_id);
        }
        Ok(evict_id)
    }
}

fn hash_u8(mut h: u64, b: u8) -> u64 {
    h ^= b as u64;
    h.wrapping_mul(FNV1A_PRIME)
}

fn hash_u16(mut h: u64, v: u16) -> u64 {
    for b in v.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_u32(mut h: u64, v: u32) -> u64 {
    for b in v.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_u64(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_str(mut h: u64, s: &str) -> u64 {
    h = hash_u64(h, s.len() as u64);
    for &b in s.as_bytes() {
        h = hash_u8(h, b);
    }
    h
}

#[cfg(test)]
mod tests;
