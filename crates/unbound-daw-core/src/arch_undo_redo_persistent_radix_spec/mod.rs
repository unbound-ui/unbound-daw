use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_KEY_LEN: usize = 256;
const MAX_VALUE_BYTES: usize = 1_048_576;
const NODE_OVERHEAD_BYTES: usize = 64;
const CHILD_SLOT_BYTES: usize = 16;
const DEFAULT_HIGH_WATERMARK_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_LOW_WATERMARK_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_HARD_LIMIT_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_MIN_RETAINED_ANCESTORS: usize = 8;
const DEFAULT_COALESCE_WINDOW_MS: u64 = 500;
const DEFAULT_BRANCH_NAME: &str = "main";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VersionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentHash(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityDomain {
    Track,
    Clip,
    Automation,
    Mixer,
    Plugin,
    Transport,
    Marker,
    ProjectMeta,
}

impl EntityDomain {
    pub fn domain_byte(self) -> u8 {
        match self {
            Self::Track => 1,
            Self::Clip => 2,
            Self::Automation => 3,
            Self::Mixer => 4,
            Self::Plugin => 5,
            Self::Transport => 6,
            Self::Marker => 7,
            Self::ProjectMeta => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "轨道",
            Self::Clip => "片段",
            Self::Automation => "自动化",
            Self::Mixer => "混音器",
            Self::Plugin => "插件",
            Self::Transport => "走带",
            Self::Marker => "标记",
            Self::ProjectMeta => "工程元信息",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotKey {
    pub domain: EntityDomain,
    pub path: String,
}

impl SnapshotKey {
    pub fn new(domain: EntityDomain, path: impl Into<String>) -> Result<Self, RadixUndoError> {
        let path_str = path.into();
        if path_str.is_empty() {
            return Err(RadixUndoError::EmptyKey);
        }
        if path_str.len() > MAX_KEY_LEN {
            return Err(RadixUndoError::KeyTooLong {
                len: path_str.len(),
                max: MAX_KEY_LEN,
            });
        }
        Ok(Self {
            domain,
            path: path_str,
        })
    }

    pub fn encode_bytes(&self) -> Vec<u8> {
        let path_bytes = self.path.as_bytes();
        let mut out = Vec::with_capacity(1 + path_bytes.len());
        out.push(self.domain.domain_byte());
        out.extend_from_slice(path_bytes);
        out
    }

    pub fn estimated_bytes(&self) -> usize {
        1 + self.path.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotValue {
    Bytes(Vec<u8>),
    ScalarI64(i64),
    ScalarF64Bits(u64),
    Text(String),
    Bool(bool),
}

impl SnapshotValue {
    pub fn from_f64(value: f64) -> Result<Self, RadixUndoError> {
        if !value.is_finite() {
            return Err(RadixUndoError::InvalidConfig {
                reason: String::from("浮点快照值必须为有限数值，拒绝非数值或无穷大"),
            });
        }
        let normalized = if value == 0.0 { 0.0 } else { value };
        Ok(Self::ScalarF64Bits(normalized.to_bits()))
    }

    pub fn validate(&self) -> Result<(), RadixUndoError> {
        let byte_len = self.payload_len();
        if byte_len > MAX_VALUE_BYTES {
            return Err(RadixUndoError::ValueTooLarge {
                len: byte_len,
                max: MAX_VALUE_BYTES,
            });
        }
        Ok(())
    }

    pub fn payload_len(&self) -> usize {
        match self {
            Self::Bytes(data) => data.len(),
            Self::ScalarI64(_) => 8,
            Self::ScalarF64Bits(_) => 8,
            Self::Text(text) => text.len(),
            Self::Bool(_) => 1,
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        16 + self.payload_len()
    }

    pub fn content_hash(&self) -> ContentHash {
        let mut h = FNV_OFFSET_BASIS;
        match self {
            Self::Bytes(data) => {
                h = fnv_byte(h, 0x11);
                h = fnv_u64(h, data.len() as u64);
                h = fnv_bytes(h, data);
            }
            Self::ScalarI64(v) => {
                h = fnv_byte(h, 0x22);
                h = fnv_bytes(h, &v.to_le_bytes());
            }
            Self::ScalarF64Bits(bits) => {
                h = fnv_byte(h, 0x33);
                h = fnv_bytes(h, &bits.to_le_bytes());
            }
            Self::Text(text) => {
                h = fnv_byte(h, 0x44);
                h = fnv_u64(h, text.len() as u64);
                h = fnv_bytes(h, text.as_bytes());
            }
            Self::Bool(flag) => {
                h = fnv_byte(h, 0x55);
                h = fnv_byte(h, if *flag { 1 } else { 0 });
            }
        }
        ContentHash(h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorCategory {
    Validation,
    NotFound,
    HistoryNavigation,
    BudgetExceeded,
    IntegrityViolation,
    TransactionState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RadixUndoError {
    EmptyKey,
    KeyTooLong {
        len: usize,
        max: usize,
    },
    ValueTooLarge {
        len: usize,
        max: usize,
    },
    InvalidConfig {
        reason: String,
    },
    VersionNotFound {
        version_id: VersionId,
    },
    BranchNotFound {
        name: String,
    },
    BranchAlreadyExists {
        name: String,
    },
    InvalidBranchName {
        name: String,
    },
    CannotDeleteActiveBranch {
        name: String,
    },
    CannotUndoAtRoot {
        version_id: VersionId,
    },
    CannotRedoAtHead {
        version_id: VersionId,
    },
    AmbiguousRedoBranch {
        version_id: VersionId,
        child_count: usize,
    },
    InvalidRedoChild {
        parent_id: VersionId,
        child_id: VersionId,
    },
    NodeNotFound {
        node_id: NodeId,
    },
    HashMismatch {
        version_id: VersionId,
        expected: ContentHash,
        actual: ContentHash,
    },
    RefCountMismatch {
        node_id: NodeId,
        expected: usize,
        actual: usize,
    },
    MemoryBudgetExceeded {
        required_bytes: usize,
        limit_bytes: usize,
    },
    ActiveTransactionAlreadyOpen {
        transaction_id: u64,
    },
    NoActiveTransaction,
    TimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    CorruptedHistoryDag {
        detail: String,
    },
}

impl RadixUndoError {
    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::EmptyKey
            | Self::KeyTooLong { .. }
            | Self::ValueTooLarge { .. }
            | Self::InvalidConfig { .. }
            | Self::InvalidBranchName { .. }
            | Self::TimestampRegression { .. } => ErrorCategory::Validation,
            Self::VersionNotFound { .. }
            | Self::BranchNotFound { .. }
            | Self::NodeNotFound { .. } => ErrorCategory::NotFound,
            Self::BranchAlreadyExists { .. }
            | Self::CannotDeleteActiveBranch { .. }
            | Self::CannotUndoAtRoot { .. }
            | Self::CannotRedoAtHead { .. }
            | Self::AmbiguousRedoBranch { .. }
            | Self::InvalidRedoChild { .. } => ErrorCategory::HistoryNavigation,
            Self::MemoryBudgetExceeded { .. } => ErrorCategory::BudgetExceeded,
            Self::HashMismatch { .. }
            | Self::RefCountMismatch { .. }
            | Self::CorruptedHistoryDag { .. } => ErrorCategory::IntegrityViolation,
            Self::ActiveTransactionAlreadyOpen { .. } | Self::NoActiveTransaction => {
                ErrorCategory::TransactionState
            }
        }
    }

    pub fn is_recoverable(&self) -> bool {
        !matches!(self.category(), ErrorCategory::IntegrityViolation)
    }
}

impl fmt::Display for RadixUndoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyKey => write!(f, "快照键路径不能为空"),
            Self::KeyTooLong { len, max } => {
                write!(f, "快照键路径长度 {} 超过最大允许上限 {}", len, max)
            }
            Self::ValueTooLarge { len, max } => {
                write!(
                    f,
                    "快照值载荷大小 {} 字节超过最大允许上限 {} 字节",
                    len, max
                )
            }
            Self::InvalidConfig { reason } => write!(f, "配置参数无效：{}", reason),
            Self::VersionNotFound { version_id } => {
                write!(f, "未找到指定历史版本 {}", version_id.0)
            }
            Self::BranchNotFound { name } => write!(f, "未找到指定历史分支「{}」", name),
            Self::BranchAlreadyExists { name } => write!(f, "历史分支「{}」已存在", name),
            Self::InvalidBranchName { name } => {
                write!(f, "历史分支名称「{}」不合法，不能为空或包含空白字符", name)
            }
            Self::CannotDeleteActiveBranch { name } => {
                write!(f, "无法删除当前活跃的历史分支「{}」", name)
            }
            Self::CannotUndoAtRoot { version_id } => {
                write!(f, "当前已位于初始根版本 {}，无法继续撤销", version_id.0)
            }
            Self::CannotRedoAtHead { version_id } => {
                write!(f, "当前版本 {} 没有可重做的子版本", version_id.0)
            }
            Self::AmbiguousRedoBranch {
                version_id,
                child_count,
            } => write!(
                f,
                "版本 {} 存在 {} 个重做分支，严格模式下必须显式指定目标子版本",
                version_id.0, child_count
            ),
            Self::InvalidRedoChild {
                parent_id,
                child_id,
            } => write!(
                f,
                "版本 {} 不是当前版本 {} 的直接子版本，无法重做",
                child_id.0, parent_id.0
            ),
            Self::NodeNotFound { node_id } => {
                write!(f, "基数树节点池中缺失节点 {}", node_id.0)
            }
            Self::HashMismatch {
                version_id,
                expected,
                actual,
            } => write!(
                f,
                "版本 {} 根哈希校验不一致：期望 {:016x}，实际 {:016x}",
                version_id.0, expected.0, actual.0
            ),
            Self::RefCountMismatch {
                node_id,
                expected,
                actual,
            } => write!(
                f,
                "节点 {} 引用计数不一致：期望 {}，实际 {}",
                node_id.0, expected, actual
            ),
            Self::MemoryBudgetExceeded {
                required_bytes,
                limit_bytes,
            } => write!(
                f,
                "执行裁剪后内存占用 {} 字节仍超过硬上限 {} 字节",
                required_bytes, limit_bytes
            ),
            Self::ActiveTransactionAlreadyOpen { transaction_id } => {
                write!(f, "已存在未提交的活动事务 {}，禁止嵌套开启", transaction_id)
            }
            Self::NoActiveTransaction => write!(f, "当前不存在活动事务，无法执行提交或回滚"),
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "提交时间戳回退：当前 {} 毫秒早于先前 {} 毫秒",
                current_ms, previous_ms
            ),
            Self::CorruptedHistoryDag { detail } => {
                write!(f, "历史版本有向无环图完整性受损：{}", detail)
            }
        }
    }
}

impl Error for RadixUndoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalescePolicy {
    Never,
    SameGroupWithinWindow { window_ms: u64 },
    SameKeyWithinWindow { window_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedoStrategy {
    PreferredChild,
    LatestChild,
    StrictSingleChild,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetConfig {
    pub high_watermark_bytes: usize,
    pub low_watermark_bytes: usize,
    pub hard_limit_bytes: usize,
    pub min_retained_ancestors: usize,
    pub auto_gc_on_commit: bool,
}

impl MemoryBudgetConfig {
    pub fn default_config() -> Self {
        Self {
            high_watermark_bytes: DEFAULT_HIGH_WATERMARK_BYTES,
            low_watermark_bytes: DEFAULT_LOW_WATERMARK_BYTES,
            hard_limit_bytes: DEFAULT_HARD_LIMIT_BYTES,
            min_retained_ancestors: DEFAULT_MIN_RETAINED_ANCESTORS,
            auto_gc_on_commit: true,
        }
    }

    pub fn validate(&self) -> Result<(), RadixUndoError> {
        if self.low_watermark_bytes == 0 {
            return Err(RadixUndoError::InvalidConfig {
                reason: String::from("低水位线字节数必须大于 0"),
            });
        }
        if self.low_watermark_bytes > self.high_watermark_bytes {
            return Err(RadixUndoError::InvalidConfig {
                reason: String::from("低水位线不得高于高水位线"),
            });
        }
        if self.high_watermark_bytes > self.hard_limit_bytes {
            return Err(RadixUndoError::InvalidConfig {
                reason: String::from("高水位线不得高于硬上限"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadixUndoConfig {
    pub budget: MemoryBudgetConfig,
    pub coalesce_policy: CoalescePolicy,
    pub redo_strategy: RedoStrategy,
    pub enforce_monotonic_timestamps: bool,
}

impl RadixUndoConfig {
    pub fn default_config() -> Self {
        Self {
            budget: MemoryBudgetConfig::default_config(),
            coalesce_policy: CoalescePolicy::SameGroupWithinWindow {
                window_ms: DEFAULT_COALESCE_WINDOW_MS,
            },
            redo_strategy: RedoStrategy::PreferredChild,
            enforce_monotonic_timestamps: true,
        }
    }

    pub fn validate(&self) -> Result<(), RadixUndoError> {
        self.budget.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOp {
    Put {
        key: SnapshotKey,
        value: SnapshotValue,
    },
    Remove {
        key: SnapshotKey,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitMetadata {
    pub label: String,
    pub domain: EntityDomain,
    pub coalesce_group: Option<String>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionNode {
    pub id: VersionId,
    pub parent: Option<VersionId>,
    pub children: Vec<VersionId>,
    pub preferred_child: Option<VersionId>,
    pub root_node: Option<NodeId>,
    pub root_hash: ContentHash,
    pub entry_count: usize,
    pub metadata: CommitMetadata,
    pub coalesced_count: u32,
    pub pinned: bool,
    pub touched_keys: BTreeSet<SnapshotKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchRecord {
    pub name: String,
    pub head: VersionId,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffChangeKind {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    pub key: SnapshotKey,
    pub kind: DiffChangeKind,
    pub before_hash: Option<ContentHash>,
    pub after_hash: Option<ContentHash>,
    pub before_bytes: usize,
    pub after_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDiffSummary {
    pub from_version: VersionId,
    pub to_version: VersionId,
    pub added_count: usize,
    pub modified_count: usize,
    pub removed_count: usize,
    pub unchanged_shared_nodes: usize,
    pub net_bytes_delta: isize,
    pub domain_breakdown: BTreeMap<EntityDomain, usize>,
    pub entries: Vec<DiffEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharingStats {
    pub total_live_nodes: usize,
    pub shared_nodes: usize,
    pub unique_nodes: usize,
    pub total_logical_entries: usize,
    pub total_physical_bytes: usize,
    pub total_logical_bytes: usize,
    pub deduplication_ratio_bps: u32,
    pub max_ref_count: usize,
    pub oldest_node_timestamp_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcReport {
    pub triggered: bool,
    pub pruned_versions: Vec<VersionId>,
    pub reclaimed_nodes: usize,
    pub reclaimed_bytes: usize,
    pub bytes_before: usize,
    pub bytes_after: usize,
    pub retained_versions: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkLevel {
    Normal,
    AboveLowWatermark,
    AboveHighWatermark,
    AtHardLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitOutcome {
    pub version_id: VersionId,
    pub root_hash: ContentHash,
    pub coalesced: bool,
    pub branched_from_history: bool,
    pub gc_report: Option<GcReport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityAuditReport {
    pub checked_versions: usize,
    pub checked_nodes: usize,
    pub checked_branches: usize,
    pub state_fingerprint: ContentHash,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistorySnapshotReport {
    pub active_branch: String,
    pub active_version: VersionId,
    pub active_root_hash: ContentHash,
    pub total_versions: usize,
    pub total_branches: usize,
    pub watermark_level: WatermarkLevel,
    pub sharing_stats: SharingStats,
    pub state_fingerprint: ContentHash,
    pub diagnostic_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RadixNodeKind {
    Leaf {
        key: SnapshotKey,
        value: SnapshotValue,
    },
    Branch {
        value: Option<(SnapshotKey, SnapshotValue)>,
        children: BTreeMap<u8, NodeId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RadixNode {
    prefix: Vec<u8>,
    kind: RadixNodeKind,
    hash: ContentHash,
    estimated_bytes: usize,
    entry_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RadixNodeEntry {
    node: RadixNode,
    ref_count: usize,
    created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingTransaction {
    transaction_id: u64,
    metadata: CommitMetadata,
    ops: Vec<EditOp>,
}

#[derive(Debug, Clone)]
pub struct PersistentRadixUndoEngine {
    config: RadixUndoConfig,
    nodes: BTreeMap<NodeId, RadixNodeEntry>,
    next_node_id: u64,
    total_physical_bytes: usize,
    versions: BTreeMap<VersionId, VersionNode>,
    next_version_id: u64,
    branches: BTreeMap<String, BranchRecord>,
    active_branch: String,
    active_version: VersionId,
    root_version: VersionId,
    last_timestamp_ms: u64,
    next_transaction_id: u64,
    active_transaction: Option<PendingTransaction>,
}

impl PersistentRadixUndoEngine {
    pub fn new(config: RadixUndoConfig, created_at_ms: u64) -> Result<Self, RadixUndoError> {
        config.validate()?;
        let root_id = VersionId(1);
        let root_hash = empty_tree_hash();
        let root_version = VersionNode {
            id: root_id,
            parent: None,
            children: Vec::new(),
            preferred_child: None,
            root_node: None,
            root_hash,
            entry_count: 0,
            metadata: CommitMetadata {
                label: String::from("初始工程快照"),
                domain: EntityDomain::ProjectMeta,
                coalesce_group: None,
                timestamp_ms: created_at_ms,
            },
            coalesced_count: 0,
            pinned: true,
            touched_keys: BTreeSet::new(),
        };
        let mut versions = BTreeMap::new();
        versions.insert(root_id, root_version);

        let mut branches = BTreeMap::new();
        branches.insert(
            String::from(DEFAULT_BRANCH_NAME),
            BranchRecord {
                name: String::from(DEFAULT_BRANCH_NAME),
                head: root_id,
                created_at_ms,
            },
        );

        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            next_node_id: 1,
            total_physical_bytes: 0,
            versions,
            next_version_id: 2,
            branches,
            active_branch: String::from(DEFAULT_BRANCH_NAME),
            active_version: root_id,
            root_version: root_id,
            last_timestamp_ms: created_at_ms,
            next_transaction_id: 1,
            active_transaction: None,
        })
    }

    pub fn config(&self) -> &RadixUndoConfig {
        &self.config
    }

    pub fn active_version_id(&self) -> VersionId {
        self.active_version
    }

    pub fn active_branch_name(&self) -> &str {
        &self.active_branch
    }

    pub fn version_node(&self, version_id: VersionId) -> Result<&VersionNode, RadixUndoError> {
        self.versions
            .get(&version_id)
            .ok_or(RadixUndoError::VersionNotFound { version_id })
    }

    pub fn get_active(&self, key: &SnapshotKey) -> Result<Option<SnapshotValue>, RadixUndoError> {
        self.get_at_version(self.active_version, key)
    }

    pub fn get_at_version(
        &self,
        version_id: VersionId,
        key: &SnapshotKey,
    ) -> Result<Option<SnapshotValue>, RadixUndoError> {
        let version = self.version_node(version_id)?;
        let Some(root_id) = version.root_node else {
            return Ok(None);
        };
        let encoded = key.encode_bytes();
        self.lookup_in_node(root_id, &encoded)
    }

    pub fn inspect_version(
        &self,
        version_id: VersionId,
    ) -> Result<BTreeMap<SnapshotKey, SnapshotValue>, RadixUndoError> {
        let version = self.version_node(version_id)?;
        let mut entries = BTreeMap::new();
        if let Some(root_id) = version.root_node {
            self.collect_entries(root_id, &mut entries)?;
        }
        Ok(entries)
    }

    pub fn begin_transaction(&mut self, metadata: CommitMetadata) -> Result<u64, RadixUndoError> {
        if let Some(existing) = &self.active_transaction {
            return Err(RadixUndoError::ActiveTransactionAlreadyOpen {
                transaction_id: existing.transaction_id,
            });
        }
        self.validate_timestamp(metadata.timestamp_ms)?;
        let tx_id = self.next_transaction_id;
        self.next_transaction_id = self.next_transaction_id.saturating_add(1);
        self.active_transaction = Some(PendingTransaction {
            transaction_id: tx_id,
            metadata,
            ops: Vec::new(),
        });
        Ok(tx_id)
    }

    pub fn stage_op(&mut self, op: EditOp) -> Result<usize, RadixUndoError> {
        validate_edit_op(&op)?;
        let Some(tx) = &mut self.active_transaction else {
            return Err(RadixUndoError::NoActiveTransaction);
        };
        tx.ops.push(op);
        Ok(tx.ops.len())
    }

    pub fn rollback_transaction(&mut self) -> Result<usize, RadixUndoError> {
        let Some(tx) = self.active_transaction.take() else {
            return Err(RadixUndoError::NoActiveTransaction);
        };
        Ok(tx.ops.len())
    }

    pub fn commit_transaction(&mut self) -> Result<CommitOutcome, RadixUndoError> {
        let Some(tx) = self.active_transaction.take() else {
            return Err(RadixUndoError::NoActiveTransaction);
        };
        self.commit_ops(&tx.ops, tx.metadata)
    }

    pub fn commit_ops(
        &mut self,
        ops: &[EditOp],
        metadata: CommitMetadata,
    ) -> Result<CommitOutcome, RadixUndoError> {
        self.validate_timestamp(metadata.timestamp_ms)?;
        for op in ops {
            validate_edit_op(op)?;
        }

        let current_version = self.version_node(self.active_version)?.clone();
        let mut working_root = current_version.root_node;
        if let Some(root_id) = working_root {
            self.inc_ref(root_id)?;
        }

        let mut touched_keys = BTreeSet::new();
        for op in ops {
            let next_root = match op {
                EditOp::Put { key, value } => {
                    touched_keys.insert(key.clone());
                    let key_bytes = key.encode_bytes();
                    self.insert_into_tree(
                        working_root,
                        &key_bytes,
                        key.clone(),
                        value.clone(),
                        metadata.timestamp_ms,
                    )?
                }
                EditOp::Remove { key } => {
                    touched_keys.insert(key.clone());
                    let key_bytes = key.encode_bytes();
                    self.remove_from_tree(working_root, &key_bytes, metadata.timestamp_ms)?
                }
            };
            if next_root != working_root {
                if let Some(new_id) = next_root {
                    self.inc_ref(new_id)?;
                }
                if let Some(old_id) = working_root {
                    self.dec_ref(old_id)?;
                }
                working_root = next_root;
            }
        }

        let new_hash = self.root_hash_of(working_root)?;
        let new_entry_count = self.entry_count_of(working_root)?;

        let should_coalesce = self.can_coalesce(&current_version, &metadata, &touched_keys);
        let outcome = if should_coalesce {
            let old_root = current_version.root_node;
            if let Some(version_mut) = self.versions.get_mut(&self.active_version) {
                version_mut.root_node = working_root;
                version_mut.root_hash = new_hash;
                version_mut.entry_count = new_entry_count;
                version_mut.metadata.label = metadata.label;
                version_mut.metadata.domain = metadata.domain;
                version_mut.metadata.timestamp_ms = metadata.timestamp_ms;
                version_mut.coalesced_count = version_mut.coalesced_count.saturating_add(1);
                for key in touched_keys {
                    version_mut.touched_keys.insert(key);
                }
            }
            if let Some(old_id) = old_root {
                self.dec_ref(old_id)?;
            }
            self.last_timestamp_ms = metadata.timestamp_ms;
            CommitOutcome {
                version_id: self.active_version,
                root_hash: new_hash,
                coalesced: true,
                branched_from_history: false,
                gc_report: None,
            }
        } else {
            let new_version_id = VersionId(self.next_version_id);
            self.next_version_id = self.next_version_id.saturating_add(1);
            let branched_from_history = !current_version.children.is_empty();
            let new_node = VersionNode {
                id: new_version_id,
                parent: Some(self.active_version),
                children: Vec::new(),
                preferred_child: None,
                root_node: working_root,
                root_hash: new_hash,
                entry_count: new_entry_count,
                metadata: metadata.clone(),
                coalesced_count: 0,
                pinned: false,
                touched_keys,
            };
            self.versions.insert(new_version_id, new_node);
            if let Some(parent_mut) = self.versions.get_mut(&self.active_version) {
                parent_mut.children.push(new_version_id);
                parent_mut.preferred_child = Some(new_version_id);
            }
            self.active_version = new_version_id;
            if let Some(branch_mut) = self.branches.get_mut(&self.active_branch) {
                branch_mut.head = new_version_id;
            }
            self.last_timestamp_ms = metadata.timestamp_ms;
            CommitOutcome {
                version_id: new_version_id,
                root_hash: new_hash,
                coalesced: false,
                branched_from_history,
                gc_report: None,
            }
        };

        let mut final_outcome = outcome;
        if self.config.budget.auto_gc_on_commit
            && self.total_physical_bytes > self.config.budget.high_watermark_bytes
        {
            let gc_report = self.run_gc_to_low_watermark()?;
            final_outcome.gc_report = Some(gc_report);
        }

        if self.total_physical_bytes > self.config.budget.hard_limit_bytes {
            return Err(RadixUndoError::MemoryBudgetExceeded {
                required_bytes: self.total_physical_bytes,
                limit_bytes: self.config.budget.hard_limit_bytes,
            });
        }

        Ok(final_outcome)
    }

    pub fn set_version_pinned(
        &mut self,
        version_id: VersionId,
        pinned: bool,
    ) -> Result<(), RadixUndoError> {
        let Some(version) = self.versions.get_mut(&version_id) else {
            return Err(RadixUndoError::VersionNotFound { version_id });
        };
        version.pinned = pinned;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<VersionId, RadixUndoError> {
        let current = self.version_node(self.active_version)?.clone();
        let Some(parent_id) = current.parent else {
            return Err(RadixUndoError::CannotUndoAtRoot {
                version_id: self.active_version,
            });
        };
        if let Some(parent_mut) = self.versions.get_mut(&parent_id) {
            parent_mut.preferred_child = Some(self.active_version);
        }
        self.active_version = parent_id;
        if let Some(branch_mut) = self.branches.get_mut(&self.active_branch) {
            branch_mut.head = parent_id;
        }
        Ok(parent_id)
    }

    pub fn undo_steps(&mut self, steps: usize) -> Result<VersionId, RadixUndoError> {
        for _ in 0..steps {
            self.undo()?;
        }
        Ok(self.active_version)
    }

    pub fn redo(&mut self) -> Result<VersionId, RadixUndoError> {
        let current = self.version_node(self.active_version)?.clone();
        if current.children.is_empty() {
            return Err(RadixUndoError::CannotRedoAtHead {
                version_id: self.active_version,
            });
        }
        let target_child = match self.config.redo_strategy {
            RedoStrategy::PreferredChild => {
                if let Some(pref) = current.preferred_child {
                    if current.children.contains(&pref) {
                        pref
                    } else {
                        current.children[current.children.len() - 1]
                    }
                } else {
                    current.children[current.children.len() - 1]
                }
            }
            RedoStrategy::LatestChild => current.children[current.children.len() - 1],
            RedoStrategy::StrictSingleChild => {
                if current.children.len() > 1 {
                    return Err(RadixUndoError::AmbiguousRedoBranch {
                        version_id: self.active_version,
                        child_count: current.children.len(),
                    });
                }
                current.children[0]
            }
        };
        self.redo_branch(target_child)
    }

    pub fn redo_branch(&mut self, child_id: VersionId) -> Result<VersionId, RadixUndoError> {
        let current = self.version_node(self.active_version)?.clone();
        if !current.children.contains(&child_id) {
            return Err(RadixUndoError::InvalidRedoChild {
                parent_id: self.active_version,
                child_id,
            });
        }
        if let Some(current_mut) = self.versions.get_mut(&self.active_version) {
            current_mut.preferred_child = Some(child_id);
        }
        self.active_version = child_id;
        if let Some(branch_mut) = self.branches.get_mut(&self.active_branch) {
            branch_mut.head = child_id;
        }
        Ok(child_id)
    }

    pub fn checkout_version(&mut self, version_id: VersionId) -> Result<VersionId, RadixUndoError> {
        let _ = self.version_node(version_id)?;
        self.active_version = version_id;
        if let Some(branch_mut) = self.branches.get_mut(&self.active_branch) {
            branch_mut.head = version_id;
        }
        Ok(version_id)
    }

    pub fn create_branch(
        &mut self,
        name: impl Into<String>,
        at_version: VersionId,
        created_at_ms: u64,
    ) -> Result<BranchRecord, RadixUndoError> {
        let branch_name = name.into();
        if branch_name.is_empty() || branch_name.chars().any(char::is_whitespace) {
            return Err(RadixUndoError::InvalidBranchName { name: branch_name });
        }
        if self.branches.contains_key(&branch_name) {
            return Err(RadixUndoError::BranchAlreadyExists { name: branch_name });
        }
        let _ = self.version_node(at_version)?;
        let record = BranchRecord {
            name: branch_name.clone(),
            head: at_version,
            created_at_ms,
        };
        self.branches.insert(branch_name, record.clone());
        Ok(record)
    }

    pub fn switch_branch(&mut self, name: &str) -> Result<VersionId, RadixUndoError> {
        let Some(record) = self.branches.get(name) else {
            return Err(RadixUndoError::BranchNotFound {
                name: String::from(name),
            });
        };
        let head = record.head;
        let _ = self.version_node(head)?;
        self.active_branch = String::from(name);
        self.active_version = head;
        Ok(head)
    }

    pub fn delete_branch(&mut self, name: &str) -> Result<BranchRecord, RadixUndoError> {
        if self.active_branch == name {
            return Err(RadixUndoError::CannotDeleteActiveBranch {
                name: String::from(name),
            });
        }
        self.branches
            .remove(name)
            .ok_or_else(|| RadixUndoError::BranchNotFound {
                name: String::from(name),
            })
    }

    pub fn list_branches(&self) -> Vec<BranchRecord> {
        self.branches.values().cloned().collect()
    }

    pub fn ancestry_chain(&self, version_id: VersionId) -> Result<Vec<VersionId>, RadixUndoError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = Some(version_id);
        while let Some(vid) = cursor {
            if !visited.insert(vid) {
                return Err(RadixUndoError::CorruptedHistoryDag {
                    detail: format!("版本 {} 祖先链出现环路", vid.0),
                });
            }
            let node = self.version_node(vid)?;
            chain.push(vid);
            cursor = node.parent;
        }
        Ok(chain)
    }

    pub fn lowest_common_ancestor(
        &self,
        a: VersionId,
        b: VersionId,
    ) -> Result<Option<VersionId>, RadixUndoError> {
        let chain_a = self.ancestry_chain(a)?;
        let set_a: BTreeSet<VersionId> = chain_a.into_iter().collect();
        let chain_b = self.ancestry_chain(b)?;
        for vid in chain_b {
            if set_a.contains(&vid) {
                return Ok(Some(vid));
            }
        }
        Ok(None)
    }

    pub fn diff_versions(
        &self,
        from_version: VersionId,
        to_version: VersionId,
    ) -> Result<VersionDiffSummary, RadixUndoError> {
        let from_node = self.version_node(from_version)?;
        let to_node = self.version_node(to_version)?;

        let mut unchanged_shared_nodes = 0usize;
        let mut entries = Vec::new();
        self.diff_subtrees(
            from_node.root_node,
            to_node.root_node,
            &mut unchanged_shared_nodes,
            &mut entries,
        )?;
        entries.sort_by(|lhs, rhs| lhs.key.cmp(&rhs.key));

        let mut added_count = 0usize;
        let mut modified_count = 0usize;
        let mut removed_count = 0usize;
        let mut net_bytes_delta = 0isize;
        let mut domain_breakdown: BTreeMap<EntityDomain, usize> = BTreeMap::new();

        for entry in &entries {
            match entry.kind {
                DiffChangeKind::Added => added_count = added_count.saturating_add(1),
                DiffChangeKind::Modified => modified_count = modified_count.saturating_add(1),
                DiffChangeKind::Removed => removed_count = removed_count.saturating_add(1),
            }
            net_bytes_delta = net_bytes_delta
                .saturating_add(entry.after_bytes as isize)
                .saturating_sub(entry.before_bytes as isize);
            let counter = domain_breakdown.entry(entry.key.domain).or_insert(0);
            *counter = counter.saturating_add(1);
        }

        Ok(VersionDiffSummary {
            from_version,
            to_version,
            added_count,
            modified_count,
            removed_count,
            unchanged_shared_nodes,
            net_bytes_delta,
            domain_breakdown,
            entries,
        })
    }

    pub fn run_gc_to_low_watermark(&mut self) -> Result<GcReport, RadixUndoError> {
        let bytes_before = self.total_physical_bytes;
        if bytes_before <= self.config.budget.low_watermark_bytes {
            return Ok(GcReport {
                triggered: false,
                pruned_versions: Vec::new(),
                reclaimed_nodes: 0,
                reclaimed_bytes: 0,
                bytes_before,
                bytes_after: bytes_before,
                retained_versions: self.versions.len(),
            });
        }

        let protected = self.compute_protected_versions()?;
        let mut pruned_versions = Vec::new();
        let mut reclaimed_nodes = 0usize;

        while self.total_physical_bytes > self.config.budget.low_watermark_bytes {
            let candidate = self.select_next_prunable_version(&protected);
            let Some(victim_id) = candidate else {
                break;
            };
            let nodes_before = self.nodes.len();
            self.prune_single_version(victim_id)?;
            let nodes_after = self.nodes.len();
            reclaimed_nodes =
                reclaimed_nodes.saturating_add(nodes_before.saturating_sub(nodes_after));
            pruned_versions.push(victim_id);
        }

        let bytes_after = self.total_physical_bytes;
        Ok(GcReport {
            triggered: true,
            pruned_versions,
            reclaimed_nodes,
            reclaimed_bytes: bytes_before.saturating_sub(bytes_after),
            bytes_before,
            bytes_after,
            retained_versions: self.versions.len(),
        })
    }

    pub fn sharing_stats(&self) -> Result<SharingStats, RadixUndoError> {
        let total_live_nodes = self.nodes.len();
        let mut shared_nodes = 0usize;
        let mut unique_nodes = 0usize;
        let mut max_ref_count = 0usize;
        let mut oldest_node_timestamp_ms: Option<u64> = None;

        for entry in self.nodes.values() {
            if entry.ref_count > 1 {
                shared_nodes = shared_nodes.saturating_add(1);
            } else {
                unique_nodes = unique_nodes.saturating_add(1);
            }
            if entry.ref_count > max_ref_count {
                max_ref_count = entry.ref_count;
            }
            oldest_node_timestamp_ms = match oldest_node_timestamp_ms {
                None => Some(entry.created_at_ms),
                Some(prev) => Some(prev.min(entry.created_at_ms)),
            };
        }

        let mut total_logical_entries = 0usize;
        let mut total_logical_bytes = 0usize;
        for version in self.versions.values() {
            total_logical_entries = total_logical_entries.saturating_add(version.entry_count);
            if let Some(root_id) = version.root_node {
                total_logical_bytes =
                    total_logical_bytes.saturating_add(self.logical_bytes_of_subtree(root_id)?);
            }
        }

        let deduplication_ratio_bps = if total_logical_bytes == 0 {
            0
        } else if self.total_physical_bytes >= total_logical_bytes {
            0
        } else {
            let saved = total_logical_bytes.saturating_sub(self.total_physical_bytes);
            ((saved as u128).saturating_mul(10_000) / (total_logical_bytes as u128)) as u32
        };

        Ok(SharingStats {
            total_live_nodes,
            shared_nodes,
            unique_nodes,
            total_logical_entries,
            total_physical_bytes: self.total_physical_bytes,
            total_logical_bytes,
            deduplication_ratio_bps,
            max_ref_count,
            oldest_node_timestamp_ms,
        })
    }

    pub fn watermark_level(&self) -> WatermarkLevel {
        if self.total_physical_bytes >= self.config.budget.hard_limit_bytes {
            WatermarkLevel::AtHardLimit
        } else if self.total_physical_bytes > self.config.budget.high_watermark_bytes {
            WatermarkLevel::AboveHighWatermark
        } else if self.total_physical_bytes > self.config.budget.low_watermark_bytes {
            WatermarkLevel::AboveLowWatermark
        } else {
            WatermarkLevel::Normal
        }
    }

    pub fn audit_integrity(&self) -> Result<IntegrityAuditReport, RadixUndoError> {
        let mut expected_refs: BTreeMap<NodeId, usize> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            expected_refs.insert(*node_id, 0);
        }

        for (vid, version) in &self.versions {
            if version.id != *vid {
                return Err(RadixUndoError::CorruptedHistoryDag {
                    detail: format!("版本索引 {} 与节点内部编号 {} 不一致", vid.0, version.id.0),
                });
            }
            if let Some(parent_id) = version.parent {
                let parent = self.version_node(parent_id)?;
                if !parent.children.contains(vid) {
                    return Err(RadixUndoError::CorruptedHistoryDag {
                        detail: format!("父版本 {} 缺少对子版本 {} 的反向边", parent_id.0, vid.0),
                    });
                }
            }
            for child_id in &version.children {
                let child = self.version_node(*child_id)?;
                if child.parent != Some(*vid) {
                    return Err(RadixUndoError::CorruptedHistoryDag {
                        detail: format!("子版本 {} 的父指针未指向版本 {}", child_id.0, vid.0),
                    });
                }
            }
            let _ = self.ancestry_chain(*vid)?;

            if let Some(root_id) = version.root_node {
                let entry_ref = expected_refs
                    .get_mut(&root_id)
                    .ok_or(RadixUndoError::NodeNotFound { node_id: root_id })?;
                *entry_ref = entry_ref.saturating_add(1);
                let recomputed = self.recompute_subtree_hash(root_id)?;
                if recomputed != version.root_hash {
                    return Err(RadixUndoError::HashMismatch {
                        version_id: *vid,
                        expected: version.root_hash,
                        actual: recomputed,
                    });
                }
            } else if version.root_hash != empty_tree_hash() {
                return Err(RadixUndoError::HashMismatch {
                    version_id: *vid,
                    expected: version.root_hash,
                    actual: empty_tree_hash(),
                });
            }
        }

        for entry in self.nodes.values() {
            if let RadixNodeKind::Branch { children, .. } = &entry.node.kind {
                for child_id in children.values() {
                    let count = expected_refs
                        .get_mut(child_id)
                        .ok_or(RadixUndoError::NodeNotFound { node_id: *child_id })?;
                    *count = count.saturating_add(1);
                }
            }
        }

        for (node_id, expected) in &expected_refs {
            let entry = self
                .nodes
                .get(node_id)
                .ok_or(RadixUndoError::NodeNotFound { node_id: *node_id })?;
            if entry.ref_count != *expected {
                return Err(RadixUndoError::RefCountMismatch {
                    node_id: *node_id,
                    expected: *expected,
                    actual: entry.ref_count,
                });
            }
        }

        for branch in self.branches.values() {
            let _ = self.version_node(branch.head)?;
        }

        let fingerprint = self.state_fingerprint()?;
        let summary_zh = format!(
            "完整性审计通过：已核验 {} 个版本、{} 个基数树节点与 {} 个分支，状态指纹 {:016x}",
            self.versions.len(),
            self.nodes.len(),
            self.branches.len(),
            fingerprint.0
        );

        Ok(IntegrityAuditReport {
            checked_versions: self.versions.len(),
            checked_nodes: self.nodes.len(),
            checked_branches: self.branches.len(),
            state_fingerprint: fingerprint,
            summary_zh,
        })
    }

    pub fn snapshot_report(&self) -> Result<HistorySnapshotReport, RadixUndoError> {
        let active = self.version_node(self.active_version)?;
        let sharing_stats = self.sharing_stats()?;
        let watermark_level = self.watermark_level();
        let state_fingerprint = self.state_fingerprint()?;
        let watermark_zh = match watermark_level {
            WatermarkLevel::Normal => "正常",
            WatermarkLevel::AboveLowWatermark => "高于低水位",
            WatermarkLevel::AboveHighWatermark => "高于高水位",
            WatermarkLevel::AtHardLimit => "触及硬上限",
        };
        let diagnostic_summary = format!(
            "当前分支「{}」位于版本 {}（哈希 {:016x}），共 {} 个版本、{} 个活跃节点（共享 {} 个，去重率 {:.2}%），物理内存 {} 字节，水位状态：{}",
            self.active_branch,
            self.active_version.0,
            active.root_hash.0,
            self.versions.len(),
            sharing_stats.total_live_nodes,
            sharing_stats.shared_nodes,
            (sharing_stats.deduplication_ratio_bps as f64) / 100.0,
            sharing_stats.total_physical_bytes,
            watermark_zh
        );

        Ok(HistorySnapshotReport {
            active_branch: self.active_branch.clone(),
            active_version: self.active_version,
            active_root_hash: active.root_hash,
            total_versions: self.versions.len(),
            total_branches: self.branches.len(),
            watermark_level,
            sharing_stats,
            state_fingerprint,
            diagnostic_summary,
        })
    }

    pub fn state_fingerprint(&self) -> Result<ContentHash, RadixUndoError> {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_bytes(h, self.active_branch.as_bytes());
        h = fnv_u64(h, self.active_version.0);
        h = fnv_u64(h, self.versions.len() as u64);
        for (vid, version) in &self.versions {
            h = fnv_u64(h, vid.0);
            h = fnv_u64(h, version.parent.map_or(0, |p| p.0));
            h = fnv_u64(h, version.root_hash.0);
            h = fnv_u64(h, version.entry_count as u64);
            h = fnv_u64(h, version.coalesced_count as u64);
            h = fnv_byte(h, if version.pinned { 1 } else { 0 });
        }
        for (name, branch) in &self.branches {
            h = fnv_bytes(h, name.as_bytes());
            h = fnv_u64(h, branch.head.0);
        }
        Ok(ContentHash(h))
    }

    fn validate_timestamp(&self, timestamp_ms: u64) -> Result<(), RadixUndoError> {
        if self.config.enforce_monotonic_timestamps && timestamp_ms < self.last_timestamp_ms {
            return Err(RadixUndoError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                current_ms: timestamp_ms,
            });
        }
        Ok(())
    }

    fn can_coalesce(
        &self,
        current: &VersionNode,
        incoming: &CommitMetadata,
        incoming_keys: &BTreeSet<SnapshotKey>,
    ) -> bool {
        if current.id == self.root_version || current.pinned || !current.children.is_empty() {
            return false;
        }
        if incoming.timestamp_ms < current.metadata.timestamp_ms {
            return false;
        }
        let elapsed = incoming
            .timestamp_ms
            .saturating_sub(current.metadata.timestamp_ms);
        match self.config.coalesce_policy {
            CoalescePolicy::Never => false,
            CoalescePolicy::SameGroupWithinWindow { window_ms } => {
                if elapsed > window_ms {
                    return false;
                }
                match (&current.metadata.coalesce_group, &incoming.coalesce_group) {
                    (Some(a), Some(b)) => a == b && current.metadata.domain == incoming.domain,
                    _ => false,
                }
            }
            CoalescePolicy::SameKeyWithinWindow { window_ms } => {
                elapsed <= window_ms
                    && !incoming_keys.is_empty()
                    && current.touched_keys == *incoming_keys
            }
        }
    }

    fn allocate_node(&mut self, node: RadixNode, created_at_ms: u64) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id = self.next_node_id.saturating_add(1);
        self.total_physical_bytes = self
            .total_physical_bytes
            .saturating_add(node.estimated_bytes);
        self.nodes.insert(
            id,
            RadixNodeEntry {
                node,
                ref_count: 0,
                created_at_ms,
            },
        );
        id
    }

    fn node_ref(&self, node_id: NodeId) -> Result<&RadixNode, RadixUndoError> {
        self.nodes
            .get(&node_id)
            .map(|entry| &entry.node)
            .ok_or(RadixUndoError::NodeNotFound { node_id })
    }

    fn inc_ref(&mut self, node_id: NodeId) -> Result<(), RadixUndoError> {
        let Some(entry) = self.nodes.get_mut(&node_id) else {
            return Err(RadixUndoError::NodeNotFound { node_id });
        };
        entry.ref_count = entry.ref_count.saturating_add(1);
        Ok(())
    }

    fn dec_ref(&mut self, root_id: NodeId) -> Result<(), RadixUndoError> {
        let mut stack = vec![root_id];
        while let Some(node_id) = stack.pop() {
            let should_remove = {
                let Some(entry) = self.nodes.get_mut(&node_id) else {
                    return Err(RadixUndoError::NodeNotFound { node_id });
                };
                if entry.ref_count == 0 {
                    return Err(RadixUndoError::RefCountMismatch {
                        node_id,
                        expected: 1,
                        actual: 0,
                    });
                }
                entry.ref_count = entry.ref_count.saturating_sub(1);
                entry.ref_count == 0
            };
            if should_remove {
                if let Some(removed) = self.nodes.remove(&node_id) {
                    self.total_physical_bytes = self
                        .total_physical_bytes
                        .saturating_sub(removed.node.estimated_bytes);
                    if let RadixNodeKind::Branch { children, .. } = removed.node.kind {
                        for child_id in children.values() {
                            stack.push(*child_id);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn make_leaf_node(
        &mut self,
        prefix: Vec<u8>,
        key: SnapshotKey,
        value: SnapshotValue,
        ts: u64,
    ) -> NodeId {
        let hash = compute_leaf_hash(&prefix, &key, &value);
        let estimated_bytes = NODE_OVERHEAD_BYTES
            .saturating_add(prefix.len())
            .saturating_add(key.estimated_bytes())
            .saturating_add(value.estimated_bytes());
        let node = RadixNode {
            prefix,
            kind: RadixNodeKind::Leaf { key, value },
            hash,
            estimated_bytes,
            entry_count: 1,
        };
        self.allocate_node(node, ts)
    }

    fn make_branch_node(
        &mut self,
        prefix: Vec<u8>,
        value: Option<(SnapshotKey, SnapshotValue)>,
        children: BTreeMap<u8, NodeId>,
        ts: u64,
    ) -> Result<NodeId, RadixUndoError> {
        let mut child_hashes = Vec::with_capacity(children.len());
        let mut entry_count = if value.is_some() { 1usize } else { 0usize };
        for (edge, child_id) in &children {
            let child = self.node_ref(*child_id)?;
            child_hashes.push((*edge, child.hash));
            entry_count = entry_count.saturating_add(child.entry_count);
        }
        for child_id in children.values() {
            self.inc_ref(*child_id)?;
        }
        let hash = compute_branch_hash(&prefix, value.as_ref(), &child_hashes);
        let value_bytes = match &value {
            Some((k, v)) => k.estimated_bytes().saturating_add(v.estimated_bytes()),
            None => 0,
        };
        let estimated_bytes = NODE_OVERHEAD_BYTES
            .saturating_add(prefix.len())
            .saturating_add(value_bytes)
            .saturating_add(children.len().saturating_mul(CHILD_SLOT_BYTES));
        let node = RadixNode {
            prefix,
            kind: RadixNodeKind::Branch { value, children },
            hash,
            estimated_bytes,
            entry_count,
        };
        Ok(self.allocate_node(node, ts))
    }

    fn insert_into_tree(
        &mut self,
        node_opt: Option<NodeId>,
        remaining: &[u8],
        key: SnapshotKey,
        value: SnapshotValue,
        ts: u64,
    ) -> Result<Option<NodeId>, RadixUndoError> {
        let Some(node_id) = node_opt else {
            let leaf_id = self.make_leaf_node(remaining.to_vec(), key, value, ts);
            return Ok(Some(leaf_id));
        };

        let existing = self.node_ref(node_id)?.clone();
        let common = common_prefix_len(&existing.prefix, remaining);

        if common < existing.prefix.len() {
            let shared_prefix = existing.prefix[..common].to_vec();
            let old_edge = existing.prefix[common];
            let old_tail = existing.prefix[common + 1..].to_vec();
            let shrunk_old_id = self.clone_node_with_prefix(&existing, old_tail, ts)?;

            let mut children = BTreeMap::new();
            children.insert(old_edge, shrunk_old_id);

            if common == remaining.len() {
                let branch_id =
                    self.make_branch_node(shared_prefix, Some((key, value)), children, ts)?;
                return Ok(Some(branch_id));
            }

            let new_edge = remaining[common];
            let new_tail = remaining[common + 1..].to_vec();
            let new_leaf_id = self.make_leaf_node(new_tail, key, value, ts);
            children.insert(new_edge, new_leaf_id);
            let branch_id = self.make_branch_node(shared_prefix, None, children, ts)?;
            return Ok(Some(branch_id));
        }

        let rest = &remaining[common..];
        match existing.kind {
            RadixNodeKind::Leaf {
                key: old_key,
                value: old_value,
            } => {
                if rest.is_empty() {
                    if old_key == key && old_value == value {
                        return Ok(Some(node_id));
                    }
                    let replaced = self.make_leaf_node(existing.prefix, key, value, ts);
                    return Ok(Some(replaced));
                }
                let new_edge = rest[0];
                let new_tail = rest[1..].to_vec();
                let new_leaf_id = self.make_leaf_node(new_tail, key, value, ts);
                let mut children = BTreeMap::new();
                children.insert(new_edge, new_leaf_id);
                let branch_id = self.make_branch_node(
                    existing.prefix,
                    Some((old_key, old_value)),
                    children,
                    ts,
                )?;
                Ok(Some(branch_id))
            }
            RadixNodeKind::Branch {
                value: old_val,
                children: old_children,
            } => {
                if rest.is_empty() {
                    if let Some((ref ok, ref ov)) = old_val {
                        if ok == &key && ov == &value {
                            return Ok(Some(node_id));
                        }
                    }
                    let branch_id = self.make_branch_node(
                        existing.prefix,
                        Some((key, value)),
                        old_children,
                        ts,
                    )?;
                    return Ok(Some(branch_id));
                }
                let edge = rest[0];
                let child_rest = &rest[1..];
                let old_child = old_children.get(&edge).copied();
                let new_child_opt = self.insert_into_tree(old_child, child_rest, key, value, ts)?;
                if new_child_opt == old_child {
                    return Ok(Some(node_id));
                }
                let mut next_children = old_children;
                if let Some(new_child_id) = new_child_opt {
                    next_children.insert(edge, new_child_id);
                }
                let branch_id =
                    self.make_branch_node(existing.prefix, old_val, next_children, ts)?;
                Ok(Some(branch_id))
            }
        }
    }

    fn remove_from_tree(
        &mut self,
        node_opt: Option<NodeId>,
        remaining: &[u8],
        ts: u64,
    ) -> Result<Option<NodeId>, RadixUndoError> {
        let Some(node_id) = node_opt else {
            return Ok(None);
        };
        let existing = self.node_ref(node_id)?.clone();
        if !remaining.starts_with(&existing.prefix) {
            return Ok(Some(node_id));
        }
        let rest = &remaining[existing.prefix.len()..];
        match existing.kind {
            RadixNodeKind::Leaf { .. } => {
                if rest.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(node_id))
                }
            }
            RadixNodeKind::Branch {
                value: old_val,
                children: old_children,
            } => {
                if rest.is_empty() {
                    if old_val.is_none() {
                        return Ok(Some(node_id));
                    }
                    return self.normalize_branch(existing.prefix, None, old_children, ts);
                }
                let edge = rest[0];
                let Some(old_child_id) = old_children.get(&edge).copied() else {
                    return Ok(Some(node_id));
                };
                let updated_child = self.remove_from_tree(Some(old_child_id), &rest[1..], ts)?;
                if updated_child == Some(old_child_id) {
                    return Ok(Some(node_id));
                }
                let mut next_children = old_children;
                match updated_child {
                    Some(new_cid) => {
                        next_children.insert(edge, new_cid);
                    }
                    None => {
                        next_children.remove(&edge);
                    }
                }
                self.normalize_branch(existing.prefix, old_val, next_children, ts)
            }
        }
    }

    fn normalize_branch(
        &mut self,
        prefix: Vec<u8>,
        value: Option<(SnapshotKey, SnapshotValue)>,
        children: BTreeMap<u8, NodeId>,
        ts: u64,
    ) -> Result<Option<NodeId>, RadixUndoError> {
        if children.is_empty() {
            return match value {
                Some((key, val)) => Ok(Some(self.make_leaf_node(prefix, key, val, ts))),
                None => Ok(None),
            };
        }
        if value.is_none() && children.len() == 1 {
            if let Some((&edge, &only_child_id)) = children.iter().next() {
                let child = self.node_ref(only_child_id)?.clone();
                let mut merged_prefix = prefix;
                merged_prefix.push(edge);
                merged_prefix.extend_from_slice(&child.prefix);
                let collapsed_id = self.clone_node_with_prefix(&child, merged_prefix, ts)?;
                return Ok(Some(collapsed_id));
            }
        }
        let branch_id = self.make_branch_node(prefix, value, children, ts)?;
        Ok(Some(branch_id))
    }

    fn clone_node_with_prefix(
        &mut self,
        original: &RadixNode,
        new_prefix: Vec<u8>,
        ts: u64,
    ) -> Result<NodeId, RadixUndoError> {
        match &original.kind {
            RadixNodeKind::Leaf { key, value } => {
                Ok(self.make_leaf_node(new_prefix, key.clone(), value.clone(), ts))
            }
            RadixNodeKind::Branch { value, children } => {
                self.make_branch_node(new_prefix, value.clone(), children.clone(), ts)
            }
        }
    }

    fn lookup_in_node(
        &self,
        mut current_id: NodeId,
        mut remaining: &[u8],
    ) -> Result<Option<SnapshotValue>, RadixUndoError> {
        loop {
            let node = self.node_ref(current_id)?;
            if !remaining.starts_with(&node.prefix) {
                return Ok(None);
            }
            remaining = &remaining[node.prefix.len()..];
            match &node.kind {
                RadixNodeKind::Leaf { value, .. } => {
                    if remaining.is_empty() {
                        return Ok(Some(value.clone()));
                    }
                    return Ok(None);
                }
                RadixNodeKind::Branch { value, children } => {
                    if remaining.is_empty() {
                        return Ok(value.as_ref().map(|(_, v)| v.clone()));
                    }
                    let edge = remaining[0];
                    match children.get(&edge) {
                        Some(child_id) => {
                            current_id = *child_id;
                            remaining = &remaining[1..];
                        }
                        None => return Ok(None),
                    }
                }
            }
        }
    }

    fn collect_entries(
        &self,
        node_id: NodeId,
        out: &mut BTreeMap<SnapshotKey, SnapshotValue>,
    ) -> Result<(), RadixUndoError> {
        let node = self.node_ref(node_id)?;
        match &node.kind {
            RadixNodeKind::Leaf { key, value } => {
                out.insert(key.clone(), value.clone());
            }
            RadixNodeKind::Branch { value, children } => {
                if let Some((key, val)) = value {
                    out.insert(key.clone(), val.clone());
                }
                for child_id in children.values() {
                    self.collect_entries(*child_id, out)?;
                }
            }
        }
        Ok(())
    }

    fn diff_subtrees(
        &self,
        from_opt: Option<NodeId>,
        to_opt: Option<NodeId>,
        unchanged_shared_nodes: &mut usize,
        out: &mut Vec<DiffEntry>,
    ) -> Result<(), RadixUndoError> {
        match (from_opt, to_opt) {
            (None, None) => Ok(()),
            (Some(a), Some(b)) if a == b => {
                *unchanged_shared_nodes = unchanged_shared_nodes.saturating_add(1);
                Ok(())
            }
            (Some(a), None) => {
                let mut removed = BTreeMap::new();
                self.collect_entries(a, &mut removed)?;
                for (key, val) in removed {
                    out.push(DiffEntry {
                        key,
                        kind: DiffChangeKind::Removed,
                        before_hash: Some(val.content_hash()),
                        after_hash: None,
                        before_bytes: val.estimated_bytes(),
                        after_bytes: 0,
                    });
                }
                Ok(())
            }
            (None, Some(b)) => {
                let mut added = BTreeMap::new();
                self.collect_entries(b, &mut added)?;
                for (key, val) in added {
                    out.push(DiffEntry {
                        key,
                        kind: DiffChangeKind::Added,
                        before_hash: None,
                        after_hash: Some(val.content_hash()),
                        before_bytes: 0,
                        after_bytes: val.estimated_bytes(),
                    });
                }
                Ok(())
            }
            (Some(a), Some(b)) => {
                let node_a = self.node_ref(a)?;
                let node_b = self.node_ref(b)?;
                if node_a.prefix == node_b.prefix {
                    if let (
                        RadixNodeKind::Branch {
                            value: val_a,
                            children: ch_a,
                        },
                        RadixNodeKind::Branch {
                            value: val_b,
                            children: ch_b,
                        },
                    ) = (&node_a.kind, &node_b.kind)
                    {
                        diff_optional_values(val_a.as_ref(), val_b.as_ref(), out);
                        let mut edges = BTreeSet::new();
                        for edge in ch_a.keys() {
                            edges.insert(*edge);
                        }
                        for edge in ch_b.keys() {
                            edges.insert(*edge);
                        }
                        for edge in edges {
                            self.diff_subtrees(
                                ch_a.get(&edge).copied(),
                                ch_b.get(&edge).copied(),
                                unchanged_shared_nodes,
                                out,
                            )?;
                        }
                        return Ok(());
                    }
                }
                let mut map_a = BTreeMap::new();
                let mut map_b = BTreeMap::new();
                self.collect_entries(a, &mut map_a)?;
                self.collect_entries(b, &mut map_b)?;
                diff_entry_maps(&map_a, &map_b, out);
                Ok(())
            }
        }
    }

    fn root_hash_of(&self, root_opt: Option<NodeId>) -> Result<ContentHash, RadixUndoError> {
        match root_opt {
            Some(id) => Ok(self.node_ref(id)?.hash),
            None => Ok(empty_tree_hash()),
        }
    }

    fn entry_count_of(&self, root_opt: Option<NodeId>) -> Result<usize, RadixUndoError> {
        match root_opt {
            Some(id) => Ok(self.node_ref(id)?.entry_count),
            None => Ok(0),
        }
    }

    fn recompute_subtree_hash(&self, node_id: NodeId) -> Result<ContentHash, RadixUndoError> {
        let node = self.node_ref(node_id)?;
        match &node.kind {
            RadixNodeKind::Leaf { key, value } => Ok(compute_leaf_hash(&node.prefix, key, value)),
            RadixNodeKind::Branch { value, children } => {
                let mut child_hashes = Vec::with_capacity(children.len());
                for (edge, child_id) in children {
                    let ch = self.recompute_subtree_hash(*child_id)?;
                    child_hashes.push((*edge, ch));
                }
                Ok(compute_branch_hash(
                    &node.prefix,
                    value.as_ref(),
                    &child_hashes,
                ))
            }
        }
    }

    fn logical_bytes_of_subtree(&self, node_id: NodeId) -> Result<usize, RadixUndoError> {
        let node = self.node_ref(node_id)?;
        let mut total = node.estimated_bytes;
        if let RadixNodeKind::Branch { children, .. } = &node.kind {
            for child_id in children.values() {
                total = total.saturating_add(self.logical_bytes_of_subtree(*child_id)?);
            }
        }
        Ok(total)
    }

    fn compute_protected_versions(&self) -> Result<BTreeSet<VersionId>, RadixUndoError> {
        let mut protected = BTreeSet::new();
        protected.insert(self.root_version);
        protected.insert(self.active_version);

        for branch in self.branches.values() {
            protected.insert(branch.head);
        }
        for (vid, version) in &self.versions {
            if version.pinned {
                protected.insert(*vid);
            }
        }

        let active_chain = self.ancestry_chain(self.active_version)?;
        let keep_count = self.config.budget.min_retained_ancestors.saturating_add(1);
        for vid in active_chain.into_iter().take(keep_count) {
            protected.insert(vid);
        }

        Ok(protected)
    }

    fn select_next_prunable_version(&self, protected: &BTreeSet<VersionId>) -> Option<VersionId> {
        let mut best_leaf: Option<(u64, VersionId)> = None;
        for (vid, version) in &self.versions {
            if protected.contains(vid) {
                continue;
            }
            if version.children.is_empty() {
                let key = (version.metadata.timestamp_ms, *vid);
                match best_leaf {
                    None => best_leaf = Some(key),
                    Some(prev) if key < prev => best_leaf = Some(key),
                    _ => {}
                }
            }
        }
        if let Some((_, vid)) = best_leaf {
            return Some(vid);
        }

        let mut best_internal: Option<(u64, VersionId)> = None;
        for (vid, version) in &self.versions {
            if protected.contains(vid) {
                continue;
            }
            let key = (version.metadata.timestamp_ms, *vid);
            match best_internal {
                None => best_internal = Some(key),
                Some(prev) if key < prev => best_internal = Some(key),
                _ => {}
            }
        }
        best_internal.map(|(_, vid)| vid)
    }

    fn prune_single_version(&mut self, victim_id: VersionId) -> Result<(), RadixUndoError> {
        let Some(victim) = self.versions.remove(&victim_id) else {
            return Err(RadixUndoError::VersionNotFound {
                version_id: victim_id,
            });
        };

        if let Some(parent_id) = victim.parent {
            if let Some(parent) = self.versions.get_mut(&parent_id) {
                parent.children.retain(|cid| *cid != victim_id);
                for child_id in &victim.children {
                    if !parent.children.contains(child_id) {
                        parent.children.push(*child_id);
                    }
                }
                if parent.preferred_child == Some(victim_id) {
                    parent.preferred_child = victim
                        .preferred_child
                        .filter(|cid| parent.children.contains(cid))
                        .or_else(|| parent.children.last().copied());
                }
            }
        }

        for child_id in &victim.children {
            if let Some(child) = self.versions.get_mut(child_id) {
                child.parent = victim.parent;
            }
        }

        if let Some(root_id) = victim.root_node {
            self.dec_ref(root_id)?;
        }
        Ok(())
    }
}

fn validate_edit_op(op: &EditOp) -> Result<(), RadixUndoError> {
    match op {
        EditOp::Put { key, value } => {
            if key.path.is_empty() {
                return Err(RadixUndoError::EmptyKey);
            }
            if key.path.len() > MAX_KEY_LEN {
                return Err(RadixUndoError::KeyTooLong {
                    len: key.path.len(),
                    max: MAX_KEY_LEN,
                });
            }
            value.validate()
        }
        EditOp::Remove { key } => {
            if key.path.is_empty() {
                return Err(RadixUndoError::EmptyKey);
            }
            if key.path.len() > MAX_KEY_LEN {
                return Err(RadixUndoError::KeyTooLong {
                    len: key.path.len(),
                    max: MAX_KEY_LEN,
                });
            }
            Ok(())
        }
    }
}

fn diff_optional_values(
    before: Option<&(SnapshotKey, SnapshotValue)>,
    after: Option<&(SnapshotKey, SnapshotValue)>,
    out: &mut Vec<DiffEntry>,
) {
    match (before, after) {
        (None, None) => {}
        (Some((k, v)), None) => out.push(DiffEntry {
            key: k.clone(),
            kind: DiffChangeKind::Removed,
            before_hash: Some(v.content_hash()),
            after_hash: None,
            before_bytes: v.estimated_bytes(),
            after_bytes: 0,
        }),
        (None, Some((k, v))) => out.push(DiffEntry {
            key: k.clone(),
            kind: DiffChangeKind::Added,
            before_hash: None,
            after_hash: Some(v.content_hash()),
            before_bytes: 0,
            after_bytes: v.estimated_bytes(),
        }),
        (Some((k1, v1)), Some((k2, v2))) => {
            if k1 == k2 {
                if v1 != v2 {
                    out.push(DiffEntry {
                        key: k1.clone(),
                        kind: DiffChangeKind::Modified,
                        before_hash: Some(v1.content_hash()),
                        after_hash: Some(v2.content_hash()),
                        before_bytes: v1.estimated_bytes(),
                        after_bytes: v2.estimated_bytes(),
                    });
                }
            } else {
                out.push(DiffEntry {
                    key: k1.clone(),
                    kind: DiffChangeKind::Removed,
                    before_hash: Some(v1.content_hash()),
                    after_hash: None,
                    before_bytes: v1.estimated_bytes(),
                    after_bytes: 0,
                });
                out.push(DiffEntry {
                    key: k2.clone(),
                    kind: DiffChangeKind::Added,
                    before_hash: None,
                    after_hash: Some(v2.content_hash()),
                    before_bytes: 0,
                    after_bytes: v2.estimated_bytes(),
                });
            }
        }
    }
}

fn diff_entry_maps(
    before: &BTreeMap<SnapshotKey, SnapshotValue>,
    after: &BTreeMap<SnapshotKey, SnapshotValue>,
    out: &mut Vec<DiffEntry>,
) {
    for (key, val_before) in before {
        match after.get(key) {
            None => out.push(DiffEntry {
                key: key.clone(),
                kind: DiffChangeKind::Removed,
                before_hash: Some(val_before.content_hash()),
                after_hash: None,
                before_bytes: val_before.estimated_bytes(),
                after_bytes: 0,
            }),
            Some(val_after) if val_after != val_before => out.push(DiffEntry {
                key: key.clone(),
                kind: DiffChangeKind::Modified,
                before_hash: Some(val_before.content_hash()),
                after_hash: Some(val_after.content_hash()),
                before_bytes: val_before.estimated_bytes(),
                after_bytes: val_after.estimated_bytes(),
            }),
            Some(_) => {}
        }
    }
    for (key, val_after) in after {
        if !before.contains_key(key) {
            out.push(DiffEntry {
                key: key.clone(),
                kind: DiffChangeKind::Added,
                before_hash: None,
                after_hash: Some(val_after.content_hash()),
                before_bytes: 0,
                after_bytes: val_after.estimated_bytes(),
            });
        }
    }
}

fn common_prefix_len(a: &[u8], b: &[u8]) -> usize {
    let limit = a.len().min(b.len());
    let mut idx = 0usize;
    while idx < limit && a[idx] == b[idx] {
        idx += 1;
    }
    idx
}

fn empty_tree_hash() -> ContentHash {
    ContentHash(fnv_byte(FNV_OFFSET_BASIS, 0x00))
}

fn compute_leaf_hash(prefix: &[u8], key: &SnapshotKey, value: &SnapshotValue) -> ContentHash {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_byte(h, 0xA1);
    h = fnv_u64(h, prefix.len() as u64);
    h = fnv_bytes(h, prefix);
    h = fnv_byte(h, key.domain.domain_byte());
    h = fnv_u64(h, key.path.len() as u64);
    h = fnv_bytes(h, key.path.as_bytes());
    h = fnv_u64(h, value.content_hash().0);
    ContentHash(h)
}

fn compute_branch_hash(
    prefix: &[u8],
    value: Option<&(SnapshotKey, SnapshotValue)>,
    children: &[(u8, ContentHash)],
) -> ContentHash {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_byte(h, 0xB2);
    h = fnv_u64(h, prefix.len() as u64);
    h = fnv_bytes(h, prefix);
    match value {
        Some((key, val)) => {
            h = fnv_byte(h, 1);
            h = fnv_byte(h, key.domain.domain_byte());
            h = fnv_u64(h, key.path.len() as u64);
            h = fnv_bytes(h, key.path.as_bytes());
            h = fnv_u64(h, val.content_hash().0);
        }
        None => {
            h = fnv_byte(h, 0);
        }
    }
    h = fnv_u64(h, children.len() as u64);
    for (edge, child_hash) in children {
        h = fnv_byte(h, *edge);
        h = fnv_u64(h, child_hash.0);
    }
    ContentHash(h)
}

fn fnv_byte(state: u64, byte: u8) -> u64 {
    (state ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn fnv_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        state = fnv_byte(state, byte);
    }
    state
}

fn fnv_u64(state: u64, value: u64) -> u64 {
    fnv_bytes(state, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
