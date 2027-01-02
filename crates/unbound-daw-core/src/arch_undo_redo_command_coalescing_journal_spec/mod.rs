use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const DEFAULT_COALESCING_WINDOW_MS: u64 = 350;
const DEFAULT_MAX_CONTINUOUS_SPAN_MS: u64 = 4000;
const DEFAULT_MAX_MERGES_PER_ENTRY: u32 = 256;
const DEFAULT_MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_MAX_UNDO_ENTRIES: usize = 512;
const DEFAULT_MAX_REDO_ENTRIES: usize = 256;
const DEFAULT_MAX_CHECKPOINT_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_HIGH_WATERMARK_PERMILLE: u16 = 900;
const DEFAULT_LOW_WATERMARK_PERMILLE: u16 = 750;
const DEFAULT_MAX_TRANSACTION_DEPTH: usize = 16;
const DEFAULT_AUTO_CHECKPOINT_INTERVAL_ENTRIES: usize = 32;
const DEFAULT_AUTO_CHECKPOINT_INTERVAL_MS: u64 = 60_000;
const DEFAULT_MAX_CHECKPOINTS: usize = 64;
const DEFAULT_MAX_AUDIT_RECORDS: usize = 512;
const BASE_ENTRY_OVERHEAD_BYTES: usize = 128;
const BASE_DELTA_OVERHEAD_BYTES: usize = 64;
const BASE_CHECKPOINT_OVERHEAD_BYTES: usize = 96;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalError {
    InvalidConfig {
        field: String,
        detail: String,
    },
    InvalidCommandId {
        command_id: u64,
    },
    DuplicateCommandId {
        command_id: u64,
    },
    EmptyCommandDeltas {
        command_id: u64,
    },
    EmptyTargetKey {
        command_id: u64,
    },
    MonotonicTimestampViolation {
        previous_ms: u64,
        incoming_ms: u64,
    },
    InvalidStateTransition {
        from: JournalLifecycleState,
        to: JournalLifecycleState,
        operation: String,
    },
    OperationBlockedByState {
        state: JournalLifecycleState,
        operation: String,
    },
    NoActiveTransaction {
        operation: String,
    },
    NestedTransactionDepthExceeded {
        current_depth: usize,
        max_depth: usize,
    },
    EmptyTransactionCommit {
        transaction_id: u64,
    },
    SavepointNotFound {
        name: String,
    },
    DuplicateSavepointName {
        name: String,
    },
    EmptySavepointName,
    NothingToUndo,
    NothingToRedo,
    InvalidStepCount {
        steps: usize,
    },
    EntryExceedsMemoryBudget {
        entry_bytes: usize,
        max_total_bytes: usize,
    },
    PinnedBudgetOverflow {
        pinned_bytes: usize,
        max_total_bytes: usize,
    },
    CheckpointExceedsBudget {
        snapshot_bytes: usize,
        max_checkpoint_bytes: usize,
    },
    CheckpointNotFound {
        checkpoint_id: u64,
    },
    EmptyCheckpointName,
    ChecksumMismatch {
        checkpoint_id: u64,
        recorded_checksum: u64,
        computed_checksum: u64,
    },
    CorruptedJournalSequence {
        detail: String,
    },
    CoalescingKeyMissing {
        command_id: u64,
    },
    ReplayStateMismatch {
        target_key: String,
        detail: String,
    },
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "配置项「{field}」非法：{detail}")
            }
            Self::InvalidCommandId { command_id } => {
                write!(f, "命令标识无效：{command_id}，必须大于零")
            }
            Self::DuplicateCommandId { command_id } => {
                write!(f, "检测到重复的命令标识：{command_id}")
            }
            Self::EmptyCommandDeltas { command_id } => {
                write!(f, "命令 {command_id} 不包含任何状态变更项")
            }
            Self::EmptyTargetKey { command_id } => {
                write!(f, "命令 {command_id} 包含空的目标状态键名")
            }
            Self::MonotonicTimestampViolation {
                previous_ms,
                incoming_ms,
            } => {
                write!(
                    f,
                    "时间戳破坏单调递增约束：上一时刻 {previous_ms} 毫秒，当前输入 {incoming_ms} 毫秒"
                )
            }
            Self::InvalidStateTransition {
                from,
                to,
                operation,
            } => {
                write!(
                    f,
                    "执行「{operation}」时发生非法状态迁移：禁止从「{}」迁移至「{}」",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::OperationBlockedByState { state, operation } => {
                write!(
                    f,
                    "当前生命周期状态「{}」禁止执行操作「{operation}」",
                    state.label_zh()
                )
            }
            Self::NoActiveTransaction { operation } => {
                write!(f, "当前没有打开的复合事务，无法执行「{operation}」")
            }
            Self::NestedTransactionDepthExceeded {
                current_depth,
                max_depth,
            } => {
                write!(
                    f,
                    "嵌套事务深度超限：当前深度 {current_depth}，允许上限 {max_depth}"
                )
            }
            Self::EmptyTransactionCommit { transaction_id } => {
                write!(f, "复合事务 {transaction_id} 不包含有效变更，禁止空提交")
            }
            Self::SavepointNotFound { name } => {
                write!(f, "当前事务中不存在名为「{name}」的保存点")
            }
            Self::DuplicateSavepointName { name } => {
                write!(f, "当前事务中已存在同名保存点「{name}」")
            }
            Self::EmptySavepointName => {
                write!(f, "事务保存点名称不能为空")
            }
            Self::NothingToUndo => {
                write!(f, "撤销栈为空，没有可撤销的历史记录")
            }
            Self::NothingToRedo => {
                write!(f, "重做栈为空，没有可重做的历史记录")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "批量撤销或重做步数无效：{steps}，必须大于零")
            }
            Self::EntryExceedsMemoryBudget {
                entry_bytes,
                max_total_bytes,
            } => {
                write!(
                    f,
                    "单条日志占用 {entry_bytes} 字节，超出全局内存预算上限 {max_total_bytes} 字节"
                )
            }
            Self::PinnedBudgetOverflow {
                pinned_bytes,
                max_total_bytes,
            } => {
                write!(
                    f,
                    "受保护固定条目占用 {pinned_bytes} 字节，超出全局内存预算上限 {max_total_bytes} 字节且无法裁剪"
                )
            }
            Self::CheckpointExceedsBudget {
                snapshot_bytes,
                max_checkpoint_bytes,
            } => {
                write!(
                    f,
                    "检查点快照占用 {snapshot_bytes} 字节，超出检查点内存上限 {max_checkpoint_bytes} 字节"
                )
            }
            Self::CheckpointNotFound { checkpoint_id } => {
                write!(f, "未找到标识为 {checkpoint_id} 的检查点快照")
            }
            Self::EmptyCheckpointName => {
                write!(f, "检查点名称不能为空")
            }
            Self::ChecksumMismatch {
                checkpoint_id,
                recorded_checksum,
                computed_checksum,
            } => {
                write!(
                    f,
                    "检查点 {checkpoint_id} 校验和不匹配：记录值 {recorded_checksum:#018x}，实算值 {computed_checksum:#018x}"
                )
            }
            Self::CorruptedJournalSequence { detail } => {
                write!(f, "事务日志序列完整性受损：{detail}")
            }
            Self::CoalescingKeyMissing { command_id } => {
                write!(f, "命令 {command_id} 启用了合并模式但未提供合并键")
            }
            Self::ReplayStateMismatch { target_key, detail } => {
                write!(f, "回放目标「{target_key}」时检测到状态不一致：{detail}")
            }
        }
    }
}

impl Error for JournalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalLifecycleState {
    Idle,
    CoalescingOpen,
    TransactionActive,
    Replaying,
    Compacting,
    SealedReadOnly,
}

impl JournalLifecycleState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲就绪",
            Self::CoalescingOpen => "合并窗口开启",
            Self::TransactionActive => "复合事务进行中",
            Self::Replaying => "历史回放中",
            Self::Compacting => "预算裁剪中",
            Self::SealedReadOnly => "只读冻结",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 1,
            Self::CoalescingOpen => 2,
            Self::TransactionActive => 3,
            Self::Replaying => 4,
            Self::Compacting => 5,
            Self::SealedReadOnly => 6,
        }
    }

    pub fn is_transition_allowed(self, target: Self) -> bool {
        match (self, target) {
            (Self::Idle, Self::CoalescingOpen)
            | (Self::Idle, Self::TransactionActive)
            | (Self::Idle, Self::Replaying)
            | (Self::Idle, Self::Compacting)
            | (Self::Idle, Self::SealedReadOnly) => true,
            (Self::CoalescingOpen, Self::Idle)
            | (Self::CoalescingOpen, Self::TransactionActive)
            | (Self::CoalescingOpen, Self::Replaying)
            | (Self::CoalescingOpen, Self::Compacting)
            | (Self::CoalescingOpen, Self::SealedReadOnly) => true,
            (Self::TransactionActive, Self::Idle) => true,
            (Self::Replaying, Self::Idle) => true,
            (Self::Compacting, Self::Idle) => true,
            (Self::SealedReadOnly, Self::Idle) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandDomain {
    MixerParameter,
    AutomationCurve,
    ClipArrangement,
    MidiNoteEdit,
    TrackRouting,
    PluginState,
    TempoMarker,
    TransportProject,
}

impl CommandDomain {
    pub fn code(self) -> u8 {
        match self {
            Self::MixerParameter => 1,
            Self::AutomationCurve => 2,
            Self::ClipArrangement => 3,
            Self::MidiNoteEdit => 4,
            Self::TrackRouting => 5,
            Self::PluginState => 6,
            Self::TempoMarker => 7,
            Self::TransportProject => 8,
        }
    }

    pub fn default_priority(self) -> u8 {
        match self {
            Self::TrackRouting | Self::TransportProject => 90,
            Self::PluginState | Self::TempoMarker => 75,
            Self::ClipArrangement | Self::MidiNoteEdit => 60,
            Self::AutomationCurve => 45,
            Self::MixerParameter => 35,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoalescingMode {
    Never,
    SameKeyWithinWindow,
    SameKeyUntilBarrier,
    AccumulateDelta,
}

impl CoalescingMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Never => 0,
            Self::SameKeyWithinWindow => 1,
            Self::SameKeyUntilBarrier => 2,
            Self::AccumulateDelta => 3,
        }
    }

    pub fn requires_key(self) -> bool {
        !matches!(self, Self::Never)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoalescingKey {
    pub domain: CommandDomain,
    pub entity_id: String,
    pub parameter_slot: String,
    pub gesture_id: u64,
}

impl CoalescingKey {
    pub fn new(
        domain: CommandDomain,
        entity_id: impl Into<String>,
        parameter_slot: impl Into<String>,
        gesture_id: u64,
    ) -> Self {
        Self {
            domain,
            entity_id: entity_id.into(),
            parameter_slot: parameter_slot.into(),
            gesture_id,
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        32 + self.entity_id.len() + self.parameter_slot.len()
    }

    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        hasher.write_u8(self.domain.code());
        hasher.write_str(&self.entity_id);
        hasher.write_str(&self.parameter_slot);
        hasher.write_u64(self.gesture_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterValue {
    Absent,
    ScalarMilli(i64),
    NormalizedMicro(i64),
    Toggle(bool),
    DiscreteIndex(u32),
    TextLabel(String),
    ByteBlob(Vec<u8>),
}

impl ParameterValue {
    pub fn estimated_bytes(&self) -> usize {
        match self {
            Self::Absent => 8,
            Self::ScalarMilli(_) | Self::NormalizedMicro(_) => 16,
            Self::Toggle(_) | Self::DiscreteIndex(_) => 12,
            Self::TextLabel(text) => 24 + text.len(),
            Self::ByteBlob(bytes) => 24 + bytes.len(),
        }
    }

    pub fn numeric_diff(&self, earlier: &Self) -> Option<i64> {
        match (self, earlier) {
            (Self::ScalarMilli(a), Self::ScalarMilli(b)) => a.checked_sub(*b),
            (Self::NormalizedMicro(a), Self::NormalizedMicro(b)) => a.checked_sub(*b),
            _ => None,
        }
    }

    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        match self {
            Self::Absent => hasher.write_u8(0),
            Self::ScalarMilli(v) => {
                hasher.write_u8(1);
                hasher.write_i64(*v);
            }
            Self::NormalizedMicro(v) => {
                hasher.write_u8(2);
                hasher.write_i64(*v);
            }
            Self::Toggle(v) => {
                hasher.write_u8(3);
                hasher.write_u8(if *v { 1 } else { 0 });
            }
            Self::DiscreteIndex(v) => {
                hasher.write_u8(4);
                hasher.write_u32(*v);
            }
            Self::TextLabel(text) => {
                hasher.write_u8(5);
                hasher.write_str(text);
            }
            Self::ByteBlob(bytes) => {
                hasher.write_u8(6);
                hasher.write_usize(bytes.len());
                hasher.write_bytes(bytes);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDelta {
    pub target_key: String,
    pub before: ParameterValue,
    pub after: ParameterValue,
    pub accumulated_delta: i64,
    pub merge_count: u32,
}

impl CommandDelta {
    pub fn new(
        target_key: impl Into<String>,
        before: ParameterValue,
        after: ParameterValue,
    ) -> Self {
        let initial_delta = match after.numeric_diff(&before) {
            Some(diff) => diff,
            None => 0,
        };
        Self {
            target_key: target_key.into(),
            before,
            after,
            accumulated_delta: initial_delta,
            merge_count: 1,
        }
    }

    pub fn is_no_op(&self) -> bool {
        self.before == self.after
    }

    pub fn estimated_bytes(&self) -> usize {
        BASE_DELTA_OVERHEAD_BYTES
            + self.target_key.len()
            + self.before.estimated_bytes()
            + self.after.estimated_bytes()
    }

    pub fn invert(&self) -> Self {
        Self {
            target_key: self.target_key.clone(),
            before: self.after.clone(),
            after: self.before.clone(),
            accumulated_delta: self.accumulated_delta.saturating_neg(),
            merge_count: self.merge_count,
        }
    }

    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        hasher.write_str(&self.target_key);
        self.before.feed_hash(hasher);
        self.after.feed_hash(hasher);
        hasher.write_i64(self.accumulated_delta);
        hasher.write_u32(self.merge_count);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalCommand {
    pub command_id: u64,
    pub domain: CommandDomain,
    pub coalescing_mode: CoalescingMode,
    pub coalescing_key: Option<CoalescingKey>,
    pub timestamp_ms: u64,
    pub label: String,
    pub deltas: Vec<CommandDelta>,
    pub pinned: bool,
    pub barrier_after: bool,
    pub priority: u8,
}

impl JournalCommand {
    pub fn new(
        command_id: u64,
        domain: CommandDomain,
        timestamp_ms: u64,
        label: impl Into<String>,
        deltas: Vec<CommandDelta>,
    ) -> Self {
        Self {
            command_id,
            domain,
            coalescing_mode: CoalescingMode::Never,
            coalescing_key: None,
            timestamp_ms,
            label: label.into(),
            deltas,
            pinned: false,
            barrier_after: false,
            priority: domain.default_priority(),
        }
    }

    pub fn with_coalescing(mut self, mode: CoalescingMode, key: CoalescingKey) -> Self {
        self.coalescing_mode = mode;
        self.coalescing_key = Some(key);
        self
    }

    pub fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn with_barrier_after(mut self, barrier_after: bool) -> Self {
        self.barrier_after = barrier_after;
        self
    }

    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    pub fn validate(&self) -> Result<(), JournalError> {
        if self.command_id == 0 {
            return Err(JournalError::InvalidCommandId {
                command_id: self.command_id,
            });
        }
        if self.deltas.is_empty() {
            return Err(JournalError::EmptyCommandDeltas {
                command_id: self.command_id,
            });
        }
        for delta in &self.deltas {
            if delta.target_key.trim().is_empty() {
                return Err(JournalError::EmptyTargetKey {
                    command_id: self.command_id,
                });
            }
        }
        if self.coalescing_mode.requires_key() && self.coalescing_key.is_none() {
            return Err(JournalError::CoalescingKeyMissing {
                command_id: self.command_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescingWindowConfig {
    pub default_window_ms: u64,
    pub max_continuous_span_ms: u64,
    pub max_merges_per_entry: u32,
    pub domain_window_overrides: BTreeMap<CommandDomain, u64>,
    pub drop_noop_on_coalesce: bool,
    pub seal_on_checkpoint: bool,
}

impl Default for CoalescingWindowConfig {
    fn default() -> Self {
        let mut overrides = BTreeMap::new();
        overrides.insert(CommandDomain::MixerParameter, 400);
        overrides.insert(CommandDomain::AutomationCurve, 300);
        overrides.insert(CommandDomain::MidiNoteEdit, 250);
        overrides.insert(CommandDomain::TrackRouting, 0);
        Self {
            default_window_ms: DEFAULT_COALESCING_WINDOW_MS,
            max_continuous_span_ms: DEFAULT_MAX_CONTINUOUS_SPAN_MS,
            max_merges_per_entry: DEFAULT_MAX_MERGES_PER_ENTRY,
            domain_window_overrides: overrides,
            drop_noop_on_coalesce: true,
            seal_on_checkpoint: true,
        }
    }
}

impl CoalescingWindowConfig {
    pub fn effective_window_ms(&self, domain: CommandDomain) -> u64 {
        match self.domain_window_overrides.get(&domain) {
            Some(ms) => *ms,
            None => self.default_window_ms,
        }
    }

    pub fn validate(&self) -> Result<(), JournalError> {
        if self.max_merges_per_entry == 0 {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_merges_per_entry"),
                detail: String::from("单条合并条目最大吸收次数必须大于零"),
            });
        }
        if self.max_continuous_span_ms < self.default_window_ms {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_continuous_span_ms"),
                detail: String::from("连续合并最大跨度不能小于默认合并窗口"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionPolicy {
    OldestUndoFirst,
    RedoFirstThenOldestUndo,
    PreferUnpinnedThenLowPriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetConfig {
    pub max_total_bytes: usize,
    pub max_undo_entries: usize,
    pub max_redo_entries: usize,
    pub max_checkpoint_bytes: usize,
    pub high_watermark_permille: u16,
    pub low_watermark_permille: u16,
    pub eviction_policy: EvictionPolicy,
    pub retain_latest_checkpoint: bool,
}

impl Default for MemoryBudgetConfig {
    fn default() -> Self {
        Self {
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            max_undo_entries: DEFAULT_MAX_UNDO_ENTRIES,
            max_redo_entries: DEFAULT_MAX_REDO_ENTRIES,
            max_checkpoint_bytes: DEFAULT_MAX_CHECKPOINT_BYTES,
            high_watermark_permille: DEFAULT_HIGH_WATERMARK_PERMILLE,
            low_watermark_permille: DEFAULT_LOW_WATERMARK_PERMILLE,
            eviction_policy: EvictionPolicy::RedoFirstThenOldestUndo,
            retain_latest_checkpoint: true,
        }
    }
}

impl MemoryBudgetConfig {
    pub fn validate(&self) -> Result<(), JournalError> {
        if self.max_total_bytes < 512 {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_total_bytes"),
                detail: String::from("全局内存预算下限为 512 字节"),
            });
        }
        if self.max_undo_entries == 0 {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_undo_entries"),
                detail: String::from("撤销栈最大条目数必须大于零"),
            });
        }
        if self.max_checkpoint_bytes > self.max_total_bytes {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_checkpoint_bytes"),
                detail: String::from("检查点内存预算不能大于全局内存预算"),
            });
        }
        if self.high_watermark_permille == 0
            || self.high_watermark_permille > 1000
            || self.low_watermark_permille == 0
            || self.low_watermark_permille > self.high_watermark_permille
        {
            return Err(JournalError::InvalidConfig {
                field: String::from("high_watermark_permille"),
                detail: String::from("水位千分比必须满足 0 < 低水位 <= 高水位 <= 1000"),
            });
        }
        Ok(())
    }

    pub fn low_watermark_bytes(&self) -> usize {
        self.max_total_bytes
            .saturating_mul(usize::from(self.low_watermark_permille))
            / 1000
    }

    pub fn high_watermark_bytes(&self) -> usize {
        self.max_total_bytes
            .saturating_mul(usize::from(self.high_watermark_permille))
            / 1000
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointPolicy {
    pub auto_checkpoint_enabled: bool,
    pub auto_interval_entries: usize,
    pub auto_interval_ms: u64,
    pub max_checkpoints: usize,
    pub verify_checksum_on_restore: bool,
}

impl Default for CheckpointPolicy {
    fn default() -> Self {
        Self {
            auto_checkpoint_enabled: true,
            auto_interval_entries: DEFAULT_AUTO_CHECKPOINT_INTERVAL_ENTRIES,
            auto_interval_ms: DEFAULT_AUTO_CHECKPOINT_INTERVAL_MS,
            max_checkpoints: DEFAULT_MAX_CHECKPOINTS,
            verify_checksum_on_restore: true,
        }
    }
}

impl CheckpointPolicy {
    pub fn validate(&self) -> Result<(), JournalError> {
        if self.max_checkpoints == 0 {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_checkpoints"),
                detail: String::from("最大检查点数量必须大于零"),
            });
        }
        if self.auto_checkpoint_enabled
            && self.auto_interval_entries == 0
            && self.auto_interval_ms == 0
        {
            return Err(JournalError::InvalidConfig {
                field: String::from("auto_interval_entries"),
                detail: String::from("启用自动检查点时，条目间隔与时间间隔不能同时为零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalConfig {
    pub coalescing: CoalescingWindowConfig,
    pub budget: MemoryBudgetConfig,
    pub checkpoint: CheckpointPolicy,
    pub max_transaction_depth: usize,
    pub allow_empty_transaction_commit: bool,
    pub compact_transaction_deltas: bool,
    pub enforce_monotonic_timestamps: bool,
    pub strict_replay_state_check: bool,
    pub max_audit_records: usize,
}

impl Default for JournalConfig {
    fn default() -> Self {
        Self {
            coalescing: CoalescingWindowConfig::default(),
            budget: MemoryBudgetConfig::default(),
            checkpoint: CheckpointPolicy::default(),
            max_transaction_depth: DEFAULT_MAX_TRANSACTION_DEPTH,
            allow_empty_transaction_commit: false,
            compact_transaction_deltas: true,
            enforce_monotonic_timestamps: true,
            strict_replay_state_check: true,
            max_audit_records: DEFAULT_MAX_AUDIT_RECORDS,
        }
    }
}

impl JournalConfig {
    pub fn validate(&self) -> Result<(), JournalError> {
        self.coalescing.validate()?;
        self.budget.validate()?;
        self.checkpoint.validate()?;
        if self.max_transaction_depth == 0 {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_transaction_depth"),
                detail: String::from("嵌套事务最大深度必须大于零"),
            });
        }
        if self.max_audit_records == 0 {
            return Err(JournalError::InvalidConfig {
                field: String::from("max_audit_records"),
                detail: String::from("审计轨迹保留上限必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    SingleCommand,
    CoalescedGroup,
    CompoundTransaction,
}

impl EntryKind {
    pub fn code(self) -> u8 {
        match self {
            Self::SingleCommand => 1,
            Self::CoalescedGroup => 2,
            Self::CompoundTransaction => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub entry_id: u64,
    pub sequence_no: u64,
    pub kind: EntryKind,
    pub domain: CommandDomain,
    pub coalescing_mode: CoalescingMode,
    pub coalescing_key: Option<CoalescingKey>,
    pub first_timestamp_ms: u64,
    pub last_timestamp_ms: u64,
    pub label: String,
    pub command_ids: Vec<u64>,
    pub deltas: Vec<CommandDelta>,
    pub merge_count: u32,
    pub pinned: bool,
    pub priority: u8,
    pub sealed: bool,
    pub memory_bytes: usize,
    pub entry_checksum: u64,
}

impl JournalEntry {
    fn from_command(entry_id: u64, sequence_no: u64, cmd: &JournalCommand) -> Self {
        let sealed = cmd.barrier_after || matches!(cmd.coalescing_mode, CoalescingMode::Never);
        let mut entry = Self {
            entry_id,
            sequence_no,
            kind: EntryKind::SingleCommand,
            domain: cmd.domain,
            coalescing_mode: cmd.coalescing_mode,
            coalescing_key: cmd.coalescing_key.clone(),
            first_timestamp_ms: cmd.timestamp_ms,
            last_timestamp_ms: cmd.timestamp_ms,
            label: cmd.label.clone(),
            command_ids: vec![cmd.command_id],
            deltas: cmd.deltas.clone(),
            merge_count: 1,
            pinned: cmd.pinned,
            priority: cmd.priority,
            sealed,
            memory_bytes: 0,
            entry_checksum: 0,
        };
        entry.recompute_accounting();
        entry
    }

    fn from_transaction(
        entry_id: u64,
        sequence_no: u64,
        label: String,
        domain: CommandDomain,
        first_timestamp_ms: u64,
        last_timestamp_ms: u64,
        command_ids: Vec<u64>,
        deltas: Vec<CommandDelta>,
        pinned: bool,
        priority: u8,
    ) -> Self {
        let mut entry = Self {
            entry_id,
            sequence_no,
            kind: EntryKind::CompoundTransaction,
            domain,
            coalescing_mode: CoalescingMode::Never,
            coalescing_key: None,
            first_timestamp_ms,
            last_timestamp_ms,
            label,
            command_ids,
            deltas,
            merge_count: 1,
            pinned,
            priority,
            sealed: true,
            memory_bytes: 0,
            entry_checksum: 0,
        };
        entry.recompute_accounting();
        entry
    }

    pub fn recompute_accounting(&mut self) {
        let key_bytes = match &self.coalescing_key {
            Some(key) => key.estimated_bytes(),
            None => 0,
        };
        let deltas_bytes: usize = self.deltas.iter().map(CommandDelta::estimated_bytes).sum();
        let cmd_ids_bytes = self.command_ids.len().saturating_mul(8);
        self.memory_bytes =
            BASE_ENTRY_OVERHEAD_BYTES + self.label.len() + key_bytes + deltas_bytes + cmd_ids_bytes;

        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.entry_id);
        hasher.write_u64(self.sequence_no);
        hasher.write_u8(self.kind.code());
        hasher.write_u8(self.domain.code());
        hasher.write_u8(self.coalescing_mode.code());
        if let Some(key) = &self.coalescing_key {
            hasher.write_u8(1);
            key.feed_hash(&mut hasher);
        } else {
            hasher.write_u8(0);
        }
        hasher.write_u64(self.first_timestamp_ms);
        hasher.write_u64(self.last_timestamp_ms);
        hasher.write_str(&self.label);
        hasher.write_usize(self.command_ids.len());
        for cid in &self.command_ids {
            hasher.write_u64(*cid);
        }
        hasher.write_usize(self.deltas.len());
        for delta in &self.deltas {
            delta.feed_hash(&mut hasher);
        }
        hasher.write_u32(self.merge_count);
        hasher.write_u8(if self.pinned { 1 } else { 0 });
        hasher.write_u8(self.priority);
        self.entry_checksum = hasher.finish();
    }

    pub fn is_net_noop(&self) -> bool {
        self.deltas.iter().all(CommandDelta::is_no_op)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalescingBreakReason {
    EmptyUndoStack,
    ModeNever,
    MissingCoalescingKey,
    KeyMismatch,
    ModeMismatch,
    PreviousEntrySealed,
    PreviousEntryIsTransaction,
    WindowExpired,
    MaxSpanExceeded,
    MaxMergeCountReached,
    DomainWindowDisabled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoalescingOutcome {
    MergedIntoExisting {
        entry_id: u64,
        merge_count: u32,
    },
    MergedAndDroppedNoOp {
        dropped_entry_id: u64,
    },
    OpenedNewEntry {
        entry_id: u64,
        break_reason: CoalescingBreakReason,
    },
    RecordedInTransaction {
        transaction_id: u64,
        buffered_commands: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandExecutionResult {
    pub command_id: u64,
    pub outcome: CoalescingOutcome,
    pub cleared_redo_entries: usize,
    pub invalidated_checkpoints: Vec<u64>,
    pub auto_checkpoint_id: Option<u64>,
    pub eviction_report: Option<EvictionReport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictedEntrySummary {
    pub entry_id: u64,
    pub from_redo_stack: bool,
    pub freed_bytes: usize,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_entries: Vec<EvictedEntrySummary>,
    pub evicted_checkpoint_ids: Vec<u64>,
    pub total_freed_bytes: usize,
    pub bytes_before: usize,
    pub bytes_after: usize,
    pub skipped_pinned_entries: usize,
}

impl EvictionReport {
    pub fn is_empty(&self) -> bool {
        self.evicted_entries.is_empty() && self.evicted_checkpoint_ids.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRecord {
    pub checkpoint_id: u64,
    pub name: String,
    pub journal_sequence: u64,
    pub cursor_entry_id: Option<u64>,
    pub created_at_ms: u64,
    pub state_snapshot: BTreeMap<String, ParameterValue>,
    pub state_checksum: u64,
    pub snapshot_bytes: usize,
    pub is_saved_clean_point: bool,
    pub auto_generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRestoreReport {
    pub checkpoint_id: u64,
    pub restored_sequence: u64,
    pub restored_keys_count: usize,
    pub undone_entries: usize,
    pub redone_entries: usize,
    pub verified_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionCommitReport {
    pub transaction_id: u64,
    pub nesting_depth_after: usize,
    pub committed_entry_id: Option<u64>,
    pub merged_command_count: usize,
    pub compacted_delta_count: usize,
    pub auto_checkpoint_id: Option<u64>,
    pub eviction_report: Option<EvictionReport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionAbortReport {
    pub transaction_id: u64,
    pub nesting_depth_after: usize,
    pub rolled_back_deltas: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayStepReport {
    pub entry_id: u64,
    pub label: String,
    pub applied_deltas: usize,
    pub resulting_state_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionAuditRecord {
    pub sequence_no: u64,
    pub timestamp_ms: u64,
    pub from: JournalLifecycleState,
    pub to: JournalLifecycleState,
    pub operation: String,
    pub accepted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalIntegrityReport {
    pub is_valid: bool,
    pub undo_entries_checked: usize,
    pub redo_entries_checked: usize,
    pub checkpoints_checked: usize,
    pub live_state_checksum: u64,
    pub journal_fingerprint: u64,
    pub total_tracked_bytes: usize,
    pub computed_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalMetrics {
    pub lifecycle_state: JournalLifecycleState,
    pub journal_sequence: u64,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub open_transaction_depth: usize,
    pub checkpoint_count: usize,
    pub total_memory_bytes: usize,
    pub undo_memory_bytes: usize,
    pub redo_memory_bytes: usize,
    pub checkpoint_memory_bytes: usize,
    pub pinned_memory_bytes: usize,
    pub memory_utilization_permille: u16,
    pub total_commands_executed: u64,
    pub total_commands_coalesced: u64,
    pub total_noop_coalesced_drops: u64,
    pub total_transactions_committed: u64,
    pub total_transactions_aborted: u64,
    pub total_undos: u64,
    pub total_redos: u64,
    pub total_evictions: u64,
    pub rejected_state_transitions: u64,
    pub is_dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TransactionSavepoint {
    name: String,
    command_count_at_mark: usize,
    delta_count_at_mark: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenTransactionFrame {
    transaction_id: u64,
    label: String,
    domain: CommandDomain,
    started_at_ms: u64,
    last_timestamp_ms: u64,
    command_ids: Vec<u64>,
    deltas: Vec<CommandDelta>,
    pinned: bool,
    priority: u8,
    savepoints: Vec<TransactionSavepoint>,
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i64(&mut self, value: i64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_str(&mut self, value: &str) {
        self.write_usize(value.len());
        self.write_bytes(value.as_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

pub fn compute_state_checksum(state: &BTreeMap<String, ParameterValue>) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_usize(state.len());
    for (key, value) in state {
        hasher.write_str(key);
        value.feed_hash(&mut hasher);
    }
    hasher.finish()
}

pub fn estimate_state_bytes(state: &BTreeMap<String, ParameterValue>) -> usize {
    let mut total = BASE_CHECKPOINT_OVERHEAD_BYTES;
    for (key, value) in state {
        total = total.saturating_add(32 + key.len() + value.estimated_bytes());
    }
    total
}

fn compact_deltas_preserving_order(raw_deltas: &[CommandDelta]) -> Vec<CommandDelta> {
    let mut first_before_by_key: BTreeMap<String, ParameterValue> = BTreeMap::new();
    let mut last_after_by_key: BTreeMap<String, ParameterValue> = BTreeMap::new();
    let mut acc_delta_by_key: BTreeMap<String, i64> = BTreeMap::new();
    let mut merge_count_by_key: BTreeMap<String, u32> = BTreeMap::new();
    let mut key_order: Vec<String> = Vec::new();

    for delta in raw_deltas {
        if !first_before_by_key.contains_key(&delta.target_key) {
            first_before_by_key.insert(delta.target_key.clone(), delta.before.clone());
            key_order.push(delta.target_key.clone());
        }
        last_after_by_key.insert(delta.target_key.clone(), delta.after.clone());
        let acc = acc_delta_by_key
            .entry(delta.target_key.clone())
            .or_insert(0);
        *acc = acc.saturating_add(delta.accumulated_delta);
        let cnt = merge_count_by_key
            .entry(delta.target_key.clone())
            .or_insert(0);
        *cnt = cnt.saturating_add(delta.merge_count);
    }

    let mut compacted = Vec::with_capacity(key_order.len());
    for key in key_order {
        if let (Some(before), Some(after)) = (
            first_before_by_key.remove(&key),
            last_after_by_key.remove(&key),
        ) {
            let accumulated_delta = match acc_delta_by_key.get(&key) {
                Some(v) => *v,
                None => 0,
            };
            let merge_count = match merge_count_by_key.get(&key) {
                Some(v) => *v,
                None => 1,
            };
            let item = CommandDelta {
                target_key: key,
                before,
                after,
                accumulated_delta,
                merge_count,
            };
            if !item.is_no_op() {
                compacted.push(item);
            }
        }
    }
    compacted
}

pub struct UndoRedoJournalEngine {
    config: JournalConfig,
    lifecycle_state: JournalLifecycleState,
    current_state: BTreeMap<String, ParameterValue>,
    undo_stack: VecDeque<JournalEntry>,
    redo_stack: Vec<JournalEntry>,
    open_transactions: Vec<OpenTransactionFrame>,
    checkpoints: BTreeMap<u64, CheckpointRecord>,
    seen_command_ids: BTreeSet<u64>,
    audit_log: VecDeque<TransitionAuditRecord>,
    next_entry_id: u64,
    next_transaction_id: u64,
    next_checkpoint_id: u64,
    journal_sequence: u64,
    last_timestamp_ms: u64,
    entries_since_auto_checkpoint: usize,
    last_checkpoint_timestamp_ms: u64,
    clean_point_state_checksum: u64,
    clean_point_entry_id: Option<u64>,
    undo_memory_bytes: usize,
    redo_memory_bytes: usize,
    checkpoint_memory_bytes: usize,
    total_commands_executed: u64,
    total_commands_coalesced: u64,
    total_noop_coalesced_drops: u64,
    total_transactions_committed: u64,
    total_transactions_aborted: u64,
    total_undos: u64,
    total_redos: u64,
    total_evictions: u64,
    rejected_state_transitions: u64,
}

impl UndoRedoJournalEngine {
    pub fn new(config: JournalConfig) -> Result<Self, JournalError> {
        Self::with_initial_state(config, BTreeMap::new())
    }

    pub fn with_initial_state(
        config: JournalConfig,
        initial_state: BTreeMap<String, ParameterValue>,
    ) -> Result<Self, JournalError> {
        config.validate()?;
        let initial_checksum = compute_state_checksum(&initial_state);
        Ok(Self {
            config,
            lifecycle_state: JournalLifecycleState::Idle,
            current_state: initial_state,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            open_transactions: Vec::new(),
            checkpoints: BTreeMap::new(),
            seen_command_ids: BTreeSet::new(),
            audit_log: VecDeque::new(),
            next_entry_id: 1,
            next_transaction_id: 1,
            next_checkpoint_id: 1,
            journal_sequence: 0,
            last_timestamp_ms: 0,
            entries_since_auto_checkpoint: 0,
            last_checkpoint_timestamp_ms: 0,
            clean_point_state_checksum: initial_checksum,
            clean_point_entry_id: None,
            undo_memory_bytes: 0,
            redo_memory_bytes: 0,
            checkpoint_memory_bytes: 0,
            total_commands_executed: 0,
            total_commands_coalesced: 0,
            total_noop_coalesced_drops: 0,
            total_transactions_committed: 0,
            total_transactions_aborted: 0,
            total_undos: 0,
            total_redos: 0,
            total_evictions: 0,
            rejected_state_transitions: 0,
        })
    }

    pub fn config(&self) -> &JournalConfig {
        &self.config
    }

    pub fn lifecycle_state(&self) -> JournalLifecycleState {
        self.lifecycle_state
    }

    pub fn current_state(&self) -> &BTreeMap<String, ParameterValue> {
        &self.current_state
    }

    pub fn get_value(&self, key: &str) -> Option<&ParameterValue> {
        self.current_state.get(key)
    }

    pub fn undo_entries(&self) -> &VecDeque<JournalEntry> {
        &self.undo_stack
    }

    pub fn redo_entries(&self) -> &[JournalEntry] {
        &self.redo_stack
    }

    pub fn checkpoints(&self) -> &BTreeMap<u64, CheckpointRecord> {
        &self.checkpoints
    }

    pub fn audit_log(&self) -> &VecDeque<TransitionAuditRecord> {
        &self.audit_log
    }

    pub fn is_dirty(&self) -> bool {
        let top_entry_id = self.undo_stack.back().map(|entry| entry.entry_id);
        let live_checksum = compute_state_checksum(&self.current_state);
        !(top_entry_id == self.clean_point_entry_id
            && live_checksum == self.clean_point_state_checksum)
    }

    pub fn mark_saved_clean_point(&mut self) -> Result<(), JournalError> {
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("标记已保存清洁点"),
            });
        }
        self.clean_point_entry_id = self.undo_stack.back().map(|entry| entry.entry_id);
        self.clean_point_state_checksum = compute_state_checksum(&self.current_state);
        for cp in self.checkpoints.values_mut() {
            cp.is_saved_clean_point = cp.cursor_entry_id == self.clean_point_entry_id
                && cp.state_checksum == self.clean_point_state_checksum;
        }
        Ok(())
    }

    fn record_audit(
        &mut self,
        timestamp_ms: u64,
        from: JournalLifecycleState,
        to: JournalLifecycleState,
        operation: &str,
        accepted: bool,
    ) {
        if self.audit_log.len() >= self.config.max_audit_records {
            let _ = self.audit_log.pop_front();
        }
        self.audit_log.push_back(TransitionAuditRecord {
            sequence_no: self.journal_sequence,
            timestamp_ms,
            from,
            to,
            operation: String::from(operation),
            accepted,
        });
    }

    fn transition_state(
        &mut self,
        target: JournalLifecycleState,
        timestamp_ms: u64,
        operation: &str,
    ) -> Result<(), JournalError> {
        if self.lifecycle_state == target {
            return Ok(());
        }
        let from = self.lifecycle_state;
        if !from.is_transition_allowed(target) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            self.record_audit(timestamp_ms, from, target, operation, false);
            return Err(JournalError::InvalidStateTransition {
                from,
                to: target,
                operation: String::from(operation),
            });
        }
        self.lifecycle_state = target;
        self.record_audit(timestamp_ms, from, target, operation, true);
        Ok(())
    }

    fn check_timestamp(&mut self, timestamp_ms: u64) -> Result<(), JournalError> {
        if self.config.enforce_monotonic_timestamps && timestamp_ms < self.last_timestamp_ms {
            return Err(JournalError::MonotonicTimestampViolation {
                previous_ms: self.last_timestamp_ms,
                incoming_ms: timestamp_ms,
            });
        }
        if timestamp_ms > self.last_timestamp_ms {
            self.last_timestamp_ms = timestamp_ms;
        }
        Ok(())
    }

    fn apply_deltas_forward(&mut self, deltas: &[CommandDelta]) -> Result<(), JournalError> {
        if self.config.strict_replay_state_check {
            let mut staged: BTreeMap<String, ParameterValue> = BTreeMap::new();
            for delta in deltas {
                let current_val = match staged.get(&delta.target_key) {
                    Some(v) => v.clone(),
                    None => match self.current_state.get(&delta.target_key) {
                        Some(v) => v.clone(),
                        None => ParameterValue::Absent,
                    },
                };
                if current_val != delta.before {
                    return Err(JournalError::ReplayStateMismatch {
                        target_key: delta.target_key.clone(),
                        detail: String::from("前向应用前状态与记录的前态不一致"),
                    });
                }
                staged.insert(delta.target_key.clone(), delta.after.clone());
            }
        }
        for delta in deltas {
            match &delta.after {
                ParameterValue::Absent => {
                    self.current_state.remove(&delta.target_key);
                }
                other => {
                    self.current_state
                        .insert(delta.target_key.clone(), other.clone());
                }
            }
        }
        Ok(())
    }

    fn apply_deltas_backward(&mut self, deltas: &[CommandDelta]) -> Result<(), JournalError> {
        if self.config.strict_replay_state_check {
            let mut staged: BTreeMap<String, ParameterValue> = BTreeMap::new();
            for delta in deltas.iter().rev() {
                let current_val = match staged.get(&delta.target_key) {
                    Some(v) => v.clone(),
                    None => match self.current_state.get(&delta.target_key) {
                        Some(v) => v.clone(),
                        None => ParameterValue::Absent,
                    },
                };
                if current_val != delta.after {
                    return Err(JournalError::ReplayStateMismatch {
                        target_key: delta.target_key.clone(),
                        detail: String::from("逆向撤销前状态与记录的后态不一致"),
                    });
                }
                staged.insert(delta.target_key.clone(), delta.before.clone());
            }
        }
        for delta in deltas.iter().rev() {
            match &delta.before {
                ParameterValue::Absent => {
                    self.current_state.remove(&delta.target_key);
                }
                other => {
                    self.current_state
                        .insert(delta.target_key.clone(), other.clone());
                }
            }
        }
        Ok(())
    }

    pub fn seal_coalescing_window(&mut self) -> Result<(), JournalError> {
        match self.lifecycle_state {
            JournalLifecycleState::Idle => Ok(()),
            JournalLifecycleState::CoalescingOpen => {
                if let Some(last) = self.undo_stack.back_mut() {
                    last.sealed = true;
                }
                self.transition_state(
                    JournalLifecycleState::Idle,
                    self.last_timestamp_ms,
                    "手动封口合并窗口",
                )
            }
            other => {
                self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
                Err(JournalError::OperationBlockedByState {
                    state: other,
                    operation: String::from("封口合并窗口"),
                })
            }
        }
    }

    pub fn seal_read_only(&mut self, timestamp_ms: u64) -> Result<(), JournalError> {
        self.check_timestamp(timestamp_ms)?;
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            self.record_audit(
                timestamp_ms,
                self.lifecycle_state,
                JournalLifecycleState::SealedReadOnly,
                "切换只读冻结态",
                false,
            );
            return Err(JournalError::InvalidStateTransition {
                from: self.lifecycle_state,
                to: JournalLifecycleState::SealedReadOnly,
                operation: String::from("切换只读冻结态"),
            });
        }
        if let Some(last) = self.undo_stack.back_mut() {
            last.sealed = true;
        }
        self.transition_state(
            JournalLifecycleState::SealedReadOnly,
            timestamp_ms,
            "切换只读冻结态",
        )
    }

    pub fn reopen_from_read_only(&mut self, timestamp_ms: u64) -> Result<(), JournalError> {
        self.check_timestamp(timestamp_ms)?;
        if self.lifecycle_state != JournalLifecycleState::SealedReadOnly {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("从只读冻结态恢复"),
            });
        }
        self.transition_state(
            JournalLifecycleState::Idle,
            timestamp_ms,
            "从只读冻结态恢复",
        )
    }

    pub fn execute_command(
        &mut self,
        cmd: JournalCommand,
    ) -> Result<CommandExecutionResult, JournalError> {
        cmd.validate()?;
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("执行命令"),
            });
        }
        if self.seen_command_ids.contains(&cmd.command_id) {
            return Err(JournalError::DuplicateCommandId {
                command_id: cmd.command_id,
            });
        }
        self.check_timestamp(cmd.timestamp_ms)?;

        if self.lifecycle_state == JournalLifecycleState::TransactionActive {
            self.apply_deltas_forward(&cmd.deltas)?;
            self.seen_command_ids.insert(cmd.command_id);
            self.total_commands_executed = self.total_commands_executed.saturating_add(1);
            if let Some(frame) = self.open_transactions.last_mut() {
                frame.last_timestamp_ms = cmd.timestamp_ms;
                frame.command_ids.push(cmd.command_id);
                frame.deltas.extend(cmd.deltas);
                frame.pinned = frame.pinned || cmd.pinned;
                if cmd.priority > frame.priority {
                    frame.priority = cmd.priority;
                }
                let tx_id = frame.transaction_id;
                let buffered_commands = frame.command_ids.len();
                return Ok(CommandExecutionResult {
                    command_id: cmd.command_id,
                    outcome: CoalescingOutcome::RecordedInTransaction {
                        transaction_id: tx_id,
                        buffered_commands,
                    },
                    cleared_redo_entries: 0,
                    invalidated_checkpoints: Vec::new(),
                    auto_checkpoint_id: None,
                    eviction_report: None,
                });
            }
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("事务内记录命令"),
            });
        }

        let probe_entry =
            JournalEntry::from_command(self.next_entry_id, self.journal_sequence + 1, &cmd);
        if probe_entry.memory_bytes > self.config.budget.max_total_bytes {
            return Err(JournalError::EntryExceedsMemoryBudget {
                entry_bytes: probe_entry.memory_bytes,
                max_total_bytes: self.config.budget.max_total_bytes,
            });
        }

        self.apply_deltas_forward(&cmd.deltas)?;
        self.seen_command_ids.insert(cmd.command_id);
        self.total_commands_executed = self.total_commands_executed.saturating_add(1);
        self.journal_sequence = self.journal_sequence.saturating_add(1);

        let (cleared_redo_entries, invalidated_checkpoints) = self.clear_redo_branch();

        let coalescing_check = self.evaluate_coalescing(&cmd);
        let outcome = match coalescing_check {
            Ok(()) => self.merge_command_into_back(&cmd)?,
            Err(break_reason) => {
                if let Some(prev) = self.undo_stack.back_mut() {
                    prev.sealed = true;
                }
                let entry_id = self.next_entry_id;
                self.next_entry_id = self.next_entry_id.saturating_add(1);
                let new_entry = JournalEntry::from_command(entry_id, self.journal_sequence, &cmd);
                self.undo_memory_bytes = self
                    .undo_memory_bytes
                    .saturating_add(new_entry.memory_bytes);
                let should_open_window = !new_entry.sealed;
                self.undo_stack.push_back(new_entry);
                self.entries_since_auto_checkpoint =
                    self.entries_since_auto_checkpoint.saturating_add(1);
                if should_open_window {
                    self.transition_state(
                        JournalLifecycleState::CoalescingOpen,
                        cmd.timestamp_ms,
                        "开启命令合并窗口",
                    )?;
                } else if self.lifecycle_state == JournalLifecycleState::CoalescingOpen {
                    self.transition_state(
                        JournalLifecycleState::Idle,
                        cmd.timestamp_ms,
                        "新条目非合并模式自动封口",
                    )?;
                }
                CoalescingOutcome::OpenedNewEntry {
                    entry_id,
                    break_reason,
                }
            }
        };

        let auto_checkpoint_id = self.maybe_create_auto_checkpoint(cmd.timestamp_ms)?;
        let eviction_report = self.enforce_memory_budget_internal(cmd.timestamp_ms)?;

        Ok(CommandExecutionResult {
            command_id: cmd.command_id,
            outcome,
            cleared_redo_entries,
            invalidated_checkpoints,
            auto_checkpoint_id,
            eviction_report,
        })
    }

    fn evaluate_coalescing(&self, cmd: &JournalCommand) -> Result<(), CoalescingBreakReason> {
        let Some(prev) = self.undo_stack.back() else {
            return Err(CoalescingBreakReason::EmptyUndoStack);
        };
        if matches!(cmd.coalescing_mode, CoalescingMode::Never) {
            return Err(CoalescingBreakReason::ModeNever);
        }
        if prev.kind == EntryKind::CompoundTransaction {
            return Err(CoalescingBreakReason::PreviousEntryIsTransaction);
        }
        if prev.sealed {
            return Err(CoalescingBreakReason::PreviousEntrySealed);
        }
        if prev.coalescing_mode != cmd.coalescing_mode {
            return Err(CoalescingBreakReason::ModeMismatch);
        }
        let (Some(prev_key), Some(next_key)) = (&prev.coalescing_key, &cmd.coalescing_key) else {
            return Err(CoalescingBreakReason::MissingCoalescingKey);
        };
        if prev_key != next_key {
            return Err(CoalescingBreakReason::KeyMismatch);
        }
        if prev.merge_count >= self.config.coalescing.max_merges_per_entry {
            return Err(CoalescingBreakReason::MaxMergeCountReached);
        }
        let total_span = cmd.timestamp_ms.saturating_sub(prev.first_timestamp_ms);
        if total_span > self.config.coalescing.max_continuous_span_ms {
            return Err(CoalescingBreakReason::MaxSpanExceeded);
        }
        match cmd.coalescing_mode {
            CoalescingMode::SameKeyWithinWindow | CoalescingMode::AccumulateDelta => {
                let window_ms = self.config.coalescing.effective_window_ms(cmd.domain);
                if window_ms == 0 {
                    return Err(CoalescingBreakReason::DomainWindowDisabled);
                }
                let gap = cmd.timestamp_ms.saturating_sub(prev.last_timestamp_ms);
                if gap > window_ms {
                    return Err(CoalescingBreakReason::WindowExpired);
                }
            }
            CoalescingMode::SameKeyUntilBarrier => {}
            CoalescingMode::Never => return Err(CoalescingBreakReason::ModeNever),
        }
        Ok(())
    }

    fn merge_command_into_back(
        &mut self,
        cmd: &JournalCommand,
    ) -> Result<CoalescingOutcome, JournalError> {
        let Some(entry) = self.undo_stack.back_mut() else {
            return Err(JournalError::CorruptedJournalSequence {
                detail: String::from("尝试合并命令时撤销栈顶意外为空"),
            });
        };
        let bytes_before = entry.memory_bytes;
        entry.kind = EntryKind::CoalescedGroup;
        entry.last_timestamp_ms = cmd.timestamp_ms;
        entry.sequence_no = self.journal_sequence;
        entry.command_ids.push(cmd.command_id);
        entry.merge_count = entry.merge_count.saturating_add(1);
        entry.pinned = entry.pinned || cmd.pinned;
        if cmd.priority > entry.priority {
            entry.priority = cmd.priority;
        }
        if cmd.barrier_after {
            entry.sealed = true;
        }

        for incoming in &cmd.deltas {
            if let Some(existing) = entry
                .deltas
                .iter_mut()
                .find(|d| d.target_key == incoming.target_key)
            {
                existing.after = incoming.after.clone();
                if matches!(cmd.coalescing_mode, CoalescingMode::AccumulateDelta) {
                    existing.accumulated_delta = existing
                        .accumulated_delta
                        .saturating_add(incoming.accumulated_delta);
                } else if let Some(diff) = existing.after.numeric_diff(&existing.before) {
                    existing.accumulated_delta = diff;
                }
                existing.merge_count = existing.merge_count.saturating_add(1);
            } else {
                entry.deltas.push(incoming.clone());
            }
        }
        entry.recompute_accounting();
        let bytes_after = entry.memory_bytes;
        let entry_id = entry.entry_id;
        let merge_count = entry.merge_count;
        let should_seal_now = entry.sealed;
        let is_noop = entry.is_net_noop();

        self.undo_memory_bytes = self
            .undo_memory_bytes
            .saturating_sub(bytes_before)
            .saturating_add(bytes_after);
        self.total_commands_coalesced = self.total_commands_coalesced.saturating_add(1);

        if is_noop && self.config.coalescing.drop_noop_on_coalesce {
            if let Some(dropped) = self.undo_stack.pop_back() {
                self.undo_memory_bytes =
                    self.undo_memory_bytes.saturating_sub(dropped.memory_bytes);
                self.total_noop_coalesced_drops = self.total_noop_coalesced_drops.saturating_add(1);
                if self.lifecycle_state == JournalLifecycleState::CoalescingOpen {
                    self.transition_state(
                        JournalLifecycleState::Idle,
                        cmd.timestamp_ms,
                        "合并抵消为零净变更并自动封口",
                    )?;
                }
                return Ok(CoalescingOutcome::MergedAndDroppedNoOp {
                    dropped_entry_id: dropped.entry_id,
                });
            }
        }

        if should_seal_now && self.lifecycle_state == JournalLifecycleState::CoalescingOpen {
            self.transition_state(
                JournalLifecycleState::Idle,
                cmd.timestamp_ms,
                "遇到命令屏障封口合并窗口",
            )?;
        }

        Ok(CoalescingOutcome::MergedIntoExisting {
            entry_id,
            merge_count,
        })
    }

    pub fn begin_transaction(
        &mut self,
        label: impl Into<String>,
        domain: CommandDomain,
        timestamp_ms: u64,
    ) -> Result<u64, JournalError> {
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("开启复合事务"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        if self.open_transactions.len() >= self.config.max_transaction_depth {
            return Err(JournalError::NestedTransactionDepthExceeded {
                current_depth: self.open_transactions.len(),
                max_depth: self.config.max_transaction_depth,
            });
        }
        if self.open_transactions.is_empty() {
            if let Some(last) = self.undo_stack.back_mut() {
                last.sealed = true;
            }
            self.transition_state(
                JournalLifecycleState::TransactionActive,
                timestamp_ms,
                "开启根复合事务",
            )?;
        }
        let tx_id = self.next_transaction_id;
        self.next_transaction_id = self.next_transaction_id.saturating_add(1);
        self.open_transactions.push(OpenTransactionFrame {
            transaction_id: tx_id,
            label: label.into(),
            domain,
            started_at_ms: timestamp_ms,
            last_timestamp_ms: timestamp_ms,
            command_ids: Vec::new(),
            deltas: Vec::new(),
            pinned: false,
            priority: domain.default_priority(),
            savepoints: Vec::new(),
        });
        Ok(tx_id)
    }

    pub fn create_savepoint(&mut self, name: impl Into<String>) -> Result<(), JournalError> {
        if self.lifecycle_state != JournalLifecycleState::TransactionActive {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("创建事务保存点"),
            });
        }
        let sp_name = name.into();
        if sp_name.trim().is_empty() {
            return Err(JournalError::EmptySavepointName);
        }
        let Some(frame) = self.open_transactions.last_mut() else {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("创建事务保存点"),
            });
        };
        if frame.savepoints.iter().any(|sp| sp.name == sp_name) {
            return Err(JournalError::DuplicateSavepointName { name: sp_name });
        }
        frame.savepoints.push(TransactionSavepoint {
            name: sp_name,
            command_count_at_mark: frame.command_ids.len(),
            delta_count_at_mark: frame.deltas.len(),
        });
        Ok(())
    }

    pub fn rollback_to_savepoint(&mut self, name: &str) -> Result<usize, JournalError> {
        if self.lifecycle_state != JournalLifecycleState::TransactionActive {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("回滚至事务保存点"),
            });
        }
        let (target_cmd_count, target_delta_count, sp_index) = {
            let Some(frame) = self.open_transactions.last() else {
                return Err(JournalError::NoActiveTransaction {
                    operation: String::from("回滚至事务保存点"),
                });
            };
            let Some(idx) = frame.savepoints.iter().position(|sp| sp.name == name) else {
                return Err(JournalError::SavepointNotFound {
                    name: String::from(name),
                });
            };
            let sp = &frame.savepoints[idx];
            (sp.command_count_at_mark, sp.delta_count_at_mark, idx)
        };

        let deltas_to_revert: Vec<CommandDelta> = {
            let Some(frame) = self.open_transactions.last() else {
                return Err(JournalError::NoActiveTransaction {
                    operation: String::from("回滚至事务保存点"),
                });
            };
            frame.deltas[target_delta_count..].to_vec()
        };

        self.apply_deltas_backward(&deltas_to_revert)?;

        if let Some(frame) = self.open_transactions.last_mut() {
            for removed_cid in frame.command_ids.drain(target_cmd_count..) {
                self.seen_command_ids.remove(&removed_cid);
            }
            frame.deltas.truncate(target_delta_count);
            frame.savepoints.truncate(sp_index + 1);
        }

        Ok(deltas_to_revert.len())
    }

    pub fn commit_transaction(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<TransactionCommitReport, JournalError> {
        if self.lifecycle_state != JournalLifecycleState::TransactionActive {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("提交复合事务"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        let Some(frame) = self.open_transactions.pop() else {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("提交复合事务"),
            });
        };

        if let Some(parent) = self.open_transactions.last_mut() {
            parent.last_timestamp_ms = timestamp_ms;
            parent.command_ids.extend(frame.command_ids.iter().copied());
            parent.deltas.extend(frame.deltas.iter().cloned());
            parent.pinned = parent.pinned || frame.pinned;
            if frame.priority > parent.priority {
                parent.priority = frame.priority;
            }
            return Ok(TransactionCommitReport {
                transaction_id: frame.transaction_id,
                nesting_depth_after: self.open_transactions.len(),
                committed_entry_id: None,
                merged_command_count: frame.command_ids.len(),
                compacted_delta_count: frame.deltas.len(),
                auto_checkpoint_id: None,
                eviction_report: None,
            });
        }

        let final_deltas = if self.config.compact_transaction_deltas {
            compact_deltas_preserving_order(&frame.deltas)
        } else {
            frame.deltas.clone()
        };

        if final_deltas.is_empty() {
            if !self.config.allow_empty_transaction_commit {
                self.open_transactions.push(frame);
                return Err(JournalError::EmptyTransactionCommit {
                    transaction_id: match self.open_transactions.last() {
                        Some(f) => f.transaction_id,
                        None => 0,
                    },
                });
            }
            self.transition_state(
                JournalLifecycleState::Idle,
                timestamp_ms,
                "提交净空复合事务并回归空闲",
            )?;
            self.total_transactions_committed = self.total_transactions_committed.saturating_add(1);
            return Ok(TransactionCommitReport {
                transaction_id: frame.transaction_id,
                nesting_depth_after: 0,
                committed_entry_id: None,
                merged_command_count: frame.command_ids.len(),
                compacted_delta_count: 0,
                auto_checkpoint_id: None,
                eviction_report: None,
            });
        }

        let entry_id = self.next_entry_id;
        let next_seq = self.journal_sequence.saturating_add(1);
        let merged_command_count = frame.command_ids.len();
        let compacted_delta_count = final_deltas.len();
        let entry = JournalEntry::from_transaction(
            entry_id,
            next_seq,
            frame.label.clone(),
            frame.domain,
            frame.started_at_ms,
            timestamp_ms,
            frame.command_ids.clone(),
            final_deltas,
            frame.pinned,
            frame.priority,
        );
        if entry.memory_bytes > self.config.budget.max_total_bytes {
            let entry_bytes = entry.memory_bytes;
            self.open_transactions.push(frame);
            return Err(JournalError::EntryExceedsMemoryBudget {
                entry_bytes,
                max_total_bytes: self.config.budget.max_total_bytes,
            });
        }

        self.next_entry_id = self.next_entry_id.saturating_add(1);
        self.journal_sequence = next_seq;
        let _ = self.clear_redo_branch();
        self.undo_memory_bytes = self.undo_memory_bytes.saturating_add(entry.memory_bytes);
        self.undo_stack.push_back(entry);
        self.entries_since_auto_checkpoint = self.entries_since_auto_checkpoint.saturating_add(1);
        self.total_transactions_committed = self.total_transactions_committed.saturating_add(1);
        self.transition_state(JournalLifecycleState::Idle, timestamp_ms, "提交根复合事务")?;

        let auto_checkpoint_id = self.maybe_create_auto_checkpoint(timestamp_ms)?;
        let eviction_report = self.enforce_memory_budget_internal(timestamp_ms)?;

        Ok(TransactionCommitReport {
            transaction_id: frame.transaction_id,
            nesting_depth_after: 0,
            committed_entry_id: Some(entry_id),
            merged_command_count,
            compacted_delta_count,
            auto_checkpoint_id,
            eviction_report,
        })
    }

    pub fn abort_transaction(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<TransactionAbortReport, JournalError> {
        if self.lifecycle_state != JournalLifecycleState::TransactionActive {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("中止复合事务"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        let Some(frame) = self.open_transactions.pop() else {
            return Err(JournalError::NoActiveTransaction {
                operation: String::from("中止复合事务"),
            });
        };

        if let Err(err) = self.apply_deltas_backward(&frame.deltas) {
            self.open_transactions.push(frame);
            return Err(err);
        }
        for cid in &frame.command_ids {
            self.seen_command_ids.remove(cid);
        }
        let rolled_back_deltas = frame.deltas.len();
        self.total_transactions_aborted = self.total_transactions_aborted.saturating_add(1);
        if self.open_transactions.is_empty() {
            self.transition_state(
                JournalLifecycleState::Idle,
                timestamp_ms,
                "中止根复合事务并回滚",
            )?;
        }

        Ok(TransactionAbortReport {
            transaction_id: frame.transaction_id,
            nesting_depth_after: self.open_transactions.len(),
            rolled_back_deltas,
        })
    }

    pub fn undo(&mut self, timestamp_ms: u64) -> Result<ReplayStepReport, JournalError> {
        let mut results = self.undo_steps(1, timestamp_ms)?;
        match results.pop() {
            Some(step) => Ok(step),
            None => Err(JournalError::NothingToUndo),
        }
    }

    pub fn undo_steps(
        &mut self,
        steps: usize,
        timestamp_ms: u64,
    ) -> Result<Vec<ReplayStepReport>, JournalError> {
        if steps == 0 {
            return Err(JournalError::InvalidStepCount { steps });
        }
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("执行撤销"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        if self.undo_stack.is_empty() {
            return Err(JournalError::NothingToUndo);
        }

        self.transition_state(
            JournalLifecycleState::Replaying,
            timestamp_ms,
            "开始历史撤销回放",
        )?;

        let mut reports = Vec::new();
        let actual_steps = steps.min(self.undo_stack.len());
        for _ in 0..actual_steps {
            let Some(mut entry) = self.undo_stack.pop_back() else {
                break;
            };
            if let Err(err) = self.apply_deltas_backward(&entry.deltas) {
                self.undo_stack.push_back(entry);
                let _ = self.transition_state(
                    JournalLifecycleState::Idle,
                    timestamp_ms,
                    "撤销回放异常中止",
                );
                return Err(err);
            }
            entry.sealed = true;
            let bytes = entry.memory_bytes;
            let applied_deltas = entry.deltas.len();
            let entry_id = entry.entry_id;
            let label = entry.label.clone();
            self.undo_memory_bytes = self.undo_memory_bytes.saturating_sub(bytes);
            self.redo_memory_bytes = self.redo_memory_bytes.saturating_add(bytes);
            self.redo_stack.push(entry);
            self.total_undos = self.total_undos.saturating_add(1);
            reports.push(ReplayStepReport {
                entry_id,
                label,
                applied_deltas,
                resulting_state_checksum: compute_state_checksum(&self.current_state),
            });
        }

        self.transition_state(
            JournalLifecycleState::Idle,
            timestamp_ms,
            "完成历史撤销回放",
        )?;
        let _ = self.enforce_memory_budget_internal(timestamp_ms)?;
        Ok(reports)
    }

    pub fn redo(&mut self, timestamp_ms: u64) -> Result<ReplayStepReport, JournalError> {
        let mut results = self.redo_steps(1, timestamp_ms)?;
        match results.pop() {
            Some(step) => Ok(step),
            None => Err(JournalError::NothingToRedo),
        }
    }

    pub fn redo_steps(
        &mut self,
        steps: usize,
        timestamp_ms: u64,
    ) -> Result<Vec<ReplayStepReport>, JournalError> {
        if steps == 0 {
            return Err(JournalError::InvalidStepCount { steps });
        }
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("执行重做"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        if self.redo_stack.is_empty() {
            return Err(JournalError::NothingToRedo);
        }

        self.transition_state(
            JournalLifecycleState::Replaying,
            timestamp_ms,
            "开始历史重做回放",
        )?;

        let mut reports = Vec::new();
        let actual_steps = steps.min(self.redo_stack.len());
        for _ in 0..actual_steps {
            let Some(mut entry) = self.redo_stack.pop() else {
                break;
            };
            if let Err(err) = self.apply_deltas_forward(&entry.deltas) {
                self.redo_stack.push(entry);
                let _ = self.transition_state(
                    JournalLifecycleState::Idle,
                    timestamp_ms,
                    "重做回放异常中止",
                );
                return Err(err);
            }
            entry.sealed = true;
            let bytes = entry.memory_bytes;
            let applied_deltas = entry.deltas.len();
            let entry_id = entry.entry_id;
            let label = entry.label.clone();
            self.redo_memory_bytes = self.redo_memory_bytes.saturating_sub(bytes);
            self.undo_memory_bytes = self.undo_memory_bytes.saturating_add(bytes);
            self.undo_stack.push_back(entry);
            self.total_redos = self.total_redos.saturating_add(1);
            reports.push(ReplayStepReport {
                entry_id,
                label,
                applied_deltas,
                resulting_state_checksum: compute_state_checksum(&self.current_state),
            });
        }

        self.transition_state(
            JournalLifecycleState::Idle,
            timestamp_ms,
            "完成历史重做回放",
        )?;
        let _ = self.enforce_memory_budget_internal(timestamp_ms)?;
        Ok(reports)
    }

    pub fn create_checkpoint(
        &mut self,
        name: impl Into<String>,
        timestamp_ms: u64,
        mark_clean: bool,
    ) -> Result<CheckpointRecord, JournalError> {
        let cp_name = name.into();
        if cp_name.trim().is_empty() {
            return Err(JournalError::EmptyCheckpointName);
        }
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("创建检查点快照"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        self.create_checkpoint_internal(cp_name, timestamp_ms, mark_clean, false)
    }

    fn create_checkpoint_internal(
        &mut self,
        name: String,
        timestamp_ms: u64,
        mark_clean: bool,
        auto_generated: bool,
    ) -> Result<CheckpointRecord, JournalError> {
        let snapshot_bytes = estimate_state_bytes(&self.current_state) + name.len();
        if snapshot_bytes > self.config.budget.max_checkpoint_bytes {
            return Err(JournalError::CheckpointExceedsBudget {
                snapshot_bytes,
                max_checkpoint_bytes: self.config.budget.max_checkpoint_bytes,
            });
        }
        if self.config.coalescing.seal_on_checkpoint {
            if let Some(last) = self.undo_stack.back_mut() {
                last.sealed = true;
            }
            if self.lifecycle_state == JournalLifecycleState::CoalescingOpen {
                self.transition_state(
                    JournalLifecycleState::Idle,
                    timestamp_ms,
                    "创建检查点自动封口合并窗口",
                )?;
            }
        }

        let cp_id = self.next_checkpoint_id;
        self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);
        let state_checksum = compute_state_checksum(&self.current_state);
        let cursor_entry_id = self.undo_stack.back().map(|e| e.entry_id);
        let record = CheckpointRecord {
            checkpoint_id: cp_id,
            name,
            journal_sequence: self.journal_sequence,
            cursor_entry_id,
            created_at_ms: timestamp_ms,
            state_snapshot: self.current_state.clone(),
            state_checksum,
            snapshot_bytes,
            is_saved_clean_point: mark_clean,
            auto_generated,
        };
        if mark_clean {
            for existing in self.checkpoints.values_mut() {
                existing.is_saved_clean_point = false;
            }
            self.clean_point_entry_id = cursor_entry_id;
            self.clean_point_state_checksum = state_checksum;
        }
        self.checkpoint_memory_bytes = self
            .checkpoint_memory_bytes
            .saturating_add(record.snapshot_bytes);
        self.checkpoints.insert(cp_id, record.clone());
        self.entries_since_auto_checkpoint = 0;
        self.last_checkpoint_timestamp_ms = timestamp_ms;
        self.trim_excess_checkpoints();
        Ok(record)
    }

    fn maybe_create_auto_checkpoint(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<Option<u64>, JournalError> {
        if !self.config.checkpoint.auto_checkpoint_enabled {
            return Ok(None);
        }
        let hit_entry_trigger = self.config.checkpoint.auto_interval_entries > 0
            && self.entries_since_auto_checkpoint >= self.config.checkpoint.auto_interval_entries;
        let hit_time_trigger = self.config.checkpoint.auto_interval_ms > 0
            && self.entries_since_auto_checkpoint > 0
            && timestamp_ms.saturating_sub(self.last_checkpoint_timestamp_ms)
                >= self.config.checkpoint.auto_interval_ms;
        if !hit_entry_trigger && !hit_time_trigger {
            return Ok(None);
        }
        let name = format!("自动检查点#{}", self.next_checkpoint_id);
        let cp = self.create_checkpoint_internal(name, timestamp_ms, false, true)?;
        Ok(Some(cp.checkpoint_id))
    }

    fn trim_excess_checkpoints(&mut self) {
        while self.checkpoints.len() > self.config.checkpoint.max_checkpoints {
            let victim = self
                .checkpoints
                .iter()
                .find(|(_, cp)| !cp.is_saved_clean_point)
                .map(|(id, _)| *id);
            let victim_id = match victim {
                Some(id) => id,
                None => match self.checkpoints.keys().next().copied() {
                    Some(id) => id,
                    None => break,
                },
            };
            if let Some(removed) = self.checkpoints.remove(&victim_id) {
                self.checkpoint_memory_bytes = self
                    .checkpoint_memory_bytes
                    .saturating_sub(removed.snapshot_bytes);
            }
        }
    }

    pub fn jump_to_checkpoint(
        &mut self,
        checkpoint_id: u64,
        timestamp_ms: u64,
    ) -> Result<CheckpointRestoreReport, JournalError> {
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("跳转恢复检查点"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        let Some(cp) = self.checkpoints.get(&checkpoint_id).cloned() else {
            return Err(JournalError::CheckpointNotFound { checkpoint_id });
        };

        let computed = compute_state_checksum(&cp.state_snapshot);
        if self.config.checkpoint.verify_checksum_on_restore && computed != cp.state_checksum {
            return Err(JournalError::ChecksumMismatch {
                checkpoint_id,
                recorded_checksum: cp.state_checksum,
                computed_checksum: computed,
            });
        }

        self.transition_state(
            JournalLifecycleState::Replaying,
            timestamp_ms,
            "开始跳转至检查点快照",
        )?;

        let mut undone_entries = 0usize;
        let mut redone_entries = 0usize;

        match cp.cursor_entry_id {
            None => {
                while let Some(mut entry) = self.undo_stack.pop_back() {
                    entry.sealed = true;
                    let bytes = entry.memory_bytes;
                    self.undo_memory_bytes = self.undo_memory_bytes.saturating_sub(bytes);
                    self.redo_memory_bytes = self.redo_memory_bytes.saturating_add(bytes);
                    self.redo_stack.push(entry);
                    undone_entries = undone_entries.saturating_add(1);
                }
            }
            Some(target_entry_id) => {
                if let Some(pos) = self
                    .undo_stack
                    .iter()
                    .position(|entry| entry.entry_id == target_entry_id)
                {
                    let to_pop = self.undo_stack.len().saturating_sub(pos + 1);
                    for _ in 0..to_pop {
                        if let Some(mut entry) = self.undo_stack.pop_back() {
                            entry.sealed = true;
                            let bytes = entry.memory_bytes;
                            self.undo_memory_bytes = self.undo_memory_bytes.saturating_sub(bytes);
                            self.redo_memory_bytes = self.redo_memory_bytes.saturating_add(bytes);
                            self.redo_stack.push(entry);
                            undone_entries = undone_entries.saturating_add(1);
                        }
                    }
                } else if let Some(pos) = self
                    .redo_stack
                    .iter()
                    .position(|entry| entry.entry_id == target_entry_id)
                {
                    let to_redo = self.redo_stack.len().saturating_sub(pos);
                    for _ in 0..to_redo {
                        if let Some(mut entry) = self.redo_stack.pop() {
                            entry.sealed = true;
                            let bytes = entry.memory_bytes;
                            self.redo_memory_bytes = self.redo_memory_bytes.saturating_sub(bytes);
                            self.undo_memory_bytes = self.undo_memory_bytes.saturating_add(bytes);
                            self.undo_stack.push_back(entry);
                            redone_entries = redone_entries.saturating_add(1);
                        }
                    }
                }
            }
        }

        self.current_state = cp.state_snapshot.clone();
        self.transition_state(
            JournalLifecycleState::Idle,
            timestamp_ms,
            "完成检查点快照恢复",
        )?;

        Ok(CheckpointRestoreReport {
            checkpoint_id,
            restored_sequence: cp.journal_sequence,
            restored_keys_count: self.current_state.len(),
            undone_entries,
            redone_entries,
            verified_checksum: computed,
        })
    }

    pub fn corrupt_checkpoint_checksum_for_audit_test(
        &mut self,
        checkpoint_id: u64,
        corrupted_checksum: u64,
    ) -> Result<(), JournalError> {
        let Some(cp) = self.checkpoints.get_mut(&checkpoint_id) else {
            return Err(JournalError::CheckpointNotFound { checkpoint_id });
        };
        cp.state_checksum = corrupted_checksum;
        Ok(())
    }

    fn clear_redo_branch(&mut self) -> (usize, Vec<u64>) {
        let cleared_count = self.redo_stack.len();
        if cleared_count == 0 {
            return (0, Vec::new());
        }
        let mut abandoned_entry_ids = BTreeSet::new();
        for entry in self.redo_stack.drain(..) {
            abandoned_entry_ids.insert(entry.entry_id);
        }
        self.redo_memory_bytes = 0;

        let mut invalidated_checkpoints = Vec::new();
        for (cp_id, cp) in &self.checkpoints {
            if let Some(cursor_id) = cp.cursor_entry_id {
                if abandoned_entry_ids.contains(&cursor_id) {
                    invalidated_checkpoints.push(*cp_id);
                }
            }
        }
        for cp_id in &invalidated_checkpoints {
            if let Some(removed) = self.checkpoints.remove(cp_id) {
                self.checkpoint_memory_bytes = self
                    .checkpoint_memory_bytes
                    .saturating_sub(removed.snapshot_bytes);
            }
        }
        (cleared_count, invalidated_checkpoints)
    }

    pub fn enforce_memory_budget(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<EvictionReport, JournalError> {
        if matches!(
            self.lifecycle_state,
            JournalLifecycleState::TransactionActive
                | JournalLifecycleState::Replaying
                | JournalLifecycleState::Compacting
                | JournalLifecycleState::SealedReadOnly
        ) {
            self.rejected_state_transitions = self.rejected_state_transitions.saturating_add(1);
            return Err(JournalError::OperationBlockedByState {
                state: self.lifecycle_state,
                operation: String::from("执行内存预算裁剪"),
            });
        }
        self.check_timestamp(timestamp_ms)?;
        match self.enforce_memory_budget_internal(timestamp_ms)? {
            Some(report) => Ok(report),
            None => {
                let bytes = self.total_memory_bytes();
                Ok(EvictionReport {
                    evicted_entries: Vec::new(),
                    evicted_checkpoint_ids: Vec::new(),
                    total_freed_bytes: 0,
                    bytes_before: bytes,
                    bytes_after: bytes,
                    skipped_pinned_entries: 0,
                })
            }
        }
    }

    fn total_memory_bytes(&self) -> usize {
        self.undo_memory_bytes
            .saturating_add(self.redo_memory_bytes)
            .saturating_add(self.checkpoint_memory_bytes)
    }

    fn pinned_memory_bytes(&self) -> usize {
        let undo_pinned: usize = self
            .undo_stack
            .iter()
            .filter(|e| e.pinned)
            .map(|e| e.memory_bytes)
            .sum();
        let redo_pinned: usize = self
            .redo_stack
            .iter()
            .filter(|e| e.pinned)
            .map(|e| e.memory_bytes)
            .sum();
        undo_pinned.saturating_add(redo_pinned)
    }

    fn enforce_memory_budget_internal(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<Option<EvictionReport>, JournalError> {
        let bytes_before = self.total_memory_bytes();
        let over_undo_count = self.undo_stack.len() > self.config.budget.max_undo_entries;
        let over_redo_count = self.redo_stack.len() > self.config.budget.max_redo_entries;
        let over_cp_bytes = self.checkpoint_memory_bytes > self.config.budget.max_checkpoint_bytes;
        let over_high_watermark = bytes_before > self.config.budget.high_watermark_bytes()
            || bytes_before > self.config.budget.max_total_bytes;

        if !over_undo_count && !over_redo_count && !over_cp_bytes && !over_high_watermark {
            return Ok(None);
        }

        let prev_state = self.lifecycle_state;
        self.transition_state(
            JournalLifecycleState::Compacting,
            timestamp_ms,
            "触发内存预算裁剪",
        )?;

        let mut evicted_entries = Vec::new();
        let mut evicted_checkpoint_ids = Vec::new();
        let mut total_freed_bytes = 0usize;
        let mut skipped_pinned_entries = 0usize;

        while self.checkpoint_memory_bytes > self.config.budget.max_checkpoint_bytes {
            let min_keep = if self.config.budget.retain_latest_checkpoint {
                1
            } else {
                0
            };
            if self.checkpoints.len() <= min_keep {
                break;
            }
            let latest_id = self.checkpoints.keys().next_back().copied();
            let victim = self
                .checkpoints
                .iter()
                .find(|(id, cp)| Some(**id) != latest_id && !cp.is_saved_clean_point)
                .map(|(id, _)| *id)
                .or_else(|| {
                    self.checkpoints
                        .keys()
                        .find(|id| Some(**id) != latest_id)
                        .copied()
                });
            let Some(cp_id) = victim else {
                break;
            };
            if let Some(removed) = self.checkpoints.remove(&cp_id) {
                self.checkpoint_memory_bytes = self
                    .checkpoint_memory_bytes
                    .saturating_sub(removed.snapshot_bytes);
                total_freed_bytes = total_freed_bytes.saturating_add(removed.snapshot_bytes);
                evicted_checkpoint_ids.push(cp_id);
                self.total_evictions = self.total_evictions.saturating_add(1);
            }
        }

        while self.redo_stack.len() > self.config.budget.max_redo_entries {
            if let Some((idx, skipped)) = self.find_evictable_redo_index() {
                skipped_pinned_entries = skipped_pinned_entries.saturating_add(skipped);
                let removed = self.redo_stack.remove(idx);
                self.redo_memory_bytes =
                    self.redo_memory_bytes.saturating_sub(removed.memory_bytes);
                total_freed_bytes = total_freed_bytes.saturating_add(removed.memory_bytes);
                evicted_entries.push(EvictedEntrySummary {
                    entry_id: removed.entry_id,
                    from_redo_stack: true,
                    freed_bytes: removed.memory_bytes,
                    label: removed.label,
                });
                self.total_evictions = self.total_evictions.saturating_add(1);
            } else {
                break;
            }
        }

        while self.undo_stack.len() > self.config.budget.max_undo_entries {
            if let Some((idx, skipped)) = self.find_evictable_undo_index() {
                skipped_pinned_entries = skipped_pinned_entries.saturating_add(skipped);
                if let Some(removed) = self.undo_stack.remove(idx) {
                    self.undo_memory_bytes =
                        self.undo_memory_bytes.saturating_sub(removed.memory_bytes);
                    total_freed_bytes = total_freed_bytes.saturating_add(removed.memory_bytes);
                    evicted_entries.push(EvictedEntrySummary {
                        entry_id: removed.entry_id,
                        from_redo_stack: false,
                        freed_bytes: removed.memory_bytes,
                        label: removed.label,
                    });
                    self.total_evictions = self.total_evictions.saturating_add(1);
                }
            } else {
                break;
            }
        }

        let target_bytes = self.config.budget.low_watermark_bytes();
        while self.total_memory_bytes() > target_bytes
            && (self.total_memory_bytes() > self.config.budget.high_watermark_bytes()
                || !evicted_entries.is_empty()
                || !evicted_checkpoint_ids.is_empty())
        {
            let evicted_one = match self.config.budget.eviction_policy {
                EvictionPolicy::OldestUndoFirst => {
                    self.evict_one_undo(
                        &mut evicted_entries,
                        &mut total_freed_bytes,
                        &mut skipped_pinned_entries,
                    ) || self.evict_one_redo(
                        &mut evicted_entries,
                        &mut total_freed_bytes,
                        &mut skipped_pinned_entries,
                    )
                }
                EvictionPolicy::RedoFirstThenOldestUndo => {
                    self.evict_one_redo(
                        &mut evicted_entries,
                        &mut total_freed_bytes,
                        &mut skipped_pinned_entries,
                    ) || self.evict_one_undo(
                        &mut evicted_entries,
                        &mut total_freed_bytes,
                        &mut skipped_pinned_entries,
                    )
                }
                EvictionPolicy::PreferUnpinnedThenLowPriority => self
                    .evict_lowest_priority_unpinned(
                        &mut evicted_entries,
                        &mut total_freed_bytes,
                        &mut skipped_pinned_entries,
                    ),
            };
            if !evicted_one {
                break;
            }
        }

        self.transition_state(
            JournalLifecycleState::Idle,
            timestamp_ms,
            "完成内存预算裁剪",
        )?;
        if prev_state == JournalLifecycleState::CoalescingOpen {
            if let Some(last) = self.undo_stack.back() {
                if !last.sealed {
                    self.transition_state(
                        JournalLifecycleState::CoalescingOpen,
                        timestamp_ms,
                        "恢复合并窗口开启态",
                    )?;
                }
            }
        }

        let bytes_after = self.total_memory_bytes();
        if bytes_after > self.config.budget.max_total_bytes {
            return Err(JournalError::PinnedBudgetOverflow {
                pinned_bytes: self.pinned_memory_bytes(),
                max_total_bytes: self.config.budget.max_total_bytes,
            });
        }

        Ok(Some(EvictionReport {
            evicted_entries,
            evicted_checkpoint_ids,
            total_freed_bytes,
            bytes_before,
            bytes_after,
            skipped_pinned_entries,
        }))
    }

    fn find_evictable_undo_index(&self) -> Option<(usize, usize)> {
        let mut skipped = 0usize;
        for (idx, entry) in self.undo_stack.iter().enumerate() {
            if entry.pinned {
                skipped = skipped.saturating_add(1);
                continue;
            }
            return Some((idx, skipped));
        }
        None
    }

    fn find_evictable_redo_index(&self) -> Option<(usize, usize)> {
        let mut skipped = 0usize;
        for (idx, entry) in self.redo_stack.iter().enumerate() {
            if entry.pinned {
                skipped = skipped.saturating_add(1);
                continue;
            }
            return Some((idx, skipped));
        }
        None
    }

    fn evict_one_undo(
        &mut self,
        evicted_entries: &mut Vec<EvictedEntrySummary>,
        total_freed_bytes: &mut usize,
        skipped_pinned_entries: &mut usize,
    ) -> bool {
        let Some((idx, skipped)) = self.find_evictable_undo_index() else {
            return false;
        };
        *skipped_pinned_entries = skipped_pinned_entries.saturating_add(skipped);
        if let Some(removed) = self.undo_stack.remove(idx) {
            self.undo_memory_bytes = self.undo_memory_bytes.saturating_sub(removed.memory_bytes);
            *total_freed_bytes = total_freed_bytes.saturating_add(removed.memory_bytes);
            evicted_entries.push(EvictedEntrySummary {
                entry_id: removed.entry_id,
                from_redo_stack: false,
                freed_bytes: removed.memory_bytes,
                label: removed.label,
            });
            self.total_evictions = self.total_evictions.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn evict_one_redo(
        &mut self,
        evicted_entries: &mut Vec<EvictedEntrySummary>,
        total_freed_bytes: &mut usize,
        skipped_pinned_entries: &mut usize,
    ) -> bool {
        let Some((idx, skipped)) = self.find_evictable_redo_index() else {
            return false;
        };
        *skipped_pinned_entries = skipped_pinned_entries.saturating_add(skipped);
        let removed = self.redo_stack.remove(idx);
        self.redo_memory_bytes = self.redo_memory_bytes.saturating_sub(removed.memory_bytes);
        *total_freed_bytes = total_freed_bytes.saturating_add(removed.memory_bytes);
        evicted_entries.push(EvictedEntrySummary {
            entry_id: removed.entry_id,
            from_redo_stack: true,
            freed_bytes: removed.memory_bytes,
            label: removed.label,
        });
        self.total_evictions = self.total_evictions.saturating_add(1);
        true
    }

    fn evict_lowest_priority_unpinned(
        &mut self,
        evicted_entries: &mut Vec<EvictedEntrySummary>,
        total_freed_bytes: &mut usize,
        skipped_pinned_entries: &mut usize,
    ) -> bool {
        let mut best_candidate: Option<(bool, usize, u8, u64)> = None;
        for (idx, entry) in self.redo_stack.iter().enumerate() {
            if entry.pinned {
                *skipped_pinned_entries = skipped_pinned_entries.saturating_add(1);
                continue;
            }
            let key = (true, idx, entry.priority, entry.entry_id);
            match best_candidate {
                None => best_candidate = Some(key),
                Some((_, _, best_prio, best_id)) => {
                    if entry.priority < best_prio
                        || (entry.priority == best_prio && entry.entry_id < best_id)
                    {
                        best_candidate = Some(key);
                    }
                }
            }
        }
        for (idx, entry) in self.undo_stack.iter().enumerate() {
            if entry.pinned {
                *skipped_pinned_entries = skipped_pinned_entries.saturating_add(1);
                continue;
            }
            let key = (false, idx, entry.priority, entry.entry_id);
            match best_candidate {
                None => best_candidate = Some(key),
                Some((is_redo, _, best_prio, best_id)) => {
                    if entry.priority < best_prio
                        || (entry.priority == best_prio && !is_redo && entry.entry_id < best_id)
                    {
                        best_candidate = Some(key);
                    }
                }
            }
        }
        let Some((from_redo, idx, _, _)) = best_candidate else {
            return false;
        };
        if from_redo {
            let removed = self.redo_stack.remove(idx);
            self.redo_memory_bytes = self.redo_memory_bytes.saturating_sub(removed.memory_bytes);
            *total_freed_bytes = total_freed_bytes.saturating_add(removed.memory_bytes);
            evicted_entries.push(EvictedEntrySummary {
                entry_id: removed.entry_id,
                from_redo_stack: true,
                freed_bytes: removed.memory_bytes,
                label: removed.label,
            });
            self.total_evictions = self.total_evictions.saturating_add(1);
            true
        } else if let Some(removed) = self.undo_stack.remove(idx) {
            self.undo_memory_bytes = self.undo_memory_bytes.saturating_sub(removed.memory_bytes);
            *total_freed_bytes = total_freed_bytes.saturating_add(removed.memory_bytes);
            evicted_entries.push(EvictedEntrySummary {
                entry_id: removed.entry_id,
                from_redo_stack: false,
                freed_bytes: removed.memory_bytes,
                label: removed.label,
            });
            self.total_evictions = self.total_evictions.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn compute_journal_fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u8(self.lifecycle_state.code());
        hasher.write_u64(self.journal_sequence);
        hasher.write_u64(compute_state_checksum(&self.current_state));
        hasher.write_usize(self.undo_stack.len());
        for entry in &self.undo_stack {
            hasher.write_u64(entry.entry_checksum);
        }
        hasher.write_usize(self.redo_stack.len());
        for entry in &self.redo_stack {
            hasher.write_u64(entry.entry_checksum);
        }
        hasher.write_usize(self.checkpoints.len());
        for (id, cp) in &self.checkpoints {
            hasher.write_u64(*id);
            hasher.write_u64(cp.state_checksum);
        }
        hasher.finish()
    }

    pub fn verify_integrity(&self) -> Result<JournalIntegrityReport, JournalError> {
        let mut computed_undo_bytes = 0usize;
        let mut prev_id = 0u64;
        for entry in &self.undo_stack {
            if entry.entry_id <= prev_id {
                return Err(JournalError::CorruptedJournalSequence {
                    detail: String::from("撤销栈条目编号未严格递增"),
                });
            }
            prev_id = entry.entry_id;
            let mut copy = entry.clone();
            copy.recompute_accounting();
            if copy.entry_checksum != entry.entry_checksum {
                return Err(JournalError::CorruptedJournalSequence {
                    detail: format!("撤销条目 {} 校验和不一致", entry.entry_id),
                });
            }
            computed_undo_bytes = computed_undo_bytes.saturating_add(copy.memory_bytes);
        }

        let mut computed_redo_bytes = 0usize;
        for entry in &self.redo_stack {
            let mut copy = entry.clone();
            copy.recompute_accounting();
            if copy.entry_checksum != entry.entry_checksum {
                return Err(JournalError::CorruptedJournalSequence {
                    detail: format!("重做条目 {} 校验和不一致", entry.entry_id),
                });
            }
            computed_redo_bytes = computed_redo_bytes.saturating_add(copy.memory_bytes);
        }

        let mut computed_cp_bytes = 0usize;
        for (cp_id, cp) in &self.checkpoints {
            let recomputed = compute_state_checksum(&cp.state_snapshot);
            if recomputed != cp.state_checksum {
                return Err(JournalError::ChecksumMismatch {
                    checkpoint_id: *cp_id,
                    recorded_checksum: cp.state_checksum,
                    computed_checksum: recomputed,
                });
            }
            computed_cp_bytes = computed_cp_bytes.saturating_add(cp.snapshot_bytes);
        }

        let computed_bytes = computed_undo_bytes
            .saturating_add(computed_redo_bytes)
            .saturating_add(computed_cp_bytes);
        let tracked_bytes = self.total_memory_bytes();
        if computed_bytes != tracked_bytes {
            return Err(JournalError::CorruptedJournalSequence {
                detail: format!(
                    "内存账本不一致：记录值 {tracked_bytes} 字节，实算值 {computed_bytes} 字节"
                ),
            });
        }

        Ok(JournalIntegrityReport {
            is_valid: true,
            undo_entries_checked: self.undo_stack.len(),
            redo_entries_checked: self.redo_stack.len(),
            checkpoints_checked: self.checkpoints.len(),
            live_state_checksum: compute_state_checksum(&self.current_state),
            journal_fingerprint: self.compute_journal_fingerprint(),
            total_tracked_bytes: tracked_bytes,
            computed_bytes,
        })
    }

    pub fn metrics(&self) -> JournalMetrics {
        let total = self.total_memory_bytes();
        let utilization = if self.config.budget.max_total_bytes == 0 {
            0
        } else {
            let ratio = total.saturating_mul(1000) / self.config.budget.max_total_bytes;
            if ratio > 1000 { 1000 } else { ratio as u16 }
        };
        JournalMetrics {
            lifecycle_state: self.lifecycle_state,
            journal_sequence: self.journal_sequence,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            open_transaction_depth: self.open_transactions.len(),
            checkpoint_count: self.checkpoints.len(),
            total_memory_bytes: total,
            undo_memory_bytes: self.undo_memory_bytes,
            redo_memory_bytes: self.redo_memory_bytes,
            checkpoint_memory_bytes: self.checkpoint_memory_bytes,
            pinned_memory_bytes: self.pinned_memory_bytes(),
            memory_utilization_permille: utilization,
            total_commands_executed: self.total_commands_executed,
            total_commands_coalesced: self.total_commands_coalesced,
            total_noop_coalesced_drops: self.total_noop_coalesced_drops,
            total_transactions_committed: self.total_transactions_committed,
            total_transactions_aborted: self.total_transactions_aborted,
            total_undos: self.total_undos,
            total_redos: self.total_redos,
            total_evictions: self.total_evictions,
            rejected_state_transitions: self.rejected_state_transitions,
            is_dirty: self.is_dirty(),
        }
    }
}

#[cfg(test)]
mod tests;
