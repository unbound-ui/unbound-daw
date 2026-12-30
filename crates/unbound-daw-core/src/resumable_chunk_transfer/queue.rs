use std::collections::BTreeMap;

use crate::bandwidth::BandwidthBudget;
use crate::error::TransferError;
use crate::retry::{RetryBackoffPolicy, schedule_retry_backoff};

pub const MAX_QUEUE_TASKS: usize = 512;
pub const MAX_CHUNKS_PER_TASK: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransferDirection {
    Upload,
    Download,
}

impl TransferDirection {
    pub fn code(self) -> &'static str {
        match self {
            Self::Upload => "upload",
            Self::Download => "download",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, TransferError> {
        match raw {
            "upload" => Ok(Self::Upload),
            "download" => Ok(Self::Download),
            other => Err(TransferError::CodecError(format!("未知传输方向：{other}"))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Upload => "上传",
            Self::Download => "下载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransferPriority {
    Critical,
    High,
    Normal,
    Background,
}

impl TransferPriority {
    pub fn code(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::High => "high",
            Self::Normal => "normal",
            Self::Background => "background",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, TransferError> {
        match raw {
            "critical" => Ok(Self::Critical),
            "high" => Ok(Self::High),
            "normal" => Ok(Self::Normal),
            "background" => Ok(Self::Background),
            other => Err(TransferError::CodecError(format!("未知优先级：{other}"))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Critical => "紧急",
            Self::High => "高",
            Self::Normal => "普通",
            Self::Background => "后台",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransferTaskState {
    Pending,
    InFlight,
    Paused,
    RetryScheduled,
    Verifying,
    Completed,
    FailedPermanent,
    Cancelled,
}

impl TransferTaskState {
    pub fn code(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InFlight => "in_flight",
            Self::Paused => "paused",
            Self::RetryScheduled => "retry_scheduled",
            Self::Verifying => "verifying",
            Self::Completed => "completed",
            Self::FailedPermanent => "failed_permanent",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, TransferError> {
        match raw {
            "pending" => Ok(Self::Pending),
            "in_flight" => Ok(Self::InFlight),
            "paused" => Ok(Self::Paused),
            "retry_scheduled" => Ok(Self::RetryScheduled),
            "verifying" => Ok(Self::Verifying),
            "completed" => Ok(Self::Completed),
            "failed_permanent" => Ok(Self::FailedPermanent),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(TransferError::CodecError(format!("未知任务状态：{other}"))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "等待中",
            Self::InFlight => "传输中",
            Self::Paused => "已暂停",
            Self::RetryScheduled => "等待重试",
            Self::Verifying => "校验中",
            Self::Completed => "已完成",
            Self::FailedPermanent => "永久失败",
            Self::Cancelled => "已取消",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (
                Self::Pending,
                Self::InFlight | Self::Paused | Self::Cancelled
            ) | (
                Self::InFlight,
                Self::Paused
                    | Self::RetryScheduled
                    | Self::Verifying
                    | Self::FailedPermanent
                    | Self::Cancelled
            ) | (
                Self::Paused,
                Self::Pending | Self::InFlight | Self::Cancelled
            ) | (
                Self::RetryScheduled,
                Self::InFlight | Self::Paused | Self::FailedPermanent | Self::Cancelled
            ) | (
                Self::Verifying,
                Self::Completed | Self::RetryScheduled | Self::FailedPermanent | Self::Cancelled
            )
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferChunkPlan {
    pub chunk_index: u32,
    pub byte_offset: u64,
    pub bytes_total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferChunkProgress {
    pub chunk_index: u32,
    pub bytes_total: u32,
    pub bytes_transferred: u32,
    pub verified: bool,
    pub attempts: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferQueueTask {
    pub task_id: String,
    pub manifest_id: String,
    pub direction: TransferDirection,
    pub priority: TransferPriority,
    pub state: TransferTaskState,
    pub idempotency_key: String,
    pub retry_policy: RetryBackoffPolicy,
    pub next_retry_unix_ms: u64,
    pub chunks: BTreeMap<u32, TransferChunkProgress>,
    pub last_error_code: Option<String>,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumableTransferQueue {
    pub schema_version: u32,
    pub tasks: BTreeMap<String, TransferQueueTask>,
    pub bandwidth: BandwidthBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueSummary {
    pub total_tasks: usize,
    pub pending_tasks: usize,
    pub in_flight_tasks: usize,
    pub paused_tasks: usize,
    pub retry_scheduled_tasks: usize,
    pub verifying_tasks: usize,
    pub completed_tasks: usize,
    pub failed_permanent_tasks: usize,
    pub cancelled_tasks: usize,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub verified_chunks: usize,
    pub total_chunks: usize,
}

pub fn build_transfer_plan(
    total_bytes: u64,
    chunk_size_bytes: u32,
) -> Result<Vec<TransferChunkPlan>, TransferError> {
    if chunk_size_bytes == 0 {
        return Err(TransferError::InvalidChunkSize(0));
    }
    if total_bytes == 0 {
        return Ok(Vec::new());
    }
    let chunk_size = u64::from(chunk_size_bytes);
    let count_u64 = total_bytes.div_ceil(chunk_size);
    let count = usize::try_from(count_u64)
        .map_err(|_| TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK))?;
    if count > MAX_CHUNKS_PER_TASK {
        return Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK));
    }
    let mut plan = Vec::with_capacity(count);
    let mut offset = 0u64;
    let mut idx = 0u32;
    while offset < total_bytes {
        let remaining = total_bytes - offset;
        let len = remaining.min(chunk_size) as u32;
        plan.push(TransferChunkPlan {
            chunk_index: idx,
            byte_offset: offset,
            bytes_total: len,
        });
        offset += u64::from(len);
        idx = idx.saturating_add(1);
    }
    Ok(plan)
}

pub fn enqueue_task(
    queue: &mut ResumableTransferQueue,
    task: TransferQueueTask,
) -> Result<(), TransferError> {
    if task.task_id.trim().is_empty() {
        return Err(TransferError::InvalidField("任务编号不能为空".to_string()));
    }
    if task.manifest_id.trim().is_empty() {
        return Err(TransferError::InvalidField("清单编号不能为空".to_string()));
    }
    if task.idempotency_key.trim().is_empty() {
        return Err(TransferError::InvalidField("幂等键不能为空".to_string()));
    }
    if queue.tasks.len() >= MAX_QUEUE_TASKS {
        return Err(TransferError::QueueFull(MAX_QUEUE_TASKS));
    }
    if task.chunks.len() > MAX_CHUNKS_PER_TASK {
        return Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK));
    }
    if queue.tasks.contains_key(&task.task_id) {
        return Err(TransferError::DuplicateTaskId(task.task_id));
    }
    if queue
        .tasks
        .values()
        .any(|existing| existing.idempotency_key == task.idempotency_key)
    {
        return Err(TransferError::DuplicateIdempotencyKey(task.idempotency_key));
    }
    queue.tasks.insert(task.task_id.clone(), task);
    Ok(())
}

pub fn transition_task_state(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    next: TransferTaskState,
    now_unix_ms: u64,
) -> Result<(), TransferError> {
    let task = queue
        .tasks
        .get_mut(task_id)
        .ok_or_else(|| TransferError::TaskNotFound(task_id.to_string()))?;
    if !task.state.can_transition_to(next) {
        return Err(TransferError::InvalidTransition {
            from: task.state,
            to: next,
        });
    }
    task.state = next;
    task.updated_at_unix_ms = now_unix_ms;
    Ok(())
}

pub fn advance_chunk_progress(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    chunk_index: u32,
    delta_bytes: u32,
    now_unix_ms: u64,
) -> Result<bool, TransferError> {
    let task = queue
        .tasks
        .get_mut(task_id)
        .ok_or_else(|| TransferError::TaskNotFound(task_id.to_string()))?;
    let chunk = task
        .chunks
        .get_mut(&chunk_index)
        .ok_or(TransferError::ChunkNotFound(chunk_index))?;
    chunk.bytes_transferred = chunk
        .bytes_transferred
        .saturating_add(delta_bytes)
        .min(chunk.bytes_total);
    let chunk_done = chunk.bytes_transferred == chunk.bytes_total;
    if task.state == TransferTaskState::Pending || task.state == TransferTaskState::RetryScheduled {
        task.state = TransferTaskState::InFlight;
    }
    let all_transferred = !task.chunks.is_empty()
        && task
            .chunks
            .values()
            .all(|c| c.bytes_transferred == c.bytes_total);
    if all_transferred && task.state == TransferTaskState::InFlight {
        task.state = TransferTaskState::Verifying;
    }
    task.updated_at_unix_ms = now_unix_ms;
    Ok(chunk_done)
}

pub fn mark_chunk_verified(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    chunk_index: u32,
    now_unix_ms: u64,
) -> Result<bool, TransferError> {
    let task = queue
        .tasks
        .get_mut(task_id)
        .ok_or_else(|| TransferError::TaskNotFound(task_id.to_string()))?;
    let chunk = task
        .chunks
        .get_mut(&chunk_index)
        .ok_or(TransferError::ChunkNotFound(chunk_index))?;
    if chunk.bytes_transferred < chunk.bytes_total {
        return Err(TransferError::InvalidField(format!(
            "分片 {chunk_index} 尚未传输完成，无法标记已校验"
        )));
    }
    chunk.verified = true;
    let all_verified = !task.chunks.is_empty() && task.chunks.values().all(|c| c.verified);
    if all_verified && task.state == TransferTaskState::Verifying {
        task.state = TransferTaskState::Completed;
        task.last_error_code = None;
    }
    task.updated_at_unix_ms = now_unix_ms;
    Ok(all_verified)
}

pub fn record_task_failure(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    chunk_index: Option<u32>,
    error_code: String,
    now_unix_ms: u64,
) -> Result<TransferTaskState, TransferError> {
    let task = queue
        .tasks
        .get_mut(task_id)
        .ok_or_else(|| TransferError::TaskNotFound(task_id.to_string()))?;
    let attempt = if let Some(idx) = chunk_index {
        let chunk = task
            .chunks
            .get_mut(&idx)
            .ok_or(TransferError::ChunkNotFound(idx))?;
        let current = chunk.attempts;
        chunk.attempts = chunk.attempts.saturating_add(1);
        chunk.verified = false;
        current
    } else {
        task.chunks.values().map(|c| c.attempts).max().unwrap_or(0)
    };
    task.last_error_code = Some(error_code);
    task.updated_at_unix_ms = now_unix_ms;
    let next_state = match schedule_retry_backoff(&task.retry_policy, attempt, now_unix_ms) {
        Some(next_ms) => {
            task.next_retry_unix_ms = next_ms;
            TransferTaskState::RetryScheduled
        }
        None => TransferTaskState::FailedPermanent,
    };
    if !task.state.can_transition_to(next_state) {
        return Err(TransferError::InvalidTransition {
            from: task.state,
            to: next_state,
        });
    }
    task.state = next_state;
    Ok(next_state)
}

pub fn pause_task(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    now_unix_ms: u64,
) -> Result<(), TransferError> {
    transition_task_state(queue, task_id, TransferTaskState::Paused, now_unix_ms)
}

pub fn resume_task(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    now_unix_ms: u64,
) -> Result<(), TransferError> {
    transition_task_state(queue, task_id, TransferTaskState::Pending, now_unix_ms)
}

pub fn cancel_task(
    queue: &mut ResumableTransferQueue,
    task_id: &str,
    now_unix_ms: u64,
) -> Result<(), TransferError> {
    transition_task_state(queue, task_id, TransferTaskState::Cancelled, now_unix_ms)
}

pub fn select_next_runnable_task(
    queue: &ResumableTransferQueue,
    now_unix_ms: u64,
) -> Option<String> {
    queue
        .tasks
        .values()
        .filter(|task| match task.state {
            TransferTaskState::Pending => true,
            TransferTaskState::RetryScheduled => task.next_retry_unix_ms <= now_unix_ms,
            _ => false,
        })
        .min_by_key(|task| (task.priority, task.updated_at_unix_ms, &task.task_id))
        .map(|task| task.task_id.clone())
}

pub fn summarize_queue(queue: &ResumableTransferQueue) -> QueueSummary {
    let mut summary = QueueSummary {
        total_tasks: queue.tasks.len(),
        pending_tasks: 0,
        in_flight_tasks: 0,
        paused_tasks: 0,
        retry_scheduled_tasks: 0,
        verifying_tasks: 0,
        completed_tasks: 0,
        failed_permanent_tasks: 0,
        cancelled_tasks: 0,
        total_bytes: 0,
        transferred_bytes: 0,
        verified_chunks: 0,
        total_chunks: 0,
    };
    for task in queue.tasks.values() {
        match task.state {
            TransferTaskState::Pending => summary.pending_tasks += 1,
            TransferTaskState::InFlight => summary.in_flight_tasks += 1,
            TransferTaskState::Paused => summary.paused_tasks += 1,
            TransferTaskState::RetryScheduled => summary.retry_scheduled_tasks += 1,
            TransferTaskState::Verifying => summary.verifying_tasks += 1,
            TransferTaskState::Completed => summary.completed_tasks += 1,
            TransferTaskState::FailedPermanent => summary.failed_permanent_tasks += 1,
            TransferTaskState::Cancelled => summary.cancelled_tasks += 1,
        }
        summary.total_chunks += task.chunks.len();
        for chunk in task.chunks.values() {
            summary.total_bytes = summary
                .total_bytes
                .saturating_add(u64::from(chunk.bytes_total));
            summary.transferred_bytes = summary
                .transferred_bytes
                .saturating_add(u64::from(chunk.bytes_transferred));
            if chunk.verified {
                summary.verified_chunks += 1;
            }
        }
    }
    summary
}
