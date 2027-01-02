use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BPS_SCALE: u64 = 10_000;
const MAX_MASK_CORES: u32 = 64;
const BUDGET_WARNING_BPS: u32 = 9_500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioPoolSpecError {
    EmptyCoreMask {
        worker_id: u32,
    },
    CoreIdOutOfRange {
        core_id: u32,
        max_cores: u32,
    },
    CoreKindConflict {
        core_id: u32,
    },
    NoPerformanceCoreAvailable,
    DuplicateWorkerId {
        worker_id: u32,
    },
    WorkerNotFound {
        worker_id: u32,
    },
    InvalidAudioQuantum {
        sample_rate_hz: u32,
        buffer_frames: u32,
    },
    InvalidPriorityBudget {
        budget_us: u64,
        quantum_us: u64,
    },
    InvalidDequeCapacity {
        capacity: usize,
    },
    DequeOverflow {
        worker_id: u32,
        capacity: usize,
    },
    DuplicateTaskId {
        task_id: u64,
    },
    MissingDependency {
        task_id: u64,
        dependency_id: u64,
    },
    DependencyCycleDetected {
        involved_tasks: Vec<u64>,
    },
    SelfStealForbidden {
        worker_id: u32,
    },
    AffinityMismatch {
        task_id: u64,
        worker_id: u32,
    },
    NoEligibleWorker {
        task_id: u64,
    },
    InvalidStealThreshold {
        reason: String,
    },
}

impl fmt::Display for AudioPoolSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCoreMask { worker_id } => {
                write!(f, "工作线程 {} 的核亲和掩码不能为空", worker_id)
            }
            Self::CoreIdOutOfRange { core_id, max_cores } => {
                write!(f, "核心编号 {} 超出拓扑核心上限 {}", core_id, max_cores)
            }
            Self::CoreKindConflict { core_id } => {
                write!(f, "核心编号 {} 同时存在于性能核与能效核集合中", core_id)
            }
            Self::NoPerformanceCoreAvailable => {
                write!(f, "音频线程池拓扑至少需要配置一个性能核心")
            }
            Self::DuplicateWorkerId { worker_id } => {
                write!(f, "音频工作线程编号 {} 重复注册", worker_id)
            }
            Self::WorkerNotFound { worker_id } => {
                write!(f, "未找到编号为 {} 的音频工作线程", worker_id)
            }
            Self::InvalidAudioQuantum {
                sample_rate_hz,
                buffer_frames,
            } => {
                write!(
                    f,
                    "无效的音频周期参数：采样率 {} 与缓冲帧数 {} 必须大于零",
                    sample_rate_hz, buffer_frames
                )
            }
            Self::InvalidPriorityBudget {
                budget_us,
                quantum_us,
            } => {
                write!(
                    f,
                    "优先级预算 {} 微秒不符合音频周期 {} 微秒约束",
                    budget_us, quantum_us
                )
            }
            Self::InvalidDequeCapacity { capacity } => {
                write!(f, "窃取双端队列容量 {} 必须为大于零的二次幂", capacity)
            }
            Self::DequeOverflow {
                worker_id,
                capacity,
            } => {
                write!(
                    f,
                    "工作线程 {} 的本地窃取队列已满，当前容量上限为 {}",
                    worker_id, capacity
                )
            }
            Self::DuplicateTaskId { task_id } => {
                write!(f, "音频任务编号 {} 重复提交", task_id)
            }
            Self::MissingDependency {
                task_id,
                dependency_id,
            } => {
                write!(
                    f,
                    "音频任务 {} 依赖的前置任务 {} 不存在",
                    task_id, dependency_id
                )
            }
            Self::DependencyCycleDetected { involved_tasks } => {
                write!(
                    f,
                    "检测到音频任务依赖环路，已拒绝调度以防死锁：{:?}",
                    involved_tasks
                )
            }
            Self::SelfStealForbidden { worker_id } => {
                write!(f, "工作线程 {} 禁止向自身发起任务窃取", worker_id)
            }
            Self::AffinityMismatch { task_id, worker_id } => {
                write!(
                    f,
                    "任务 {} 与工作线程 {} 的异构核亲和约束不匹配",
                    task_id, worker_id
                )
            }
            Self::NoEligibleWorker { task_id } => {
                write!(
                    f,
                    "没有满足核亲和与优先级预算约束的可用工作线程来承接任务 {}",
                    task_id
                )
            }
            Self::InvalidStealThreshold { reason } => {
                write!(f, "窃取触发阈值配置无效：{}", reason)
            }
        }
    }
}

impl Error for AudioPoolSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreKind {
    Performance,
    Efficiency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoreAffinityMask {
    bits: u64,
}

impl CoreAffinityMask {
    pub fn from_cores(
        worker_id: u32,
        cores: &BTreeSet<u32>,
        total_cores: u32,
    ) -> Result<Self, AudioPoolSpecError> {
        if cores.is_empty() {
            return Err(AudioPoolSpecError::EmptyCoreMask { worker_id });
        }
        let limit = total_cores.min(MAX_MASK_CORES);
        let mut bits: u64 = 0;
        for &core_id in cores {
            if core_id >= limit {
                return Err(AudioPoolSpecError::CoreIdOutOfRange {
                    core_id,
                    max_cores: limit,
                });
            }
            bits |= 1_u64 << core_id;
        }
        Ok(Self { bits })
    }

    pub fn raw_bits(&self) -> u64 {
        self.bits
    }

    pub fn contains_core(&self, core_id: u32) -> bool {
        if core_id >= MAX_MASK_CORES {
            return false;
        }
        (self.bits & (1_u64 << core_id)) != 0
    }

    pub fn core_count(&self) -> u32 {
        self.bits.count_ones()
    }

    pub fn intersects(&self, other: &Self) -> bool {
        (self.bits & other.bits) != 0
    }

    pub fn core_ids(&self) -> BTreeSet<u32> {
        let mut result = BTreeSet::new();
        for bit in 0..MAX_MASK_CORES {
            if self.contains_core(bit) {
                result.insert(bit);
            }
        }
        result
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreTopology {
    total_cores: u32,
    performance_cores: BTreeSet<u32>,
    efficiency_cores: BTreeSet<u32>,
    isolated_audio_cores: BTreeSet<u32>,
}

impl CoreTopology {
    pub fn new(
        total_cores: u32,
        performance_cores: BTreeSet<u32>,
        efficiency_cores: BTreeSet<u32>,
        isolated_audio_cores: BTreeSet<u32>,
    ) -> Result<Self, AudioPoolSpecError> {
        if total_cores == 0 || total_cores > MAX_MASK_CORES {
            return Err(AudioPoolSpecError::CoreIdOutOfRange {
                core_id: total_cores,
                max_cores: MAX_MASK_CORES,
            });
        }
        if performance_cores.is_empty() {
            return Err(AudioPoolSpecError::NoPerformanceCoreAvailable);
        }
        for &core_id in &performance_cores {
            if core_id >= total_cores {
                return Err(AudioPoolSpecError::CoreIdOutOfRange {
                    core_id,
                    max_cores: total_cores,
                });
            }
        }
        for &core_id in &efficiency_cores {
            if core_id >= total_cores {
                return Err(AudioPoolSpecError::CoreIdOutOfRange {
                    core_id,
                    max_cores: total_cores,
                });
            }
            if performance_cores.contains(&core_id) {
                return Err(AudioPoolSpecError::CoreKindConflict { core_id });
            }
        }
        for &core_id in &isolated_audio_cores {
            if core_id >= total_cores {
                return Err(AudioPoolSpecError::CoreIdOutOfRange {
                    core_id,
                    max_cores: total_cores,
                });
            }
        }
        Ok(Self {
            total_cores,
            performance_cores,
            efficiency_cores,
            isolated_audio_cores,
        })
    }

    pub fn total_cores(&self) -> u32 {
        self.total_cores
    }

    pub fn performance_cores(&self) -> &BTreeSet<u32> {
        &self.performance_cores
    }

    pub fn efficiency_cores(&self) -> &BTreeSet<u32> {
        &self.efficiency_cores
    }

    pub fn isolated_audio_cores(&self) -> &BTreeSet<u32> {
        &self.isolated_audio_cores
    }

    pub fn core_kind(&self, core_id: u32) -> Option<CoreKind> {
        if self.performance_cores.contains(&core_id) {
            Some(CoreKind::Performance)
        } else if self.efficiency_cores.contains(&core_id) {
            Some(CoreKind::Efficiency)
        } else {
            None
        }
    }

    pub fn classify_mask(&self, mask: CoreAffinityMask) -> Option<CoreKind> {
        let ids = mask.core_ids();
        if ids.is_empty() {
            return None;
        }
        let all_perf = ids.iter().all(|c| self.performance_cores.contains(c));
        if all_perf {
            return Some(CoreKind::Performance);
        }
        let all_eff = ids.iter().all(|c| self.efficiency_cores.contains(c));
        if all_eff {
            return Some(CoreKind::Efficiency);
        }
        None
    }

    pub fn is_isolated_mask(&self, mask: CoreAffinityMask) -> bool {
        let ids = mask.core_ids();
        !ids.is_empty() && ids.iter().all(|c| self.isolated_audio_cores.contains(c))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RealTimePriorityClass {
    AuxiliaryDsp,
    AudioStandard,
    AudioCritical,
}

impl RealTimePriorityClass {
    pub fn os_priority_level(&self) -> u8 {
        match self {
            Self::AuxiliaryDsp => 40,
            Self::AudioStandard => 70,
            Self::AudioCritical => 90,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioQuantumSpec {
    sample_rate_hz: u32,
    buffer_frames: u32,
}

impl AudioQuantumSpec {
    pub fn new(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, AudioPoolSpecError> {
        if sample_rate_hz == 0 || buffer_frames == 0 {
            return Err(AudioPoolSpecError::InvalidAudioQuantum {
                sample_rate_hz,
                buffer_frames,
            });
        }
        Ok(Self {
            sample_rate_hz,
            buffer_frames,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    pub fn quantum_duration_us(&self) -> u64 {
        (u64::from(self.buffer_frames) * 1_000_000) / u64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriorityBudget {
    priority_class: RealTimePriorityClass,
    quantum_us: u64,
    max_cpu_budget_us: u64,
    headroom_reserve_us: u64,
    used_us: u64,
}

impl PriorityBudget {
    pub fn new(
        priority_class: RealTimePriorityClass,
        quantum: AudioQuantumSpec,
        max_cpu_budget_us: u64,
        headroom_reserve_us: u64,
    ) -> Result<Self, AudioPoolSpecError> {
        let quantum_us = quantum.quantum_duration_us();
        if max_cpu_budget_us == 0
            || max_cpu_budget_us > quantum_us
            || headroom_reserve_us >= max_cpu_budget_us
        {
            return Err(AudioPoolSpecError::InvalidPriorityBudget {
                budget_us: max_cpu_budget_us,
                quantum_us,
            });
        }
        Ok(Self {
            priority_class,
            quantum_us,
            max_cpu_budget_us,
            headroom_reserve_us,
            used_us: 0,
        })
    }

    pub fn priority_class(&self) -> RealTimePriorityClass {
        self.priority_class
    }

    pub fn quantum_us(&self) -> u64 {
        self.quantum_us
    }

    pub fn effective_limit_us(&self) -> u64 {
        self.max_cpu_budget_us
            .saturating_sub(self.headroom_reserve_us)
    }

    pub fn used_us(&self) -> u64 {
        self.used_us
    }

    pub fn remaining_us(&self) -> u64 {
        self.effective_limit_us().saturating_sub(self.used_us)
    }

    pub fn utilization_bps(&self) -> u32 {
        let limit = self.effective_limit_us();
        if limit == 0 {
            return BPS_SCALE as u32;
        }
        ((self.used_us.saturating_mul(BPS_SCALE)) / limit).min(BPS_SCALE) as u32
    }

    pub fn can_accommodate(&self, cost_us: u64) -> bool {
        self.used_us.saturating_add(cost_us) <= self.effective_limit_us()
    }

    pub fn reserve(&mut self, cost_us: u64) -> bool {
        if !self.can_accommodate(cost_us) {
            return false;
        }
        self.used_us = self.used_us.saturating_add(cost_us);
        true
    }

    pub fn release(&mut self, cost_us: u64) {
        self.used_us = self.used_us.saturating_sub(cost_us);
    }

    pub fn reset_quantum(&mut self) {
        self.used_us = 0;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StealOutcome<T> {
    Success(T),
    Empty,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DequeStats {
    pub capacity: usize,
    pub len: usize,
    pub top: u64,
    pub bottom: u64,
    pub owner_pop_count: u64,
    pub steal_success_count: u64,
    pub steal_abort_count: u64,
}

#[derive(Debug, Clone)]
pub struct ChaseLevDeque<T> {
    slots: Vec<Option<T>>,
    capacity: usize,
    mask: usize,
    top: u64,
    bottom: u64,
    owner_pop_count: u64,
    steal_success_count: u64,
    steal_abort_count: u64,
}

impl<T> ChaseLevDeque<T> {
    pub fn new(capacity: usize) -> Result<Self, AudioPoolSpecError> {
        if capacity == 0 || !capacity.is_power_of_two() {
            return Err(AudioPoolSpecError::InvalidDequeCapacity { capacity });
        }
        let mut slots = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            slots.push(None);
        }
        Ok(Self {
            slots,
            capacity,
            mask: capacity - 1,
            top: 0,
            bottom: 0,
            owner_pop_count: 0,
            steal_success_count: 0,
            steal_abort_count: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.bottom.saturating_sub(self.top) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.bottom <= self.top
    }

    pub fn push_bottom(&mut self, worker_id: u32, item: T) -> Result<(), AudioPoolSpecError> {
        if self.len() >= self.capacity {
            return Err(AudioPoolSpecError::DequeOverflow {
                worker_id,
                capacity: self.capacity,
            });
        }
        let slot_index = (self.bottom as usize) & self.mask;
        self.slots[slot_index] = Some(item);
        self.bottom = self.bottom.wrapping_add(1);
        Ok(())
    }

    pub fn pop_bottom(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let next_bottom = self.bottom.wrapping_sub(1);
        let slot_index = (next_bottom as usize) & self.mask;
        let item = self.slots[slot_index].take();
        self.bottom = next_bottom;
        if item.is_some() {
            self.owner_pop_count = self.owner_pop_count.saturating_add(1);
        }
        item
    }

    pub fn steal_top(&mut self, simulate_cas_contention: bool) -> StealOutcome<T> {
        if self.is_empty() {
            return StealOutcome::Empty;
        }
        if simulate_cas_contention {
            self.steal_abort_count = self.steal_abort_count.saturating_add(1);
            return StealOutcome::Aborted;
        }
        let slot_index = (self.top as usize) & self.mask;
        match self.slots[slot_index].take() {
            Some(item) => {
                self.top = self.top.wrapping_add(1);
                self.steal_success_count = self.steal_success_count.saturating_add(1);
                StealOutcome::Success(item)
            }
            None => StealOutcome::Empty,
        }
    }

    pub fn peek_top(&self) -> Option<&T> {
        if self.is_empty() {
            return None;
        }
        let slot_index = (self.top as usize) & self.mask;
        self.slots[slot_index].as_ref()
    }

    pub fn iter_snapshot(&self) -> Vec<&T> {
        let mut items = Vec::with_capacity(self.len());
        let mut cursor = self.top;
        while cursor < self.bottom {
            let slot_index = (cursor as usize) & self.mask;
            if let Some(item) = self.slots[slot_index].as_ref() {
                items.push(item);
            }
            cursor = cursor.wrapping_add(1);
        }
        items
    }

    pub fn iter_mut_slots(&mut self) -> Vec<&mut T> {
        let mut items = Vec::with_capacity(self.len());
        for slot in &mut self.slots {
            if let Some(item) = slot.as_mut() {
                items.push(item);
            }
        }
        items
    }

    pub fn stats(&self) -> DequeStats {
        DequeStats {
            capacity: self.capacity,
            len: self.len(),
            top: self.top,
            bottom: self.bottom,
            owner_pop_count: self.owner_pop_count,
            steal_success_count: self.steal_success_count,
            steal_abort_count: self.steal_abort_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskPriorityClass {
    BackgroundAux,
    StandardDsp,
    HighRealtime,
    CriticalPath,
}

impl TaskPriorityClass {
    pub fn promote_for_aging(self) -> Self {
        match self {
            Self::BackgroundAux => Self::StandardDsp,
            Self::StandardDsp => Self::HighRealtime,
            Self::HighRealtime => Self::HighRealtime,
            Self::CriticalPath => Self::CriticalPath,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffinityRequirement {
    PerformanceOnly,
    PreferPerformance,
    AnyCore,
    EfficiencyOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTask {
    pub task_id: u64,
    pub estimated_cost_us: u64,
    pub base_priority: TaskPriorityClass,
    pub effective_priority: TaskPriorityClass,
    pub affinity: AffinityRequirement,
    pub dependencies: BTreeSet<u64>,
    pub preferred_worker: Option<u32>,
    pub wait_quanta: u32,
    pub critical_path_weight_us: u64,
    pub is_critical_path: bool,
    pub pcore_pinned: bool,
}

impl AudioTask {
    pub fn new(
        task_id: u64,
        estimated_cost_us: u64,
        base_priority: TaskPriorityClass,
        affinity: AffinityRequirement,
    ) -> Self {
        let pcore_pinned = base_priority == TaskPriorityClass::CriticalPath
            || affinity == AffinityRequirement::PerformanceOnly;
        Self {
            task_id,
            estimated_cost_us,
            base_priority,
            effective_priority: base_priority,
            affinity,
            dependencies: BTreeSet::new(),
            preferred_worker: None,
            wait_quanta: 0,
            critical_path_weight_us: estimated_cost_us,
            is_critical_path: false,
            pcore_pinned,
        }
    }

    pub fn with_dependencies(mut self, dependencies: BTreeSet<u64>) -> Self {
        self.dependencies = dependencies;
        self
    }

    pub fn with_preferred_worker(mut self, worker_id: u32) -> Self {
        self.preferred_worker = Some(worker_id);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalPathReport {
    pub topological_order: Vec<u64>,
    pub critical_path_tasks: BTreeSet<u64>,
    pub critical_path_duration_us: u64,
    pub promoted_dependencies: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StealPolicy {
    pub min_victim_depth: usize,
    pub min_load_delta_us: u64,
    pub imbalance_ratio_bps: u32,
    pub max_steal_batch: usize,
    pub max_steal_attempts_per_quantum: u32,
    pub allow_efficiency_steal_from_performance: bool,
    pub victim_cooldown_rounds: u32,
    pub starvation_age_threshold_quanta: u32,
}

impl StealPolicy {
    pub fn validate(&self) -> Result<(), AudioPoolSpecError> {
        if self.min_victim_depth < 2 {
            return Err(AudioPoolSpecError::InvalidStealThreshold {
                reason: String::from("被窃取队列最小深度不得小于 2"),
            });
        }
        if self.imbalance_ratio_bps < BPS_SCALE as u32 {
            return Err(AudioPoolSpecError::InvalidStealThreshold {
                reason: String::from("负载不均比例阈值不得低于 10000 基点"),
            });
        }
        if self.max_steal_batch == 0 {
            return Err(AudioPoolSpecError::InvalidStealThreshold {
                reason: String::from("单轮最大窃取批量必须大于零"),
            });
        }
        if self.max_steal_attempts_per_quantum == 0 {
            return Err(AudioPoolSpecError::InvalidStealThreshold {
                reason: String::from("单周期最大窃取尝试次数必须大于零以防止活锁"),
            });
        }
        if self.starvation_age_threshold_quanta == 0 {
            return Err(AudioPoolSpecError::InvalidStealThreshold {
                reason: String::from("饥饿老化晋升阈值必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerState {
    Active,
    Stealing,
    Parked,
}

#[derive(Debug, Clone)]
pub struct AudioWorkerSpec {
    worker_id: u32,
    core_kind: CoreKind,
    affinity_mask: CoreAffinityMask,
    is_isolated: bool,
    budget: PriorityBudget,
    deque: ChaseLevDeque<AudioTask>,
    state: WorkerState,
    steal_attempts_this_quantum: u32,
    victim_cooldown_remaining: u32,
    executed_tasks: Vec<u64>,
}

impl AudioWorkerSpec {
    pub fn worker_id(&self) -> u32 {
        self.worker_id
    }

    pub fn core_kind(&self) -> CoreKind {
        self.core_kind
    }

    pub fn affinity_mask(&self) -> CoreAffinityMask {
        self.affinity_mask
    }

    pub fn is_isolated(&self) -> bool {
        self.is_isolated
    }

    pub fn budget(&self) -> &PriorityBudget {
        &self.budget
    }

    pub fn state(&self) -> WorkerState {
        self.state
    }

    pub fn queue_depth(&self) -> usize {
        self.deque.len()
    }

    pub fn queued_load_us(&self) -> u64 {
        self.deque
            .iter_snapshot()
            .into_iter()
            .map(|t| t.estimated_cost_us)
            .fold(0_u64, u64::saturating_add)
    }

    pub fn deque_stats(&self) -> DequeStats {
        self.deque.stats()
    }

    pub fn executed_tasks(&self) -> &[u64] {
        &self.executed_tasks
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealDecision {
    Stolen,
    ThresholdNotMet,
    ContentionAborted,
    PinnedTaskSkipped,
    BudgetInsufficient,
    ThiefParkedByGuard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StealAuditRecord {
    pub round: u32,
    pub thief_worker_id: u32,
    pub victim_worker_id: u32,
    pub stolen_task_id: Option<u64>,
    pub decision: StealDecision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolHealthStatus {
    Healthy,
    Imbalanced,
    StarvationWarning,
    BudgetOverrunRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolTelemetry {
    pub total_dispatched: u64,
    pub total_executed: u64,
    pub total_steals_succeeded: u64,
    pub total_steals_aborted: u64,
    pub total_pinned_skips: u64,
    pub total_aging_promotions: u64,
    pub total_priority_inheritances: u64,
    pub parked_workers: u32,
    pub health_status: PoolHealthStatus,
}

#[derive(Debug, Clone)]
pub struct WorkStealingAudioThreadPoolSpec {
    topology: CoreTopology,
    quantum: AudioQuantumSpec,
    steal_policy: StealPolicy,
    workers: BTreeMap<u32, AudioWorkerSpec>,
    completed_tasks: BTreeSet<u64>,
    audit_log: Vec<StealAuditRecord>,
    telemetry: PoolTelemetry,
    round_counter: u32,
}

impl WorkStealingAudioThreadPoolSpec {
    pub fn new(
        topology: CoreTopology,
        quantum: AudioQuantumSpec,
        steal_policy: StealPolicy,
    ) -> Result<Self, AudioPoolSpecError> {
        steal_policy.validate()?;
        Ok(Self {
            topology,
            quantum,
            steal_policy,
            workers: BTreeMap::new(),
            completed_tasks: BTreeSet::new(),
            audit_log: Vec::new(),
            telemetry: PoolTelemetry {
                total_dispatched: 0,
                total_executed: 0,
                total_steals_succeeded: 0,
                total_steals_aborted: 0,
                total_pinned_skips: 0,
                total_aging_promotions: 0,
                total_priority_inheritances: 0,
                parked_workers: 0,
                health_status: PoolHealthStatus::Healthy,
            },
            round_counter: 0,
        })
    }

    pub fn topology(&self) -> &CoreTopology {
        &self.topology
    }

    pub fn quantum(&self) -> AudioQuantumSpec {
        self.quantum
    }

    pub fn steal_policy(&self) -> StealPolicy {
        self.steal_policy
    }

    pub fn worker(&self, worker_id: u32) -> Option<&AudioWorkerSpec> {
        self.workers.get(&worker_id)
    }

    pub fn workers(&self) -> &BTreeMap<u32, AudioWorkerSpec> {
        &self.workers
    }

    pub fn audit_log(&self) -> &[StealAuditRecord] {
        &self.audit_log
    }

    pub fn telemetry(&self) -> PoolTelemetry {
        self.telemetry
    }

    pub fn completed_tasks(&self) -> &BTreeSet<u64> {
        &self.completed_tasks
    }

    pub fn register_worker(
        &mut self,
        worker_id: u32,
        affinity_mask: CoreAffinityMask,
        budget: PriorityBudget,
        deque_capacity: usize,
    ) -> Result<(), AudioPoolSpecError> {
        if self.workers.contains_key(&worker_id) {
            return Err(AudioPoolSpecError::DuplicateWorkerId { worker_id });
        }
        let core_kind = match self.topology.classify_mask(affinity_mask) {
            Some(kind) => kind,
            None => {
                return Err(AudioPoolSpecError::AffinityMismatch {
                    task_id: 0,
                    worker_id,
                });
            }
        };
        if budget.quantum_us() != self.quantum.quantum_duration_us() {
            return Err(AudioPoolSpecError::InvalidPriorityBudget {
                budget_us: budget.effective_limit_us(),
                quantum_us: self.quantum.quantum_duration_us(),
            });
        }
        let deque = ChaseLevDeque::new(deque_capacity)?;
        let is_isolated = self.topology.is_isolated_mask(affinity_mask);
        self.workers.insert(
            worker_id,
            AudioWorkerSpec {
                worker_id,
                core_kind,
                affinity_mask,
                is_isolated,
                budget,
                deque,
                state: WorkerState::Active,
                steal_attempts_this_quantum: 0,
                victim_cooldown_remaining: 0,
                executed_tasks: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn analyze_critical_path(
        &mut self,
        tasks: &mut BTreeMap<u64, AudioTask>,
    ) -> Result<CriticalPathReport, AudioPoolSpecError> {
        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut dependents: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (&task_id, task) in tasks.iter() {
            indegree.entry(task_id).or_insert(0);
            dependents.entry(task_id).or_default();
            for &dep_id in &task.dependencies {
                if !tasks.contains_key(&dep_id) && !self.completed_tasks.contains(&dep_id) {
                    return Err(AudioPoolSpecError::MissingDependency {
                        task_id,
                        dependency_id: dep_id,
                    });
                }
                if tasks.contains_key(&dep_id) {
                    if let Some(deg) = indegree.get_mut(&task_id) {
                        *deg += 1;
                    }
                    dependents.entry(dep_id).or_default().push(task_id);
                }
            }
        }

        let mut ready: BTreeSet<u64> = indegree
            .iter()
            .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
            .collect();
        let mut topo = Vec::with_capacity(tasks.len());

        while let Some(&next_id) = ready.iter().next() {
            ready.remove(&next_id);
            topo.push(next_id);
            if let Some(children) = dependents.get(&next_id) {
                for &child_id in children {
                    if let Some(deg) = indegree.get_mut(&child_id) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(child_id);
                        }
                    }
                }
            }
        }

        if topo.len() != tasks.len() {
            let involved_tasks: Vec<u64> = indegree
                .into_iter()
                .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
                .collect();
            return Err(AudioPoolSpecError::DependencyCycleDetected { involved_tasks });
        }

        let mut dist_to_sink: BTreeMap<u64, u64> = BTreeMap::new();
        let mut next_on_critical: BTreeMap<u64, Option<u64>> = BTreeMap::new();
        for &task_id in topo.iter().rev() {
            let cost = tasks
                .get(&task_id)
                .map(|t| t.estimated_cost_us)
                .unwrap_or(0);
            let mut best_child_weight = 0_u64;
            let mut best_child_id = None;
            if let Some(children) = dependents.get(&task_id) {
                for &child_id in children {
                    let child_weight = dist_to_sink.get(&child_id).copied().unwrap_or(0);
                    if child_weight > best_child_weight {
                        best_child_weight = child_weight;
                        best_child_id = Some(child_id);
                    }
                }
            }
            let total_weight = cost.saturating_add(best_child_weight);
            dist_to_sink.insert(task_id, total_weight);
            next_on_critical.insert(task_id, best_child_id);
            if let Some(task) = tasks.get_mut(&task_id) {
                task.critical_path_weight_us = total_weight;
            }
        }

        let mut critical_start: Option<u64> = None;
        let mut critical_duration = 0_u64;
        for (&task_id, &weight) in &dist_to_sink {
            if weight > critical_duration {
                critical_duration = weight;
                critical_start = Some(task_id);
            }
        }

        let mut critical_path_tasks = BTreeSet::new();
        let mut cursor = critical_start;
        while let Some(curr_id) = cursor {
            critical_path_tasks.insert(curr_id);
            if let Some(task) = tasks.get_mut(&curr_id) {
                task.is_critical_path = true;
                if task.affinity != AffinityRequirement::EfficiencyOnly {
                    task.effective_priority = TaskPriorityClass::CriticalPath;
                    task.affinity = AffinityRequirement::PerformanceOnly;
                    task.pcore_pinned = true;
                }
            }
            cursor = next_on_critical.get(&curr_id).copied().flatten();
        }

        let mut promoted_dependencies = BTreeSet::new();
        let mut stack: Vec<u64> = tasks
            .iter()
            .filter_map(|(&id, t)| {
                if t.effective_priority >= TaskPriorityClass::HighRealtime {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        let mut visited = BTreeSet::new();

        while let Some(curr_id) = stack.pop() {
            if !visited.insert(curr_id) {
                continue;
            }
            let deps: Vec<u64> = tasks
                .get(&curr_id)
                .map(|t| t.dependencies.iter().copied().collect())
                .unwrap_or_default();
            for dep_id in deps {
                if let Some(dep_task) = tasks.get_mut(&dep_id) {
                    if dep_task.effective_priority < TaskPriorityClass::HighRealtime {
                        dep_task.effective_priority = TaskPriorityClass::HighRealtime;
                        dep_task.affinity = AffinityRequirement::PerformanceOnly;
                        dep_task.pcore_pinned = true;
                        promoted_dependencies.insert(dep_id);
                        self.telemetry.total_priority_inheritances =
                            self.telemetry.total_priority_inheritances.saturating_add(1);
                    }
                    stack.push(dep_id);
                }
            }
        }

        Ok(CriticalPathReport {
            topological_order: topo,
            critical_path_tasks,
            critical_path_duration_us: critical_duration,
            promoted_dependencies,
        })
    }

    pub fn dispatch_batch(
        &mut self,
        incoming_tasks: Vec<AudioTask>,
    ) -> Result<CriticalPathReport, AudioPoolSpecError> {
        let mut task_map = BTreeMap::new();
        for task in incoming_tasks {
            let task_id = task.task_id;
            if task_map.insert(task_id, task).is_some() {
                return Err(AudioPoolSpecError::DuplicateTaskId { task_id });
            }
        }

        let report = self.analyze_critical_path(&mut task_map)?;
        let mut ordered: Vec<AudioTask> = task_map.into_values().collect();
        ordered.sort_by(|a, b| {
            b.effective_priority
                .cmp(&a.effective_priority)
                .then_with(|| b.critical_path_weight_us.cmp(&a.critical_path_weight_us))
                .then_with(|| b.wait_quanta.cmp(&a.wait_quanta))
                .then_with(|| a.task_id.cmp(&b.task_id))
        });

        for task in ordered {
            let worker_id = self.select_worker_for_task(&task)?;
            let cost = task.estimated_cost_us;
            let worker = match self.workers.get_mut(&worker_id) {
                Some(w) => w,
                None => return Err(AudioPoolSpecError::WorkerNotFound { worker_id }),
            };
            worker.deque.push_bottom(worker_id, task)?;
            worker.budget.reserve(cost);
            worker.state = WorkerState::Active;
            self.telemetry.total_dispatched = self.telemetry.total_dispatched.saturating_add(1);
        }

        self.evaluate_health();
        Ok(report)
    }

    fn worker_matches_affinity(worker: &AudioWorkerSpec, affinity: AffinityRequirement) -> bool {
        match affinity {
            AffinityRequirement::PerformanceOnly => worker.core_kind == CoreKind::Performance,
            AffinityRequirement::EfficiencyOnly => worker.core_kind == CoreKind::Efficiency,
            AffinityRequirement::PreferPerformance | AffinityRequirement::AnyCore => true,
        }
    }

    fn select_worker_for_task(&self, task: &AudioTask) -> Result<u32, AudioPoolSpecError> {
        let mut best_worker: Option<(u8, u8, u64, usize, u32)> = None;
        for (&worker_id, worker) in &self.workers {
            if !Self::worker_matches_affinity(worker, task.affinity) {
                continue;
            }
            if !worker.budget.can_accommodate(task.estimated_cost_us) {
                continue;
            }
            if worker.deque.len() >= worker.deque.capacity() {
                continue;
            }
            let tier_penalty = match task.affinity {
                AffinityRequirement::PreferPerformance => {
                    if worker.core_kind == CoreKind::Performance {
                        0
                    } else {
                        1
                    }
                }
                _ => 0,
            };
            let hint_penalty = match task.preferred_worker {
                Some(pref) if pref == worker_id => 0,
                _ => 1,
            };
            let load = worker.queued_load_us();
            let depth = worker.queue_depth();
            let candidate = (tier_penalty, hint_penalty, load, depth, worker_id);
            match best_worker {
                None => best_worker = Some(candidate),
                Some(current) if candidate < current => best_worker = Some(candidate),
                _ => {}
            }
        }
        match best_worker {
            Some((_, _, _, _, worker_id)) => Ok(worker_id),
            None => Err(AudioPoolSpecError::NoEligibleWorker {
                task_id: task.task_id,
            }),
        }
    }

    pub fn should_trigger_steal(
        &self,
        thief_id: u32,
        victim_id: u32,
    ) -> Result<bool, AudioPoolSpecError> {
        if thief_id == victim_id {
            return Err(AudioPoolSpecError::SelfStealForbidden {
                worker_id: thief_id,
            });
        }
        let thief = match self.workers.get(&thief_id) {
            Some(w) => w,
            None => {
                return Err(AudioPoolSpecError::WorkerNotFound {
                    worker_id: thief_id,
                });
            }
        };
        let victim = match self.workers.get(&victim_id) {
            Some(w) => w,
            None => {
                return Err(AudioPoolSpecError::WorkerNotFound {
                    worker_id: victim_id,
                });
            }
        };
        if victim.victim_cooldown_remaining > 0 {
            return Ok(false);
        }
        if victim.queue_depth() < self.steal_policy.min_victim_depth {
            return Ok(false);
        }
        let victim_load = victim.queued_load_us();
        let thief_load = thief.queued_load_us();
        if victim_load.saturating_sub(thief_load) < self.steal_policy.min_load_delta_us {
            return Ok(false);
        }
        if thief_load == 0 {
            return Ok(victim_load >= self.steal_policy.min_load_delta_us);
        }
        let lhs = victim_load.saturating_mul(BPS_SCALE);
        let rhs = thief_load.saturating_mul(u64::from(self.steal_policy.imbalance_ratio_bps));
        Ok(lhs >= rhs)
    }

    pub fn attempt_steal(
        &mut self,
        thief_id: u32,
        victim_id: u32,
        simulate_cas_contention: bool,
    ) -> Result<StealAuditRecord, AudioPoolSpecError> {
        if thief_id == victim_id {
            return Err(AudioPoolSpecError::SelfStealForbidden {
                worker_id: thief_id,
            });
        }
        if !self.workers.contains_key(&thief_id) {
            return Err(AudioPoolSpecError::WorkerNotFound {
                worker_id: thief_id,
            });
        }
        if !self.workers.contains_key(&victim_id) {
            return Err(AudioPoolSpecError::WorkerNotFound {
                worker_id: victim_id,
            });
        }

        self.round_counter = self.round_counter.saturating_add(1);
        let round = self.round_counter;

        let thief_exhausted = self
            .workers
            .get(&thief_id)
            .map(|w| {
                w.steal_attempts_this_quantum >= self.steal_policy.max_steal_attempts_per_quantum
            })
            .unwrap_or(false);
        if thief_exhausted {
            if let Some(thief) = self.workers.get_mut(&thief_id) {
                thief.state = WorkerState::Parked;
            }
            self.recount_parked_workers();
            let record = StealAuditRecord {
                round,
                thief_worker_id: thief_id,
                victim_worker_id: victim_id,
                stolen_task_id: None,
                decision: StealDecision::ThiefParkedByGuard,
            };
            self.audit_log.push(record.clone());
            return Ok(record);
        }

        if let Some(thief) = self.workers.get_mut(&thief_id) {
            thief.state = WorkerState::Stealing;
            thief.steal_attempts_this_quantum = thief.steal_attempts_this_quantum.saturating_add(1);
        }

        if !self.should_trigger_steal(thief_id, victim_id)? {
            let record = StealAuditRecord {
                round,
                thief_worker_id: thief_id,
                victim_worker_id: victim_id,
                stolen_task_id: None,
                decision: StealDecision::ThresholdNotMet,
            };
            self.audit_log.push(record.clone());
            return Ok(record);
        }

        let thief_kind = self
            .workers
            .get(&thief_id)
            .map(|w| w.core_kind)
            .unwrap_or(CoreKind::Efficiency);
        let victim_kind = self
            .workers
            .get(&victim_id)
            .map(|w| w.core_kind)
            .unwrap_or(CoreKind::Performance);

        if thief_kind == CoreKind::Efficiency
            && victim_kind == CoreKind::Performance
            && !self.steal_policy.allow_efficiency_steal_from_performance
        {
            self.telemetry.total_pinned_skips = self.telemetry.total_pinned_skips.saturating_add(1);
            let record = StealAuditRecord {
                round,
                thief_worker_id: thief_id,
                victim_worker_id: victim_id,
                stolen_task_id: None,
                decision: StealDecision::PinnedTaskSkipped,
            };
            self.audit_log.push(record.clone());
            return Ok(record);
        }

        let top_meta = self
            .workers
            .get(&victim_id)
            .and_then(|v| v.deque.peek_top())
            .map(|t| (t.pcore_pinned, t.estimated_cost_us));

        let (is_pinned, task_cost) = match top_meta {
            Some(meta) => meta,
            None => {
                let record = StealAuditRecord {
                    round,
                    thief_worker_id: thief_id,
                    victim_worker_id: victim_id,
                    stolen_task_id: None,
                    decision: StealDecision::ThresholdNotMet,
                };
                self.audit_log.push(record.clone());
                return Ok(record);
            }
        };

        if is_pinned && thief_kind == CoreKind::Efficiency {
            self.telemetry.total_pinned_skips = self.telemetry.total_pinned_skips.saturating_add(1);
            let record = StealAuditRecord {
                round,
                thief_worker_id: thief_id,
                victim_worker_id: victim_id,
                stolen_task_id: None,
                decision: StealDecision::PinnedTaskSkipped,
            };
            self.audit_log.push(record.clone());
            return Ok(record);
        }

        let thief_can_fit = self
            .workers
            .get(&thief_id)
            .map(|w| w.budget.can_accommodate(task_cost) && w.deque.len() < w.deque.capacity())
            .unwrap_or(false);
        if !thief_can_fit {
            let record = StealAuditRecord {
                round,
                thief_worker_id: thief_id,
                victim_worker_id: victim_id,
                stolen_task_id: None,
                decision: StealDecision::BudgetInsufficient,
            };
            self.audit_log.push(record.clone());
            return Ok(record);
        }

        let outcome = match self.workers.get_mut(&victim_id) {
            Some(victim) => victim.deque.steal_top(simulate_cas_contention),
            None => StealOutcome::Empty,
        };

        match outcome {
            StealOutcome::Success(task) => {
                let stolen_id = task.task_id;
                let cost = task.estimated_cost_us;
                if let Some(victim) = self.workers.get_mut(&victim_id) {
                    victim.budget.release(cost);
                    victim.victim_cooldown_remaining = self.steal_policy.victim_cooldown_rounds;
                }
                if let Some(thief) = self.workers.get_mut(&thief_id) {
                    thief.deque.push_bottom(thief_id, task)?;
                    thief.budget.reserve(cost);
                    thief.state = WorkerState::Active;
                }
                self.telemetry.total_steals_succeeded =
                    self.telemetry.total_steals_succeeded.saturating_add(1);
                let record = StealAuditRecord {
                    round,
                    thief_worker_id: thief_id,
                    victim_worker_id: victim_id,
                    stolen_task_id: Some(stolen_id),
                    decision: StealDecision::Stolen,
                };
                self.audit_log.push(record.clone());
                self.evaluate_health();
                Ok(record)
            }
            StealOutcome::Aborted => {
                self.telemetry.total_steals_aborted =
                    self.telemetry.total_steals_aborted.saturating_add(1);
                let record = StealAuditRecord {
                    round,
                    thief_worker_id: thief_id,
                    victim_worker_id: victim_id,
                    stolen_task_id: None,
                    decision: StealDecision::ContentionAborted,
                };
                self.audit_log.push(record.clone());
                Ok(record)
            }
            StealOutcome::Empty => {
                let record = StealAuditRecord {
                    round,
                    thief_worker_id: thief_id,
                    victim_worker_id: victim_id,
                    stolen_task_id: None,
                    decision: StealDecision::ThresholdNotMet,
                };
                self.audit_log.push(record.clone());
                Ok(record)
            }
        }
    }

    pub fn rebalance_round(&mut self) -> Vec<StealAuditRecord> {
        let mut records = Vec::new();
        let worker_ids: Vec<u32> = self.workers.keys().copied().collect();

        for thief_id in &worker_ids {
            let is_parked = self
                .workers
                .get(thief_id)
                .map(|w| w.state == WorkerState::Parked)
                .unwrap_or(true);
            if is_parked {
                continue;
            }
            for _ in 0..self.steal_policy.max_steal_batch {
                let mut best_victim: Option<(u64, u32)> = None;
                for &candidate_victim in &worker_ids {
                    if candidate_victim == *thief_id {
                        continue;
                    }
                    if let Ok(true) = self.should_trigger_steal(*thief_id, candidate_victim) {
                        let v_load = self
                            .workers
                            .get(&candidate_victim)
                            .map(AudioWorkerSpec::queued_load_us)
                            .unwrap_or(0);
                        match best_victim {
                            None => best_victim = Some((v_load, candidate_victim)),
                            Some((curr_load, _)) if v_load > curr_load => {
                                best_victim = Some((v_load, candidate_victim));
                            }
                            _ => {}
                        }
                    }
                }
                let Some((_, victim_id)) = best_victim else {
                    break;
                };
                match self.attempt_steal(*thief_id, victim_id, false) {
                    Ok(rec) => {
                        let keep_going = rec.decision == StealDecision::Stolen;
                        records.push(rec);
                        if !keep_going {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }

        for worker in self.workers.values_mut() {
            worker.victim_cooldown_remaining = worker.victim_cooldown_remaining.saturating_sub(1);
        }
        self.evaluate_health();
        records
    }

    pub fn apply_starvation_aging(&mut self) -> u64 {
        let threshold = self.steal_policy.starvation_age_threshold_quanta;
        let mut promoted = 0_u64;
        for worker in self.workers.values_mut() {
            for task in worker.deque.iter_mut_slots() {
                task.wait_quanta = task.wait_quanta.saturating_add(1);
                if task.wait_quanta >= threshold {
                    let next_prio = task.effective_priority.promote_for_aging();
                    if next_prio != task.effective_priority {
                        task.effective_priority = next_prio;
                        promoted = promoted.saturating_add(1);
                    }
                }
            }
        }
        self.telemetry.total_aging_promotions = self
            .telemetry
            .total_aging_promotions
            .saturating_add(promoted);
        self.evaluate_health();
        promoted
    }

    pub fn execute_next_on_worker(
        &mut self,
        worker_id: u32,
    ) -> Result<Option<u64>, AudioPoolSpecError> {
        let worker = match self.workers.get_mut(&worker_id) {
            Some(w) => w,
            None => return Err(AudioPoolSpecError::WorkerNotFound { worker_id }),
        };
        let Some(task) = worker.deque.pop_bottom() else {
            return Ok(None);
        };
        let task_id = task.task_id;
        worker.executed_tasks.push(task_id);
        self.completed_tasks.insert(task_id);
        self.telemetry.total_executed = self.telemetry.total_executed.saturating_add(1);
        self.evaluate_health();
        Ok(Some(task_id))
    }

    pub fn evaluate_health(&mut self) -> PoolHealthStatus {
        let mut budget_risk = false;
        let mut starvation_warn = false;
        let threshold = self.steal_policy.starvation_age_threshold_quanta;

        for worker in self.workers.values() {
            if worker.budget.utilization_bps() >= BUDGET_WARNING_BPS {
                budget_risk = true;
            }
            for task in worker.deque.iter_snapshot() {
                if task.wait_quanta >= threshold {
                    starvation_warn = true;
                }
            }
        }

        let mut imbalanced = false;
        let ids: Vec<u32> = self.workers.keys().copied().collect();
        'outer: for &thief_id in &ids {
            for &victim_id in &ids {
                if thief_id == victim_id {
                    continue;
                }
                if let Ok(true) = self.should_trigger_steal(thief_id, victim_id) {
                    imbalanced = true;
                    break 'outer;
                }
            }
        }

        let status = if budget_risk {
            PoolHealthStatus::BudgetOverrunRisk
        } else if starvation_warn {
            PoolHealthStatus::StarvationWarning
        } else if imbalanced {
            PoolHealthStatus::Imbalanced
        } else {
            PoolHealthStatus::Healthy
        };
        self.telemetry.health_status = status;
        status
    }

    pub fn reset_quantum(&mut self) {
        for worker in self.workers.values_mut() {
            worker.budget.reset_quantum();
            worker.steal_attempts_this_quantum = 0;
            worker.victim_cooldown_remaining = 0;
            worker.state = WorkerState::Active;
        }
        self.recount_parked_workers();
        self.evaluate_health();
    }

    fn recount_parked_workers(&mut self) {
        let count = self
            .workers
            .values()
            .filter(|w| w.state == WorkerState::Parked)
            .count() as u32;
        self.telemetry.parked_workers = count;
    }
}

#[cfg(test)]
mod tests;
