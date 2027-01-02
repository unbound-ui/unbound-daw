use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_COALESCE_WINDOW_MS: u64 = 350;
const DEFAULT_COALESCE_MAX_SPAN_MS: u64 = 5_000;
const DEFAULT_COALESCE_MAX_EVENTS: u32 = 256;
const DEFAULT_CHECKPOINT_STRIDE: u32 = 16;
const DEFAULT_CHECKPOINT_DELTA_BYTES: u64 = 2 * 1024 * 1024;
const DEFAULT_CHECKPOINT_REPLAY_COST: u64 = 64;
const DEFAULT_CHECKPOINT_OVERHEAD_BYTES: u64 = 4_096;
const DEFAULT_HARD_LIMIT_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_HIGH_WATER_BPS: u16 = 8_500;
const DEFAULT_LOW_WATER_BPS: u16 = 6_500;
const DEFAULT_MIN_RETAINED_ANCESTORS: u32 = 8;
const DEFAULT_MAX_TOTAL_NODES: usize = 4_096;
const DEFAULT_MAX_TRANSACTION_DEPTH: usize = 8;
const BPS_SCALE: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoSpecError {
    InvalidConfig(String),
    NodeNotFound(u64),
    DuplicateNode(u64),
    BranchNotFound(String),
    DuplicateBranch(String),
    CycleDetected {
        node_id: u64,
    },
    OrphanNode {
        node_id: u64,
        parent_id: u64,
    },
    NoActiveTransaction,
    TransactionDepthExceeded {
        max_depth: usize,
    },
    ActiveTransactionBlocking(String),
    AlreadyAtRoot,
    NoRedoTarget {
        node_id: u64,
    },
    InvalidRedoChild {
        parent_id: u64,
        child_id: u64,
    },
    ProtectedNodeEviction(u64),
    InvalidSnapshot(String),
    MemoryBudgetExceeded {
        used_bytes: u64,
        hard_limit_bytes: u64,
    },
    InvalidOperation(String),
    TimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for UndoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "撤销历史规范配置无效：{}", msg),
            Self::NodeNotFound(id) => write!(f, "未找到编号为 {} 的历史节点", id),
            Self::DuplicateNode(id) => write!(f, "历史节点编号 {} 重复", id),
            Self::BranchNotFound(name) => write!(f, "未找到名为「{}」的历史分支标签", name),
            Self::DuplicateBranch(name) => write!(f, "历史分支标签「{}」已存在", name),
            Self::CycleDetected { node_id } => {
                write!(f, "历史树拓扑检测到环路，涉及节点 {}", node_id)
            }
            Self::OrphanNode { node_id, parent_id } => {
                write!(f, "历史节点 {} 引用了不存在的父节点 {}", node_id, parent_id)
            }
            Self::NoActiveTransaction => write!(f, "当前没有正在进行中的复合事务分组"),
            Self::TransactionDepthExceeded { max_depth } => {
                write!(f, "复合事务嵌套深度超过上限 {}", max_depth)
            }
            Self::ActiveTransactionBlocking(action) => {
                write!(f, "存在未提交的复合事务，禁止执行「{}」操作", action)
            }
            Self::AlreadyAtRoot => write!(f, "当前游标已位于历史树根节点，无法继续撤销"),
            Self::NoRedoTarget { node_id } => {
                write!(f, "当前节点 {} 没有可重做的子节点分支", node_id)
            }
            Self::InvalidRedoChild {
                parent_id,
                child_id,
            } => {
                write!(
                    f,
                    "节点 {} 不是节点 {} 的直接子节点，无法重做",
                    child_id, parent_id
                )
            }
            Self::ProtectedNodeEviction(id) => {
                write!(f, "节点 {} 受活跃链或固定标记保护，禁止裁剪", id)
            }
            Self::InvalidSnapshot(msg) => write!(f, "检查点快照参数无效：{}", msg),
            Self::MemoryBudgetExceeded {
                used_bytes,
                hard_limit_bytes,
            } => {
                write!(
                    f,
                    "历史树内存占用 {} 字节超过硬上限 {} 字节且无法继续裁剪",
                    used_bytes, hard_limit_bytes
                )
            }
            Self::InvalidOperation(msg) => write!(f, "操作载荷无效：{}", msg),
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "单调时钟校验失败：当前时间戳 {} 毫秒早于先前时间戳 {} 毫秒",
                    current_ms, previous_ms
                )
            }
        }
    }
}

impl std::error::Error for UndoSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OperationDomain {
    TimelineClip,
    MidiNote,
    AutomationPoint,
    MixerFader,
    PluginParameter,
    TrackRouting,
    TempoSignature,
    MarkerRegion,
    ProjectSetting,
}

impl OperationDomain {
    pub fn as_code(self) -> u8 {
        match self {
            Self::TimelineClip => 1,
            Self::MidiNote => 2,
            Self::AutomationPoint => 3,
            Self::MixerFader => 4,
            Self::PluginParameter => 5,
            Self::TrackRouting => 6,
            Self::TempoSignature => 7,
            Self::MarkerRegion => 8,
            Self::ProjectSetting => 9,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimelineClip => "时间轴片段",
            Self::MidiNote => "MIDI音符",
            Self::AutomationPoint => "自动化包络点",
            Self::MixerFader => "混音台推子",
            Self::PluginParameter => "插件参数",
            Self::TrackRouting => "轨道路由",
            Self::TempoSignature => "速度与拍号",
            Self::MarkerRegion => "标记与区间",
            Self::ProjectSetting => "工程设置",
        }
    }

    pub fn default_coalesce_domains() -> BTreeSet<Self> {
        [
            Self::TimelineClip,
            Self::MidiNote,
            Self::AutomationPoint,
            Self::MixerFader,
            Self::PluginParameter,
        ]
        .into_iter()
        .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoalesceKey {
    pub domain: OperationDomain,
    pub target_id: u64,
    pub parameter_id: u32,
    pub origin_tag: String,
}

impl CoalesceKey {
    pub fn new(
        domain: OperationDomain,
        target_id: u64,
        parameter_id: u32,
        origin_tag: impl Into<String>,
    ) -> Self {
        Self {
            domain,
            target_id,
            parameter_id,
            origin_tag: origin_tag.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionPayload {
    pub label: String,
    pub domain: OperationDomain,
    pub target_id: u64,
    pub parameter_id: u32,
    pub before_digest: u64,
    pub after_digest: u64,
    pub delta_bytes: u64,
    pub coalesce_key: Option<CoalesceKey>,
    pub barrier: bool,
}

impl ActionPayload {
    pub fn validate(&self) -> Result<(), UndoSpecError> {
        if self.label.trim().is_empty() {
            return Err(UndoSpecError::InvalidOperation(
                "操作标题不能为空白字符串".to_string(),
            ));
        }
        if self.delta_bytes == 0 {
            return Err(UndoSpecError::InvalidOperation(
                "操作增量字节数必须大于零".to_string(),
            ));
        }
        if let Some(ref key) = self.coalesce_key {
            if key.origin_tag.trim().is_empty() {
                return Err(UndoSpecError::InvalidOperation(
                    "合并键来源标识不能为空白字符串".to_string(),
                ));
            }
            if key.domain != self.domain {
                return Err(UndoSpecError::InvalidOperation(
                    "合并键所属操作域与载荷操作域不一致".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotKind {
    RootFull,
    PeriodicFull,
    DeltaThresholdFull,
    MilestonePinned,
    IncrementalCheckpoint,
}

impl SnapshotKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::RootFull => 1,
            Self::PeriodicFull => 2,
            Self::DeltaThresholdFull => 3,
            Self::MilestonePinned => 4,
            Self::IncrementalCheckpoint => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RootFull => "根全量快照",
            Self::PeriodicFull => "周期步长全量快照",
            Self::DeltaThresholdFull => "增量阈值全量快照",
            Self::MilestonePinned => "里程碑固定快照",
            Self::IncrementalCheckpoint => "增量检查点快照",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRecord {
    pub snapshot_id: u64,
    pub node_id: u64,
    pub kind: SnapshotKind,
    pub state_digest: u64,
    pub payload_bytes: u64,
    pub created_at_ms: u64,
    pub last_accessed_tick: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    Root,
    SingleAction,
    CompoundAction,
    CoalescedAction,
}

impl NodeKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Root => 0,
            Self::SingleAction => 1,
            Self::CompoundAction => 2,
            Self::CoalescedAction => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryNode {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub children: BTreeSet<u64>,
    pub preferred_child: Option<u64>,
    pub kind: NodeKind,
    pub label: String,
    pub actions: Vec<ActionPayload>,
    pub delta_bytes: u64,
    pub depth: u32,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub last_accessed_tick: u64,
    pub coalesce_count: u32,
    pub coalesce_span_ms: u64,
    pub coalesce_closed: bool,
    pub pinned: bool,
    pub saved_clean_point: bool,
    pub snapshot: Option<SnapshotRecord>,
    pub state_digest: u64,
}

impl HistoryNode {
    pub fn total_bytes(&self) -> u64 {
        let snap_bytes = self.snapshot.as_ref().map_or(0, |s| s.payload_bytes);
        self.delta_bytes.saturating_add(snap_bytes)
    }

    pub fn active_coalesce_key(&self) -> Option<&CoalesceKey> {
        if self.coalesce_closed || self.actions.len() != 1 {
            return None;
        }
        self.actions[0].coalesce_key.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalesceWindowSpec {
    pub enabled: bool,
    pub window_ms: u64,
    pub max_span_ms: u64,
    pub max_merged_events: u32,
    pub break_on_domain_switch: bool,
    pub break_on_saved_point: bool,
    pub allowed_domains: BTreeSet<OperationDomain>,
}

impl Default for CoalesceWindowSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            window_ms: DEFAULT_COALESCE_WINDOW_MS,
            max_span_ms: DEFAULT_COALESCE_MAX_SPAN_MS,
            max_merged_events: DEFAULT_COALESCE_MAX_EVENTS,
            break_on_domain_switch: true,
            break_on_saved_point: true,
            allowed_domains: OperationDomain::default_coalesce_domains(),
        }
    }
}

impl CoalesceWindowSpec {
    pub fn validate(&self) -> Result<(), UndoSpecError> {
        if self.enabled {
            if self.window_ms == 0 {
                return Err(UndoSpecError::InvalidConfig(
                    "启用合并窗口时单次间隔上限必须大于零毫秒".to_string(),
                ));
            }
            if self.max_span_ms < self.window_ms {
                return Err(UndoSpecError::InvalidConfig(
                    "合并窗口最大总跨度不得小于单次间隔上限".to_string(),
                ));
            }
            if self.max_merged_events < 2 {
                return Err(UndoSpecError::InvalidConfig(
                    "合并窗口允许的最大合并次数至少为 2".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointPolicySpec {
    pub stride_nodes: u32,
    pub max_cumulative_delta_bytes: u64,
    pub max_replay_cost_score: u64,
    pub auto_pin_saved_checkpoint: bool,
    pub estimated_snapshot_overhead_bytes: u64,
}

impl Default for CheckpointPolicySpec {
    fn default() -> Self {
        Self {
            stride_nodes: DEFAULT_CHECKPOINT_STRIDE,
            max_cumulative_delta_bytes: DEFAULT_CHECKPOINT_DELTA_BYTES,
            max_replay_cost_score: DEFAULT_CHECKPOINT_REPLAY_COST,
            auto_pin_saved_checkpoint: true,
            estimated_snapshot_overhead_bytes: DEFAULT_CHECKPOINT_OVERHEAD_BYTES,
        }
    }
}

impl CheckpointPolicySpec {
    pub fn validate(&self) -> Result<(), UndoSpecError> {
        if self.stride_nodes == 0 {
            return Err(UndoSpecError::InvalidConfig(
                "检查点周期步长必须大于零".to_string(),
            ));
        }
        if self.max_cumulative_delta_bytes == 0 {
            return Err(UndoSpecError::InvalidConfig(
                "检查点累计增量字节阈值必须大于零".to_string(),
            ));
        }
        if self.max_replay_cost_score == 0 {
            return Err(UndoSpecError::InvalidConfig(
                "检查点最大重放代价阈值必须大于零".to_string(),
            ));
        }
        if self.estimated_snapshot_overhead_bytes == 0 {
            return Err(UndoSpecError::InvalidConfig(
                "检查点快照基础开销字节数必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetSpec {
    pub hard_limit_bytes: u64,
    pub high_water_ratio_bps: u16,
    pub low_water_ratio_bps: u16,
    pub min_retained_ancestors: u32,
    pub protect_pinned_nodes: bool,
    pub protect_active_branch_checkpoints: bool,
    pub max_total_nodes: usize,
}

impl Default for MemoryBudgetSpec {
    fn default() -> Self {
        Self {
            hard_limit_bytes: DEFAULT_HARD_LIMIT_BYTES,
            high_water_ratio_bps: DEFAULT_HIGH_WATER_BPS,
            low_water_ratio_bps: DEFAULT_LOW_WATER_BPS,
            min_retained_ancestors: DEFAULT_MIN_RETAINED_ANCESTORS,
            protect_pinned_nodes: true,
            protect_active_branch_checkpoints: true,
            max_total_nodes: DEFAULT_MAX_TOTAL_NODES,
        }
    }
}

impl MemoryBudgetSpec {
    pub fn validate(&self) -> Result<(), UndoSpecError> {
        if self.hard_limit_bytes < 1_024 {
            return Err(UndoSpecError::InvalidConfig(
                "内存硬上限不得低于 1024 字节".to_string(),
            ));
        }
        if self.high_water_ratio_bps == 0 || self.high_water_ratio_bps > 10_000 {
            return Err(UndoSpecError::InvalidConfig(
                "高水位比例必须在 1 至 10000 基点之间".to_string(),
            ));
        }
        if self.low_water_ratio_bps == 0 || self.low_water_ratio_bps >= self.high_water_ratio_bps {
            return Err(UndoSpecError::InvalidConfig(
                "低水位比例必须大于零且严格小于高水位比例".to_string(),
            ));
        }
        if self.max_total_nodes < 2 {
            return Err(UndoSpecError::InvalidConfig(
                "最大历史节点总数至少为 2".to_string(),
            ));
        }
        Ok(())
    }

    pub fn high_water_bytes(&self) -> u64 {
        self.hard_limit_bytes
            .saturating_mul(u64::from(self.high_water_ratio_bps))
            / BPS_SCALE
    }

    pub fn low_water_bytes(&self) -> u64 {
        self.hard_limit_bytes
            .saturating_mul(u64::from(self.low_water_ratio_bps))
            / BPS_SCALE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoHistorySpecConfig {
    pub coalesce: CoalesceWindowSpec,
    pub checkpoint: CheckpointPolicySpec,
    pub budget: MemoryBudgetSpec,
    pub max_transaction_depth: usize,
    pub strict_monotonic_clock: bool,
}

impl Default for UndoHistorySpecConfig {
    fn default() -> Self {
        Self::standard_studio_preset()
    }
}

impl UndoHistorySpecConfig {
    pub fn standard_studio_preset() -> Self {
        Self {
            coalesce: CoalesceWindowSpec::default(),
            checkpoint: CheckpointPolicySpec::default(),
            budget: MemoryBudgetSpec::default(),
            max_transaction_depth: DEFAULT_MAX_TRANSACTION_DEPTH,
            strict_monotonic_clock: true,
        }
    }

    pub fn low_memory_mobile_preset() -> Self {
        let mut cfg = Self::standard_studio_preset();
        cfg.coalesce.window_ms = 450;
        cfg.coalesce.max_span_ms = 4_000;
        cfg.coalesce.max_merged_events = 128;
        cfg.checkpoint.stride_nodes = 24;
        cfg.checkpoint.max_cumulative_delta_bytes = 512 * 1024;
        cfg.checkpoint.max_replay_cost_score = 48;
        cfg.checkpoint.estimated_snapshot_overhead_bytes = 2_048;
        cfg.budget.hard_limit_bytes = 8 * 1024 * 1024;
        cfg.budget.high_water_ratio_bps = 8_000;
        cfg.budget.low_water_ratio_bps = 6_000;
        cfg.budget.min_retained_ancestors = 4;
        cfg.budget.max_total_nodes = 1_024;
        cfg.max_transaction_depth = 6;
        cfg
    }

    pub fn heavy_automation_preset() -> Self {
        let mut cfg = Self::standard_studio_preset();
        cfg.coalesce.window_ms = 500;
        cfg.coalesce.max_span_ms = 10_000;
        cfg.coalesce.max_merged_events = 512;
        cfg.checkpoint.stride_nodes = 12;
        cfg.checkpoint.max_cumulative_delta_bytes = 4 * 1024 * 1024;
        cfg.checkpoint.max_replay_cost_score = 96;
        cfg.checkpoint.estimated_snapshot_overhead_bytes = 8_192;
        cfg.budget.hard_limit_bytes = 256 * 1024 * 1024;
        cfg.budget.high_water_ratio_bps = 9_000;
        cfg.budget.low_water_ratio_bps = 7_000;
        cfg.budget.min_retained_ancestors = 16;
        cfg.budget.max_total_nodes = 16_384;
        cfg.max_transaction_depth = 12;
        cfg
    }

    pub fn validate(&self) -> Result<(), UndoSpecError> {
        self.coalesce.validate()?;
        self.checkpoint.validate()?;
        self.budget.validate()?;
        if self.max_transaction_depth == 0 {
            return Err(UndoSpecError::InvalidConfig(
                "最大复合事务嵌套深度必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenTransactionFrame {
    group_id: u64,
    name: String,
    started_at_ms: u64,
    actions: Vec<ActionPayload>,
    total_delta_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitOutcome {
    CoalescedIntoHead {
        node_id: u64,
        merged_count: u32,
        span_ms: u64,
    },
    AppendedNode {
        node_id: u64,
        forked_branch: bool,
        checkpoint_created: bool,
    },
    EmptyTransactionSkipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationPlan {
    pub from_node: u64,
    pub to_node: u64,
    pub lca_node: u64,
    pub undo_steps: Vec<u64>,
    pub redo_steps: Vec<u64>,
    pub total_hops: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconstructionPlan {
    pub target_node: u64,
    pub base_snapshot_node: u64,
    pub base_snapshot_id: u64,
    pub replay_nodes: Vec<u64>,
    pub total_replay_delta_bytes: u64,
    pub estimated_cost_score: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionActionKind {
    DroppedColdSnapshot,
    PrunedColdLeafNode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionEntry {
    pub node_id: u64,
    pub kind: EvictionActionKind,
    pub freed_bytes: u64,
    pub last_accessed_tick: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub triggered: bool,
    pub initial_bytes: u64,
    pub final_bytes: u64,
    pub high_water_bytes: u64,
    pub low_water_bytes: u64,
    pub evicted_nodes: Vec<u64>,
    pub dropped_snapshots: Vec<u64>,
    pub entries: Vec<EvictionEntry>,
    pub remaining_over_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBreakdown {
    pub total_bytes: u64,
    pub delta_bytes: u64,
    pub snapshot_bytes: u64,
    pub node_count: usize,
    pub snapshot_count: usize,
    pub branch_label_count: usize,
    pub pinned_count: usize,
    pub utilization_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantViolation {
    pub code: String,
    pub node_id: Option<u64>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyAuditReport {
    pub valid: bool,
    pub node_count: usize,
    pub max_depth: u32,
    pub leaf_count: usize,
    pub branch_point_count: usize,
    pub reachable_from_root: usize,
    pub violations: Vec<InvariantViolation>,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone)]
pub struct UndoHistoryTree {
    config: UndoHistorySpecConfig,
    nodes: BTreeMap<u64, HistoryNode>,
    named_branches: BTreeMap<String, u64>,
    root_id: u64,
    head_id: u64,
    saved_node_id: Option<u64>,
    next_node_id: u64,
    next_snapshot_id: u64,
    next_group_id: u64,
    access_tick: u64,
    last_timestamp_ms: u64,
    open_transactions: Vec<OpenTransactionFrame>,
    last_eviction_report: Option<EvictionReport>,
}

impl UndoHistoryTree {
    pub fn new(
        config: UndoHistorySpecConfig,
        initial_state_digest: u64,
        root_snapshot_bytes: u64,
        created_at_ms: u64,
    ) -> Result<Self, UndoSpecError> {
        config.validate()?;
        if root_snapshot_bytes == 0 {
            return Err(UndoSpecError::InvalidSnapshot(
                "根节点全量快照字节数必须大于零".to_string(),
            ));
        }
        if root_snapshot_bytes > config.budget.hard_limit_bytes {
            return Err(UndoSpecError::MemoryBudgetExceeded {
                used_bytes: root_snapshot_bytes,
                hard_limit_bytes: config.budget.hard_limit_bytes,
            });
        }
        let root_id = 0;
        let root_snapshot = SnapshotRecord {
            snapshot_id: 1,
            node_id: root_id,
            kind: SnapshotKind::RootFull,
            state_digest: initial_state_digest,
            payload_bytes: root_snapshot_bytes,
            created_at_ms,
            last_accessed_tick: 1,
            pinned: true,
        };
        let root_node = HistoryNode {
            id: root_id,
            parent_id: None,
            children: BTreeSet::new(),
            preferred_child: None,
            kind: NodeKind::Root,
            label: "初始工程状态".to_string(),
            actions: Vec::new(),
            delta_bytes: 0,
            depth: 0,
            created_at_ms,
            updated_at_ms: created_at_ms,
            last_accessed_tick: 1,
            coalesce_count: 0,
            coalesce_span_ms: 0,
            coalesce_closed: true,
            pinned: true,
            saved_clean_point: true,
            snapshot: Some(root_snapshot),
            state_digest: initial_state_digest,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, root_node);
        Ok(Self {
            config,
            nodes,
            named_branches: BTreeMap::new(),
            root_id,
            head_id: root_id,
            saved_node_id: Some(root_id),
            next_node_id: 1,
            next_snapshot_id: 2,
            next_group_id: 1,
            access_tick: 1,
            last_timestamp_ms: created_at_ms,
            open_transactions: Vec::new(),
            last_eviction_report: None,
        })
    }

    pub fn config(&self) -> &UndoHistorySpecConfig {
        &self.config
    }

    pub fn root_id(&self) -> u64 {
        self.root_id
    }

    pub fn head_id(&self) -> u64 {
        self.head_id
    }

    pub fn saved_node_id(&self) -> Option<u64> {
        self.saved_node_id
    }

    pub fn is_dirty(&self) -> bool {
        self.saved_node_id != Some(self.head_id)
    }

    pub fn can_undo(&self) -> bool {
        self.open_transactions.is_empty() && self.head_id != self.root_id
    }

    pub fn can_redo(&self) -> bool {
        self.open_transactions.is_empty()
            && self
                .nodes
                .get(&self.head_id)
                .is_some_and(|n| !n.children.is_empty())
    }

    pub fn node(&self, node_id: u64) -> Option<&HistoryNode> {
        self.nodes.get(&node_id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn open_transaction_depth(&self) -> usize {
        self.open_transactions.len()
    }

    pub fn named_branches(&self) -> &BTreeMap<String, u64> {
        &self.named_branches
    }

    pub fn last_eviction_report(&self) -> Option<&EvictionReport> {
        self.last_eviction_report.as_ref()
    }

    fn advance_clock(&mut self, timestamp_ms: u64) -> Result<(), UndoSpecError> {
        if self.config.strict_monotonic_clock && timestamp_ms < self.last_timestamp_ms {
            return Err(UndoSpecError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                current_ms: timestamp_ms,
            });
        }
        if timestamp_ms > self.last_timestamp_ms {
            self.last_timestamp_ms = timestamp_ms;
        }
        Ok(())
    }

    fn bump_tick(&mut self) -> u64 {
        self.access_tick = self.access_tick.saturating_add(1);
        self.access_tick
    }

    pub fn seal_coalesce_window(&mut self) {
        if let Some(head) = self.nodes.get_mut(&self.head_id) {
            head.coalesce_closed = true;
        }
    }

    pub fn begin_transaction(
        &mut self,
        name: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<u64, UndoSpecError> {
        self.advance_clock(timestamp_ms)?;
        let title = name.into();
        if title.trim().is_empty() {
            return Err(UndoSpecError::InvalidOperation(
                "复合事务名称不能为空白字符串".to_string(),
            ));
        }
        if self.open_transactions.len() >= self.config.max_transaction_depth {
            return Err(UndoSpecError::TransactionDepthExceeded {
                max_depth: self.config.max_transaction_depth,
            });
        }
        self.seal_coalesce_window();
        let group_id = self.next_group_id;
        self.next_group_id = self.next_group_id.saturating_add(1);
        self.open_transactions.push(OpenTransactionFrame {
            group_id,
            name: title,
            started_at_ms: timestamp_ms,
            actions: Vec::new(),
            total_delta_bytes: 0,
        });
        Ok(group_id)
    }

    pub fn push_transaction_action(
        &mut self,
        action: ActionPayload,
        timestamp_ms: u64,
    ) -> Result<(), UndoSpecError> {
        action.validate()?;
        self.advance_clock(timestamp_ms)?;
        let frame = self
            .open_transactions
            .last_mut()
            .ok_or(UndoSpecError::NoActiveTransaction)?;
        frame.total_delta_bytes = frame.total_delta_bytes.saturating_add(action.delta_bytes);
        frame.actions.push(action);
        Ok(())
    }

    pub fn abort_transaction(&mut self) -> Result<usize, UndoSpecError> {
        self.open_transactions
            .pop()
            .map(|f| f.actions.len())
            .ok_or(UndoSpecError::NoActiveTransaction)
    }

    pub fn commit_transaction(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<CommitOutcome, UndoSpecError> {
        self.advance_clock(timestamp_ms)?;
        let frame = self
            .open_transactions
            .pop()
            .ok_or(UndoSpecError::NoActiveTransaction)?;
        if frame.actions.is_empty() {
            return Ok(CommitOutcome::EmptyTransactionSkipped);
        }
        if let Some(parent_frame) = self.open_transactions.last_mut() {
            parent_frame.total_delta_bytes = parent_frame
                .total_delta_bytes
                .saturating_add(frame.total_delta_bytes);
            parent_frame.actions.extend(frame.actions);
            return Ok(CommitOutcome::AppendedNode {
                node_id: self.head_id,
                forked_branch: false,
                checkpoint_created: false,
            });
        }
        let state_digest =
            compute_actions_state_digest(self.head_state_digest()?, &frame.actions, frame.group_id);
        self.append_new_node(
            NodeKind::CompoundAction,
            frame.name,
            frame.actions,
            frame.total_delta_bytes,
            frame.started_at_ms,
            timestamp_ms,
            true,
            state_digest,
        )
    }

    pub fn record_action(
        &mut self,
        action: ActionPayload,
        timestamp_ms: u64,
    ) -> Result<CommitOutcome, UndoSpecError> {
        action.validate()?;
        self.advance_clock(timestamp_ms)?;
        if !self.open_transactions.is_empty() {
            self.push_transaction_action(action, timestamp_ms)?;
            return Ok(CommitOutcome::AppendedNode {
                node_id: self.head_id,
                forked_branch: false,
                checkpoint_created: false,
            });
        }
        if self.can_coalesce_with_head(&action, timestamp_ms) {
            return self.coalesce_into_head(action, timestamp_ms);
        }
        let state_digest = compute_actions_state_digest(
            self.head_state_digest()?,
            core::slice::from_ref(&action),
            0,
        );
        let label = action.label.clone();
        let delta_bytes = action.delta_bytes;
        let closed = action.barrier || action.coalesce_key.is_none();
        self.append_new_node(
            NodeKind::SingleAction,
            label,
            vec![action],
            delta_bytes,
            timestamp_ms,
            timestamp_ms,
            closed,
            state_digest,
        )
    }

    fn head_state_digest(&self) -> Result<u64, UndoSpecError> {
        self.nodes
            .get(&self.head_id)
            .map(|n| n.state_digest)
            .ok_or(UndoSpecError::NodeNotFound(self.head_id))
    }

    fn can_coalesce_with_head(&self, incoming: &ActionPayload, timestamp_ms: u64) -> bool {
        if !self.config.coalesce.enabled || incoming.barrier {
            return false;
        }
        let Some(incoming_key) = &incoming.coalesce_key else {
            return false;
        };
        if !self
            .config
            .coalesce
            .allowed_domains
            .contains(&incoming_key.domain)
        {
            return false;
        }
        let Some(head) = self.nodes.get(&self.head_id) else {
            return false;
        };
        if head.id == self.root_id
            || !head.children.is_empty()
            || head.coalesce_closed
            || (self.config.coalesce.break_on_saved_point && head.saved_clean_point)
            || head.pinned
            || head.snapshot.is_some()
            || head.coalesce_count >= self.config.coalesce.max_merged_events
        {
            return false;
        }
        let Some(head_key) = head.active_coalesce_key() else {
            return false;
        };
        if (self.config.coalesce.break_on_domain_switch && head_key.domain != incoming_key.domain)
            || head_key != incoming_key
        {
            return false;
        }
        timestamp_ms.saturating_sub(head.updated_at_ms) <= self.config.coalesce.window_ms
            && timestamp_ms.saturating_sub(head.created_at_ms) <= self.config.coalesce.max_span_ms
    }

    fn coalesce_into_head(
        &mut self,
        incoming: ActionPayload,
        timestamp_ms: u64,
    ) -> Result<CommitOutcome, UndoSpecError> {
        let tick = self.bump_tick();
        let parent_digest = {
            let head = self
                .nodes
                .get(&self.head_id)
                .ok_or(UndoSpecError::NodeNotFound(self.head_id))?;
            match head.parent_id {
                Some(pid) => {
                    self.nodes
                        .get(&pid)
                        .ok_or(UndoSpecError::NodeNotFound(pid))?
                        .state_digest
                }
                None => head.state_digest,
            }
        };
        let head = self
            .nodes
            .get_mut(&self.head_id)
            .ok_or(UndoSpecError::NodeNotFound(self.head_id))?;
        let first = &mut head.actions[0];
        first.after_digest = incoming.after_digest;
        first.label = incoming.label.clone();
        first.delta_bytes = first.delta_bytes.max(incoming.delta_bytes);
        head.label = incoming.label;
        head.delta_bytes = first.delta_bytes;
        head.kind = NodeKind::CoalescedAction;
        head.updated_at_ms = timestamp_ms;
        head.last_accessed_tick = tick;
        head.coalesce_count = head.coalesce_count.saturating_add(1);
        head.coalesce_span_ms = timestamp_ms.saturating_sub(head.created_at_ms);
        head.state_digest = compute_actions_state_digest(
            parent_digest,
            &head.actions,
            u64::from(head.coalesce_count),
        );
        let outcome = CommitOutcome::CoalescedIntoHead {
            node_id: head.id,
            merged_count: head.coalesce_count,
            span_ms: head.coalesce_span_ms,
        };
        self.maybe_enforce_budget();
        Ok(outcome)
    }

    #[allow(clippy::too_many_arguments)]
    fn append_new_node(
        &mut self,
        kind: NodeKind,
        label: String,
        actions: Vec<ActionPayload>,
        delta_bytes: u64,
        created_at_ms: u64,
        updated_at_ms: u64,
        coalesce_closed: bool,
        state_digest: u64,
    ) -> Result<CommitOutcome, UndoSpecError> {
        let tick = self.bump_tick();
        let parent_id = self.head_id;
        let (parent_depth, forked_branch) = {
            let parent = self
                .nodes
                .get_mut(&parent_id)
                .ok_or(UndoSpecError::NodeNotFound(parent_id))?;
            parent.coalesce_closed = true;
            (parent.depth, !parent.children.is_empty())
        };
        let node_id = self.next_node_id;
        self.next_node_id = self.next_node_id.saturating_add(1);
        if self.nodes.contains_key(&node_id) {
            return Err(UndoSpecError::DuplicateNode(node_id));
        }
        self.nodes.insert(
            node_id,
            HistoryNode {
                id: node_id,
                parent_id: Some(parent_id),
                children: BTreeSet::new(),
                preferred_child: None,
                kind,
                label,
                actions,
                delta_bytes,
                depth: parent_depth.saturating_add(1),
                created_at_ms,
                updated_at_ms,
                last_accessed_tick: tick,
                coalesce_count: 1,
                coalesce_span_ms: 0,
                coalesce_closed,
                pinned: false,
                saved_clean_point: false,
                snapshot: None,
                state_digest,
            },
        );
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.insert(node_id);
            parent.preferred_child = Some(node_id);
            parent.last_accessed_tick = tick;
        }
        self.head_id = node_id;
        let checkpoint_created = self.maybe_create_auto_checkpoint(node_id, updated_at_ms)?;
        self.maybe_enforce_budget();
        let breakdown = self.memory_breakdown();
        if breakdown.total_bytes > self.config.budget.hard_limit_bytes {
            return Err(UndoSpecError::MemoryBudgetExceeded {
                used_bytes: breakdown.total_bytes,
                hard_limit_bytes: self.config.budget.hard_limit_bytes,
            });
        }
        Ok(CommitOutcome::AppendedNode {
            node_id,
            forked_branch,
            checkpoint_created,
        })
    }

    fn maybe_create_auto_checkpoint(
        &mut self,
        node_id: u64,
        timestamp_ms: u64,
    ) -> Result<bool, UndoSpecError> {
        let plan = self.plan_reconstruction(node_id)?;
        let trigger_kind = if (plan.replay_nodes.len() as u32)
            >= self.config.checkpoint.stride_nodes
        {
            Some(SnapshotKind::PeriodicFull)
        } else if plan.total_replay_delta_bytes >= self.config.checkpoint.max_cumulative_delta_bytes
        {
            Some(SnapshotKind::DeltaThresholdFull)
        } else if plan.estimated_cost_score >= self.config.checkpoint.max_replay_cost_score {
            Some(SnapshotKind::IncrementalCheckpoint)
        } else {
            None
        };
        if let Some(kind) = trigger_kind {
            let payload_bytes = self
                .config
                .checkpoint
                .estimated_snapshot_overhead_bytes
                .saturating_add(plan.total_replay_delta_bytes / 2);
            let _ = self.force_checkpoint(node_id, kind, payload_bytes, timestamp_ms)?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn force_checkpoint(
        &mut self,
        node_id: u64,
        kind: SnapshotKind,
        payload_bytes: u64,
        timestamp_ms: u64,
    ) -> Result<u64, UndoSpecError> {
        if payload_bytes == 0 {
            return Err(UndoSpecError::InvalidSnapshot(
                "检查点快照字节数必须大于零".to_string(),
            ));
        }
        self.advance_clock(timestamp_ms)?;
        let tick = self.bump_tick();
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let pinned_snap = kind == SnapshotKind::MilestonePinned || kind == SnapshotKind::RootFull;
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(UndoSpecError::NodeNotFound(node_id))?;
        node.snapshot = Some(SnapshotRecord {
            snapshot_id,
            node_id,
            kind,
            state_digest: node.state_digest,
            payload_bytes,
            created_at_ms: timestamp_ms,
            last_accessed_tick: tick,
            pinned: pinned_snap || node.pinned,
        });
        node.coalesce_closed = true;
        node.last_accessed_tick = tick;
        Ok(snapshot_id)
    }

    pub fn mark_saved_point(&mut self, timestamp_ms: u64) -> Result<u64, UndoSpecError> {
        if !self.open_transactions.is_empty() {
            return Err(UndoSpecError::ActiveTransactionBlocking(
                "标记工程保存点".to_string(),
            ));
        }
        self.advance_clock(timestamp_ms)?;
        if let Some(prev_saved) = self.saved_node_id {
            if let Some(prev_node) = self.nodes.get_mut(&prev_saved) {
                prev_node.saved_clean_point = false;
            }
        }
        let target_id = self.head_id;
        let node = self
            .nodes
            .get_mut(&target_id)
            .ok_or(UndoSpecError::NodeNotFound(target_id))?;
        node.saved_clean_point = true;
        node.coalesce_closed = true;
        let needs_snapshot = node.snapshot.is_none();
        if !needs_snapshot && self.config.checkpoint.auto_pin_saved_checkpoint {
            if let Some(ref mut snap) = node.snapshot {
                snap.pinned = true;
            }
        }
        self.saved_node_id = Some(target_id);
        if self.config.checkpoint.auto_pin_saved_checkpoint && needs_snapshot {
            let bytes = self.config.checkpoint.estimated_snapshot_overhead_bytes;
            let _ = self.force_checkpoint(
                target_id,
                SnapshotKind::MilestonePinned,
                bytes,
                timestamp_ms,
            )?;
        }
        Ok(target_id)
    }

    pub fn pin_node(&mut self, node_id: u64, pinned: bool) -> Result<(), UndoSpecError> {
        if node_id == self.root_id && !pinned {
            return Err(UndoSpecError::ProtectedNodeEviction(node_id));
        }
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(UndoSpecError::NodeNotFound(node_id))?;
        node.pinned = pinned;
        if pinned {
            node.coalesce_closed = true;
        }
        if let Some(ref mut snap) = node.snapshot {
            snap.pinned = pinned || snap.kind == SnapshotKind::RootFull;
        }
        Ok(())
    }

    pub fn create_branch_label(
        &mut self,
        name: impl Into<String>,
        node_id: u64,
    ) -> Result<(), UndoSpecError> {
        let branch_name = name.into();
        if branch_name.trim().is_empty() {
            return Err(UndoSpecError::InvalidOperation(
                "分支标签名称不能为空白字符串".to_string(),
            ));
        }
        if !self.nodes.contains_key(&node_id) {
            return Err(UndoSpecError::NodeNotFound(node_id));
        }
        if self.named_branches.contains_key(&branch_name) {
            return Err(UndoSpecError::DuplicateBranch(branch_name));
        }
        self.named_branches.insert(branch_name, node_id);
        Ok(())
    }

    pub fn delete_branch_label(&mut self, name: &str) -> Result<u64, UndoSpecError> {
        self.named_branches
            .remove(name)
            .ok_or_else(|| UndoSpecError::BranchNotFound(name.to_string()))
    }

    pub fn switch_branch(&mut self, name: &str) -> Result<NavigationPlan, UndoSpecError> {
        let target_id = *self
            .named_branches
            .get(name)
            .ok_or_else(|| UndoSpecError::BranchNotFound(name.to_string()))?;
        self.checkout_node(target_id)
    }

    pub fn undo(&mut self) -> Result<u64, UndoSpecError> {
        if !self.open_transactions.is_empty() {
            return Err(UndoSpecError::ActiveTransactionBlocking("撤销".to_string()));
        }
        let current_id = self.head_id;
        let parent_id = self
            .nodes
            .get(&current_id)
            .ok_or(UndoSpecError::NodeNotFound(current_id))?
            .parent_id
            .ok_or(UndoSpecError::AlreadyAtRoot)?;
        self.seal_coalesce_window();
        let tick = self.bump_tick();
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.preferred_child = Some(current_id);
            parent.last_accessed_tick = tick;
        }
        self.head_id = parent_id;
        Ok(parent_id)
    }

    pub fn redo(&mut self, explicit_child: Option<u64>) -> Result<u64, UndoSpecError> {
        if !self.open_transactions.is_empty() {
            return Err(UndoSpecError::ActiveTransactionBlocking("重做".to_string()));
        }
        let current_id = self.head_id;
        let next_id =
            {
                let head = self
                    .nodes
                    .get(&current_id)
                    .ok_or(UndoSpecError::NodeNotFound(current_id))?;
                if head.children.is_empty() {
                    return Err(UndoSpecError::NoRedoTarget {
                        node_id: current_id,
                    });
                }
                match explicit_child {
                    Some(cid) => {
                        if !head.children.contains(&cid) {
                            return Err(UndoSpecError::InvalidRedoChild {
                                parent_id: current_id,
                                child_id: cid,
                            });
                        }
                        cid
                    }
                    None => match head.preferred_child {
                        Some(pref) if head.children.contains(&pref) => pref,
                        _ => *head.children.iter().next_back().ok_or(
                            UndoSpecError::NoRedoTarget {
                                node_id: current_id,
                            },
                        )?,
                    },
                }
            };
        self.seal_coalesce_window();
        let tick = self.bump_tick();
        if let Some(head) = self.nodes.get_mut(&current_id) {
            head.preferred_child = Some(next_id);
            head.last_accessed_tick = tick;
        }
        if let Some(child) = self.nodes.get_mut(&next_id) {
            child.last_accessed_tick = tick;
        }
        self.head_id = next_id;
        Ok(next_id)
    }

    pub fn checkout_node(&mut self, target_id: u64) -> Result<NavigationPlan, UndoSpecError> {
        if !self.open_transactions.is_empty() {
            return Err(UndoSpecError::ActiveTransactionBlocking(
                "切换历史节点".to_string(),
            ));
        }
        let plan = self.plan_navigation(self.head_id, target_id)?;
        self.seal_coalesce_window();
        let tick = self.bump_tick();
        let mut cursor = plan.lca_node;
        for &child_id in &plan.redo_steps {
            if let Some(node) = self.nodes.get_mut(&cursor) {
                node.preferred_child = Some(child_id);
                node.last_accessed_tick = tick;
            }
            cursor = child_id;
        }
        if let Some(target) = self.nodes.get_mut(&target_id) {
            target.last_accessed_tick = tick;
            if let Some(ref mut snap) = target.snapshot {
                snap.last_accessed_tick = tick;
            }
        }
        self.head_id = target_id;
        Ok(plan)
    }

    pub fn path_to_root(&self, node_id: u64) -> Result<Vec<u64>, UndoSpecError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(UndoSpecError::NodeNotFound(node_id));
        }
        let mut path = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(node_id);
        while let Some(cid) = current {
            if !visited.insert(cid) {
                return Err(UndoSpecError::CycleDetected { node_id: cid });
            }
            path.push(cid);
            current = self
                .nodes
                .get(&cid)
                .ok_or(UndoSpecError::NodeNotFound(cid))?
                .parent_id;
        }
        Ok(path)
    }

    pub fn find_lca(&self, a: u64, b: u64) -> Result<u64, UndoSpecError> {
        let ancestors_a: BTreeSet<u64> = self.path_to_root(a)?.into_iter().collect();
        for node_id in self.path_to_root(b)? {
            if ancestors_a.contains(&node_id) {
                return Ok(node_id);
            }
        }
        Err(UndoSpecError::OrphanNode {
            node_id: b,
            parent_id: self.root_id,
        })
    }

    pub fn plan_navigation(
        &self,
        from_id: u64,
        to_id: u64,
    ) -> Result<NavigationPlan, UndoSpecError> {
        let lca = self.find_lca(from_id, to_id)?;
        let mut undo_steps = Vec::new();
        let mut cursor = from_id;
        while cursor != lca {
            undo_steps.push(cursor);
            cursor = self
                .nodes
                .get(&cursor)
                .ok_or(UndoSpecError::NodeNotFound(cursor))?
                .parent_id
                .ok_or(UndoSpecError::OrphanNode {
                    node_id: cursor,
                    parent_id: lca,
                })?;
        }
        let mut redo_steps = Vec::new();
        let mut cursor_to = to_id;
        while cursor_to != lca {
            redo_steps.push(cursor_to);
            cursor_to = self
                .nodes
                .get(&cursor_to)
                .ok_or(UndoSpecError::NodeNotFound(cursor_to))?
                .parent_id
                .ok_or(UndoSpecError::OrphanNode {
                    node_id: cursor_to,
                    parent_id: lca,
                })?;
        }
        redo_steps.reverse();
        let total_hops = undo_steps.len().saturating_add(redo_steps.len());
        Ok(NavigationPlan {
            from_node: from_id,
            to_node: to_id,
            lca_node: lca,
            undo_steps,
            redo_steps,
            total_hops,
        })
    }

    pub fn plan_reconstruction(&self, target_id: u64) -> Result<ReconstructionPlan, UndoSpecError> {
        let mut replay_nodes = Vec::new();
        let mut total_replay_delta_bytes: u64 = 0;
        let mut estimated_cost_score: u64 = 0;
        for cid in self.path_to_root(target_id)? {
            let node = self
                .nodes
                .get(&cid)
                .ok_or(UndoSpecError::NodeNotFound(cid))?;
            if let Some(ref snap) = node.snapshot {
                replay_nodes.reverse();
                return Ok(ReconstructionPlan {
                    target_node: target_id,
                    base_snapshot_node: cid,
                    base_snapshot_id: snap.snapshot_id,
                    replay_nodes,
                    total_replay_delta_bytes,
                    estimated_cost_score,
                });
            }
            replay_nodes.push(cid);
            total_replay_delta_bytes = total_replay_delta_bytes.saturating_add(node.delta_bytes);
            let step_weight = match node.kind {
                NodeKind::Root => 0,
                NodeKind::SingleAction => 1,
                NodeKind::CoalescedAction => 2,
                NodeKind::CompoundAction => (node.actions.len() as u64).max(2),
            };
            estimated_cost_score = estimated_cost_score.saturating_add(step_weight);
        }
        Err(UndoSpecError::InvalidSnapshot(format!(
            "节点 {} 沿祖先链回溯至根节点未找到任何可用检查点快照",
            target_id
        )))
    }

    pub fn memory_breakdown(&self) -> MemoryBreakdown {
        let mut delta_bytes: u64 = 0;
        let mut snapshot_bytes: u64 = 0;
        let mut snapshot_count: usize = 0;
        let mut pinned_count: usize = 0;
        for node in self.nodes.values() {
            delta_bytes = delta_bytes.saturating_add(node.delta_bytes);
            if let Some(ref snap) = node.snapshot {
                snapshot_bytes = snapshot_bytes.saturating_add(snap.payload_bytes);
                snapshot_count = snapshot_count.saturating_add(1);
            }
            if node.pinned {
                pinned_count = pinned_count.saturating_add(1);
            }
        }
        let total_bytes = delta_bytes.saturating_add(snapshot_bytes);
        let util_u64 = total_bytes
            .saturating_mul(BPS_SCALE)
            .checked_div(self.config.budget.hard_limit_bytes)
            .map_or(10_000, |v| v.min(u64::from(u16::MAX)));
        MemoryBreakdown {
            total_bytes,
            delta_bytes,
            snapshot_bytes,
            node_count: self.nodes.len(),
            snapshot_count,
            branch_label_count: self.named_branches.len(),
            pinned_count,
            utilization_bps: util_u64 as u16,
        }
    }

    fn maybe_enforce_budget(&mut self) {
        let breakdown = self.memory_breakdown();
        if breakdown.total_bytes >= self.config.budget.high_water_bytes()
            || self.nodes.len() > self.config.budget.max_total_nodes
        {
            let report = self.enforce_memory_budget();
            self.last_eviction_report = Some(report);
        }
    }

    fn protect_spine(&self, tip_id: u64, protected: &mut BTreeSet<u64>) {
        if let Ok(spine) = self.path_to_root(tip_id) {
            protected.extend(spine);
        }
    }

    fn compute_protected_nodes(&self) -> BTreeSet<u64> {
        let mut protected = BTreeSet::new();
        protected.insert(self.root_id);
        self.protect_spine(self.head_id, &mut protected);
        if let Some(saved_id) = self.saved_node_id {
            self.protect_spine(saved_id, &mut protected);
        }
        if self.config.budget.protect_pinned_nodes {
            let pinned_ids: Vec<u64> = self
                .nodes
                .values()
                .filter(|n| n.pinned)
                .map(|n| n.id)
                .collect();
            for pid in pinned_ids {
                self.protect_spine(pid, &mut protected);
            }
        }
        for &branch_tip in self.named_branches.values() {
            self.protect_spine(branch_tip, &mut protected);
        }
        protected
    }

    fn compute_protected_snapshots(&self) -> BTreeSet<u64> {
        let mut protected = BTreeSet::new();
        protected.insert(self.root_id);
        if self.config.budget.protect_active_branch_checkpoints {
            if let Ok(plan) = self.plan_reconstruction(self.head_id) {
                protected.insert(plan.base_snapshot_node);
            }
        }
        for node in self.nodes.values() {
            if let Some(ref snap) = node.snapshot {
                if snap.pinned || snap.kind == SnapshotKind::RootFull {
                    protected.insert(node.id);
                }
            }
        }
        protected
    }

    pub fn enforce_memory_budget(&mut self) -> EvictionReport {
        let high_water = self.config.budget.high_water_bytes();
        let low_water = self.config.budget.low_water_bytes();
        let initial_bytes = self.memory_breakdown().total_bytes;
        let over_node_cap = self.nodes.len() > self.config.budget.max_total_nodes;
        if initial_bytes < high_water && !over_node_cap {
            return EvictionReport {
                triggered: false,
                initial_bytes,
                final_bytes: initial_bytes,
                high_water_bytes: high_water,
                low_water_bytes: low_water,
                evicted_nodes: Vec::new(),
                dropped_snapshots: Vec::new(),
                entries: Vec::new(),
                remaining_over_budget: false,
            };
        }
        let mut evicted_nodes = Vec::new();
        let mut dropped_snapshots = Vec::new();
        let mut entries = Vec::new();
        let mut current_bytes = initial_bytes;

        let protected_snaps = self.compute_protected_snapshots();
        let mut cold_snaps: Vec<(u64, u64, u64)> = self
            .nodes
            .values()
            .filter_map(|node| {
                let snap = node.snapshot.as_ref()?;
                if protected_snaps.contains(&node.id) {
                    return None;
                }
                Some((snap.last_accessed_tick, node.id, snap.payload_bytes))
            })
            .collect();
        cold_snaps.sort_by_key(|&(tick, id, _)| (tick, id));

        for (tick, node_id, snap_bytes) in cold_snaps {
            if current_bytes <= low_water {
                break;
            }
            if let Some(node) = self.nodes.get_mut(&node_id) {
                if node.snapshot.take().is_some() {
                    current_bytes = current_bytes.saturating_sub(snap_bytes);
                    dropped_snapshots.push(node_id);
                    entries.push(EvictionEntry {
                        node_id,
                        kind: EvictionActionKind::DroppedColdSnapshot,
                        freed_bytes: snap_bytes,
                        last_accessed_tick: tick,
                        reason: "冷分支检查点快照降级释放以回落至低水位".to_string(),
                    });
                }
            }
        }

        let protected_nodes = self.compute_protected_nodes();
        while current_bytes > low_water || self.nodes.len() > self.config.budget.max_total_nodes {
            let victim = self
                .nodes
                .values()
                .filter(|node| node.children.is_empty() && !protected_nodes.contains(&node.id))
                .min_by_key(|node| (node.last_accessed_tick, node.id))
                .map(|node| {
                    (
                        node.id,
                        node.parent_id,
                        node.total_bytes(),
                        node.last_accessed_tick,
                    )
                });
            let Some((victim_id, parent_opt, freed_bytes, tick)) = victim else {
                break;
            };
            self.nodes.remove(&victim_id);
            if let Some(pid) = parent_opt {
                if let Some(parent) = self.nodes.get_mut(&pid) {
                    parent.children.remove(&victim_id);
                    if parent.preferred_child == Some(victim_id) {
                        parent.preferred_child = parent.children.iter().next_back().copied();
                    }
                }
            }
            current_bytes = current_bytes.saturating_sub(freed_bytes);
            evicted_nodes.push(victim_id);
            entries.push(EvictionEntry {
                node_id: victim_id,
                kind: EvictionActionKind::PrunedColdLeafNode,
                freed_bytes,
                last_accessed_tick: tick,
                reason: "冷分支叶子节点按最近最少使用顺序裁剪".to_string(),
            });
        }

        let final_bytes = self.memory_breakdown().total_bytes;
        EvictionReport {
            triggered: true,
            initial_bytes,
            final_bytes,
            high_water_bytes: high_water,
            low_water_bytes: low_water,
            evicted_nodes,
            dropped_snapshots,
            entries,
            remaining_over_budget: final_bytes > self.config.budget.hard_limit_bytes
                || self.nodes.len() > self.config.budget.max_total_nodes,
        }
    }

    pub fn audit_invariants(&self) -> TopologyAuditReport {
        let mut violations = Vec::new();
        let mut push_v = |code: &str, node_id: Option<u64>, detail: String| {
            violations.push(InvariantViolation {
                code: code.to_string(),
                node_id,
                detail,
            });
        };

        match self.nodes.get(&self.root_id) {
            None => push_v(
                "MISSING_ROOT",
                Some(self.root_id),
                "历史树缺失根节点".to_string(),
            ),
            Some(root) => {
                if root.parent_id.is_some() {
                    push_v(
                        "ROOT_HAS_PARENT",
                        Some(self.root_id),
                        "根节点不应存在父节点引用".to_string(),
                    );
                }
                if root.snapshot.is_none() {
                    push_v(
                        "ROOT_MISSING_SNAPSHOT",
                        Some(self.root_id),
                        "根节点缺失基础全量快照".to_string(),
                    );
                }
            }
        }
        if !self.nodes.contains_key(&self.head_id) {
            push_v(
                "DANGLING_HEAD",
                Some(self.head_id),
                "当前活动游标指向不存在的历史节点".to_string(),
            );
        }
        for (branch_name, &tip_id) in &self.named_branches {
            if !self.nodes.contains_key(&tip_id) {
                push_v(
                    "DANGLING_BRANCH",
                    Some(tip_id),
                    format!("分支标签「{}」指向不存在的节点 {}", branch_name, tip_id),
                );
            }
        }

        let mut max_depth: u32 = 0;
        let mut leaf_count: usize = 0;
        let mut branch_point_count: usize = 0;

        for (&nid, node) in &self.nodes {
            max_depth = max_depth.max(node.depth);
            if node.children.is_empty() {
                leaf_count = leaf_count.saturating_add(1);
            }
            if node.children.len() > 1 {
                branch_point_count = branch_point_count.saturating_add(1);
            }
            if let Some(pid) = node.parent_id {
                match self.nodes.get(&pid) {
                    Some(parent) => {
                        if !parent.children.contains(&nid) {
                            push_v(
                                "ASYMMETRIC_PARENT_EDGE",
                                Some(nid),
                                format!("节点 {} 的父节点 {} 未在子节点集合中登记该节点", nid, pid),
                            );
                        }
                        if node.depth != parent.depth.saturating_add(1) {
                            push_v(
                                "DEPTH_MISMATCH",
                                Some(nid),
                                format!(
                                    "节点 {} 深度 {} 与父节点深度 {} 不连续",
                                    nid, node.depth, parent.depth
                                ),
                            );
                        }
                    }
                    None => push_v(
                        "ORPHAN_NODE",
                        Some(nid),
                        format!("节点 {} 引用了不存在的父节点 {}", nid, pid),
                    ),
                }
            } else if nid != self.root_id {
                push_v(
                    "MULTIPLE_ROOTS",
                    Some(nid),
                    format!("非根节点 {} 缺少父节点引用", nid),
                );
            }
            for &cid in &node.children {
                match self.nodes.get(&cid) {
                    Some(child) if child.parent_id != Some(nid) => push_v(
                        "ASYMMETRIC_CHILD_EDGE",
                        Some(cid),
                        format!("子节点 {} 的父引用与父节点 {} 不一致", cid, nid),
                    ),
                    Some(_) => {}
                    None => push_v(
                        "DANGLING_CHILD",
                        Some(cid),
                        format!("节点 {} 引用了不存在的子节点 {}", nid, cid),
                    ),
                }
            }
            if let Some(pref) = node.preferred_child {
                if !node.children.contains(&pref) {
                    push_v(
                        "INVALID_PREFERRED_CHILD",
                        Some(nid),
                        format!("节点 {} 的首选重做子节点 {} 不在子节点集合内", nid, pref),
                    );
                }
            }
        }

        let mut reachable = BTreeSet::new();
        let mut stack = vec![self.root_id];
        while let Some(curr) = stack.pop() {
            if !reachable.insert(curr) {
                push_v(
                    "CYCLE_OR_SHARED_CHILD",
                    Some(curr),
                    format!("从根节点遍历时重复访问节点 {}", curr),
                );
                continue;
            }
            if let Some(node) = self.nodes.get(&curr) {
                stack.extend(node.children.iter().copied());
            }
        }
        if reachable.len() != self.nodes.len() {
            push_v(
                "UNREACHABLE_NODES",
                None,
                format!(
                    "存在不可达孤立节点：总节点 {}，根可达 {}",
                    self.nodes.len(),
                    reachable.len()
                ),
            );
        }
        let breakdown = self.memory_breakdown();
        if breakdown.total_bytes > self.config.budget.hard_limit_bytes {
            push_v(
                "OVER_HARD_MEMORY_BUDGET",
                None,
                format!(
                    "内存占用 {} 字节超出硬上限 {} 字节",
                    breakdown.total_bytes, self.config.budget.hard_limit_bytes
                ),
            );
        }

        let fingerprint_fnv1a = self.deterministic_fingerprint();
        TopologyAuditReport {
            valid: violations.is_empty(),
            node_count: self.nodes.len(),
            max_depth,
            leaf_count,
            branch_point_count,
            reachable_from_root: reachable.len(),
            violations,
            fingerprint_fnv1a,
        }
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash = fnv1a_u64(FNV_OFFSET_BASIS, self.root_id);
        hash = fnv1a_u64(hash, self.head_id);
        hash = fnv1a_u64(hash, self.saved_node_id.map_or(u64::MAX, |v| v));
        hash = fnv1a_u64(hash, self.nodes.len() as u64);
        for (&nid, node) in &self.nodes {
            hash = fnv1a_u64(hash, nid);
            hash = fnv1a_u64(hash, node.parent_id.map_or(u64::MAX, |v| v));
            hash = fnv1a_u64(hash, u64::from(node.kind.as_code()));
            hash = fnv1a_u64(hash, node.delta_bytes);
            hash = fnv1a_u64(hash, node.state_digest);
            hash = fnv1a_u64(hash, u64::from(node.coalesce_count));
            hash = fnv1a_u64(hash, u64::from(node.pinned));
            hash = fnv1a_u64(hash, u64::from(node.saved_clean_point));
            hash = fnv1a_bytes(hash, node.label.as_bytes());
            if let Some(ref snap) = node.snapshot {
                hash = fnv1a_u64(hash, snap.snapshot_id);
                hash = fnv1a_u64(hash, u64::from(snap.kind.as_code()));
                hash = fnv1a_u64(hash, snap.payload_bytes);
            }
            for &cid in &node.children {
                hash = fnv1a_u64(hash, cid);
            }
        }
        for (name, &tip_id) in &self.named_branches {
            hash = fnv1a_bytes(hash, name.as_bytes());
            hash = fnv1a_u64(hash, tip_id);
        }
        hash
    }

    pub fn render_summary_snapshot(&self) -> String {
        let breakdown = self.memory_breakdown();
        let audit = self.audit_invariants();
        let mut out = format!(
            "节点总数={} 活动游标={} 保存点={:?} 总内存={}B(增量={}B,快照={}B) 利用率={}bps 拓扑有效={} 指纹={:#018x}",
            breakdown.node_count,
            self.head_id,
            self.saved_node_id,
            breakdown.total_bytes,
            breakdown.delta_bytes,
            breakdown.snapshot_bytes,
            breakdown.utilization_bps,
            audit.valid,
            audit.fingerprint_fnv1a
        );
        if !self.named_branches.is_empty() {
            out.push_str(" 分支=[");
            for (idx, (name, tip)) in self.named_branches.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{}:{}", name, tip));
            }
            out.push(']');
        }
        out
    }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn compute_actions_state_digest(parent_digest: u64, actions: &[ActionPayload], salt: u64) -> u64 {
    let mut hash = fnv1a_u64(FNV_OFFSET_BASIS, parent_digest);
    hash = fnv1a_u64(hash, salt);
    for action in actions {
        hash = fnv1a_u64(hash, u64::from(action.domain.as_code()));
        hash = fnv1a_u64(hash, action.target_id);
        hash = fnv1a_u64(hash, u64::from(action.parameter_id));
        hash = fnv1a_u64(hash, action.before_digest);
        hash = fnv1a_u64(hash, action.after_digest);
        hash = fnv1a_u64(hash, action.delta_bytes);
        hash = fnv1a_bytes(hash, action.label.as_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
