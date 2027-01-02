use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

fn fnv1a_init() -> u64 {
    14_695_981_039_346_656_037
}

fn fnv1a_prime() -> u64 {
    1_099_511_628_211
}

fn fnv1a_update_bytes(hash: u64, bytes: &[u8]) -> u64 {
    let mut h = hash;
    let prime = fnv1a_prime();
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(prime);
    }
    h
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_usize(hash: u64, value: usize) -> u64 {
    fnv1a_update_u64(hash, value as u64)
}

fn fnv1a_update_str(hash: u64, value: &str) -> u64 {
    let h = fnv1a_update_u64(hash, value.len() as u64);
    fnv1a_update_bytes(h, value.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u64);

impl fmt::Display for EntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckpointId(pub u64);

impl fmt::Display for CheckpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EditDomain {
    AudioClip,
    MidiNote,
    AutomationLane,
    MixerParam,
    PluginState,
    TrackLayout,
    ProjectMeta,
    MarkerTempo,
    RoutingGraph,
    Custom,
}

impl EditDomain {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::AudioClip => "audio_clip",
            Self::MidiNote => "midi_note",
            Self::AutomationLane => "automation_lane",
            Self::MixerParam => "mixer_param",
            Self::PluginState => "plugin_state",
            Self::TrackLayout => "track_layout",
            Self::ProjectMeta => "project_meta",
            Self::MarkerTempo => "marker_tempo",
            Self::RoutingGraph => "routing_graph",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "audio_clip" => Some(Self::AudioClip),
            "midi_note" => Some(Self::MidiNote),
            "automation_lane" => Some(Self::AutomationLane),
            "mixer_param" => Some(Self::MixerParam),
            "plugin_state" => Some(Self::PluginState),
            "track_layout" => Some(Self::TrackLayout),
            "project_meta" => Some(Self::ProjectMeta),
            "marker_tempo" => Some(Self::MarkerTempo),
            "routing_graph" => Some(Self::RoutingGraph),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioClip => "音频片段",
            Self::MidiNote => "MIDI 音符",
            Self::AutomationLane => "自动化曲线",
            Self::MixerParam => "混音器参数",
            Self::PluginState => "插件状态",
            Self::TrackLayout => "轨道布局",
            Self::ProjectMeta => "工程元数据",
            Self::MarkerTempo => "标记与速度",
            Self::RoutingGraph => "路由图谱",
            Self::Custom => "自定义域",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OperationKind {
    Insert,
    Delete,
    Move,
    Resize,
    GainAdjust,
    PanAdjust,
    ParamSweep,
    PluginChunk,
    BatchMacro,
    StateSnapshot,
}

impl OperationKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Delete => "delete",
            Self::Move => "move",
            Self::Resize => "resize",
            Self::GainAdjust => "gain_adjust",
            Self::PanAdjust => "pan_adjust",
            Self::ParamSweep => "param_sweep",
            Self::PluginChunk => "plugin_chunk",
            Self::BatchMacro => "batch_macro",
            Self::StateSnapshot => "state_snapshot",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "insert" => Some(Self::Insert),
            "delete" => Some(Self::Delete),
            "move" => Some(Self::Move),
            "resize" => Some(Self::Resize),
            "gain_adjust" => Some(Self::GainAdjust),
            "pan_adjust" => Some(Self::PanAdjust),
            "param_sweep" => Some(Self::ParamSweep),
            "plugin_chunk" => Some(Self::PluginChunk),
            "batch_macro" => Some(Self::BatchMacro),
            "state_snapshot" => Some(Self::StateSnapshot),
            _ => None,
        }
    }

    pub fn is_micro_coalesce_candidate(self) -> bool {
        matches!(
            self,
            Self::Move | Self::Resize | Self::GainAdjust | Self::PanAdjust | Self::ParamSweep
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StorageKind {
    FullSnapshot,
    IncrementalDelta,
    CoalescedDelta,
    SegmentedArchive,
}

impl StorageKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::FullSnapshot => "full_snapshot",
            Self::IncrementalDelta => "incremental_delta",
            Self::CoalescedDelta => "coalesced_delta",
            Self::SegmentedArchive => "segmented_archive",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "full_snapshot" => Some(Self::FullSnapshot),
            "incremental_delta" => Some(Self::IncrementalDelta),
            "coalesced_delta" => Some(Self::CoalescedDelta),
            "segmented_archive" => Some(Self::SegmentedArchive),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorKind {
    ManualSave,
    AutoSave,
    ExportMilestone,
    SessionOpen,
    RecoveryPoint,
    UserPin,
}

impl AnchorKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::ManualSave => "manual_save",
            Self::AutoSave => "auto_save",
            Self::ExportMilestone => "export_milestone",
            Self::SessionOpen => "session_open",
            Self::RecoveryPoint => "recovery_point",
            Self::UserPin => "user_pin",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "manual_save" => Some(Self::ManualSave),
            "auto_save" => Some(Self::AutoSave),
            "export_milestone" => Some(Self::ExportMilestone),
            "session_open" => Some(Self::SessionOpen),
            "recovery_point" => Some(Self::RecoveryPoint),
            "user_pin" => Some(Self::UserPin),
            _ => None,
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::ManualSave => 5,
            Self::ExportMilestone => 4,
            Self::UserPin => 3,
            Self::RecoveryPoint => 2,
            Self::SessionOpen => 1,
            Self::AutoSave => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatermarkState {
    Normal,
    SoftExceeded,
    HardExceeded,
    CriticalEmergency,
}

impl WatermarkState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常水位",
            Self::SoftExceeded => "超过软水位",
            Self::HardExceeded => "超过硬水位",
            Self::CriticalEmergency => "紧急临界水位",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompactionPhase {
    Idle,
    Coalescing,
    Checkpointing,
    SegmentCompacting,
    Trimming,
    EmergencyPurge,
}

impl CompactionPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Coalescing => "微操作合并",
            Self::Checkpointing => "检查点锚定",
            Self::SegmentCompacting => "旧段压缩",
            Self::Trimming => "水位裁剪",
            Self::EmergencyPurge => "紧急清理",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompactionError {
    InvalidConfig {
        detail: String,
    },
    DuplicateEntryId {
        id: u64,
    },
    EntryNotFound {
        id: u64,
    },
    CheckpointNotFound {
        id: u64,
    },
    InvalidTimestamp {
        entry_id: u64,
        previous_ms: u64,
        current_ms: u64,
    },
    InvalidPayloadBytes {
        entry_id: u64,
        bytes: u64,
    },
    AnchorLimitExceeded {
        limit: usize,
    },
    CannotEvictPinnedAnchor {
        entry_id: u64,
    },
    CodecError {
        detail: String,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    HardBudgetExceeded {
        current_bytes: u64,
        hard_limit_bytes: u64,
    },
}

impl fmt::Display for CompactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => {
                write!(f, "撤销历史压缩预算配置无效：{}", detail)
            }
            Self::DuplicateEntryId { id } => {
                write!(f, "撤销历史条目编号重复：{}", id)
            }
            Self::EntryNotFound { id } => {
                write!(f, "未找到指定的撤销历史条目：{}", id)
            }
            Self::CheckpointNotFound { id } => {
                write!(f, "未找到指定的检查点锚点：{}", id)
            }
            Self::InvalidTimestamp {
                entry_id,
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "条目 {} 时间戳回退：前序 {} 毫秒，当前 {} 毫秒",
                    entry_id, previous_ms, current_ms
                )
            }
            Self::InvalidPayloadBytes { entry_id, bytes } => {
                write!(f, "条目 {} 载荷字节数非法：{}", entry_id, bytes)
            }
            Self::AnchorLimitExceeded { limit } => {
                write!(f, "已超过检查点锚点数量上限：{}", limit)
            }
            Self::CannotEvictPinnedAnchor { entry_id } => {
                write!(f, "无法驱逐已固定的检查点锚点条目：{}", entry_id)
            }
            Self::CodecError { detail } => {
                write!(f, "撤销历史压缩清单编解码失败：{}", detail)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "撤销历史清单校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::HardBudgetExceeded {
                current_bytes,
                hard_limit_bytes,
            } => {
                write!(
                    f,
                    "撤销历史内存仍超过硬预算：当前 {} 字节，硬上限 {} 字节",
                    current_bytes, hard_limit_bytes
                )
            }
        }
    }
}

impl Error for CompactionError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionBudgetPolicy {
    pub coalesce_window_ms: u64,
    pub coalesce_max_span_ms: u64,
    pub coalesce_max_ops: usize,
    pub coalesce_same_target_only: bool,
    pub coalesce_domains: BTreeSet<EditDomain>,
    pub max_deltas_between_checkpoints: usize,
    pub max_pinned_anchors: usize,
    pub protect_manual_saves: bool,
    pub protect_export_milestones: bool,
    pub protect_recent_entries: usize,
    pub soft_budget_bytes: u64,
    pub hard_budget_bytes: u64,
    pub critical_budget_bytes: u64,
    pub target_after_trim_ratio_bps: u16,
    pub max_entry_count: usize,
    pub segment_size: usize,
    pub min_segments_before_compact: usize,
    pub delta_chain_collapse_threshold: usize,
    pub compaction_savings_ratio_bps: u16,
    pub allow_evict_oldest_unpinned_first: bool,
}

impl CompactionBudgetPolicy {
    fn default_coalesce_domains() -> BTreeSet<EditDomain> {
        let mut set = BTreeSet::new();
        set.insert(EditDomain::AudioClip);
        set.insert(EditDomain::MidiNote);
        set.insert(EditDomain::AutomationLane);
        set.insert(EditDomain::MixerParam);
        set.insert(EditDomain::MarkerTempo);
        set
    }

    pub fn studio_default() -> Self {
        Self {
            coalesce_window_ms: 350,
            coalesce_max_span_ms: 1_500,
            coalesce_max_ops: 64,
            coalesce_same_target_only: true,
            coalesce_domains: Self::default_coalesce_domains(),
            max_deltas_between_checkpoints: 32,
            max_pinned_anchors: 16,
            protect_manual_saves: true,
            protect_export_milestones: true,
            protect_recent_entries: 8,
            soft_budget_bytes: 64 * 1024 * 1024,
            hard_budget_bytes: 128 * 1024 * 1024,
            critical_budget_bytes: 192 * 1024 * 1024,
            target_after_trim_ratio_bps: 7_500,
            max_entry_count: 4_096,
            segment_size: 16,
            min_segments_before_compact: 2,
            delta_chain_collapse_threshold: 10,
            compaction_savings_ratio_bps: 7_000,
            allow_evict_oldest_unpinned_first: true,
        }
    }

    pub fn low_memory_mobile() -> Self {
        Self {
            coalesce_window_ms: 500,
            coalesce_max_span_ms: 2_500,
            coalesce_max_ops: 96,
            coalesce_same_target_only: true,
            coalesce_domains: Self::default_coalesce_domains(),
            max_deltas_between_checkpoints: 16,
            max_pinned_anchors: 6,
            protect_manual_saves: true,
            protect_export_milestones: false,
            protect_recent_entries: 4,
            soft_budget_bytes: 12 * 1024 * 1024,
            hard_budget_bytes: 24 * 1024 * 1024,
            critical_budget_bytes: 36 * 1024 * 1024,
            target_after_trim_ratio_bps: 6_500,
            max_entry_count: 1_024,
            segment_size: 8,
            min_segments_before_compact: 2,
            delta_chain_collapse_threshold: 6,
            compaction_savings_ratio_bps: 6_000,
            allow_evict_oldest_unpinned_first: true,
        }
    }

    pub fn large_orchestral() -> Self {
        Self {
            coalesce_window_ms: 250,
            coalesce_max_span_ms: 1_200,
            coalesce_max_ops: 48,
            coalesce_same_target_only: true,
            coalesce_domains: Self::default_coalesce_domains(),
            max_deltas_between_checkpoints: 48,
            max_pinned_anchors: 32,
            protect_manual_saves: true,
            protect_export_milestones: true,
            protect_recent_entries: 16,
            soft_budget_bytes: 256 * 1024 * 1024,
            hard_budget_bytes: 512 * 1024 * 1024,
            critical_budget_bytes: 768 * 1024 * 1024,
            target_after_trim_ratio_bps: 8_000,
            max_entry_count: 8_192,
            segment_size: 32,
            min_segments_before_compact: 2,
            delta_chain_collapse_threshold: 16,
            compaction_savings_ratio_bps: 7_200,
            allow_evict_oldest_unpinned_first: true,
        }
    }

    pub fn strict_audit() -> Self {
        Self {
            coalesce_window_ms: 0,
            coalesce_max_span_ms: 0,
            coalesce_max_ops: 1,
            coalesce_same_target_only: true,
            coalesce_domains: BTreeSet::new(),
            max_deltas_between_checkpoints: 16,
            max_pinned_anchors: 64,
            protect_manual_saves: true,
            protect_export_milestones: true,
            protect_recent_entries: 12,
            soft_budget_bytes: 128 * 1024 * 1024,
            hard_budget_bytes: 256 * 1024 * 1024,
            critical_budget_bytes: 384 * 1024 * 1024,
            target_after_trim_ratio_bps: 8_500,
            max_entry_count: 10_000,
            segment_size: 16,
            min_segments_before_compact: 2,
            delta_chain_collapse_threshold: 12,
            compaction_savings_ratio_bps: 8_000,
            allow_evict_oldest_unpinned_first: false,
        }
    }

    pub fn validate(&self) -> Result<(), CompactionError> {
        if self.coalesce_max_ops == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("合并窗口最大操作数必须大于 0"),
            });
        }
        if self.coalesce_max_span_ms < self.coalesce_window_ms {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("合并最大跨度不得小于合并间隔窗口"),
            });
        }
        if self.max_deltas_between_checkpoints == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("检查点之间最大增量步数必须大于 0"),
            });
        }
        if self.max_pinned_anchors == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("固定检查点上限必须大于 0"),
            });
        }
        if self.soft_budget_bytes == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("软水位字节预算必须大于 0"),
            });
        }
        if self.hard_budget_bytes < self.soft_budget_bytes {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("硬水位字节预算不得小于软水位"),
            });
        }
        if self.critical_budget_bytes < self.hard_budget_bytes {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("紧急临界字节预算不得小于硬水位"),
            });
        }
        if self.target_after_trim_ratio_bps == 0 || self.target_after_trim_ratio_bps > 10_000 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("裁剪目标比例基点必须在 1..=10000 范围内"),
            });
        }
        if self.max_entry_count == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("历史条目最大数量必须大于 0"),
            });
        }
        if self.segment_size == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("分段压缩每段条目数必须大于 0"),
            });
        }
        if self.min_segments_before_compact == 0 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("触发压缩最小段数必须大于 0"),
            });
        }
        if self.compaction_savings_ratio_bps == 0 || self.compaction_savings_ratio_bps > 10_000 {
            return Err(CompactionError::InvalidConfig {
                detail: String::from("分段压缩保留比例基点必须在 1..=10000 范围内"),
            });
        }
        Ok(())
    }

    pub fn trim_target_bytes(&self) -> u64 {
        let scaled = u128::from(self.soft_budget_bytes)
            .saturating_mul(u128::from(self.target_after_trim_ratio_bps));
        let target = (scaled / 10_000) as u64;
        target.max(1)
    }

    pub fn classify_watermark(&self, total_bytes: u64) -> WatermarkState {
        if total_bytes >= self.critical_budget_bytes {
            WatermarkState::CriticalEmergency
        } else if total_bytes >= self.hard_budget_bytes {
            WatermarkState::HardExceeded
        } else if total_bytes >= self.soft_budget_bytes {
            WatermarkState::SoftExceeded
        } else {
            WatermarkState::Normal
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointAnchor {
    pub checkpoint_id: CheckpointId,
    pub kind: AnchorKind,
    pub label: String,
    pub pinned: bool,
    pub created_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: EntryId,
    pub group_id: Option<GroupId>,
    pub timestamp_ms: u64,
    pub last_updated_ms: u64,
    pub domain: EditDomain,
    pub operation: OperationKind,
    pub target_key: String,
    pub storage: StorageKind,
    pub payload_bytes: u64,
    pub original_bytes: u64,
    pub merged_op_count: u64,
    pub delta_depth: usize,
    pub base_checkpoint: Option<CheckpointId>,
    pub anchor: Option<CheckpointAnchor>,
    pub content_hash: u64,
}

impl HistoryEntry {
    pub fn is_protected_anchor(&self, policy: &CompactionBudgetPolicy) -> bool {
        let Some(anchor) = &self.anchor else {
            return false;
        };
        if anchor.pinned {
            return true;
        }
        match anchor.kind {
            AnchorKind::ManualSave => policy.protect_manual_saves,
            AnchorKind::ExportMilestone => policy.protect_export_milestones,
            AnchorKind::AutoSave
            | AnchorKind::SessionOpen
            | AnchorKind::RecoveryPoint
            | AnchorKind::UserPin => false,
        }
    }

    pub fn compression_saved_bytes(&self) -> u64 {
        self.original_bytes.saturating_sub(self.payload_bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistorySegment {
    pub segment_id: u64,
    pub first_entry_id: EntryId,
    pub last_entry_id: EntryId,
    pub entry_count: usize,
    pub total_bytes: u64,
    pub original_bytes: u64,
    pub has_pinned_anchor: bool,
    pub is_compacted: bool,
    pub base_checkpoint_id: Option<CheckpointId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditRecordRequest {
    pub id: EntryId,
    pub group_id: Option<GroupId>,
    pub timestamp_ms: u64,
    pub domain: EditDomain,
    pub operation: OperationKind,
    pub target_key: String,
    pub payload_bytes: u64,
    pub content_hash: u64,
    pub force_full_snapshot: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordOutcome {
    pub active_entry_id: EntryId,
    pub coalesced: bool,
    pub auto_checkpoint_created: Option<CheckpointId>,
    pub redo_dropped_count: usize,
    pub watermark_after: WatermarkState,
    pub pass_report: CompactionPassReport,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompactionPassReport {
    pub phase: Option<CompactionPhase>,
    pub coalesced_ops: usize,
    pub segments_compacted: usize,
    pub entries_evicted: usize,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub bytes_reclaimed: u64,
    pub watermark_before: Option<WatermarkState>,
    pub watermark_after: Option<WatermarkState>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompactionStats {
    pub total_recorded_ops: u64,
    pub total_coalesced_ops: u64,
    pub total_auto_checkpoints: u64,
    pub total_manual_checkpoints: u64,
    pub total_segments_compacted: u64,
    pub total_entries_evicted: u64,
    pub total_bytes_reclaimed: u64,
    pub total_redo_dropped: u64,
    pub peak_memory_bytes: u64,
    pub hard_watermark_hits: u64,
    pub critical_watermark_hits: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionAction {
    pub phase: CompactionPhase,
    pub watermark: WatermarkState,
    pub affected_entries: usize,
    pub bytes_reclaimed: u64,
    pub detail_zh: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InvariantAuditReport {
    pub ok: bool,
    pub violations: Vec<String>,
    pub entry_count: usize,
    pub checkpoint_count: usize,
    pub segment_count: usize,
    pub total_bytes: u64,
    pub watermark: Option<WatermarkState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestSnapshot {
    pub policy: CompactionBudgetPolicy,
    pub entries: Vec<HistoryEntry>,
    pub cursor_index: Option<usize>,
    pub next_checkpoint_id: u64,
    pub checksum: u64,
}

#[derive(Clone, Debug)]
pub struct UndoCompactionEngine {
    policy: CompactionBudgetPolicy,
    entries: Vec<HistoryEntry>,
    index_by_id: BTreeMap<u64, usize>,
    checkpoints: BTreeMap<u64, EntryId>,
    segments: Vec<HistorySegment>,
    cursor_index: Option<usize>,
    next_checkpoint_id: u64,
    stats: CompactionStats,
    audit_log: Vec<CompactionAction>,
    max_audit_entries: usize,
}

impl UndoCompactionEngine {
    pub fn new(policy: CompactionBudgetPolicy) -> Result<Self, CompactionError> {
        policy.validate()?;
        Ok(Self {
            policy,
            entries: Vec::new(),
            index_by_id: BTreeMap::new(),
            checkpoints: BTreeMap::new(),
            segments: Vec::new(),
            cursor_index: None,
            next_checkpoint_id: 1,
            stats: CompactionStats::default(),
            audit_log: Vec::new(),
            max_audit_entries: 128,
        })
    }

    pub fn policy(&self) -> &CompactionBudgetPolicy {
        &self.policy
    }

    pub fn update_policy(&mut self, policy: CompactionBudgetPolicy) -> Result<(), CompactionError> {
        policy.validate()?;
        self.policy = policy;
        self.rebuild_segments();
        Ok(())
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn segments(&self) -> &[HistorySegment] {
        &self.segments
    }

    pub fn stats(&self) -> &CompactionStats {
        &self.stats
    }

    pub fn audit_log(&self) -> &[CompactionAction] {
        &self.audit_log
    }

    pub fn cursor_index(&self) -> Option<usize> {
        self.cursor_index
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries
            .iter()
            .fold(0u64, |acc, entry| acc.saturating_add(entry.payload_bytes))
    }

    pub fn original_total_bytes(&self) -> u64 {
        self.entries
            .iter()
            .fold(0u64, |acc, entry| acc.saturating_add(entry.original_bytes))
    }

    pub fn watermark_state(&self) -> WatermarkState {
        self.policy.classify_watermark(self.total_bytes())
    }

    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.len()
    }

    pub fn entry_by_id(&self, id: EntryId) -> Option<&HistoryEntry> {
        self.index_by_id
            .get(&id.0)
            .and_then(|idx| self.entries.get(*idx))
    }

    fn push_audit(
        &mut self,
        phase: CompactionPhase,
        watermark: WatermarkState,
        affected_entries: usize,
        bytes_reclaimed: u64,
        detail_zh: String,
    ) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(CompactionAction {
            phase,
            watermark,
            affected_entries,
            bytes_reclaimed,
            detail_zh,
        });
    }

    fn rebuild_indices(&mut self) {
        self.index_by_id.clear();
        self.checkpoints.clear();
        for (idx, entry) in self.entries.iter().enumerate() {
            self.index_by_id.insert(entry.id.0, idx);
            if let Some(anchor) = &entry.anchor {
                self.checkpoints.insert(anchor.checkpoint_id.0, entry.id);
            }
        }
    }

    fn can_coalesce_tail(&self, req: &EditRecordRequest) -> bool {
        if self.policy.coalesce_window_ms == 0 || self.policy.coalesce_max_ops <= 1 {
            return false;
        }
        if !self.policy.coalesce_domains.contains(&req.domain) {
            return false;
        }
        if !req.operation.is_micro_coalesce_candidate() || req.force_full_snapshot {
            return false;
        }
        let Some(cursor) = self.cursor_index else {
            return false;
        };
        if cursor + 1 != self.entries.len() {
            return false;
        }
        let Some(tail) = self.entries.last() else {
            return false;
        };
        if tail.anchor.is_some() {
            return false;
        }
        if tail.storage == StorageKind::FullSnapshot
            || tail.storage == StorageKind::SegmentedArchive
        {
            return false;
        }
        if tail.domain != req.domain || tail.operation != req.operation {
            return false;
        }
        if self.policy.coalesce_same_target_only && tail.target_key != req.target_key {
            return false;
        }
        if tail.merged_op_count as usize >= self.policy.coalesce_max_ops {
            return false;
        }
        let gap_ms = req.timestamp_ms.saturating_sub(tail.last_updated_ms);
        if gap_ms > self.policy.coalesce_window_ms {
            return false;
        }
        let span_ms = req.timestamp_ms.saturating_sub(tail.timestamp_ms);
        if span_ms > self.policy.coalesce_max_span_ms {
            return false;
        }
        true
    }

    pub fn record_edit(
        &mut self,
        req: EditRecordRequest,
    ) -> Result<RecordOutcome, CompactionError> {
        if req.payload_bytes == 0 {
            return Err(CompactionError::InvalidPayloadBytes {
                entry_id: req.id.0,
                bytes: req.payload_bytes,
            });
        }
        if self.index_by_id.contains_key(&req.id.0) {
            return Err(CompactionError::DuplicateEntryId { id: req.id.0 });
        }
        if let Some(tail) = self.entries.last() {
            let valid_tail_ts = match self.cursor_index {
                Some(cursor) => self
                    .entries
                    .get(cursor)
                    .map(|e| e.last_updated_ms)
                    .unwrap_or(tail.last_updated_ms),
                None => tail.last_updated_ms,
            };
            if req.timestamp_ms < valid_tail_ts {
                return Err(CompactionError::InvalidTimestamp {
                    entry_id: req.id.0,
                    previous_ms: valid_tail_ts,
                    current_ms: req.timestamp_ms,
                });
            }
        }

        let mut redo_dropped_count = 0usize;
        if let Some(cursor) = self.cursor_index {
            if cursor + 1 < self.entries.len() {
                redo_dropped_count = self.entries.len() - (cursor + 1);
                self.entries.truncate(cursor + 1);
                self.rebuild_indices();
                self.stats.total_redo_dropped = self
                    .stats
                    .total_redo_dropped
                    .saturating_add(redo_dropped_count as u64);
            }
        } else if !self.entries.is_empty() {
            redo_dropped_count = self.entries.len();
            self.entries.clear();
            self.rebuild_indices();
            self.stats.total_redo_dropped = self
                .stats
                .total_redo_dropped
                .saturating_add(redo_dropped_count as u64);
        }

        self.stats.total_recorded_ops = self.stats.total_recorded_ops.saturating_add(1);

        if self.can_coalesce_tail(&req) {
            let bytes_before = self.total_bytes();
            let active_id = if let Some(tail) = self.entries.last_mut() {
                let merged_delta_bytes = tail.payload_bytes.max(req.payload_bytes);
                let reclaimed = tail
                    .payload_bytes
                    .saturating_add(req.payload_bytes)
                    .saturating_sub(merged_delta_bytes);
                tail.last_updated_ms = req.timestamp_ms;
                tail.payload_bytes = merged_delta_bytes;
                tail.original_bytes = tail.original_bytes.saturating_add(req.payload_bytes);
                tail.merged_op_count = tail.merged_op_count.saturating_add(1);
                tail.storage = StorageKind::CoalescedDelta;
                tail.content_hash = fnv1a_update_u64(tail.content_hash, req.content_hash);
                let id = tail.id;
                self.stats.total_coalesced_ops = self.stats.total_coalesced_ops.saturating_add(1);
                self.stats.total_bytes_reclaimed =
                    self.stats.total_bytes_reclaimed.saturating_add(reclaimed);
                Some((id, reclaimed))
            } else {
                None
            };

            if let Some((id, reclaimed)) = active_id {
                let bytes_after = self.total_bytes();
                if bytes_after > self.stats.peak_memory_bytes {
                    self.stats.peak_memory_bytes = bytes_after;
                }
                let wm = self.watermark_state();
                self.rebuild_segments();
                self.push_audit(
                    CompactionPhase::Coalescing,
                    wm,
                    1,
                    reclaimed,
                    format!("合并高频微操作至条目 {}，节省 {} 字节", id.0, reclaimed),
                );
                let pass_report = self.maintain_budget();
                return Ok(RecordOutcome {
                    active_entry_id: id,
                    coalesced: true,
                    auto_checkpoint_created: None,
                    redo_dropped_count,
                    watermark_after: self.watermark_state(),
                    pass_report: CompactionPassReport {
                        phase: Some(CompactionPhase::Coalescing),
                        coalesced_ops: 1,
                        segments_compacted: pass_report.segments_compacted,
                        entries_evicted: pass_report.entries_evicted,
                        bytes_before,
                        bytes_after: self.total_bytes(),
                        bytes_reclaimed: reclaimed.saturating_add(pass_report.bytes_reclaimed),
                        watermark_before: Some(wm),
                        watermark_after: Some(self.watermark_state()),
                    },
                });
            }
        }

        let (prev_depth, prev_base_checkpoint) = match self.entries.last() {
            Some(prev) => {
                if prev.anchor.is_some() {
                    (0usize, prev.anchor.as_ref().map(|a| a.checkpoint_id))
                } else {
                    (prev.delta_depth, prev.base_checkpoint)
                }
            }
            None => (0usize, None),
        };

        let next_depth = if self.entries.is_empty() || req.force_full_snapshot {
            0
        } else {
            prev_depth.saturating_add(1)
        };

        let need_auto_checkpoint = self.entries.is_empty()
            || req.force_full_snapshot
            || next_depth >= self.policy.max_deltas_between_checkpoints;

        let mut auto_checkpoint_created = None;
        let (storage, delta_depth, base_checkpoint, anchor) = if need_auto_checkpoint {
            let cp_id = CheckpointId(self.next_checkpoint_id);
            self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);
            let kind = if self.entries.is_empty() {
                AnchorKind::SessionOpen
            } else {
                AnchorKind::AutoSave
            };
            let label = if self.entries.is_empty() {
                String::from("会话初始检查点")
            } else {
                format!("自动增量检查点-{}", cp_id.0)
            };
            auto_checkpoint_created = Some(cp_id);
            self.stats.total_auto_checkpoints = self.stats.total_auto_checkpoints.saturating_add(1);
            (
                StorageKind::FullSnapshot,
                0usize,
                Some(cp_id),
                Some(CheckpointAnchor {
                    checkpoint_id: cp_id,
                    kind,
                    label,
                    pinned: false,
                    created_ms: req.timestamp_ms,
                }),
            )
        } else {
            (
                StorageKind::IncrementalDelta,
                next_depth,
                prev_base_checkpoint,
                None,
            )
        };

        let new_entry = HistoryEntry {
            id: req.id,
            group_id: req.group_id,
            timestamp_ms: req.timestamp_ms,
            last_updated_ms: req.timestamp_ms,
            domain: req.domain,
            operation: req.operation,
            target_key: req.target_key,
            storage,
            payload_bytes: req.payload_bytes,
            original_bytes: req.payload_bytes,
            merged_op_count: 1,
            delta_depth,
            base_checkpoint,
            anchor,
            content_hash: req.content_hash,
        };

        let idx = self.entries.len();
        self.index_by_id.insert(new_entry.id.0, idx);
        if let Some(a) = &new_entry.anchor {
            self.checkpoints.insert(a.checkpoint_id.0, new_entry.id);
        }
        self.entries.push(new_entry);
        self.cursor_index = Some(idx);

        let cur_bytes = self.total_bytes();
        if cur_bytes > self.stats.peak_memory_bytes {
            self.stats.peak_memory_bytes = cur_bytes;
        }

        if let Some(cp_id) = auto_checkpoint_created {
            let wm = self.watermark_state();
            self.push_audit(
                CompactionPhase::Checkpointing,
                wm,
                1,
                0,
                format!("创建自动检查点 {} 锚定条目 {}", cp_id.0, req.id.0),
            );
        }

        self.rebuild_segments();
        let pass_report = self.maintain_budget();

        Ok(RecordOutcome {
            active_entry_id: req.id,
            coalesced: false,
            auto_checkpoint_created,
            redo_dropped_count,
            watermark_after: self.watermark_state(),
            pass_report,
        })
    }

    pub fn pin_checkpoint(
        &mut self,
        entry_id: EntryId,
        kind: AnchorKind,
        label: String,
    ) -> Result<CheckpointId, CompactionError> {
        let Some(&idx) = self.index_by_id.get(&entry_id.0) else {
            return Err(CompactionError::EntryNotFound { id: entry_id.0 });
        };

        let pinned_count = self
            .entries
            .iter()
            .filter(|e| e.anchor.as_ref().is_some_and(|a| a.pinned))
            .count();
        let already_pinned = self.entries[idx].anchor.as_ref().is_some_and(|a| a.pinned);
        if !already_pinned && pinned_count >= self.policy.max_pinned_anchors {
            return Err(CompactionError::AnchorLimitExceeded {
                limit: self.policy.max_pinned_anchors,
            });
        }

        let cp_id = match self.entries[idx].anchor.as_ref() {
            Some(existing) => existing.checkpoint_id,
            None => {
                let id = CheckpointId(self.next_checkpoint_id);
                self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);
                id
            }
        };

        let created_ms = self.entries[idx].timestamp_ms;
        self.entries[idx].storage = StorageKind::FullSnapshot;
        self.entries[idx].delta_depth = 0;
        self.entries[idx].base_checkpoint = Some(cp_id);
        self.entries[idx].anchor = Some(CheckpointAnchor {
            checkpoint_id: cp_id,
            kind,
            label,
            pinned: true,
            created_ms,
        });
        self.checkpoints.insert(cp_id.0, entry_id);
        self.stats.total_manual_checkpoints = self.stats.total_manual_checkpoints.saturating_add(1);

        self.recompute_delta_chain();
        self.rebuild_segments();

        let wm = self.watermark_state();
        self.push_audit(
            CompactionPhase::Checkpointing,
            wm,
            1,
            0,
            format!("锚定固定检查点 {} 至条目 {}", cp_id.0, entry_id.0),
        );
        Ok(cp_id)
    }

    pub fn unpin_checkpoint(&mut self, checkpoint_id: CheckpointId) -> Result<(), CompactionError> {
        let Some(&entry_id) = self.checkpoints.get(&checkpoint_id.0) else {
            return Err(CompactionError::CheckpointNotFound {
                id: checkpoint_id.0,
            });
        };
        let Some(&idx) = self.index_by_id.get(&entry_id.0) else {
            return Err(CompactionError::EntryNotFound { id: entry_id.0 });
        };
        if let Some(anchor) = &mut self.entries[idx].anchor {
            anchor.pinned = false;
        }
        self.rebuild_segments();
        Ok(())
    }

    fn recompute_delta_chain(&mut self) {
        let mut current_base: Option<CheckpointId> = None;
        let mut depth = 0usize;
        for entry in &mut self.entries {
            if let Some(anchor) = &entry.anchor {
                current_base = Some(anchor.checkpoint_id);
                depth = 0;
                entry.base_checkpoint = current_base;
                entry.delta_depth = 0;
            } else {
                depth = depth.saturating_add(1);
                entry.base_checkpoint = current_base;
                entry.delta_depth = depth;
            }
        }
    }

    pub fn rebuild_segments(&mut self) {
        self.segments.clear();
        if self.entries.is_empty() {
            return;
        }
        let seg_size = self.policy.segment_size.max(1);
        let mut seg_id = 1u64;
        let mut start = 0usize;
        while start < self.entries.len() {
            let end = (start + seg_size).min(self.entries.len());
            let slice = &self.entries[start..end];
            let mut total_bytes = 0u64;
            let mut original_bytes = 0u64;
            let mut has_pinned = false;
            let mut all_compacted = true;
            let mut base_cp = None;
            for entry in slice {
                total_bytes = total_bytes.saturating_add(entry.payload_bytes);
                original_bytes = original_bytes.saturating_add(entry.original_bytes);
                if entry.is_protected_anchor(&self.policy) {
                    has_pinned = true;
                }
                if entry.storage != StorageKind::SegmentedArchive
                    && entry.storage != StorageKind::FullSnapshot
                {
                    all_compacted = false;
                }
                if base_cp.is_none() {
                    base_cp = entry.base_checkpoint;
                }
            }
            self.segments.push(HistorySegment {
                segment_id: seg_id,
                first_entry_id: slice[0].id,
                last_entry_id: slice[slice.len() - 1].id,
                entry_count: slice.len(),
                total_bytes,
                original_bytes,
                has_pinned_anchor: has_pinned,
                is_compacted: all_compacted,
                base_checkpoint_id: base_cp,
            });
            seg_id = seg_id.saturating_add(1);
            start = end;
        }
    }

    pub fn compact_old_segments(&mut self) -> CompactionPassReport {
        let bytes_before = self.total_bytes();
        let wm_before = self.policy.classify_watermark(bytes_before);
        let total_entries = self.entries.len();
        if total_entries <= self.policy.protect_recent_entries {
            return CompactionPassReport {
                phase: Some(CompactionPhase::SegmentCompacting),
                bytes_before,
                bytes_after: bytes_before,
                watermark_before: Some(wm_before),
                watermark_after: Some(wm_before),
                ..CompactionPassReport::default()
            };
        }

        let protect_start = total_entries.saturating_sub(self.policy.protect_recent_entries);
        let seg_size = self.policy.segment_size.max(1);
        let total_segments = total_entries.div_ceil(seg_size);
        if total_segments < self.policy.min_segments_before_compact {
            return CompactionPassReport {
                phase: Some(CompactionPhase::SegmentCompacting),
                bytes_before,
                bytes_after: bytes_before,
                watermark_before: Some(wm_before),
                watermark_after: Some(wm_before),
                ..CompactionPassReport::default()
            };
        }

        let ratio = u128::from(self.policy.compaction_savings_ratio_bps);
        let mut segments_compacted = 0usize;
        let mut bytes_reclaimed = 0u64;

        let max_seg_end = protect_start;
        let mut start = 0usize;
        while start < max_seg_end {
            let end = (start + seg_size).min(max_seg_end);
            let mut seg_changed = false;
            for idx in start..end {
                let entry = &mut self.entries[idx];
                if entry.anchor.is_some() || entry.storage == StorageKind::SegmentedArchive {
                    continue;
                }
                let compact_target =
                    ((u128::from(entry.payload_bytes).saturating_mul(ratio)) / 10_000) as u64;
                let new_bytes = compact_target.max(1).min(entry.payload_bytes);
                let saved = entry.payload_bytes.saturating_sub(new_bytes);
                entry.payload_bytes = new_bytes;
                entry.storage = StorageKind::SegmentedArchive;
                bytes_reclaimed = bytes_reclaimed.saturating_add(saved);
                seg_changed = true;
            }
            if seg_changed {
                segments_compacted = segments_compacted.saturating_add(1);
            }
            start = end;
        }

        let bytes_after = self.total_bytes();
        let wm_after = self.policy.classify_watermark(bytes_after);
        self.stats.total_segments_compacted = self
            .stats
            .total_segments_compacted
            .saturating_add(segments_compacted as u64);
        self.stats.total_bytes_reclaimed = self
            .stats
            .total_bytes_reclaimed
            .saturating_add(bytes_reclaimed);
        self.rebuild_segments();

        if segments_compacted > 0 {
            self.push_audit(
                CompactionPhase::SegmentCompacting,
                wm_after,
                segments_compacted,
                bytes_reclaimed,
                format!(
                    "旧历史分段压缩 {} 段，回收 {} 字节",
                    segments_compacted, bytes_reclaimed
                ),
            );
        }

        CompactionPassReport {
            phase: Some(CompactionPhase::SegmentCompacting),
            coalesced_ops: 0,
            segments_compacted,
            entries_evicted: 0,
            bytes_before,
            bytes_after,
            bytes_reclaimed,
            watermark_before: Some(wm_before),
            watermark_after: Some(wm_after),
        }
    }

    pub fn trim_to_budget(
        &mut self,
        target_bytes: u64,
        allow_evict_non_pinned_anchors: bool,
    ) -> CompactionPassReport {
        let bytes_before = self.total_bytes();
        let wm_before = self.policy.classify_watermark(bytes_before);
        let mut evicted = 0usize;
        let mut reclaimed = 0u64;

        let mut current_bytes = bytes_before;
        let mut protect_recent = self.policy.protect_recent_entries;

        while (current_bytes > target_bytes || self.entries.len() > self.policy.max_entry_count)
            && self.entries.len() > 1
        {
            let max_evict_idx = self.entries.len().saturating_sub(protect_recent);
            let candidate = (0..max_evict_idx).find(|&idx| {
                let entry = &self.entries[idx];
                if entry.is_protected_anchor(&self.policy) {
                    return false;
                }
                if entry.anchor.is_some() && !allow_evict_non_pinned_anchors {
                    return false;
                }
                true
            });

            let Some(remove_idx) = candidate else {
                if protect_recent > 1 && current_bytes >= self.policy.critical_budget_bytes {
                    protect_recent = protect_recent.saturating_sub(1);
                    continue;
                }
                break;
            };

            let removed = self.entries.remove(remove_idx);
            current_bytes = current_bytes.saturating_sub(removed.payload_bytes);
            reclaimed = reclaimed.saturating_add(removed.payload_bytes);
            evicted = evicted.saturating_add(1);

            if let Some(cursor) = self.cursor_index {
                if cursor == remove_idx {
                    self.cursor_index = if self.entries.is_empty() {
                        None
                    } else {
                        Some(cursor.saturating_sub(1))
                    };
                } else if cursor > remove_idx {
                    self.cursor_index = Some(cursor.saturating_sub(1));
                }
            }
        }

        if evicted > 0 {
            self.rebuild_indices();
            self.recompute_delta_chain();
            self.rebuild_segments();
            self.stats.total_entries_evicted = self
                .stats
                .total_entries_evicted
                .saturating_add(evicted as u64);
            self.stats.total_bytes_reclaimed =
                self.stats.total_bytes_reclaimed.saturating_add(reclaimed);
        }

        let bytes_after = self.total_bytes();
        let wm_after = self.policy.classify_watermark(bytes_after);
        let phase = if wm_before == WatermarkState::CriticalEmergency {
            CompactionPhase::EmergencyPurge
        } else {
            CompactionPhase::Trimming
        };

        if evicted > 0 {
            self.push_audit(
                phase,
                wm_after,
                evicted,
                reclaimed,
                format!(
                    "按水位预算裁剪旧条目 {} 条，回收 {} 字节",
                    evicted, reclaimed
                ),
            );
        }

        CompactionPassReport {
            phase: Some(phase),
            coalesced_ops: 0,
            segments_compacted: 0,
            entries_evicted: evicted,
            bytes_before,
            bytes_after,
            bytes_reclaimed: reclaimed,
            watermark_before: Some(wm_before),
            watermark_after: Some(wm_after),
        }
    }

    pub fn maintain_budget(&mut self) -> CompactionPassReport {
        let bytes_before = self.total_bytes();
        let wm_before = self.policy.classify_watermark(bytes_before);
        let count_exceeded = self.entries.len() > self.policy.max_entry_count;

        if wm_before == WatermarkState::Normal && !count_exceeded {
            return CompactionPassReport {
                phase: Some(CompactionPhase::Idle),
                bytes_before,
                bytes_after: bytes_before,
                watermark_before: Some(wm_before),
                watermark_after: Some(wm_before),
                ..CompactionPassReport::default()
            };
        }

        let mut total_segments_compacted = 0usize;
        let mut total_evicted = 0usize;
        let mut total_reclaimed = 0u64;

        let compact_report = self.compact_old_segments();
        total_segments_compacted =
            total_segments_compacted.saturating_add(compact_report.segments_compacted);
        total_reclaimed = total_reclaimed.saturating_add(compact_report.bytes_reclaimed);

        let after_compact_wm = self.watermark_state();
        if after_compact_wm == WatermarkState::HardExceeded
            || after_compact_wm == WatermarkState::CriticalEmergency
            || self.entries.len() > self.policy.max_entry_count
        {
            if after_compact_wm == WatermarkState::HardExceeded {
                self.stats.hard_watermark_hits = self.stats.hard_watermark_hits.saturating_add(1);
            } else if after_compact_wm == WatermarkState::CriticalEmergency {
                self.stats.critical_watermark_hits =
                    self.stats.critical_watermark_hits.saturating_add(1);
            }
            let target = self.policy.trim_target_bytes();
            let allow_unpinned_anchor = self.policy.allow_evict_oldest_unpinned_first;
            let trim_report = self.trim_to_budget(target, allow_unpinned_anchor);
            total_evicted = total_evicted.saturating_add(trim_report.entries_evicted);
            total_reclaimed = total_reclaimed.saturating_add(trim_report.bytes_reclaimed);
        }

        let bytes_after = self.total_bytes();
        let wm_after = self.policy.classify_watermark(bytes_after);
        let phase = if total_evicted > 0 && wm_before == WatermarkState::CriticalEmergency {
            CompactionPhase::EmergencyPurge
        } else if total_evicted > 0 {
            CompactionPhase::Trimming
        } else if total_segments_compacted > 0 {
            CompactionPhase::SegmentCompacting
        } else {
            CompactionPhase::Idle
        };

        CompactionPassReport {
            phase: Some(phase),
            coalesced_ops: 0,
            segments_compacted: total_segments_compacted,
            entries_evicted: total_evicted,
            bytes_before,
            bytes_after,
            bytes_reclaimed: total_reclaimed,
            watermark_before: Some(wm_before),
            watermark_after: Some(wm_after),
        }
    }

    pub fn undo(&mut self) -> Option<EntryId> {
        let cursor = self.cursor_index?;
        let undone_id = self.entries.get(cursor)?.id;
        if cursor == 0 {
            self.cursor_index = None;
        } else {
            self.cursor_index = Some(cursor - 1);
        }
        Some(undone_id)
    }

    pub fn redo(&mut self) -> Option<EntryId> {
        let next_idx = match self.cursor_index {
            Some(cursor) => cursor + 1,
            None => 0,
        };
        let redone_id = self.entries.get(next_idx)?.id;
        self.cursor_index = Some(next_idx);
        Some(redone_id)
    }

    pub fn audit_invariants(&self) -> InvariantAuditReport {
        let mut violations = Vec::new();
        if let Err(err) = self.policy.validate() {
            violations.push(err.to_string());
        }
        if self.index_by_id.len() != self.entries.len() {
            violations.push(String::from("条目索引表长度与历史队列不一致"));
        }
        let mut prev_ts: Option<u64> = None;
        let mut seen_ids = BTreeSet::new();
        for (idx, entry) in self.entries.iter().enumerate() {
            if !seen_ids.insert(entry.id.0) {
                violations.push(format!("发现重复历史条目编号：{}", entry.id.0));
            }
            match self.index_by_id.get(&entry.id.0) {
                Some(&mapped) if mapped == idx => {}
                _ => {
                    violations.push(format!("条目 {} 索引映射失配", entry.id.0));
                }
            }
            if entry.payload_bytes == 0 {
                violations.push(format!("条目 {} 载荷字节数为 0", entry.id.0));
            }
            if entry.last_updated_ms < entry.timestamp_ms {
                violations.push(format!("条目 {} 最后更新时间早于创建时间", entry.id.0));
            }
            if let Some(ts) = prev_ts
                && entry.timestamp_ms < ts
            {
                violations.push(format!("条目 {} 时间戳早于前序条目", entry.id.0));
            }
            prev_ts = Some(entry.last_updated_ms);
            if let Some(anchor) = &entry.anchor {
                match self.checkpoints.get(&anchor.checkpoint_id.0) {
                    Some(&target) if target == entry.id => {}
                    _ => {
                        violations.push(format!(
                            "检查点 {} 反向映射与条目 {} 不一致",
                            anchor.checkpoint_id.0, entry.id.0
                        ));
                    }
                }
            }
        }
        if let Some(cursor) = self.cursor_index
            && cursor >= self.entries.len()
        {
            violations.push(String::from("撤销游标越界"));
        }
        let total_bytes = self.total_bytes();
        InvariantAuditReport {
            ok: violations.is_empty(),
            violations,
            entry_count: self.entries.len(),
            checkpoint_count: self.checkpoints.len(),
            segment_count: self.segments.len(),
            total_bytes,
            watermark: Some(self.policy.classify_watermark(total_bytes)),
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_update_u64(h, self.policy.coalesce_window_ms);
        h = fnv1a_update_u64(h, self.policy.soft_budget_bytes);
        h = fnv1a_update_u64(h, self.policy.hard_budget_bytes);
        h = fnv1a_update_u64(h, self.policy.critical_budget_bytes);
        h = fnv1a_update_usize(h, self.entries.len());
        h = fnv1a_update_u64(h, self.cursor_index.map(|i| i as u64 + 1).unwrap_or(0));
        for entry in &self.entries {
            h = fnv1a_update_u64(h, entry.id.0);
            h = fnv1a_update_u64(h, entry.timestamp_ms);
            h = fnv1a_update_u64(h, entry.last_updated_ms);
            h = fnv1a_update_str(h, entry.domain.as_code());
            h = fnv1a_update_str(h, entry.operation.as_code());
            h = fnv1a_update_str(h, &entry.target_key);
            h = fnv1a_update_str(h, entry.storage.as_code());
            h = fnv1a_update_u64(h, entry.payload_bytes);
            h = fnv1a_update_u64(h, entry.original_bytes);
            h = fnv1a_update_u64(h, entry.merged_op_count);
            h = fnv1a_update_usize(h, entry.delta_depth);
            h = fnv1a_update_u64(h, entry.base_checkpoint.map(|c| c.0).unwrap_or(0));
            h = fnv1a_update_u64(h, entry.content_hash);
            if let Some(anchor) = &entry.anchor {
                h = fnv1a_update_u64(h, anchor.checkpoint_id.0);
                h = fnv1a_update_str(h, anchor.kind.as_code());
                h = fnv1a_update_str(h, &anchor.label);
                h = fnv1a_update_bytes(h, &[u8::from(anchor.pinned)]);
            } else {
                h = fnv1a_update_bytes(h, &[0]);
            }
        }
        h
    }

    pub fn encode_manifest(&self) -> String {
        let mut body = String::new();
        let domains: Vec<&str> = self
            .policy
            .coalesce_domains
            .iter()
            .map(|d| d.as_code())
            .collect();
        body.push_str(&format!(
            "POLICY|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            self.policy.coalesce_window_ms,
            self.policy.coalesce_max_span_ms,
            self.policy.coalesce_max_ops,
            u8::from(self.policy.coalesce_same_target_only),
            domains.join(","),
            self.policy.max_deltas_between_checkpoints,
            self.policy.max_pinned_anchors,
            u8::from(self.policy.protect_manual_saves),
            u8::from(self.policy.protect_export_milestones),
            self.policy.protect_recent_entries,
            self.policy.soft_budget_bytes,
            self.policy.hard_budget_bytes,
            self.policy.critical_budget_bytes,
            self.policy.target_after_trim_ratio_bps,
            self.policy.max_entry_count,
            self.policy.segment_size,
            self.policy.min_segments_before_compact,
            self.policy.delta_chain_collapse_threshold,
            self.policy.compaction_savings_ratio_bps,
            u8::from(self.policy.allow_evict_oldest_unpinned_first),
        ));
        body.push_str(&format!(
            "META|{}|{}\n",
            self.cursor_index.map(|i| i as u64 + 1).unwrap_or(0),
            self.next_checkpoint_id
        ));
        for entry in &self.entries {
            let escaped_target = escape_field(&entry.target_key);
            let anchor_part = match &entry.anchor {
                Some(a) => format!(
                    "1:{}:{}:{}:{}",
                    a.checkpoint_id.0,
                    a.kind.as_code(),
                    u8::from(a.pinned),
                    escape_field(&a.label)
                ),
                None => String::from("0"),
            };
            body.push_str(&format!(
                "ENTRY|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
                entry.id.0,
                entry.group_id.map(|g| g.0).unwrap_or(0),
                entry.timestamp_ms,
                entry.last_updated_ms,
                entry.domain.as_code(),
                entry.operation.as_code(),
                escaped_target,
                entry.storage.as_code(),
                entry.payload_bytes,
                entry.original_bytes,
                entry.merged_op_count,
                entry.delta_depth,
                entry.base_checkpoint.map(|c| c.0).unwrap_or(0),
                entry.content_hash,
                anchor_part,
            ));
        }
        let checksum = fnv1a_update_bytes(fnv1a_init(), body.as_bytes());
        format!(
            "UNDO_COMPACTION_BUDGET_V1\n{}CHECKSUM|{:#018x}\n",
            body, checksum
        )
    }

    pub fn decode_manifest(raw: &str) -> Result<ManifestSnapshot, CompactionError> {
        let mut lines = raw.lines();
        let header = lines.next().ok_or_else(|| CompactionError::CodecError {
            detail: String::from("清单内容为空"),
        })?;
        if header != "UNDO_COMPACTION_BUDGET_V1" {
            return Err(CompactionError::CodecError {
                detail: format!("不支持的清单版本头：{}", header),
            });
        }

        let mut body = String::new();
        let mut expected_checksum: Option<u64> = None;
        let mut policy: Option<CompactionBudgetPolicy> = None;
        let mut cursor_index: Option<usize> = None;
        let mut next_checkpoint_id: u64 = 1;
        let mut entries = Vec::new();

        for line in lines {
            if let Some(rest) = line.strip_prefix("CHECKSUM|") {
                let hex = rest
                    .strip_prefix("0x")
                    .ok_or_else(|| CompactionError::CodecError {
                        detail: String::from("校验和缺少 0x 前缀"),
                    })?;
                let parsed =
                    u64::from_str_radix(hex, 16).map_err(|_| CompactionError::CodecError {
                        detail: String::from("校验和十六进制格式非法"),
                    })?;
                expected_checksum = Some(parsed);
                continue;
            }
            body.push_str(line);
            body.push('\n');

            if let Some(rest) = line.strip_prefix("POLICY|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() != 20 {
                    return Err(CompactionError::CodecError {
                        detail: format!("策略字段数量异常：期望 20，实际 {}", parts.len()),
                    });
                }
                let mut coalesce_domains = BTreeSet::new();
                if !parts[4].is_empty() {
                    for code in parts[4].split(',') {
                        let domain = EditDomain::from_code(code).ok_or_else(|| {
                            CompactionError::CodecError {
                                detail: format!("未知编辑域编码：{}", code),
                            }
                        })?;
                        coalesce_domains.insert(domain);
                    }
                }
                let parsed_policy = CompactionBudgetPolicy {
                    coalesce_window_ms: parse_u64(parts[0], "coalesce_window_ms")?,
                    coalesce_max_span_ms: parse_u64(parts[1], "coalesce_max_span_ms")?,
                    coalesce_max_ops: parse_usize(parts[2], "coalesce_max_ops")?,
                    coalesce_same_target_only: parse_bool(parts[3], "coalesce_same_target_only")?,
                    coalesce_domains,
                    max_deltas_between_checkpoints: parse_usize(
                        parts[5],
                        "max_deltas_between_checkpoints",
                    )?,
                    max_pinned_anchors: parse_usize(parts[6], "max_pinned_anchors")?,
                    protect_manual_saves: parse_bool(parts[7], "protect_manual_saves")?,
                    protect_export_milestones: parse_bool(parts[8], "protect_export_milestones")?,
                    protect_recent_entries: parse_usize(parts[9], "protect_recent_entries")?,
                    soft_budget_bytes: parse_u64(parts[10], "soft_budget_bytes")?,
                    hard_budget_bytes: parse_u64(parts[11], "hard_budget_bytes")?,
                    critical_budget_bytes: parse_u64(parts[12], "critical_budget_bytes")?,
                    target_after_trim_ratio_bps: parse_u16(
                        parts[13],
                        "target_after_trim_ratio_bps",
                    )?,
                    max_entry_count: parse_usize(parts[14], "max_entry_count")?,
                    segment_size: parse_usize(parts[15], "segment_size")?,
                    min_segments_before_compact: parse_usize(
                        parts[16],
                        "min_segments_before_compact",
                    )?,
                    delta_chain_collapse_threshold: parse_usize(
                        parts[17],
                        "delta_chain_collapse_threshold",
                    )?,
                    compaction_savings_ratio_bps: parse_u16(
                        parts[18],
                        "compaction_savings_ratio_bps",
                    )?,
                    allow_evict_oldest_unpinned_first: parse_bool(
                        parts[19],
                        "allow_evict_oldest_unpinned_first",
                    )?,
                };
                parsed_policy.validate()?;
                policy = Some(parsed_policy);
            } else if let Some(rest) = line.strip_prefix("META|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() != 2 {
                    return Err(CompactionError::CodecError {
                        detail: String::from("元数据行字段数量异常"),
                    });
                }
                let raw_cursor = parse_u64(parts[0], "cursor")?;
                cursor_index = if raw_cursor == 0 {
                    None
                } else {
                    Some((raw_cursor - 1) as usize)
                };
                next_checkpoint_id = parse_u64(parts[1], "next_checkpoint_id")?;
            } else if let Some(rest) = line.strip_prefix("ENTRY|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() != 15 {
                    return Err(CompactionError::CodecError {
                        detail: format!("条目字段数量异常：期望 15，实际 {}", parts.len()),
                    });
                }
                let id = EntryId(parse_u64(parts[0], "entry_id")?);
                let raw_group = parse_u64(parts[1], "group_id")?;
                let group_id = if raw_group == 0 {
                    None
                } else {
                    Some(GroupId(raw_group))
                };
                let timestamp_ms = parse_u64(parts[2], "timestamp_ms")?;
                let last_updated_ms = parse_u64(parts[3], "last_updated_ms")?;
                let domain =
                    EditDomain::from_code(parts[4]).ok_or_else(|| CompactionError::CodecError {
                        detail: format!("未知编辑域：{}", parts[4]),
                    })?;
                let operation = OperationKind::from_code(parts[5]).ok_or_else(|| {
                    CompactionError::CodecError {
                        detail: format!("未知操作类型：{}", parts[5]),
                    }
                })?;
                let target_key = unescape_field(parts[6])?;
                let storage = StorageKind::from_code(parts[7]).ok_or_else(|| {
                    CompactionError::CodecError {
                        detail: format!("未知存储类型：{}", parts[7]),
                    }
                })?;
                let payload_bytes = parse_u64(parts[8], "payload_bytes")?;
                let original_bytes = parse_u64(parts[9], "original_bytes")?;
                let merged_op_count = parse_u64(parts[10], "merged_op_count")?;
                let delta_depth = parse_usize(parts[11], "delta_depth")?;
                let raw_base = parse_u64(parts[12], "base_checkpoint")?;
                let base_checkpoint = if raw_base == 0 {
                    None
                } else {
                    Some(CheckpointId(raw_base))
                };
                let content_hash = parse_u64(parts[13], "content_hash")?;
                let anchor = if parts[14] == "0" {
                    None
                } else if let Some(anchor_rest) = parts[14].strip_prefix("1:") {
                    let ap: Vec<&str> = anchor_rest.splitn(4, ':').collect();
                    if ap.len() != 4 {
                        return Err(CompactionError::CodecError {
                            detail: String::from("检查点锚点字段数量异常"),
                        });
                    }
                    let checkpoint_id = CheckpointId(parse_u64(ap[0], "checkpoint_id")?);
                    let kind = AnchorKind::from_code(ap[1]).ok_or_else(|| {
                        CompactionError::CodecError {
                            detail: format!("未知锚点类型：{}", ap[1]),
                        }
                    })?;
                    let pinned = parse_bool(ap[2], "pinned")?;
                    let label = unescape_field(ap[3])?;
                    Some(CheckpointAnchor {
                        checkpoint_id,
                        kind,
                        label,
                        pinned,
                        created_ms: timestamp_ms,
                    })
                } else {
                    return Err(CompactionError::CodecError {
                        detail: String::from("检查点锚点标记非法"),
                    });
                };

                entries.push(HistoryEntry {
                    id,
                    group_id,
                    timestamp_ms,
                    last_updated_ms,
                    domain,
                    operation,
                    target_key,
                    storage,
                    payload_bytes,
                    original_bytes,
                    merged_op_count,
                    delta_depth,
                    base_checkpoint,
                    anchor,
                    content_hash,
                });
            }
        }

        let actual_checksum = fnv1a_update_bytes(fnv1a_init(), body.as_bytes());
        let expected = expected_checksum.ok_or_else(|| CompactionError::CodecError {
            detail: String::from("清单缺少校验和行"),
        })?;
        if actual_checksum != expected {
            return Err(CompactionError::ChecksumMismatch {
                expected,
                actual: actual_checksum,
            });
        }
        let policy = policy.ok_or_else(|| CompactionError::CodecError {
            detail: String::from("清单缺少策略配置行"),
        })?;

        Ok(ManifestSnapshot {
            policy,
            entries,
            cursor_index,
            next_checkpoint_id,
            checksum: actual_checksum,
        })
    }

    pub fn restore_from_manifest(raw: &str) -> Result<Self, CompactionError> {
        let snap = Self::decode_manifest(raw)?;
        let mut engine = Self::new(snap.policy)?;
        engine.entries = snap.entries;
        engine.cursor_index = snap.cursor_index;
        engine.next_checkpoint_id = snap.next_checkpoint_id;
        engine.rebuild_indices();
        engine.rebuild_segments();
        Ok(engine)
    }
}

fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            ':' => out.push_str("\\c"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(value: &str) -> Result<String, CompactionError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('c') => out.push(':'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    return Err(CompactionError::CodecError {
                        detail: format!("非法转义序列：\\{}", other),
                    });
                }
                None => {
                    return Err(CompactionError::CodecError {
                        detail: String::from("转义字符未闭合"),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_u64(raw: &str, name: &str) -> Result<u64, CompactionError> {
    raw.parse::<u64>().map_err(|_| CompactionError::CodecError {
        detail: format!("字段 {} 非法无符号整数：{}", name, raw),
    })
}

fn parse_usize(raw: &str, name: &str) -> Result<usize, CompactionError> {
    raw.parse::<usize>()
        .map_err(|_| CompactionError::CodecError {
            detail: format!("字段 {} 非法长度值：{}", name, raw),
        })
}

fn parse_u16(raw: &str, name: &str) -> Result<u16, CompactionError> {
    raw.parse::<u16>().map_err(|_| CompactionError::CodecError {
        detail: format!("字段 {} 非法 16 位无符号整数：{}", name, raw),
    })
}

fn parse_bool(raw: &str, name: &str) -> Result<bool, CompactionError> {
    match raw {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(CompactionError::CodecError {
            detail: format!("字段 {} 非法布尔值：{}", name, raw),
        }),
    }
}

#[cfg(test)]
mod tests;
