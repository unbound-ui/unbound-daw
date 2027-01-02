use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES_LIMIT: u32 = 16;
const MAX_BUFFER_FRAMES_LIMIT: u32 = 16_384;
const MAX_RETRIES_LIMIT: u32 = 16;
const MAX_HISTORY_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AsioHandshakePhase {
    Idle,
    Running,
    StopRequested,
    DrainingCallbacks,
    ResetLockHeld,
    DisposingBuffers,
    SettingSampleRate,
    CreatingBuffers,
    StartingStream,
    RecoveringFallback,
    SuspendedFault,
}

impl AsioHandshakePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Running => "运行中",
            Self::StopRequested => "已请求停止",
            Self::DrainingCallbacks => "排空音频回调",
            Self::ResetLockHeld => "持有重置重入锁",
            Self::DisposingBuffers => "销毁旧缓冲",
            Self::SettingSampleRate => "切换目标采样率",
            Self::CreatingBuffers => "重建新缓冲",
            Self::StartingStream => "重启音频流",
            Self::RecoveringFallback => "超时回退恢复中",
            Self::SuspendedFault => "故障挂起",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Running => 1,
            Self::StopRequested => 2,
            Self::DrainingCallbacks => 3,
            Self::ResetLockHeld => 4,
            Self::DisposingBuffers => 5,
            Self::SettingSampleRate => 6,
            Self::CreatingBuffers => 7,
            Self::StartingStream => 8,
            Self::RecoveringFallback => 9,
            Self::SuspendedFault => 10,
        }
    }

    pub fn is_in_handshake(self) -> bool {
        matches!(
            self,
            Self::StopRequested
                | Self::DrainingCallbacks
                | Self::ResetLockHeld
                | Self::DisposingBuffers
                | Self::SettingSampleRate
                | Self::CreatingBuffers
                | Self::StartingStream
                | Self::RecoveringFallback
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandshakeTriggerSource {
    HostRequest,
    SampleRateDidChangeCallback,
    DriverResetRequest,
    TimeoutRecovery,
}

impl HandshakeTriggerSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HostRequest => "宿主主动请求",
            Self::SampleRateDidChangeCallback => "采样率变更回调",
            Self::DriverResetRequest => "驱动重置回调",
            Self::TimeoutRecovery => "超时恢复触发",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::HostRequest => 1,
            Self::SampleRateDidChangeCallback => 2,
            Self::DriverResetRequest => 3,
            Self::TimeoutRecovery => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryPolicy {
    RollbackPreviousRate,
    FallbackSafeRate,
    RetryCurrentTarget,
    EnterSuspendedFault,
}

impl RecoveryPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RollbackPreviousRate => "回滚至上一稳定采样率",
            Self::FallbackSafeRate => "降级至安全回退采样率",
            Self::RetryCurrentTarget => "重试当前目标配置",
            Self::EnterSuspendedFault => "进入故障挂起状态",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutRecoveryAction {
    RetryScheduled {
        attempt: u32,
        target_rate_hz: u32,
        target_buffer_frames: u32,
    },
    RollbackStarted {
        restore_rate_hz: u32,
        restore_buffer_frames: u32,
    },
    FallbackStarted {
        safe_rate_hz: u32,
        safe_buffer_frames: u32,
    },
    Suspended {
        timed_out_phase: AsioHandshakePhase,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestDispatchOutcome {
    Started {
        handshake_seq: u64,
        target_rate_hz: u32,
        target_buffer_frames: u32,
    },
    CoalescedPending {
        handshake_seq: u64,
        pending_rate_hz: u32,
        pending_buffer_frames: u32,
    },
    NoOpAlreadyActive {
        rate_hz: u32,
        buffer_frames: u32,
    },
    RejectedReentrant {
        active_owner: HandshakeTriggerSource,
        lock_depth: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioHandshakeError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    UnsupportedSampleRate {
        rate_hz: u32,
    },
    InvalidBufferSize {
        frames: u32,
        min_frames: u32,
        max_frames: u32,
        granularity: u32,
    },
    InvalidTimeoutBudget {
        label: &'static str,
        value_ms: u64,
    },
    InvalidRetryLimit {
        max_retries: u32,
    },
    EmptySupportedRates,
    InvalidStateTransition {
        phase: AsioHandshakePhase,
        action: &'static str,
    },
    CallbacksStillInFlight {
        in_flight: u32,
    },
    ReentrantLockConflict {
        active_owner: HandshakeTriggerSource,
        requested_by: HandshakeTriggerSource,
    },
    ClockMovedBackward {
        current_ms: u64,
        last_ms: u64,
    },
    CallbackUnderflow,
    FaultStateRequiresManualReset,
    InvalidSafeFallbackConfig {
        safe_rate_hz: u32,
        safe_buffer_frames: u32,
    },
}

impl fmt::Display for AsioHandshakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 超出有效范围")
            }
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(f, "驱动不支持采样率 {rate_hz} Hz")
            }
            Self::InvalidBufferSize {
                frames,
                min_frames,
                max_frames,
                granularity,
            } => {
                write!(
                    f,
                    "缓冲大小 {frames} 帧无效，须在 [{min_frames}, {max_frames}] 内且对齐步长 {granularity}"
                )
            }
            Self::InvalidTimeoutBudget { label, value_ms } => {
                write!(f, "超时预算参数 {label} 数值无效：{value_ms} ms")
            }
            Self::InvalidRetryLimit { max_retries } => {
                write!(f, "最大重试次数 {max_retries} 超出允许范围")
            }
            Self::EmptySupportedRates => {
                write!(f, "驱动支持采样率集合不能为空")
            }
            Self::InvalidStateTransition { phase, action } => {
                write!(
                    f,
                    "当前状态「{}」不允许执行操作「{action}」",
                    phase.as_str()
                )
            }
            Self::CallbacksStillInFlight { in_flight } => {
                write!(f, "仍有 {in_flight} 个音频回调未退出，禁止销毁缓冲")
            }
            Self::ReentrantLockConflict {
                active_owner,
                requested_by,
            } => {
                write!(
                    f,
                    "驱动重置重入锁已由「{}」持有，拒绝「{}」并发进入",
                    active_owner.as_str(),
                    requested_by.as_str()
                )
            }
            Self::ClockMovedBackward {
                current_ms,
                last_ms,
            } => {
                write!(
                    f,
                    "单调时钟倒退：当前 {current_ms} ms 小于上次 {last_ms} ms"
                )
            }
            Self::CallbackUnderflow => {
                write!(f, "在途音频回调计数已为零，发生退出下溢")
            }
            Self::FaultStateRequiresManualReset => {
                write!(f, "处于故障挂起状态，需先人工复位后才可重新启动")
            }
            Self::InvalidSafeFallbackConfig {
                safe_rate_hz,
                safe_buffer_frames,
            } => {
                write!(
                    f,
                    "安全回退配置无效：采样率 {safe_rate_hz} Hz，缓冲 {safe_buffer_frames} 帧"
                )
            }
        }
    }
}

impl Error for AsioHandshakeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioDriverCapabilities {
    pub supported_rates_hz: BTreeSet<u32>,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub buffer_granularity: u32,
    pub preferred_buffer_frames: u32,
    pub safe_fallback_rate_hz: u32,
    pub safe_fallback_buffer_frames: u32,
}

impl AsioDriverCapabilities {
    pub fn default_studio_profile() -> Self {
        let mut rates = BTreeSet::new();
        rates.insert(44_100);
        rates.insert(48_000);
        rates.insert(88_200);
        rates.insert(96_000);
        rates.insert(176_400);
        rates.insert(192_000);
        Self {
            supported_rates_hz: rates,
            min_buffer_frames: 32,
            max_buffer_frames: 4_096,
            buffer_granularity: 32,
            preferred_buffer_frames: 256,
            safe_fallback_rate_hz: 48_000,
            safe_fallback_buffer_frames: 512,
        }
    }

    pub fn validate(&self) -> Result<(), AsioHandshakeError> {
        if self.supported_rates_hz.is_empty() {
            return Err(AsioHandshakeError::EmptySupportedRates);
        }
        for &rate in &self.supported_rates_hz {
            if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate) {
                return Err(AsioHandshakeError::InvalidSampleRate { rate_hz: rate });
            }
        }
        if self.min_buffer_frames < MIN_BUFFER_FRAMES_LIMIT
            || self.max_buffer_frames > MAX_BUFFER_FRAMES_LIMIT
            || self.min_buffer_frames > self.max_buffer_frames
            || self.buffer_granularity == 0
        {
            return Err(AsioHandshakeError::InvalidBufferSize {
                frames: self.preferred_buffer_frames,
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
                granularity: self.buffer_granularity,
            });
        }
        self.validate_buffer_size(self.preferred_buffer_frames)?;
        if !self
            .supported_rates_hz
            .contains(&self.safe_fallback_rate_hz)
        {
            return Err(AsioHandshakeError::InvalidSafeFallbackConfig {
                safe_rate_hz: self.safe_fallback_rate_hz,
                safe_buffer_frames: self.safe_fallback_buffer_frames,
            });
        }
        if self
            .validate_buffer_size(self.safe_fallback_buffer_frames)
            .is_err()
        {
            return Err(AsioHandshakeError::InvalidSafeFallbackConfig {
                safe_rate_hz: self.safe_fallback_rate_hz,
                safe_buffer_frames: self.safe_fallback_buffer_frames,
            });
        }
        Ok(())
    }

    pub fn validate_rate(&self, rate_hz: u32) -> Result<(), AsioHandshakeError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
            return Err(AsioHandshakeError::InvalidSampleRate { rate_hz });
        }
        if !self.supported_rates_hz.contains(&rate_hz) {
            return Err(AsioHandshakeError::UnsupportedSampleRate { rate_hz });
        }
        Ok(())
    }

    pub fn validate_buffer_size(&self, frames: u32) -> Result<(), AsioHandshakeError> {
        if frames < self.min_buffer_frames
            || frames > self.max_buffer_frames
            || frames % self.buffer_granularity != 0
        {
            return Err(AsioHandshakeError::InvalidBufferSize {
                frames,
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
                granularity: self.buffer_granularity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandshakeTimeoutConfig {
    pub drain_timeout_ms: u64,
    pub dispose_timeout_ms: u64,
    pub set_rate_timeout_ms: u64,
    pub create_buffers_timeout_ms: u64,
    pub start_timeout_ms: u64,
    pub total_handshake_timeout_ms: u64,
    pub max_retries: u32,
    pub recovery_policy: RecoveryPolicy,
    pub coalesce_reentrant_rate_changes: bool,
}

impl HandshakeTimeoutConfig {
    pub fn default_config() -> Self {
        Self {
            drain_timeout_ms: 200,
            dispose_timeout_ms: 300,
            set_rate_timeout_ms: 500,
            create_buffers_timeout_ms: 1_000,
            start_timeout_ms: 500,
            total_handshake_timeout_ms: 3_000,
            max_retries: 2,
            recovery_policy: RecoveryPolicy::RollbackPreviousRate,
            coalesce_reentrant_rate_changes: true,
        }
    }

    pub fn validate(&self) -> Result<(), AsioHandshakeError> {
        if self.drain_timeout_ms == 0 {
            return Err(AsioHandshakeError::InvalidTimeoutBudget {
                label: "回调排空超时",
                value_ms: self.drain_timeout_ms,
            });
        }
        if self.dispose_timeout_ms == 0 {
            return Err(AsioHandshakeError::InvalidTimeoutBudget {
                label: "缓冲销毁超时",
                value_ms: self.dispose_timeout_ms,
            });
        }
        if self.set_rate_timeout_ms == 0 {
            return Err(AsioHandshakeError::InvalidTimeoutBudget {
                label: "采样率切换超时",
                value_ms: self.set_rate_timeout_ms,
            });
        }
        if self.create_buffers_timeout_ms == 0 {
            return Err(AsioHandshakeError::InvalidTimeoutBudget {
                label: "缓冲重建超时",
                value_ms: self.create_buffers_timeout_ms,
            });
        }
        if self.start_timeout_ms == 0 {
            return Err(AsioHandshakeError::InvalidTimeoutBudget {
                label: "音频流重启超时",
                value_ms: self.start_timeout_ms,
            });
        }
        let min_total = self
            .drain_timeout_ms
            .saturating_add(self.set_rate_timeout_ms)
            .max(self.create_buffers_timeout_ms);
        if self.total_handshake_timeout_ms < min_total {
            return Err(AsioHandshakeError::InvalidTimeoutBudget {
                label: "握手总超时",
                value_ms: self.total_handshake_timeout_ms,
            });
        }
        if self.max_retries > MAX_RETRIES_LIMIT {
            return Err(AsioHandshakeError::InvalidRetryLimit {
                max_retries: self.max_retries,
            });
        }
        Ok(())
    }

    pub fn phase_timeout_ms(&self, phase: AsioHandshakePhase) -> Option<u64> {
        match phase {
            AsioHandshakePhase::StopRequested | AsioHandshakePhase::DrainingCallbacks => {
                Some(self.drain_timeout_ms)
            }
            AsioHandshakePhase::ResetLockHeld | AsioHandshakePhase::DisposingBuffers => {
                Some(self.dispose_timeout_ms)
            }
            AsioHandshakePhase::SettingSampleRate => Some(self.set_rate_timeout_ms),
            AsioHandshakePhase::CreatingBuffers => Some(self.create_buffers_timeout_ms),
            AsioHandshakePhase::StartingStream | AsioHandshakePhase::RecoveringFallback => {
                Some(self.start_timeout_ms)
            }
            AsioHandshakePhase::Idle
            | AsioHandshakePhase::Running
            | AsioHandshakePhase::SuspendedFault => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetReentrancyLock {
    pub owner: Option<HandshakeTriggerSource>,
    pub depth: u32,
    pub acquired_at_ms: u64,
    pub pending_rate_hz: Option<u32>,
    pub pending_buffer_frames: Option<u32>,
    pub rejected_count: u64,
    pub coalesced_count: u64,
}

impl ResetReentrancyLock {
    pub fn new() -> Self {
        Self {
            owner: None,
            depth: 0,
            acquired_at_ms: 0,
            pending_rate_hz: None,
            pending_buffer_frames: None,
            rejected_count: 0,
            coalesced_count: 0,
        }
    }

    pub fn is_locked(&self) -> bool {
        self.owner.is_some()
    }

    pub fn try_acquire(
        &mut self,
        source: HandshakeTriggerSource,
        now_ms: u64,
    ) -> Result<u32, AsioHandshakeError> {
        match self.owner {
            None => {
                self.owner = Some(source);
                self.depth = 1;
                self.acquired_at_ms = now_ms;
                Ok(1)
            }
            Some(current) if current == source => {
                self.depth = self.depth.saturating_add(1);
                Ok(self.depth)
            }
            Some(active_owner) => {
                self.rejected_count = self.rejected_count.saturating_add(1);
                Err(AsioHandshakeError::ReentrantLockConflict {
                    active_owner,
                    requested_by: source,
                })
            }
        }
    }

    pub fn release_all(&mut self) {
        self.owner = None;
        self.depth = 0;
        self.acquired_at_ms = 0;
    }

    pub fn take_pending_target(&mut self) -> Option<(u32, u32)> {
        let rate = self.pending_rate_hz.take()?;
        let frames = self.pending_buffer_frames.take()?;
        Some((rate, frames))
    }
}

impl Default for ResetReentrancyLock {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeTransition {
    pub handshake_seq: u64,
    pub from: AsioHandshakePhase,
    pub to: AsioHandshakePhase,
    pub timestamp_ms: u64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioHandshakeAuditReport {
    pub current_phase: AsioHandshakePhase,
    pub current_rate_hz: u32,
    pub current_buffer_frames: u32,
    pub last_good_rate_hz: u32,
    pub last_good_buffer_frames: u32,
    pub in_flight_callbacks: u32,
    pub lock_held: bool,
    pub lock_depth: u32,
    pub handshake_seq: u64,
    pub completed_handshakes: u64,
    pub timeout_count: u64,
    pub recovery_count: u64,
    pub fault_count: u64,
    pub reentrancy_reject_count: u64,
    pub coalesced_rate_change_count: u64,
    pub elapsed_in_phase_ms: u64,
    pub phase_visit_counts: BTreeMap<AsioHandshakePhase, u64>,
    pub visited_rates_hz: BTreeSet<u32>,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioRateHandshakeEngine {
    pub capabilities: AsioDriverCapabilities,
    pub config: HandshakeTimeoutConfig,
    phase: AsioHandshakePhase,
    current_rate_hz: u32,
    current_buffer_frames: u32,
    last_good_rate_hz: u32,
    last_good_buffer_frames: u32,
    target_rate_hz: u32,
    target_buffer_frames: u32,
    in_flight_callbacks: u32,
    lock: ResetReentrancyLock,
    handshake_seq: u64,
    attempt_count: u32,
    completed_handshakes: u64,
    timeout_count: u64,
    recovery_count: u64,
    fault_count: u64,
    last_clock_ms: u64,
    phase_entered_ms: u64,
    handshake_started_ms: u64,
    phase_visit_counts: BTreeMap<AsioHandshakePhase, u64>,
    visited_rates_hz: BTreeSet<u32>,
    history: Vec<HandshakeTransition>,
}

impl AsioRateHandshakeEngine {
    pub fn new(
        capabilities: AsioDriverCapabilities,
        config: HandshakeTimeoutConfig,
        initial_rate_hz: u32,
        initial_buffer_frames: u32,
    ) -> Result<Self, AsioHandshakeError> {
        capabilities.validate()?;
        config.validate()?;
        capabilities.validate_rate(initial_rate_hz)?;
        capabilities.validate_buffer_size(initial_buffer_frames)?;
        let mut phase_visit_counts = BTreeMap::new();
        phase_visit_counts.insert(AsioHandshakePhase::Idle, 1);
        let mut visited_rates_hz = BTreeSet::new();
        visited_rates_hz.insert(initial_rate_hz);
        Ok(Self {
            capabilities,
            config,
            phase: AsioHandshakePhase::Idle,
            current_rate_hz: initial_rate_hz,
            current_buffer_frames: initial_buffer_frames,
            last_good_rate_hz: initial_rate_hz,
            last_good_buffer_frames: initial_buffer_frames,
            target_rate_hz: initial_rate_hz,
            target_buffer_frames: initial_buffer_frames,
            in_flight_callbacks: 0,
            lock: ResetReentrancyLock::new(),
            handshake_seq: 0,
            attempt_count: 0,
            completed_handshakes: 0,
            timeout_count: 0,
            recovery_count: 0,
            fault_count: 0,
            last_clock_ms: 0,
            phase_entered_ms: 0,
            handshake_started_ms: 0,
            phase_visit_counts,
            visited_rates_hz,
            history: Vec::new(),
        })
    }

    pub fn phase(&self) -> AsioHandshakePhase {
        self.phase
    }

    pub fn current_rate_hz(&self) -> u32 {
        self.current_rate_hz
    }

    pub fn current_buffer_frames(&self) -> u32 {
        self.current_buffer_frames
    }

    pub fn last_good_rate_hz(&self) -> u32 {
        self.last_good_rate_hz
    }

    pub fn in_flight_callbacks(&self) -> u32 {
        self.in_flight_callbacks
    }

    pub fn lock(&self) -> &ResetReentrancyLock {
        &self.lock
    }

    pub fn history(&self) -> &[HandshakeTransition] {
        &self.history
    }

    pub fn start_stream(&mut self, now_ms: u64) -> Result<(), AsioHandshakeError> {
        self.advance_clock(now_ms)?;
        match self.phase {
            AsioHandshakePhase::Idle => {
                self.transition_to(AsioHandshakePhase::Running, now_ms, "启动音频流");
                Ok(())
            }
            AsioHandshakePhase::SuspendedFault => {
                Err(AsioHandshakeError::FaultStateRequiresManualReset)
            }
            other => Err(AsioHandshakeError::InvalidStateTransition {
                phase: other,
                action: "启动音频流",
            }),
        }
    }

    pub fn enter_audio_callback(&mut self) -> Result<u32, AsioHandshakeError> {
        if self.phase != AsioHandshakePhase::Running
            && self.phase != AsioHandshakePhase::StopRequested
            && self.phase != AsioHandshakePhase::DrainingCallbacks
        {
            return Err(AsioHandshakeError::InvalidStateTransition {
                phase: self.phase,
                action: "进入音频回调",
            });
        }
        self.in_flight_callbacks = self.in_flight_callbacks.saturating_add(1);
        Ok(self.in_flight_callbacks)
    }

    pub fn exit_audio_callback(&mut self) -> Result<u32, AsioHandshakeError> {
        if self.in_flight_callbacks == 0 {
            return Err(AsioHandshakeError::CallbackUnderflow);
        }
        self.in_flight_callbacks -= 1;
        Ok(self.in_flight_callbacks)
    }

    pub fn request_sample_rate_change(
        &mut self,
        target_rate_hz: u32,
        target_buffer_frames: u32,
        source: HandshakeTriggerSource,
        now_ms: u64,
    ) -> Result<RequestDispatchOutcome, AsioHandshakeError> {
        self.advance_clock(now_ms)?;
        self.capabilities.validate_rate(target_rate_hz)?;
        self.capabilities
            .validate_buffer_size(target_buffer_frames)?;
        if self.phase == AsioHandshakePhase::SuspendedFault {
            return Err(AsioHandshakeError::FaultStateRequiresManualReset);
        }
        if !self.phase.is_in_handshake()
            && self.current_rate_hz == target_rate_hz
            && self.current_buffer_frames == target_buffer_frames
            && source != HandshakeTriggerSource::DriverResetRequest
        {
            return Ok(RequestDispatchOutcome::NoOpAlreadyActive {
                rate_hz: self.current_rate_hz,
                buffer_frames: self.current_buffer_frames,
            });
        }
        if self.phase.is_in_handshake() || self.lock.is_locked() {
            if self.config.coalesce_reentrant_rate_changes {
                self.lock.pending_rate_hz = Some(target_rate_hz);
                self.lock.pending_buffer_frames = Some(target_buffer_frames);
                self.lock.coalesced_count = self.lock.coalesced_count.saturating_add(1);
                return Ok(RequestDispatchOutcome::CoalescedPending {
                    handshake_seq: self.handshake_seq,
                    pending_rate_hz: target_rate_hz,
                    pending_buffer_frames: target_buffer_frames,
                });
            }
            if let Err(err) = self.lock.try_acquire(source, now_ms) {
                return Err(err);
            }
            let active_owner = match self.lock.owner {
                Some(owner) => owner,
                None => source,
            };
            return Ok(RequestDispatchOutcome::RejectedReentrant {
                active_owner,
                lock_depth: self.lock.depth,
            });
        }
        self.begin_handshake(target_rate_hz, target_buffer_frames, source, now_ms)
    }

    pub fn on_driver_reset_request(
        &mut self,
        now_ms: u64,
    ) -> Result<RequestDispatchOutcome, AsioHandshakeError> {
        self.request_sample_rate_change(
            self.current_rate_hz,
            self.current_buffer_frames,
            HandshakeTriggerSource::DriverResetRequest,
            now_ms,
        )
    }

    pub fn advance_phase_ack(
        &mut self,
        now_ms: u64,
    ) -> Result<AsioHandshakePhase, AsioHandshakeError> {
        self.advance_clock(now_ms)?;
        let next = match self.phase {
            AsioHandshakePhase::StopRequested => {
                if self.in_flight_callbacks == 0 {
                    AsioHandshakePhase::ResetLockHeld
                } else {
                    AsioHandshakePhase::DrainingCallbacks
                }
            }
            AsioHandshakePhase::DrainingCallbacks => {
                if self.in_flight_callbacks > 0 {
                    return Err(AsioHandshakeError::CallbacksStillInFlight {
                        in_flight: self.in_flight_callbacks,
                    });
                }
                AsioHandshakePhase::ResetLockHeld
            }
            AsioHandshakePhase::ResetLockHeld => AsioHandshakePhase::DisposingBuffers,
            AsioHandshakePhase::DisposingBuffers => AsioHandshakePhase::SettingSampleRate,
            AsioHandshakePhase::SettingSampleRate => {
                self.current_rate_hz = self.target_rate_hz;
                self.visited_rates_hz.insert(self.current_rate_hz);
                AsioHandshakePhase::CreatingBuffers
            }
            AsioHandshakePhase::CreatingBuffers => {
                self.current_buffer_frames = self.target_buffer_frames;
                AsioHandshakePhase::StartingStream
            }
            AsioHandshakePhase::StartingStream | AsioHandshakePhase::RecoveringFallback => {
                self.current_rate_hz = self.target_rate_hz;
                self.current_buffer_frames = self.target_buffer_frames;
                self.last_good_rate_hz = self.target_rate_hz;
                self.last_good_buffer_frames = self.target_buffer_frames;
                self.visited_rates_hz.insert(self.current_rate_hz);
                self.completed_handshakes = self.completed_handshakes.saturating_add(1);
                self.attempt_count = 0;
                self.lock.release_all();
                let pending = self.lock.take_pending_target();
                self.transition_to(AsioHandshakePhase::Running, now_ms, "握手完成并恢复运行");
                if let Some((pending_rate, pending_frames)) = pending
                    && (pending_rate != self.current_rate_hz
                        || pending_frames != self.current_buffer_frames)
                {
                    let _ = self.begin_handshake(
                        pending_rate,
                        pending_frames,
                        HandshakeTriggerSource::SampleRateDidChangeCallback,
                        now_ms,
                    )?;
                }
                return Ok(self.phase);
            }
            other => {
                return Err(AsioHandshakeError::InvalidStateTransition {
                    phase: other,
                    action: "推进握手阶段",
                });
            }
        };
        self.transition_to(next, now_ms, "驱动确认进入下一握手阶段");
        Ok(self.phase)
    }

    pub fn poll_timeout(
        &mut self,
        now_ms: u64,
    ) -> Result<Option<TimeoutRecoveryAction>, AsioHandshakeError> {
        self.advance_clock(now_ms)?;
        if !self.phase.is_in_handshake() {
            return Ok(None);
        }
        let phase_elapsed = now_ms.saturating_sub(self.phase_entered_ms);
        let total_elapsed = now_ms.saturating_sub(self.handshake_started_ms);
        let phase_timed_out = match self.config.phase_timeout_ms(self.phase) {
            Some(budget) => phase_elapsed >= budget,
            None => false,
        };
        let total_timed_out = total_elapsed >= self.config.total_handshake_timeout_ms;
        if !phase_timed_out && !total_timed_out {
            return Ok(None);
        }
        self.timeout_count = self.timeout_count.saturating_add(1);
        let action = self.apply_recovery(now_ms, "阶段或总握手超时")?;
        Ok(Some(action))
    }

    pub fn on_buffer_rebuild_failure(
        &mut self,
        now_ms: u64,
        reason: &str,
    ) -> Result<TimeoutRecoveryAction, AsioHandshakeError> {
        self.advance_clock(now_ms)?;
        if !self.phase.is_in_handshake() {
            return Err(AsioHandshakeError::InvalidStateTransition {
                phase: self.phase,
                action: "报告缓冲重建失败",
            });
        }
        self.apply_recovery(now_ms, reason)
    }

    pub fn resume_from_fault(&mut self, now_ms: u64) -> Result<(), AsioHandshakeError> {
        self.advance_clock(now_ms)?;
        if self.phase != AsioHandshakePhase::SuspendedFault {
            return Err(AsioHandshakeError::InvalidStateTransition {
                phase: self.phase,
                action: "从故障挂起状态人工复位",
            });
        }
        self.lock.release_all();
        self.lock.pending_rate_hz = None;
        self.lock.pending_buffer_frames = None;
        self.in_flight_callbacks = 0;
        self.attempt_count = 0;
        self.current_rate_hz = self.last_good_rate_hz;
        self.current_buffer_frames = self.last_good_buffer_frames;
        self.target_rate_hz = self.last_good_rate_hz;
        self.target_buffer_frames = self.last_good_buffer_frames;
        self.transition_to(AsioHandshakePhase::Idle, now_ms, "人工复位至空闲状态");
        Ok(())
    }

    pub fn build_audit_report(&self, now_ms: u64) -> AsioHandshakeAuditReport {
        let elapsed_in_phase_ms = now_ms.saturating_sub(self.phase_entered_ms);
        AsioHandshakeAuditReport {
            current_phase: self.phase,
            current_rate_hz: self.current_rate_hz,
            current_buffer_frames: self.current_buffer_frames,
            last_good_rate_hz: self.last_good_rate_hz,
            last_good_buffer_frames: self.last_good_buffer_frames,
            in_flight_callbacks: self.in_flight_callbacks,
            lock_held: self.lock.is_locked(),
            lock_depth: self.lock.depth,
            handshake_seq: self.handshake_seq,
            completed_handshakes: self.completed_handshakes,
            timeout_count: self.timeout_count,
            recovery_count: self.recovery_count,
            fault_count: self.fault_count,
            reentrancy_reject_count: self.lock.rejected_count,
            coalesced_rate_change_count: self.lock.coalesced_count,
            elapsed_in_phase_ms,
            phase_visit_counts: self.phase_visit_counts.clone(),
            visited_rates_hz: self.visited_rates_hz.clone(),
            state_fingerprint: self.state_fingerprint_fnv1a64(),
        }
    }

    pub fn state_fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let parts = [
            u64::from(self.phase.code()),
            u64::from(self.current_rate_hz),
            u64::from(self.current_buffer_frames),
            u64::from(self.last_good_rate_hz),
            u64::from(self.last_good_buffer_frames),
            u64::from(self.target_rate_hz),
            u64::from(self.target_buffer_frames),
            u64::from(self.in_flight_callbacks),
            self.handshake_seq,
            self.completed_handshakes,
            self.timeout_count,
            self.recovery_count,
            self.fault_count,
            self.lock.rejected_count,
            self.lock.coalesced_count,
        ];
        for part in parts {
            for byte in part.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    fn begin_handshake(
        &mut self,
        target_rate_hz: u32,
        target_buffer_frames: u32,
        source: HandshakeTriggerSource,
        now_ms: u64,
    ) -> Result<RequestDispatchOutcome, AsioHandshakeError> {
        self.lock.try_acquire(source, now_ms)?;
        self.handshake_seq = self.handshake_seq.saturating_add(1);
        self.attempt_count = 1;
        self.target_rate_hz = target_rate_hz;
        self.target_buffer_frames = target_buffer_frames;
        self.handshake_started_ms = now_ms;
        let note = format!(
            "发起握手：{} -> {} Hz / {} 帧",
            source.as_str(),
            target_rate_hz,
            target_buffer_frames
        );
        self.transition_to(AsioHandshakePhase::StopRequested, now_ms, &note);
        Ok(RequestDispatchOutcome::Started {
            handshake_seq: self.handshake_seq,
            target_rate_hz,
            target_buffer_frames,
        })
    }

    fn apply_recovery(
        &mut self,
        now_ms: u64,
        reason: &str,
    ) -> Result<TimeoutRecoveryAction, AsioHandshakeError> {
        let timed_out_phase = self.phase;
        if self.phase == AsioHandshakePhase::RecoveringFallback {
            self.fault_count = self.fault_count.saturating_add(1);
            self.lock.release_all();
            self.in_flight_callbacks = 0;
            self.transition_to(
                AsioHandshakePhase::SuspendedFault,
                now_ms,
                "恢复回退再次失败，进入故障挂起",
            );
            return Ok(TimeoutRecoveryAction::Suspended { timed_out_phase });
        }
        match self.config.recovery_policy {
            RecoveryPolicy::RetryCurrentTarget => {
                if self.attempt_count <= self.config.max_retries {
                    self.attempt_count = self.attempt_count.saturating_add(1);
                    self.recovery_count = self.recovery_count.saturating_add(1);
                    self.handshake_started_ms = now_ms;
                    let note = format!("触发第 {} 次重试：{reason}", self.attempt_count);
                    self.transition_to(AsioHandshakePhase::DisposingBuffers, now_ms, &note);
                    Ok(TimeoutRecoveryAction::RetryScheduled {
                        attempt: self.attempt_count,
                        target_rate_hz: self.target_rate_hz,
                        target_buffer_frames: self.target_buffer_frames,
                    })
                } else {
                    self.fault_count = self.fault_count.saturating_add(1);
                    self.lock.release_all();
                    self.in_flight_callbacks = 0;
                    self.transition_to(
                        AsioHandshakePhase::SuspendedFault,
                        now_ms,
                        "重试次数耗尽，进入故障挂起",
                    );
                    Ok(TimeoutRecoveryAction::Suspended { timed_out_phase })
                }
            }
            RecoveryPolicy::RollbackPreviousRate => {
                self.recovery_count = self.recovery_count.saturating_add(1);
                self.target_rate_hz = self.last_good_rate_hz;
                self.target_buffer_frames = self.last_good_buffer_frames;
                let note = format!("执行回滚恢复至上一稳定配置：{reason}");
                self.transition_to(AsioHandshakePhase::RecoveringFallback, now_ms, &note);
                Ok(TimeoutRecoveryAction::RollbackStarted {
                    restore_rate_hz: self.last_good_rate_hz,
                    restore_buffer_frames: self.last_good_buffer_frames,
                })
            }
            RecoveryPolicy::FallbackSafeRate => {
                self.recovery_count = self.recovery_count.saturating_add(1);
                self.target_rate_hz = self.capabilities.safe_fallback_rate_hz;
                self.target_buffer_frames = self.capabilities.safe_fallback_buffer_frames;
                let note = format!("执行安全采样率降级恢复：{reason}");
                self.transition_to(AsioHandshakePhase::RecoveringFallback, now_ms, &note);
                Ok(TimeoutRecoveryAction::FallbackStarted {
                    safe_rate_hz: self.capabilities.safe_fallback_rate_hz,
                    safe_buffer_frames: self.capabilities.safe_fallback_buffer_frames,
                })
            }
            RecoveryPolicy::EnterSuspendedFault => {
                self.fault_count = self.fault_count.saturating_add(1);
                self.lock.release_all();
                self.in_flight_callbacks = 0;
                let note = format!("按策略直接进入故障挂起：{reason}");
                self.transition_to(AsioHandshakePhase::SuspendedFault, now_ms, &note);
                Ok(TimeoutRecoveryAction::Suspended { timed_out_phase })
            }
        }
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), AsioHandshakeError> {
        if now_ms < self.last_clock_ms {
            return Err(AsioHandshakeError::ClockMovedBackward {
                current_ms: now_ms,
                last_ms: self.last_clock_ms,
            });
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn transition_to(&mut self, next: AsioHandshakePhase, now_ms: u64, note: &str) {
        let from = self.phase;
        self.phase = next;
        self.phase_entered_ms = now_ms;
        let entry = self.phase_visit_counts.entry(next).or_insert(0);
        *entry = entry.saturating_add(1);
        if self.history.len() >= MAX_HISTORY_LEN {
            self.history.remove(0);
        }
        self.history.push(HandshakeTransition {
            handshake_seq: self.handshake_seq,
            from,
            to: next,
            timestamp_ms: now_ms,
            note: note.to_string(),
        });
    }
}

#[cfg(test)]
mod tests;
