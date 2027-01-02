use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const SNAPSHOT_ENTRY_OVERHEAD: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    ParameterDrag,
    NoteEdit,
    ClipArrange,
    AutomationPoint,
    TrackRouting,
    PluginState,
    CompositeTransaction,
    SystemCheckpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamValue {
    FloatMilli(i64),
    Integer(i64),
    Bool(bool),
    Text(String),
    BytesLen(usize),
}

impl ParamValue {
    pub fn estimated_bytes(&self) -> usize {
        match self {
            Self::FloatMilli(_) | Self::Integer(_) => 16,
            Self::Bool(_) => 8,
            Self::Text(s) => 24 + s.len(),
            Self::BytesLen(n) => 16 + *n,
        }
    }

    pub fn numeric_milli(&self) -> Option<i64> {
        match self {
            Self::FloatMilli(v) => Some(*v),
            Self::Integer(v) => v.checked_mul(1000),
            _ => None,
        }
    }

    fn feed_hash(&self, h: &mut u64) {
        match self {
            Self::FloatMilli(v) => fnv1a_pair(h, 1, &v.to_le_bytes()),
            Self::Integer(v) => fnv1a_pair(h, 2, &v.to_le_bytes()),
            Self::Bool(b) => fnv1a(h, &[3, u8::from(*b)]),
            Self::Text(s) => {
                fnv1a_pair(h, 4, &(s.len() as u64).to_le_bytes());
                fnv1a(h, s.as_bytes());
            }
            Self::BytesLen(n) => fnv1a_pair(h, 5, &(*n as u64).to_le_bytes()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDeltaEntry {
    pub state_key: String,
    pub before: Option<ParamValue>,
    pub after: Option<ParamValue>,
    pub delta_bytes: usize,
}

impl StateDeltaEntry {
    pub fn new(
        k: impl Into<String>,
        before: Option<ParamValue>,
        after: Option<ParamValue>,
    ) -> Self {
        let state_key = k.into();
        let delta_bytes = calc_delta_bytes(&state_key, &before, &after);
        Self {
            state_key,
            before,
            after,
            delta_bytes,
        }
    }
}

fn calc_delta_bytes(key: &str, before: &Option<ParamValue>, after: &Option<ParamValue>) -> usize {
    32 + key.len()
        + before.as_ref().map_or(8, ParamValue::estimated_bytes)
        + after.as_ref().map_or(8, ParamValue::estimated_bytes)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoalesceKey {
    pub target_domain: String,
    pub target_id: String,
    pub parameter_id: String,
    pub gesture_id: u64,
}

impl CoalesceKey {
    pub fn new(d: impl Into<String>, t: impl Into<String>, p: impl Into<String>, g: u64) -> Self {
        Self {
            target_domain: d.into(),
            target_id: t.into(),
            parameter_id: p.into(),
            gesture_id: g,
        }
    }

    pub fn matches(&self, o: &Self, same_g: bool) -> bool {
        self.target_domain == o.target_domain
            && self.target_id == o.target_id
            && self.parameter_id == o.parameter_id
            && (!same_g || self.gesture_id == o.gesture_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub label: String,
    pub kind: CommandKind,
    pub timestamp_ms: u64,
    pub coalesce_key: Option<CoalesceKey>,
    pub deltas: Vec<StateDeltaEntry>,
    pub extra_payload_bytes: usize,
    pub allow_coalesce: bool,
}

impl CommandSpec {
    pub fn new(
        label: impl Into<String>,
        kind: CommandKind,
        ts: u64,
        deltas: Vec<StateDeltaEntry>,
    ) -> Self {
        Self {
            label: label.into(),
            kind,
            timestamp_ms: ts,
            coalesce_key: None,
            deltas,
            extra_payload_bytes: 0,
            allow_coalesce: false,
        }
    }

    pub fn with_coalesce_key(mut self, key: CoalesceKey) -> Self {
        self.coalesce_key = Some(key);
        self.allow_coalesce = true;
        self
    }

    pub fn with_extra_payload_bytes(mut self, bytes: usize) -> Self {
        self.extra_payload_bytes = bytes;
        self
    }

    pub fn estimated_delta_bytes(&self) -> usize {
        self.deltas
            .iter()
            .fold(self.label.len() + self.extra_payload_bytes, |a, d| {
                a.saturating_add(d.delta_bytes)
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalesceWindowPolicy {
    pub enabled: bool,
    pub window_ms: u64,
    pub max_merged_updates: u32,
    pub max_numeric_span_milli: i64,
    pub require_same_gesture: bool,
    pub break_on_save_point: bool,
    pub break_on_checkpoint: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPolicy {
    pub enabled: bool,
    pub checkpoint_interval_steps: usize,
    pub checkpoint_interval_bytes: usize,
    pub max_replay_cost_steps: usize,
    pub compress_after_age_steps: usize,
    pub compression_ratio_percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PruneStrategy {
    LruInactiveBranchFirst,
    DeepestInactiveLeafFirst,
    OldestTimestampFirst,
    LargestPayloadFirst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetPolicy {
    pub max_total_bytes: usize,
    pub target_bytes_after_prune: usize,
    pub max_total_nodes: usize,
    pub max_tree_depth: usize,
    pub max_branches: usize,
    pub preserve_active_lineage: bool,
    pub preserve_save_point: bool,
    pub preserve_pinned_checkpoints: bool,
    pub strategy: PruneStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionPolicy {
    pub max_nesting_depth: usize,
    pub max_sub_commands_per_tx: usize,
    pub commit_empty_as_noop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyTrackingPolicy {
    pub hash_equivalence_clean: bool,
    pub track_autosave_separately: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoTreeConfig {
    pub coalesce: CoalesceWindowPolicy,
    pub snapshot: SnapshotPolicy,
    pub memory_budget: MemoryBudgetPolicy,
    pub transaction: TransactionPolicy,
    pub dirty_tracking: DirtyTrackingPolicy,
    pub node_base_overhead_bytes: usize,
}

impl Default for UndoTreeConfig {
    fn default() -> Self {
        Self {
            coalesce: CoalesceWindowPolicy {
                enabled: true,
                window_ms: 350,
                max_merged_updates: 128,
                max_numeric_span_milli: 500_000,
                require_same_gesture: true,
                break_on_save_point: true,
                break_on_checkpoint: true,
            },
            snapshot: SnapshotPolicy {
                enabled: true,
                checkpoint_interval_steps: 16,
                checkpoint_interval_bytes: 65_536,
                max_replay_cost_steps: 32,
                compress_after_age_steps: 24,
                compression_ratio_percent: 45,
            },
            memory_budget: MemoryBudgetPolicy {
                max_total_bytes: 8 * 1024 * 1024,
                target_bytes_after_prune: 6 * 1024 * 1024,
                max_total_nodes: 4096,
                max_tree_depth: 512,
                max_branches: 64,
                preserve_active_lineage: true,
                preserve_save_point: true,
                preserve_pinned_checkpoints: true,
                strategy: PruneStrategy::LruInactiveBranchFirst,
            },
            transaction: TransactionPolicy {
                max_nesting_depth: 8,
                max_sub_commands_per_tx: 1024,
                commit_empty_as_noop: true,
            },
            dirty_tracking: DirtyTrackingPolicy {
                hash_equivalence_clean: true,
                track_autosave_separately: true,
            },
            node_base_overhead_bytes: 128,
        }
    }
}

fn req(ok: bool, msg: &str) -> Result<(), UndoTreeError> {
    if ok {
        Ok(())
    } else {
        Err(UndoTreeError::InvalidConfig(msg.to_string()))
    }
}

impl UndoTreeConfig {
    pub fn validate(&self) -> Result<(), UndoTreeError> {
        let (c, s, m, t) = (
            &self.coalesce,
            &self.snapshot,
            &self.memory_budget,
            &self.transaction,
        );
        req(!c.enabled || c.window_ms > 0, "时间窗口毫秒数必须大于零")?;
        req(
            !c.enabled || c.max_merged_updates > 0,
            "最大合并次数必须大于零",
        )?;
        req(
            !c.enabled || c.max_numeric_span_milli > 0,
            "最大数值跨度阈值必须大于零",
        )?;
        req(
            !s.enabled || s.checkpoint_interval_steps > 0,
            "检查点步数间隔必须大于零",
        )?;
        req(
            !s.enabled || s.checkpoint_interval_bytes > 0,
            "检查点字节间隔必须大于零",
        )?;
        req(
            !s.enabled || s.max_replay_cost_steps > 0,
            "最大回放步数上限必须大于零",
        )?;
        req(
            !s.enabled || (10..=100).contains(&s.compression_ratio_percent),
            "快照压缩比例必须在10到100之间",
        )?;
        req(m.max_total_bytes >= 512, "内存总配额不得低于512字节")?;
        req(
            m.target_bytes_after_prune > 0 && m.target_bytes_after_prune <= m.max_total_bytes,
            "目标字节水位无效",
        )?;
        req(m.max_total_nodes >= 2, "节点总量上限不得低于2")?;
        req(m.max_tree_depth >= 1, "最大深度不得低于1")?;
        req(m.max_branches >= 1, "最大分支数不得低于1")?;
        req(t.max_nesting_depth > 0, "最大嵌套深度必须大于零")?;
        req(t.max_sub_commands_per_tx > 0, "最大子命令数必须大于零")?;
        req(self.node_base_overhead_bytes > 0, "基础内存开销必须大于零")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoTreeError {
    InvalidConfig(String),
    NodeNotFound(NodeId),
    BookmarkNotFound(String),
    EmptyLabel,
    EmptyCommandDeltas,
    CannotUndoAtRoot,
    CannotRedoAtLeaf,
    ChildNotAttached(NodeId, NodeId),
    TransactionActive(usize, String),
    NoActiveTransaction,
    TransactionIdMismatch(TransactionId, TransactionId),
    TransactionNestingExceeded(usize),
    TransactionSubCommandLimitExceeded(usize),
    EmptyTransactionCommitForbidden,
    TimestampRegression(u64, u64),
    SnapshotNotFound(NodeId),
    IntegrityViolation(String),
}

impl fmt::Display for UndoTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(m) => write!(f, "配置校验失败：{}", m),
            Self::NodeNotFound(id) => write!(f, "未找到历史树节点：{}", id.0),
            Self::BookmarkNotFound(n) => write!(f, "未找到历史书签：{}", n),
            Self::EmptyLabel => f.write_str("命令或事务标签不能为空"),
            Self::EmptyCommandDeltas => f.write_str("命令变更列表不能为空"),
            Self::CannotUndoAtRoot => f.write_str("当前已位于历史树根节点，无法继续撤销"),
            Self::CannotRedoAtLeaf => f.write_str("当前节点没有可重做的子分支"),
            Self::ChildNotAttached(p, c) => {
                write!(f, "节点 {} 不是父节点 {} 的直接子分支", c.0, p.0)
            }
            Self::TransactionActive(d, op) => {
                write!(f, "存在 {} 层未提交复合事务，禁止操作：{}", d, op)
            }
            Self::NoActiveTransaction => f.write_str("当前不存在活跃的复合事务"),
            Self::TransactionIdMismatch(r, a) => {
                write!(f, "复合事务标识不匹配：要求 {}，实际 {}", r.0, a.0)
            }
            Self::TransactionNestingExceeded(m) => write!(f, "复合事务嵌套层级超过上限：{}", m),
            Self::TransactionSubCommandLimitExceeded(m) => {
                write!(f, "复合事务内子命令数超过上限：{}", m)
            }
            Self::EmptyTransactionCommitForbidden => f.write_str("禁止提交空复合事务"),
            Self::TimestampRegression(p, n) => write!(f, "事件时间戳倒退：{} -> {}", p, n),
            Self::SnapshotNotFound(id) => write!(f, "节点 {} 不存在全量检查点快照", id.0),
            Self::IntegrityViolation(m) => write!(f, "历史树完整性校验异常：{}", m),
        }
    }
}

impl std::error::Error for UndoTreeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryNode {
    pub id: NodeId,
    pub parent_id: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub preferred_child_id: Option<NodeId>,
    pub depth: usize,
    pub label: String,
    pub kind: CommandKind,
    pub last_updated_ms: u64,
    pub last_accessed_seq: u64,
    pub coalesce_key: Option<CoalesceKey>,
    pub coalesced_count: u32,
    pub coalesce_sealed: bool,
    pub deltas: Vec<StateDeltaEntry>,
    pub payload_bytes: usize,
    pub state_hash: u64,
    pub steps_since_checkpoint: usize,
    pub bytes_since_checkpoint: usize,
    pub transaction_sub_count: usize,
    pub bookmarks: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSnapshot {
    pub id: SnapshotId,
    pub node_id: NodeId,
    pub state_entries: BTreeMap<String, ParamValue>,
    pub uncompressed_bytes: usize,
    pub stored_bytes: usize,
    pub is_compressed: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenTx {
    id: TransactionId,
    label: String,
    last_ts: u64,
    coalesce_key: Option<CoalesceKey>,
    deltas: Vec<StateDeltaEntry>,
    subs: usize,
    extra_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecuteOutcome {
    pub node_id: NodeId,
    pub coalesced: bool,
    pub coalesced_count: u32,
    pub created_new_branch: bool,
    pub checkpoint_created: bool,
    pub pruned_nodes: usize,
    pub reclaimed_bytes: usize,
    pub state_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationStep {
    pub node_id: NodeId,
    pub is_undo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationPlan {
    pub to_node: NodeId,
    pub lca_node: NodeId,
    pub undo_steps: Vec<NavigationStep>,
    pub redo_steps: Vec<NavigationStep>,
    pub total_steps: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconstructionPlan {
    pub target_node: NodeId,
    pub base_snapshot_node: NodeId,
    pub base_snapshot_id: SnapshotId,
    pub replay_nodes: Vec<NodeId>,
    pub replay_step_count: usize,
    pub exceeds_replay_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneReport {
    pub evicted_nodes: Vec<NodeId>,
    pub reclaimed_bytes: usize,
    pub compressed_snapshots: usize,
    pub remaining_nodes: usize,
    pub remaining_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtyReason {
    CleanAtSavePoint,
    CleanByStateHashMatch,
    UnsavedEditsOnSavedBranch,
    DivergedToAlternateBranch,
    SavePointPruned,
    NeverSavedWithEdits,
    UncommittedTransactionOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyStateReport {
    pub is_dirty: bool,
    pub is_autosave_dirty: bool,
    pub saved_node_exists: bool,
    pub steps_from_save_point: Option<usize>,
    pub on_saved_branch: bool,
    pub save_revision: u64,
    pub reason: DirtyReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchSummary {
    pub leaf_node_id: NodeId,
    pub depth: usize,
    pub fork_ancestor_id: NodeId,
    pub is_active_branch: bool,
    pub contains_save_point: bool,
    pub branch_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeIntegrityReport {
    pub is_valid: bool,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeTelemetrySnapshot {
    pub total_nodes: usize,
    pub total_snapshots: usize,
    pub total_bytes: usize,
    pub total_commands_executed: u64,
    pub total_coalesced_merges: u64,
    pub total_transactions_committed: u64,
    pub total_nodes_pruned: u64,
    pub is_dirty: bool,
}

#[derive(Debug, Clone)]
pub struct UndoRedoCommandCoalesceTree {
    cfg: UndoTreeConfig,
    root_id: NodeId,
    cur_id: NodeId,
    next_nid: u64,
    next_sid: u64,
    next_tid: u64,
    clock: u64,
    last_ts: u64,
    nodes: BTreeMap<NodeId, HistoryNode>,
    snaps: BTreeMap<NodeId, StateSnapshot>,
    bookmarks: BTreeMap<String, NodeId>,
    state: BTreeMap<String, ParamValue>,
    txs: Vec<OpenTx>,
    saved_id: Option<NodeId>,
    saved_hash: u64,
    save_rev: u64,
    auto_id: Option<NodeId>,
    auto_hash: u64,
    delta_bytes: usize,
    snap_bytes: usize,
    cmd_cnt: u64,
    merge_cnt: u64,
    tx_cnt: u64,
    prune_cnt: u64,
}

fn fnv1a(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_pair(hash: &mut u64, tag: u8, bytes: &[u8]) {
    fnv1a(hash, &[tag]);
    fnv1a(hash, bytes);
}

pub fn compute_state_hash(state: &BTreeMap<String, ParamValue>) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a(&mut h, &(state.len() as u64).to_le_bytes());
    for (k, v) in state {
        fnv1a(&mut h, &(k.len() as u64).to_le_bytes());
        fnv1a(&mut h, k.as_bytes());
        v.feed_hash(&mut h);
    }
    h
}

fn estimate_snap_bytes(state: &BTreeMap<String, ParamValue>) -> usize {
    state.iter().fold(64usize, |a, (k, v)| {
        a.saturating_add(SNAPSHOT_ENTRY_OVERHEAD + k.len() + v.estimated_bytes())
    })
}

fn apply_deltas(state: &mut BTreeMap<String, ParamValue>, deltas: &[StateDeltaEntry], fwd: bool) {
    let mut step = |k: &str, val: &Option<ParamValue>| match val {
        Some(v) => {
            state.insert(k.to_string(), v.clone());
        }
        None => {
            state.remove(k);
        }
    };
    if fwd {
        deltas.iter().for_each(|d| step(&d.state_key, &d.after));
    } else {
        deltas
            .iter()
            .rev()
            .for_each(|d| step(&d.state_key, &d.before));
    }
}

fn merge_deltas(existing: &mut Vec<StateDeltaEntry>, incoming: &[StateDeltaEntry]) {
    for inc in incoming {
        if let Some(cur) = existing.iter_mut().find(|c| c.state_key == inc.state_key) {
            cur.after = inc.after.clone();
            cur.delta_bytes = calc_delta_bytes(&cur.state_key, &cur.before, &cur.after);
        } else {
            existing.push(inc.clone());
        }
    }
}

fn span_ok(existing: &[StateDeltaEntry], incoming: &[StateDeltaEntry], max: i64) -> bool {
    for inc in incoming {
        let Some(after_n) = inc.after.as_ref().and_then(ParamValue::numeric_milli) else {
            continue;
        };
        for cur in existing.iter().filter(|c| c.state_key == inc.state_key) {
            if cur
                .before
                .as_ref()
                .and_then(ParamValue::numeric_milli)
                .is_some_and(|b| after_n.saturating_sub(b).saturating_abs() > max)
            {
                return false;
            }
        }
    }
    true
}

fn mk_outcome(
    node_id: NodeId,
    coalesced: bool,
    coalesced_count: u32,
    created_new_branch: bool,
    checkpoint_created: bool,
    pr: (usize, usize),
    state_hash: u64,
) -> ExecuteOutcome {
    ExecuteOutcome {
        node_id,
        coalesced,
        coalesced_count,
        created_new_branch,
        checkpoint_created,
        pruned_nodes: pr.0,
        reclaimed_bytes: pr.1,
        state_hash,
    }
}

impl UndoRedoCommandCoalesceTree {
    pub fn new(
        cfg: UndoTreeConfig,
        state: BTreeMap<String, ParamValue>,
        ts: u64,
    ) -> Result<Self, UndoTreeError> {
        cfg.validate()?;
        let (root, h, pay, sb) = (
            NodeId(0),
            compute_state_hash(&state),
            cfg.node_base_overhead_bytes,
            estimate_snap_bytes(&state),
        );
        let rnode = HistoryNode {
            id: root,
            parent_id: None,
            children: Vec::new(),
            preferred_child_id: None,
            depth: 0,
            label: "初始工程状态".to_string(),
            kind: CommandKind::SystemCheckpoint,
            last_updated_ms: ts,
            last_accessed_seq: 1,
            coalesce_key: None,
            coalesced_count: 1,
            coalesce_sealed: true,
            deltas: Vec::new(),
            payload_bytes: pay,
            state_hash: h,
            steps_since_checkpoint: 0,
            bytes_since_checkpoint: 0,
            transaction_sub_count: 0,
            bookmarks: BTreeSet::new(),
        };
        let rsnap = StateSnapshot {
            id: SnapshotId(1),
            node_id: root,
            state_entries: state.clone(),
            uncompressed_bytes: sb,
            stored_bytes: sb,
            is_compressed: false,
            pinned: true,
        };
        Ok(Self {
            cfg,
            root_id: root,
            cur_id: root,
            next_nid: 1,
            next_sid: 2,
            next_tid: 1,
            clock: 1,
            last_ts: ts,
            nodes: BTreeMap::from([(root, rnode)]),
            snaps: BTreeMap::from([(root, rsnap)]),
            bookmarks: BTreeMap::new(),
            state,
            txs: Vec::new(),
            saved_id: Some(root),
            saved_hash: h,
            save_rev: 0,
            auto_id: Some(root),
            auto_hash: h,
            delta_bytes: pay,
            snap_bytes: sb,
            cmd_cnt: 0,
            merge_cnt: 0,
            tx_cnt: 0,
            prune_cnt: 0,
        })
    }

    pub fn config(&self) -> &UndoTreeConfig {
        &self.cfg
    }
    pub fn root_id(&self) -> NodeId {
        self.root_id
    }
    pub fn current_node_id(&self) -> NodeId {
        self.cur_id
    }
    pub fn current_state(&self) -> &BTreeMap<String, ParamValue> {
        &self.state
    }
    pub fn current_state_hash(&self) -> u64 {
        compute_state_hash(&self.state)
    }
    pub fn node(&self, id: NodeId) -> Option<&HistoryNode> {
        self.nodes.get(&id)
    }
    pub fn snapshot_for_node(&self, id: NodeId) -> Option<&StateSnapshot> {
        self.snaps.get(&id)
    }
    pub fn active_transaction_depth(&self) -> usize {
        self.txs.len()
    }

    pub fn seal_coalesce_window(&mut self) {
        if let Some(n) = self.nodes.get_mut(&self.cur_id) {
            n.coalesce_sealed = true;
        }
    }

    fn bump(&mut self) -> u64 {
        self.clock = self.clock.saturating_add(1);
        self.clock
    }

    fn touch(&mut self, id: NodeId) {
        let s = self.bump();
        if let Some(n) = self.nodes.get_mut(&id) {
            n.last_accessed_seq = s;
        }
    }

    fn no_tx(&self, op: &str) -> Result<(), UndoTreeError> {
        if self.txs.is_empty() {
            Ok(())
        } else {
            Err(UndoTreeError::TransactionActive(
                self.txs.len(),
                op.to_string(),
            ))
        }
    }

    fn check_ts(&self, ts: u64) -> Result<(), UndoTreeError> {
        if ts < self.last_ts {
            Err(UndoTreeError::TimestampRegression(self.last_ts, ts))
        } else {
            Ok(())
        }
    }

    fn get_node(&self, id: NodeId) -> Result<&HistoryNode, UndoTreeError> {
        self.nodes.get(&id).ok_or(UndoTreeError::NodeNotFound(id))
    }

    pub fn execute_command(&mut self, cmd: CommandSpec) -> Result<ExecuteOutcome, UndoTreeError> {
        if cmd.label.trim().is_empty() {
            return Err(UndoTreeError::EmptyLabel);
        }
        if cmd.deltas.is_empty() {
            return Err(UndoTreeError::EmptyCommandDeltas);
        }
        self.check_ts(cmd.timestamp_ms)?;
        if !self.txs.is_empty() {
            let max = self.cfg.transaction.max_sub_commands_per_tx;
            let idx = self.txs.len() - 1;
            if self.txs[idx].subs >= max {
                return Err(UndoTreeError::TransactionSubCommandLimitExceeded(max));
            }
            apply_deltas(&mut self.state, &cmd.deltas, true);
            self.last_ts = cmd.timestamp_ms;
            let tx = &mut self.txs[idx];
            tx.last_ts = cmd.timestamp_ms;
            tx.subs += 1;
            tx.extra_bytes = tx.extra_bytes.saturating_add(cmd.extra_payload_bytes);
            tx.deltas.extend(cmd.deltas);
            return Ok(mk_outcome(
                self.cur_id,
                false,
                0,
                false,
                false,
                (0, 0),
                compute_state_hash(&self.state),
            ));
        }
        self.commit_cmd(cmd, 0)
    }

    fn can_coalesce(&self, cmd: &CommandSpec) -> bool {
        let p = &self.cfg.coalesce;
        let (Some(ik), Some(cur)) = (&cmd.coalesce_key, self.nodes.get(&self.cur_id)) else {
            return false;
        };
        let Some(ck) = &cur.coalesce_key else {
            return false;
        };
        p.enabled
            && cmd.allow_coalesce
            && cur.id != self.root_id
            && !cur.coalesce_sealed
            && cur.children.is_empty()
            && cur.kind == cmd.kind
            && !(p.break_on_checkpoint && self.snaps.contains_key(&cur.id))
            && !(p.break_on_save_point && self.saved_id == Some(cur.id))
            && cur.coalesced_count < p.max_merged_updates
            && ck.matches(ik, p.require_same_gesture)
            && cmd.timestamp_ms.saturating_sub(cur.last_updated_ms) <= p.window_ms
            && span_ok(&cur.deltas, &cmd.deltas, p.max_numeric_span_milli)
    }

    fn maybe_prune(&mut self) -> (usize, usize) {
        if self.within_budget(self.cfg.memory_budget.max_total_bytes) {
            (0, 0)
        } else {
            let r = self.prune_to_budget();
            (r.evicted_nodes.len(), r.reclaimed_bytes)
        }
    }

    fn commit_cmd(
        &mut self,
        cmd: CommandSpec,
        tx_subs: usize,
    ) -> Result<ExecuteOutcome, UndoTreeError> {
        self.last_ts = cmd.timestamp_ms;
        apply_deltas(&mut self.state, &cmd.deltas, true);
        let new_h = compute_state_hash(&self.state);
        self.cmd_cnt = self.cmd_cnt.saturating_add(1);

        if self.can_coalesce(&cmd) {
            let seq = self.bump();
            let base = self.cfg.node_base_overhead_bytes;
            let cur = self
                .nodes
                .get_mut(&self.cur_id)
                .ok_or(UndoTreeError::NodeNotFound(self.cur_id))?;
            let old_p = cur.payload_bytes;
            merge_deltas(&mut cur.deltas, &cmd.deltas);
            cur.last_updated_ms = cmd.timestamp_ms;
            cur.last_accessed_seq = seq;
            cur.coalesced_count = cur.coalesced_count.saturating_add(1);
            cur.state_hash = new_h;
            let new_p = cur
                .deltas
                .iter()
                .fold(base + cur.label.len() + cmd.extra_payload_bytes, |a, d| {
                    a.saturating_add(d.delta_bytes)
                });
            cur.payload_bytes = new_p;
            let (nid, cnt) = (cur.id, cur.coalesced_count);
            self.delta_bytes = self.delta_bytes.saturating_sub(old_p).saturating_add(new_p);
            self.merge_cnt = self.merge_cnt.saturating_add(1);
            let pr = self.maybe_prune();
            return Ok(mk_outcome(nid, true, cnt, false, false, pr, new_h));
        }

        let pid = self.cur_id;
        let p = self.get_node(pid)?;
        let (pd, ps, pb, fork) = (
            p.depth,
            p.steps_since_checkpoint,
            p.bytes_since_checkpoint,
            !p.children.is_empty(),
        );
        let nid = NodeId(self.next_nid);
        self.next_nid = self.next_nid.saturating_add(1);
        let seq = self.bump();
        let pay = self
            .cfg
            .node_base_overhead_bytes
            .saturating_add(cmd.estimated_delta_bytes());
        let (ns, nb) = (ps.saturating_add(1), pb.saturating_add(pay));
        let sp = &self.cfg.snapshot;
        let ckpt = sp.enabled
            && (ns >= sp.checkpoint_interval_steps || nb >= sp.checkpoint_interval_bytes);

        self.nodes.insert(
            nid,
            HistoryNode {
                id: nid,
                parent_id: Some(pid),
                children: Vec::new(),
                preferred_child_id: None,
                depth: pd.saturating_add(1),
                label: cmd.label,
                kind: cmd.kind,
                last_updated_ms: cmd.timestamp_ms,
                last_accessed_seq: seq,
                coalesce_key: cmd.coalesce_key,
                coalesced_count: 1,
                coalesce_sealed: !cmd.allow_coalesce || ckpt,
                deltas: cmd.deltas,
                payload_bytes: pay,
                state_hash: new_h,
                steps_since_checkpoint: if ckpt { 0 } else { ns },
                bytes_since_checkpoint: if ckpt { 0 } else { nb },
                transaction_sub_count: tx_subs,
                bookmarks: BTreeSet::new(),
            },
        );
        if let Some(par) = self.nodes.get_mut(&pid) {
            par.children.push(nid);
            par.preferred_child_id = Some(nid);
            par.coalesce_sealed = true;
            par.last_accessed_seq = seq;
        }
        self.cur_id = nid;
        self.delta_bytes = self.delta_bytes.saturating_add(pay);
        if ckpt {
            self.insert_snap(nid, self.state.clone(), false);
        }
        let pr = self.maybe_prune();
        Ok(mk_outcome(nid, false, 1, fork, ckpt, pr, new_h))
    }

    fn insert_snap(
        &mut self,
        nid: NodeId,
        state: BTreeMap<String, ParamValue>,
        pinned: bool,
    ) -> SnapshotId {
        let id = SnapshotId(self.next_sid);
        self.next_sid = self.next_sid.saturating_add(1);
        let raw = estimate_snap_bytes(&state);
        let s = StateSnapshot {
            id,
            node_id: nid,
            state_entries: state,
            uncompressed_bytes: raw,
            stored_bytes: raw,
            is_compressed: false,
            pinned,
        };
        if let Some(old) = self.snaps.insert(nid, s) {
            self.snap_bytes = self.snap_bytes.saturating_sub(old.stored_bytes);
        }
        self.snap_bytes = self.snap_bytes.saturating_add(raw);
        if let Some(n) = self.nodes.get_mut(&nid) {
            n.steps_since_checkpoint = 0;
            n.bytes_since_checkpoint = 0;
            n.coalesce_sealed |= pinned;
        }
        id
    }

    pub fn begin_transaction(
        &mut self,
        label: impl Into<String>,
        ts: u64,
        key: Option<CoalesceKey>,
    ) -> Result<TransactionId, UndoTreeError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(UndoTreeError::EmptyLabel);
        }
        self.check_ts(ts)?;
        if self.txs.len() >= self.cfg.transaction.max_nesting_depth {
            return Err(UndoTreeError::TransactionNestingExceeded(
                self.cfg.transaction.max_nesting_depth,
            ));
        }
        let id = TransactionId(self.next_tid);
        self.next_tid = self.next_tid.saturating_add(1);
        self.last_ts = ts;
        self.txs.push(OpenTx {
            id,
            label,
            last_ts: ts,
            coalesce_key: key,
            deltas: Vec::new(),
            subs: 0,
            extra_bytes: 0,
        });
        Ok(id)
    }

    fn pop_tx(&mut self, id: TransactionId) -> Result<OpenTx, UndoTreeError> {
        let top = self.txs.last().ok_or(UndoTreeError::NoActiveTransaction)?;
        if top.id != id {
            return Err(UndoTreeError::TransactionIdMismatch(top.id, id));
        }
        self.txs.pop().ok_or(UndoTreeError::NoActiveTransaction)
    }

    pub fn commit_transaction(
        &mut self,
        id: TransactionId,
        ts: u64,
    ) -> Result<Option<ExecuteOutcome>, UndoTreeError> {
        self.check_ts(ts)?;
        let tx = self.pop_tx(id)?;
        if tx.deltas.is_empty() {
            if self.cfg.transaction.commit_empty_as_noop {
                self.last_ts = ts;
                return Ok(None);
            }
            return Err(UndoTreeError::EmptyTransactionCommitForbidden);
        }
        if let Some(p) = self.txs.last_mut() {
            let subs = p.subs.saturating_add(tx.subs);
            if subs > self.cfg.transaction.max_sub_commands_per_tx {
                apply_deltas(&mut self.state, &tx.deltas, false);
                return Err(UndoTreeError::TransactionSubCommandLimitExceeded(
                    self.cfg.transaction.max_sub_commands_per_tx,
                ));
            }
            p.subs = subs;
            p.extra_bytes = p.extra_bytes.saturating_add(tx.extra_bytes);
            p.last_ts = ts;
            p.deltas.extend(tx.deltas);
            self.last_ts = ts;
            self.tx_cnt = self.tx_cnt.saturating_add(1);
            return Ok(None);
        }
        apply_deltas(&mut self.state, &tx.deltas, false);
        let mut compacted = Vec::new();
        merge_deltas(&mut compacted, &tx.deltas);
        let spec = CommandSpec {
            label: tx.label,
            kind: CommandKind::CompositeTransaction,
            timestamp_ms: ts.max(tx.last_ts),
            allow_coalesce: tx.coalesce_key.is_some(),
            coalesce_key: tx.coalesce_key,
            deltas: compacted,
            extra_payload_bytes: tx.extra_bytes,
        };
        let out = self.commit_cmd(spec, tx.subs)?;
        self.tx_cnt = self.tx_cnt.saturating_add(1);
        Ok(Some(out))
    }

    pub fn rollback_transaction(&mut self, id: TransactionId) -> Result<usize, UndoTreeError> {
        let tx = self.pop_tx(id)?;
        apply_deltas(&mut self.state, &tx.deltas, false);
        Ok(tx.subs)
    }

    pub fn abort_all_transactions(&mut self) -> usize {
        let mut total = 0usize;
        while let Some(tx) = self.txs.pop() {
            total = total.saturating_add(tx.subs);
            apply_deltas(&mut self.state, &tx.deltas, false);
        }
        total
    }

    pub fn undo(&mut self) -> Result<NodeId, UndoTreeError> {
        self.no_tx("撤销")?;
        let leaving = self.cur_id;
        let cur = self.get_node(leaving)?;
        let pid = cur.parent_id.ok_or(UndoTreeError::CannotUndoAtRoot)?;
        let deltas = cur.deltas.clone();
        apply_deltas(&mut self.state, &deltas, false);
        if let Some(n) = self.nodes.get_mut(&leaving) {
            n.coalesce_sealed = true;
        }
        if let Some(p) = self.nodes.get_mut(&pid) {
            p.preferred_child_id = Some(leaving);
        }
        self.cur_id = pid;
        self.touch(pid);
        Ok(pid)
    }

    pub fn undo_steps(&mut self, steps: usize) -> Result<Vec<NodeId>, UndoTreeError> {
        self.no_tx("批量撤销")?;
        (0..steps).map(|_| self.undo()).collect()
    }

    pub fn redo(&mut self) -> Result<NodeId, UndoTreeError> {
        self.no_tx("重做")?;
        let cur = self.get_node(self.cur_id)?;
        let target = match cur.preferred_child_id {
            Some(c) if cur.children.contains(&c) => c,
            _ => cur
                .children
                .last()
                .copied()
                .ok_or(UndoTreeError::CannotRedoAtLeaf)?,
        };
        self.redo_branch(target)
    }

    pub fn redo_branch(&mut self, child_id: NodeId) -> Result<NodeId, UndoTreeError> {
        self.no_tx("切换子分支重做")?;
        let cid = self.cur_id;
        if !self.get_node(cid)?.children.contains(&child_id) {
            return Err(UndoTreeError::ChildNotAttached(cid, child_id));
        }
        let deltas = self.get_node(child_id)?.deltas.clone();
        apply_deltas(&mut self.state, &deltas, true);
        if let Some(c) = self.nodes.get_mut(&cid) {
            c.preferred_child_id = Some(child_id);
        }
        self.cur_id = child_id;
        self.touch(child_id);
        Ok(child_id)
    }

    fn lineage(&self, target: NodeId) -> Result<Vec<NodeId>, UndoTreeError> {
        let (mut chain, mut cur, lim) = (Vec::new(), Some(target), self.nodes.len() + 1);
        while let Some(id) = cur {
            if chain.len() >= lim {
                return Err(UndoTreeError::IntegrityViolation(
                    "检测到父链环形引用".to_string(),
                ));
            }
            let n = self.get_node(id)?;
            chain.push(id);
            cur = n.parent_id;
        }
        chain.reverse();
        Ok(chain)
    }

    pub fn active_lineage(&self) -> Vec<NodeId> {
        self.lineage(self.cur_id).map_or_else(|_| Vec::new(), |v| v)
    }

    pub fn plan_navigation(&self, target: NodeId) -> Result<NavigationPlan, UndoTreeError> {
        let (fc, tc) = (self.lineage(self.cur_id)?, self.lineage(target)?);
        let common = fc.iter().zip(tc.iter()).take_while(|(a, b)| a == b).count();
        let lca_node = if common > 0 {
            fc[common - 1]
        } else {
            self.root_id
        };
        let undo_steps: Vec<_> = fc[common..]
            .iter()
            .rev()
            .map(|&node_id| NavigationStep {
                node_id,
                is_undo: true,
            })
            .collect();
        let redo_steps: Vec<_> = tc[common..]
            .iter()
            .map(|&node_id| NavigationStep {
                node_id,
                is_undo: false,
            })
            .collect();
        let total_steps = undo_steps.len().saturating_add(redo_steps.len());
        Ok(NavigationPlan {
            to_node: target,
            lca_node,
            undo_steps,
            redo_steps,
            total_steps,
        })
    }

    pub fn jump_to(&mut self, target: NodeId) -> Result<NavigationPlan, UndoTreeError> {
        self.no_tx("跨分支跳转")?;
        let plan = self.plan_navigation(target)?;
        for _ in &plan.undo_steps {
            self.undo()?;
        }
        for s in &plan.redo_steps {
            self.redo_branch(s.node_id)?;
        }
        Ok(plan)
    }

    pub fn set_bookmark(
        &mut self,
        nid: NodeId,
        name: impl Into<String>,
    ) -> Result<(), UndoTreeError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(UndoTreeError::EmptyLabel);
        }
        let _ = self.get_node(nid)?;
        if let Some(prev) = self.bookmarks.insert(name.clone(), nid) {
            if let Some(n) = self.nodes.get_mut(&prev) {
                n.bookmarks.remove(&name);
            }
        }
        if let Some(n) = self.nodes.get_mut(&nid) {
            n.bookmarks.insert(name);
        }
        self.touch(nid);
        Ok(())
    }

    pub fn remove_bookmark(&mut self, name: &str) -> Result<NodeId, UndoTreeError> {
        let nid = self
            .bookmarks
            .remove(name)
            .ok_or_else(|| UndoTreeError::BookmarkNotFound(name.to_string()))?;
        if let Some(n) = self.nodes.get_mut(&nid) {
            n.bookmarks.remove(name);
        }
        Ok(nid)
    }

    pub fn jump_to_bookmark(&mut self, name: &str) -> Result<NavigationPlan, UndoTreeError> {
        let nid = *self
            .bookmarks
            .get(name)
            .ok_or_else(|| UndoTreeError::BookmarkNotFound(name.to_string()))?;
        self.jump_to(nid)
    }

    pub fn pin_checkpoint(&mut self, nid: NodeId, _ts: u64) -> Result<SnapshotId, UndoTreeError> {
        self.no_tx("固定检查点快照")?;
        let _ = self.get_node(nid)?;
        if let Some(s) = self.snaps.get_mut(&nid) {
            s.pinned = true;
            let id = s.id;
            if let Some(n) = self.nodes.get_mut(&nid) {
                n.coalesce_sealed = true;
            }
            return Ok(id);
        }
        let st = self.reconstruct_state_at(nid)?;
        let id = self.insert_snap(nid, st, true);
        self.touch(nid);
        Ok(id)
    }

    pub fn unpin_checkpoint(&mut self, nid: NodeId) -> Result<(), UndoTreeError> {
        let _ = self.get_node(nid)?;
        let s = self
            .snaps
            .get_mut(&nid)
            .ok_or(UndoTreeError::SnapshotNotFound(nid))?;
        if nid != self.root_id {
            s.pinned = false;
        }
        Ok(())
    }

    pub fn plan_reconstruction(&self, target: NodeId) -> Result<ReconstructionPlan, UndoTreeError> {
        let chain = self.lineage(target)?;
        let bidx = chain
            .iter()
            .rposition(|id| self.snaps.contains_key(id))
            .ok_or(UndoTreeError::SnapshotNotFound(target))?;
        let base_node = chain[bidx];
        let snap = self
            .snaps
            .get(&base_node)
            .ok_or(UndoTreeError::SnapshotNotFound(base_node))?;
        let replay_nodes = chain[(bidx + 1)..].to_vec();
        let replay_step_count = replay_nodes.len();
        Ok(ReconstructionPlan {
            target_node: target,
            base_snapshot_node: base_node,
            base_snapshot_id: snap.id,
            replay_nodes,
            replay_step_count,
            exceeds_replay_budget: replay_step_count > self.cfg.snapshot.max_replay_cost_steps,
        })
    }

    pub fn reconstruct_state_at(
        &self,
        target: NodeId,
    ) -> Result<BTreeMap<String, ParamValue>, UndoTreeError> {
        let plan = self.plan_reconstruction(target)?;
        let base = self
            .snaps
            .get(&plan.base_snapshot_node)
            .ok_or(UndoTreeError::SnapshotNotFound(plan.base_snapshot_node))?;
        let mut st = base.state_entries.clone();
        for &id in &plan.replay_nodes {
            apply_deltas(&mut st, &self.get_node(id)?.deltas, true);
        }
        Ok(st)
    }

    pub fn mark_saved(&mut self, _ts: u64) -> DirtyStateReport {
        let h = compute_state_hash(&self.state);
        (self.saved_id, self.saved_hash, self.auto_id, self.auto_hash) =
            (Some(self.cur_id), h, Some(self.cur_id), h);
        self.save_rev = self.save_rev.saturating_add(1);
        if self.cfg.coalesce.break_on_save_point {
            self.seal_coalesce_window();
        }
        self.dirty_state()
    }

    pub fn mark_autosaved(&mut self, _ts: u64) -> DirtyStateReport {
        (self.auto_id, self.auto_hash) = (Some(self.cur_id), compute_state_hash(&self.state));
        self.dirty_state()
    }

    pub fn dirty_state(&self) -> DirtyStateReport {
        let ch = compute_state_hash(&self.state);
        let exists = self.saved_id.is_some_and(|s| self.nodes.contains_key(&s));
        let hc = self.cfg.dirty_tracking.hash_equivalence_clean;
        let auto_dirty = !self.txs.is_empty()
            || (self.cfg.dirty_tracking.track_autosave_separately
                && match self.auto_id {
                    Some(a) if a == self.cur_id => false,
                    Some(_) if hc => ch != self.auto_hash,
                    _ => true,
                });
        let (mut is_dirty, mut steps, mut on_branch, mut reason) =
            (true, None, false, DirtyReason::UncommittedTransactionOpen);
        if self.txs.is_empty() {
            match self.saved_id {
                None => {
                    is_dirty = self.cur_id != self.root_id;
                    reason = if is_dirty {
                        DirtyReason::NeverSavedWithEdits
                    } else {
                        DirtyReason::CleanAtSavePoint
                    };
                }
                Some(_) if !exists => {
                    is_dirty = !(hc && ch == self.saved_hash);
                    reason = if is_dirty {
                        DirtyReason::SavePointPruned
                    } else {
                        DirtyReason::CleanByStateHashMatch
                    };
                }
                Some(sid) if sid == self.cur_id => {
                    (is_dirty, steps, on_branch, reason) =
                        (false, Some(0), true, DirtyReason::CleanAtSavePoint)
                }
                Some(sid) => {
                    if let Ok(plan) = self.plan_navigation(sid) {
                        steps = Some(plan.total_steps);
                        on_branch = plan.undo_steps.is_empty() || plan.redo_steps.is_empty();
                    }
                    if hc && ch == self.saved_hash {
                        (is_dirty, reason) = (false, DirtyReason::CleanByStateHashMatch);
                    } else {
                        reason = if on_branch {
                            DirtyReason::UnsavedEditsOnSavedBranch
                        } else {
                            DirtyReason::DivergedToAlternateBranch
                        };
                    }
                }
            }
        }
        DirtyStateReport {
            is_dirty,
            is_autosave_dirty: auto_dirty,
            saved_node_exists: exists,
            steps_from_save_point: steps,
            on_saved_branch: on_branch,
            save_revision: self.save_rev,
            reason,
        }
    }

    pub fn compress_eligible_snapshots(&mut self) -> (usize, usize) {
        let sp = &self.cfg.snapshot;
        if !sp.enabled || sp.compression_ratio_percent >= 100 {
            return (0, 0);
        }
        let cd = self.nodes.get(&self.cur_id).map_or(0, |n| n.depth);
        let (age, ratio) = (
            sp.compress_after_age_steps,
            usize::from(sp.compression_ratio_percent),
        );
        let (mut cnt, mut saved) = (0usize, 0usize);
        for (nid, s) in &mut self.snaps {
            if *nid != self.cur_id
                && !s.is_compressed
                && cd.abs_diff(self.nodes.get(nid).map_or(0, |n| n.depth)) >= age
            {
                let target = (s.uncompressed_bytes.saturating_mul(ratio) / 100).max(32);
                if target < s.stored_bytes {
                    saved = saved.saturating_add(s.stored_bytes - target);
                    s.stored_bytes = target;
                    s.is_compressed = true;
                    cnt += 1;
                }
            }
        }
        self.snap_bytes = self.snap_bytes.saturating_sub(saved);
        (cnt, saved)
    }

    fn total_bytes(&self) -> usize {
        self.delta_bytes.saturating_add(self.snap_bytes)
    }

    fn leaf_ids(&self) -> Vec<NodeId> {
        self.nodes
            .values()
            .filter(|n| n.children.is_empty())
            .map(|n| n.id)
            .collect()
    }

    fn within_budget(&self, byte_lim: usize) -> bool {
        let b = &self.cfg.memory_budget;
        let max_d = self.nodes.values().map(|n| n.depth).max().map_or(0, |d| d);
        self.total_bytes() <= byte_lim
            && self.nodes.len() <= b.max_total_nodes
            && max_d <= b.max_tree_depth
            && self.leaf_ids().len() <= b.max_branches
    }

    fn protected_set(&self) -> BTreeSet<NodeId> {
        let mut p = BTreeSet::from([self.root_id, self.cur_id]);
        let b = &self.cfg.memory_budget;
        if b.preserve_active_lineage {
            p.extend(self.active_lineage());
        }
        if b.preserve_save_point {
            if let Some(sid) = self.saved_id.filter(|id| self.nodes.contains_key(id)) {
                p.insert(sid);
            }
        }
        if b.preserve_pinned_checkpoints {
            p.extend(self.snaps.values().filter(|s| s.pinned).map(|s| s.node_id));
        }
        p
    }

    fn pick_victim(&self, prot: &BTreeSet<NodeId>) -> Option<NodeId> {
        let mut cands: Vec<&HistoryNode> = self
            .nodes
            .values()
            .filter(|n| n.children.is_empty() && !prot.contains(&n.id))
            .collect();
        let sz =
            |n: &HistoryNode| n.payload_bytes + self.snaps.get(&n.id).map_or(0, |s| s.stored_bytes);
        match self.cfg.memory_budget.strategy {
            PruneStrategy::LruInactiveBranchFirst => {
                cands.sort_by_key(|n| (n.last_accessed_seq, n.last_updated_ms, n.id))
            }
            PruneStrategy::DeepestInactiveLeafFirst => {
                cands.sort_by_key(|n| (usize::MAX - n.depth, n.last_accessed_seq, n.id))
            }
            PruneStrategy::OldestTimestampFirst => {
                cands.sort_by_key(|n| (n.last_updated_ms, n.last_accessed_seq, n.id))
            }
            PruneStrategy::LargestPayloadFirst => {
                cands.sort_by_key(|n| (usize::MAX - sz(n), n.last_accessed_seq, n.id))
            }
        }
        cands.first().map(|n| n.id)
    }

    fn evict_leaf(&mut self, lid: NodeId) -> usize {
        let Some(rem) = self.nodes.remove(&lid) else {
            return 0;
        };
        let mut freed = rem.payload_bytes;
        self.delta_bytes = self.delta_bytes.saturating_sub(rem.payload_bytes);
        for bm in &rem.bookmarks {
            self.bookmarks.remove(bm);
        }
        if let Some(s) = self.snaps.remove(&lid) {
            self.snap_bytes = self.snap_bytes.saturating_sub(s.stored_bytes);
            freed = freed.saturating_add(s.stored_bytes);
        }
        if let Some(p) = rem.parent_id.and_then(|pid| self.nodes.get_mut(&pid)) {
            p.children.retain(|&c| c != lid);
            if p.preferred_child_id == Some(lid) {
                p.preferred_child_id = p.children.last().copied();
            }
        }
        freed
    }

    pub fn prune_to_budget(&mut self) -> PruneReport {
        let (compressed_snapshots, mut reclaimed_bytes) = self.compress_eligible_snapshots();
        let mut evicted_nodes = Vec::new();
        while !self.within_budget(self.cfg.memory_budget.target_bytes_after_prune) {
            let prot = self.protected_set();
            let Some(lid) = self.pick_victim(&prot) else {
                break;
            };
            reclaimed_bytes = reclaimed_bytes.saturating_add(self.evict_leaf(lid));
            evicted_nodes.push(lid);
            self.prune_cnt = self.prune_cnt.saturating_add(1);
        }
        PruneReport {
            evicted_nodes,
            reclaimed_bytes,
            compressed_snapshots,
            remaining_nodes: self.nodes.len(),
            remaining_bytes: self.total_bytes(),
        }
    }

    pub fn list_branches(&self) -> Vec<BranchSummary> {
        let active: BTreeSet<NodeId> = self.active_lineage().into_iter().collect();
        let mut out = Vec::new();
        for lid in self.leaf_ids() {
            let (Some(leaf), Ok(chain)) = (self.nodes.get(&lid), self.lineage(lid)) else {
                continue;
            };
            let fork = chain
                .iter()
                .rev()
                .skip(1)
                .copied()
                .find(|id| {
                    *id == self.root_id || self.nodes.get(id).is_some_and(|n| n.children.len() > 1)
                })
                .map_or(self.root_id, |id| id);
            let (mut bytes, mut has_save) = (0usize, false);
            for &id in chain.iter().rev() {
                has_save |= Some(id) == self.saved_id;
                bytes = bytes.saturating_add(
                    self.nodes.get(&id).map_or(0, |n| n.payload_bytes)
                        + self.snaps.get(&id).map_or(0, |s| s.stored_bytes),
                );
                if id == fork {
                    break;
                }
            }
            out.push(BranchSummary {
                leaf_node_id: lid,
                depth: leaf.depth,
                fork_ancestor_id: fork,
                is_active_branch: active.contains(&lid),
                contains_save_point: has_save,
                branch_bytes: bytes,
            });
        }
        out.sort_by_key(|b| (!b.is_active_branch, b.leaf_node_id));
        out
    }

    pub fn verify_integrity(&self) -> TreeIntegrityReport {
        let mut issues = Vec::new();
        if !self.nodes.contains_key(&self.root_id) || !self.nodes.contains_key(&self.cur_id) {
            issues.push("根节点或当前游标节点缺失".to_string());
        }
        let mut rec_d = 0usize;
        for (nid, n) in &self.nodes {
            rec_d = rec_d.saturating_add(n.payload_bytes);
            if *nid != n.id
                || n.preferred_child_id
                    .is_some_and(|p| !n.children.contains(&p))
            {
                issues.push(format!("节点 {} 索引或首选分支无效", nid.0));
            }
            let parent_ok = match n.parent_id {
                Some(pid) => self
                    .nodes
                    .get(&pid)
                    .is_some_and(|p| p.children.contains(nid) && n.depth == p.depth + 1),
                None => *nid == self.root_id,
            };
            if !parent_ok {
                issues.push(format!("节点 {} 父子关系异常", nid.0));
            }
        }
        let rec_s = self
            .snaps
            .values()
            .fold(0usize, |a, s| a.saturating_add(s.stored_bytes));
        for (bm, nid) in &self.bookmarks {
            if !self
                .nodes
                .get(nid)
                .is_some_and(|n| n.bookmarks.contains(bm))
            {
                issues.push(format!("书签 {} 映射不一致", bm));
            }
        }
        if self.total_bytes() != rec_d.saturating_add(rec_s) {
            issues.push("内存记账总额与重算结果不一致".to_string());
        }
        if self.txs.is_empty()
            && self
                .nodes
                .get(&self.cur_id)
                .is_some_and(|c| c.state_hash != compute_state_hash(&self.state))
        {
            issues.push("当前状态哈希与节点哈希不匹配".to_string());
        }
        TreeIntegrityReport {
            is_valid: issues.is_empty(),
            issues,
        }
    }

    pub fn telemetry(&self) -> TreeTelemetrySnapshot {
        TreeTelemetrySnapshot {
            total_nodes: self.nodes.len(),
            total_snapshots: self.snaps.len(),
            total_bytes: self.total_bytes(),
            total_commands_executed: self.cmd_cnt,
            total_coalesced_merges: self.merge_cnt,
            total_transactions_committed: self.tx_cnt,
            total_nodes_pruned: self.prune_cnt,
            is_dirty: self.dirty_state().is_dirty,
        }
    }
}

#[cfg(test)]
mod tests;
