use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkerId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CycleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskRange {
    pub start: u32,
    pub end: u32,
}

impl TaskRange {
    pub fn len(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    pub fn contains(&self, task_index: u32) -> bool {
        task_index >= self.start && task_index < self.end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    VoiceBatch,
    ChannelBatch,
    SpectralBand,
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadRole {
    AudioThread,
    PoolWorker(WorkerId),
    MainThread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffinityPolicy {
    AudioPreferred,
    DedicatedWorkerPool,
    AnyWorker,
    Pinned(WorkerId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    Parallel,
    SingleThreadFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    BudgetExceeded,
    PoolDisabled,
    SingleTask,
    SingleWorker,
    QuotaExhausted,
    AffinityUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierState {
    Idle,
    Armed,
    Waiting,
    Released,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolSpecError {
    ZeroTasks,
    ZeroWorkers,
    ZeroBatchSize,
    InvalidBatchBounds {
        min_batch_size: u32,
        max_batch_size: u32,
    },
    ZeroBudget,
    FallbackMarginExceedsBudget {
        margin_ns: u64,
        budget_ns: u64,
    },
    TooManyTasks {
        requested: u32,
        limit: u32,
    },
    InvalidThreadCaller {
        role: ThreadRole,
    },
    ReentryDetected {
        plugin_id: PluginId,
        cycle_id: CycleId,
    },
    NestedRequestDetected {
        plugin_id: PluginId,
        worker_id: WorkerId,
    },
    PluginNotRegistered {
        plugin_id: PluginId,
    },
    DuplicatePlugin {
        plugin_id: PluginId,
    },
    InvalidAffinityWorker {
        worker_id: WorkerId,
    },
    TaskIndexOutOfRange {
        task_index: u32,
        num_tasks: u32,
    },
    TaskAlreadyCompleted {
        task_index: u32,
    },
    DuplicateBarrierParticipant {
        worker_id: WorkerId,
    },
    UnexpectedBarrierParticipant {
        worker_id: WorkerId,
    },
    BarrierNotArmed,
    BarrierIncomplete {
        arrived: usize,
        expected: usize,
    },
    BarrierAlreadyReleased,
    CycleMismatch {
        expected: CycleId,
        actual: CycleId,
    },
    InvalidQuotaWeight,
    InvalidQuotaWorkerBounds {
        min_guaranteed_workers: usize,
        max_workers: usize,
    },
    NoActivePlan {
        plugin_id: PluginId,
    },
    InvalidConcurrentPluginLimit,
    DuplicateCycle {
        current: CycleId,
        requested: CycleId,
    },
}

impl fmt::Display for PoolSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroTasks => write!(f, "并行任务数量必须大于零"),
            Self::ZeroWorkers => write!(f, "宿主线程池工作线程集合不能为空"),
            Self::ZeroBatchSize => write!(f, "任务批次大小必须大于零"),
            Self::InvalidBatchBounds {
                min_batch_size,
                max_batch_size,
            } => write!(
                f,
                "任务批次上下界非法：最小批次 {} 大于最大批次 {}",
                min_batch_size, max_batch_size
            ),
            Self::ZeroBudget => write!(f, "音频周期时间预算必须大于零"),
            Self::FallbackMarginExceedsBudget {
                margin_ns,
                budget_ns,
            } => write!(
                f,
                "降级保护余量 {} 纳秒超出周期预算 {} 纳秒",
                margin_ns, budget_ns
            ),
            Self::TooManyTasks { requested, limit } => {
                write!(f, "请求任务数 {} 超过单次上限 {}", requested, limit)
            }
            Self::InvalidThreadCaller { role } => write!(
                f,
                "非法调用线程角色：{:?}，仅允许音频线程发起 request_exec",
                role
            ),
            Self::ReentryDetected {
                plugin_id,
                cycle_id,
            } => write!(
                f,
                "检测到插件 {} 在周期 {} 上重入调用 request_exec",
                plugin_id.0, cycle_id.0
            ),
            Self::NestedRequestDetected {
                plugin_id,
                worker_id,
            } => write!(
                f,
                "禁止工作线程 {} 代表插件 {} 发起嵌套 request_exec",
                worker_id.0, plugin_id.0
            ),
            Self::PluginNotRegistered { plugin_id } => {
                write!(f, "插件 {} 尚未在线程池调度器中注册", plugin_id.0)
            }
            Self::DuplicatePlugin { plugin_id } => {
                write!(f, "插件 {} 已经注册，不允许重复登记", plugin_id.0)
            }
            Self::InvalidAffinityWorker { worker_id } => write!(
                f,
                "亲和性策略指定的工作线程 {} 不属于当前宿主线程池",
                worker_id.0
            ),
            Self::TaskIndexOutOfRange {
                task_index,
                num_tasks,
            } => write!(f, "任务索引 {} 超出当前批次总数 {}", task_index, num_tasks),
            Self::TaskAlreadyCompleted { task_index } => {
                write!(f, "任务索引 {} 已标记完成，不允许重复提交", task_index)
            }
            Self::DuplicateBarrierParticipant { worker_id } => {
                write!(f, "工作线程 {} 已到达同步屏障，禁止重复到达", worker_id.0)
            }
            Self::UnexpectedBarrierParticipant { worker_id } => {
                write!(f, "非预期工作线程 {} 尝试进入同步屏障", worker_id.0)
            }
            Self::BarrierNotArmed => write!(f, "同步屏障尚未就绪，无法执行到达或释放操作"),
            Self::BarrierIncomplete { arrived, expected } => {
                write!(f, "同步屏障尚未收齐：已到达 {}，预期 {}", arrived, expected)
            }
            Self::BarrierAlreadyReleased => write!(f, "同步屏障已释放，不能再次操作"),
            Self::CycleMismatch { expected, actual } => write!(
                f,
                "音频周期不匹配：预期周期 {}，实际周期 {}",
                expected.0, actual.0
            ),
            Self::InvalidQuotaWeight => write!(f, "插件并发配额权重必须大于零"),
            Self::InvalidQuotaWorkerBounds {
                min_guaranteed_workers,
                max_workers,
            } => write!(
                f,
                "插件线程配额边界非法：保底 {} 大于上限 {}",
                min_guaranteed_workers, max_workers
            ),
            Self::NoActivePlan { plugin_id } => {
                write!(f, "插件 {} 当前没有活跃的并行执行计划", plugin_id.0)
            }
            Self::InvalidConcurrentPluginLimit => write!(f, "最大并发插件数量必须大于零"),
            Self::DuplicateCycle { current, requested } => write!(
                f,
                "音频周期必须严格递增：当前 {}，请求 {}",
                current.0, requested.0
            ),
        }
    }
}

impl std::error::Error for PoolSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPoolConfig {
    pub worker_ids: BTreeSet<WorkerId>,
    pub max_tasks_per_request: u32,
    pub min_batch_size: u32,
    pub max_batch_size: u32,
    pub cycle_budget_ns: u64,
    pub fallback_margin_ns: u64,
    pub allow_audio_thread_assist: bool,
    pub max_concurrent_plugins: usize,
    pub enabled: bool,
}

impl ThreadPoolConfig {
    pub fn validate(&self) -> Result<(), PoolSpecError> {
        if self.worker_ids.is_empty() {
            return Err(PoolSpecError::ZeroWorkers);
        }
        if self.max_tasks_per_request == 0 {
            return Err(PoolSpecError::ZeroTasks);
        }
        if self.min_batch_size == 0 || self.max_batch_size == 0 {
            return Err(PoolSpecError::ZeroBatchSize);
        }
        if self.min_batch_size > self.max_batch_size {
            return Err(PoolSpecError::InvalidBatchBounds {
                min_batch_size: self.min_batch_size,
                max_batch_size: self.max_batch_size,
            });
        }
        if self.cycle_budget_ns == 0 {
            return Err(PoolSpecError::ZeroBudget);
        }
        if self.fallback_margin_ns >= self.cycle_budget_ns {
            return Err(PoolSpecError::FallbackMarginExceedsBudget {
                margin_ns: self.fallback_margin_ns,
                budget_ns: self.cycle_budget_ns,
            });
        }
        if self.max_concurrent_plugins == 0 {
            return Err(PoolSpecError::InvalidConcurrentPluginLimit);
        }
        Ok(())
    }

    pub fn effective_budget_ns(&self) -> u64 {
        self.cycle_budget_ns.saturating_sub(self.fallback_margin_ns)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginQuota {
    pub weight: u32,
    pub min_guaranteed_workers: usize,
    pub max_workers: usize,
    pub affinity: AffinityPolicy,
    pub priority: u8,
}

impl PluginQuota {
    pub fn validate(&self, worker_ids: &BTreeSet<WorkerId>) -> Result<(), PoolSpecError> {
        if self.weight == 0 {
            return Err(PoolSpecError::InvalidQuotaWeight);
        }
        if self.max_workers == 0 || self.min_guaranteed_workers > self.max_workers {
            return Err(PoolSpecError::InvalidQuotaWorkerBounds {
                min_guaranteed_workers: self.min_guaranteed_workers,
                max_workers: self.max_workers,
            });
        }
        if let AffinityPolicy::Pinned(worker_id) = self.affinity
            && !worker_ids.contains(&worker_id)
        {
            return Err(PoolSpecError::InvalidAffinityWorker { worker_id });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecRequest {
    pub plugin_id: PluginId,
    pub cycle_id: CycleId,
    pub caller: ThreadRole,
    pub num_tasks: u32,
    pub task_kind: TaskKind,
    pub estimated_task_ns: u64,
    pub elapsed_cycle_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskBatchAssignment {
    pub batch_index: u32,
    pub worker_id: Option<WorkerId>,
    pub run_on_audio_thread: bool,
    pub range: TaskRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    pub plugin_id: PluginId,
    pub cycle_id: CycleId,
    pub task_kind: TaskKind,
    pub num_tasks: u32,
    pub mode: ExecutionMode,
    pub fallback_reason: Option<FallbackReason>,
    pub batches: Vec<TaskBatchAssignment>,
    pub expected_participants: BTreeSet<WorkerId>,
    pub uses_audio_thread: bool,
    pub estimated_duration_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierTracker {
    pub cycle_id: CycleId,
    pub expected_workers: BTreeSet<WorkerId>,
    pub arrived_workers: BTreeSet<WorkerId>,
    pub completed_tasks: BTreeSet<u32>,
    pub num_tasks: u32,
    pub state: BarrierState,
}

impl BarrierTracker {
    pub fn new(cycle_id: CycleId, num_tasks: u32, expected_workers: BTreeSet<WorkerId>) -> Self {
        Self {
            cycle_id,
            expected_workers,
            arrived_workers: BTreeSet::new(),
            completed_tasks: BTreeSet::new(),
            num_tasks,
            state: BarrierState::Armed,
        }
    }

    pub fn mark_task_done(&mut self, task_index: u32) -> Result<(), PoolSpecError> {
        if self.state == BarrierState::Released {
            return Err(PoolSpecError::BarrierAlreadyReleased);
        }
        if self.state != BarrierState::Armed && self.state != BarrierState::Waiting {
            return Err(PoolSpecError::BarrierNotArmed);
        }
        if task_index >= self.num_tasks {
            return Err(PoolSpecError::TaskIndexOutOfRange {
                task_index,
                num_tasks: self.num_tasks,
            });
        }
        if !self.completed_tasks.insert(task_index) {
            return Err(PoolSpecError::TaskAlreadyCompleted { task_index });
        }
        if self.state == BarrierState::Armed {
            self.state = BarrierState::Waiting;
        }
        Ok(())
    }

    pub fn arrive(&mut self, worker_id: WorkerId) -> Result<BarrierState, PoolSpecError> {
        if self.state == BarrierState::Released {
            return Err(PoolSpecError::BarrierAlreadyReleased);
        }
        if self.state != BarrierState::Armed && self.state != BarrierState::Waiting {
            return Err(PoolSpecError::BarrierNotArmed);
        }
        if !self.expected_workers.contains(&worker_id) {
            return Err(PoolSpecError::UnexpectedBarrierParticipant { worker_id });
        }
        if !self.arrived_workers.insert(worker_id) {
            return Err(PoolSpecError::DuplicateBarrierParticipant { worker_id });
        }
        if self.is_complete() {
            self.state = BarrierState::Released;
        } else {
            self.state = BarrierState::Waiting;
        }
        Ok(self.state)
    }

    pub fn is_complete(&self) -> bool {
        self.arrived_workers.len() == self.expected_workers.len()
            && self.completed_tasks.len() == self.num_tasks as usize
    }

    pub fn try_release(&mut self) -> Result<(), PoolSpecError> {
        if self.state == BarrierState::Released {
            return Err(PoolSpecError::BarrierAlreadyReleased);
        }
        if self.state != BarrierState::Armed && self.state != BarrierState::Waiting {
            return Err(PoolSpecError::BarrierNotArmed);
        }
        if self.arrived_workers.len() != self.expected_workers.len() {
            return Err(PoolSpecError::BarrierIncomplete {
                arrived: self.arrived_workers.len(),
                expected: self.expected_workers.len(),
            });
        }
        if self.completed_tasks.len() != self.num_tasks as usize {
            return Err(PoolSpecError::BarrierIncomplete {
                arrived: self.completed_tasks.len(),
                expected: self.num_tasks as usize,
            });
        }
        self.state = BarrierState::Released;
        Ok(())
    }

    pub fn abort(&mut self) {
        self.state = BarrierState::Aborted;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRuntimeState {
    pub quota: PluginQuota,
    pub in_exec: bool,
    pub active_cycle: Option<CycleId>,
    pub active_workers: BTreeSet<WorkerId>,
    pub total_requests: u64,
    pub parallel_dispatches: u64,
    pub fallback_dispatches: u64,
    pub reentry_rejections: u64,
    pub last_fallback_reason: Option<FallbackReason>,
    pub service_credits: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerSnapshot {
    pub registered_plugins: usize,
    pub active_plugins: usize,
    pub busy_workers: BTreeSet<WorkerId>,
    pub idle_workers: BTreeSet<WorkerId>,
    pub total_reentry_rejections: u64,
    pub total_fallback_dispatches: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapThreadPoolSpec {
    config: ThreadPoolConfig,
    plugins: BTreeMap<PluginId, PluginRuntimeState>,
    worker_owner: BTreeMap<WorkerId, PluginId>,
    barriers: BTreeMap<PluginId, BarrierTracker>,
    active_cycle: CycleId,
}

impl ClapThreadPoolSpec {
    pub fn new(config: ThreadPoolConfig) -> Result<Self, PoolSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            plugins: BTreeMap::new(),
            worker_owner: BTreeMap::new(),
            barriers: BTreeMap::new(),
            active_cycle: CycleId(0),
        })
    }

    pub fn config(&self) -> &ThreadPoolConfig {
        &self.config
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: PluginId,
        quota: PluginQuota,
    ) -> Result<(), PoolSpecError> {
        if self.plugins.contains_key(&plugin_id) {
            return Err(PoolSpecError::DuplicatePlugin { plugin_id });
        }
        quota.validate(&self.config.worker_ids)?;
        self.plugins.insert(
            plugin_id,
            PluginRuntimeState {
                quota,
                in_exec: false,
                active_cycle: None,
                active_workers: BTreeSet::new(),
                total_requests: 0,
                parallel_dispatches: 0,
                fallback_dispatches: 0,
                reentry_rejections: 0,
                last_fallback_reason: None,
                service_credits: 0,
            },
        );
        Ok(())
    }

    pub fn unregister_plugin(&mut self, plugin_id: PluginId) -> Result<(), PoolSpecError> {
        let Some(state) = self.plugins.remove(&plugin_id) else {
            return Err(PoolSpecError::PluginNotRegistered { plugin_id });
        };
        for worker_id in state.active_workers {
            if self.worker_owner.get(&worker_id) == Some(&plugin_id) {
                self.worker_owner.remove(&worker_id);
            }
        }
        self.barriers.remove(&plugin_id);
        Ok(())
    }

    pub fn begin_cycle(&mut self, cycle_id: CycleId) -> Result<(), PoolSpecError> {
        if cycle_id <= self.active_cycle && self.active_cycle.0 > 0 {
            return Err(PoolSpecError::DuplicateCycle {
                current: self.active_cycle,
                requested: cycle_id,
            });
        }
        self.active_cycle = cycle_id;
        Ok(())
    }

    pub fn partition_tasks(
        num_tasks: u32,
        slot_count: usize,
        min_batch_size: u32,
        max_batch_size: u32,
    ) -> Result<Vec<TaskRange>, PoolSpecError> {
        if num_tasks == 0 {
            return Err(PoolSpecError::ZeroTasks);
        }
        if slot_count == 0 {
            return Err(PoolSpecError::ZeroWorkers);
        }
        if min_batch_size == 0 || max_batch_size == 0 {
            return Err(PoolSpecError::ZeroBatchSize);
        }
        if min_batch_size > max_batch_size {
            return Err(PoolSpecError::InvalidBatchBounds {
                min_batch_size,
                max_batch_size,
            });
        }
        let max_by_min = (num_tasks / min_batch_size).max(1) as usize;
        let effective_slots = slot_count.min(max_by_min).min(num_tasks as usize);
        let base = num_tasks / effective_slots as u32;
        let rem = num_tasks % effective_slots as u32;
        let mut ranges = Vec::new();
        let mut cursor = 0u32;
        for idx in 0..effective_slots {
            let extra = if (idx as u32) < rem { 1 } else { 0 };
            let span = base + extra;
            let mut local_start = cursor;
            let local_end = cursor + span;
            while local_start < local_end {
                let chunk = (local_end - local_start).min(max_batch_size);
                ranges.push(TaskRange {
                    start: local_start,
                    end: local_start + chunk,
                });
                local_start += chunk;
            }
            cursor = local_end;
        }
        Ok(ranges)
    }

    pub fn allocate_fair_quotas(
        &self,
        pending_tasks: &BTreeMap<PluginId, u32>,
    ) -> Result<BTreeMap<PluginId, usize>, PoolSpecError> {
        let mut eligible: Vec<(PluginId, &PluginRuntimeState, u32)> = Vec::new();
        for (plugin_id, task_count) in pending_tasks {
            if *task_count == 0 {
                continue;
            }
            let Some(state) = self.plugins.get(plugin_id) else {
                return Err(PoolSpecError::PluginNotRegistered {
                    plugin_id: *plugin_id,
                });
            };
            eligible.push((*plugin_id, state, *task_count));
        }

        eligible.sort_by(|a, b| {
            b.1.quota
                .priority
                .cmp(&a.1.quota.priority)
                .then_with(|| a.1.service_credits.cmp(&b.1.service_credits))
                .then_with(|| b.1.quota.weight.cmp(&a.1.quota.weight))
                .then_with(|| a.0.cmp(&b.0))
        });

        let mut remaining = self.config.worker_ids.len();
        let mut allocation: BTreeMap<PluginId, usize> = BTreeMap::new();
        for (plugin_id, state, task_count) in &eligible {
            let desired_cap = state.quota.max_workers.min(*task_count as usize);
            let guaranteed = state.quota.min_guaranteed_workers.min(desired_cap);
            let granted = guaranteed.min(remaining);
            allocation.insert(*plugin_id, granted);
            remaining = remaining.saturating_sub(granted);
        }

        while remaining > 0 {
            let mut progressed = false;
            for (plugin_id, state, task_count) in &eligible {
                if remaining == 0 {
                    break;
                }
                let current = allocation.get(plugin_id).copied().unwrap_or(0);
                let cap = state.quota.max_workers.min(*task_count as usize);
                if current < cap {
                    allocation.insert(*plugin_id, current + 1);
                    remaining -= 1;
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }

        Ok(allocation)
    }

    pub fn request_exec(&mut self, request: ExecRequest) -> Result<ExecutionPlan, PoolSpecError> {
        if request.num_tasks == 0 {
            return Err(PoolSpecError::ZeroTasks);
        }
        if request.num_tasks > self.config.max_tasks_per_request {
            return Err(PoolSpecError::TooManyTasks {
                requested: request.num_tasks,
                limit: self.config.max_tasks_per_request,
            });
        }
        if self.active_cycle.0 > 0 && request.cycle_id != self.active_cycle {
            return Err(PoolSpecError::CycleMismatch {
                expected: self.active_cycle,
                actual: request.cycle_id,
            });
        }

        match request.caller {
            ThreadRole::AudioThread => {}
            ThreadRole::PoolWorker(worker_id) => {
                if let Some(state) = self.plugins.get_mut(&request.plugin_id) {
                    state.reentry_rejections = state.reentry_rejections.saturating_add(1);
                }
                return Err(PoolSpecError::NestedRequestDetected {
                    plugin_id: request.plugin_id,
                    worker_id,
                });
            }
            ThreadRole::MainThread => {
                return Err(PoolSpecError::InvalidThreadCaller {
                    role: request.caller,
                });
            }
        }

        let Some(state_snapshot) = self.plugins.get(&request.plugin_id).cloned() else {
            return Err(PoolSpecError::PluginNotRegistered {
                plugin_id: request.plugin_id,
            });
        };

        if state_snapshot.in_exec {
            if let Some(state) = self.plugins.get_mut(&request.plugin_id) {
                state.reentry_rejections = state.reentry_rejections.saturating_add(1);
            }
            return Err(PoolSpecError::ReentryDetected {
                plugin_id: request.plugin_id,
                cycle_id: request.cycle_id,
            });
        }

        let active_plugin_count = self.plugins.values().filter(|s| s.in_exec).count();
        let total_serial_ns = request
            .estimated_task_ns
            .saturating_mul(request.num_tasks as u64);
        let remaining_budget_ns = self
            .config
            .effective_budget_ns()
            .saturating_sub(request.elapsed_cycle_ns);

        let idle_workers = self.select_idle_workers(&state_snapshot.quota);

        let fallback_reason = if !self.config.enabled {
            Some(FallbackReason::PoolDisabled)
        } else if request.num_tasks == 1 {
            Some(FallbackReason::SingleTask)
        } else if request.elapsed_cycle_ns >= self.config.effective_budget_ns() {
            Some(FallbackReason::BudgetExceeded)
        } else if active_plugin_count >= self.config.max_concurrent_plugins {
            Some(FallbackReason::QuotaExhausted)
        } else if matches!(state_snapshot.quota.affinity, AffinityPolicy::Pinned(_))
            && idle_workers.is_empty()
        {
            Some(FallbackReason::AffinityUnavailable)
        } else if idle_workers.is_empty() {
            Some(FallbackReason::QuotaExhausted)
        } else if idle_workers.len() == 1 && !self.config.allow_audio_thread_assist {
            Some(FallbackReason::SingleWorker)
        } else {
            None
        };

        let plan = if let Some(reason) = fallback_reason {
            self.build_fallback_plan(&request, reason, total_serial_ns)
        } else {
            let worker_cap = state_snapshot.quota.max_workers.min(idle_workers.len());
            let selected_workers: Vec<WorkerId> =
                idle_workers.into_iter().take(worker_cap).collect();
            let audio_assist = self.config.allow_audio_thread_assist
                && !matches!(
                    state_snapshot.quota.affinity,
                    AffinityPolicy::DedicatedWorkerPool
                );
            let slot_count = selected_workers.len() + if audio_assist { 1 } else { 0 };
            let ranges = Self::partition_tasks(
                request.num_tasks,
                slot_count,
                self.config.min_batch_size,
                self.config.max_batch_size,
            )?;
            let mut used_workers = BTreeSet::new();
            let mut batches = Vec::with_capacity(ranges.len());
            let mut uses_audio_thread = false;
            let mut max_slot_tasks: u32 = 0;

            for (idx, range) in ranges.into_iter().enumerate() {
                max_slot_tasks = max_slot_tasks.max(range.len());
                if audio_assist && idx == 0 {
                    uses_audio_thread = true;
                    batches.push(TaskBatchAssignment {
                        batch_index: idx as u32,
                        worker_id: None,
                        run_on_audio_thread: true,
                        range,
                    });
                } else {
                    let offset = if audio_assist { idx - 1 } else { idx };
                    let worker_id = selected_workers[offset % selected_workers.len()];
                    used_workers.insert(worker_id);
                    batches.push(TaskBatchAssignment {
                        batch_index: idx as u32,
                        worker_id: Some(worker_id),
                        run_on_audio_thread: false,
                        range,
                    });
                }
            }

            let parallel_est_ns = request
                .estimated_task_ns
                .saturating_mul(max_slot_tasks as u64);
            if parallel_est_ns > remaining_budget_ns && remaining_budget_ns == 0 {
                self.build_fallback_plan(&request, FallbackReason::BudgetExceeded, total_serial_ns)
            } else {
                ExecutionPlan {
                    plugin_id: request.plugin_id,
                    cycle_id: request.cycle_id,
                    task_kind: request.task_kind,
                    num_tasks: request.num_tasks,
                    mode: ExecutionMode::Parallel,
                    fallback_reason: None,
                    batches,
                    expected_participants: used_workers,
                    uses_audio_thread,
                    estimated_duration_ns: parallel_est_ns,
                }
            }
        };

        for worker_id in &plan.expected_participants {
            self.worker_owner.insert(*worker_id, request.plugin_id);
        }

        let barrier = BarrierTracker::new(
            plan.cycle_id,
            plan.num_tasks,
            plan.expected_participants.clone(),
        );
        self.barriers.insert(request.plugin_id, barrier);

        if let Some(state) = self.plugins.get_mut(&request.plugin_id) {
            state.in_exec = true;
            state.active_cycle = Some(plan.cycle_id);
            state.active_workers = plan.expected_participants.clone();
            state.total_requests = state.total_requests.saturating_add(1);
            match plan.mode {
                ExecutionMode::Parallel => {
                    state.parallel_dispatches = state.parallel_dispatches.saturating_add(1);
                    state.service_credits = state
                        .service_credits
                        .saturating_add(plan.expected_participants.len() as u64);
                    state.last_fallback_reason = None;
                }
                ExecutionMode::SingleThreadFallback => {
                    state.fallback_dispatches = state.fallback_dispatches.saturating_add(1);
                    state.last_fallback_reason = plan.fallback_reason;
                }
            }
        }

        Ok(plan)
    }

    pub fn complete_task(
        &mut self,
        plugin_id: PluginId,
        cycle_id: CycleId,
        task_index: u32,
    ) -> Result<(), PoolSpecError> {
        let Some(barrier) = self.barriers.get_mut(&plugin_id) else {
            return Err(PoolSpecError::NoActivePlan { plugin_id });
        };
        if barrier.cycle_id != cycle_id {
            return Err(PoolSpecError::CycleMismatch {
                expected: barrier.cycle_id,
                actual: cycle_id,
            });
        }
        barrier.mark_task_done(task_index)
    }

    pub fn arrive_barrier(
        &mut self,
        plugin_id: PluginId,
        cycle_id: CycleId,
        worker_id: WorkerId,
    ) -> Result<BarrierState, PoolSpecError> {
        let Some(barrier) = self.barriers.get_mut(&plugin_id) else {
            return Err(PoolSpecError::NoActivePlan { plugin_id });
        };
        if barrier.cycle_id != cycle_id {
            return Err(PoolSpecError::CycleMismatch {
                expected: barrier.cycle_id,
                actual: cycle_id,
            });
        }
        barrier.arrive(worker_id)
    }

    pub fn finish_exec(
        &mut self,
        plugin_id: PluginId,
        cycle_id: CycleId,
    ) -> Result<(), PoolSpecError> {
        let Some(barrier) = self.barriers.get_mut(&plugin_id) else {
            return Err(PoolSpecError::NoActivePlan { plugin_id });
        };
        if barrier.cycle_id != cycle_id {
            return Err(PoolSpecError::CycleMismatch {
                expected: barrier.cycle_id,
                actual: cycle_id,
            });
        }
        if barrier.state != BarrierState::Released {
            barrier.try_release()?;
        }
        self.release_plugin_resources(plugin_id);
        Ok(())
    }

    pub fn abort_exec(
        &mut self,
        plugin_id: PluginId,
        cycle_id: CycleId,
    ) -> Result<(), PoolSpecError> {
        let Some(barrier) = self.barriers.get_mut(&plugin_id) else {
            return Err(PoolSpecError::NoActivePlan { plugin_id });
        };
        if barrier.cycle_id != cycle_id {
            return Err(PoolSpecError::CycleMismatch {
                expected: barrier.cycle_id,
                actual: cycle_id,
            });
        }
        barrier.abort();
        self.release_plugin_resources(plugin_id);
        Ok(())
    }

    pub fn snapshot(&self) -> SchedulerSnapshot {
        let busy_workers: BTreeSet<WorkerId> = self.worker_owner.keys().copied().collect();
        let idle_workers: BTreeSet<WorkerId> = self
            .config
            .worker_ids
            .difference(&busy_workers)
            .copied()
            .collect();
        let active_plugins = self.plugins.values().filter(|s| s.in_exec).count();
        let total_reentry_rejections = self
            .plugins
            .values()
            .map(|s| s.reentry_rejections)
            .fold(0u64, u64::saturating_add);
        let total_fallback_dispatches = self
            .plugins
            .values()
            .map(|s| s.fallback_dispatches)
            .fold(0u64, u64::saturating_add);

        SchedulerSnapshot {
            registered_plugins: self.plugins.len(),
            active_plugins,
            busy_workers,
            idle_workers,
            total_reentry_rejections,
            total_fallback_dispatches,
        }
    }

    pub fn plugin_state(&self, plugin_id: PluginId) -> Option<&PluginRuntimeState> {
        self.plugins.get(&plugin_id)
    }

    pub fn barrier_state(&self, plugin_id: PluginId) -> Option<&BarrierTracker> {
        self.barriers.get(&plugin_id)
    }

    fn select_idle_workers(&self, quota: &PluginQuota) -> Vec<WorkerId> {
        match quota.affinity {
            AffinityPolicy::Pinned(target) => {
                if self.config.worker_ids.contains(&target)
                    && !self.worker_owner.contains_key(&target)
                {
                    vec![target]
                } else {
                    Vec::new()
                }
            }
            AffinityPolicy::AudioPreferred
            | AffinityPolicy::DedicatedWorkerPool
            | AffinityPolicy::AnyWorker => self
                .config
                .worker_ids
                .iter()
                .copied()
                .filter(|wid| !self.worker_owner.contains_key(wid))
                .collect(),
        }
    }

    fn build_fallback_plan(
        &self,
        request: &ExecRequest,
        reason: FallbackReason,
        estimated_duration_ns: u64,
    ) -> ExecutionPlan {
        ExecutionPlan {
            plugin_id: request.plugin_id,
            cycle_id: request.cycle_id,
            task_kind: request.task_kind,
            num_tasks: request.num_tasks,
            mode: ExecutionMode::SingleThreadFallback,
            fallback_reason: Some(reason),
            batches: vec![TaskBatchAssignment {
                batch_index: 0,
                worker_id: None,
                run_on_audio_thread: true,
                range: TaskRange {
                    start: 0,
                    end: request.num_tasks,
                },
            }],
            expected_participants: BTreeSet::new(),
            uses_audio_thread: true,
            estimated_duration_ns,
        }
    }

    fn release_plugin_resources(&mut self, plugin_id: PluginId) {
        if let Some(state) = self.plugins.get_mut(&plugin_id) {
            for worker_id in state.active_workers.iter().copied() {
                if self.worker_owner.get(&worker_id) == Some(&plugin_id) {
                    self.worker_owner.remove(&worker_id);
                }
            }
            state.active_workers.clear();
            state.in_exec = false;
            state.active_cycle = None;
        }
    }
}

#[cfg(test)]
mod tests;
