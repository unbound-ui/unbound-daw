#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const BATCH_STEM_QUEUE_EXTENSION_KEY: &str = "batch_stem_queue_v1";
pub const BATCH_STEM_QUEUE_SCHEMA_VERSION: u32 = 1;
pub const MAX_BATCH_STEM_SLOTS: usize = 32;
pub const MAX_DEPENDENCIES_PER_TASK: usize = 16;
pub const MAX_TASK_ATTEMPTS: u8 = 10;
pub const MAX_PROGRESS_BPS: u32 = 10_000;
pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 5] = [44_100, 48_000, 88_200, 96_000, 192_000];

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BatchStemQueueError {
    #[error("不支持的批量分轨队列架构版本：当前 {found}，要求 {required}")]
    UnsupportedSchemaVersion { found: u32, required: u32 },
    #[error("必填文本字段为空：{field}")]
    EmptyField { field: &'static str },
    #[error("任务标识必须为正整数，当前为 {task_id}")]
    InvalidTaskId { task_id: u64 },
    #[error("任务标识重复：{task_id}")]
    DuplicateTaskId { task_id: u64 },
    #[error("任务不存在：{task_id}")]
    TaskNotFound { task_id: u64 },
    #[error("任务槽位索引越界：索引 {slot_index}，容量 {capacity}")]
    SlotIndexOutOfBounds { slot_index: usize, capacity: usize },
    #[error("任务槽位 {slot_index} 已被任务 {existing_task_id} 占用")]
    SlotAlreadyOccupied {
        slot_index: usize,
        existing_task_id: u64,
    },
    #[error("批量分轨队列已满，最大槽位数为 {capacity}")]
    QueueFull { capacity: usize },
    #[error("任务 {task_id} 采样率非法：当前 {sample_rate_hz} 赫兹")]
    InvalidSampleRate { task_id: u64, sample_rate_hz: u32 },
    #[error("任务 {task_id} 渲染时长帧数必须大于零")]
    InvalidDurationFrames { task_id: u64 },
    #[error("任务 {task_id} 最大重试次数非法：当前 {max_attempts}，允许 [1, {limit}]")]
    InvalidMaxAttempts {
        task_id: u64,
        max_attempts: u8,
        limit: u8,
    },
    #[error("任务 {task_id} 依赖数量超出上限：当前 {found}，上限 {limit}")]
    TooManyDependencies {
        task_id: u64,
        found: usize,
        limit: usize,
    },
    #[error("任务 {task_id} 不能依赖自身")]
    SelfDependency { task_id: u64 },
    #[error("任务 {task_id} 存在重复依赖：{dependency_id}")]
    DuplicateDependency { task_id: u64, dependency_id: u64 },
    #[error("任务 {task_id} 依赖的前置任务 {dependency_id} 不存在")]
    MissingDependency { task_id: u64, dependency_id: u64 },
    #[error("检测到循环依赖，涉及任务：{cycle_task_ids:?}")]
    CyclicDependency { cycle_task_ids: Vec<u64> },
    #[error("任务 {task_id} 前置依赖 {dependency_id} 尚未完成，当前状态为 {status}")]
    DependencyNotCompleted {
        task_id: u64,
        dependency_id: u64,
        status: &'static str,
    },
    #[error("任务 {task_id} 无法从当前状态 {from} 切换至 {to}")]
    InvalidStateTransition {
        task_id: u64,
        from: &'static str,
        to: &'static str,
    },
    #[error("任务 {task_id} 重试次数已达上限：{attempts}/{max_attempts}")]
    RetryBudgetExhausted {
        task_id: u64,
        attempts: u8,
        max_attempts: u8,
    },
    #[error("任务 {task_id} 进度值非法：当前 {progress_bps}，允许 [0, {max_bps}]")]
    InvalidProgressBps {
        task_id: u64,
        progress_bps: u32,
        max_bps: u32,
    },
    #[error("槽位索引不一致：槽位 {slot_index} 内记录的任务 {task_id} 槽位为 {recorded_slot}")]
    SlotIndexMismatch {
        slot_index: usize,
        task_id: u64,
        recorded_slot: usize,
    },
    #[error("任务 {task_id} 尝试次数 {attempts} 超过最大允许次数 {max_attempts}")]
    AttemptCountOutOfRange {
        task_id: u64,
        attempts: u8,
        max_attempts: u8,
    },
    #[error("任务 {task_id} 状态 {status} 与进度值 {progress_bps} 不一致")]
    InconsistentTaskState {
        task_id: u64,
        status: &'static str,
        progress_bps: u32,
    },
    #[error("任务 {task_id} 仍被下游任务 {dependent_id} 依赖，无法移除")]
    TaskHasDependents { task_id: u64, dependent_id: u64 },
    #[error("队列 JSON 序列化失败：{detail}")]
    JsonSerialize { detail: String },
    #[error("队列 JSON 反序列化失败：{detail}")]
    JsonDeserialize { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StemOutputFormat {
    Wav24,
    Wav32Float,
    Flac24,
    Aiff24,
}

impl StemOutputFormat {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Wav24 => "WAV 24 位",
            Self::Wav32Float => "WAV 32 位浮点",
            Self::Flac24 => "FLAC 24 位",
            Self::Aiff24 => "AIFF 24 位",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Wav24 => 1,
            Self::Wav32Float => 2,
            Self::Flac24 => 3,
            Self::Aiff24 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StemPriority {
    Critical = 0,
    High = 1,
    Normal = 2,
    Low = 3,
}

impl StemPriority {
    pub const fn rank(self) -> u8 {
        match self {
            Self::Critical => 0,
            Self::High => 1,
            Self::Normal => 2,
            Self::Low => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StemTaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl StemTaskStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "等待中",
            Self::Running => "渲染中",
            Self::Completed => "已完成",
            Self::Failed => "失败",
            Self::Cancelled => "已取消",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Pending => 1,
            Self::Running => 2,
            Self::Completed => 3,
            Self::Failed => 4,
            Self::Cancelled => 5,
        }
    }

    pub const fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Running)
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BatchQueueStatus {
    Empty,
    Idle,
    Running,
    Completed,
    CompletedWithErrors,
    Cancelled,
}

impl BatchQueueStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空队列",
            Self::Idle => "待启动",
            Self::Running => "执行中",
            Self::Completed => "全部完成",
            Self::CompletedWithErrors => "完成但含失败或取消",
            Self::Cancelled => "全部取消",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StemTaskSpec {
    pub id: u64,
    pub stem_name: String,
    pub output_path: String,
    pub format: StemOutputFormat,
    pub sample_rate_hz: u32,
    pub duration_frames: u64,
    pub priority: StemPriority,
    pub max_attempts: u8,
    pub dependencies: Vec<u64>,
}

impl StemTaskSpec {
    pub fn validate(&self) -> Result<(), BatchStemQueueError> {
        if self.id == 0 {
            return Err(BatchStemQueueError::InvalidTaskId { task_id: self.id });
        }
        if self.stem_name.trim().is_empty() {
            return Err(BatchStemQueueError::EmptyField { field: "分轨名称" });
        }
        if self.output_path.trim().is_empty() {
            return Err(BatchStemQueueError::EmptyField { field: "输出路径" });
        }
        if !SUPPORTED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(BatchStemQueueError::InvalidSampleRate {
                task_id: self.id,
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.duration_frames == 0 {
            return Err(BatchStemQueueError::InvalidDurationFrames { task_id: self.id });
        }
        if self.max_attempts == 0 || self.max_attempts > MAX_TASK_ATTEMPTS {
            return Err(BatchStemQueueError::InvalidMaxAttempts {
                task_id: self.id,
                max_attempts: self.max_attempts,
                limit: MAX_TASK_ATTEMPTS,
            });
        }
        if self.dependencies.len() > MAX_DEPENDENCIES_PER_TASK {
            return Err(BatchStemQueueError::TooManyDependencies {
                task_id: self.id,
                found: self.dependencies.len(),
                limit: MAX_DEPENDENCIES_PER_TASK,
            });
        }
        let mut seen = BTreeSet::new();
        for &dep_id in &self.dependencies {
            if dep_id == 0 {
                return Err(BatchStemQueueError::InvalidTaskId { task_id: dep_id });
            }
            if dep_id == self.id {
                return Err(BatchStemQueueError::SelfDependency { task_id: self.id });
            }
            if !seen.insert(dep_id) {
                return Err(BatchStemQueueError::DuplicateDependency {
                    task_id: self.id,
                    dependency_id: dep_id,
                });
            }
        }
        Ok(())
    }

    pub fn normalized(mut self) -> Self {
        self.stem_name = self.stem_name.trim().to_string();
        self.output_path = self.output_path.trim().to_string();
        self.dependencies.sort_unstable();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StemRenderTask {
    pub slot_index: usize,
    pub spec: StemTaskSpec,
    pub status: StemTaskStatus,
    pub progress_bps: u32,
    pub attempts: u8,
    pub last_error: Option<String>,
    pub rendered_bytes: u64,
    pub completed_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchQueueProgressSummary {
    pub total_tasks: usize,
    pub pending_count: usize,
    pub running_count: usize,
    pub completed_count: usize,
    pub failed_count: usize,
    pub cancelled_count: usize,
    pub active_slots: usize,
    pub free_slots: usize,
    pub overall_progress_bps: u32,
    pub overall_progress_ratio: f64,
    pub total_duration_frames: u64,
    pub completed_duration_frames: u64,
    pub weighted_progress_bps: u32,
    pub total_rendered_bytes: u64,
    pub is_finished: bool,
    pub has_failures: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StemTaskDigest {
    pub task_id: u64,
    pub slot_index: usize,
    pub stem_name: String,
    pub status: StemTaskStatus,
    pub progress_bps: u32,
    pub attempts: u8,
    pub max_attempts: u8,
    pub rendered_bytes: u64,
    pub dependencies: Vec<u64>,
    pub completed_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchQueueDigest {
    pub schema_version: u32,
    pub queue_name: String,
    pub queue_status: BatchQueueStatus,
    pub summary: BatchQueueProgressSummary,
    pub execution_order: Vec<u64>,
    pub task_digests: Vec<StemTaskDigest>,
    pub fnv1a64: u64,
    pub checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchStemQueue {
    schema_version: u32,
    queue_name: String,
    slots: [Option<StemRenderTask>; MAX_BATCH_STEM_SLOTS],
}

impl BatchStemQueue {
    pub fn new(queue_name: impl Into<String>) -> Result<Self, BatchStemQueueError> {
        let trimmed = queue_name.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(BatchStemQueueError::EmptyField { field: "队列名称" });
        }
        Ok(Self {
            schema_version: BATCH_STEM_QUEUE_SCHEMA_VERSION,
            queue_name: trimmed,
            slots: std::array::from_fn(|_| None),
        })
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn queue_name(&self) -> &str {
        &self.queue_name
    }

    pub const fn slot_capacity(&self) -> usize {
        MAX_BATCH_STEM_SLOTS
    }

    pub fn slots(&self) -> &[Option<StemRenderTask>; MAX_BATCH_STEM_SLOTS] {
        &self.slots
    }

    pub fn task_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn free_slot_count(&self) -> usize {
        MAX_BATCH_STEM_SLOTS.saturating_sub(self.task_count())
    }

    pub fn get_task(&self, task_id: u64) -> Option<&StemRenderTask> {
        self.slots
            .iter()
            .filter_map(Option::as_ref)
            .find(|task| task.spec.id == task_id)
    }

    pub fn get_slot(
        &self,
        slot_index: usize,
    ) -> Result<Option<&StemRenderTask>, BatchStemQueueError> {
        let slot = self
            .slots
            .get(slot_index)
            .ok_or(BatchStemQueueError::SlotIndexOutOfBounds {
                slot_index,
                capacity: MAX_BATCH_STEM_SLOTS,
            })?;
        Ok(slot.as_ref())
    }

    pub fn enqueue(&mut self, spec: StemTaskSpec) -> Result<usize, BatchStemQueueError> {
        let free_index = self
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or(BatchStemQueueError::QueueFull {
                capacity: MAX_BATCH_STEM_SLOTS,
            })?;
        self.enqueue_at(free_index, spec)?;
        Ok(free_index)
    }

    pub fn enqueue_at(
        &mut self,
        slot_index: usize,
        spec: StemTaskSpec,
    ) -> Result<(), BatchStemQueueError> {
        if slot_index >= MAX_BATCH_STEM_SLOTS {
            return Err(BatchStemQueueError::SlotIndexOutOfBounds {
                slot_index,
                capacity: MAX_BATCH_STEM_SLOTS,
            });
        }
        if let Some(existing) = self.slots[slot_index].as_ref() {
            return Err(BatchStemQueueError::SlotAlreadyOccupied {
                slot_index,
                existing_task_id: existing.spec.id,
            });
        }
        spec.validate()?;
        if self.get_task(spec.id).is_some() {
            return Err(BatchStemQueueError::DuplicateTaskId { task_id: spec.id });
        }
        let normalized = spec.normalized();
        self.slots[slot_index] = Some(StemRenderTask {
            slot_index,
            spec: normalized,
            status: StemTaskStatus::Pending,
            progress_bps: 0,
            attempts: 0,
            last_error: None,
            rendered_bytes: 0,
            completed_digest: None,
        });
        Ok(())
    }

    pub fn remove_task(&mut self, task_id: u64) -> Result<StemRenderTask, BatchStemQueueError> {
        let slot_index = self.find_slot_index(task_id)?;
        if let Some(task) = self.slots[slot_index].as_ref()
            && task.status == StemTaskStatus::Running
        {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: "已移除",
            });
        }
        if let Some(dependent_id) = self
            .slots
            .iter()
            .filter_map(Option::as_ref)
            .find(|task| task.spec.dependencies.contains(&task_id))
            .map(|task| task.spec.id)
        {
            return Err(BatchStemQueueError::TaskHasDependents {
                task_id,
                dependent_id,
            });
        }
        self.slots[slot_index]
            .take()
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })
    }

    pub fn validate_dependencies(&self) -> Result<Vec<u64>, BatchStemQueueError> {
        let mut by_id: BTreeMap<u64, &StemRenderTask> = BTreeMap::new();
        for (slot_index, slot) in self.slots.iter().enumerate() {
            if let Some(task) = slot.as_ref() {
                if task.slot_index != slot_index {
                    return Err(BatchStemQueueError::SlotIndexMismatch {
                        slot_index,
                        task_id: task.spec.id,
                        recorded_slot: task.slot_index,
                    });
                }
                task.spec.validate()?;
                if by_id.insert(task.spec.id, task).is_some() {
                    return Err(BatchStemQueueError::DuplicateTaskId {
                        task_id: task.spec.id,
                    });
                }
            }
        }

        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut dependents: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (&task_id, task) in &by_id {
            indegree.entry(task_id).or_insert(0);
            for &dep_id in &task.spec.dependencies {
                if !by_id.contains_key(&dep_id) {
                    return Err(BatchStemQueueError::MissingDependency {
                        task_id,
                        dependency_id: dep_id,
                    });
                }
                *indegree.entry(task_id).or_insert(0) += 1;
                dependents.entry(dep_id).or_default().push(task_id);
            }
        }

        let mut ready: BTreeSet<(u8, usize, u64)> = BTreeSet::new();
        for (&task_id, &deg) in &indegree {
            if deg == 0
                && let Some(task) = by_id.get(&task_id)
            {
                ready.insert((task.spec.priority.rank(), task.slot_index, task_id));
            }
        }

        let mut order: Vec<u64> = Vec::with_capacity(by_id.len());
        while let Some((_, _, current_id)) = ready.pop_first() {
            order.push(current_id);
            if let Some(next_ids) = dependents.get(&current_id) {
                for &next_id in next_ids {
                    if let Some(deg) = indegree.get_mut(&next_id) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0
                            && let Some(next_task) = by_id.get(&next_id)
                        {
                            ready.insert((
                                next_task.spec.priority.rank(),
                                next_task.slot_index,
                                next_id,
                            ));
                        }
                    }
                }
            }
        }

        if order.len() != by_id.len() {
            let mut cycle_task_ids: Vec<u64> = indegree
                .into_iter()
                .filter_map(|(task_id, deg)| if deg > 0 { Some(task_id) } else { None })
                .collect();
            cycle_task_ids.sort_unstable();
            return Err(BatchStemQueueError::CyclicDependency { cycle_task_ids });
        }

        Ok(order)
    }

    pub fn execution_order(&self) -> Result<Vec<u64>, BatchStemQueueError> {
        self.validate_dependencies()
    }

    pub fn are_dependencies_completed(&self, task_id: u64) -> Result<bool, BatchStemQueueError> {
        let task = self
            .get_task(task_id)
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
        for &dep_id in &task.spec.dependencies {
            let dep = self
                .get_task(dep_id)
                .ok_or(BatchStemQueueError::MissingDependency {
                    task_id,
                    dependency_id: dep_id,
                })?;
            if dep.status != StemTaskStatus::Completed {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn next_runnable_task_id(&self) -> Result<Option<u64>, BatchStemQueueError> {
        let order = self.validate_dependencies()?;
        for task_id in order {
            if let Some(task) = self.get_task(task_id)
                && task.status == StemTaskStatus::Pending
                && self.are_dependencies_completed(task_id)?
            {
                return Ok(Some(task_id));
            }
        }
        Ok(None)
    }

    pub fn start_task(&mut self, task_id: u64) -> Result<(), BatchStemQueueError> {
        let _ = self.validate_dependencies()?;
        let slot_index = self.find_slot_index(task_id)?;
        let (current_status, dependencies) = match self.slots[slot_index].as_ref() {
            Some(task) => (task.status, task.spec.dependencies.clone()),
            None => return Err(BatchStemQueueError::TaskNotFound { task_id }),
        };
        if current_status != StemTaskStatus::Pending {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: current_status.label_zh(),
                to: StemTaskStatus::Running.label_zh(),
            });
        }
        for dep_id in dependencies {
            let dep = self
                .get_task(dep_id)
                .ok_or(BatchStemQueueError::MissingDependency {
                    task_id,
                    dependency_id: dep_id,
                })?;
            if dep.status != StemTaskStatus::Completed {
                return Err(BatchStemQueueError::DependencyNotCompleted {
                    task_id,
                    dependency_id: dep_id,
                    status: dep.status.label_zh(),
                });
            }
        }
        if let Some(task) = self.slots[slot_index].as_mut() {
            if task.attempts >= task.spec.max_attempts {
                return Err(BatchStemQueueError::RetryBudgetExhausted {
                    task_id,
                    attempts: task.attempts,
                    max_attempts: task.spec.max_attempts,
                });
            }
            task.status = StemTaskStatus::Running;
            task.attempts = task.attempts.saturating_add(1);
            task.progress_bps = 0;
            task.last_error = None;
            task.completed_digest = None;
        }
        Ok(())
    }

    pub fn update_progress(
        &mut self,
        task_id: u64,
        progress_bps: u32,
        rendered_bytes: u64,
    ) -> Result<(), BatchStemQueueError> {
        if progress_bps > MAX_PROGRESS_BPS {
            return Err(BatchStemQueueError::InvalidProgressBps {
                task_id,
                progress_bps,
                max_bps: MAX_PROGRESS_BPS,
            });
        }
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
        if task.status != StemTaskStatus::Running {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Running.label_zh(),
            });
        }
        task.progress_bps = progress_bps;
        task.rendered_bytes = rendered_bytes;
        Ok(())
    }

    pub fn complete_task(
        &mut self,
        task_id: u64,
        rendered_bytes: u64,
        output_checksum_hex: Option<String>,
    ) -> Result<(), BatchStemQueueError> {
        let normalized_checksum = match output_checksum_hex {
            Some(raw) => {
                let trimmed = raw.trim().to_string();
                if trimmed.is_empty() {
                    return Err(BatchStemQueueError::EmptyField {
                        field: "产物校验摘要",
                    });
                }
                Some(trimmed)
            }
            None => None,
        };
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
        if task.status != StemTaskStatus::Running {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Completed.label_zh(),
            });
        }
        task.status = StemTaskStatus::Completed;
        task.progress_bps = MAX_PROGRESS_BPS;
        task.rendered_bytes = rendered_bytes;
        task.last_error = None;
        task.completed_digest = normalized_checksum;
        Ok(())
    }

    pub fn fail_task(
        &mut self,
        task_id: u64,
        error_message: impl Into<String>,
    ) -> Result<(), BatchStemQueueError> {
        let trimmed = error_message.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(BatchStemQueueError::EmptyField { field: "失败原因" });
        }
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
        if task.status != StemTaskStatus::Running {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Failed.label_zh(),
            });
        }
        task.status = StemTaskStatus::Failed;
        task.last_error = Some(trimmed);
        task.completed_digest = None;
        Ok(())
    }

    pub fn cancel_task(&mut self, task_id: u64) -> Result<(), BatchStemQueueError> {
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
        if !task.status.is_active() {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Cancelled.label_zh(),
            });
        }
        task.status = StemTaskStatus::Cancelled;
        task.last_error = Some("任务已由用户或调度器取消".to_string());
        task.completed_digest = None;
        Ok(())
    }

    pub fn cancel_task_cascade(&mut self, task_id: u64) -> Result<Vec<u64>, BatchStemQueueError> {
        let _ = self.find_slot_index(task_id)?;
        let mut dependents: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for task in self.slots.iter().filter_map(Option::as_ref) {
            for &dep_id in &task.spec.dependencies {
                dependents.entry(dep_id).or_default().push(task.spec.id);
            }
        }
        for list in dependents.values_mut() {
            list.sort_unstable();
        }

        let mut visited: BTreeSet<u64> = BTreeSet::new();
        let mut queue: VecDeque<u64> = VecDeque::new();
        queue.push_back(task_id);
        let mut cancelled_ids: Vec<u64> = Vec::new();

        while let Some(current_id) = queue.pop_front() {
            if !visited.insert(current_id) {
                continue;
            }
            if let Ok(slot_index) = self.find_slot_index(current_id)
                && let Some(task) = self.slots[slot_index].as_mut()
                && task.status.is_active()
            {
                task.status = StemTaskStatus::Cancelled;
                task.last_error = Some(if current_id == task_id {
                    "任务已由用户或调度器取消".to_string()
                } else {
                    format!("前置任务 {task_id} 已取消，级联取消")
                });
                task.completed_digest = None;
                cancelled_ids.push(current_id);
            }
            if let Some(next_ids) = dependents.get(&current_id) {
                for &next_id in next_ids {
                    queue.push_back(next_id);
                }
            }
        }

        Ok(cancelled_ids)
    }

    pub fn cancel_all_active(&mut self) -> Vec<u64> {
        let mut cancelled_ids = Vec::new();
        for task in self.slots.iter_mut().filter_map(Option::as_mut) {
            if task.status.is_active() {
                task.status = StemTaskStatus::Cancelled;
                task.last_error = Some("批量队列执行全局取消".to_string());
                task.completed_digest = None;
                cancelled_ids.push(task.spec.id);
            }
        }
        cancelled_ids.sort_unstable();
        cancelled_ids
    }

    pub fn retry_task(&mut self, task_id: u64) -> Result<(), BatchStemQueueError> {
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
        if task.status != StemTaskStatus::Failed {
            return Err(BatchStemQueueError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Pending.label_zh(),
            });
        }
        if task.attempts >= task.spec.max_attempts {
            return Err(BatchStemQueueError::RetryBudgetExhausted {
                task_id,
                attempts: task.attempts,
                max_attempts: task.spec.max_attempts,
            });
        }
        task.status = StemTaskStatus::Pending;
        task.progress_bps = 0;
        task.last_error = None;
        task.rendered_bytes = 0;
        task.completed_digest = None;
        Ok(())
    }

    pub fn retry_all_failed(&mut self) -> (Vec<u64>, Vec<u64>) {
        let mut retried = Vec::new();
        let mut exhausted = Vec::new();
        for task in self.slots.iter_mut().filter_map(Option::as_mut) {
            if task.status == StemTaskStatus::Failed {
                if task.attempts < task.spec.max_attempts {
                    task.status = StemTaskStatus::Pending;
                    task.progress_bps = 0;
                    task.last_error = None;
                    task.rendered_bytes = 0;
                    task.completed_digest = None;
                    retried.push(task.spec.id);
                } else {
                    exhausted.push(task.spec.id);
                }
            }
        }
        retried.sort_unstable();
        exhausted.sort_unstable();
        (retried, exhausted)
    }

    pub fn progress_summary(&self) -> BatchQueueProgressSummary {
        let mut total_tasks: usize = 0;
        let mut pending_count: usize = 0;
        let mut running_count: usize = 0;
        let mut completed_count: usize = 0;
        let mut failed_count: usize = 0;
        let mut cancelled_count: usize = 0;
        let mut sum_progress_bps: u128 = 0;
        let mut total_duration_frames: u64 = 0;
        let mut completed_duration_frames: u64 = 0;
        let mut weighted_numerator: u128 = 0;
        let mut total_rendered_bytes: u64 = 0;

        for task in self.slots.iter().filter_map(Option::as_ref) {
            total_tasks = total_tasks.saturating_add(1);
            total_duration_frames = total_duration_frames.saturating_add(task.spec.duration_frames);
            total_rendered_bytes = total_rendered_bytes.saturating_add(task.rendered_bytes);
            let effective_bps = match task.status {
                StemTaskStatus::Completed => {
                    completed_count = completed_count.saturating_add(1);
                    completed_duration_frames =
                        completed_duration_frames.saturating_add(task.spec.duration_frames);
                    MAX_PROGRESS_BPS
                }
                StemTaskStatus::Running => {
                    running_count = running_count.saturating_add(1);
                    task.progress_bps.min(MAX_PROGRESS_BPS)
                }
                StemTaskStatus::Pending => {
                    pending_count = pending_count.saturating_add(1);
                    0
                }
                StemTaskStatus::Failed => {
                    failed_count = failed_count.saturating_add(1);
                    0
                }
                StemTaskStatus::Cancelled => {
                    cancelled_count = cancelled_count.saturating_add(1);
                    0
                }
            };
            sum_progress_bps = sum_progress_bps.saturating_add(u128::from(effective_bps));
            weighted_numerator = weighted_numerator.saturating_add(
                u128::from(task.spec.duration_frames).saturating_mul(u128::from(effective_bps)),
            );
        }

        let overall_progress_bps = if total_tasks == 0 {
            0
        } else {
            let avg = sum_progress_bps / (total_tasks as u128);
            u32::try_from(avg.min(u128::from(MAX_PROGRESS_BPS))).ok().map_or(MAX_PROGRESS_BPS, |v| v)
        };
        let weighted_progress_bps = if total_duration_frames == 0 {
            overall_progress_bps
        } else {
            let weighted = weighted_numerator / u128::from(total_duration_frames);
            u32::try_from(weighted.min(u128::from(MAX_PROGRESS_BPS)))
                .ok()
                .map_or(MAX_PROGRESS_BPS, |v| v)
        };
        let is_finished = total_tasks > 0 && pending_count == 0 && running_count == 0;
        let has_failures = failed_count > 0;

        BatchQueueProgressSummary {
            total_tasks,
            pending_count,
            running_count,
            completed_count,
            failed_count,
            cancelled_count,
            active_slots: total_tasks,
            free_slots: MAX_BATCH_STEM_SLOTS.saturating_sub(total_tasks),
            overall_progress_bps,
            overall_progress_ratio: f64::from(overall_progress_bps) / f64::from(MAX_PROGRESS_BPS),
            total_duration_frames,
            completed_duration_frames,
            weighted_progress_bps,
            total_rendered_bytes,
            is_finished,
            has_failures,
        }
    }

    pub fn queue_status(&self) -> BatchQueueStatus {
        let summary = self.progress_summary();
        if summary.total_tasks == 0 {
            return BatchQueueStatus::Empty;
        }
        if summary.running_count > 0 {
            return BatchQueueStatus::Running;
        }
        if summary.pending_count > 0 {
            return if summary.completed_count > 0
                || summary.failed_count > 0
                || summary.cancelled_count > 0
            {
                BatchQueueStatus::Running
            } else {
                BatchQueueStatus::Idle
            };
        }
        if summary.completed_count == summary.total_tasks {
            return BatchQueueStatus::Completed;
        }
        if summary.cancelled_count == summary.total_tasks {
            return BatchQueueStatus::Cancelled;
        }
        BatchQueueStatus::CompletedWithErrors
    }

    pub fn compute_fnv1a64(&self) -> Result<u64, BatchStemQueueError> {
        let order = self.validate_dependencies()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update_bytes(&mut hash, BATCH_STEM_QUEUE_EXTENSION_KEY.as_bytes());
        fnv1a_update_u32(&mut hash, self.schema_version);
        fnv1a_update_str(&mut hash, &self.queue_name);
        fnv1a_update_u64(&mut hash, order.len() as u64);
        for task_id in order {
            let task = self
                .get_task(task_id)
                .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
            fnv1a_update_u64(&mut hash, task.slot_index as u64);
            fnv1a_update_u64(&mut hash, task.spec.id);
            fnv1a_update_str(&mut hash, &task.spec.stem_name);
            fnv1a_update_str(&mut hash, &task.spec.output_path);
            fnv1a_update_bytes(&mut hash, &[task.spec.format.code()]);
            fnv1a_update_u32(&mut hash, task.spec.sample_rate_hz);
            fnv1a_update_u64(&mut hash, task.spec.duration_frames);
            fnv1a_update_bytes(&mut hash, &[task.spec.priority.rank()]);
            fnv1a_update_bytes(&mut hash, &[task.spec.max_attempts]);
            fnv1a_update_u64(&mut hash, task.spec.dependencies.len() as u64);
            for &dep_id in &task.spec.dependencies {
                fnv1a_update_u64(&mut hash, dep_id);
            }
            fnv1a_update_bytes(&mut hash, &[task.status.code()]);
            fnv1a_update_u32(&mut hash, task.progress_bps);
            fnv1a_update_bytes(&mut hash, &[task.attempts]);
            fnv1a_update_u64(&mut hash, task.rendered_bytes);
            match task.last_error.as_deref() {
                Some(msg) => {
                    fnv1a_update_bytes(&mut hash, &[1]);
                    fnv1a_update_str(&mut hash, msg);
                }
                None => fnv1a_update_bytes(&mut hash, &[0]),
            }
            match task.completed_digest.as_deref() {
                Some(digest) => {
                    fnv1a_update_bytes(&mut hash, &[1]);
                    fnv1a_update_str(&mut hash, digest);
                }
                None => fnv1a_update_bytes(&mut hash, &[0]),
            }
        }
        Ok(hash)
    }

    pub fn build_digest(&self) -> Result<BatchQueueDigest, BatchStemQueueError> {
        let execution_order = self.validate_dependencies()?;
        let fnv1a64 = self.compute_fnv1a64()?;
        let mut task_digests = Vec::with_capacity(execution_order.len());
        for &task_id in &execution_order {
            let task = self
                .get_task(task_id)
                .ok_or(BatchStemQueueError::TaskNotFound { task_id })?;
            task_digests.push(StemTaskDigest {
                task_id: task.spec.id,
                slot_index: task.slot_index,
                stem_name: task.spec.stem_name.clone(),
                status: task.status,
                progress_bps: task.progress_bps,
                attempts: task.attempts,
                max_attempts: task.spec.max_attempts,
                rendered_bytes: task.rendered_bytes,
                dependencies: task.spec.dependencies.clone(),
                completed_digest: task.completed_digest.clone(),
            });
        }
        Ok(BatchQueueDigest {
            schema_version: self.schema_version,
            queue_name: self.queue_name.clone(),
            queue_status: self.queue_status(),
            summary: self.progress_summary(),
            execution_order,
            task_digests,
            fnv1a64,
            checksum_hex: format!("{fnv1a64:016x}"),
        })
    }

    pub fn encode_canonical_json(&self) -> Result<String, BatchStemQueueError> {
        let _ = self.validate_dependencies()?;
        let mut metadata: BTreeMap<&'static str, String> = BTreeMap::new();
        metadata.insert("extension_key", BATCH_STEM_QUEUE_EXTENSION_KEY.to_string());
        metadata.insert("queue_name", self.queue_name.clone());
        let payload = CanonicalQueueEnvelope {
            metadata,
            queue: self,
        };
        serde_json::to_string_pretty(&payload).map_err(|err| BatchStemQueueError::JsonSerialize {
            detail: err.to_string(),
        })
    }

    pub fn decode_json(input: &str) -> Result<Self, BatchStemQueueError> {
        let envelope: OwnedCanonicalQueueEnvelope =
            serde_json::from_str(input).map_err(|err| BatchStemQueueError::JsonDeserialize {
                detail: err.to_string(),
            })?;
        let queue = envelope.queue;
        queue.validate_integrity()?;
        Ok(queue)
    }

    pub fn validate_integrity(&self) -> Result<(), BatchStemQueueError> {
        if self.schema_version != BATCH_STEM_QUEUE_SCHEMA_VERSION {
            return Err(BatchStemQueueError::UnsupportedSchemaVersion {
                found: self.schema_version,
                required: BATCH_STEM_QUEUE_SCHEMA_VERSION,
            });
        }
        if self.queue_name.trim().is_empty() {
            return Err(BatchStemQueueError::EmptyField { field: "队列名称" });
        }
        for (slot_index, slot) in self.slots.iter().enumerate() {
            if let Some(task) = slot.as_ref() {
                if task.slot_index != slot_index {
                    return Err(BatchStemQueueError::SlotIndexMismatch {
                        slot_index,
                        task_id: task.spec.id,
                        recorded_slot: task.slot_index,
                    });
                }
                task.spec.validate()?;
                if task.progress_bps > MAX_PROGRESS_BPS {
                    return Err(BatchStemQueueError::InvalidProgressBps {
                        task_id: task.spec.id,
                        progress_bps: task.progress_bps,
                        max_bps: MAX_PROGRESS_BPS,
                    });
                }
                if task.attempts > task.spec.max_attempts {
                    return Err(BatchStemQueueError::AttemptCountOutOfRange {
                        task_id: task.spec.id,
                        attempts: task.attempts,
                        max_attempts: task.spec.max_attempts,
                    });
                }
                if task.status == StemTaskStatus::Completed
                    && task.progress_bps != MAX_PROGRESS_BPS
                {
                    return Err(BatchStemQueueError::InconsistentTaskState {
                        task_id: task.spec.id,
                        status: task.status.label_zh(),
                        progress_bps: task.progress_bps,
                    });
                }
                if task.status == StemTaskStatus::Pending && task.progress_bps != 0 {
                    return Err(BatchStemQueueError::InconsistentTaskState {
                        task_id: task.spec.id,
                        status: task.status.label_zh(),
                        progress_bps: task.progress_bps,
                    });
                }
            }
        }
        let _ = self.validate_dependencies()?;
        Ok(())
    }

    fn find_slot_index(&self, task_id: u64) -> Result<usize, BatchStemQueueError> {
        self.slots
            .iter()
            .position(|slot| {
                slot.as_ref()
                    .is_some_and(|task| task.spec.id == task_id)
            })
            .ok_or(BatchStemQueueError::TaskNotFound { task_id })
    }
}

#[derive(Serialize)]
struct CanonicalQueueEnvelope<'a> {
    metadata: BTreeMap<&'static str, String>,
    queue: &'a BatchStemQueue,
}

#[derive(Deserialize)]
struct OwnedCanonicalQueueEnvelope {
    queue: BatchStemQueue,
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_u32(hash: &mut u64, value: u32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_str(hash: &mut u64, value: &str) {
    fnv1a_update_u64(hash, value.len() as u64);
    fnv1a_update_bytes(hash, value.as_bytes());
}
