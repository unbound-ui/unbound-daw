use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamValue {
    MilliUnits(i64),
    Toggle(bool),
    Text(String),
}

impl ParamValue {
    fn feed_hash(&self, state: &mut u64) {
        match self {
            Self::MilliUnits(v) => {
                fnv_mix_byte(state, 1);
                for b in v.to_le_bytes() {
                    fnv_mix_byte(state, b);
                }
            }
            Self::Toggle(b) => {
                fnv_mix_byte(state, 2);
                fnv_mix_byte(state, u8::from(*b));
            }
            Self::Text(s) => {
                fnv_mix_byte(state, 3);
                for b in (s.len() as u64).to_le_bytes() {
                    fnv_mix_byte(state, b);
                }
                for b in s.as_bytes() {
                    fnv_mix_byte(state, *b);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    FaderDrag,
    KnobTurn,
    AutomationPointMove,
    DiscreteToggle,
    StructuralEdit,
    TransactionCommit,
}

impl CommandKind {
    pub fn supports_coalescing(self) -> bool {
        matches!(
            self,
            Self::FaderDrag | Self::KnobTurn | Self::AutomationPointMove
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::FaderDrag => "推子拖拽",
            Self::KnobTurn => "旋钮调节",
            Self::AutomationPointMove => "自动化节点移动",
            Self::DiscreteToggle => "离散开关切换",
            Self::StructuralEdit => "工程结构编辑",
            Self::TransactionCommit => "事务组原子提交",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateMutation {
    pub target_path: String,
    pub before_value: Option<ParamValue>,
    pub after_value: Option<ParamValue>,
}

impl StateMutation {
    pub fn is_noop(&self) -> bool {
        self.before_value == self.after_value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInput {
    pub label: String,
    pub kind: CommandKind,
    pub target_path: String,
    pub after_value: Option<ParamValue>,
    pub timestamp_ms: u64,
    pub gesture_session_id: Option<u64>,
    pub payload_bytes: usize,
    pub allow_coalesce: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalPolicySpec {
    pub coalesce_window_ms: u64,
    pub max_coalesce_span_ms: u64,
    pub max_coalesce_merges: u32,
    pub max_transaction_depth: usize,
    pub memory_budget_bytes: usize,
    pub max_retained_branches: usize,
    pub protect_checkpoint_from_eviction: bool,
}

impl Default for JournalPolicySpec {
    fn default() -> Self {
        Self {
            coalesce_window_ms: 350,
            max_coalesce_span_ms: 5_000,
            max_coalesce_merges: 256,
            max_transaction_depth: 8,
            memory_budget_bytes: 65_536,
            max_retained_branches: 32,
            protect_checkpoint_from_eviction: true,
        }
    }
}

impl JournalPolicySpec {
    pub fn validate(&self) -> Result<(), JournalSpecError> {
        if self.coalesce_window_ms == 0 {
            return Err(JournalSpecError::InvalidPolicy(
                "合并时间窗必须大于零毫秒".to_string(),
            ));
        }
        if self.max_coalesce_span_ms < self.coalesce_window_ms {
            return Err(JournalSpecError::InvalidPolicy(
                "单次连续合并最大跨度不能小于合并时间窗".to_string(),
            ));
        }
        if self.max_coalesce_merges == 0 {
            return Err(JournalSpecError::InvalidPolicy(
                "单条日志最大合并次数必须至少为一次".to_string(),
            ));
        }
        if self.max_transaction_depth == 0 {
            return Err(JournalSpecError::InvalidPolicy(
                "嵌套事务组最大深度必须至少为一层".to_string(),
            ));
        }
        if self.memory_budget_bytes == 0 {
            return Err(JournalSpecError::InvalidPolicy(
                "历史日志内存预算必须大于零字节".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalSpecError {
    InvalidPolicy(String),
    InvalidCommand(String),
    TransactionDepthExceeded { max_depth: usize },
    NoActiveTransaction,
    ActiveTransactionBlocksOperation { operation: String, depth: usize },
    TimestampRegression { previous_ms: u64, current_ms: u64 },
    NothingToUndo,
    NothingToRedo,
    ZeroStepRequested,
}

impl fmt::Display for JournalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "日志规范策略无效：{}", msg),
            Self::InvalidCommand(msg) => write!(f, "命令参数非法：{}", msg),
            Self::TransactionDepthExceeded { max_depth } => {
                write!(f, "嵌套事务组深度超出上限（最大允许 {} 层）", max_depth)
            }
            Self::NoActiveTransaction => write!(f, "当前没有活跃的事务组可供提交或回滚"),
            Self::ActiveTransactionBlocksOperation { operation, depth } => write!(
                f,
                "存在 {} 层未提交事务组，禁止在事务期间执行「{}」",
                depth, operation
            ),
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "命令时间戳发生倒退（上一时刻 {} 毫秒，当前 {} 毫秒）",
                previous_ms, current_ms
            ),
            Self::NothingToUndo => write!(f, "撤销栈为空，没有可撤销的操作记录"),
            Self::NothingToRedo => write!(f, "重做栈为空，没有可重做的操作记录"),
            Self::ZeroStepRequested => write!(f, "撤销或重做步数必须大于零"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalesceDecision {
    Merged,
    RecordedInTransaction,
    RejectedEmptyHistory,
    RejectedNotCoalescible,
    RejectedKindMismatch,
    RejectedTargetMismatch,
    RejectedGestureMismatch,
    RejectedWindowExpired,
    RejectedSpanExceeded,
    RejectedMergeCapReached,
    RejectedCheckpointBoundary,
}

impl CoalesceDecision {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::Merged => "命中时间窗与手势规则，已自动合并至栈顶条目",
            Self::RecordedInTransaction => "已记录于当前活跃事务组内部",
            Self::RejectedEmptyHistory => "撤销栈为空，创建新历史条目",
            Self::RejectedNotCoalescible => "命令类型或策略禁止合并，创建新历史条目",
            Self::RejectedKindMismatch => "与栈顶命令类型不一致，创建新历史条目",
            Self::RejectedTargetMismatch => "与栈顶参数路径不一致，创建新历史条目",
            Self::RejectedGestureMismatch => "拖拽手势会话已切换，创建新历史条目",
            Self::RejectedWindowExpired => "超出时间窗间隔，创建新历史条目",
            Self::RejectedSpanExceeded => "超出单次连续拖拽最大跨度，创建新历史条目",
            Self::RejectedMergeCapReached => "已达到单条日志最大合并次数上限，创建新历史条目",
            Self::RejectedCheckpointBoundary => "栈顶为检查点锚定边界，禁止跨检查点合并",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub entry_id: u64,
    pub label: String,
    pub kind: CommandKind,
    pub mutations: Vec<StateMutation>,
    pub first_timestamp_ms: u64,
    pub last_timestamp_ms: u64,
    pub gesture_session_id: Option<u64>,
    pub coalesce_count: u32,
    pub allow_coalesce: bool,
    pub memory_bytes: usize,
    pub transaction_depth_peak: usize,
}

impl JournalEntry {
    pub fn is_net_noop(&self) -> bool {
        self.mutations.iter().all(StateMutation::is_noop)
    }

    pub fn primary_target_path(&self) -> Option<&str> {
        if self.mutations.len() == 1 {
            self.mutations.first().map(|m| m.target_path.as_str())
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointStatus {
    Anchored,
    Evicted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointAnchor {
    pub checkpoint_id: u64,
    pub label: String,
    pub anchor_entry_id: Option<u64>,
    pub created_at_ms: u64,
    pub is_save_point: bool,
    pub state_digest: u64,
    pub status: CheckpointStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedoBranchAuditRecord {
    pub branch_id: u64,
    pub fork_anchor_entry_id: Option<u64>,
    pub diverged_at_ms: u64,
    pub discarded_entry_ids: Vec<u64>,
    pub discarded_labels: Vec<String>,
    pub discarded_memory_bytes: usize,
    pub trigger_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtySyncState {
    CleanAtSavePoint,
    CleanByStateMatch,
    DirtyModified,
    DirtyUncommittedTransaction,
    DirtyAnchorEvicted,
}

impl DirtySyncState {
    pub fn is_dirty(self) -> bool {
        !matches!(self, Self::CleanAtSavePoint | Self::CleanByStateMatch)
    }

    pub fn summary_zh(self) -> &'static str {
        match self {
            Self::CleanAtSavePoint => "工程干净（位于已保存检查点）",
            Self::CleanByStateMatch => "工程干净（当前状态指纹与保存点一致）",
            Self::DirtyModified => "工程已修改（存在未保存变更）",
            Self::DirtyUncommittedTransaction => "工程已修改（存在未提交的活跃事务组）",
            Self::DirtyAnchorEvicted => "工程已修改（保存点历史已因内存预算被截断）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtySyncSnapshot {
    pub state: DirtySyncState,
    pub is_dirty: bool,
    pub current_head_entry_id: Option<u64>,
    pub saved_anchor_entry_id: Option<u64>,
    pub current_state_digest: u64,
    pub saved_state_digest: u64,
    pub active_transaction_depth: usize,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_redo_entry_ids: Vec<u64>,
    pub evicted_undo_entry_ids: Vec<u64>,
    pub evicted_checkpoint_ids: Vec<u64>,
    pub reclaimed_bytes: usize,
    pub remaining_bytes: usize,
    pub budget_overflow_retained: bool,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandExecutionReport {
    pub entry_id: Option<u64>,
    pub decision: CoalesceDecision,
    pub branched_audit: Option<RedoBranchAuditRecord>,
    pub eviction: EvictionReport,
    pub dirty_sync: DirtySyncSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionCommitOutcome {
    MergedIntoParent {
        committed_tx_id: u64,
        parent_tx_id: u64,
        remaining_depth: usize,
        merged_mutations: usize,
    },
    EmptySkipped {
        committed_tx_id: u64,
    },
    CommittedEntry {
        committed_tx_id: u64,
        entry_id: u64,
        mutation_count: usize,
        peak_nested_depth: usize,
        branched_audit: Option<RedoBranchAuditRecord>,
        eviction: EvictionReport,
        dirty_sync: DirtySyncSnapshot,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionRollbackReport {
    pub rolled_back_tx_id: u64,
    pub label: String,
    pub reason_zh: String,
    pub restored_key_count: usize,
    pub remaining_depth: usize,
    pub dirty_sync: DirtySyncSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoRedoReport {
    pub applied_entry_ids: Vec<u64>,
    pub applied_labels: Vec<String>,
    pub dirty_sync: DirtySyncSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalAuditSnapshot {
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub active_transaction_depth: usize,
    pub total_memory_bytes: usize,
    pub memory_budget_bytes: usize,
    pub budget_usage_permille: u32,
    pub anchored_checkpoint_count: usize,
    pub evicted_checkpoint_count: usize,
    pub retained_branch_audit_count: usize,
    pub total_diverged_branches: u64,
    pub dirty_sync: DirtySyncSnapshot,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Debug, Clone)]
struct TransactionFrame {
    tx_id: u64,
    label: String,
    started_at_ms: u64,
    mutations: Vec<StateMutation>,
    snapshot_before: BTreeMap<String, Option<ParamValue>>,
    memory_bytes: usize,
    peak_nested_depth: usize,
}

#[derive(Debug, Clone)]
pub struct UndoCommandJournal {
    policy: JournalPolicySpec,
    state: BTreeMap<String, ParamValue>,
    undo_stack: Vec<JournalEntry>,
    redo_stack: Vec<JournalEntry>,
    tx_stack: Vec<TransactionFrame>,
    checkpoints: Vec<CheckpointAnchor>,
    branch_audits: Vec<RedoBranchAuditRecord>,
    total_diverged_branches: u64,
    saved_anchor_entry_id: Option<u64>,
    saved_state_digest: u64,
    saved_anchor_evicted: bool,
    last_command_timestamp_ms: Option<u64>,
    next_entry_id: u64,
    next_tx_id: u64,
    next_checkpoint_id: u64,
    next_branch_id: u64,
}

impl UndoCommandJournal {
    pub fn new(
        policy: JournalPolicySpec,
        initial_state: BTreeMap<String, ParamValue>,
    ) -> Result<Self, JournalSpecError> {
        policy.validate()?;
        let initial_digest = compute_state_digest(&initial_state);
        Ok(Self {
            policy,
            state: initial_state,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            tx_stack: Vec::new(),
            checkpoints: Vec::new(),
            branch_audits: Vec::new(),
            total_diverged_branches: 0,
            saved_anchor_entry_id: None,
            saved_state_digest: initial_digest,
            saved_anchor_evicted: false,
            last_command_timestamp_ms: None,
            next_entry_id: 1,
            next_tx_id: 1,
            next_checkpoint_id: 1,
            next_branch_id: 1,
        })
    }

    pub fn policy(&self) -> JournalPolicySpec {
        self.policy
    }

    pub fn state(&self) -> &BTreeMap<String, ParamValue> {
        &self.state
    }

    pub fn param(&self, target_path: &str) -> Option<&ParamValue> {
        self.state.get(target_path)
    }

    pub fn undo_entries(&self) -> &[JournalEntry] {
        &self.undo_stack
    }

    pub fn redo_entries(&self) -> &[JournalEntry] {
        &self.redo_stack
    }

    pub fn checkpoints(&self) -> &[CheckpointAnchor] {
        &self.checkpoints
    }

    pub fn branch_audits(&self) -> &[RedoBranchAuditRecord] {
        &self.branch_audits
    }

    pub fn active_transaction_depth(&self) -> usize {
        self.tx_stack.len()
    }

    pub fn total_memory_bytes(&self) -> usize {
        let undo_bytes: usize = self.undo_stack.iter().map(|e| e.memory_bytes).sum();
        let redo_bytes: usize = self.redo_stack.iter().map(|e| e.memory_bytes).sum();
        let tx_bytes: usize = self.tx_stack.iter().map(|f| f.memory_bytes).sum();
        undo_bytes
            .saturating_add(redo_bytes)
            .saturating_add(tx_bytes)
    }

    pub fn execute_command(
        &mut self,
        input: CommandInput,
    ) -> Result<CommandExecutionReport, JournalSpecError> {
        if input.label.trim().is_empty() {
            return Err(JournalSpecError::InvalidCommand(
                "命令标签不能为空".to_string(),
            ));
        }
        if input.target_path.trim().is_empty() {
            return Err(JournalSpecError::InvalidCommand(
                "目标参数路径不能为空".to_string(),
            ));
        }
        if input.kind == CommandKind::TransactionCommit {
            return Err(JournalSpecError::InvalidCommand(
                "事务提交条目必须由事务组提交接口生成，禁止直接作为普通命令注入".to_string(),
            ));
        }
        if let Some(prev_ms) = self.last_command_timestamp_ms
            && input.timestamp_ms < prev_ms
        {
            return Err(JournalSpecError::TimestampRegression {
                previous_ms: prev_ms,
                current_ms: input.timestamp_ms,
            });
        }

        let before_value = self.state.get(&input.target_path).cloned();
        apply_single_value(
            &mut self.state,
            &input.target_path,
            input.after_value.clone(),
        );
        self.last_command_timestamp_ms = Some(input.timestamp_ms);

        let effective_bytes = input
            .payload_bytes
            .max(estimate_mutation_bytes(&input.target_path));
        let mutation = StateMutation {
            target_path: input.target_path.clone(),
            before_value: before_value.clone(),
            after_value: input.after_value.clone(),
        };

        if let Some(frame) = self.tx_stack.last_mut() {
            if !frame.snapshot_before.contains_key(&input.target_path) {
                frame
                    .snapshot_before
                    .insert(input.target_path.clone(), before_value);
            }
            if let Some(last_mut) = frame.mutations.last_mut()
                && input.allow_coalesce
                && input.kind.supports_coalescing()
                && last_mut.target_path == input.target_path
            {
                last_mut.after_value = input.after_value;
                frame.memory_bytes = frame.memory_bytes.max(effective_bytes);
            } else {
                frame.mutations.push(mutation);
                frame.memory_bytes = frame.memory_bytes.saturating_add(effective_bytes);
            }
            let dirty_sync = self.dirty_sync_snapshot();
            return Ok(CommandExecutionReport {
                entry_id: None,
                decision: CoalesceDecision::RecordedInTransaction,
                branched_audit: None,
                eviction: self.empty_eviction_report(),
                dirty_sync,
            });
        }

        let branched_audit = self.archive_and_clear_redo_branch(input.timestamp_ms, &input.label);
        let decision = self.evaluate_coalesce(&input);

        let entry_id = if decision == CoalesceDecision::Merged {
            if let Some(top) = self.undo_stack.last_mut() {
                if let Some(top_mut) = top.mutations.first_mut() {
                    top_mut.after_value = input.after_value;
                }
                top.last_timestamp_ms = input.timestamp_ms;
                top.coalesce_count = top.coalesce_count.saturating_add(1);
                top.memory_bytes = top.memory_bytes.max(effective_bytes);
                top.entry_id
            } else {
                self.push_new_entry(input, mutation, effective_bytes)
            }
        } else {
            self.push_new_entry(input, mutation, effective_bytes)
        };

        let eviction = self.enforce_memory_budget();
        let dirty_sync = self.dirty_sync_snapshot();
        Ok(CommandExecutionReport {
            entry_id: Some(entry_id),
            decision,
            branched_audit,
            eviction,
            dirty_sync,
        })
    }

    pub fn begin_transaction(
        &mut self,
        label: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<u64, JournalSpecError> {
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(JournalSpecError::InvalidCommand(
                "事务组名称不能为空".to_string(),
            ));
        }
        if self.tx_stack.len() >= self.policy.max_transaction_depth {
            return Err(JournalSpecError::TransactionDepthExceeded {
                max_depth: self.policy.max_transaction_depth,
            });
        }
        if let Some(prev_ms) = self.last_command_timestamp_ms
            && timestamp_ms < prev_ms
        {
            return Err(JournalSpecError::TimestampRegression {
                previous_ms: prev_ms,
                current_ms: timestamp_ms,
            });
        }
        self.last_command_timestamp_ms = Some(timestamp_ms);

        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let new_depth = self.tx_stack.len() + 1;
        self.tx_stack.push(TransactionFrame {
            tx_id,
            label: label_str,
            started_at_ms: timestamp_ms,
            mutations: Vec::new(),
            snapshot_before: BTreeMap::new(),
            memory_bytes: 0,
            peak_nested_depth: new_depth,
        });
        Ok(tx_id)
    }

    pub fn commit_transaction(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<TransactionCommitOutcome, JournalSpecError> {
        if self.tx_stack.is_empty() {
            return Err(JournalSpecError::NoActiveTransaction);
        }
        if let Some(prev_ms) = self.last_command_timestamp_ms
            && timestamp_ms < prev_ms
        {
            return Err(JournalSpecError::TimestampRegression {
                previous_ms: prev_ms,
                current_ms: timestamp_ms,
            });
        }
        self.last_command_timestamp_ms = Some(timestamp_ms);

        let Some(frame) = self.tx_stack.pop() else {
            return Err(JournalSpecError::NoActiveTransaction);
        };

        if let Some(parent) = self.tx_stack.last_mut() {
            let merged_mutations = frame.mutations.len();
            for (path, before_val) in frame.snapshot_before {
                parent.snapshot_before.entry(path).or_insert(before_val);
            }
            parent.mutations.extend(frame.mutations);
            parent.memory_bytes = parent.memory_bytes.saturating_add(frame.memory_bytes);
            if frame.peak_nested_depth > parent.peak_nested_depth {
                parent.peak_nested_depth = frame.peak_nested_depth;
            }
            return Ok(TransactionCommitOutcome::MergedIntoParent {
                committed_tx_id: frame.tx_id,
                parent_tx_id: parent.tx_id,
                remaining_depth: self.tx_stack.len(),
                merged_mutations,
            });
        }

        if frame.mutations.is_empty() {
            return Ok(TransactionCommitOutcome::EmptySkipped {
                committed_tx_id: frame.tx_id,
            });
        }

        let branched_audit = self.archive_and_clear_redo_branch(timestamp_ms, &frame.label);
        let entry_id = self.next_entry_id;
        self.next_entry_id = self.next_entry_id.saturating_add(1);
        let mutation_count = frame.mutations.len();
        let peak_nested_depth = frame.peak_nested_depth;

        self.undo_stack.push(JournalEntry {
            entry_id,
            label: frame.label,
            kind: CommandKind::TransactionCommit,
            mutations: frame.mutations,
            first_timestamp_ms: frame.started_at_ms,
            last_timestamp_ms: timestamp_ms,
            gesture_session_id: None,
            coalesce_count: 1,
            allow_coalesce: false,
            memory_bytes: frame.memory_bytes.max(64),
            transaction_depth_peak: peak_nested_depth,
        });

        let eviction = self.enforce_memory_budget();
        let dirty_sync = self.dirty_sync_snapshot();

        Ok(TransactionCommitOutcome::CommittedEntry {
            committed_tx_id: frame.tx_id,
            entry_id,
            mutation_count,
            peak_nested_depth,
            branched_audit,
            eviction,
            dirty_sync,
        })
    }

    pub fn rollback_transaction(
        &mut self,
        reason_zh: impl Into<String>,
    ) -> Result<TransactionRollbackReport, JournalSpecError> {
        let Some(frame) = self.tx_stack.pop() else {
            return Err(JournalSpecError::NoActiveTransaction);
        };
        let reason_text = reason_zh.into();
        let final_reason = if reason_text.trim().is_empty() {
            "未指定回滚原因，已自动恢复事务前快照".to_string()
        } else {
            reason_text
        };

        let restored_key_count = frame.snapshot_before.len();
        for (path, original_val) in frame.snapshot_before {
            apply_single_value(&mut self.state, &path, original_val);
        }

        let dirty_sync = self.dirty_sync_snapshot();
        Ok(TransactionRollbackReport {
            rolled_back_tx_id: frame.tx_id,
            label: frame.label,
            reason_zh: final_reason,
            restored_key_count,
            remaining_depth: self.tx_stack.len(),
            dirty_sync,
        })
    }

    pub fn mark_checkpoint(
        &mut self,
        label: impl Into<String>,
        timestamp_ms: u64,
        is_save_point: bool,
    ) -> Result<CheckpointAnchor, JournalSpecError> {
        if !self.tx_stack.is_empty() {
            return Err(JournalSpecError::ActiveTransactionBlocksOperation {
                operation: "锚定检查点".to_string(),
                depth: self.tx_stack.len(),
            });
        }
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(JournalSpecError::InvalidCommand(
                "检查点名称不能为空".to_string(),
            ));
        }

        let anchor_entry_id = self.undo_stack.last().map(|e| e.entry_id);
        let digest = compute_state_digest(&self.state);
        let checkpoint_id = self.next_checkpoint_id;
        self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);

        if is_save_point {
            for cp in &mut self.checkpoints {
                cp.is_save_point = false;
            }
            self.saved_anchor_entry_id = anchor_entry_id;
            self.saved_state_digest = digest;
            self.saved_anchor_evicted = false;
        }

        let anchor = CheckpointAnchor {
            checkpoint_id,
            label: label_str,
            anchor_entry_id,
            created_at_ms: timestamp_ms,
            is_save_point,
            state_digest: digest,
            status: CheckpointStatus::Anchored,
        };
        self.checkpoints.push(anchor.clone());
        Ok(anchor)
    }

    pub fn undo(&mut self, steps: usize) -> Result<UndoRedoReport, JournalSpecError> {
        if !self.tx_stack.is_empty() {
            return Err(JournalSpecError::ActiveTransactionBlocksOperation {
                operation: "撤销操作".to_string(),
                depth: self.tx_stack.len(),
            });
        }
        if steps == 0 {
            return Err(JournalSpecError::ZeroStepRequested);
        }
        if self.undo_stack.is_empty() {
            return Err(JournalSpecError::NothingToUndo);
        }

        let mut applied_entry_ids = Vec::new();
        let mut applied_labels = Vec::new();
        let count = steps.min(self.undo_stack.len());

        for _ in 0..count {
            if let Some(entry) = self.undo_stack.pop() {
                for m in entry.mutations.iter().rev() {
                    apply_single_value(&mut self.state, &m.target_path, m.before_value.clone());
                }
                applied_entry_ids.push(entry.entry_id);
                applied_labels.push(entry.label.clone());
                self.redo_stack.push(entry);
            }
        }

        let dirty_sync = self.dirty_sync_snapshot();
        Ok(UndoRedoReport {
            applied_entry_ids,
            applied_labels,
            dirty_sync,
        })
    }

    pub fn redo(&mut self, steps: usize) -> Result<UndoRedoReport, JournalSpecError> {
        if !self.tx_stack.is_empty() {
            return Err(JournalSpecError::ActiveTransactionBlocksOperation {
                operation: "重做操作".to_string(),
                depth: self.tx_stack.len(),
            });
        }
        if steps == 0 {
            return Err(JournalSpecError::ZeroStepRequested);
        }
        if self.redo_stack.is_empty() {
            return Err(JournalSpecError::NothingToRedo);
        }

        let mut applied_entry_ids = Vec::new();
        let mut applied_labels = Vec::new();
        let count = steps.min(self.redo_stack.len());

        for _ in 0..count {
            if let Some(entry) = self.redo_stack.pop() {
                for m in &entry.mutations {
                    apply_single_value(&mut self.state, &m.target_path, m.after_value.clone());
                }
                applied_entry_ids.push(entry.entry_id);
                applied_labels.push(entry.label.clone());
                self.undo_stack.push(entry);
            }
        }

        let dirty_sync = self.dirty_sync_snapshot();
        Ok(UndoRedoReport {
            applied_entry_ids,
            applied_labels,
            dirty_sync,
        })
    }

    pub fn dirty_sync_snapshot(&self) -> DirtySyncSnapshot {
        let current_head_entry_id = self.undo_stack.last().map(|e| e.entry_id);
        let current_state_digest = compute_state_digest(&self.state);
        let active_depth = self.tx_stack.len();

        let state = if active_depth > 0 {
            DirtySyncState::DirtyUncommittedTransaction
        } else if !self.saved_anchor_evicted
            && current_head_entry_id == self.saved_anchor_entry_id
            && current_state_digest == self.saved_state_digest
        {
            DirtySyncState::CleanAtSavePoint
        } else if current_state_digest == self.saved_state_digest {
            DirtySyncState::CleanByStateMatch
        } else if self.saved_anchor_evicted {
            DirtySyncState::DirtyAnchorEvicted
        } else {
            DirtySyncState::DirtyModified
        };

        DirtySyncSnapshot {
            state,
            is_dirty: state.is_dirty(),
            current_head_entry_id,
            saved_anchor_entry_id: self.saved_anchor_entry_id,
            current_state_digest,
            saved_state_digest: self.saved_state_digest,
            active_transaction_depth: active_depth,
            diagnostic_zh: state.summary_zh().to_string(),
        }
    }

    pub fn audit_summary(&self) -> JournalAuditSnapshot {
        let total_memory_bytes = self.total_memory_bytes();
        let budget = self.policy.memory_budget_bytes;
        let usage_permille = if budget == 0 {
            0
        } else {
            let scaled = match (total_memory_bytes as u128)
                .saturating_mul(1_000)
                .checked_div(budget as u128)
            {
                Some(v) => v,
                None => 0,
            };
            match u32::try_from(scaled) {
                Ok(v) => v,
                Err(_) => u32::MAX,
            }
        };

        let anchored_checkpoint_count = self
            .checkpoints
            .iter()
            .filter(|c| c.status == CheckpointStatus::Anchored)
            .count();
        let evicted_checkpoint_count = self
            .checkpoints
            .iter()
            .filter(|c| c.status == CheckpointStatus::Evicted)
            .count();

        let dirty_sync = self.dirty_sync_snapshot();
        let mut diagnostics_zh = Vec::new();
        diagnostics_zh.push(dirty_sync.diagnostic_zh.clone());

        if usage_permille >= 850 {
            diagnostics_zh.push(format!(
                "历史日志内存占用偏高（{} / {} 字节，占比 {}‰）",
                total_memory_bytes, budget, usage_permille
            ));
        }
        if evicted_checkpoint_count > 0 {
            diagnostics_zh.push(format!(
                "已有 {} 个检查点锚定记录因内存预算截断而失锚",
                evicted_checkpoint_count
            ));
        }
        if self.total_diverged_branches > 0 {
            diagnostics_zh.push(format!(
                "累计发生 {} 次重做历史分叉，当前保留 {} 条分叉审计记录",
                self.total_diverged_branches,
                self.branch_audits.len()
            ));
        }

        JournalAuditSnapshot {
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            active_transaction_depth: self.tx_stack.len(),
            total_memory_bytes,
            memory_budget_bytes: budget,
            budget_usage_permille: usage_permille,
            anchored_checkpoint_count,
            evicted_checkpoint_count,
            retained_branch_audit_count: self.branch_audits.len(),
            total_diverged_branches: self.total_diverged_branches,
            dirty_sync,
            diagnostics_zh,
        }
    }

    fn evaluate_coalesce(&self, input: &CommandInput) -> CoalesceDecision {
        let Some(top) = self.undo_stack.last() else {
            return CoalesceDecision::RejectedEmptyHistory;
        };
        if !input.allow_coalesce || !input.kind.supports_coalescing() || !top.allow_coalesce {
            return CoalesceDecision::RejectedNotCoalescible;
        }
        if top.kind != input.kind {
            return CoalesceDecision::RejectedKindMismatch;
        }
        if top.primary_target_path() != Some(input.target_path.as_str()) {
            return CoalesceDecision::RejectedTargetMismatch;
        }
        if input.gesture_session_id.is_none() || top.gesture_session_id != input.gesture_session_id
        {
            return CoalesceDecision::RejectedGestureMismatch;
        }
        if self.is_entry_checkpoint_anchored(top.entry_id) {
            return CoalesceDecision::RejectedCheckpointBoundary;
        }
        if input.timestamp_ms.saturating_sub(top.last_timestamp_ms) > self.policy.coalesce_window_ms
        {
            return CoalesceDecision::RejectedWindowExpired;
        }
        if input.timestamp_ms.saturating_sub(top.first_timestamp_ms)
            > self.policy.max_coalesce_span_ms
        {
            return CoalesceDecision::RejectedSpanExceeded;
        }
        if top.coalesce_count >= self.policy.max_coalesce_merges {
            return CoalesceDecision::RejectedMergeCapReached;
        }
        CoalesceDecision::Merged
    }

    fn is_entry_checkpoint_anchored(&self, entry_id: u64) -> bool {
        if self.saved_anchor_entry_id == Some(entry_id) && !self.saved_anchor_evicted {
            return true;
        }
        self.checkpoints.iter().any(|cp| {
            cp.status == CheckpointStatus::Anchored && cp.anchor_entry_id == Some(entry_id)
        })
    }

    fn push_new_entry(
        &mut self,
        input: CommandInput,
        mutation: StateMutation,
        effective_bytes: usize,
    ) -> u64 {
        let entry_id = self.next_entry_id;
        self.next_entry_id = self.next_entry_id.saturating_add(1);
        self.undo_stack.push(JournalEntry {
            entry_id,
            label: input.label,
            kind: input.kind,
            mutations: vec![mutation],
            first_timestamp_ms: input.timestamp_ms,
            last_timestamp_ms: input.timestamp_ms,
            gesture_session_id: input.gesture_session_id,
            coalesce_count: 1,
            allow_coalesce: input.allow_coalesce && input.kind.supports_coalescing(),
            memory_bytes: effective_bytes,
            transaction_depth_peak: 0,
        });
        entry_id
    }

    fn archive_and_clear_redo_branch(
        &mut self,
        timestamp_ms: u64,
        trigger_label: &str,
    ) -> Option<RedoBranchAuditRecord> {
        if self.redo_stack.is_empty() {
            return None;
        }
        let branch_id = self.next_branch_id;
        self.next_branch_id = self.next_branch_id.saturating_add(1);
        self.total_diverged_branches = self.total_diverged_branches.saturating_add(1);

        let mut discarded_entry_ids = Vec::with_capacity(self.redo_stack.len());
        let mut discarded_labels = Vec::with_capacity(self.redo_stack.len());
        let mut discarded_memory_bytes = 0usize;

        for entry in self.redo_stack.iter().rev() {
            discarded_entry_ids.push(entry.entry_id);
            discarded_labels.push(entry.label.clone());
            discarded_memory_bytes = discarded_memory_bytes.saturating_add(entry.memory_bytes);
        }
        self.redo_stack.clear();

        let record = RedoBranchAuditRecord {
            branch_id,
            fork_anchor_entry_id: self.undo_stack.last().map(|e| e.entry_id),
            diverged_at_ms: timestamp_ms,
            discarded_entry_ids,
            discarded_labels,
            discarded_memory_bytes,
            trigger_label: trigger_label.to_string(),
        };

        if self.policy.max_retained_branches > 0 {
            if self.branch_audits.len() >= self.policy.max_retained_branches {
                self.branch_audits.remove(0);
            }
            self.branch_audits.push(record.clone());
        }

        Some(record)
    }

    fn enforce_memory_budget(&mut self) -> EvictionReport {
        let mut report = self.empty_eviction_report();

        while self.total_memory_bytes() > self.policy.memory_budget_bytes
            && !self.redo_stack.is_empty()
        {
            let removed = self.redo_stack.remove(0);
            report.evicted_redo_entry_ids.push(removed.entry_id);
            report.reclaimed_bytes = report.reclaimed_bytes.saturating_add(removed.memory_bytes);
        }

        let mut evicted_ids = BTreeSet::new();

        while self.total_memory_bytes() > self.policy.memory_budget_bytes
            && self.undo_stack.len() > 1
        {
            let oldest_id = self.undo_stack[0].entry_id;
            if self.policy.protect_checkpoint_from_eviction
                && self.is_entry_checkpoint_anchored(oldest_id)
            {
                report.warnings_zh.push(format!(
                    "内存预算持续超限，被迫越过已锚定检查点条目 #{} 进行历史截断",
                    oldest_id
                ));
            }
            let removed = self.undo_stack.remove(0);
            evicted_ids.insert(removed.entry_id);
            report.evicted_undo_entry_ids.push(removed.entry_id);
            report.reclaimed_bytes = report.reclaimed_bytes.saturating_add(removed.memory_bytes);
        }

        if !evicted_ids.is_empty() {
            for cp in &mut self.checkpoints {
                if cp.status == CheckpointStatus::Anchored
                    && let Some(anchor_id) = cp.anchor_entry_id
                    && evicted_ids.contains(&anchor_id)
                {
                    cp.status = CheckpointStatus::Evicted;
                    report.evicted_checkpoint_ids.push(cp.checkpoint_id);
                    if cp.is_save_point {
                        self.saved_anchor_evicted = true;
                    }
                }
            }
            if let Some(save_id) = self.saved_anchor_entry_id
                && evicted_ids.contains(&save_id)
            {
                self.saved_anchor_evicted = true;
            }
        }

        report.remaining_bytes = self.total_memory_bytes();
        if report.remaining_bytes > self.policy.memory_budget_bytes {
            report.budget_overflow_retained = true;
            report.warnings_zh.push(format!(
                "单条最新记录内存占用（{} 字节）超过总预算（{} 字节），已保留最新条目以避免丢失当前操作",
                report.remaining_bytes, self.policy.memory_budget_bytes
            ));
        }

        report
    }

    fn empty_eviction_report(&self) -> EvictionReport {
        EvictionReport {
            evicted_redo_entry_ids: Vec::new(),
            evicted_undo_entry_ids: Vec::new(),
            evicted_checkpoint_ids: Vec::new(),
            reclaimed_bytes: 0,
            remaining_bytes: self.total_memory_bytes(),
            budget_overflow_retained: false,
            warnings_zh: Vec::new(),
        }
    }
}

fn apply_single_value(
    state: &mut BTreeMap<String, ParamValue>,
    target_path: &str,
    value: Option<ParamValue>,
) {
    match value {
        Some(v) => {
            state.insert(target_path.to_string(), v);
        }
        None => {
            state.remove(target_path);
        }
    }
}

fn estimate_mutation_bytes(target_path: &str) -> usize {
    target_path.len().saturating_add(48)
}

fn fnv_mix_byte(state: &mut u64, byte: u8) {
    *state ^= u64::from(byte);
    *state = state.wrapping_mul(FNV_PRIME);
}

fn compute_state_digest(state: &BTreeMap<String, ParamValue>) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for (k, v) in state {
        for b in (k.len() as u64).to_le_bytes() {
            fnv_mix_byte(&mut hash, b);
        }
        for b in k.as_bytes() {
            fnv_mix_byte(&mut hash, *b);
        }
        v.feed_hash(&mut hash);
    }
    hash
}

#[cfg(test)]
mod tests;
