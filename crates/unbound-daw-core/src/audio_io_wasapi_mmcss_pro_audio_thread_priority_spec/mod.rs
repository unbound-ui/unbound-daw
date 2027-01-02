use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const MAX_RESPONSIVENESS_PERCENT: u8 = 100;
const MIN_WARNING_PERCENT: u8 = 10;
const MAX_WARNING_PERCENT: u8 = 99;
const MAX_ACTIVE_HANDLES_LIMIT: usize = 1_024;
const DEFAULT_OVERHEAD_RESERVE_MIN_PCT: u8 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MmcssSpecError {
    InvalidTaskName(String),
    InvalidThreadId,
    InvalidHandleCapacity(usize),
    DuplicateThreadRegistration(u64),
    CapacityExceeded(usize),
    HandleNotFound(u64),
    InvalidStateTransition {
        handle_id: u64,
        from: HandleLifecycleState,
        to: HandleLifecycleState,
    },
    InvalidPriorityLevel(i8),
    InvalidTimeoutBudget(u64),
    InvalidDeadlineBudget(u64),
    InvalidWarningThreshold(u8),
    InvalidOverrunBurstLimit(u32),
    InvalidResponsivenessPercent(u8),
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    TimestampRegression {
        previous_us: u64,
        provided_us: u64,
    },
    HandleAlreadyTerminal(u64),
    CooldownNotElapsed {
        handle_id: u64,
        remaining_us: u64,
    },
    RetryLimitExceeded {
        handle_id: u64,
        max_attempts: u8,
    },
    FallbackDisabled(u64),
    NonRealtimeTaskClassNotAllowed(MmcssTaskClass),
    InvalidSilenceThreshold(u64),
}

impl fmt::Display for MmcssSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTaskName(name) => write!(f, "无效的 MMCSS 任务特征名称：{name}"),
            Self::InvalidThreadId => write!(f, "音频线程标识不能为零"),
            Self::InvalidHandleCapacity(cap) => {
                write!(
                    f,
                    "句柄容量配置无效：{cap}（允许范围 1..={MAX_ACTIVE_HANDLES_LIMIT}）"
                )
            }
            Self::DuplicateThreadRegistration(tid) => {
                write!(f, "线程 {tid} 已持有活跃的 MMCSS 特征句柄，禁止重复注册")
            }
            Self::CapacityExceeded(cap) => {
                write!(f, "活跃 MMCSS 特征句柄数量已达上限：{cap}")
            }
            Self::HandleNotFound(id) => write!(f, "未找到指定的 MMCSS 特征句柄：{id}"),
            Self::InvalidStateTransition {
                handle_id,
                from,
                to,
            } => {
                write!(f, "句柄 {handle_id} 状态转移非法：{from:?} -> {to:?}")
            }
            Self::InvalidPriorityLevel(level) => {
                write!(f, "不支持的 AVRT 相对优先级数值：{level}")
            }
            Self::InvalidTimeoutBudget(us) => {
                write!(f, "注册超时预算无效：{us} 微秒（必须大于零）")
            }
            Self::InvalidDeadlineBudget(us) => {
                write!(f, "回调截止时间预算无效：{us} 微秒（必须大于零）")
            }
            Self::InvalidWarningThreshold(pct) => {
                write!(
                    f,
                    "告警阈值百分比无效：{pct}%（允许范围 {MIN_WARNING_PERCENT}..={MAX_WARNING_PERCENT}）"
                )
            }
            Self::InvalidOverrunBurstLimit(limit) => {
                write!(f, "连续超时突发阈值无效：{limit}（必须大于零）")
            }
            Self::InvalidResponsivenessPercent(pct) => {
                write!(
                    f,
                    "系统响应保留比例无效：{pct}%（允许范围 0..={MAX_RESPONSIVENESS_PERCENT}）"
                )
            }
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率无效：{sr} Hz（允许范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::InvalidBufferFrames(frames) => {
                write!(
                    f,
                    "缓冲区帧数无效：{frames}（允许范围 {MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES}）"
                )
            }
            Self::TimestampRegression {
                previous_us,
                provided_us,
            } => {
                write!(
                    f,
                    "单调时间戳发生回退：上一时刻 {previous_us} 微秒，当前输入 {provided_us} 微秒"
                )
            }
            Self::HandleAlreadyTerminal(id) => {
                write!(f, "句柄 {id} 已进入终态，无法继续执行操作")
            }
            Self::CooldownNotElapsed {
                handle_id,
                remaining_us,
            } => {
                write!(
                    f,
                    "句柄 {handle_id} 仍处于降级冷却窗口内，剩余 {remaining_us} 微秒"
                )
            }
            Self::RetryLimitExceeded {
                handle_id,
                max_attempts,
            } => {
                write!(f, "句柄 {handle_id} 恢复重试次数已达上限：{max_attempts}")
            }
            Self::FallbackDisabled(id) => {
                write!(f, "句柄 {id} 配置禁止降级到非 MMCSS 调度策略")
            }
            Self::NonRealtimeTaskClassNotAllowed(class) => {
                write!(f, "实时音频关键路径禁止使用非实时任务类别：{class:?}")
            }
            Self::InvalidSilenceThreshold(us) => {
                write!(f, "看门狗失活阈值无效：{us} 微秒（必须大于零）")
            }
        }
    }
}

impl Error for MmcssSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssTaskClass {
    ProAudio,
    Audio,
    Capture,
    Playback,
    Distribution,
    Games,
}

impl MmcssTaskClass {
    pub fn canonical_task_name(&self) -> &'static str {
        match self {
            Self::ProAudio => "Pro Audio",
            Self::Audio => "Audio",
            Self::Capture => "Capture",
            Self::Playback => "Playback",
            Self::Distribution => "Distribution",
            Self::Games => "Games",
        }
    }

    pub fn parse_task_name(raw: &str) -> Result<Self, MmcssSpecError> {
        match raw.trim() {
            "Pro Audio" => Ok(Self::ProAudio),
            "Audio" => Ok(Self::Audio),
            "Capture" => Ok(Self::Capture),
            "Playback" => Ok(Self::Playback),
            "Distribution" => Ok(Self::Distribution),
            "Games" => Ok(Self::Games),
            other => Err(MmcssSpecError::InvalidTaskName(other.to_string())),
        }
    }

    pub fn base_priority_floor(&self) -> i32 {
        match self {
            Self::ProAudio => 25,
            Self::Audio => 21,
            Self::Capture => 20,
            Self::Playback => 20,
            Self::Distribution => 18,
            Self::Games => 16,
        }
    }

    pub fn is_realtime_audio_class(&self) -> bool {
        matches!(
            self,
            Self::ProAudio | Self::Audio | Self::Capture | Self::Playback
        )
    }

    pub fn max_recommended_quantum_us(&self) -> u64 {
        match self {
            Self::ProAudio => 2_667,
            Self::Audio => 5_333,
            Self::Capture => 5_333,
            Self::Playback => 10_000,
            Self::Distribution => 20_000,
            Self::Games => 16_667,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvrtPriorityLevel {
    Low,
    Normal,
    High,
    Critical,
}

impl AvrtPriorityLevel {
    pub fn from_offset(offset: i8) -> Result<Self, MmcssSpecError> {
        match offset {
            -1 => Ok(Self::Low),
            0 => Ok(Self::Normal),
            1 => Ok(Self::High),
            2 => Ok(Self::Critical),
            other => Err(MmcssSpecError::InvalidPriorityLevel(other)),
        }
    }

    pub fn numeric_offset(&self) -> i8 {
        match self {
            Self::Low => -1,
            Self::Normal => 0,
            Self::High => 1,
            Self::Critical => 2,
        }
    }

    pub fn effective_os_priority(&self, class: MmcssTaskClass) -> i32 {
        let base = class.base_priority_floor();
        (base + i32::from(self.numeric_offset())).clamp(1, 31)
    }

    pub fn step_down(&self) -> Option<Self> {
        match self {
            Self::Critical => Some(Self::High),
            Self::High => Some(Self::Normal),
            Self::Normal => Some(Self::Low),
            Self::Low => None,
        }
    }

    pub fn step_up(&self) -> Option<Self> {
        match self {
            Self::Low => Some(Self::Normal),
            Self::Normal => Some(Self::High),
            Self::High => Some(Self::Critical),
            Self::Critical => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandleLifecycleState {
    Uninitialized,
    Registered,
    Elevated,
    Degraded,
    Reverting,
    Reverted,
    Faulted,
}

impl HandleLifecycleState {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Registered | Self::Elevated | Self::Degraded)
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Reverted | Self::Faulted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackReason {
    RegistrationTimeout,
    DeadlineOverrunBurst,
    CpuThrottlingQuota,
    SystemResponsivenessExceeded,
    ManualSafetyDemotion,
    WatchdogHeartbeatMissed,
    HandleLeaseExpired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DegradationAction {
    None,
    LowerAvrtPriority,
    FallbackToOrdinaryHighPriority,
    SwitchToSafeBufferQuantum,
    RevertAndIsolate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioQuantumSpec {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
}

impl AudioQuantumSpec {
    pub fn new(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, MmcssSpecError> {
        let spec = Self {
            sample_rate_hz,
            buffer_frames,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), MmcssSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(MmcssSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&self.buffer_frames) {
            return Err(MmcssSpecError::InvalidBufferFrames(self.buffer_frames));
        }
        Ok(())
    }

    pub fn deadline_us(&self) -> Result<u64, MmcssSpecError> {
        self.validate()?;
        let numerator = u128::from(self.buffer_frames) * 1_000_000u128;
        let denom = u128::from(self.sample_rate_hz);
        let us = numerator / denom;
        Ok(us.max(1) as u64)
    }

    pub fn safe_fallback_frames(&self) -> u32 {
        self.buffer_frames.saturating_mul(2).min(MAX_BUFFER_FRAMES)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcssRegistrationConfig {
    pub task_class: MmcssTaskClass,
    pub requested_priority: AvrtPriorityLevel,
    pub registration_timeout_us: u64,
    pub callback_deadline_us: u64,
    pub warning_threshold_percent: u8,
    pub overrun_burst_limit: u32,
    pub cooldown_window_us: u64,
    pub max_retry_attempts: u8,
    pub allow_non_mmcss_fallback: bool,
    pub system_responsiveness_percent: u8,
    pub require_realtime_class: bool,
}

impl MmcssRegistrationConfig {
    pub fn default_pro_audio(callback_deadline_us: u64) -> Result<Self, MmcssSpecError> {
        let cfg = Self {
            task_class: MmcssTaskClass::ProAudio,
            requested_priority: AvrtPriorityLevel::Critical,
            registration_timeout_us: 15_000,
            callback_deadline_us,
            warning_threshold_percent: 80,
            overrun_burst_limit: 3,
            cooldown_window_us: 2_000_000,
            max_retry_attempts: 2,
            allow_non_mmcss_fallback: true,
            system_responsiveness_percent: 20,
            require_realtime_class: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MmcssSpecError> {
        if self.require_realtime_class && !self.task_class.is_realtime_audio_class() {
            return Err(MmcssSpecError::NonRealtimeTaskClassNotAllowed(
                self.task_class,
            ));
        }
        if self.registration_timeout_us == 0 {
            return Err(MmcssSpecError::InvalidTimeoutBudget(
                self.registration_timeout_us,
            ));
        }
        if self.callback_deadline_us == 0 {
            return Err(MmcssSpecError::InvalidDeadlineBudget(
                self.callback_deadline_us,
            ));
        }
        if !(MIN_WARNING_PERCENT..=MAX_WARNING_PERCENT).contains(&self.warning_threshold_percent) {
            return Err(MmcssSpecError::InvalidWarningThreshold(
                self.warning_threshold_percent,
            ));
        }
        if self.overrun_burst_limit == 0 {
            return Err(MmcssSpecError::InvalidOverrunBurstLimit(
                self.overrun_burst_limit,
            ));
        }
        if self.system_responsiveness_percent > MAX_RESPONSIVENESS_PERCENT {
            return Err(MmcssSpecError::InvalidResponsivenessPercent(
                self.system_responsiveness_percent,
            ));
        }
        Ok(())
    }

    pub fn warning_deadline_us(&self) -> u64 {
        let num =
            u128::from(self.callback_deadline_us) * u128::from(self.warning_threshold_percent);
        (num / 100u128).max(1) as u64
    }

    pub fn effective_budget_us(&self) -> Result<u64, MmcssSpecError> {
        self.validate()?;
        compute_system_responsiveness_headroom_us(
            self.callback_deadline_us,
            self.system_responsiveness_percent,
        )
    }
}

pub fn compute_system_responsiveness_headroom_us(
    deadline_us: u64,
    responsiveness_percent: u8,
) -> Result<u64, MmcssSpecError> {
    if deadline_us == 0 {
        return Err(MmcssSpecError::InvalidDeadlineBudget(deadline_us));
    }
    if responsiveness_percent > MAX_RESPONSIVENESS_PERCENT {
        return Err(MmcssSpecError::InvalidResponsivenessPercent(
            responsiveness_percent,
        ));
    }
    let reserved_pct = responsiveness_percent.max(DEFAULT_OVERHEAD_RESERVE_MIN_PCT);
    let usable_pct = 100u128.saturating_sub(u128::from(reserved_pct));
    let budget = (u128::from(deadline_us) * usable_pct) / 100u128;
    Ok(budget.max(1) as u64)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcssTaskHandle {
    pub handle_id: u64,
    pub thread_id: u64,
    pub task_index: u32,
    pub task_class: MmcssTaskClass,
    pub requested_priority: AvrtPriorityLevel,
    pub active_priority: AvrtPriorityLevel,
    pub state: HandleLifecycleState,
    pub registered_at_us: u64,
    pub last_heartbeat_us: u64,
    pub last_transition_us: u64,
    pub consecutive_overruns: u32,
    pub total_overruns: u64,
    pub total_callbacks: u64,
    pub max_observed_callback_us: u64,
    pub degradation_count: u32,
    pub fallback_reason: Option<FallbackReason>,
    pub active_action: DegradationAction,
    pub effective_deadline_us: u64,
    pub retry_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleTransitionRecord {
    pub sequence: u64,
    pub handle_id: u64,
    pub from_state: HandleLifecycleState,
    pub to_state: HandleLifecycleState,
    pub timestamp_us: u64,
    pub reason: Option<FallbackReason>,
    pub action: DegradationAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallbackBudgetVerdict {
    WithinBudget,
    Warning,
    Overrun,
    Degraded,
    RevertRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackEvaluation {
    pub verdict: CallbackBudgetVerdict,
    pub utilization_permille: u32,
    pub consecutive_overruns: u32,
    pub recommended_action: DegradationAction,
    pub new_state: HandleLifecycleState,
    pub new_priority: AvrtPriorityLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPriorityReport {
    pub active_handle_count: usize,
    pub elevated_count: usize,
    pub degraded_count: usize,
    pub reverted_count: usize,
    pub faulted_count: usize,
    pub total_callbacks: u64,
    pub total_overruns: u64,
    pub degradation_events: u64,
    pub per_class_active: BTreeMap<String, usize>,
    pub degraded_thread_ids: BTreeSet<u64>,
    pub worst_callback_us: u64,
}

#[derive(Debug, Clone)]
pub struct MmcssThreadScheduler {
    max_active_handles: usize,
    next_handle_id: u64,
    next_task_index: u32,
    next_sequence: u64,
    handles: BTreeMap<u64, MmcssTaskHandle>,
    thread_to_handle: BTreeMap<u64, u64>,
    config_by_handle: BTreeMap<u64, MmcssRegistrationConfig>,
    transitions: Vec<LifecycleTransitionRecord>,
    active_classes: BTreeSet<MmcssTaskClass>,
    faulted_threads: BTreeSet<u64>,
}

impl MmcssThreadScheduler {
    pub fn new(max_active_handles: usize) -> Result<Self, MmcssSpecError> {
        if max_active_handles == 0 || max_active_handles > MAX_ACTIVE_HANDLES_LIMIT {
            return Err(MmcssSpecError::InvalidHandleCapacity(max_active_handles));
        }
        Ok(Self {
            max_active_handles,
            next_handle_id: 1,
            next_task_index: 1,
            next_sequence: 1,
            handles: BTreeMap::new(),
            thread_to_handle: BTreeMap::new(),
            config_by_handle: BTreeMap::new(),
            transitions: Vec::new(),
            active_classes: BTreeSet::new(),
            faulted_threads: BTreeSet::new(),
        })
    }

    pub fn register_thread(
        &mut self,
        thread_id: u64,
        config: MmcssRegistrationConfig,
        now_us: u64,
    ) -> Result<u64, MmcssSpecError> {
        self.register_thread_with_latency(thread_id, config, 0, now_us)
    }

    pub fn register_thread_with_latency(
        &mut self,
        thread_id: u64,
        config: MmcssRegistrationConfig,
        observed_reg_latency_us: u64,
        now_us: u64,
    ) -> Result<u64, MmcssSpecError> {
        if thread_id == 0 {
            return Err(MmcssSpecError::InvalidThreadId);
        }
        config.validate()?;
        if self.thread_to_handle.contains_key(&thread_id) {
            return Err(MmcssSpecError::DuplicateThreadRegistration(thread_id));
        }
        let active_count = self.thread_to_handle.len();
        if active_count >= self.max_active_handles {
            return Err(MmcssSpecError::CapacityExceeded(self.max_active_handles));
        }

        let handle_id = self.next_handle_id;
        self.next_handle_id = self.next_handle_id.saturating_add(1);
        let task_index = self.next_task_index;
        self.next_task_index = self.next_task_index.saturating_add(1);

        let timed_out = observed_reg_latency_us > config.registration_timeout_us;
        let effective_deadline_us = compute_system_responsiveness_headroom_us(
            config.callback_deadline_us,
            config.system_responsiveness_percent,
        )?;

        let (initial_state, active_priority, fallback_reason, active_action, degradation_count) =
            if timed_out {
                if config.allow_non_mmcss_fallback {
                    (
                        HandleLifecycleState::Degraded,
                        AvrtPriorityLevel::Normal,
                        Some(FallbackReason::RegistrationTimeout),
                        DegradationAction::FallbackToOrdinaryHighPriority,
                        1,
                    )
                } else {
                    (
                        HandleLifecycleState::Faulted,
                        AvrtPriorityLevel::Low,
                        Some(FallbackReason::RegistrationTimeout),
                        DegradationAction::RevertAndIsolate,
                        1,
                    )
                }
            } else {
                (
                    HandleLifecycleState::Registered,
                    AvrtPriorityLevel::Normal,
                    None,
                    DegradationAction::None,
                    0,
                )
            };

        let handle = MmcssTaskHandle {
            handle_id,
            thread_id,
            task_index,
            task_class: config.task_class,
            requested_priority: config.requested_priority,
            active_priority,
            state: initial_state,
            registered_at_us: now_us,
            last_heartbeat_us: now_us,
            last_transition_us: now_us,
            consecutive_overruns: 0,
            total_overruns: 0,
            total_callbacks: 0,
            max_observed_callback_us: 0,
            degradation_count,
            fallback_reason,
            active_action,
            effective_deadline_us,
            retry_count: 0,
        };

        self.handles.insert(handle_id, handle);
        self.config_by_handle.insert(handle_id, config.clone());
        if initial_state.is_active() {
            self.thread_to_handle.insert(thread_id, handle_id);
            self.active_classes.insert(config.task_class);
        } else {
            self.faulted_threads.insert(thread_id);
        }

        self.push_transition(
            handle_id,
            HandleLifecycleState::Uninitialized,
            initial_state,
            now_us,
            fallback_reason,
            active_action,
        );

        Ok(handle_id)
    }

    pub fn elevate_priority(
        &mut self,
        handle_id: u64,
        priority: AvrtPriorityLevel,
        now_us: u64,
    ) -> Result<(), MmcssSpecError> {
        let handle = self
            .handles
            .get_mut(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;
        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if now_us < handle.last_transition_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_transition_us,
                provided_us: now_us,
            });
        }
        if !matches!(
            handle.state,
            HandleLifecycleState::Registered | HandleLifecycleState::Elevated
        ) {
            return Err(MmcssSpecError::InvalidStateTransition {
                handle_id,
                from: handle.state,
                to: HandleLifecycleState::Elevated,
            });
        }

        let from = handle.state;
        handle.active_priority = priority;
        handle.state = HandleLifecycleState::Elevated;
        handle.last_transition_us = now_us;
        handle.last_heartbeat_us = now_us;
        handle.fallback_reason = None;
        handle.active_action = DegradationAction::None;

        self.push_transition(
            handle_id,
            from,
            HandleLifecycleState::Elevated,
            now_us,
            None,
            DegradationAction::None,
        );
        Ok(())
    }

    pub fn record_callback(
        &mut self,
        handle_id: u64,
        elapsed_us: u64,
        now_us: u64,
    ) -> Result<CallbackEvaluation, MmcssSpecError> {
        let cfg = self
            .config_by_handle
            .get(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?
            .clone();
        let handle = self
            .handles
            .get_mut(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;

        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if now_us < handle.last_heartbeat_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_heartbeat_us,
                provided_us: now_us,
            });
        }

        handle.last_heartbeat_us = now_us;
        handle.total_callbacks = handle.total_callbacks.saturating_add(1);
        if elapsed_us > handle.max_observed_callback_us {
            handle.max_observed_callback_us = elapsed_us;
        }

        let utilization = ((u128::from(elapsed_us) * 1_000u128)
            / u128::from(handle.effective_deadline_us.max(1)))
        .min(u128::from(u32::MAX)) as u32;
        let warning_us = cfg.warning_deadline_us().min(handle.effective_deadline_us);

        if elapsed_us > handle.effective_deadline_us {
            handle.consecutive_overruns = handle.consecutive_overruns.saturating_add(1);
            handle.total_overruns = handle.total_overruns.saturating_add(1);

            if handle.consecutive_overruns >= cfg.overrun_burst_limit {
                let from = handle.state;
                let (action, next_state, next_priority) = next_degradation_step(
                    handle.state,
                    handle.active_priority,
                    cfg.allow_non_mmcss_fallback,
                );
                handle.state = next_state;
                handle.active_priority = next_priority;
                handle.fallback_reason = Some(FallbackReason::DeadlineOverrunBurst);
                handle.active_action = action;
                handle.last_transition_us = now_us;
                handle.degradation_count = handle.degradation_count.saturating_add(1);
                let consecutive = handle.consecutive_overruns;
                let verdict = if next_state == HandleLifecycleState::Reverting {
                    CallbackBudgetVerdict::RevertRequired
                } else {
                    CallbackBudgetVerdict::Degraded
                };
                self.push_transition(
                    handle_id,
                    from,
                    next_state,
                    now_us,
                    Some(FallbackReason::DeadlineOverrunBurst),
                    action,
                );
                return Ok(CallbackEvaluation {
                    verdict,
                    utilization_permille: utilization,
                    consecutive_overruns: consecutive,
                    recommended_action: action,
                    new_state: next_state,
                    new_priority: next_priority,
                });
            }

            let consecutive = handle.consecutive_overruns;
            let state = handle.state;
            let prio = handle.active_priority;
            return Ok(CallbackEvaluation {
                verdict: CallbackBudgetVerdict::Overrun,
                utilization_permille: utilization,
                consecutive_overruns: consecutive,
                recommended_action: DegradationAction::None,
                new_state: state,
                new_priority: prio,
            });
        }

        handle.consecutive_overruns = 0;
        let verdict = if elapsed_us >= warning_us {
            CallbackBudgetVerdict::Warning
        } else {
            CallbackBudgetVerdict::WithinBudget
        };
        Ok(CallbackEvaluation {
            verdict,
            utilization_permille: utilization,
            consecutive_overruns: 0,
            recommended_action: DegradationAction::None,
            new_state: handle.state,
            new_priority: handle.active_priority,
        })
    }

    pub fn check_watchdog(
        &mut self,
        handle_id: u64,
        max_silence_us: u64,
        now_us: u64,
    ) -> Result<DegradationAction, MmcssSpecError> {
        if max_silence_us == 0 {
            return Err(MmcssSpecError::InvalidSilenceThreshold(max_silence_us));
        }
        let handle = self
            .handles
            .get(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;
        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if now_us < handle.last_heartbeat_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_heartbeat_us,
                provided_us: now_us,
            });
        }
        let elapsed_silence = now_us.saturating_sub(handle.last_heartbeat_us);
        if elapsed_silence <= max_silence_us {
            return Ok(DegradationAction::None);
        }
        self.degrade_handle(handle_id, FallbackReason::WatchdogHeartbeatMissed, now_us)
    }

    pub fn degrade_handle(
        &mut self,
        handle_id: u64,
        reason: FallbackReason,
        now_us: u64,
    ) -> Result<DegradationAction, MmcssSpecError> {
        let cfg = self
            .config_by_handle
            .get(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?
            .clone();
        let handle = self
            .handles
            .get_mut(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;
        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if now_us < handle.last_transition_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_transition_us,
                provided_us: now_us,
            });
        }
        if !cfg.allow_non_mmcss_fallback && handle.state == HandleLifecycleState::Degraded {
            return Err(MmcssSpecError::FallbackDisabled(handle_id));
        }

        let from = handle.state;
        let (action, next_state, next_priority) = next_degradation_step(
            handle.state,
            handle.active_priority,
            cfg.allow_non_mmcss_fallback,
        );
        handle.state = next_state;
        handle.active_priority = next_priority;
        handle.fallback_reason = Some(reason);
        handle.active_action = action;
        handle.last_transition_us = now_us;
        handle.degradation_count = handle.degradation_count.saturating_add(1);

        self.push_transition(handle_id, from, next_state, now_us, Some(reason), action);
        Ok(action)
    }

    pub fn attempt_recovery(
        &mut self,
        handle_id: u64,
        now_us: u64,
    ) -> Result<bool, MmcssSpecError> {
        let cfg = self
            .config_by_handle
            .get(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?
            .clone();
        let handle = self
            .handles
            .get_mut(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;
        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if handle.state != HandleLifecycleState::Degraded {
            return Err(MmcssSpecError::InvalidStateTransition {
                handle_id,
                from: handle.state,
                to: HandleLifecycleState::Elevated,
            });
        }
        if now_us < handle.last_transition_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_transition_us,
                provided_us: now_us,
            });
        }
        let elapsed = now_us.saturating_sub(handle.last_transition_us);
        if elapsed < cfg.cooldown_window_us {
            return Err(MmcssSpecError::CooldownNotElapsed {
                handle_id,
                remaining_us: cfg.cooldown_window_us.saturating_sub(elapsed),
            });
        }
        if handle.retry_count >= cfg.max_retry_attempts {
            return Err(MmcssSpecError::RetryLimitExceeded {
                handle_id,
                max_attempts: cfg.max_retry_attempts,
            });
        }

        handle.retry_count = handle.retry_count.saturating_add(1);
        handle.consecutive_overruns = 0;
        handle.active_priority = handle.requested_priority;
        handle.state = HandleLifecycleState::Elevated;
        handle.fallback_reason = None;
        handle.active_action = DegradationAction::None;
        handle.last_transition_us = now_us;
        handle.last_heartbeat_us = now_us;

        self.push_transition(
            handle_id,
            HandleLifecycleState::Degraded,
            HandleLifecycleState::Elevated,
            now_us,
            None,
            DegradationAction::None,
        );
        Ok(true)
    }

    pub fn begin_revert(&mut self, handle_id: u64, now_us: u64) -> Result<(), MmcssSpecError> {
        let handle = self
            .handles
            .get_mut(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;
        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if now_us < handle.last_transition_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_transition_us,
                provided_us: now_us,
            });
        }
        let from = handle.state;
        let reason = handle.fallback_reason;
        handle.state = HandleLifecycleState::Reverting;
        handle.last_transition_us = now_us;
        self.push_transition(
            handle_id,
            from,
            HandleLifecycleState::Reverting,
            now_us,
            reason,
            DegradationAction::RevertAndIsolate,
        );
        Ok(())
    }

    pub fn complete_revert(&mut self, handle_id: u64, now_us: u64) -> Result<(), MmcssSpecError> {
        let handle = self
            .handles
            .get_mut(&handle_id)
            .ok_or(MmcssSpecError::HandleNotFound(handle_id))?;
        if handle.state.is_terminal() {
            return Err(MmcssSpecError::HandleAlreadyTerminal(handle_id));
        }
        if now_us < handle.last_transition_us {
            return Err(MmcssSpecError::TimestampRegression {
                previous_us: handle.last_transition_us,
                provided_us: now_us,
            });
        }
        if !matches!(
            handle.state,
            HandleLifecycleState::Reverting
                | HandleLifecycleState::Registered
                | HandleLifecycleState::Elevated
                | HandleLifecycleState::Degraded
        ) {
            return Err(MmcssSpecError::InvalidStateTransition {
                handle_id,
                from: handle.state,
                to: HandleLifecycleState::Reverted,
            });
        }
        let from = handle.state;
        let thread_id = handle.thread_id;
        handle.state = HandleLifecycleState::Reverted;
        handle.active_priority = AvrtPriorityLevel::Normal;
        handle.active_action = DegradationAction::RevertAndIsolate;
        handle.last_transition_us = now_us;
        self.thread_to_handle.remove(&thread_id);
        self.rebuild_active_classes();

        self.push_transition(
            handle_id,
            from,
            HandleLifecycleState::Reverted,
            now_us,
            None,
            DegradationAction::RevertAndIsolate,
        );
        Ok(())
    }

    pub fn revert_all_active(&mut self, now_us: u64) -> Result<usize, MmcssSpecError> {
        let active_ids: Vec<u64> = self
            .handles
            .values()
            .filter(|h| !h.state.is_terminal())
            .map(|h| h.handle_id)
            .collect();
        let count = active_ids.len();
        for id in active_ids {
            self.complete_revert(id, now_us)?;
        }
        Ok(count)
    }

    pub fn get_handle(&self, handle_id: u64) -> Option<&MmcssTaskHandle> {
        self.handles.get(&handle_id)
    }

    pub fn active_handle_for_thread(&self, thread_id: u64) -> Option<u64> {
        self.thread_to_handle.get(&thread_id).copied()
    }

    pub fn active_classes(&self) -> &BTreeSet<MmcssTaskClass> {
        &self.active_classes
    }

    pub fn faulted_threads(&self) -> &BTreeSet<u64> {
        &self.faulted_threads
    }

    pub fn transitions(&self) -> &[LifecycleTransitionRecord] {
        &self.transitions
    }

    pub fn audit_report(&self) -> ThreadPriorityReport {
        let mut active_handle_count = 0usize;
        let mut elevated_count = 0usize;
        let mut degraded_count = 0usize;
        let mut reverted_count = 0usize;
        let mut faulted_count = 0usize;
        let mut total_callbacks = 0u64;
        let mut total_overruns = 0u64;
        let mut degradation_events = 0u64;
        let mut per_class_active = BTreeMap::new();
        let mut degraded_thread_ids = BTreeSet::new();
        let mut worst_callback_us = 0u64;

        for handle in self.handles.values() {
            total_callbacks = total_callbacks.saturating_add(handle.total_callbacks);
            total_overruns = total_overruns.saturating_add(handle.total_overruns);
            degradation_events =
                degradation_events.saturating_add(u64::from(handle.degradation_count));
            if handle.max_observed_callback_us > worst_callback_us {
                worst_callback_us = handle.max_observed_callback_us;
            }
            if handle.state.is_active() {
                active_handle_count = active_handle_count.saturating_add(1);
                let key = handle.task_class.canonical_task_name().to_string();
                *per_class_active.entry(key).or_insert(0) += 1;
            }
            match handle.state {
                HandleLifecycleState::Elevated => elevated_count = elevated_count.saturating_add(1),
                HandleLifecycleState::Degraded => {
                    degraded_count = degraded_count.saturating_add(1);
                    degraded_thread_ids.insert(handle.thread_id);
                }
                HandleLifecycleState::Reverted => reverted_count = reverted_count.saturating_add(1),
                HandleLifecycleState::Faulted => faulted_count = faulted_count.saturating_add(1),
                HandleLifecycleState::Uninitialized
                | HandleLifecycleState::Registered
                | HandleLifecycleState::Reverting => {}
            }
        }

        ThreadPriorityReport {
            active_handle_count,
            elevated_count,
            degraded_count,
            reverted_count,
            faulted_count,
            total_callbacks,
            total_overruns,
            degradation_events,
            per_class_active,
            degraded_thread_ids,
            worst_callback_us,
        }
    }

    fn push_transition(
        &mut self,
        handle_id: u64,
        from_state: HandleLifecycleState,
        to_state: HandleLifecycleState,
        timestamp_us: u64,
        reason: Option<FallbackReason>,
        action: DegradationAction,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.transitions.push(LifecycleTransitionRecord {
            sequence,
            handle_id,
            from_state,
            to_state,
            timestamp_us,
            reason,
            action,
        });
    }

    fn rebuild_active_classes(&mut self) {
        self.active_classes.clear();
        for handle in self.handles.values() {
            if handle.state.is_active() {
                self.active_classes.insert(handle.task_class);
            }
        }
    }
}

fn next_degradation_step(
    current_state: HandleLifecycleState,
    current_priority: AvrtPriorityLevel,
    allow_fallback: bool,
) -> (DegradationAction, HandleLifecycleState, AvrtPriorityLevel) {
    match current_state {
        HandleLifecycleState::Elevated | HandleLifecycleState::Registered => {
            if let Some(lower) = current_priority.step_down() {
                (
                    DegradationAction::LowerAvrtPriority,
                    HandleLifecycleState::Degraded,
                    lower,
                )
            } else if allow_fallback {
                (
                    DegradationAction::FallbackToOrdinaryHighPriority,
                    HandleLifecycleState::Degraded,
                    AvrtPriorityLevel::Low,
                )
            } else {
                (
                    DegradationAction::RevertAndIsolate,
                    HandleLifecycleState::Reverting,
                    AvrtPriorityLevel::Low,
                )
            }
        }
        HandleLifecycleState::Degraded => {
            if let Some(lower) = current_priority.step_down() {
                (
                    DegradationAction::SwitchToSafeBufferQuantum,
                    HandleLifecycleState::Degraded,
                    lower,
                )
            } else if allow_fallback {
                (
                    DegradationAction::FallbackToOrdinaryHighPriority,
                    HandleLifecycleState::Reverting,
                    AvrtPriorityLevel::Low,
                )
            } else {
                (
                    DegradationAction::RevertAndIsolate,
                    HandleLifecycleState::Reverting,
                    AvrtPriorityLevel::Low,
                )
            }
        }
        HandleLifecycleState::Reverting
        | HandleLifecycleState::Reverted
        | HandleLifecycleState::Faulted
        | HandleLifecycleState::Uninitialized => (
            DegradationAction::RevertAndIsolate,
            HandleLifecycleState::Reverting,
            AvrtPriorityLevel::Low,
        ),
    }
}

#[cfg(test)]
mod tests;
