use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderOutputFormat {
    Wav,
    Flac,
    Aiff,
    Ogg,
}

impl RenderOutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Ogg => "ogg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverwritePolicy {
    Fail,
    Overwrite,
    RenameWithSuffix,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderFailureKind {
    IoTransient,
    PluginTimeout,
    ResourceBusy,
    OutOfDiskSpace,
    InvalidConfig,
    DependencyFailed,
    Cancelled,
}

impl RenderFailureKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::IoTransient => "临时读写错误",
            Self::PluginTimeout => "插件处理超时",
            Self::ResourceBusy => "系统资源繁忙",
            Self::OutOfDiskSpace => "磁盘空间不足",
            Self::InvalidConfig => "渲染配置无效",
            Self::DependencyFailed => "前置依赖失败",
            Self::Cancelled => "任务已被取消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderJobState {
    Pending,
    Running,
    RetryWaiting,
    Succeeded,
    Failed,
    Skipped,
    BlockedByDependency,
}

impl RenderJobState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Skipped | Self::BlockedByDependency
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "待执行",
            Self::Running => "渲染中",
            Self::RetryWaiting => "等待重试",
            Self::Succeeded => "已完成",
            Self::Failed => "已失败",
            Self::Skipped => "已跳过",
            Self::BlockedByDependency => "因依赖阻塞",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub multiplier: u32,
    pub retryable_kinds: BTreeSet<RenderFailureKind>,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        let mut retryable_kinds = BTreeSet::new();
        retryable_kinds.insert(RenderFailureKind::IoTransient);
        retryable_kinds.insert(RenderFailureKind::PluginTimeout);
        retryable_kinds.insert(RenderFailureKind::ResourceBusy);
        Self {
            max_retries: 3,
            base_backoff_ms: 500,
            max_backoff_ms: 10_000,
            multiplier: 2,
            retryable_kinds,
        }
    }
}

impl RetryPolicy {
    pub fn validate(&self) -> Result<(), RenderQueueError> {
        if self.max_retries > 0 && self.base_backoff_ms == 0 {
            return Err(RenderQueueError::InvalidRetryConfig(
                "启用重试时基础退避时间必须大于零".to_string(),
            ));
        }
        if self.multiplier == 0 {
            return Err(RenderQueueError::InvalidRetryConfig(
                "退避倍率必须大于零".to_string(),
            ));
        }
        if self.max_backoff_ms < self.base_backoff_ms {
            return Err(RenderQueueError::InvalidRetryConfig(
                "最大退避时间不能小于基础退避时间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn should_retry(&self, kind: RenderFailureKind, attempts_used: u32) -> bool {
        self.retryable_kinds.contains(&kind) && attempts_used <= self.max_retries
    }

    pub fn next_delay_ms(&self, attempt_number: u32) -> Option<u64> {
        if attempt_number == 0 || attempt_number > self.max_retries {
            return None;
        }
        let mut delay = self.base_backoff_ms;
        let factor = u64::from(self.multiplier);
        let mut step = 1u32;
        while step < attempt_number {
            delay = delay.saturating_mul(factor);
            if delay >= self.max_backoff_ms {
                return Some(self.max_backoff_ms);
            }
            step += 1;
        }
        Some(delay.min(self.max_backoff_ms))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderJobSpec {
    pub id: String,
    pub name: String,
    pub output_path: String,
    pub format: RenderOutputFormat,
    pub depends_on: BTreeSet<String>,
    pub priority: i32,
    pub estimated_duration_ms: u64,
    pub retry_override: Option<RetryPolicy>,
}

impl RenderJobSpec {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        output_path: impl Into<String>,
        format: RenderOutputFormat,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            output_path: output_path.into(),
            format,
            depends_on: BTreeSet::new(),
            priority: 0,
            estimated_duration_ms: 0,
            retry_override: None,
        }
    }

    pub fn with_dependency(mut self, dep_id: impl Into<String>) -> Self {
        self.depends_on.insert(dep_id.into());
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_estimated_duration_ms(mut self, duration_ms: u64) -> Self {
        self.estimated_duration_ms = duration_ms;
        self
    }

    pub fn with_retry_override(mut self, policy: RetryPolicy) -> Self {
        self.retry_override = Some(policy);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderQueueError {
    EmptyJobId,
    DuplicateJobId(String),
    EmptyOutputPath(String),
    SelfDependency(String),
    MissingDependency {
        job_id: String,
        dependency_id: String,
    },
    CycleDetected(Vec<String>),
    OutputPathConflict {
        path: String,
        existing_job_id: String,
        incoming_job_id: String,
    },
    UnknownJob(String),
    InvalidTransition {
        job_id: String,
        from: RenderJobState,
        to: RenderJobState,
    },
    InvalidRetryConfig(String),
    SuffixExhausted(String),
}

impl fmt::Display for RenderQueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyJobId => write!(f, "渲染任务标识不能为空"),
            Self::DuplicateJobId(id) => write!(f, "存在重复的渲染任务标识：{id}"),
            Self::EmptyOutputPath(id) => write!(f, "渲染任务 {id} 的输出路径不能为空"),
            Self::SelfDependency(id) => write!(f, "渲染任务 {id} 不能依赖自身"),
            Self::MissingDependency {
                job_id,
                dependency_id,
            } => write!(
                f,
                "渲染任务 {job_id} 引用了不存在的前置依赖：{dependency_id}"
            ),
            Self::CycleDetected(nodes) => {
                write!(f, "渲染依赖图中检测到循环依赖：{}", nodes.join(" -> "))
            }
            Self::OutputPathConflict {
                path,
                existing_job_id,
                incoming_job_id,
            } => write!(
                f,
                "输出路径 {path} 发生重名冲突，已被任务 {existing_job_id} 占用，与任务 {incoming_job_id} 冲突"
            ),
            Self::UnknownJob(id) => write!(f, "未找到指定的渲染任务：{id}"),
            Self::InvalidTransition { job_id, from, to } => write!(
                f,
                "渲染任务 {job_id} 状态流转无效：{} -> {}",
                from.label_zh(),
                to.label_zh()
            ),
            Self::InvalidRetryConfig(reason) => write!(f, "失败重试配置无效：{reason}"),
            Self::SuffixExhausted(path) => {
                write!(f, "输出路径 {path} 的自动重命名序号已耗尽")
            }
        }
    }
}

impl std::error::Error for RenderQueueError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictResolution {
    ResolvedPath {
        job_id: String,
        final_path: String,
        renamed: bool,
    },
    SkippedJob {
        job_id: String,
        original_path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRenderPlan {
    pub ordered_job_ids: Vec<String>,
    pub effective_paths: BTreeMap<String, String>,
    pub skipped_job_ids: BTreeSet<String>,
    pub conflict_resolutions: Vec<ConflictResolution>,
    pub dependency_depth: BTreeMap<String, usize>,
    pub parallel_waves: Vec<Vec<String>>,
    pub total_estimated_duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryDecision {
    Retry { next_attempt: u32, delay_ms: u64 },
    TerminalFailure { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSummary {
    pub total: usize,
    pub pending: usize,
    pub running: usize,
    pub retry_waiting: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub skipped: usize,
    pub blocked: usize,
}

#[derive(Debug, Clone)]
pub struct RenderQueueScheduler {
    jobs: BTreeMap<String, RenderJobSpec>,
    plan: BatchRenderPlan,
    states: BTreeMap<String, RenderJobState>,
    attempts: BTreeMap<String, u32>,
    last_errors: BTreeMap<String, String>,
    policy: OverwritePolicy,
    retry_policy: RetryPolicy,
}

pub fn normalize_output_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut normalized = String::with_capacity(trimmed.len());
    let mut prev_sep = false;
    for ch in trimmed.chars() {
        let mapped = if ch == '\\' { '/' } else { ch };
        if mapped == '/' {
            if !prev_sep {
                normalized.push('/');
            }
            prev_sep = true;
        } else {
            normalized.push(mapped);
            prev_sep = false;
        }
    }
    normalized
}

fn append_numeric_suffix(normalized_path: &str, suffix: u32) -> String {
    let (dir, file_name) = match normalized_path.rfind('/') {
        Some(idx) => (&normalized_path[..=idx], &normalized_path[idx + 1..]),
        None => ("", normalized_path),
    };
    let (stem, ext) = match file_name.rfind('.') {
        Some(dot) if dot > 0 => (&file_name[..dot], &file_name[dot..]),
        _ => (file_name, ""),
    };
    format!("{dir}{stem}_{suffix}{ext}")
}

fn validate_and_index_jobs(
    jobs: Vec<RenderJobSpec>,
) -> Result<BTreeMap<String, RenderJobSpec>, RenderQueueError> {
    let mut indexed = BTreeMap::new();
    for job in jobs {
        if job.id.trim().is_empty() {
            return Err(RenderQueueError::EmptyJobId);
        }
        if job.output_path.trim().is_empty() {
            return Err(RenderQueueError::EmptyOutputPath(job.id));
        }
        if let Some(ref retry) = job.retry_override {
            retry.validate()?;
        }
        if indexed.contains_key(&job.id) {
            return Err(RenderQueueError::DuplicateJobId(job.id));
        }
        indexed.insert(job.id.clone(), job);
    }

    for (job_id, job) in &indexed {
        for dep_id in &job.depends_on {
            if dep_id == job_id {
                return Err(RenderQueueError::SelfDependency(job_id.clone()));
            }
            if !indexed.contains_key(dep_id) {
                return Err(RenderQueueError::MissingDependency {
                    job_id: job_id.clone(),
                    dependency_id: dep_id.clone(),
                });
            }
        }
    }

    Ok(indexed)
}

fn sort_wave(nodes: &mut [String], jobs: &BTreeMap<String, RenderJobSpec>) {
    nodes.sort_by(|left, right| {
        let lp = jobs.get(left).map_or(0, |j| j.priority);
        let rp = jobs.get(right).map_or(0, |j| j.priority);
        rp.cmp(&lp).then_with(|| left.cmp(right))
    });
}

fn compute_topology(
    jobs: &BTreeMap<String, RenderJobSpec>,
) -> Result<(Vec<String>, BTreeMap<String, usize>, Vec<Vec<String>>), RenderQueueError> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in jobs.keys() {
        in_degree.insert(id.clone(), 0);
        dependents.insert(id.clone(), Vec::new());
    }

    for (id, job) in jobs {
        for dep in &job.depends_on {
            if let Some(deg) = in_degree.get_mut(id) {
                *deg += 1;
            }
            if let Some(list) = dependents.get_mut(dep) {
                list.push(id.clone());
            }
        }
    }

    let mut current_wave: Vec<String> = in_degree
        .iter()
        .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
        .collect();
    sort_wave(&mut current_wave, jobs);

    let mut ordered = Vec::with_capacity(jobs.len());
    let mut depth_map = BTreeMap::new();
    let mut waves = Vec::new();
    let mut depth = 0usize;

    while !current_wave.is_empty() {
        let mut next_wave = Vec::new();
        for id in &current_wave {
            ordered.push(id.clone());
            depth_map.insert(id.clone(), depth);
            if let Some(children) = dependents.get(id) {
                for child in children {
                    if let Some(deg) = in_degree.get_mut(child) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            next_wave.push(child.clone());
                        }
                    }
                }
            }
        }
        waves.push(current_wave);
        sort_wave(&mut next_wave, jobs);
        current_wave = next_wave;
        depth += 1;
    }

    if ordered.len() != jobs.len() {
        let mut remaining: Vec<String> = in_degree
            .into_iter()
            .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
            .collect();
        remaining.sort();
        return Err(RenderQueueError::CycleDetected(remaining));
    }

    Ok((ordered, depth_map, waves))
}

fn resolve_output_paths(
    ordered_ids: &[String],
    jobs: &BTreeMap<String, RenderJobSpec>,
    policy: OverwritePolicy,
) -> Result<
    (
        BTreeMap<String, String>,
        BTreeSet<String>,
        Vec<ConflictResolution>,
    ),
    RenderQueueError,
> {
    let mut occupied: BTreeMap<String, String> = BTreeMap::new();
    let mut effective_paths = BTreeMap::new();
    let mut skipped_job_ids = BTreeSet::new();
    let mut resolutions = Vec::new();
    let max_suffix = 1024u32;

    for job_id in ordered_ids {
        let job = match jobs.get(job_id) {
            Some(item) => item,
            None => return Err(RenderQueueError::UnknownJob(job_id.clone())),
        };
        let normalized = normalize_output_path(&job.output_path);
        match occupied.get(&normalized).cloned() {
            None => {
                occupied.insert(normalized.clone(), job_id.clone());
                effective_paths.insert(job_id.clone(), normalized.clone());
                resolutions.push(ConflictResolution::ResolvedPath {
                    job_id: job_id.clone(),
                    final_path: normalized,
                    renamed: false,
                });
            }
            Some(existing_job_id) => match policy {
                OverwritePolicy::Fail => {
                    return Err(RenderQueueError::OutputPathConflict {
                        path: normalized,
                        existing_job_id,
                        incoming_job_id: job_id.clone(),
                    });
                }
                OverwritePolicy::Overwrite => {
                    occupied.insert(normalized.clone(), job_id.clone());
                    effective_paths.insert(job_id.clone(), normalized.clone());
                    resolutions.push(ConflictResolution::ResolvedPath {
                        job_id: job_id.clone(),
                        final_path: normalized,
                        renamed: false,
                    });
                }
                OverwritePolicy::RenameWithSuffix => {
                    let mut chosen = None;
                    let mut idx = 1u32;
                    while idx <= max_suffix {
                        let candidate = append_numeric_suffix(&normalized, idx);
                        if !occupied.contains_key(&candidate) {
                            chosen = Some(candidate);
                            break;
                        }
                        idx += 1;
                    }
                    let final_path =
                        chosen.ok_or_else(|| RenderQueueError::SuffixExhausted(normalized))?;
                    occupied.insert(final_path.clone(), job_id.clone());
                    effective_paths.insert(job_id.clone(), final_path.clone());
                    resolutions.push(ConflictResolution::ResolvedPath {
                        job_id: job_id.clone(),
                        final_path,
                        renamed: true,
                    });
                }
                OverwritePolicy::Skip => {
                    skipped_job_ids.insert(job_id.clone());
                    resolutions.push(ConflictResolution::SkippedJob {
                        job_id: job_id.clone(),
                        original_path: normalized,
                    });
                }
            },
        }
    }

    Ok((effective_paths, skipped_job_ids, resolutions))
}

pub fn build_batch_render_plan(
    jobs: Vec<RenderJobSpec>,
    policy: OverwritePolicy,
) -> Result<BatchRenderPlan, RenderQueueError> {
    let indexed = validate_and_index_jobs(jobs)?;
    let (ordered_job_ids, dependency_depth, parallel_waves) = compute_topology(&indexed)?;
    let (effective_paths, skipped_job_ids, conflict_resolutions) =
        resolve_output_paths(&ordered_job_ids, &indexed, policy)?;

    let mut total_estimated_duration_ms = 0u64;
    for id in &ordered_job_ids {
        if !skipped_job_ids.contains(id) {
            if let Some(job) = indexed.get(id) {
                total_estimated_duration_ms =
                    total_estimated_duration_ms.saturating_add(job.estimated_duration_ms);
            }
        }
    }

    Ok(BatchRenderPlan {
        ordered_job_ids,
        effective_paths,
        skipped_job_ids,
        conflict_resolutions,
        dependency_depth,
        parallel_waves,
        total_estimated_duration_ms,
    })
}

impl RenderQueueScheduler {
    pub fn build(
        jobs: Vec<RenderJobSpec>,
        policy: OverwritePolicy,
        retry_policy: RetryPolicy,
    ) -> Result<Self, RenderQueueError> {
        retry_policy.validate()?;
        let indexed = validate_and_index_jobs(jobs)?;
        let (ordered_job_ids, dependency_depth, parallel_waves) = compute_topology(&indexed)?;
        let (effective_paths, skipped_job_ids, conflict_resolutions) =
            resolve_output_paths(&ordered_job_ids, &indexed, policy)?;

        let mut total_estimated_duration_ms = 0u64;
        let mut states = BTreeMap::new();
        let mut attempts = BTreeMap::new();
        for id in &ordered_job_ids {
            attempts.insert(id.clone(), 0);
            if skipped_job_ids.contains(id) {
                states.insert(id.clone(), RenderJobState::Skipped);
            } else {
                states.insert(id.clone(), RenderJobState::Pending);
                if let Some(job) = indexed.get(id) {
                    total_estimated_duration_ms =
                        total_estimated_duration_ms.saturating_add(job.estimated_duration_ms);
                }
            }
        }

        let plan = BatchRenderPlan {
            ordered_job_ids,
            effective_paths,
            skipped_job_ids,
            conflict_resolutions,
            dependency_depth,
            parallel_waves,
            total_estimated_duration_ms,
        };

        let mut scheduler = Self {
            jobs: indexed,
            plan,
            states,
            attempts,
            last_errors: BTreeMap::new(),
            policy,
            retry_policy,
        };
        scheduler.propagate_blocked_dependents();
        Ok(scheduler)
    }

    pub fn plan(&self) -> &BatchRenderPlan {
        &self.plan
    }

    pub fn policy(&self) -> OverwritePolicy {
        self.policy
    }

    pub fn default_retry_policy(&self) -> &RetryPolicy {
        &self.retry_policy
    }

    pub fn state_of(&self, job_id: &str) -> Option<RenderJobState> {
        self.states.get(job_id).copied()
    }

    pub fn attempts_of(&self, job_id: &str) -> Option<u32> {
        self.attempts.get(job_id).copied()
    }

    pub fn last_error_of(&self, job_id: &str) -> Option<&str> {
        self.last_errors.get(job_id).map(String::as_str)
    }

    pub fn next_runnable_jobs(&self) -> Vec<String> {
        let mut runnable = Vec::new();
        for id in &self.plan.ordered_job_ids {
            if self.states.get(id).copied() != Some(RenderJobState::Pending) {
                continue;
            }
            if let Some(job) = self.jobs.get(id) {
                let all_deps_done = job
                    .depends_on
                    .iter()
                    .all(|dep| self.states.get(dep).copied() == Some(RenderJobState::Succeeded));
                if all_deps_done {
                    runnable.push(id.clone());
                }
            }
        }
        sort_wave(&mut runnable, &self.jobs);
        runnable
    }

    pub fn mark_running(&mut self, job_id: &str) -> Result<(), RenderQueueError> {
        let current = self.require_state(job_id)?;
        if current != RenderJobState::Pending {
            return Err(RenderQueueError::InvalidTransition {
                job_id: job_id.to_string(),
                from: current,
                to: RenderJobState::Running,
            });
        }
        if let Some(job) = self.jobs.get(job_id) {
            let blocked = job
                .depends_on
                .iter()
                .any(|dep| self.states.get(dep).copied() != Some(RenderJobState::Succeeded));
            if blocked {
                return Err(RenderQueueError::InvalidTransition {
                    job_id: job_id.to_string(),
                    from: current,
                    to: RenderJobState::Running,
                });
            }
        }
        if let Some(count) = self.attempts.get_mut(job_id) {
            *count = count.saturating_add(1);
        }
        self.states
            .insert(job_id.to_string(), RenderJobState::Running);
        Ok(())
    }

    pub fn mark_succeeded(&mut self, job_id: &str) -> Result<(), RenderQueueError> {
        let current = self.require_state(job_id)?;
        if current != RenderJobState::Running {
            return Err(RenderQueueError::InvalidTransition {
                job_id: job_id.to_string(),
                from: current,
                to: RenderJobState::Succeeded,
            });
        }
        self.last_errors.remove(job_id);
        self.states
            .insert(job_id.to_string(), RenderJobState::Succeeded);
        Ok(())
    }

    pub fn record_failure(
        &mut self,
        job_id: &str,
        kind: RenderFailureKind,
        detail: &str,
    ) -> Result<RetryDecision, RenderQueueError> {
        let current = self.require_state(job_id)?;
        if current != RenderJobState::Running {
            return Err(RenderQueueError::InvalidTransition {
                job_id: job_id.to_string(),
                from: current,
                to: RenderJobState::Failed,
            });
        }
        let attempts_used = self.attempts.get(job_id).copied().unwrap_or(0);
        let policy = self
            .jobs
            .get(job_id)
            .and_then(|j| j.retry_override.as_ref())
            .unwrap_or(&self.retry_policy);

        let message = if detail.trim().is_empty() {
            kind.label_zh().to_string()
        } else {
            format!("{}：{detail}", kind.label_zh())
        };
        self.last_errors.insert(job_id.to_string(), message.clone());

        if policy.should_retry(kind, attempts_used) {
            if let Some(delay_ms) = policy.next_delay_ms(attempts_used) {
                self.states
                    .insert(job_id.to_string(), RenderJobState::RetryWaiting);
                return Ok(RetryDecision::Retry {
                    next_attempt: attempts_used.saturating_add(1),
                    delay_ms,
                });
            }
        }

        self.states
            .insert(job_id.to_string(), RenderJobState::Failed);
        self.propagate_blocked_dependents();
        Ok(RetryDecision::TerminalFailure { reason: message })
    }

    pub fn requeue_retry_waiting(&mut self, job_id: &str) -> Result<(), RenderQueueError> {
        let current = self.require_state(job_id)?;
        if current != RenderJobState::RetryWaiting {
            return Err(RenderQueueError::InvalidTransition {
                job_id: job_id.to_string(),
                from: current,
                to: RenderJobState::Pending,
            });
        }
        self.states
            .insert(job_id.to_string(), RenderJobState::Pending);
        Ok(())
    }

    pub fn is_complete(&self) -> bool {
        self.states.values().all(|state| state.is_terminal())
    }

    pub fn summary(&self) -> QueueSummary {
        let mut summary = QueueSummary {
            total: self.states.len(),
            pending: 0,
            running: 0,
            retry_waiting: 0,
            succeeded: 0,
            failed: 0,
            skipped: 0,
            blocked: 0,
        };
        for state in self.states.values() {
            match state {
                RenderJobState::Pending => summary.pending += 1,
                RenderJobState::Running => summary.running += 1,
                RenderJobState::RetryWaiting => summary.retry_waiting += 1,
                RenderJobState::Succeeded => summary.succeeded += 1,
                RenderJobState::Failed => summary.failed += 1,
                RenderJobState::Skipped => summary.skipped += 1,
                RenderJobState::BlockedByDependency => summary.blocked += 1,
            }
        }
        summary
    }

    fn require_state(&self, job_id: &str) -> Result<RenderJobState, RenderQueueError> {
        self.states
            .get(job_id)
            .copied()
            .ok_or_else(|| RenderQueueError::UnknownJob(job_id.to_string()))
    }

    fn propagate_blocked_dependents(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            for id in &self.plan.ordered_job_ids {
                if self.states.get(id).copied() != Some(RenderJobState::Pending) {
                    continue;
                }
                if let Some(job) = self.jobs.get(id) {
                    let blocked = job.depends_on.iter().any(|dep| {
                        matches!(
                            self.states.get(dep).copied(),
                            Some(
                                RenderJobState::Failed
                                    | RenderJobState::Skipped
                                    | RenderJobState::BlockedByDependency
                            )
                        )
                    });
                    if blocked {
                        self.states
                            .insert(id.clone(), RenderJobState::BlockedByDependency);
                        self.last_errors
                            .insert(id.clone(), "前置依赖未能成功完成".to_string());
                        changed = true;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
