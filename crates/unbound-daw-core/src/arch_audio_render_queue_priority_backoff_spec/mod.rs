use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl RenderPriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Normal => 1,
            Self::High => 2,
            Self::Critical => 3,
        }
    }

    pub fn is_high_lane(self) -> bool {
        matches!(self, Self::High | Self::Critical)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低优先级",
            Self::Normal => "普通优先级",
            Self::High => "高优先级",
            Self::Critical => "紧急优先级",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderJobState {
    Pending,
    Running,
    RetryWait,
    Completed,
    DeadLetter,
    Cancelled,
}

impl RenderJobState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "等待调度",
            Self::Running => "渲染中",
            Self::RetryWait => "退避重试等待",
            Self::Completed => "已完成",
            Self::DeadLetter => "死信队列",
            Self::Cancelled => "已取消",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::DeadLetter | Self::Cancelled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderFailureKind {
    TransientIo,
    DspOverload,
    PluginTimeout,
    WorkerCrash,
    InvalidGraph,
    SourceMissing,
    CancelledByUser,
}

impl RenderFailureKind {
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::TransientIo | Self::DspOverload | Self::PluginTimeout | Self::WorkerCrash
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TransientIo => "瞬时磁盘或网络读写失败",
            Self::DspOverload => "音频处理负载过载",
            Self::PluginTimeout => "音频插件响应超时",
            Self::WorkerCrash => "渲染工作进程异常退出",
            Self::InvalidGraph => "音频路由图结构非法",
            Self::SourceMissing => "源音频素材缺失",
            Self::CancelledByUser => "用户主动取消",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BackoffStrategy {
    Fixed,
    Linear,
    Exponential,
    ExponentialWithJitter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueSpecError {
    InvalidPolicy(String),
    InvalidJob(String),
    DuplicateJobId(String),
    JobNotFound(String),
    InvalidStateTransition {
        job_id: String,
        from: RenderJobState,
        to: RenderJobState,
    },
    QueueCapacityExceeded {
        current: usize,
        max: usize,
    },
    DeadLetterCapacityExceeded {
        current: usize,
        max: usize,
    },
    ArithmeticOverflow(String),
}

impl fmt::Display for QueueSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "渲染队列策略非法：{msg}"),
            Self::InvalidJob(msg) => write!(f, "渲染任务参数非法：{msg}"),
            Self::DuplicateJobId(id) => write!(f, "渲染任务编号重复：{id}"),
            Self::JobNotFound(id) => write!(f, "未找到渲染任务：{id}"),
            Self::InvalidStateTransition { job_id, from, to } => write!(
                f,
                "渲染任务状态流转非法：任务 {job_id} 无法从「{}」变更为「{}」",
                from.label_zh(),
                to.label_zh()
            ),
            Self::QueueCapacityExceeded { current, max } => {
                write!(f, "渲染队列容量已满：当前 {current}，上限 {max}")
            }
            Self::DeadLetterCapacityExceeded { current, max } => {
                write!(f, "死信队列容量已满：当前 {current}，上限 {max}")
            }
            Self::ArithmeticOverflow(msg) => write!(f, "渲染调度数值计算溢出：{msg}"),
        }
    }
}

impl Error for QueueSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackoffPolicy {
    pub strategy: BackoffStrategy,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub multiplier_bps: u32,
    pub max_jitter_bps: u32,
    pub max_attempts: u32,
}

impl BackoffPolicy {
    pub fn default_policy() -> Self {
        Self {
            strategy: BackoffStrategy::ExponentialWithJitter,
            base_delay_ms: 250,
            max_delay_ms: 30_000,
            multiplier_bps: 20_000,
            max_jitter_bps: 2_000,
            max_attempts: 4,
        }
    }

    pub fn validate(&self) -> Result<(), QueueSpecError> {
        if self.base_delay_ms == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "基础退避延迟必须大于 0 毫秒".to_owned(),
            ));
        }
        if self.max_delay_ms < self.base_delay_ms {
            return Err(QueueSpecError::InvalidPolicy(
                "最大退避延迟不得小于基础退避延迟".to_owned(),
            ));
        }
        if self.multiplier_bps < 10_000 {
            return Err(QueueSpecError::InvalidPolicy(
                "退避倍率基点不得小于 10000".to_owned(),
            ));
        }
        if self.multiplier_bps > 100_000 {
            return Err(QueueSpecError::InvalidPolicy(
                "退避倍率基点不得大于 100000".to_owned(),
            ));
        }
        if self.max_jitter_bps > 5_000 {
            return Err(QueueSpecError::InvalidPolicy(
                "随机抖动上限基点不得大于 5000".to_owned(),
            ));
        }
        if self.max_attempts == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "最大尝试次数必须至少为 1".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn compute_delay_ms(
        &self,
        failed_attempt: u32,
        deterministic_seed: u64,
    ) -> Result<u64, QueueSpecError> {
        self.validate()?;
        if failed_attempt == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "已失败尝试次数必须大于 0".to_owned(),
            ));
        }
        let exponent = failed_attempt.saturating_sub(1);
        let raw_delay = match self.strategy {
            BackoffStrategy::Fixed => self.base_delay_ms,
            BackoffStrategy::Linear => self.base_delay_ms.saturating_mul(u64::from(failed_attempt)),
            BackoffStrategy::Exponential | BackoffStrategy::ExponentialWithJitter => {
                let mut value = u128::from(self.base_delay_ms);
                let mult = u128::from(self.multiplier_bps);
                let mut step = 0_u32;
                while step < exponent {
                    value = value.saturating_mul(mult) / 10_000_u128;
                    if value >= u128::from(self.max_delay_ms) {
                        value = u128::from(self.max_delay_ms);
                        break;
                    }
                    step += 1;
                }
                u64::try_from(value).unwrap_or(self.max_delay_ms)
            }
        };
        let capped = raw_delay.min(self.max_delay_ms);
        if matches!(self.strategy, BackoffStrategy::ExponentialWithJitter)
            && self.max_jitter_bps > 0
        {
            let mixed = mix_seed(deterministic_seed ^ u64::from(failed_attempt));
            let jitter_span = u64::from(self.max_jitter_bps);
            let jitter_bps = mixed % (jitter_span.saturating_add(1));
            let jitter_ms = u128::from(capped).saturating_mul(u128::from(jitter_bps)) / 10_000_u128;
            let jitter_u64 = u64::try_from(jitter_ms).unwrap_or(self.max_delay_ms);
            Ok(capped.saturating_add(jitter_u64).min(self.max_delay_ms))
        } else {
            Ok(capped)
        }
    }
}

fn mix_seed(input: u64) -> u64 {
    let mut z = input.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderQueuePolicy {
    pub max_queue_size: usize,
    pub max_concurrent_jobs: usize,
    pub reserved_high_slots: usize,
    pub aging_interval_ms: u64,
    pub aging_step: u32,
    pub deadline_urgency_window_ms: u64,
    pub deadline_urgency_bonus: u32,
    pub max_dead_letter_size: usize,
    pub backoff: BackoffPolicy,
    pub priority_weights: BTreeMap<RenderPriority, u32>,
}

impl RenderQueuePolicy {
    pub fn default_policy() -> Self {
        let mut priority_weights = BTreeMap::new();
        priority_weights.insert(RenderPriority::Low, 10);
        priority_weights.insert(RenderPriority::Normal, 30);
        priority_weights.insert(RenderPriority::High, 70);
        priority_weights.insert(RenderPriority::Critical, 120);
        Self {
            max_queue_size: 256,
            max_concurrent_jobs: 4,
            reserved_high_slots: 1,
            aging_interval_ms: 5_000,
            aging_step: 5,
            deadline_urgency_window_ms: 10_000,
            deadline_urgency_bonus: 40,
            max_dead_letter_size: 128,
            backoff: BackoffPolicy::default_policy(),
            priority_weights,
        }
    }

    pub fn validate(&self) -> Result<(), QueueSpecError> {
        if self.max_queue_size == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "队列最大容量必须大于 0".to_owned(),
            ));
        }
        if self.max_concurrent_jobs == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "最大并发渲染任务数必须大于 0".to_owned(),
            ));
        }
        if self.reserved_high_slots >= self.max_concurrent_jobs && self.max_concurrent_jobs > 1 {
            return Err(QueueSpecError::InvalidPolicy(
                "高优先级预留槽位必须小于最大并发渲染任务数".to_owned(),
            ));
        }
        if self.reserved_high_slots > self.max_concurrent_jobs {
            return Err(QueueSpecError::InvalidPolicy(
                "高优先级预留槽位不得超过最大并发渲染任务数".to_owned(),
            ));
        }
        if self.aging_interval_ms == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "防饥饿老化周期必须大于 0 毫秒".to_owned(),
            ));
        }
        if self.max_dead_letter_size == 0 {
            return Err(QueueSpecError::InvalidPolicy(
                "死信队列最大容量必须大于 0".to_owned(),
            ));
        }
        self.backoff.validate()?;
        for priority in [
            RenderPriority::Low,
            RenderPriority::Normal,
            RenderPriority::High,
            RenderPriority::Critical,
        ] {
            let weight = self.priority_weights.get(&priority).copied().unwrap_or(0);
            if weight == 0 {
                return Err(QueueSpecError::InvalidPolicy(format!(
                    "优先级「{}」的调度权重必须大于 0",
                    priority.label_zh()
                )));
            }
        }
        Ok(())
    }

    pub fn weight_for(&self, priority: RenderPriority) -> u32 {
        self.priority_weights.get(&priority).copied().unwrap_or(1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderJobRequest {
    pub job_id: String,
    pub project_id: String,
    pub priority: RenderPriority,
    pub estimated_duration_ms: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub enqueued_at_ms: u64,
    pub deadline_ms: Option<u64>,
    pub max_attempts_override: Option<u32>,
    pub tags: BTreeSet<String>,
}

impl RenderJobRequest {
    pub fn validate(&self) -> Result<(), QueueSpecError> {
        if self.job_id.trim().is_empty() {
            return Err(QueueSpecError::InvalidJob(
                "渲染任务编号不能为空".to_owned(),
            ));
        }
        if self.project_id.trim().is_empty() {
            return Err(QueueSpecError::InvalidJob(
                "所属工程编号不能为空".to_owned(),
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(QueueSpecError::InvalidJob(
                "采样率必须大于 0 赫兹".to_owned(),
            ));
        }
        if self.channel_count == 0 {
            return Err(QueueSpecError::InvalidJob("声道数必须大于 0".to_owned()));
        }
        if let Some(deadline_ms) = self.deadline_ms
            && deadline_ms < self.enqueued_at_ms
        {
            return Err(QueueSpecError::InvalidJob(
                "任务截止时间不得早于入队时间".to_owned(),
            ));
        }
        if let Some(attempts) = self.max_attempts_override
            && attempts == 0
        {
            return Err(QueueSpecError::InvalidJob(
                "自定义最大尝试次数必须至少为 1".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttemptAuditEntry {
    pub attempt_index: u32,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub failure_kind: Option<RenderFailureKind>,
    pub reason: Option<String>,
    pub scheduled_backoff_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderJobRecord {
    pub request: RenderJobRequest,
    pub state: RenderJobState,
    pub attempt_count: u32,
    pub next_eligible_at_ms: u64,
    pub current_started_at_ms: Option<u64>,
    pub finished_at_ms: Option<u64>,
    pub last_failure_kind: Option<RenderFailureKind>,
    pub last_failure_reason: Option<String>,
    pub total_backoff_ms: u64,
    pub history: Vec<AttemptAuditEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueDispatchCandidate {
    pub job_id: String,
    pub priority: RenderPriority,
    pub effective_score: u64,
    pub waited_ms: u64,
    pub attempt_count: u32,
    pub deadline_urgent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueTelemetrySnapshot {
    pub pending_count: usize,
    pub running_count: usize,
    pub retry_wait_count: usize,
    pub completed_count: usize,
    pub dead_letter_count: usize,
    pub cancelled_count: usize,
    pub pending_by_priority: BTreeMap<RenderPriority, usize>,
    pub total_backoff_ms: u64,
    pub max_wait_ms: u64,
}

#[derive(Clone, Debug)]
pub struct RenderQueueScheduler {
    policy: RenderQueuePolicy,
    jobs: BTreeMap<String, RenderJobRecord>,
    dead_letters: BTreeSet<String>,
}

impl RenderQueueScheduler {
    pub fn new(policy: RenderQueuePolicy) -> Result<Self, QueueSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            jobs: BTreeMap::new(),
            dead_letters: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> &RenderQueuePolicy {
        &self.policy
    }

    pub fn enqueue(&mut self, request: RenderJobRequest) -> Result<(), QueueSpecError> {
        request.validate()?;
        if self.jobs.contains_key(&request.job_id) {
            return Err(QueueSpecError::DuplicateJobId(request.job_id));
        }
        let active_count = self.active_queue_count();
        if active_count >= self.policy.max_queue_size {
            return Err(QueueSpecError::QueueCapacityExceeded {
                current: active_count,
                max: self.policy.max_queue_size,
            });
        }
        let enqueued_at_ms = request.enqueued_at_ms;
        let job_id = request.job_id.clone();
        self.jobs.insert(
            job_id,
            RenderJobRecord {
                request,
                state: RenderJobState::Pending,
                attempt_count: 0,
                next_eligible_at_ms: enqueued_at_ms,
                current_started_at_ms: None,
                finished_at_ms: None,
                last_failure_kind: None,
                last_failure_reason: None,
                total_backoff_ms: 0,
                history: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn promote_ready_retries(&mut self, now_ms: u64) -> usize {
        let mut promoted = 0_usize;
        for record in self.jobs.values_mut() {
            if record.state == RenderJobState::RetryWait && record.next_eligible_at_ms <= now_ms {
                record.state = RenderJobState::Pending;
                promoted += 1;
            }
        }
        promoted
    }

    pub fn preview_next_candidate(&self, now_ms: u64) -> Option<QueueDispatchCandidate> {
        let running_count = self.running_count();
        if running_count >= self.policy.max_concurrent_jobs {
            return None;
        }
        let normal_lane_cap = self
            .policy
            .max_concurrent_jobs
            .saturating_sub(self.policy.reserved_high_slots);
        let running_normal_count = self
            .jobs
            .values()
            .filter(|r| r.state == RenderJobState::Running && !r.request.priority.is_high_lane())
            .count();
        let allow_normal_lane = running_normal_count < normal_lane_cap;

        let mut best: Option<(QueueDispatchCandidate, u64, u64)> = None;
        for record in self.jobs.values() {
            let eligible = record.state == RenderJobState::Pending
                || (record.state == RenderJobState::RetryWait
                    && record.next_eligible_at_ms <= now_ms);
            if !eligible {
                continue;
            }
            if !allow_normal_lane && !record.request.priority.is_high_lane() {
                continue;
            }
            let waited_ms = now_ms.saturating_sub(record.request.enqueued_at_ms);
            let aging_ticks = waited_ms / self.policy.aging_interval_ms;
            let aging_bonus = aging_ticks.saturating_mul(u64::from(self.policy.aging_step));
            let base_weight = u64::from(self.policy.weight_for(record.request.priority));
            let deadline_urgent = record.request.deadline_ms.is_some_and(|dl| {
                dl.saturating_sub(now_ms) <= self.policy.deadline_urgency_window_ms
            });
            let urgency_bonus = if deadline_urgent {
                u64::from(self.policy.deadline_urgency_bonus)
            } else {
                0
            };
            let effective_score = base_weight
                .saturating_add(aging_bonus)
                .saturating_add(urgency_bonus);
            let deadline_key = record.request.deadline_ms.unwrap_or(u64::MAX);
            let enqueue_key = record.request.enqueued_at_ms;
            let candidate = QueueDispatchCandidate {
                job_id: record.request.job_id.clone(),
                priority: record.request.priority,
                effective_score,
                waited_ms,
                attempt_count: record.attempt_count,
                deadline_urgent,
            };
            let should_replace = match &best {
                None => true,
                Some((curr, curr_deadline, curr_enqueue)) => {
                    candidate.effective_score > curr.effective_score
                        || (candidate.effective_score == curr.effective_score
                            && deadline_key < *curr_deadline)
                        || (candidate.effective_score == curr.effective_score
                            && deadline_key == *curr_deadline
                            && enqueue_key < *curr_enqueue)
                        || (candidate.effective_score == curr.effective_score
                            && deadline_key == *curr_deadline
                            && enqueue_key == *curr_enqueue
                            && candidate.job_id < curr.job_id)
                }
            };
            if should_replace {
                best = Some((candidate, deadline_key, enqueue_key));
            }
        }
        best.map(|(candidate, _, _)| candidate)
    }

    pub fn dispatch_next(&mut self, now_ms: u64) -> Result<Option<String>, QueueSpecError> {
        self.promote_ready_retries(now_ms);
        let Some(candidate) = self.preview_next_candidate(now_ms) else {
            return Ok(None);
        };
        let record = self
            .jobs
            .get_mut(&candidate.job_id)
            .ok_or_else(|| QueueSpecError::JobNotFound(candidate.job_id.clone()))?;
        if record.state != RenderJobState::Pending {
            return Err(QueueSpecError::InvalidStateTransition {
                job_id: candidate.job_id,
                from: record.state,
                to: RenderJobState::Running,
            });
        }
        record.state = RenderJobState::Running;
        record.attempt_count = record.attempt_count.saturating_add(1);
        record.current_started_at_ms = Some(now_ms);
        Ok(Some(candidate.job_id))
    }

    pub fn complete_job(
        &mut self,
        job_id: &str,
        finished_at_ms: u64,
    ) -> Result<(), QueueSpecError> {
        let record = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| QueueSpecError::JobNotFound(job_id.to_owned()))?;
        if record.state != RenderJobState::Running {
            return Err(QueueSpecError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                from: record.state,
                to: RenderJobState::Completed,
            });
        }
        let started_at_ms = record.current_started_at_ms.unwrap_or(finished_at_ms);
        if finished_at_ms < started_at_ms {
            return Err(QueueSpecError::InvalidJob(
                "任务完成时间不得早于本次启动时间".to_owned(),
            ));
        }
        record.history.push(AttemptAuditEntry {
            attempt_index: record.attempt_count,
            started_at_ms,
            ended_at_ms: finished_at_ms,
            failure_kind: None,
            reason: None,
            scheduled_backoff_ms: 0,
        });
        record.state = RenderJobState::Completed;
        record.current_started_at_ms = None;
        record.finished_at_ms = Some(finished_at_ms);
        Ok(())
    }

    pub fn fail_job(
        &mut self,
        job_id: &str,
        failure_kind: RenderFailureKind,
        reason: String,
        failed_at_ms: u64,
        jitter_seed: u64,
    ) -> Result<RenderJobState, QueueSpecError> {
        let current_dead_letters = self.dead_letters.len();
        let max_dead_letters = self.policy.max_dead_letter_size;
        let default_max_attempts = self.policy.backoff.max_attempts;
        let backoff_policy = self.policy.backoff.clone();

        let record = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| QueueSpecError::JobNotFound(job_id.to_owned()))?;
        if record.state != RenderJobState::Running {
            return Err(QueueSpecError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                from: record.state,
                to: RenderJobState::RetryWait,
            });
        }
        let started_at_ms = record.current_started_at_ms.unwrap_or(failed_at_ms);
        if failed_at_ms < started_at_ms {
            return Err(QueueSpecError::InvalidJob(
                "任务失败时间不得早于本次启动时间".to_owned(),
            ));
        }

        let effective_max_attempts = record
            .request
            .max_attempts_override
            .unwrap_or(default_max_attempts);
        let should_retry =
            failure_kind.is_retryable() && record.attempt_count < effective_max_attempts;

        let next_state = if should_retry {
            let delay_ms = backoff_policy.compute_delay_ms(record.attempt_count, jitter_seed)?;
            let next_eligible = failed_at_ms.checked_add(delay_ms).ok_or_else(|| {
                QueueSpecError::ArithmeticOverflow("计算下次重试时间时发生整数溢出".to_owned())
            })?;
            record.total_backoff_ms = record.total_backoff_ms.saturating_add(delay_ms);
            record.next_eligible_at_ms = next_eligible;
            record.state = RenderJobState::RetryWait;
            record.history.push(AttemptAuditEntry {
                attempt_index: record.attempt_count,
                started_at_ms,
                ended_at_ms: failed_at_ms,
                failure_kind: Some(failure_kind),
                reason: Some(reason.clone()),
                scheduled_backoff_ms: delay_ms,
            });
            RenderJobState::RetryWait
        } else {
            if current_dead_letters >= max_dead_letters {
                return Err(QueueSpecError::DeadLetterCapacityExceeded {
                    current: current_dead_letters,
                    max: max_dead_letters,
                });
            }
            record.state = RenderJobState::DeadLetter;
            record.finished_at_ms = Some(failed_at_ms);
            record.history.push(AttemptAuditEntry {
                attempt_index: record.attempt_count,
                started_at_ms,
                ended_at_ms: failed_at_ms,
                failure_kind: Some(failure_kind),
                reason: Some(reason.clone()),
                scheduled_backoff_ms: 0,
            });
            self.dead_letters.insert(job_id.to_owned());
            RenderJobState::DeadLetter
        };

        record.current_started_at_ms = None;
        record.last_failure_kind = Some(failure_kind);
        record.last_failure_reason = Some(reason);
        Ok(next_state)
    }

    pub fn requeue_dead_letter(
        &mut self,
        job_id: &str,
        now_ms: u64,
        reset_attempts: bool,
    ) -> Result<(), QueueSpecError> {
        let active_count = self.active_queue_count();
        if active_count >= self.policy.max_queue_size {
            return Err(QueueSpecError::QueueCapacityExceeded {
                current: active_count,
                max: self.policy.max_queue_size,
            });
        }
        let record = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| QueueSpecError::JobNotFound(job_id.to_owned()))?;
        if record.state != RenderJobState::DeadLetter {
            return Err(QueueSpecError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                from: record.state,
                to: RenderJobState::Pending,
            });
        }
        self.dead_letters.remove(job_id);
        record.state = RenderJobState::Pending;
        record.next_eligible_at_ms = now_ms;
        record.finished_at_ms = None;
        record.current_started_at_ms = None;
        if reset_attempts {
            record.attempt_count = 0;
        }
        Ok(())
    }

    pub fn cancel_job(
        &mut self,
        job_id: &str,
        now_ms: u64,
        reason: String,
    ) -> Result<(), QueueSpecError> {
        let record = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| QueueSpecError::JobNotFound(job_id.to_owned()))?;
        if record.state.is_terminal() {
            return Err(QueueSpecError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                from: record.state,
                to: RenderJobState::Cancelled,
            });
        }
        record.state = RenderJobState::Cancelled;
        record.current_started_at_ms = None;
        record.finished_at_ms = Some(now_ms);
        record.last_failure_kind = Some(RenderFailureKind::CancelledByUser);
        record.last_failure_reason = Some(reason);
        Ok(())
    }

    pub fn get_job(&self, job_id: &str) -> Option<&RenderJobRecord> {
        self.jobs.get(job_id)
    }

    pub fn running_count(&self) -> usize {
        self.jobs
            .values()
            .filter(|r| r.state == RenderJobState::Running)
            .count()
    }

    pub fn active_queue_count(&self) -> usize {
        self.jobs
            .values()
            .filter(|r| {
                matches!(
                    r.state,
                    RenderJobState::Pending | RenderJobState::Running | RenderJobState::RetryWait
                )
            })
            .count()
    }

    pub fn telemetry_snapshot(&self, now_ms: u64) -> QueueTelemetrySnapshot {
        let mut pending_count = 0_usize;
        let mut running_count = 0_usize;
        let mut retry_wait_count = 0_usize;
        let mut completed_count = 0_usize;
        let mut dead_letter_count = 0_usize;
        let mut cancelled_count = 0_usize;
        let mut pending_by_priority: BTreeMap<RenderPriority, usize> = BTreeMap::new();
        let mut total_backoff_ms = 0_u64;
        let mut max_wait_ms = 0_u64;

        for record in self.jobs.values() {
            total_backoff_ms = total_backoff_ms.saturating_add(record.total_backoff_ms);
            match record.state {
                RenderJobState::Pending => {
                    pending_count += 1;
                    *pending_by_priority
                        .entry(record.request.priority)
                        .or_insert(0) += 1;
                    let waited = now_ms.saturating_sub(record.request.enqueued_at_ms);
                    if waited > max_wait_ms {
                        max_wait_ms = waited;
                    }
                }
                RenderJobState::Running => running_count += 1,
                RenderJobState::RetryWait => {
                    retry_wait_count += 1;
                    let waited = now_ms.saturating_sub(record.request.enqueued_at_ms);
                    if waited > max_wait_ms {
                        max_wait_ms = waited;
                    }
                }
                RenderJobState::Completed => completed_count += 1,
                RenderJobState::DeadLetter => dead_letter_count += 1,
                RenderJobState::Cancelled => cancelled_count += 1,
            }
        }

        QueueTelemetrySnapshot {
            pending_count,
            running_count,
            retry_wait_count,
            completed_count,
            dead_letter_count,
            cancelled_count,
            pending_by_priority,
            total_backoff_ms,
            max_wait_ms,
        }
    }
}

#[cfg(test)]
mod tests;
