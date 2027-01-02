use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkerThreadId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExecBatchId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProcessBlockSeq(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThreadRole {
    AudioMain,
    AudioWorker,
    GuiMain,
    BackgroundIo,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecCallPhase {
    Idle,
    ProcessCallback,
    FlushCallback,
    Activate,
    Deactivate,
    StateLoad,
    GuiEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockDomain {
    AudioGraph,
    ThreadPoolDispatch,
    PluginInstanceState,
    GuiParameterQueue,
    MidiEventQueue,
    DiskStreamBuffer,
}

impl LockDomain {
    pub fn hierarchy_rank(self) -> u8 {
        match self {
            LockDomain::AudioGraph => 1,
            LockDomain::ThreadPoolDispatch => 2,
            LockDomain::PluginInstanceState => 3,
            LockDomain::GuiParameterQueue => 4,
            LockDomain::MidiEventQueue => 5,
            LockDomain::DiskStreamBuffer => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            LockDomain::AudioGraph => "音频图锁",
            LockDomain::ThreadPoolDispatch => "线程池调度锁",
            LockDomain::PluginInstanceState => "插件实例状态锁",
            LockDomain::GuiParameterQueue => "界面参数队列锁",
            LockDomain::MidiEventQueue => "MIDI 事件队列锁",
            LockDomain::DiskStreamBuffer => "磁盘流缓冲锁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackReason {
    PoolDisabledByPolicy,
    SingleWorkerConfigured,
    BufferTooSmallForParallel,
    PoolSaturated,
    PoolShuttingDown,
    PluginCooldownActive,
    DeadlockRiskMitigated,
    BudgetExhaustedForBlock,
}

impl FallbackReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            FallbackReason::PoolDisabledByPolicy => "策略已禁用并行线程池执行",
            FallbackReason::SingleWorkerConfigured => "当前仅配置单个工作线程",
            FallbackReason::BufferTooSmallForParallel => "当前音频块帧数低于并行调度阈值",
            FallbackReason::PoolSaturated => "工作线程池已处于饱和状态",
            FallbackReason::PoolShuttingDown => "工作线程池正在关闭排水",
            FallbackReason::PluginCooldownActive => "插件处于超时冷却降级窗口内",
            FallbackReason::DeadlockRiskMitigated => "检测到潜在死锁风险并自动降级为内联执行",
            FallbackReason::BudgetExhaustedForBlock => "当前音频块的并行任务配额已耗尽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecBatchState {
    Pending,
    Dispatched,
    Running,
    Completed,
    CompletedInline,
    TimedOut,
    Cancelled,
    AbortedDeadlockRisk,
}

impl ExecBatchState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            ExecBatchState::Completed
                | ExecBatchState::CompletedInline
                | ExecBatchState::TimedOut
                | ExecBatchState::Cancelled
                | ExecBatchState::AbortedDeadlockRisk
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TaskOutcome {
    Succeeded,
    Failed,
    TimedOut,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PoolLifecycle {
    Uninitialized,
    Active,
    Degraded,
    Draining,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadPoolGuardError {
    InvalidPolicyConfig {
        field: String,
        detail: String,
    },
    UnauthorizedThreadRole {
        role: ThreadRole,
    },
    DisallowedPhase {
        phase: ExecCallPhase,
    },
    ReentrantRequestForbidden {
        plugin_id: PluginInstanceId,
        depth: u32,
    },
    ZeroTaskCount {
        plugin_id: PluginInstanceId,
    },
    TaskCountExceedsLimit {
        plugin_id: PluginInstanceId,
        requested: u32,
        limit: u32,
    },
    BlockTaskBudgetExceeded {
        plugin_id: PluginInstanceId,
        used: u32,
        requested: u32,
        budget: u32,
    },
    PoolNotAccepting {
        lifecycle: PoolLifecycle,
    },
    LockOrderViolation {
        thread_label: String,
        held: LockDomain,
        requested: LockDomain,
    },
    LockNotHeld {
        thread_label: String,
        domain: LockDomain,
    },
    DeadlockCycleDetected {
        cycle_nodes: Vec<String>,
    },
    WaitForNonRealtimeForbidden {
        role: ThreadRole,
        target: String,
    },
    BatchNotFound {
        batch_id: ExecBatchId,
    },
    BatchAlreadyTerminal {
        batch_id: ExecBatchId,
        state: ExecBatchState,
    },
    TaskIndexOutOfRange {
        batch_id: ExecBatchId,
        task_index: u32,
        task_count: u32,
    },
    DuplicateTaskCompletion {
        batch_id: ExecBatchId,
        task_index: u32,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    IncompleteBatchFinalization {
        batch_id: ExecBatchId,
        completed: u32,
        expected: u32,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    PluginNotRegistered {
        plugin_id: PluginInstanceId,
    },
    WorkerStarvationDetected {
        blocked_workers: u32,
        total_workers: u32,
    },
}

impl ThreadPoolGuardError {
    pub fn message_zh(&self) -> String {
        match self {
            ThreadPoolGuardError::InvalidPolicyConfig { field, detail } => {
                format!("策略配置无效（字段 {}）：{}", field, detail)
            }
            ThreadPoolGuardError::UnauthorizedThreadRole { role } => {
                format!("当前线程角色 {:?} 无权发起 CLAP 线程池执行请求", role)
            }
            ThreadPoolGuardError::DisallowedPhase { phase } => {
                format!("当前回调阶段 {:?} 不允许调用线程池执行接口", phase)
            }
            ThreadPoolGuardError::ReentrantRequestForbidden { plugin_id, depth } => {
                format!(
                    "插件实例 {} 在深度 {} 处发生重入线程池调用，已拦截以防死锁",
                    plugin_id.0, depth
                )
            }
            ThreadPoolGuardError::ZeroTaskCount { plugin_id } => {
                format!("插件实例 {} 请求的并行任务数量不能为零", plugin_id.0)
            }
            ThreadPoolGuardError::TaskCountExceedsLimit {
                plugin_id,
                requested,
                limit,
            } => {
                format!(
                    "插件实例 {} 单次请求任务数 {} 超出上限 {}",
                    plugin_id.0, requested, limit
                )
            }
            ThreadPoolGuardError::BlockTaskBudgetExceeded {
                plugin_id,
                used,
                requested,
                budget,
            } => {
                format!(
                    "插件实例 {} 在当前音频块已消耗任务数 {}，再请求 {} 将超过块预算 {}",
                    plugin_id.0, used, requested, budget
                )
            }
            ThreadPoolGuardError::PoolNotAccepting { lifecycle } => {
                format!("线程池当前处于 {:?} 状态，无法接收新的执行请求", lifecycle)
            }
            ThreadPoolGuardError::LockOrderViolation {
                thread_label,
                held,
                requested,
            } => {
                format!(
                    "线程 {} 违反锁序规范：持有 {}（层级 {}）时禁止获取 {}（层级 {}）",
                    thread_label,
                    held.label_zh(),
                    held.hierarchy_rank(),
                    requested.label_zh(),
                    requested.hierarchy_rank()
                )
            }
            ThreadPoolGuardError::LockNotHeld {
                thread_label,
                domain,
            } => {
                format!(
                    "线程 {} 尝试释放未持有的 {}",
                    thread_label,
                    domain.label_zh()
                )
            }
            ThreadPoolGuardError::DeadlockCycleDetected { cycle_nodes } => {
                format!(
                    "检测到线程池等待图环路（潜在死锁）：{}",
                    cycle_nodes.join(" -> ")
                )
            }
            ThreadPoolGuardError::WaitForNonRealtimeForbidden { role, target } => {
                format!("实时线程角色 {:?} 禁止阻塞等待非实时目标 {}", role, target)
            }
            ThreadPoolGuardError::BatchNotFound { batch_id } => {
                format!("未找到线程池执行批次 {}", batch_id.0)
            }
            ThreadPoolGuardError::BatchAlreadyTerminal { batch_id, state } => {
                format!(
                    "执行批次 {} 已进入终态 {:?}，禁止继续推进",
                    batch_id.0, state
                )
            }
            ThreadPoolGuardError::TaskIndexOutOfRange {
                batch_id,
                task_index,
                task_count,
            } => {
                format!(
                    "执行批次 {} 的任务索引 {} 超出合法范围 0..{}",
                    batch_id.0, task_index, task_count
                )
            }
            ThreadPoolGuardError::DuplicateTaskCompletion {
                batch_id,
                task_index,
            } => {
                format!(
                    "执行批次 {} 的任务索引 {} 发生重复完成上报",
                    batch_id.0, task_index
                )
            }
            ThreadPoolGuardError::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                format!(
                    "检测到非单调时间戳：前次 {} 微秒，当前 {} 微秒",
                    previous_us, current_us
                )
            }
            ThreadPoolGuardError::IncompleteBatchFinalization {
                batch_id,
                completed,
                expected,
            } => {
                format!(
                    "执行批次 {} 尚有任务未完成（已完成 {} / 预期 {}），无法正常收口",
                    batch_id.0, completed, expected
                )
            }
            ThreadPoolGuardError::FingerprintMismatch { expected, actual } => {
                format!(
                    "策略指纹校验失败：预期 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            ThreadPoolGuardError::PluginNotRegistered { plugin_id } => {
                format!("插件实例 {} 尚未注册到线程池守护器", plugin_id.0)
            }
            ThreadPoolGuardError::WorkerStarvationDetected {
                blocked_workers,
                total_workers,
            } => {
                format!(
                    "检测到工作线程饥饿风险：阻塞工作线程 {} / 总工作线程 {}",
                    blocked_workers, total_workers
                )
            }
        }
    }
}

impl fmt::Display for ThreadPoolGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ThreadPoolGuardError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPoolGuardPolicy {
    pub profile_name: String,
    pub enable_parallel_exec: bool,
    pub max_workers: u32,
    pub max_tasks_per_request: u32,
    pub max_total_tasks_per_block: u32,
    pub min_frames_for_parallel: u32,
    pub allow_flush_callback: bool,
    pub allow_inline_fallback: bool,
    pub block_deadline_us: u64,
    pub worker_task_timeout_us: u64,
    pub timeout_cooldown_blocks: u32,
    pub max_consecutive_timeouts: u32,
    pub max_lock_depth_per_thread: u32,
    pub enforce_strict_lock_order: bool,
}

impl ThreadPoolGuardPolicy {
    pub fn validate(&self) -> Result<(), ThreadPoolGuardError> {
        if self.profile_name.trim().is_empty() {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "profile_name".to_string(),
                detail: "策略名称不能为空".to_string(),
            });
        }
        if self.max_workers == 0 || self.max_workers > 256 {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "max_workers".to_string(),
                detail: "最大工作线程数必须在 1..=256 之间".to_string(),
            });
        }
        if self.max_tasks_per_request == 0 || self.max_tasks_per_request > 4096 {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "max_tasks_per_request".to_string(),
                detail: "单次请求任务上限必须在 1..=4096 之间".to_string(),
            });
        }
        if self.max_total_tasks_per_block < self.max_tasks_per_request {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "max_total_tasks_per_block".to_string(),
                detail: "单音频块总任务预算不得小于单次请求任务上限".to_string(),
            });
        }
        if self.block_deadline_us == 0 {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "block_deadline_us".to_string(),
                detail: "音频块截止时限必须大于零".to_string(),
            });
        }
        if self.worker_task_timeout_us == 0 || self.worker_task_timeout_us > self.block_deadline_us
        {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "worker_task_timeout_us".to_string(),
                detail: "单任务超时时间必须大于零且不超过音频块截止时限".to_string(),
            });
        }
        if self.max_consecutive_timeouts == 0 {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "max_consecutive_timeouts".to_string(),
                detail: "连续超时阈值必须大于零".to_string(),
            });
        }
        if self.max_lock_depth_per_thread == 0 || self.max_lock_depth_per_thread > 16 {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "max_lock_depth_per_thread".to_string(),
                detail: "单线程最大锁嵌套深度必须在 1..=16 之间".to_string(),
            });
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf29ce484222325_u64;
        for b in self.profile_name.as_bytes() {
            h = fnv1a_byte(h, *b);
        }
        h = fnv1a_u8(h, u8::from(self.enable_parallel_exec));
        h = fnv1a_u32(h, self.max_workers);
        h = fnv1a_u32(h, self.max_tasks_per_request);
        h = fnv1a_u32(h, self.max_total_tasks_per_block);
        h = fnv1a_u32(h, self.min_frames_for_parallel);
        h = fnv1a_u8(h, u8::from(self.allow_flush_callback));
        h = fnv1a_u8(h, u8::from(self.allow_inline_fallback));
        h = fnv1a_u64(h, self.block_deadline_us);
        h = fnv1a_u64(h, self.worker_task_timeout_us);
        h = fnv1a_u32(h, self.timeout_cooldown_blocks);
        h = fnv1a_u32(h, self.max_consecutive_timeouts);
        h = fnv1a_u32(h, self.max_lock_depth_per_thread);
        h = fnv1a_u8(h, u8::from(self.enforce_strict_lock_order));
        h
    }
}

pub fn realtime_strict_policy() -> ThreadPoolGuardPolicy {
    ThreadPoolGuardPolicy {
        profile_name: "realtime_strict".to_string(),
        enable_parallel_exec: true,
        max_workers: 4,
        max_tasks_per_request: 32,
        max_total_tasks_per_block: 128,
        min_frames_for_parallel: 128,
        allow_flush_callback: false,
        allow_inline_fallback: true,
        block_deadline_us: 2500,
        worker_task_timeout_us: 1500,
        timeout_cooldown_blocks: 16,
        max_consecutive_timeouts: 2,
        max_lock_depth_per_thread: 4,
        enforce_strict_lock_order: true,
    }
}

pub fn balanced_studio_policy() -> ThreadPoolGuardPolicy {
    ThreadPoolGuardPolicy {
        profile_name: "balanced_studio".to_string(),
        enable_parallel_exec: true,
        max_workers: 8,
        max_tasks_per_request: 64,
        max_total_tasks_per_block: 256,
        min_frames_for_parallel: 64,
        allow_flush_callback: true,
        allow_inline_fallback: true,
        block_deadline_us: 5000,
        worker_task_timeout_us: 3500,
        timeout_cooldown_blocks: 8,
        max_consecutive_timeouts: 3,
        max_lock_depth_per_thread: 6,
        enforce_strict_lock_order: true,
    }
}

pub fn high_core_throughput_policy() -> ThreadPoolGuardPolicy {
    ThreadPoolGuardPolicy {
        profile_name: "high_core_throughput".to_string(),
        enable_parallel_exec: true,
        max_workers: 16,
        max_tasks_per_request: 256,
        max_total_tasks_per_block: 1024,
        min_frames_for_parallel: 32,
        allow_flush_callback: true,
        allow_inline_fallback: true,
        block_deadline_us: 10000,
        worker_task_timeout_us: 7500,
        timeout_cooldown_blocks: 4,
        max_consecutive_timeouts: 5,
        max_lock_depth_per_thread: 6,
        enforce_strict_lock_order: true,
    }
}

pub fn single_thread_safe_policy() -> ThreadPoolGuardPolicy {
    ThreadPoolGuardPolicy {
        profile_name: "single_thread_safe".to_string(),
        enable_parallel_exec: false,
        max_workers: 1,
        max_tasks_per_request: 16,
        max_total_tasks_per_block: 64,
        min_frames_for_parallel: 256,
        allow_flush_callback: false,
        allow_inline_fallback: true,
        block_deadline_us: 4000,
        worker_task_timeout_us: 2000,
        timeout_cooldown_blocks: 32,
        max_consecutive_timeouts: 1,
        max_lock_depth_per_thread: 3,
        enforce_strict_lock_order: true,
    }
}

pub fn verify_policy_fingerprint(
    policy: &ThreadPoolGuardPolicy,
    expected: u64,
) -> Result<(), ThreadPoolGuardError> {
    let actual = policy.fingerprint();
    if actual != expected {
        return Err(ThreadPoolGuardError::FingerprintMismatch { expected, actual });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPoolRequest {
    pub plugin_id: PluginInstanceId,
    pub block_seq: ProcessBlockSeq,
    pub caller_role: ThreadRole,
    pub phase: ExecCallPhase,
    pub num_tasks: u32,
    pub buffer_frames: u32,
    pub timestamp_us: u64,
    pub current_reentrancy_depth: u32,
    pub preferred_worker: Option<WorkerThreadId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolHealthSnapshot {
    pub lifecycle: PoolLifecycle,
    pub total_workers: u32,
    pub busy_workers: u32,
    pub blocked_workers: u32,
    pub queued_tasks: u32,
}

impl PoolHealthSnapshot {
    pub fn available_workers(&self) -> u32 {
        self.total_workers.saturating_sub(self.busy_workers)
    }

    pub fn is_saturated(&self) -> bool {
        self.available_workers() == 0 && self.total_workers > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerAssignment {
    pub task_index: u32,
    pub worker_id: WorkerThreadId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchDecision {
    ParallelDispatch {
        batch_id: ExecBatchId,
        assignments: Vec<WorkerAssignment>,
        deadline_us: u64,
    },
    InlineFallback {
        batch_id: ExecBatchId,
        reason: FallbackReason,
        num_tasks: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecBatchRecord {
    pub batch_id: ExecBatchId,
    pub plugin_id: PluginInstanceId,
    pub block_seq: ProcessBlockSeq,
    pub state: ExecBatchState,
    pub num_tasks: u32,
    pub dispatch_timestamp_us: u64,
    pub deadline_us: u64,
    pub completed_timestamp_us: Option<u64>,
    pub fallback_reason: Option<FallbackReason>,
    pub task_outcomes: BTreeMap<u32, TaskOutcome>,
    pub assignments: BTreeMap<u32, WorkerThreadId>,
}

impl ExecBatchRecord {
    pub fn completed_count(&self) -> u32 {
        u32::try_from(self.task_outcomes.len()).unwrap_or(u32::MAX)
    }

    pub fn elapsed_us(&self) -> Option<u64> {
        self.completed_timestamp_us
            .map(|end| end.saturating_sub(self.dispatch_timestamp_us))
    }

    pub fn has_failures(&self) -> bool {
        self.task_outcomes
            .values()
            .any(|outcome| !matches!(outcome, TaskOutcome::Succeeded))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PluginRuntimeState {
    name: String,
    active_reentrancy: u32,
    consecutive_timeouts: u32,
    cooldown_remaining_blocks: u32,
    total_requests: u64,
    total_parallel_dispatches: u64,
    total_inline_fallbacks: u64,
    total_timeouts: u64,
    last_block_seq: Option<ProcessBlockSeq>,
    tasks_used_in_block: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockTracker {
    held_by_thread: BTreeMap<String, Vec<LockDomain>>,
    wait_edges: BTreeMap<String, BTreeSet<String>>,
}

impl LockTracker {
    pub fn new() -> Self {
        Self {
            held_by_thread: BTreeMap::new(),
            wait_edges: BTreeMap::new(),
        }
    }

    pub fn acquire_lock(
        &mut self,
        thread_label: &str,
        domain: LockDomain,
        enforce_strict: bool,
        max_depth: u32,
    ) -> Result<(), ThreadPoolGuardError> {
        let held_list = self
            .held_by_thread
            .entry(thread_label.to_string())
            .or_default();
        if let Some(last) = held_list.last().copied()
            && enforce_strict
            && domain.hierarchy_rank() <= last.hierarchy_rank()
        {
            return Err(ThreadPoolGuardError::LockOrderViolation {
                thread_label: thread_label.to_string(),
                held: last,
                requested: domain,
            });
        }
        let next_depth = u32::try_from(held_list.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        if next_depth > max_depth {
            return Err(ThreadPoolGuardError::InvalidPolicyConfig {
                field: "max_lock_depth_per_thread".to_string(),
                detail: format!(
                    "线程 {} 锁嵌套深度 {} 超出上限 {}",
                    thread_label, next_depth, max_depth
                ),
            });
        }
        held_list.push(domain);
        Ok(())
    }

    pub fn release_lock(
        &mut self,
        thread_label: &str,
        domain: LockDomain,
    ) -> Result<(), ThreadPoolGuardError> {
        let Some(held_list) = self.held_by_thread.get_mut(thread_label) else {
            return Err(ThreadPoolGuardError::LockNotHeld {
                thread_label: thread_label.to_string(),
                domain,
            });
        };
        let Some(pos) = held_list.iter().rposition(|item| *item == domain) else {
            return Err(ThreadPoolGuardError::LockNotHeld {
                thread_label: thread_label.to_string(),
                domain,
            });
        };
        held_list.remove(pos);
        if held_list.is_empty() {
            self.held_by_thread.remove(thread_label);
        }
        Ok(())
    }

    pub fn add_wait_edge(&mut self, waiter: &str, owner: &str) -> Result<(), ThreadPoolGuardError> {
        if waiter == owner {
            return Err(ThreadPoolGuardError::DeadlockCycleDetected {
                cycle_nodes: vec![waiter.to_string(), owner.to_string()],
            });
        }
        self.wait_edges
            .entry(waiter.to_string())
            .or_default()
            .insert(owner.to_string());
        if let Some(cycle) = self.find_cycle_from(waiter) {
            self.remove_wait_edge(waiter, owner);
            return Err(ThreadPoolGuardError::DeadlockCycleDetected { cycle_nodes: cycle });
        }
        Ok(())
    }

    pub fn remove_wait_edge(&mut self, waiter: &str, owner: &str) {
        if let Some(targets) = self.wait_edges.get_mut(waiter) {
            targets.remove(owner);
            if targets.is_empty() {
                self.wait_edges.remove(waiter);
            }
        }
    }

    pub fn held_locks(&self, thread_label: &str) -> Vec<LockDomain> {
        self.held_by_thread
            .get(thread_label)
            .cloned()
            .unwrap_or_default()
    }

    pub fn clear_thread(&mut self, thread_label: &str) {
        self.held_by_thread.remove(thread_label);
        self.wait_edges.remove(thread_label);
        let keys: Vec<String> = self.wait_edges.keys().cloned().collect();
        for key in keys {
            if let Some(targets) = self.wait_edges.get_mut(&key) {
                targets.remove(thread_label);
                if targets.is_empty() {
                    self.wait_edges.remove(&key);
                }
            }
        }
    }

    fn find_cycle_from(&self, start: &str) -> Option<Vec<String>> {
        let mut stack = Vec::new();
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        self.dfs_cycle(start, &mut stack, &mut visiting, &mut visited)
    }

    fn dfs_cycle(
        &self,
        node: &str,
        stack: &mut Vec<String>,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
    ) -> Option<Vec<String>> {
        if visiting.contains(node) {
            let mut cycle = Vec::new();
            if let Some(pos) = stack.iter().position(|n| n == node) {
                cycle.extend_from_slice(&stack[pos..]);
            }
            cycle.push(node.to_string());
            return Some(cycle);
        }
        if visited.contains(node) {
            return None;
        }
        visiting.insert(node.to_string());
        stack.push(node.to_string());
        if let Some(neighbors) = self.wait_edges.get(node) {
            for next in neighbors {
                if let Some(found) = self.dfs_cycle(next, stack, visiting, visited) {
                    return Some(found);
                }
            }
        }
        stack.pop();
        visiting.remove(node);
        visited.insert(node.to_string());
        None
    }
}

impl Default for LockTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolExecAuditReport {
    pub profile_name: String,
    pub policy_fingerprint: u64,
    pub lifecycle: PoolLifecycle,
    pub registered_plugins: u64,
    pub total_requests: u64,
    pub parallel_dispatches: u64,
    pub inline_fallbacks: u64,
    pub rejected_requests: u64,
    pub completed_batches: u64,
    pub timed_out_batches: u64,
    pub cancelled_batches: u64,
    pub deadlock_cycles_blocked: u64,
    pub lock_order_violations: u64,
    pub max_batch_elapsed_us: u64,
    pub fallback_breakdown: BTreeMap<FallbackReason, u64>,
    pub audit_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPoolExecGuard {
    policy: ThreadPoolGuardPolicy,
    lifecycle: PoolLifecycle,
    next_batch_id: u64,
    next_rr_worker: u32,
    last_timestamp_us: u64,
    plugins: BTreeMap<PluginInstanceId, PluginRuntimeState>,
    batches: BTreeMap<ExecBatchId, ExecBatchRecord>,
    lock_tracker: LockTracker,
    rejected_requests: u64,
    deadlock_cycles_blocked: u64,
    lock_order_violations: u64,
    max_batch_elapsed_us: u64,
    fallback_breakdown: BTreeMap<FallbackReason, u64>,
}

impl ThreadPoolExecGuard {
    pub fn new(policy: ThreadPoolGuardPolicy) -> Result<Self, ThreadPoolGuardError> {
        policy.validate()?;
        Ok(Self {
            policy,
            lifecycle: PoolLifecycle::Active,
            next_batch_id: 1,
            next_rr_worker: 0,
            last_timestamp_us: 0,
            plugins: BTreeMap::new(),
            batches: BTreeMap::new(),
            lock_tracker: LockTracker::new(),
            rejected_requests: 0,
            deadlock_cycles_blocked: 0,
            lock_order_violations: 0,
            max_batch_elapsed_us: 0,
            fallback_breakdown: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &ThreadPoolGuardPolicy {
        &self.policy
    }

    pub fn lifecycle(&self) -> PoolLifecycle {
        self.lifecycle
    }

    pub fn set_lifecycle(&mut self, lifecycle: PoolLifecycle) {
        self.lifecycle = lifecycle;
    }

    pub fn register_plugin(&mut self, plugin_id: PluginInstanceId, name: &str) {
        self.plugins.insert(
            plugin_id,
            PluginRuntimeState {
                name: name.to_string(),
                active_reentrancy: 0,
                consecutive_timeouts: 0,
                cooldown_remaining_blocks: 0,
                total_requests: 0,
                total_parallel_dispatches: 0,
                total_inline_fallbacks: 0,
                total_timeouts: 0,
                last_block_seq: None,
                tasks_used_in_block: 0,
            },
        );
    }

    pub fn plugin_name(&self, plugin_id: PluginInstanceId) -> Option<&str> {
        self.plugins.get(&plugin_id).map(|p| p.name.as_str())
    }

    pub fn unregister_plugin(&mut self, plugin_id: PluginInstanceId) -> bool {
        self.plugins.remove(&plugin_id).is_some()
    }

    pub fn advance_block(&mut self, block_seq: ProcessBlockSeq) {
        for state in self.plugins.values_mut() {
            if state.last_block_seq != Some(block_seq) {
                state.last_block_seq = Some(block_seq);
                state.tasks_used_in_block = 0;
                state.cooldown_remaining_blocks = state.cooldown_remaining_blocks.saturating_sub(1);
            }
        }
    }

    pub fn guard_wait_for_non_realtime(
        &mut self,
        role: ThreadRole,
        target: &str,
    ) -> Result<(), ThreadPoolGuardError> {
        if matches!(role, ThreadRole::AudioMain | ThreadRole::AudioWorker) {
            self.deadlock_cycles_blocked = self.deadlock_cycles_blocked.saturating_add(1);
            return Err(ThreadPoolGuardError::WaitForNonRealtimeForbidden {
                role,
                target: target.to_string(),
            });
        }
        Ok(())
    }

    pub fn acquire_lock(
        &mut self,
        thread_label: &str,
        domain: LockDomain,
    ) -> Result<(), ThreadPoolGuardError> {
        let result = self.lock_tracker.acquire_lock(
            thread_label,
            domain,
            self.policy.enforce_strict_lock_order,
            self.policy.max_lock_depth_per_thread,
        );
        if let Err(ThreadPoolGuardError::LockOrderViolation { .. }) = &result {
            self.lock_order_violations = self.lock_order_violations.saturating_add(1);
        }
        result
    }

    pub fn release_lock(
        &mut self,
        thread_label: &str,
        domain: LockDomain,
    ) -> Result<(), ThreadPoolGuardError> {
        self.lock_tracker.release_lock(thread_label, domain)
    }

    pub fn register_wait_edge(
        &mut self,
        waiter: &str,
        owner: &str,
    ) -> Result<(), ThreadPoolGuardError> {
        let result = self.lock_tracker.add_wait_edge(waiter, owner);
        if let Err(ThreadPoolGuardError::DeadlockCycleDetected { .. }) = &result {
            self.deadlock_cycles_blocked = self.deadlock_cycles_blocked.saturating_add(1);
        }
        result
    }

    pub fn clear_wait_edge(&mut self, waiter: &str, owner: &str) {
        self.lock_tracker.remove_wait_edge(waiter, owner);
    }

    pub fn evaluate_and_dispatch(
        &mut self,
        request: &ThreadPoolRequest,
        health: &PoolHealthSnapshot,
    ) -> Result<DispatchDecision, ThreadPoolGuardError> {
        if request.timestamp_us < self.last_timestamp_us {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::NonMonotonicTimestamp {
                previous_us: self.last_timestamp_us,
                current_us: request.timestamp_us,
            });
        }
        if !self.plugins.contains_key(&request.plugin_id) {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::PluginNotRegistered {
                plugin_id: request.plugin_id,
            });
        }
        if !matches!(request.caller_role, ThreadRole::AudioMain) {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::UnauthorizedThreadRole {
                role: request.caller_role,
            });
        }
        let phase_allowed = match request.phase {
            ExecCallPhase::ProcessCallback => true,
            ExecCallPhase::FlushCallback => self.policy.allow_flush_callback,
            _ => false,
        };
        if !phase_allowed {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::DisallowedPhase {
                phase: request.phase,
            });
        }
        if request.current_reentrancy_depth > 0 {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            self.deadlock_cycles_blocked = self.deadlock_cycles_blocked.saturating_add(1);
            return Err(ThreadPoolGuardError::ReentrantRequestForbidden {
                plugin_id: request.plugin_id,
                depth: request.current_reentrancy_depth,
            });
        }
        if request.num_tasks == 0 {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::ZeroTaskCount {
                plugin_id: request.plugin_id,
            });
        }
        if request.num_tasks > self.policy.max_tasks_per_request {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::TaskCountExceedsLimit {
                plugin_id: request.plugin_id,
                requested: request.num_tasks,
                limit: self.policy.max_tasks_per_request,
            });
        }
        if matches!(
            self.lifecycle,
            PoolLifecycle::Uninitialized | PoolLifecycle::Stopped
        ) {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            return Err(ThreadPoolGuardError::PoolNotAccepting {
                lifecycle: self.lifecycle,
            });
        }
        if health.total_workers > 0 && health.blocked_workers >= health.total_workers {
            self.deadlock_cycles_blocked = self.deadlock_cycles_blocked.saturating_add(1);
            return Err(ThreadPoolGuardError::WorkerStarvationDetected {
                blocked_workers: health.blocked_workers,
                total_workers: health.total_workers,
            });
        }

        let (plugin_reentrancy, cooldown_active, tasks_used_in_block) = {
            let state = match self.plugins.get_mut(&request.plugin_id) {
                Some(entry) => entry,
                None => {
                    return Err(ThreadPoolGuardError::PluginNotRegistered {
                        plugin_id: request.plugin_id,
                    });
                }
            };
            if state.last_block_seq != Some(request.block_seq) {
                state.last_block_seq = Some(request.block_seq);
                state.tasks_used_in_block = 0;
                state.cooldown_remaining_blocks = state.cooldown_remaining_blocks.saturating_sub(1);
            }
            (
                state.active_reentrancy,
                state.cooldown_remaining_blocks > 0,
                state.tasks_used_in_block,
            )
        };

        if plugin_reentrancy > 0 {
            self.rejected_requests = self.rejected_requests.saturating_add(1);
            self.deadlock_cycles_blocked = self.deadlock_cycles_blocked.saturating_add(1);
            return Err(ThreadPoolGuardError::ReentrantRequestForbidden {
                plugin_id: request.plugin_id,
                depth: plugin_reentrancy,
            });
        }

        let fallback_reason = if !self.policy.enable_parallel_exec {
            Some(FallbackReason::PoolDisabledByPolicy)
        } else if self.policy.max_workers <= 1 || health.total_workers <= 1 {
            Some(FallbackReason::SingleWorkerConfigured)
        } else if matches!(self.lifecycle, PoolLifecycle::Draining)
            || matches!(
                health.lifecycle,
                PoolLifecycle::Draining | PoolLifecycle::Stopped
            )
        {
            Some(FallbackReason::PoolShuttingDown)
        } else if cooldown_active {
            Some(FallbackReason::PluginCooldownActive)
        } else if tasks_used_in_block.saturating_add(request.num_tasks)
            > self.policy.max_total_tasks_per_block
        {
            if !self.policy.allow_inline_fallback {
                self.rejected_requests = self.rejected_requests.saturating_add(1);
                return Err(ThreadPoolGuardError::BlockTaskBudgetExceeded {
                    plugin_id: request.plugin_id,
                    used: tasks_used_in_block,
                    requested: request.num_tasks,
                    budget: self.policy.max_total_tasks_per_block,
                });
            }
            Some(FallbackReason::BudgetExhaustedForBlock)
        } else if request.buffer_frames < self.policy.min_frames_for_parallel {
            Some(FallbackReason::BufferTooSmallForParallel)
        } else if health.is_saturated() || matches!(health.lifecycle, PoolLifecycle::Degraded) {
            Some(FallbackReason::PoolSaturated)
        } else {
            None
        };

        self.last_timestamp_us = request.timestamp_us;
        let batch_id = ExecBatchId(self.next_batch_id);
        self.next_batch_id = self.next_batch_id.saturating_add(1);

        if let Some(reason) = fallback_reason {
            if !self.policy.allow_inline_fallback {
                self.rejected_requests = self.rejected_requests.saturating_add(1);
                return Err(ThreadPoolGuardError::PoolNotAccepting {
                    lifecycle: self.lifecycle,
                });
            }
            let record = ExecBatchRecord {
                batch_id,
                plugin_id: request.plugin_id,
                block_seq: request.block_seq,
                state: ExecBatchState::CompletedInline,
                num_tasks: request.num_tasks,
                dispatch_timestamp_us: request.timestamp_us,
                deadline_us: request
                    .timestamp_us
                    .saturating_add(self.policy.block_deadline_us),
                completed_timestamp_us: Some(request.timestamp_us),
                fallback_reason: Some(reason),
                task_outcomes: BTreeMap::new(),
                assignments: BTreeMap::new(),
            };
            self.batches.insert(batch_id, record);
            *self.fallback_breakdown.entry(reason).or_insert(0) += 1;
            if let Some(state) = self.plugins.get_mut(&request.plugin_id) {
                state.total_requests = state.total_requests.saturating_add(1);
                state.total_inline_fallbacks = state.total_inline_fallbacks.saturating_add(1);
            }
            return Ok(DispatchDecision::InlineFallback {
                batch_id,
                reason,
                num_tasks: request.num_tasks,
            });
        }

        let worker_pool_size = health.total_workers.min(self.policy.max_workers).max(1);
        let mut assignments = Vec::with_capacity(request.num_tasks as usize);
        let mut assignment_map = BTreeMap::new();
        let start_worker = request
            .preferred_worker
            .map(|w| w.0 % worker_pool_size)
            .unwrap_or(self.next_rr_worker % worker_pool_size);

        for task_index in 0..request.num_tasks {
            let worker_idx = (start_worker.saturating_add(task_index)) % worker_pool_size;
            let worker_id = WorkerThreadId(worker_idx);
            assignments.push(WorkerAssignment {
                task_index,
                worker_id,
            });
            assignment_map.insert(task_index, worker_id);
        }
        self.next_rr_worker = (start_worker.saturating_add(request.num_tasks)) % worker_pool_size;

        let deadline_us = request
            .timestamp_us
            .saturating_add(self.policy.block_deadline_us);

        let record = ExecBatchRecord {
            batch_id,
            plugin_id: request.plugin_id,
            block_seq: request.block_seq,
            state: ExecBatchState::Dispatched,
            num_tasks: request.num_tasks,
            dispatch_timestamp_us: request.timestamp_us,
            deadline_us,
            completed_timestamp_us: None,
            fallback_reason: None,
            task_outcomes: BTreeMap::new(),
            assignments: assignment_map,
        };
        self.batches.insert(batch_id, record);
        if let Some(state) = self.plugins.get_mut(&request.plugin_id) {
            state.total_requests = state.total_requests.saturating_add(1);
            state.total_parallel_dispatches = state.total_parallel_dispatches.saturating_add(1);
            state.tasks_used_in_block = state.tasks_used_in_block.saturating_add(request.num_tasks);
            state.active_reentrancy = state.active_reentrancy.saturating_add(1);
        }

        Ok(DispatchDecision::ParallelDispatch {
            batch_id,
            assignments,
            deadline_us,
        })
    }

    pub fn record_task_completion(
        &mut self,
        batch_id: ExecBatchId,
        task_index: u32,
        outcome: TaskOutcome,
        timestamp_us: u64,
    ) -> Result<ExecBatchState, ThreadPoolGuardError> {
        if timestamp_us < self.last_timestamp_us {
            return Err(ThreadPoolGuardError::NonMonotonicTimestamp {
                previous_us: self.last_timestamp_us,
                current_us: timestamp_us,
            });
        }
        let (plugin_id, finished, timed_out_now, elapsed_us) = {
            let Some(record) = self.batches.get_mut(&batch_id) else {
                return Err(ThreadPoolGuardError::BatchNotFound { batch_id });
            };
            if record.state.is_terminal() {
                return Err(ThreadPoolGuardError::BatchAlreadyTerminal {
                    batch_id,
                    state: record.state,
                });
            }
            if task_index >= record.num_tasks {
                return Err(ThreadPoolGuardError::TaskIndexOutOfRange {
                    batch_id,
                    task_index,
                    task_count: record.num_tasks,
                });
            }
            if record.task_outcomes.contains_key(&task_index) {
                return Err(ThreadPoolGuardError::DuplicateTaskCompletion {
                    batch_id,
                    task_index,
                });
            }
            record.task_outcomes.insert(task_index, outcome);
            record.state = ExecBatchState::Running;
            let timed_out_now =
                timestamp_us > record.deadline_us || matches!(outcome, TaskOutcome::TimedOut);
            let all_done = record.completed_count() == record.num_tasks;
            let elapsed = timestamp_us.saturating_sub(record.dispatch_timestamp_us);
            if all_done {
                record.completed_timestamp_us = Some(timestamp_us);
                record.state = if timed_out_now {
                    ExecBatchState::TimedOut
                } else {
                    ExecBatchState::Completed
                };
            }
            (record.plugin_id, all_done, timed_out_now, elapsed)
        };

        self.last_timestamp_us = timestamp_us;
        if finished {
            if elapsed_us > self.max_batch_elapsed_us {
                self.max_batch_elapsed_us = elapsed_us;
            }
            if let Some(state) = self.plugins.get_mut(&plugin_id) {
                state.active_reentrancy = state.active_reentrancy.saturating_sub(1);
                if timed_out_now {
                    state.total_timeouts = state.total_timeouts.saturating_add(1);
                    state.consecutive_timeouts = state.consecutive_timeouts.saturating_add(1);
                    if state.consecutive_timeouts >= self.policy.max_consecutive_timeouts {
                        state.cooldown_remaining_blocks = self.policy.timeout_cooldown_blocks;
                        state.consecutive_timeouts = 0;
                    }
                } else {
                    state.consecutive_timeouts = 0;
                }
            }
        }

        match self.batches.get(&batch_id) {
            Some(record) => Ok(record.state),
            None => Err(ThreadPoolGuardError::BatchNotFound { batch_id }),
        }
    }

    pub fn sweep_timeouts(
        &mut self,
        now_us: u64,
    ) -> Result<Vec<ExecBatchId>, ThreadPoolGuardError> {
        if now_us < self.last_timestamp_us {
            return Err(ThreadPoolGuardError::NonMonotonicTimestamp {
                previous_us: self.last_timestamp_us,
                current_us: now_us,
            });
        }
        self.last_timestamp_us = now_us;
        let mut timed_out_ids = Vec::new();
        let mut plugins_to_penalize = Vec::new();

        for record in self.batches.values_mut() {
            if !record.state.is_terminal() && now_us > record.deadline_us {
                record.state = ExecBatchState::TimedOut;
                record.completed_timestamp_us = Some(now_us);
                let elapsed = now_us.saturating_sub(record.dispatch_timestamp_us);
                if elapsed > self.max_batch_elapsed_us {
                    self.max_batch_elapsed_us = elapsed;
                }
                timed_out_ids.push(record.batch_id);
                plugins_to_penalize.push(record.plugin_id);
            }
        }

        for plugin_id in plugins_to_penalize {
            if let Some(state) = self.plugins.get_mut(&plugin_id) {
                state.active_reentrancy = state.active_reentrancy.saturating_sub(1);
                state.total_timeouts = state.total_timeouts.saturating_add(1);
                state.consecutive_timeouts = state.consecutive_timeouts.saturating_add(1);
                if state.consecutive_timeouts >= self.policy.max_consecutive_timeouts {
                    state.cooldown_remaining_blocks = self.policy.timeout_cooldown_blocks;
                    state.consecutive_timeouts = 0;
                }
            }
        }
        Ok(timed_out_ids)
    }

    pub fn cancel_batch(
        &mut self,
        batch_id: ExecBatchId,
        timestamp_us: u64,
    ) -> Result<(), ThreadPoolGuardError> {
        if timestamp_us < self.last_timestamp_us {
            return Err(ThreadPoolGuardError::NonMonotonicTimestamp {
                previous_us: self.last_timestamp_us,
                current_us: timestamp_us,
            });
        }
        let plugin_id = {
            let Some(record) = self.batches.get_mut(&batch_id) else {
                return Err(ThreadPoolGuardError::BatchNotFound { batch_id });
            };
            if record.state.is_terminal() {
                return Err(ThreadPoolGuardError::BatchAlreadyTerminal {
                    batch_id,
                    state: record.state,
                });
            }
            record.state = ExecBatchState::Cancelled;
            record.completed_timestamp_us = Some(timestamp_us);
            record.plugin_id
        };
        self.last_timestamp_us = timestamp_us;
        if let Some(state) = self.plugins.get_mut(&plugin_id) {
            state.active_reentrancy = state.active_reentrancy.saturating_sub(1);
        }
        Ok(())
    }

    pub fn finalize_batch(
        &self,
        batch_id: ExecBatchId,
    ) -> Result<&ExecBatchRecord, ThreadPoolGuardError> {
        let Some(record) = self.batches.get(&batch_id) else {
            return Err(ThreadPoolGuardError::BatchNotFound { batch_id });
        };
        if !record.state.is_terminal() {
            return Err(ThreadPoolGuardError::IncompleteBatchFinalization {
                batch_id,
                completed: record.completed_count(),
                expected: record.num_tasks,
            });
        }
        Ok(record)
    }

    pub fn batch_record(&self, batch_id: ExecBatchId) -> Option<&ExecBatchRecord> {
        self.batches.get(&batch_id)
    }

    pub fn is_plugin_in_cooldown(&self, plugin_id: PluginInstanceId) -> bool {
        self.plugins
            .get(&plugin_id)
            .is_some_and(|s| s.cooldown_remaining_blocks > 0)
    }

    pub fn build_audit_report(&self) -> PoolExecAuditReport {
        let mut total_requests = 0_u64;
        let mut parallel_dispatches = 0_u64;
        let mut inline_fallbacks = 0_u64;
        for state in self.plugins.values() {
            total_requests = total_requests.saturating_add(state.total_requests);
            parallel_dispatches =
                parallel_dispatches.saturating_add(state.total_parallel_dispatches);
            inline_fallbacks = inline_fallbacks.saturating_add(state.total_inline_fallbacks);
        }

        let mut completed_batches = 0_u64;
        let mut timed_out_batches = 0_u64;
        let mut cancelled_batches = 0_u64;
        for record in self.batches.values() {
            match record.state {
                ExecBatchState::Completed | ExecBatchState::CompletedInline => {
                    completed_batches = completed_batches.saturating_add(1);
                }
                ExecBatchState::TimedOut => {
                    timed_out_batches = timed_out_batches.saturating_add(1);
                }
                ExecBatchState::Cancelled => {
                    cancelled_batches = cancelled_batches.saturating_add(1);
                }
                _ => {}
            }
        }

        let policy_fp = self.policy.fingerprint();
        let mut audit_fp = 0xcbf29ce484222325_u64;
        audit_fp = fnv1a_u64(audit_fp, policy_fp);
        audit_fp = fnv1a_u64(audit_fp, total_requests);
        audit_fp = fnv1a_u64(audit_fp, parallel_dispatches);
        audit_fp = fnv1a_u64(audit_fp, inline_fallbacks);
        audit_fp = fnv1a_u64(audit_fp, self.rejected_requests);
        audit_fp = fnv1a_u64(audit_fp, completed_batches);
        audit_fp = fnv1a_u64(audit_fp, timed_out_batches);
        audit_fp = fnv1a_u64(audit_fp, cancelled_batches);
        audit_fp = fnv1a_u64(audit_fp, self.deadlock_cycles_blocked);
        audit_fp = fnv1a_u64(audit_fp, self.lock_order_violations);
        audit_fp = fnv1a_u64(audit_fp, self.max_batch_elapsed_us);
        for (reason, count) in &self.fallback_breakdown {
            audit_fp = fnv1a_u8(audit_fp, fallback_code(*reason));
            audit_fp = fnv1a_u64(audit_fp, *count);
        }

        PoolExecAuditReport {
            profile_name: self.policy.profile_name.clone(),
            policy_fingerprint: policy_fp,
            lifecycle: self.lifecycle,
            registered_plugins: u64::try_from(self.plugins.len()).unwrap_or(u64::MAX),
            total_requests,
            parallel_dispatches,
            inline_fallbacks,
            rejected_requests: self.rejected_requests,
            completed_batches,
            timed_out_batches,
            cancelled_batches,
            deadlock_cycles_blocked: self.deadlock_cycles_blocked,
            lock_order_violations: self.lock_order_violations,
            max_batch_elapsed_us: self.max_batch_elapsed_us,
            fallback_breakdown: self.fallback_breakdown.clone(),
            audit_fingerprint: audit_fp,
        }
    }
}

fn fallback_code(reason: FallbackReason) -> u8 {
    match reason {
        FallbackReason::PoolDisabledByPolicy => 1,
        FallbackReason::SingleWorkerConfigured => 2,
        FallbackReason::BufferTooSmallForParallel => 3,
        FallbackReason::PoolSaturated => 4,
        FallbackReason::PoolShuttingDown => 5,
        FallbackReason::PluginCooldownActive => 6,
        FallbackReason::DeadlockRiskMitigated => 7,
        FallbackReason::BudgetExhaustedForBlock => 8,
    }
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
}

fn fnv1a_u8(hash: u64, value: u8) -> u64 {
    fnv1a_byte(hash, value)
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    let mut h = hash;
    for b in value.to_le_bytes() {
        h = fnv1a_byte(h, b);
    }
    h
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for b in value.to_le_bytes() {
        h = fnv1a_byte(h, b);
    }
    h
}

#[cfg(test)]
mod tests;
