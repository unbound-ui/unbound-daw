use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadPoolError {
    InvalidWorkerCount(u32),
    InvalidBudgetMicros(u64),
    InvalidTaskCount(u32),
    InvalidDeadlineRatio(u32),
    EmptyPluginId,
    EmptyBatch,
    DuplicatePluginId(String),
    PluginNotRegistered(String),
    PoolExhausted {
        requested: u32,
        available: u32,
    },
    UnknownBatch(u64),
    UnknownTaskIndex {
        batch_id: u64,
        task_index: u32,
    },
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
    ReserveExceedsBlock {
        reserve_micros: u64,
        block_micros: u64,
    },
}

impl fmt::Display for ThreadPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWorkerCount(count) => {
                write!(f, "工作线程数量无效：{}，必须大于 0", count)
            }
            Self::InvalidBudgetMicros(micros) => {
                write!(f, "实时预算微秒数无效：{}，必须大于 0", micros)
            }
            Self::InvalidTaskCount(count) => {
                write!(f, "任务数量无效：{}，超出允许范围", count)
            }
            Self::InvalidDeadlineRatio(ratio) => {
                write!(
                    f,
                    "截止预算比例无效：{}，必须在 1 至 1000 千分比之间",
                    ratio
                )
            }
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::EmptyBatch => write!(f, "任务批次不能为空"),
            Self::DuplicatePluginId(plugin_id) => {
                write!(f, "插件标识已注册：{}", plugin_id)
            }
            Self::PluginNotRegistered(plugin_id) => {
                write!(f, "插件未注册：{}", plugin_id)
            }
            Self::PoolExhausted {
                requested,
                available,
            } => {
                write!(
                    f,
                    "线程池可用工作线程不足：请求 {}，当前可用 {}",
                    requested, available
                )
            }
            Self::UnknownBatch(batch_id) => write!(f, "未找到派发批次：{}", batch_id),
            Self::UnknownTaskIndex {
                batch_id,
                task_index,
            } => {
                write!(f, "批次 {} 中不存在任务索引：{}", batch_id, task_index)
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法任务状态迁移：{} -> {}", from, to)
            }
            Self::ReserveExceedsBlock {
                reserve_micros,
                block_micros,
            } => {
                write!(
                    f,
                    "预留安全时间 {} 微秒超过或等于音频块时长 {} 微秒",
                    reserve_micros, block_micros
                )
            }
        }
    }
}

impl std::error::Error for ThreadPoolError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackPolicy {
    SerialInline,
    SkipOptionalAndSerial,
    BypassPlugin,
    HoldPreviousBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkerPriority {
    RealtimeAudio,
    ElevatedDsp,
    NormalDsp,
    BackgroundHelper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskStatus {
    Queued,
    Dispatched,
    Completed,
    TimedOut,
    FallenBack,
    Cancelled,
}

impl TaskStatus {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Queued => "排队中",
            Self::Dispatched => "已派发",
            Self::Completed => "已完成",
            Self::TimedOut => "已超时",
            Self::FallenBack => "已回退",
            Self::Cancelled => "已取消",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::TimedOut | Self::FallenBack | Self::Cancelled
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BudgetTier {
    HardRealtime,
    Standard,
    SafeMargin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolConfig {
    pub max_workers: u32,
    pub block_duration_micros: u64,
    pub budget_ratio_permille: u32,
    pub reserve_micros: u64,
    pub min_parallel_tasks: u32,
    pub max_tasks_per_request: u32,
    pub default_fallback: FallbackPolicy,
}

impl PoolConfig {
    pub fn validate(&self) -> Result<(), ThreadPoolError> {
        if self.max_workers == 0 {
            return Err(ThreadPoolError::InvalidWorkerCount(self.max_workers));
        }
        if self.block_duration_micros == 0 {
            return Err(ThreadPoolError::InvalidBudgetMicros(
                self.block_duration_micros,
            ));
        }
        if self.budget_ratio_permille == 0 || self.budget_ratio_permille > 1000 {
            return Err(ThreadPoolError::InvalidDeadlineRatio(
                self.budget_ratio_permille,
            ));
        }
        if self.reserve_micros >= self.block_duration_micros {
            return Err(ThreadPoolError::ReserveExceedsBlock {
                reserve_micros: self.reserve_micros,
                block_micros: self.block_duration_micros,
            });
        }
        if self.max_tasks_per_request == 0 || self.min_parallel_tasks > self.max_tasks_per_request {
            return Err(ThreadPoolError::InvalidTaskCount(
                self.max_tasks_per_request,
            ));
        }
        Ok(())
    }

    pub fn effective_budget_micros(&self) -> u64 {
        let usable = self
            .block_duration_micros
            .saturating_sub(self.reserve_micros);
        let scaled = usable.saturating_mul(u64::from(self.budget_ratio_permille)) / 1000;
        scaled.max(1)
    }

    pub fn budget_tier(&self) -> BudgetTier {
        if self.block_duration_micros <= 1_500 {
            BudgetTier::HardRealtime
        } else if self.block_duration_micros <= 6_000 {
            BudgetTier::Standard
        } else {
            BudgetTier::SafeMargin
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPoolProfile {
    pub plugin_id: String,
    pub display_name: String,
    pub preferred_workers: u32,
    pub max_tasks: u32,
    pub priority: WorkerPriority,
    pub allow_serial_fallback: bool,
    pub optional_task_indices: BTreeSet<u32>,
}

impl PluginPoolProfile {
    pub fn validate(&self) -> Result<(), ThreadPoolError> {
        if self.plugin_id.trim().is_empty() {
            return Err(ThreadPoolError::EmptyPluginId);
        }
        if self.preferred_workers == 0 {
            return Err(ThreadPoolError::InvalidWorkerCount(self.preferred_workers));
        }
        if self.max_tasks == 0 {
            return Err(ThreadPoolError::InvalidTaskCount(self.max_tasks));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRecord {
    pub task_index: u32,
    pub worker_id: Option<u32>,
    pub status: TaskStatus,
    pub estimated_micros: u64,
    pub elapsed_micros: Option<u64>,
    pub is_optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchBatch {
    pub batch_id: u64,
    pub plugin_id: String,
    pub block_index: u64,
    pub budget_micros: u64,
    pub assigned_workers: BTreeSet<u32>,
    pub tasks: BTreeMap<u32, TaskRecord>,
    pub fallback_used: Option<FallbackPolicy>,
    pub completed_at_micros: Option<u64>,
    pub overrun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackEvent {
    pub batch_id: u64,
    pub plugin_id: String,
    pub block_index: u64,
    pub policy: FallbackPolicy,
    pub elapsed_micros: u64,
    pub budget_micros: u64,
    pub unfinished_tasks: u32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolSnapshot {
    pub registered_plugins: u32,
    pub active_batches: u32,
    pub busy_workers: u32,
    pub idle_workers: u32,
    pub total_dispatched_tasks: u64,
    pub total_completed_tasks: u64,
    pub total_timed_out_tasks: u64,
    pub total_fallback_events: u64,
}

#[derive(Debug, Clone)]
pub struct ClapThreadPoolScheduler {
    config: PoolConfig,
    plugins: BTreeMap<String, PluginPoolProfile>,
    batches: BTreeMap<u64, DispatchBatch>,
    busy_workers: BTreeSet<u32>,
    fallback_history: Vec<FallbackEvent>,
    next_batch_id: u64,
    total_dispatched_tasks: u64,
    total_completed_tasks: u64,
    total_timed_out_tasks: u64,
}

impl ClapThreadPoolScheduler {
    pub fn new(config: PoolConfig) -> Result<Self, ThreadPoolError> {
        config.validate()?;
        Ok(Self {
            config,
            plugins: BTreeMap::new(),
            batches: BTreeMap::new(),
            busy_workers: BTreeSet::new(),
            fallback_history: Vec::new(),
            next_batch_id: 1,
            total_dispatched_tasks: 0,
            total_completed_tasks: 0,
            total_timed_out_tasks: 0,
        })
    }

    pub fn config(&self) -> &PoolConfig {
        &self.config
    }

    pub fn register_plugin(&mut self, profile: PluginPoolProfile) -> Result<(), ThreadPoolError> {
        profile.validate()?;
        if profile.max_tasks > self.config.max_tasks_per_request {
            return Err(ThreadPoolError::InvalidTaskCount(profile.max_tasks));
        }
        if self.plugins.contains_key(&profile.plugin_id) {
            return Err(ThreadPoolError::DuplicatePluginId(profile.plugin_id));
        }
        self.plugins.insert(profile.plugin_id.clone(), profile);
        Ok(())
    }

    pub fn unregister_plugin(
        &mut self,
        plugin_id: &str,
    ) -> Result<PluginPoolProfile, ThreadPoolError> {
        let Some(removed) = self.plugins.remove(plugin_id) else {
            return Err(ThreadPoolError::PluginNotRegistered(plugin_id.to_owned()));
        };
        Ok(removed)
    }

    pub fn plugin_profile(&self, plugin_id: &str) -> Option<&PluginPoolProfile> {
        self.plugins.get(plugin_id)
    }

    pub fn batch(&self, batch_id: u64) -> Option<&DispatchBatch> {
        self.batches.get(&batch_id)
    }

    pub fn fallback_history(&self) -> &[FallbackEvent] {
        &self.fallback_history
    }

    pub fn available_worker_count(&self) -> u32 {
        self.config
            .max_workers
            .saturating_sub(self.busy_workers.len() as u32)
    }

    fn collect_idle_workers(&self, wanted: u32) -> Vec<u32> {
        let mut selected = Vec::new();
        for worker_id in 0..self.config.max_workers {
            if !self.busy_workers.contains(&worker_id) {
                selected.push(worker_id);
                if selected.len() as u32 >= wanted {
                    break;
                }
            }
        }
        selected
    }

    pub fn request_exec(
        &mut self,
        plugin_id: &str,
        block_index: u64,
        task_estimates_micros: &[u64],
    ) -> Result<u64, ThreadPoolError> {
        if task_estimates_micros.is_empty() {
            return Err(ThreadPoolError::EmptyBatch);
        }
        let Some(profile) = self.plugins.get(plugin_id).cloned() else {
            return Err(ThreadPoolError::PluginNotRegistered(plugin_id.to_owned()));
        };
        let task_count = task_estimates_micros.len() as u32;
        if task_count > profile.max_tasks || task_count > self.config.max_tasks_per_request {
            return Err(ThreadPoolError::InvalidTaskCount(task_count));
        }

        let budget_micros = self.config.effective_budget_micros();
        let wanted_workers = task_count.min(profile.preferred_workers);
        let idle = self.collect_idle_workers(wanted_workers);
        let batch_id = self.next_batch_id;
        self.next_batch_id = self.next_batch_id.saturating_add(1);

        let mut tasks = BTreeMap::new();
        let mut assigned_workers = BTreeSet::new();
        let mut fallback_used = None;

        if task_count < self.config.min_parallel_tasks {
            fallback_used = Some(FallbackPolicy::SerialInline);
            for (idx, estimate) in task_estimates_micros.iter().enumerate() {
                let task_index = idx as u32;
                let is_optional = profile.optional_task_indices.contains(&task_index);
                tasks.insert(
                    task_index,
                    TaskRecord {
                        task_index,
                        worker_id: None,
                        status: TaskStatus::FallenBack,
                        estimated_micros: *estimate,
                        elapsed_micros: None,
                        is_optional,
                    },
                );
            }
            self.fallback_history.push(FallbackEvent {
                batch_id,
                plugin_id: profile.plugin_id.clone(),
                block_index,
                policy: FallbackPolicy::SerialInline,
                elapsed_micros: 0,
                budget_micros,
                unfinished_tasks: task_count,
                reason: String::from("任务数低于并行阈值，改用音频线程串行内联执行"),
            });
        } else if idle.is_empty() {
            if !profile.allow_serial_fallback {
                return Err(ThreadPoolError::PoolExhausted {
                    requested: wanted_workers,
                    available: 0,
                });
            }
            let policy = self.config.default_fallback;
            fallback_used = Some(policy);
            for (idx, estimate) in task_estimates_micros.iter().enumerate() {
                let task_index = idx as u32;
                let is_optional = profile.optional_task_indices.contains(&task_index);
                let status =
                    if matches!(policy, FallbackPolicy::SkipOptionalAndSerial) && is_optional {
                        TaskStatus::Cancelled
                    } else {
                        TaskStatus::FallenBack
                    };
                tasks.insert(
                    task_index,
                    TaskRecord {
                        task_index,
                        worker_id: None,
                        status,
                        estimated_micros: *estimate,
                        elapsed_micros: None,
                        is_optional,
                    },
                );
            }
            self.fallback_history.push(FallbackEvent {
                batch_id,
                plugin_id: profile.plugin_id.clone(),
                block_index,
                policy,
                elapsed_micros: 0,
                budget_micros,
                unfinished_tasks: task_count,
                reason: String::from("线程池无空闲工作线程，触发实时安全回退策略"),
            });
        } else {
            for worker_id in &idle {
                self.busy_workers.insert(*worker_id);
                assigned_workers.insert(*worker_id);
            }
            for (idx, estimate) in task_estimates_micros.iter().enumerate() {
                let task_index = idx as u32;
                let worker_id = idle[idx % idle.len()];
                let is_optional = profile.optional_task_indices.contains(&task_index);
                tasks.insert(
                    task_index,
                    TaskRecord {
                        task_index,
                        worker_id: Some(worker_id),
                        status: TaskStatus::Dispatched,
                        estimated_micros: *estimate,
                        elapsed_micros: None,
                        is_optional,
                    },
                );
                self.total_dispatched_tasks = self.total_dispatched_tasks.saturating_add(1);
            }
        }

        self.batches.insert(
            batch_id,
            DispatchBatch {
                batch_id,
                plugin_id: profile.plugin_id,
                block_index,
                budget_micros,
                assigned_workers,
                tasks,
                fallback_used,
                completed_at_micros: None,
                overrun: false,
            },
        );
        Ok(batch_id)
    }

    pub fn is_over_budget(
        &self,
        batch_id: u64,
        elapsed_micros: u64,
    ) -> Result<bool, ThreadPoolError> {
        let Some(batch) = self.batches.get(&batch_id) else {
            return Err(ThreadPoolError::UnknownBatch(batch_id));
        };
        Ok(elapsed_micros > batch.budget_micros)
    }

    pub fn record_task_completion(
        &mut self,
        batch_id: u64,
        task_index: u32,
        elapsed_micros: u64,
    ) -> Result<TaskStatus, ThreadPoolError> {
        let Some(batch) = self.batches.get_mut(&batch_id) else {
            return Err(ThreadPoolError::UnknownBatch(batch_id));
        };
        let budget_micros = batch.budget_micros;
        let Some(task) = batch.tasks.get_mut(&task_index) else {
            return Err(ThreadPoolError::UnknownTaskIndex {
                batch_id,
                task_index,
            });
        };
        if task.status.is_terminal() {
            return Err(ThreadPoolError::InvalidStateTransition {
                from: task.status.as_label(),
                to: TaskStatus::Completed.as_label(),
            });
        }
        task.elapsed_micros = Some(elapsed_micros);
        if elapsed_micros > budget_micros {
            task.status = TaskStatus::TimedOut;
            batch.overrun = true;
            self.total_timed_out_tasks = self.total_timed_out_tasks.saturating_add(1);
        } else {
            task.status = TaskStatus::Completed;
            self.total_completed_tasks = self.total_completed_tasks.saturating_add(1);
        }
        Ok(task.status)
    }

    pub fn enforce_deadline(
        &mut self,
        batch_id: u64,
        now_micros: u64,
        policy_override: Option<FallbackPolicy>,
    ) -> Result<Vec<u32>, ThreadPoolError> {
        let default_policy = self.config.default_fallback;
        let Some(batch) = self.batches.get_mut(&batch_id) else {
            return Err(ThreadPoolError::UnknownBatch(batch_id));
        };
        if now_micros <= batch.budget_micros {
            return Ok(Vec::new());
        }
        let policy = policy_override.unwrap_or(default_policy);
        let mut affected = Vec::new();
        for (task_index, task) in &mut batch.tasks {
            if !task.status.is_terminal() {
                task.elapsed_micros = Some(now_micros);
                task.status = if matches!(policy, FallbackPolicy::SkipOptionalAndSerial)
                    && task.is_optional
                {
                    TaskStatus::Cancelled
                } else {
                    TaskStatus::FallenBack
                };
                affected.push(*task_index);
                self.total_timed_out_tasks = self.total_timed_out_tasks.saturating_add(1);
            }
        }
        if !affected.is_empty() {
            batch.overrun = true;
            batch.fallback_used = Some(policy);
            for worker_id in &batch.assigned_workers {
                self.busy_workers.remove(worker_id);
            }
            batch.assigned_workers.clear();
            self.fallback_history.push(FallbackEvent {
                batch_id: batch.batch_id,
                plugin_id: batch.plugin_id.clone(),
                block_index: batch.block_index,
                policy,
                elapsed_micros: now_micros,
                budget_micros: batch.budget_micros,
                unfinished_tasks: affected.len() as u32,
                reason: String::from("批次执行超出实时预算截止时间，强制回收工作线程并回退"),
            });
        }
        Ok(affected)
    }

    pub fn cancel_batch(&mut self, batch_id: u64) -> Result<u32, ThreadPoolError> {
        let Some(batch) = self.batches.get_mut(&batch_id) else {
            return Err(ThreadPoolError::UnknownBatch(batch_id));
        };
        let mut cancelled = 0u32;
        for task in batch.tasks.values_mut() {
            if !task.status.is_terminal() {
                task.status = TaskStatus::Cancelled;
                cancelled = cancelled.saturating_add(1);
            }
        }
        for worker_id in &batch.assigned_workers {
            self.busy_workers.remove(worker_id);
        }
        batch.assigned_workers.clear();
        Ok(cancelled)
    }

    pub fn finalize_batch(
        &mut self,
        batch_id: u64,
        finished_at_micros: u64,
    ) -> Result<bool, ThreadPoolError> {
        let Some(batch) = self.batches.get_mut(&batch_id) else {
            return Err(ThreadPoolError::UnknownBatch(batch_id));
        };
        for task in batch.tasks.values() {
            if !task.status.is_terminal() {
                return Err(ThreadPoolError::InvalidStateTransition {
                    from: task.status.as_label(),
                    to: TaskStatus::Completed.as_label(),
                });
            }
        }
        if finished_at_micros > batch.budget_micros {
            batch.overrun = true;
        }
        batch.completed_at_micros = Some(finished_at_micros);
        for worker_id in &batch.assigned_workers {
            self.busy_workers.remove(worker_id);
        }
        batch.assigned_workers.clear();
        Ok(!batch.overrun)
    }

    pub fn snapshot(&self) -> PoolSnapshot {
        let active_batches = self
            .batches
            .values()
            .filter(|batch| batch.completed_at_micros.is_none())
            .count() as u32;
        let busy_workers = self.busy_workers.len() as u32;
        PoolSnapshot {
            registered_plugins: self.plugins.len() as u32,
            active_batches,
            busy_workers,
            idle_workers: self.config.max_workers.saturating_sub(busy_workers),
            total_dispatched_tasks: self.total_dispatched_tasks,
            total_completed_tasks: self.total_completed_tasks,
            total_timed_out_tasks: self.total_timed_out_tasks,
            total_fallback_events: self.fallback_history.len() as u64,
        }
    }
}

#[cfg(test)]
mod tests;
