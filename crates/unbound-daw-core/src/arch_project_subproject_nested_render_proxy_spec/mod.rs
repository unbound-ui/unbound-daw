use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyCacheError {
    InvalidConfig(String),
    EmptyIdentifier(String),
    DuplicateSubproject(String),
    SubprojectNotFound(String),
    EdgeNotFound(String, String),
    SelfCycleDetected(String),
    CycleDetected(Vec<String>),
    NestingDepthExceeded {
        subproject_id: String,
        depth: usize,
        limit: usize,
    },
    InvalidAudioFormat(String),
    InvalidFrameRange {
        start: u64,
        length: u64,
    },
    InvalidParameter(String),
    InvalidStateTransition {
        key: String,
        from: String,
        to: String,
    },
    ProxyNotFound(String),
    ChecksumMismatch {
        key: String,
        expected: u64,
        actual: u64,
    },
    ProxyLockedOrPinned(String),
    QuotaExceeded {
        required_bytes: u64,
        available_bytes: u64,
    },
    TaskNotFound(u64),
    DependencyNotReady {
        parent_id: String,
        child_id: String,
    },
    SnapshotCorrupted(String),
    InvariantViolation(String),
}

impl fmt::Display for ProxyCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "代理缓存配置无效：{}", msg),
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空：{}", field),
            Self::DuplicateSubproject(id) => write!(f, "子项目标识重复：{}", id),
            Self::SubprojectNotFound(id) => write!(f, "未找到指定子项目：{}", id),
            Self::EdgeNotFound(parent, child) => {
                write!(f, "未找到嵌套引用边：{} -> {}", parent, child)
            }
            Self::SelfCycleDetected(id) => write!(f, "检测到子项目自环引用：{}", id),
            Self::CycleDetected(chain) => {
                write!(f, "检测到子项目循环依赖：{}", chain.join(" -> "))
            }
            Self::NestingDepthExceeded {
                subproject_id,
                depth,
                limit,
            } => write!(
                f,
                "子项目 {} 嵌套深度 {} 超过上限 {}",
                subproject_id, depth, limit
            ),
            Self::InvalidAudioFormat(msg) => write!(f, "代理音频格式无效：{}", msg),
            Self::InvalidFrameRange { start, length } => {
                write!(f, "音频帧区间无效：起点 {}，长度 {}", start, length)
            }
            Self::InvalidParameter(msg) => write!(f, "参数超出允许范围：{}", msg),
            Self::InvalidStateTransition { key, from, to } => {
                write!(f, "代理条目 {} 状态迁移非法：{} -> {}", key, from, to)
            }
            Self::ProxyNotFound(key) => write!(f, "未找到指定代理缓存条目：{}", key),
            Self::ChecksumMismatch {
                key,
                expected,
                actual,
            } => write!(
                f,
                "代理条目 {} 校验和不匹配：预期 {:#018x}，实际 {:#018x}",
                key, expected, actual
            ),
            Self::ProxyLockedOrPinned(key) => {
                write!(f, "代理条目 {} 当前已锁定或已置顶，拒绝操作", key)
            }
            Self::QuotaExceeded {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "代理缓存配额不足：需要 {} 字节，可用 {} 字节",
                required_bytes, available_bytes
            ),
            Self::TaskNotFound(task_id) => write!(f, "未找到渲染任务编号：{}", task_id),
            Self::DependencyNotReady {
                parent_id,
                child_id,
            } => write!(
                f,
                "父子项目渲染顺序不满足：{} 依赖的子项目 {} 尚未就绪",
                parent_id, child_id
            ),
            Self::SnapshotCorrupted(msg) => write!(f, "缓存快照已损坏：{}", msg),
            Self::InvariantViolation(msg) => write!(f, "代理缓存不变量审计失败：{}", msg),
        }
    }
}

impl Error for ProxyCacheError {}

pub type ProxyResult<T> = Result<T, ProxyCacheError>;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn fnv1a_extend_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn fnv1a_extend_u32(hash: &mut u64, value: u32) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn fnv1a_extend_u16(hash: &mut u64, value: u16) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn fnv1a_extend_u8(hash: &mut u64, value: u8) {
    *hash ^= u64::from(value);
    *hash = hash.wrapping_mul(0x100000001b3);
}

fn fnv1a_extend_str(hash: &mut u64, value: &str) {
    fnv1a_extend_u64(hash, value.len() as u64);
    for byte in value.as_bytes() {
        fnv1a_extend_u8(hash, *byte);
    }
}

fn fnv1a_extend_i32(hash: &mut u64, value: i32) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubprojectId(String);

impl SubprojectId {
    pub fn new(raw: &str) -> ProxyResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ProxyCacheError::EmptyIdentifier("子项目标识".to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SubprojectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProxyCacheKey(u64);

impl ProxyCacheKey {
    pub fn from_raw(value: u64) -> Self {
        Self(value)
    }

    pub fn value(&self) -> u64 {
        self.0
    }

    pub fn hex_string(&self) -> String {
        format!("{:016x}", self.0)
    }
}

impl fmt::Display for ProxyCacheKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleDepth {
    Int16,
    Int24,
    Float32,
    Float64,
}

impl SampleDepth {
    pub fn bytes_per_sample(&self) -> u64 {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Int16 => 1,
            Self::Int24 => 2,
            Self::Float32 => 3,
            Self::Float64 => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Int16 => "16位整型",
            Self::Int24 => "24位整型",
            Self::Float32 => "32位浮点",
            Self::Float64 => "64位浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProxyQualityTier {
    Draft,
    Standard,
    High,
    Master,
}

impl ProxyQualityTier {
    pub fn code(&self) -> u8 {
        match self {
            Self::Draft => 1,
            Self::Standard => 2,
            Self::High => 3,
            Self::Master => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Standard => "标准",
            Self::High => "高质量",
            Self::Master => "母带级",
        }
    }

    pub fn cost_multiplier_bps(&self) -> u64 {
        match self {
            Self::Draft => 5_000,
            Self::Standard => 10_000,
            Self::High => 15_000,
            Self::Master => 20_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailPolicy {
    Disabled,
    FixedFrames(u64),
    AutoSilence {
        threshold_mdbfs: i32,
        max_frames: u64,
    },
    CappedPluginTail {
        max_frames: u64,
    },
}

impl TailPolicy {
    pub fn validate(&self) -> ProxyResult<()> {
        match self {
            Self::Disabled => Ok(()),
            Self::FixedFrames(frames) => {
                if *frames == 0 {
                    return Err(ProxyCacheError::InvalidParameter(
                        "固定尾音帧数必须大于零".to_string(),
                    ));
                }
                Ok(())
            }
            Self::AutoSilence {
                threshold_mdbfs,
                max_frames,
            } => {
                if *threshold_mdbfs > 0 || *threshold_mdbfs < -144_000 {
                    return Err(ProxyCacheError::InvalidParameter(
                        "静音检测阈值必须在 -144000 至 0 mdBFS 之间".to_string(),
                    ));
                }
                if *max_frames == 0 {
                    return Err(ProxyCacheError::InvalidParameter(
                        "自动静音尾音上限帧数必须大于零".to_string(),
                    ));
                }
                Ok(())
            }
            Self::CappedPluginTail { max_frames } => {
                if *max_frames == 0 {
                    return Err(ProxyCacheError::InvalidParameter(
                        "插件尾音上限帧数必须大于零".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn reserved_tail_frames(&self) -> u64 {
        match self {
            Self::Disabled => 0,
            Self::FixedFrames(frames) => *frames,
            Self::AutoSilence { max_frames, .. } => *max_frames,
            Self::CappedPluginTail { max_frames } => *max_frames,
        }
    }

    pub fn extend_hash(&self, hash: &mut u64) {
        match self {
            Self::Disabled => fnv1a_extend_u8(hash, 0),
            Self::FixedFrames(frames) => {
                fnv1a_extend_u8(hash, 1);
                fnv1a_extend_u64(hash, *frames);
            }
            Self::AutoSilence {
                threshold_mdbfs,
                max_frames,
            } => {
                fnv1a_extend_u8(hash, 2);
                fnv1a_extend_i32(hash, *threshold_mdbfs);
                fnv1a_extend_u64(hash, *max_frames);
            }
            Self::CappedPluginTail { max_frames } => {
                fnv1a_extend_u8(hash, 3);
                fnv1a_extend_u64(hash, *max_frames);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub depth: SampleDepth,
    pub quality: ProxyQualityTier,
}

impl ProxyFormat {
    pub fn validate(&self) -> ProxyResult<()> {
        let supported = matches!(
            self.sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        );
        if !supported {
            return Err(ProxyCacheError::InvalidAudioFormat(format!(
                "不支持的采样率：{} Hz",
                self.sample_rate_hz
            )));
        }
        if self.channels == 0 || self.channels > 64 {
            return Err(ProxyCacheError::InvalidAudioFormat(format!(
                "通道数必须在 1 至 64 之间，当前为 {}",
                self.channels
            )));
        }
        Ok(())
    }

    pub fn bytes_per_frame(&self) -> u64 {
        u64::from(self.channels).saturating_mul(self.depth.bytes_per_sample())
    }

    pub fn estimate_bytes(&self, total_frames: u64) -> u64 {
        total_frames.saturating_mul(self.bytes_per_frame())
    }

    pub fn extend_hash(&self, hash: &mut u64) {
        fnv1a_extend_u32(hash, self.sample_rate_hz);
        fnv1a_extend_u16(hash, self.channels);
        fnv1a_extend_u8(hash, self.depth.code());
        fnv1a_extend_u8(hash, self.quality.code());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestingEdge {
    pub parent_id: SubprojectId,
    pub child_id: SubprojectId,
    pub instance_id: String,
    pub start_frame: u64,
    pub gain_mdb: i32,
    pub stretch_ratio_bps: u32,
    pub bypassed: bool,
}

impl NestingEdge {
    pub fn validate(&self) -> ProxyResult<()> {
        if self.instance_id.trim().is_empty() {
            return Err(ProxyCacheError::EmptyIdentifier("嵌套实例标识".to_string()));
        }
        if self.parent_id == self.child_id {
            return Err(ProxyCacheError::SelfCycleDetected(
                self.parent_id.to_string(),
            ));
        }
        if self.gain_mdb < -144_000 || self.gain_mdb > 24_000 {
            return Err(ProxyCacheError::InvalidParameter(
                "嵌套增益必须在 -144000 至 24000 mdB 之间".to_string(),
            ));
        }
        if self.stretch_ratio_bps < 2_500 || self.stretch_ratio_bps > 40_000 {
            return Err(ProxyCacheError::InvalidParameter(
                "时间伸缩比例必须在 2500 至 40000 bps 之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn extend_hash(&self, hash: &mut u64) {
        fnv1a_extend_str(hash, self.child_id.as_str());
        fnv1a_extend_str(hash, &self.instance_id);
        fnv1a_extend_u64(hash, self.start_frame);
        fnv1a_extend_i32(hash, self.gain_mdb);
        fnv1a_extend_u32(hash, self.stretch_ratio_bps);
        fnv1a_extend_u8(hash, u8::from(self.bypassed));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubprojectNode {
    pub id: SubprojectId,
    pub display_name: String,
    pub revision: u64,
    pub content_digest: u64,
    pub tempo_mbpm: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub body_frames: u64,
    pub format: ProxyFormat,
    pub tail_policy: TailPolicy,
    pub pinned: bool,
    pub tags: BTreeSet<String>,
}

impl SubprojectNode {
    pub fn validate(&self) -> ProxyResult<()> {
        if self.display_name.trim().is_empty() {
            return Err(ProxyCacheError::EmptyIdentifier("子项目名称".to_string()));
        }
        if self.tempo_mbpm < 20_000 || self.tempo_mbpm > 999_000 {
            return Err(ProxyCacheError::InvalidParameter(
                "速度值必须在 20000 至 999000 mBPM 之间".to_string(),
            ));
        }
        let valid_den = matches!(self.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32);
        if self.time_sig_num == 0 || !valid_den {
            return Err(ProxyCacheError::InvalidParameter(
                "拍号配置无效".to_string(),
            ));
        }
        if self.body_frames == 0 {
            return Err(ProxyCacheError::InvalidFrameRange {
                start: 0,
                length: 0,
            });
        }
        self.format.validate()?;
        self.tail_policy.validate()?;
        Ok(())
    }

    pub fn total_frames(&self) -> u64 {
        self.body_frames
            .saturating_add(self.tail_policy.reserved_tail_frames())
    }

    pub fn estimated_proxy_bytes(&self) -> u64 {
        self.format.estimate_bytes(self.total_frames())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProxyState {
    Missing,
    Queued,
    Rendering,
    Valid,
    Stale,
    Corrupted,
    Evicted,
}

impl ProxyState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Missing => "缺失",
            Self::Queued => "排队中",
            Self::Rendering => "渲染中",
            Self::Valid => "有效",
            Self::Stale => "已过期",
            Self::Corrupted => "已损坏",
            Self::Evicted => "已淘汰",
        }
    }

    pub fn can_transition_to(&self, next: Self) -> bool {
        if *self == next {
            return true;
        }
        match self {
            Self::Missing => matches!(next, Self::Queued | Self::Rendering),
            Self::Queued => matches!(next, Self::Rendering | Self::Stale | Self::Missing),
            Self::Rendering => matches!(next, Self::Valid | Self::Corrupted | Self::Stale),
            Self::Valid => matches!(
                next,
                Self::Stale | Self::Corrupted | Self::Evicted | Self::Queued
            ),
            Self::Stale => matches!(next, Self::Queued | Self::Rendering | Self::Evicted),
            Self::Corrupted => matches!(next, Self::Queued | Self::Rendering | Self::Evicted),
            Self::Evicted => matches!(next, Self::Queued | Self::Rendering | Self::Missing),
        }
    }

    pub fn is_evictable(&self) -> bool {
        matches!(self, Self::Valid | Self::Stale | Self::Corrupted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidationReason {
    SourceContentChanged,
    ChildProxyChanged,
    FormatChanged,
    TailPolicyChanged,
    TempoChanged,
    ManualInvalidate,
    ChecksumFailure,
    TtlExpired,
}

impl InvalidationReason {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SourceContentChanged => "源工程内容变更",
            Self::ChildProxyChanged => "子项目代理变更",
            Self::FormatChanged => "音频格式变更",
            Self::TailPolicyChanged => "尾音策略变更",
            Self::TempoChanged => "速度或拍号变更",
            Self::ManualInvalidate => "手动失效",
            Self::ChecksumFailure => "校验和验证失败",
            Self::TtlExpired => "生存周期到期",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionPolicy {
    Lru,
    OldestFirst,
    LargestFirst,
    StaleThenLru,
    ShallowestFirst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyCachePolicy {
    pub max_nesting_depth: usize,
    pub max_cache_bytes: u64,
    pub soft_watermark_bps: u32,
    pub max_entries: usize,
    pub ttl_ms: u64,
    pub eviction_policy: EvictionPolicy,
    pub allow_deduplication: bool,
}

impl ProxyCachePolicy {
    pub fn default_policy() -> Self {
        Self {
            max_nesting_depth: 16,
            max_cache_bytes: 2 * 1024 * 1024 * 1024,
            soft_watermark_bps: 8_000,
            max_entries: 4_096,
            ttl_ms: 7 * 24 * 3_600 * 1_000,
            eviction_policy: EvictionPolicy::StaleThenLru,
            allow_deduplication: true,
        }
    }

    pub fn validate(&self) -> ProxyResult<()> {
        if self.max_nesting_depth == 0 || self.max_nesting_depth > 64 {
            return Err(ProxyCacheError::InvalidConfig(
                "最大嵌套深度必须在 1 至 64 之间".to_string(),
            ));
        }
        if self.max_cache_bytes == 0 {
            return Err(ProxyCacheError::InvalidConfig(
                "最大缓存字节配额必须大于零".to_string(),
            ));
        }
        if self.soft_watermark_bps == 0 || self.soft_watermark_bps > 10_000 {
            return Err(ProxyCacheError::InvalidConfig(
                "软水位比例必须在 1 至 10000 bps 之间".to_string(),
            ));
        }
        if self.max_entries == 0 {
            return Err(ProxyCacheError::InvalidConfig(
                "最大缓存条目数必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn soft_watermark_bytes(&self) -> u64 {
        self.max_cache_bytes
            .saturating_mul(u64::from(self.soft_watermark_bps))
            / 10_000
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyEntry {
    pub key: ProxyCacheKey,
    pub subproject_id: SubprojectId,
    pub state: ProxyState,
    pub nesting_depth: usize,
    pub byte_size: u64,
    pub actual_frames: u64,
    pub payload_checksum: u64,
    pub created_at_ms: u64,
    pub last_access_ms: u64,
    pub access_count: u64,
    pub active_locks: u32,
    pub pinned: bool,
    pub invalidation_reason: Option<InvalidationReason>,
    pub shared_owners: BTreeSet<SubprojectId>,
}

impl ProxyEntry {
    pub fn is_protected(&self) -> bool {
        self.pinned || self.active_locks > 0 || self.state == ProxyState::Rendering
    }

    pub fn is_expired(&self, now_ms: u64, ttl_ms: u64) -> bool {
        if ttl_ms == 0 || self.state != ProxyState::Valid {
            return false;
        }
        now_ms.saturating_sub(self.created_at_ms) >= ttl_ms
    }

    pub fn transition_to(&mut self, next: ProxyState) -> ProxyResult<()> {
        if !self.state.can_transition_to(next) {
            return Err(ProxyCacheError::InvalidStateTransition {
                key: self.key.hex_string(),
                from: self.state.label_zh().to_string(),
                to: next.label_zh().to_string(),
            });
        }
        self.state = next;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderTask {
    pub task_id: u64,
    pub subproject_id: SubprojectId,
    pub cache_key: ProxyCacheKey,
    pub wave_index: usize,
    pub nesting_depth: usize,
    pub estimated_bytes: u64,
    pub child_keys: Vec<ProxyCacheKey>,
    pub reason: Option<InvalidationReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedRenderPlan {
    pub root_ids: BTreeSet<SubprojectId>,
    pub waves: Vec<Vec<RenderTask>>,
    pub cache_hits: Vec<(SubprojectId, ProxyCacheKey)>,
    pub total_estimated_bytes: u64,
}

impl NestedRenderPlan {
    pub fn total_tasks(&self) -> usize {
        self.waves.iter().map(|wave| wave.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.total_tasks() == 0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProxyCacheMetrics {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub dedup_hits: u64,
    pub invalidations: u64,
    pub evictions: u64,
    pub evicted_bytes: u64,
    pub render_completed: u64,
    pub render_failed: u64,
    pub bytes_saved_by_reuse: u64,
}

impl ProxyCacheMetrics {
    pub fn hit_rate_bps(&self) -> u32 {
        let total = self.cache_hits.saturating_add(self.cache_misses);
        if total == 0 {
            return 0;
        }
        ((self.cache_hits.saturating_mul(10_000)) / total) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub healthy: bool,
    pub node_count: usize,
    pub edge_count: usize,
    pub entry_count: usize,
    pub total_tracked_bytes: u64,
    pub max_depth_observed: usize,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheSnapshot {
    pub schema_version: u32,
    pub node_count: usize,
    pub edge_count: usize,
    pub entry_count: usize,
    pub total_bytes: u64,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
pub struct ProxyCacheCoordinator {
    policy: ProxyCachePolicy,
    nodes: BTreeMap<SubprojectId, SubprojectNode>,
    children: BTreeMap<SubprojectId, Vec<NestingEdge>>,
    parents: BTreeMap<SubprojectId, BTreeSet<SubprojectId>>,
    entries: BTreeMap<ProxyCacheKey, ProxyEntry>,
    active_key_by_node: BTreeMap<SubprojectId, ProxyCacheKey>,
    next_task_id: u64,
    active_tasks: BTreeMap<u64, RenderTask>,
    metrics: ProxyCacheMetrics,
}

impl ProxyCacheCoordinator {
    pub fn new(policy: ProxyCachePolicy) -> ProxyResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            nodes: BTreeMap::new(),
            children: BTreeMap::new(),
            parents: BTreeMap::new(),
            entries: BTreeMap::new(),
            active_key_by_node: BTreeMap::new(),
            next_task_id: 1,
            active_tasks: BTreeMap::new(),
            metrics: ProxyCacheMetrics::default(),
        })
    }

    pub fn policy(&self) -> &ProxyCachePolicy {
        &self.policy
    }

    pub fn metrics(&self) -> &ProxyCacheMetrics {
        &self.metrics
    }

    pub fn total_cached_bytes(&self) -> u64 {
        self.entries
            .values()
            .filter(|entry| entry.state != ProxyState::Evicted)
            .map(|entry| entry.byte_size)
            .sum()
    }

    pub fn live_entry_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.state != ProxyState::Evicted)
            .count()
    }

    pub fn get_node(&self, id: &SubprojectId) -> Option<&SubprojectNode> {
        self.nodes.get(id)
    }

    pub fn get_entry(&self, key: ProxyCacheKey) -> Option<&ProxyEntry> {
        self.entries.get(&key)
    }

    pub fn active_key_for(&self, id: &SubprojectId) -> Option<ProxyCacheKey> {
        self.active_key_by_node.get(id).copied()
    }

    pub fn register_subproject(&mut self, node: SubprojectNode) -> ProxyResult<()> {
        node.validate()?;
        if self.nodes.contains_key(&node.id) {
            return Err(ProxyCacheError::DuplicateSubproject(node.id.to_string()));
        }
        let id = node.id.clone();
        self.nodes.insert(id.clone(), node);
        self.children.entry(id.clone()).or_default();
        self.parents.entry(id).or_default();
        Ok(())
    }

    pub fn add_nesting_edge(&mut self, edge: NestingEdge) -> ProxyResult<()> {
        edge.validate()?;
        if !self.nodes.contains_key(&edge.parent_id) {
            return Err(ProxyCacheError::SubprojectNotFound(
                edge.parent_id.to_string(),
            ));
        }
        if !self.nodes.contains_key(&edge.child_id) {
            return Err(ProxyCacheError::SubprojectNotFound(
                edge.child_id.to_string(),
            ));
        }

        if let Some(cycle_path) = self.find_path(&edge.child_id, &edge.parent_id) {
            let mut chain = Vec::with_capacity(cycle_path.len() + 1);
            chain.push(edge.parent_id.to_string());
            for item in cycle_path {
                chain.push(item.to_string());
            }
            return Err(ProxyCacheError::CycleDetected(chain));
        }

        let parent_id = edge.parent_id.clone();
        let child_id = edge.child_id.clone();
        self.children
            .entry(parent_id.clone())
            .or_default()
            .push(edge);
        self.parents
            .entry(child_id)
            .or_default()
            .insert(parent_id.clone());

        let depths = self.compute_depths()?;
        for (node_id, depth) in depths {
            if depth > self.policy.max_nesting_depth {
                self.remove_last_edge(&parent_id);
                return Err(ProxyCacheError::NestingDepthExceeded {
                    subproject_id: node_id.to_string(),
                    depth,
                    limit: self.policy.max_nesting_depth,
                });
            }
        }

        self.propagate_invalidation(&parent_id, InvalidationReason::ChildProxyChanged);
        Ok(())
    }

    fn remove_last_edge(&mut self, parent_id: &SubprojectId) {
        if let Some(list) = self.children.get_mut(parent_id)
            && let Some(removed) = list.pop()
        {
            let still_linked = list.iter().any(|item| item.child_id == removed.child_id);
            if !still_linked && let Some(parent_set) = self.parents.get_mut(&removed.child_id) {
                parent_set.remove(parent_id);
            }
        }
    }

    pub fn remove_nesting_edge(
        &mut self,
        parent_id: &SubprojectId,
        child_id: &SubprojectId,
        instance_id: &str,
    ) -> ProxyResult<()> {
        let edges = self
            .children
            .get_mut(parent_id)
            .ok_or_else(|| ProxyCacheError::SubprojectNotFound(parent_id.to_string()))?;
        let pos = edges
            .iter()
            .position(|item| item.child_id == *child_id && item.instance_id == instance_id)
            .ok_or_else(|| {
                ProxyCacheError::EdgeNotFound(parent_id.to_string(), child_id.to_string())
            })?;
        edges.remove(pos);
        let still_linked = edges.iter().any(|item| item.child_id == *child_id);
        if !still_linked && let Some(parent_set) = self.parents.get_mut(child_id) {
            parent_set.remove(parent_id);
        }
        self.propagate_invalidation(parent_id, InvalidationReason::ChildProxyChanged);
        Ok(())
    }

    fn find_path(&self, start: &SubprojectId, target: &SubprojectId) -> Option<Vec<SubprojectId>> {
        let mut visited = BTreeSet::new();
        let mut stack: Vec<(SubprojectId, Vec<SubprojectId>)> =
            vec![(start.clone(), vec![start.clone()])];
        while let Some((current, path)) = stack.pop() {
            if current == *target {
                return Some(path);
            }
            if !visited.insert(current.clone()) {
                continue;
            }
            if let Some(edges) = self.children.get(&current) {
                for edge in edges {
                    if !visited.contains(&edge.child_id) {
                        let mut next_path = path.clone();
                        next_path.push(edge.child_id.clone());
                        stack.push((edge.child_id.clone(), next_path));
                    }
                }
            }
        }
        None
    }

    pub fn compute_depths(&self) -> ProxyResult<BTreeMap<SubprojectId, usize>> {
        let order = self.topological_order_bottom_up()?;
        let mut depths = BTreeMap::new();
        for id in order {
            let mut max_child = 0usize;
            let mut has_child = false;
            if let Some(edges) = self.children.get(&id) {
                for edge in edges {
                    has_child = true;
                    let child_depth = depths.get(&edge.child_id).copied().unwrap_or(0);
                    if child_depth > max_child {
                        max_child = child_depth;
                    }
                }
            }
            let depth = if has_child {
                max_child.saturating_add(1)
            } else {
                0
            };
            depths.insert(id, depth);
        }
        Ok(depths)
    }

    pub fn topological_order_bottom_up(&self) -> ProxyResult<Vec<SubprojectId>> {
        let mut state: BTreeMap<SubprojectId, u8> = BTreeMap::new();
        let mut order: Vec<SubprojectId> = Vec::with_capacity(self.nodes.len());
        let mut stack_path: Vec<SubprojectId> = Vec::new();
        let keys: Vec<SubprojectId> = self.nodes.keys().cloned().collect();
        for id in keys {
            if state.get(&id).copied().unwrap_or(0) == 0 {
                self.dfs_topo(&id, &mut state, &mut stack_path, &mut order)?;
            }
        }
        Ok(order)
    }

    fn dfs_topo(
        &self,
        id: &SubprojectId,
        state: &mut BTreeMap<SubprojectId, u8>,
        stack_path: &mut Vec<SubprojectId>,
        order: &mut Vec<SubprojectId>,
    ) -> ProxyResult<()> {
        state.insert(id.clone(), 1);
        stack_path.push(id.clone());
        if let Some(edges) = self.children.get(id) {
            for edge in edges {
                let child_state = state.get(&edge.child_id).copied().unwrap_or(0);
                if child_state == 1 {
                    let mut chain: Vec<String> = stack_path
                        .iter()
                        .skip_while(|item| *item != &edge.child_id)
                        .map(|item| item.to_string())
                        .collect();
                    chain.push(edge.child_id.to_string());
                    return Err(ProxyCacheError::CycleDetected(chain));
                }
                if child_state == 0 {
                    self.dfs_topo(&edge.child_id, state, stack_path, order)?;
                }
            }
        }
        stack_path.pop();
        state.insert(id.clone(), 2);
        order.push(id.clone());
        Ok(())
    }

    pub fn collect_descendants(
        &self,
        root_id: &SubprojectId,
    ) -> ProxyResult<BTreeSet<SubprojectId>> {
        if !self.nodes.contains_key(root_id) {
            return Err(ProxyCacheError::SubprojectNotFound(root_id.to_string()));
        }
        let mut result = BTreeSet::new();
        let mut stack = vec![root_id.clone()];
        while let Some(current) = stack.pop() {
            if !result.insert(current.clone()) {
                continue;
            }
            if let Some(edges) = self.children.get(&current) {
                for edge in edges {
                    if !result.contains(&edge.child_id) {
                        stack.push(edge.child_id.clone());
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn update_subproject_content(
        &mut self,
        id: &SubprojectId,
        new_digest: u64,
        new_body_frames: u64,
    ) -> ProxyResult<Vec<SubprojectId>> {
        if new_body_frames == 0 {
            return Err(ProxyCacheError::InvalidFrameRange {
                start: 0,
                length: 0,
            });
        }
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;
        let changed = node.content_digest != new_digest || node.body_frames != new_body_frames;
        if !changed {
            return Ok(Vec::new());
        }
        node.content_digest = new_digest;
        node.body_frames = new_body_frames;
        node.revision = node.revision.saturating_add(1);
        Ok(self.propagate_invalidation(id, InvalidationReason::SourceContentChanged))
    }

    pub fn update_subproject_format(
        &mut self,
        id: &SubprojectId,
        new_format: ProxyFormat,
    ) -> ProxyResult<Vec<SubprojectId>> {
        new_format.validate()?;
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;
        if node.format == new_format {
            return Ok(Vec::new());
        }
        node.format = new_format;
        node.revision = node.revision.saturating_add(1);
        Ok(self.propagate_invalidation(id, InvalidationReason::FormatChanged))
    }

    pub fn update_subproject_tail_policy(
        &mut self,
        id: &SubprojectId,
        new_policy: TailPolicy,
    ) -> ProxyResult<Vec<SubprojectId>> {
        new_policy.validate()?;
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;
        if node.tail_policy == new_policy {
            return Ok(Vec::new());
        }
        node.tail_policy = new_policy;
        node.revision = node.revision.saturating_add(1);
        Ok(self.propagate_invalidation(id, InvalidationReason::TailPolicyChanged))
    }

    pub fn update_subproject_tempo(
        &mut self,
        id: &SubprojectId,
        tempo_mbpm: u32,
        time_sig_num: u8,
        time_sig_den: u8,
    ) -> ProxyResult<Vec<SubprojectId>> {
        if !(20_000..=999_000).contains(&tempo_mbpm) {
            return Err(ProxyCacheError::InvalidParameter(
                "速度值必须在 20000 至 999000 mBPM 之间".to_string(),
            ));
        }
        if time_sig_num == 0 || !matches!(time_sig_den, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(ProxyCacheError::InvalidParameter(
                "拍号配置无效".to_string(),
            ));
        }
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;
        if node.tempo_mbpm == tempo_mbpm
            && node.time_sig_num == time_sig_num
            && node.time_sig_den == time_sig_den
        {
            return Ok(Vec::new());
        }
        node.tempo_mbpm = tempo_mbpm;
        node.time_sig_num = time_sig_num;
        node.time_sig_den = time_sig_den;
        node.revision = node.revision.saturating_add(1);
        Ok(self.propagate_invalidation(id, InvalidationReason::TempoChanged))
    }

    pub fn propagate_invalidation(
        &mut self,
        start_id: &SubprojectId,
        reason: InvalidationReason,
    ) -> Vec<SubprojectId> {
        let mut affected = Vec::new();
        let mut visited = BTreeSet::new();
        let mut queue = vec![(start_id.clone(), reason)];
        while let Some((current, current_reason)) = queue.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            if let Some(key) = self.active_key_by_node.get(&current).copied()
                && let Some(entry) = self.entries.get_mut(&key)
                && matches!(entry.state, ProxyState::Valid | ProxyState::Queued)
            {
                entry.state = ProxyState::Stale;
                entry.invalidation_reason = Some(current_reason);
                self.metrics.invalidations = self.metrics.invalidations.saturating_add(1);
            }
            affected.push(current.clone());
            if let Some(parent_set) = self.parents.get(&current) {
                for parent_id in parent_set {
                    if !visited.contains(parent_id) {
                        queue.push((parent_id.clone(), InvalidationReason::ChildProxyChanged));
                    }
                }
            }
        }
        affected
    }

    pub fn compute_cache_key(&self, id: &SubprojectId) -> ProxyResult<ProxyCacheKey> {
        let keys = self.compute_all_cache_keys()?;
        keys.get(id)
            .copied()
            .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))
    }

    pub fn compute_all_cache_keys(&self) -> ProxyResult<BTreeMap<SubprojectId, ProxyCacheKey>> {
        let order = self.topological_order_bottom_up()?;
        let mut computed: BTreeMap<SubprojectId, ProxyCacheKey> = BTreeMap::new();
        for id in order {
            let node = self
                .nodes
                .get(&id)
                .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;
            let mut hash: u64 = 0xcbf29ce484222325;
            if !self.policy.allow_deduplication {
                fnv1a_extend_str(&mut hash, node.id.as_str());
            }
            fnv1a_extend_u64(&mut hash, node.content_digest);
            fnv1a_extend_u64(&mut hash, node.body_frames);
            fnv1a_extend_u32(&mut hash, node.tempo_mbpm);
            fnv1a_extend_u8(&mut hash, node.time_sig_num);
            fnv1a_extend_u8(&mut hash, node.time_sig_den);
            node.format.extend_hash(&mut hash);
            node.tail_policy.extend_hash(&mut hash);

            if let Some(edges) = self.children.get(&id) {
                let mut sorted_edges: Vec<&NestingEdge> = edges.iter().collect();
                sorted_edges.sort_by(|a, b| {
                    a.start_frame
                        .cmp(&b.start_frame)
                        .then_with(|| a.child_id.cmp(&b.child_id))
                        .then_with(|| a.instance_id.cmp(&b.instance_id))
                });
                fnv1a_extend_u64(&mut hash, sorted_edges.len() as u64);
                for edge in sorted_edges {
                    edge.extend_hash(&mut hash);
                    let child_key = computed.get(&edge.child_id).copied().ok_or_else(|| {
                        ProxyCacheError::DependencyNotReady {
                            parent_id: id.to_string(),
                            child_id: edge.child_id.to_string(),
                        }
                    })?;
                    fnv1a_extend_u64(&mut hash, child_key.value());
                }
            } else {
                fnv1a_extend_u64(&mut hash, 0);
            }
            computed.insert(id, ProxyCacheKey::from_raw(hash));
        }
        Ok(computed)
    }

    pub fn plan_nested_render(
        &mut self,
        root_ids: &[SubprojectId],
        now_ms: u64,
    ) -> ProxyResult<NestedRenderPlan> {
        let mut target_set = BTreeSet::new();
        let mut roots = BTreeSet::new();
        for root_id in root_ids {
            let desc = self.collect_descendants(root_id)?;
            roots.insert(root_id.clone());
            for item in desc {
                target_set.insert(item);
            }
        }

        let order = self.topological_order_bottom_up()?;
        let depths = self.compute_depths()?;
        let keys = self.compute_all_cache_keys()?;

        let mut waves_map: BTreeMap<usize, Vec<RenderTask>> = BTreeMap::new();
        let mut cache_hits = Vec::new();
        let mut total_estimated_bytes = 0u64;

        for id in order {
            if !target_set.contains(&id) {
                continue;
            }
            let node = self
                .nodes
                .get(&id)
                .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;
            let depth = depths.get(&id).copied().unwrap_or(0);
            let cache_key = keys
                .get(&id)
                .copied()
                .ok_or_else(|| ProxyCacheError::SubprojectNotFound(id.to_string()))?;

            let existing_valid = if let Some(entry) = self.entries.get_mut(&cache_key) {
                if entry.is_expired(now_ms, self.policy.ttl_ms) {
                    entry.state = ProxyState::Stale;
                    entry.invalidation_reason = Some(InvalidationReason::TtlExpired);
                    self.metrics.invalidations = self.metrics.invalidations.saturating_add(1);
                    false
                } else if entry.state == ProxyState::Valid {
                    entry.last_access_ms = now_ms;
                    entry.access_count = entry.access_count.saturating_add(1);
                    let is_dedup = entry.subproject_id != id && self.policy.allow_deduplication;
                    entry.shared_owners.insert(id.clone());
                    self.metrics.cache_hits = self.metrics.cache_hits.saturating_add(1);
                    if is_dedup {
                        self.metrics.dedup_hits = self.metrics.dedup_hits.saturating_add(1);
                        self.metrics.bytes_saved_by_reuse = self
                            .metrics
                            .bytes_saved_by_reuse
                            .saturating_add(entry.byte_size);
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            };

            if existing_valid {
                self.active_key_by_node.insert(id.clone(), cache_key);
                cache_hits.push((id, cache_key));
                continue;
            }

            self.metrics.cache_misses = self.metrics.cache_misses.saturating_add(1);
            let child_keys: Vec<ProxyCacheKey> = self
                .children
                .get(&id)
                .map(|edges| {
                    let mut set = BTreeSet::new();
                    for edge in edges {
                        if let Some(child_key) = keys.get(&edge.child_id).copied() {
                            set.insert(child_key);
                        }
                    }
                    set.into_iter().collect()
                })
                .unwrap_or_default();

            let reason = self
                .entries
                .get(&cache_key)
                .and_then(|entry| entry.invalidation_reason)
                .or_else(|| {
                    self.active_key_by_node
                        .get(&id)
                        .and_then(|old_key| self.entries.get(old_key))
                        .and_then(|entry| entry.invalidation_reason)
                });

            let estimated_bytes = node.estimated_proxy_bytes();
            let task_id = self.next_task_id;
            self.next_task_id = self.next_task_id.saturating_add(1);

            let task = RenderTask {
                task_id,
                subproject_id: id.clone(),
                cache_key,
                wave_index: depth,
                nesting_depth: depth,
                estimated_bytes,
                child_keys,
                reason,
            };
            total_estimated_bytes = total_estimated_bytes.saturating_add(estimated_bytes);
            self.active_tasks.insert(task_id, task.clone());
            waves_map.entry(depth).or_default().push(task);

            let entry = self.entries.entry(cache_key).or_insert_with(|| ProxyEntry {
                key: cache_key,
                subproject_id: id.clone(),
                state: ProxyState::Missing,
                nesting_depth: depth,
                byte_size: 0,
                actual_frames: 0,
                payload_checksum: 0,
                created_at_ms: now_ms,
                last_access_ms: now_ms,
                access_count: 0,
                active_locks: 0,
                pinned: node.pinned,
                invalidation_reason: reason,
                shared_owners: BTreeSet::new(),
            });
            entry.shared_owners.insert(id.clone());
            entry.transition_to(ProxyState::Queued)?;
            self.active_key_by_node.insert(id, cache_key);
        }

        let waves = waves_map.into_values().collect();
        Ok(NestedRenderPlan {
            root_ids: roots,
            waves,
            cache_hits,
            total_estimated_bytes,
        })
    }

    pub fn begin_render_task(&mut self, task_id: u64, now_ms: u64) -> ProxyResult<()> {
        let task = self
            .active_tasks
            .get(&task_id)
            .cloned()
            .ok_or(ProxyCacheError::TaskNotFound(task_id))?;

        for child_key in &task.child_keys {
            let ready = self
                .entries
                .get(child_key)
                .map(|entry| entry.state == ProxyState::Valid)
                .unwrap_or(false);
            if !ready {
                return Err(ProxyCacheError::DependencyNotReady {
                    parent_id: task.subproject_id.to_string(),
                    child_id: child_key.hex_string(),
                });
            }
        }

        let entry = self
            .entries
            .get_mut(&task.cache_key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(task.cache_key.hex_string()))?;
        entry.last_access_ms = now_ms;
        entry.transition_to(ProxyState::Rendering)?;
        Ok(())
    }

    pub fn complete_render_task(
        &mut self,
        task_id: u64,
        actual_frames: u64,
        byte_size: u64,
        payload_checksum: u64,
        now_ms: u64,
    ) -> ProxyResult<ProxyCacheKey> {
        let task = self
            .active_tasks
            .remove(&task_id)
            .ok_or(ProxyCacheError::TaskNotFound(task_id))?;

        let existing_size = self
            .entries
            .get(&task.cache_key)
            .map(|entry| entry.byte_size)
            .unwrap_or(0);
        let delta_bytes = byte_size.saturating_sub(existing_size);
        let current_total = self.total_cached_bytes();
        if current_total.saturating_add(delta_bytes) > self.policy.max_cache_bytes {
            let target = self
                .policy
                .soft_watermark_bytes()
                .min(self.policy.max_cache_bytes.saturating_sub(delta_bytes));
            let _ = self.evict_to_bytes(target);
        }

        let available = self
            .policy
            .max_cache_bytes
            .saturating_sub(self.total_cached_bytes().saturating_sub(existing_size));
        if byte_size > available {
            if let Some(entry) = self.entries.get_mut(&task.cache_key) {
                entry.state = ProxyState::Stale;
            }
            self.metrics.render_failed = self.metrics.render_failed.saturating_add(1);
            return Err(ProxyCacheError::QuotaExceeded {
                required_bytes: byte_size,
                available_bytes: available,
            });
        }

        let entry = self
            .entries
            .get_mut(&task.cache_key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(task.cache_key.hex_string()))?;
        entry.transition_to(ProxyState::Valid)?;
        entry.actual_frames = actual_frames;
        entry.byte_size = byte_size;
        entry.payload_checksum = payload_checksum;
        entry.created_at_ms = now_ms;
        entry.last_access_ms = now_ms;
        entry.access_count = entry.access_count.saturating_add(1);
        entry.invalidation_reason = None;
        self.metrics.render_completed = self.metrics.render_completed.saturating_add(1);
        Ok(task.cache_key)
    }

    pub fn fail_render_task(&mut self, task_id: u64, corrupted: bool) -> ProxyResult<()> {
        let task = self
            .active_tasks
            .remove(&task_id)
            .ok_or(ProxyCacheError::TaskNotFound(task_id))?;
        let entry = self
            .entries
            .get_mut(&task.cache_key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(task.cache_key.hex_string()))?;
        if corrupted {
            entry.state = ProxyState::Corrupted;
            entry.invalidation_reason = Some(InvalidationReason::ChecksumFailure);
        } else {
            entry.state = ProxyState::Stale;
            entry.invalidation_reason = Some(InvalidationReason::ManualInvalidate);
        }
        self.metrics.render_failed = self.metrics.render_failed.saturating_add(1);
        Ok(())
    }

    pub fn verify_proxy_checksum(
        &mut self,
        key: ProxyCacheKey,
        actual_checksum: u64,
    ) -> ProxyResult<()> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(key.hex_string()))?;
        if entry.payload_checksum != actual_checksum {
            let expected = entry.payload_checksum;
            entry.state = ProxyState::Corrupted;
            entry.invalidation_reason = Some(InvalidationReason::ChecksumFailure);
            self.metrics.invalidations = self.metrics.invalidations.saturating_add(1);
            return Err(ProxyCacheError::ChecksumMismatch {
                key: key.hex_string(),
                expected,
                actual: actual_checksum,
            });
        }
        Ok(())
    }

    pub fn lock_proxy(&mut self, key: ProxyCacheKey) -> ProxyResult<()> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(key.hex_string()))?;
        entry.active_locks = entry.active_locks.saturating_add(1);
        Ok(())
    }

    pub fn unlock_proxy(&mut self, key: ProxyCacheKey) -> ProxyResult<()> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(key.hex_string()))?;
        entry.active_locks = entry.active_locks.saturating_sub(1);
        Ok(())
    }

    pub fn set_proxy_pinned(&mut self, key: ProxyCacheKey, pinned: bool) -> ProxyResult<()> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(key.hex_string()))?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn manual_evict(&mut self, key: ProxyCacheKey) -> ProxyResult<u64> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or_else(|| ProxyCacheError::ProxyNotFound(key.hex_string()))?;
        if entry.is_protected() {
            return Err(ProxyCacheError::ProxyLockedOrPinned(key.hex_string()));
        }
        if !entry.state.is_evictable() {
            return Err(ProxyCacheError::InvalidStateTransition {
                key: key.hex_string(),
                from: entry.state.label_zh().to_string(),
                to: ProxyState::Evicted.label_zh().to_string(),
            });
        }
        let freed = entry.byte_size;
        entry.byte_size = 0;
        entry.actual_frames = 0;
        entry.state = ProxyState::Evicted;
        self.metrics.evictions = self.metrics.evictions.saturating_add(1);
        self.metrics.evicted_bytes = self.metrics.evicted_bytes.saturating_add(freed);
        Ok(freed)
    }

    pub fn evict_to_bytes(&mut self, target_bytes: u64) -> Vec<ProxyCacheKey> {
        let mut current = self.total_cached_bytes();
        if current <= target_bytes {
            return Vec::new();
        }
        let mut candidates: Vec<(ProxyCacheKey, ProxyState, u64, u64, u64, usize)> = self
            .entries
            .values()
            .filter(|entry| {
                !entry.is_protected() && entry.state.is_evictable() && entry.byte_size > 0
            })
            .map(|entry| {
                (
                    entry.key,
                    entry.state,
                    entry.last_access_ms,
                    entry.created_at_ms,
                    entry.byte_size,
                    entry.nesting_depth,
                )
            })
            .collect();

        match self.policy.eviction_policy {
            EvictionPolicy::Lru => {
                candidates.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
            }
            EvictionPolicy::OldestFirst => {
                candidates.sort_by(|a, b| a.3.cmp(&b.3).then_with(|| a.0.cmp(&b.0)));
            }
            EvictionPolicy::LargestFirst => {
                candidates.sort_by(|a, b| b.4.cmp(&a.4).then_with(|| a.0.cmp(&b.0)));
            }
            EvictionPolicy::StaleThenLru => {
                candidates.sort_by(|a, b| {
                    let rank_a = if a.1 == ProxyState::Corrupted {
                        0u8
                    } else if a.1 == ProxyState::Stale {
                        1u8
                    } else {
                        2u8
                    };
                    let rank_b = if b.1 == ProxyState::Corrupted {
                        0u8
                    } else if b.1 == ProxyState::Stale {
                        1u8
                    } else {
                        2u8
                    };
                    rank_a
                        .cmp(&rank_b)
                        .then_with(|| a.2.cmp(&b.2))
                        .then_with(|| a.0.cmp(&b.0))
                });
            }
            EvictionPolicy::ShallowestFirst => {
                candidates.sort_by(|a, b| {
                    a.5.cmp(&b.5)
                        .then_with(|| a.2.cmp(&b.2))
                        .then_with(|| a.0.cmp(&b.0))
                });
            }
        }

        let mut evicted = Vec::new();
        for (key, _, _, _, size, _) in candidates {
            if current <= target_bytes {
                break;
            }
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.byte_size = 0;
                entry.actual_frames = 0;
                entry.state = ProxyState::Evicted;
                current = current.saturating_sub(size);
                self.metrics.evictions = self.metrics.evictions.saturating_add(1);
                self.metrics.evicted_bytes = self.metrics.evicted_bytes.saturating_add(size);
                evicted.push(key);
            }
        }
        evicted
    }

    pub fn audit_invariants(&self) -> AuditReport {
        let mut issues = Vec::new();
        let mut edge_count = 0usize;
        for (parent, edges) in &self.children {
            edge_count = edge_count.saturating_add(edges.len());
            if !self.nodes.contains_key(parent) {
                issues.push(format!("发现孤立父节点边集合：{}", parent));
            }
            for edge in edges {
                if !self.nodes.contains_key(&edge.child_id) {
                    issues.push(format!(
                        "边 {} -> {} 指向不存在的子项目",
                        parent, edge.child_id
                    ));
                }
            }
        }

        let mut max_depth_observed = 0usize;
        match self.compute_depths() {
            Ok(depths) => {
                for (id, depth) in depths {
                    if depth > max_depth_observed {
                        max_depth_observed = depth;
                    }
                    if depth > self.policy.max_nesting_depth {
                        issues.push(format!(
                            "子项目 {} 深度 {} 超过上限 {}",
                            id, depth, self.policy.max_nesting_depth
                        ));
                    }
                }
            }
            Err(err) => issues.push(format!("拓扑校验失败：{}", err)),
        }

        let total_tracked_bytes = self.total_cached_bytes();
        if total_tracked_bytes > self.policy.max_cache_bytes {
            issues.push(format!(
                "当前缓存总量 {} 字节超过配额 {} 字节",
                total_tracked_bytes, self.policy.max_cache_bytes
            ));
        }

        for entry in self.entries.values() {
            if entry.state == ProxyState::Evicted && entry.byte_size != 0 {
                issues.push(format!(
                    "已淘汰条目 {} 仍记录 {} 字节",
                    entry.key.hex_string(),
                    entry.byte_size
                ));
            }
        }

        AuditReport {
            healthy: issues.is_empty(),
            node_count: self.nodes.len(),
            edge_count,
            entry_count: self.entries.len(),
            total_tracked_bytes,
            max_depth_observed,
            issues,
        }
    }

    pub fn export_snapshot(&self) -> CacheSnapshot {
        let mut hash: u64 = 0xcbf29ce484222325;
        let schema_version = 1u32;
        fnv1a_extend_u32(&mut hash, schema_version);
        let node_count = self.nodes.len();
        let edge_count: usize = self.children.values().map(|list| list.len()).sum();
        let entry_count = self.entries.len();
        let total_bytes = self.total_cached_bytes();

        for (id, node) in &self.nodes {
            fnv1a_extend_str(&mut hash, id.as_str());
            fnv1a_extend_u64(&mut hash, node.revision);
            fnv1a_extend_u64(&mut hash, node.content_digest);
        }
        for (key, entry) in &self.entries {
            fnv1a_extend_u64(&mut hash, key.value());
            fnv1a_extend_u64(&mut hash, entry.byte_size);
            fnv1a_extend_u64(&mut hash, entry.payload_checksum);
            fnv1a_extend_str(&mut hash, entry.state.label_zh());
        }

        CacheSnapshot {
            schema_version,
            node_count,
            edge_count,
            entry_count,
            total_bytes,
            checksum: hash,
        }
    }

    pub fn verify_snapshot(&self, snapshot: &CacheSnapshot) -> ProxyResult<()> {
        let current = self.export_snapshot();
        if snapshot.schema_version != current.schema_version {
            return Err(ProxyCacheError::SnapshotCorrupted(format!(
                "快照版本不匹配：预期 {}，实际 {}",
                current.schema_version, snapshot.schema_version
            )));
        }
        if snapshot.checksum != current.checksum {
            return Err(ProxyCacheError::SnapshotCorrupted(format!(
                "快照校验和不匹配：预期 {:#018x}，实际 {:#018x}",
                current.checksum, snapshot.checksum
            )));
        }
        Ok(())
    }

    pub fn render_summary_zh(&self) -> String {
        let audit = self.audit_invariants();
        let status = if audit.healthy {
            "健康"
        } else {
            "存在异常"
        };
        format!(
            "子项目代理缓存状态：{} | 节点数：{} | 引用边：{} | 缓存条目：{} | 占用字节：{} / {} | 命中率：{} bps | 最大深度：{}",
            status,
            audit.node_count,
            audit.edge_count,
            audit.entry_count,
            audit.total_tracked_bytes,
            self.policy.max_cache_bytes,
            self.metrics.hit_rate_bps(),
            audit.max_depth_observed
        )
    }
}

#[cfg(test)]
mod tests;
