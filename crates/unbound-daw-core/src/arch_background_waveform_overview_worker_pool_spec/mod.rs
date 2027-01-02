use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_WORKERS: usize = 1;
const MAX_WORKERS: usize = 64;
const MAX_QUEUE_LIMIT: usize = 10_000;
const MAX_RETRY_LIMIT: u8 = 8;
const MAX_BOOST_VALUE: u8 = 100;
const BOOST_SCORE_UNIT: u64 = 12;
const AGING_SCORE_CAP: u64 = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverviewPriority {
    BackgroundPrefetch = 0,
    OffscreenTimeline = 1,
    VisibleTrack = 2,
    PlayheadAdjacent = 3,
    ActiveEditing = 4,
}

impl OverviewPriority {
    pub fn base_weight(self) -> u32 {
        match self {
            Self::BackgroundPrefetch => 10,
            Self::OffscreenTimeline => 30,
            Self::VisibleTrack => 70,
            Self::PlayheadAdjacent => 120,
            Self::ActiveEditing => 200,
        }
    }

    pub fn as_label(self) -> &'static str {
        match self {
            Self::BackgroundPrefetch => "后台预取",
            Self::OffscreenTimeline => "离屏时间轴",
            Self::VisibleTrack => "可见轨道",
            Self::PlayheadAdjacent => "播放头邻域",
            Self::ActiveEditing => "当前编辑区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverviewChannelMode {
    Mono,
    StereoSplit,
    MidSide,
    DownmixedPeak,
}

impl OverviewChannelMode {
    pub fn tag(self) -> u8 {
        match self {
            Self::Mono => 0,
            Self::StereoSplit => 1,
            Self::MidSide => 2,
            Self::DownmixedPeak => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Cancelling,
    Cancelled,
    Completed,
    Failed,
}

impl JobState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Cancelled | Self::Completed | Self::Failed)
    }

    pub fn as_label(self) -> &'static str {
        match self {
            Self::Queued => "排队中",
            Self::Running => "渲染中",
            Self::Cancelling => "取消中",
            Self::Cancelled => "已取消",
            Self::Completed => "已完成",
            Self::Failed => "已失败",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationReason {
    ClipDeleted,
    RegionReplaced,
    ZoomChanged,
    ProjectClosed,
    ViewportScrolledOut,
    SupersededByHigherRevision,
    UserAborted,
}

impl CancellationReason {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::ClipDeleted => "片段已删除",
            Self::RegionReplaced => "音频选区已替换",
            Self::ZoomChanged => "时间轴缩放已变更",
            Self::ProjectClosed => "工程已关闭",
            Self::ViewportScrolledOut => "视口已滚出",
            Self::SupersededByHigherRevision => "已被新版本替代",
            Self::UserAborted => "用户主动中止",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchDecision {
    Dispatched { worker_id: u32, job_id: u64 },
    QueueEmpty,
    AllWorkersBusy { active_workers: usize },
    SkippedCancelled { job_id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformWorkerPoolError {
    InvalidWorkerLimit {
        requested: usize,
        min: usize,
        max: usize,
    },
    InvalidQueueCapacity {
        requested: usize,
        max: usize,
    },
    InvalidMaxRetries {
        requested: u8,
        max: u8,
    },
    InvalidFrameRange {
        start_frame: u64,
        end_frame: u64,
    },
    InvalidZoomScale {
        samples_per_pixel: u32,
    },
    InvalidBudget {
        requested: u32,
    },
    QueueCapacityExceeded {
        current: usize,
        capacity: usize,
    },
    JobNotFound {
        job_id: u64,
    },
    JobAlreadyTerminal {
        job_id: u64,
        state: JobState,
    },
    TokenNotFound {
        token_id: u64,
    },
    InvalidPriorityBoost {
        current: u8,
        boost: u8,
        max: u8,
    },
    WorkerNotAssigned {
        worker_id: u32,
        job_id: u64,
    },
    InvalidProgress {
        completed_bins: u32,
        total_bins: u32,
    },
    ZeroBinsRequested,
    StaleRevision {
        clip_id: u64,
        latest: u64,
        actual: u64,
    },
}

impl fmt::Display for WaveformWorkerPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWorkerLimit {
                requested,
                min,
                max,
            } => {
                write!(f, "工作线程上限无效：{requested}，允许范围为 {min}..={max}")
            }
            Self::InvalidQueueCapacity { requested, max } => {
                write!(f, "队列容量无效：{requested}，允许范围为 1..={max}")
            }
            Self::InvalidMaxRetries { requested, max } => {
                write!(f, "最大重试次数无效：{requested}，允许范围为 0..={max}")
            }
            Self::InvalidFrameRange {
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "采样帧范围无效：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
                )
            }
            Self::InvalidZoomScale { samples_per_pixel } => {
                write!(
                    f,
                    "缩放比例无效：每像素采样数必须大于 0，当前为 {samples_per_pixel}"
                )
            }
            Self::InvalidBudget { requested } => {
                write!(f, "单周期分桶预算无效：必须大于 0，当前为 {requested}")
            }
            Self::QueueCapacityExceeded { current, capacity } => {
                write!(f, "工作池队列已满：当前排队数 {current}，上限 {capacity}")
            }
            Self::JobNotFound { job_id } => {
                write!(f, "未找到指定渲染任务：{job_id}")
            }
            Self::JobAlreadyTerminal { job_id, state } => {
                write!(
                    f,
                    "渲染任务 {job_id} 已处于终态（{}），无法继续变更",
                    state.as_label()
                )
            }
            Self::TokenNotFound { token_id } => {
                write!(f, "未找到指定取消令牌：{token_id}")
            }
            Self::InvalidPriorityBoost {
                current,
                boost,
                max,
            } => {
                write!(
                    f,
                    "优先级提权值无效：当前 {current}，增量 {boost}，上限 {max}"
                )
            }
            Self::WorkerNotAssigned { worker_id, job_id } => {
                write!(f, "工作线程 {worker_id} 未绑定渲染任务 {job_id}")
            }
            Self::InvalidProgress {
                completed_bins,
                total_bins,
            } => {
                write!(
                    f,
                    "渲染进度越界：已完成分桶 {completed_bins} 超过总分桶数 {total_bins}"
                )
            }
            Self::ZeroBinsRequested => {
                write!(f, "请求渲染的波形分桶数必须大于 0")
            }
            Self::StaleRevision {
                clip_id,
                latest,
                actual,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的版本已过期：最新为 {latest}，请求为 {actual}"
                )
            }
        }
    }
}

impl Error for WaveformWorkerPoolError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerPoolConfig {
    pub max_workers: usize,
    pub max_queue_len: usize,
    pub starvation_aging_ticks: u64,
    pub max_retries: u8,
    pub per_tick_bin_budget: u32,
    pub preempt_on_active_edit: bool,
}

impl Default for WorkerPoolConfig {
    fn default() -> Self {
        Self {
            max_workers: 4,
            max_queue_len: 512,
            starvation_aging_ticks: 8,
            max_retries: 2,
            per_tick_bin_budget: 256,
            preempt_on_active_edit: true,
        }
    }
}

impl WorkerPoolConfig {
    pub fn validate(&self) -> Result<(), WaveformWorkerPoolError> {
        if self.max_workers < MIN_WORKERS || self.max_workers > MAX_WORKERS {
            return Err(WaveformWorkerPoolError::InvalidWorkerLimit {
                requested: self.max_workers,
                min: MIN_WORKERS,
                max: MAX_WORKERS,
            });
        }
        if self.max_queue_len == 0 || self.max_queue_len > MAX_QUEUE_LIMIT {
            return Err(WaveformWorkerPoolError::InvalidQueueCapacity {
                requested: self.max_queue_len,
                max: MAX_QUEUE_LIMIT,
            });
        }
        if self.max_retries > MAX_RETRY_LIMIT {
            return Err(WaveformWorkerPoolError::InvalidMaxRetries {
                requested: self.max_retries,
                max: MAX_RETRY_LIMIT,
            });
        }
        if self.per_tick_bin_budget == 0 {
            return Err(WaveformWorkerPoolError::InvalidBudget {
                requested: self.per_tick_bin_budget,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewRequest {
    pub clip_id: u64,
    pub source_revision: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub samples_per_pixel: u32,
    pub total_bins: u32,
    pub channel_mode: OverviewChannelMode,
    pub priority: OverviewPriority,
}

impl OverviewRequest {
    pub fn validate(&self) -> Result<(), WaveformWorkerPoolError> {
        if self.start_frame >= self.end_frame {
            return Err(WaveformWorkerPoolError::InvalidFrameRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
            });
        }
        if self.samples_per_pixel == 0 {
            return Err(WaveformWorkerPoolError::InvalidZoomScale {
                samples_per_pixel: self.samples_per_pixel,
            });
        }
        if self.total_bins == 0 {
            return Err(WaveformWorkerPoolError::ZeroBinsRequested);
        }
        Ok(())
    }

    pub fn cache_key(&self) -> OverviewCacheKey {
        OverviewCacheKey {
            clip_id: self.clip_id,
            source_revision: self.source_revision,
            start_frame: self.start_frame,
            end_frame: self.end_frame,
            samples_per_pixel: self.samples_per_pixel,
            channel_mode_tag: self.channel_mode.tag(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OverviewCacheKey {
    pub clip_id: u64,
    pub source_revision: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub samples_per_pixel: u32,
    pub channel_mode_tag: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancellationTokenRecord {
    pub token_id: u64,
    pub clip_id: u64,
    pub parent_token_id: Option<u64>,
    pub cancelled: bool,
    pub reason: Option<CancellationReason>,
    pub cancelled_at_tick: Option<u64>,
    pub linked_jobs: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewJob {
    pub job_id: u64,
    pub token_id: u64,
    pub cache_key: OverviewCacheKey,
    pub priority: OverviewPriority,
    pub priority_boost: u8,
    pub state: JobState,
    pub enqueued_at_tick: u64,
    pub started_at_tick: Option<u64>,
    pub finished_at_tick: Option<u64>,
    pub assigned_worker: Option<u32>,
    pub completed_bins: u32,
    pub total_bins: u32,
    pub retry_count: u8,
    pub cancel_reason: Option<CancellationReason>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PoolMetrics {
    pub submitted_total: u64,
    pub deduplicated_total: u64,
    pub dispatched_total: u64,
    pub completed_total: u64,
    pub cancelled_total: u64,
    pub failed_total: u64,
    pub retried_total: u64,
    pub preempted_total: u64,
    pub queued_count: usize,
    pub running_count: usize,
    pub cancelling_count: usize,
    pub completed_bins_total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitOutcome {
    pub job_id: u64,
    pub token_id: u64,
    pub deduplicated: bool,
    pub upgraded_priority: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancellationSummary {
    pub root_token_id: u64,
    pub cancelled_tokens: BTreeSet<u64>,
    pub cancelled_jobs: BTreeSet<u64>,
    pub marked_cancelling_jobs: BTreeSet<u64>,
}

#[derive(Debug, Clone)]
pub struct OverviewWorkerPool {
    config: WorkerPoolConfig,
    current_tick: u64,
    next_job_id: u64,
    next_token_id: u64,
    next_worker_id: u32,
    jobs: BTreeMap<u64, OverviewJob>,
    tokens: BTreeMap<u64, CancellationTokenRecord>,
    token_children: BTreeMap<u64, BTreeSet<u64>>,
    active_by_key: BTreeMap<OverviewCacheKey, u64>,
    latest_revision_by_clip: BTreeMap<u64, u64>,
    active_workers: BTreeMap<u32, u64>,
    metrics: PoolMetrics,
}

impl OverviewWorkerPool {
    pub fn new(config: WorkerPoolConfig) -> Result<Self, WaveformWorkerPoolError> {
        config.validate()?;
        Ok(Self {
            config,
            current_tick: 0,
            next_job_id: 1,
            next_token_id: 1,
            next_worker_id: 1,
            jobs: BTreeMap::new(),
            tokens: BTreeMap::new(),
            token_children: BTreeMap::new(),
            active_by_key: BTreeMap::new(),
            latest_revision_by_clip: BTreeMap::new(),
            active_workers: BTreeMap::new(),
            metrics: PoolMetrics::default(),
        })
    }

    pub fn config(&self) -> &WorkerPoolConfig {
        &self.config
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn advance_tick(&mut self, delta: u64) {
        self.current_tick = self.current_tick.saturating_add(delta);
    }

    pub fn create_token(
        &mut self,
        clip_id: u64,
        parent_token_id: Option<u64>,
    ) -> Result<u64, WaveformWorkerPoolError> {
        let mut parent_cancelled = false;
        let mut parent_reason = None;
        if let Some(parent_id) = parent_token_id {
            let parent =
                self.tokens
                    .get(&parent_id)
                    .ok_or(WaveformWorkerPoolError::TokenNotFound {
                        token_id: parent_id,
                    })?;
            parent_cancelled = parent.cancelled;
            parent_reason = parent.reason;
        }
        let token_id = self.next_token_id;
        self.next_token_id = self.next_token_id.saturating_add(1);
        let record = CancellationTokenRecord {
            token_id,
            clip_id,
            parent_token_id,
            cancelled: parent_cancelled,
            reason: parent_reason,
            cancelled_at_tick: if parent_cancelled {
                Some(self.current_tick)
            } else {
                None
            },
            linked_jobs: BTreeSet::new(),
        };
        self.tokens.insert(token_id, record);
        if let Some(parent_id) = parent_token_id {
            self.token_children
                .entry(parent_id)
                .or_default()
                .insert(token_id);
        }
        Ok(token_id)
    }

    pub fn submit(
        &mut self,
        request: OverviewRequest,
        parent_token_id: Option<u64>,
    ) -> Result<SubmitOutcome, WaveformWorkerPoolError> {
        request.validate()?;
        if let Some(&latest) = self.latest_revision_by_clip.get(&request.clip_id)
            && request.source_revision < latest
        {
            return Err(WaveformWorkerPoolError::StaleRevision {
                clip_id: request.clip_id,
                latest,
                actual: request.source_revision,
            });
        }

        let cache_key = request.cache_key();
        if let Some(&existing_id) = self.active_by_key.get(&cache_key)
            && let Some(existing) = self.jobs.get_mut(&existing_id)
            && !existing.state.is_terminal()
        {
            let mut upgraded_priority = false;
            if request.priority > existing.priority {
                existing.priority = request.priority;
                upgraded_priority = true;
            }
            self.metrics.deduplicated_total = self.metrics.deduplicated_total.saturating_add(1);
            return Ok(SubmitOutcome {
                job_id: existing.job_id,
                token_id: existing.token_id,
                deduplicated: true,
                upgraded_priority,
            });
        }

        let queued_now = self.queued_count();
        if queued_now >= self.config.max_queue_len {
            return Err(WaveformWorkerPoolError::QueueCapacityExceeded {
                current: queued_now,
                capacity: self.config.max_queue_len,
            });
        }

        let token_id = self.create_token(request.clip_id, parent_token_id)?;
        let inherited_cancel = self
            .tokens
            .get(&token_id)
            .and_then(|t| if t.cancelled { t.reason } else { None });

        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);
        let initial_state = if inherited_cancel.is_some() {
            JobState::Cancelled
        } else {
            JobState::Queued
        };
        let finished_at_tick = if inherited_cancel.is_some() {
            Some(self.current_tick)
        } else {
            None
        };

        let job = OverviewJob {
            job_id,
            token_id,
            cache_key,
            priority: request.priority,
            priority_boost: 0,
            state: initial_state,
            enqueued_at_tick: self.current_tick,
            started_at_tick: None,
            finished_at_tick,
            assigned_worker: None,
            completed_bins: 0,
            total_bins: request.total_bins,
            retry_count: 0,
            cancel_reason: inherited_cancel,
            last_error: None,
        };

        self.jobs.insert(job_id, job);
        if let Some(tok) = self.tokens.get_mut(&token_id) {
            tok.linked_jobs.insert(job_id);
        }
        self.metrics.submitted_total = self.metrics.submitted_total.saturating_add(1);
        if initial_state == JobState::Cancelled {
            self.metrics.cancelled_total = self.metrics.cancelled_total.saturating_add(1);
        } else {
            self.active_by_key.insert(cache_key, job_id);
            let latest_entry = self
                .latest_revision_by_clip
                .entry(request.clip_id)
                .or_insert(request.source_revision);
            if request.source_revision > *latest_entry {
                *latest_entry = request.source_revision;
            }
        }

        Ok(SubmitOutcome {
            job_id,
            token_id,
            deduplicated: false,
            upgraded_priority: false,
        })
    }

    pub fn effective_score(&self, job: &OverviewJob) -> u64 {
        let base = u64::from(job.priority.base_weight());
        let boost = u64::from(job.priority_boost).saturating_mul(BOOST_SCORE_UNIT);
        let aging = if self.config.starvation_aging_ticks > 0 && job.state == JobState::Queued {
            let wait_ticks = self.current_tick.saturating_sub(job.enqueued_at_tick);
            let steps = wait_ticks / self.config.starvation_aging_ticks;
            steps.saturating_mul(10).min(AGING_SCORE_CAP)
        } else {
            0
        };
        base.saturating_add(boost).saturating_add(aging)
    }

    pub fn queued_job_ids_sorted(&self) -> Vec<u64> {
        let mut candidates: Vec<(u64, u64)> = self
            .jobs
            .values()
            .filter(|job| job.state == JobState::Queued)
            .map(|job| (self.effective_score(job), job.job_id))
            .collect();
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        candidates.into_iter().map(|(_, job_id)| job_id).collect()
    }

    pub fn preempt_lowest_if_needed(
        &mut self,
        incoming_priority: OverviewPriority,
    ) -> Option<(u32, u64)> {
        if !self.config.preempt_on_active_edit
            || incoming_priority != OverviewPriority::ActiveEditing
        {
            return None;
        }
        if self.active_workers.len() < self.config.max_workers {
            return None;
        }
        let mut victim: Option<(u64, u32, u64)> = None;
        for (&worker_id, &job_id) in &self.active_workers {
            if let Some(job) = self.jobs.get(&job_id)
                && job.state == JobState::Running
                && job.priority < OverviewPriority::VisibleTrack
            {
                let score = self.effective_score(job);
                match victim {
                    None => victim = Some((score, worker_id, job_id)),
                    Some((best_score, _, best_job_id))
                        if score < best_score || (score == best_score && job_id > best_job_id) =>
                    {
                        victim = Some((score, worker_id, job_id));
                    }
                    Some(_) => {}
                }
            }
        }
        let (_, worker_id, job_id) = victim?;
        self.active_workers.remove(&worker_id);
        if let Some(job) = self.jobs.get_mut(&job_id) {
            job.state = JobState::Queued;
            job.assigned_worker = None;
        }
        self.metrics.preempted_total = self.metrics.preempted_total.saturating_add(1);
        Some((worker_id, job_id))
    }

    pub fn dispatch_next(&mut self) -> DispatchDecision {
        if self.active_workers.len() >= self.config.max_workers {
            return DispatchDecision::AllWorkersBusy {
                active_workers: self.active_workers.len(),
            };
        }
        let ordered = self.queued_job_ids_sorted();
        let Some(&job_id) = ordered.first() else {
            return DispatchDecision::QueueEmpty;
        };

        let token_cancel = self.jobs.get(&job_id).and_then(|job| {
            self.tokens
                .get(&job.token_id)
                .and_then(|tok| if tok.cancelled { tok.reason } else { None })
        });
        if let Some(reason) = token_cancel {
            if let Some(job) = self.jobs.get_mut(&job_id) {
                job.state = JobState::Cancelled;
                job.cancel_reason = Some(reason);
                job.finished_at_tick = Some(self.current_tick);
                self.active_by_key.remove(&job.cache_key);
                self.metrics.cancelled_total = self.metrics.cancelled_total.saturating_add(1);
            }
            return DispatchDecision::SkippedCancelled { job_id };
        }

        let worker_id = self.next_worker_id;
        self.next_worker_id = self.next_worker_id.saturating_add(1);
        if let Some(job) = self.jobs.get_mut(&job_id) {
            job.state = JobState::Running;
            job.assigned_worker = Some(worker_id);
            job.started_at_tick = Some(self.current_tick);
        }
        self.active_workers.insert(worker_id, job_id);
        self.metrics.dispatched_total = self.metrics.dispatched_total.saturating_add(1);
        DispatchDecision::Dispatched { worker_id, job_id }
    }

    pub fn dispatch_batch(&mut self) -> Vec<DispatchDecision> {
        let mut decisions = Vec::new();
        while self.active_workers.len() < self.config.max_workers {
            let decision = self.dispatch_next();
            let stop = matches!(
                decision,
                DispatchDecision::QueueEmpty | DispatchDecision::AllWorkersBusy { .. }
            );
            decisions.push(decision);
            if stop {
                break;
            }
        }
        decisions
    }

    pub fn report_progress(
        &mut self,
        worker_id: u32,
        job_id: u64,
        completed_bins: u32,
    ) -> Result<bool, WaveformWorkerPoolError> {
        let job = self
            .jobs
            .get_mut(&job_id)
            .ok_or(WaveformWorkerPoolError::JobNotFound { job_id })?;
        if job.state.is_terminal() {
            return Err(WaveformWorkerPoolError::JobAlreadyTerminal {
                job_id,
                state: job.state,
            });
        }
        if job.assigned_worker != Some(worker_id) {
            return Err(WaveformWorkerPoolError::WorkerNotAssigned { worker_id, job_id });
        }
        if completed_bins > job.total_bins {
            return Err(WaveformWorkerPoolError::InvalidProgress {
                completed_bins,
                total_bins: job.total_bins,
            });
        }
        if completed_bins > job.completed_bins {
            let delta = u64::from(completed_bins.saturating_sub(job.completed_bins));
            self.metrics.completed_bins_total =
                self.metrics.completed_bins_total.saturating_add(delta);
            job.completed_bins = completed_bins;
        }
        Ok(job.state == JobState::Cancelling)
    }

    pub fn complete_job(
        &mut self,
        worker_id: u32,
        job_id: u64,
    ) -> Result<(), WaveformWorkerPoolError> {
        let (cache_key, remaining_bins, was_cancelling) = {
            let job = self
                .jobs
                .get_mut(&job_id)
                .ok_or(WaveformWorkerPoolError::JobNotFound { job_id })?;
            if job.state.is_terminal() {
                return Err(WaveformWorkerPoolError::JobAlreadyTerminal {
                    job_id,
                    state: job.state,
                });
            }
            if job.assigned_worker != Some(worker_id) {
                return Err(WaveformWorkerPoolError::WorkerNotAssigned { worker_id, job_id });
            }
            let was_cancelling = job.state == JobState::Cancelling;
            let remaining = if was_cancelling {
                0
            } else {
                let delta = u64::from(job.total_bins.saturating_sub(job.completed_bins));
                job.completed_bins = job.total_bins;
                delta
            };
            job.state = if was_cancelling {
                JobState::Cancelled
            } else {
                JobState::Completed
            };
            job.assigned_worker = None;
            job.finished_at_tick = Some(self.current_tick);
            (job.cache_key, remaining, was_cancelling)
        };
        self.active_workers.remove(&worker_id);
        self.active_by_key.remove(&cache_key);
        if was_cancelling {
            self.metrics.cancelled_total = self.metrics.cancelled_total.saturating_add(1);
        } else {
            self.metrics.completed_bins_total = self
                .metrics
                .completed_bins_total
                .saturating_add(remaining_bins);
            self.metrics.completed_total = self.metrics.completed_total.saturating_add(1);
        }
        Ok(())
    }

    pub fn fail_job(
        &mut self,
        worker_id: u32,
        job_id: u64,
        error_message: &str,
        retryable: bool,
    ) -> Result<JobState, WaveformWorkerPoolError> {
        let (cache_key, next_state) = {
            let job = self
                .jobs
                .get_mut(&job_id)
                .ok_or(WaveformWorkerPoolError::JobNotFound { job_id })?;
            if job.state.is_terminal() {
                return Err(WaveformWorkerPoolError::JobAlreadyTerminal {
                    job_id,
                    state: job.state,
                });
            }
            if job.assigned_worker != Some(worker_id) {
                return Err(WaveformWorkerPoolError::WorkerNotAssigned { worker_id, job_id });
            }
            job.assigned_worker = None;
            job.last_error = Some(error_message.to_owned());
            if job.state == JobState::Cancelling {
                job.state = JobState::Cancelled;
                job.finished_at_tick = Some(self.current_tick);
                (job.cache_key, JobState::Cancelled)
            } else if retryable && job.retry_count < self.config.max_retries {
                job.retry_count = job.retry_count.saturating_add(1);
                job.state = JobState::Queued;
                job.enqueued_at_tick = self.current_tick;
                (job.cache_key, JobState::Queued)
            } else {
                job.state = JobState::Failed;
                job.finished_at_tick = Some(self.current_tick);
                (job.cache_key, JobState::Failed)
            }
        };
        self.active_workers.remove(&worker_id);
        match next_state {
            JobState::Queued => {
                self.metrics.retried_total = self.metrics.retried_total.saturating_add(1);
            }
            JobState::Cancelled => {
                self.active_by_key.remove(&cache_key);
                self.metrics.cancelled_total = self.metrics.cancelled_total.saturating_add(1);
            }
            JobState::Failed => {
                self.active_by_key.remove(&cache_key);
                self.metrics.failed_total = self.metrics.failed_total.saturating_add(1);
            }
            _ => {}
        }
        Ok(next_state)
    }

    pub fn cancel_token(
        &mut self,
        token_id: u64,
        reason: CancellationReason,
    ) -> Result<CancellationSummary, WaveformWorkerPoolError> {
        if !self.tokens.contains_key(&token_id) {
            return Err(WaveformWorkerPoolError::TokenNotFound { token_id });
        }
        let mut stack = vec![token_id];
        let mut visited = BTreeSet::new();
        let mut cancelled_tokens = BTreeSet::new();
        let mut cancelled_jobs = BTreeSet::new();
        let mut marked_cancelling_jobs = BTreeSet::new();

        while let Some(current_id) = stack.pop() {
            if !visited.insert(current_id) {
                continue;
            }
            let linked_jobs = if let Some(tok) = self.tokens.get_mut(&current_id) {
                if !tok.cancelled {
                    tok.cancelled = true;
                    tok.reason = Some(reason);
                    tok.cancelled_at_tick = Some(self.current_tick);
                }
                cancelled_tokens.insert(current_id);
                tok.linked_jobs.clone()
            } else {
                BTreeSet::new()
            };

            for job_id in linked_jobs {
                if let Some(job) = self.jobs.get_mut(&job_id) {
                    match job.state {
                        JobState::Queued => {
                            job.state = JobState::Cancelled;
                            job.cancel_reason = Some(reason);
                            job.finished_at_tick = Some(self.current_tick);
                            self.active_by_key.remove(&job.cache_key);
                            self.metrics.cancelled_total =
                                self.metrics.cancelled_total.saturating_add(1);
                            cancelled_jobs.insert(job_id);
                        }
                        JobState::Running => {
                            job.state = JobState::Cancelling;
                            job.cancel_reason = Some(reason);
                            marked_cancelling_jobs.insert(job_id);
                        }
                        JobState::Cancelling => {
                            marked_cancelling_jobs.insert(job_id);
                        }
                        JobState::Cancelled | JobState::Completed | JobState::Failed => {}
                    }
                }
            }

            if let Some(children) = self.token_children.get(&current_id) {
                for &child_id in children {
                    stack.push(child_id);
                }
            }
        }

        Ok(CancellationSummary {
            root_token_id: token_id,
            cancelled_tokens,
            cancelled_jobs,
            marked_cancelling_jobs,
        })
    }

    pub fn acknowledge_cancel(
        &mut self,
        worker_id: u32,
        job_id: u64,
    ) -> Result<(), WaveformWorkerPoolError> {
        let cache_key = {
            let job = self
                .jobs
                .get_mut(&job_id)
                .ok_or(WaveformWorkerPoolError::JobNotFound { job_id })?;
            if job.state.is_terminal() {
                return Err(WaveformWorkerPoolError::JobAlreadyTerminal {
                    job_id,
                    state: job.state,
                });
            }
            if job.assigned_worker != Some(worker_id) {
                return Err(WaveformWorkerPoolError::WorkerNotAssigned { worker_id, job_id });
            }
            job.state = JobState::Cancelled;
            job.assigned_worker = None;
            job.finished_at_tick = Some(self.current_tick);
            job.cache_key
        };
        self.active_workers.remove(&worker_id);
        self.active_by_key.remove(&cache_key);
        self.metrics.cancelled_total = self.metrics.cancelled_total.saturating_add(1);
        Ok(())
    }

    pub fn cancel_by_clip(&mut self, clip_id: u64, reason: CancellationReason) -> BTreeSet<u64> {
        let token_ids: Vec<u64> = self
            .tokens
            .values()
            .filter(|tok| tok.clip_id == clip_id && !tok.cancelled)
            .map(|tok| tok.token_id)
            .collect();
        let mut affected_jobs = BTreeSet::new();
        for token_id in token_ids {
            if let Ok(summary) = self.cancel_token(token_id, reason) {
                affected_jobs.extend(summary.cancelled_jobs);
                affected_jobs.extend(summary.marked_cancelling_jobs);
            }
        }
        affected_jobs
    }

    pub fn supersede_older_revisions(&mut self, clip_id: u64, new_revision: u64) -> BTreeSet<u64> {
        let latest = self
            .latest_revision_by_clip
            .entry(clip_id)
            .or_insert(new_revision);
        if new_revision > *latest {
            *latest = new_revision;
        }
        let stale_tokens: Vec<u64> = self
            .jobs
            .values()
            .filter(|job| {
                job.cache_key.clip_id == clip_id
                    && job.cache_key.source_revision < new_revision
                    && !job.state.is_terminal()
            })
            .map(|job| job.token_id)
            .collect();
        let mut affected_jobs = BTreeSet::new();
        for token_id in stale_tokens {
            if let Ok(summary) =
                self.cancel_token(token_id, CancellationReason::SupersededByHigherRevision)
            {
                affected_jobs.extend(summary.cancelled_jobs);
                affected_jobs.extend(summary.marked_cancelling_jobs);
            }
        }
        affected_jobs
    }

    pub fn boost_priority(
        &mut self,
        job_id: u64,
        boost: u8,
    ) -> Result<u8, WaveformWorkerPoolError> {
        let job = self
            .jobs
            .get_mut(&job_id)
            .ok_or(WaveformWorkerPoolError::JobNotFound { job_id })?;
        if job.state.is_terminal() {
            return Err(WaveformWorkerPoolError::JobAlreadyTerminal {
                job_id,
                state: job.state,
            });
        }
        let next = job.priority_boost.saturating_add(boost);
        if next > MAX_BOOST_VALUE {
            return Err(WaveformWorkerPoolError::InvalidPriorityBoost {
                current: job.priority_boost,
                boost,
                max: MAX_BOOST_VALUE,
            });
        }
        job.priority_boost = next;
        Ok(next)
    }

    pub fn is_token_cancelled(&self, token_id: u64) -> Result<bool, WaveformWorkerPoolError> {
        self.tokens
            .get(&token_id)
            .map(|tok| tok.cancelled)
            .ok_or(WaveformWorkerPoolError::TokenNotFound { token_id })
    }

    pub fn prune_terminal_jobs(&mut self, max_age_ticks: u64) -> usize {
        let cutoff = self.current_tick.saturating_sub(max_age_ticks);
        let to_remove: Vec<u64> = self
            .jobs
            .values()
            .filter(|job| {
                job.state.is_terminal() && job.finished_at_tick.is_some_and(|tick| tick <= cutoff)
            })
            .map(|job| job.job_id)
            .collect();
        for job_id in &to_remove {
            if let Some(removed) = self.jobs.remove(job_id)
                && let Some(tok) = self.tokens.get_mut(&removed.token_id)
            {
                tok.linked_jobs.remove(job_id);
            }
        }
        to_remove.len()
    }

    pub fn snapshot_metrics(&self) -> PoolMetrics {
        let mut metrics = self.metrics.clone();
        metrics.queued_count = self.queued_count();
        metrics.running_count = self
            .jobs
            .values()
            .filter(|job| job.state == JobState::Running)
            .count();
        metrics.cancelling_count = self
            .jobs
            .values()
            .filter(|job| job.state == JobState::Cancelling)
            .count();
        metrics
    }

    pub fn job(&self, job_id: u64) -> Option<&OverviewJob> {
        self.jobs.get(&job_id)
    }

    pub fn token(&self, token_id: u64) -> Option<&CancellationTokenRecord> {
        self.tokens.get(&token_id)
    }

    fn queued_count(&self) -> usize {
        self.jobs
            .values()
            .filter(|job| job.state == JobState::Queued)
            .count()
    }
}

#[cfg(test)]
mod tests;
