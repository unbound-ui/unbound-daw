use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_MIN_BUFFER_FRAMES: u32 = 16;
const DEFAULT_MAX_BUFFER_FRAMES: u32 = 8_192;
const DEFAULT_MAX_CHANNELS: u16 = 256;
const DEFAULT_MAX_PENDING_EVENTS: usize = 64;
const DEFAULT_DEBOUNCE_WINDOW_US: u64 = 15_000;
const DEFAULT_MAX_CONSECUTIVE_FAILURES: u32 = 3;
const DEFAULT_MAX_REBUILD_ATTEMPTS: u32 = 2;
const STANDARD_SAMPLE_RATES_HZ: [u32; 7] =
    [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000];
const MICROS_PER_SECOND: u128 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioCallbackKind {
    ResetRequest,
    LatenciesChanged,
    SampleRateDidChange,
    BufferSizeChange,
    ResyncRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamPhase {
    Idle,
    Running,
    Quiescing,
    ReleasingBuffers,
    NegotiatingSampleRate,
    RebuildingBuffers,
    Priming,
    Faulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenegotiationReason {
    InitialStart,
    DriverResetRequest,
    LatencyDrift,
    ExternalClockChange,
    BufferSizeUpdated,
    ResyncRequested,
    FaultRecovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatencyPair {
    pub input_frames: u32,
    pub output_frames: u32,
}

impl LatencyPair {
    pub fn total_frames(self) -> u32 {
        self.input_frames.saturating_add(self.output_frames)
    }

    pub fn round_trip_us(self, sample_rate_hz: u32) -> Result<u64, AsioResetError> {
        if sample_rate_hz == 0 {
            return Err(AsioResetError::InvalidSampleRate { sample_rate_hz });
        }
        let total = u128::from(self.total_frames());
        let rate = u128::from(sample_rate_hz);
        let micros = total.saturating_mul(MICROS_PER_SECOND) / rate;
        u64::try_from(micros).map_err(|_| AsioResetError::InvalidSampleRate { sample_rate_hz })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub latencies: LatencyPair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsioEvent {
    pub seq: u64,
    pub timestamp_us: u64,
    pub kind: AsioCallbackKind,
    pub requested_sample_rate_hz: Option<u32>,
    pub requested_buffer_frames: Option<u32>,
    pub reported_latencies: Option<LatencyPair>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebuildAction {
    NoOp,
    CoalesceEvent {
        seq: u64,
    },
    DrainAndStopStream {
        reason: RenegotiationReason,
    },
    DisposeBuffers,
    ApplySampleRate {
        sample_rate_hz: u32,
    },
    AllocateBuffers {
        buffer_frames: u32,
        input_channels: u16,
        output_channels: u16,
    },
    UpdateLatencyCompensation {
        previous: LatencyPair,
        current: LatencyPair,
        input_delta_frames: i64,
        output_delta_frames: i64,
    },
    StartStream {
        epoch: u64,
    },
    RollbackToStable {
        config: StreamConfig,
        attempt: u32,
    },
    EnterFault {
        code: u32,
        consecutive_failures: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamEpochRecord {
    pub epoch: u64,
    pub config: StreamConfig,
    pub started_at_us: u64,
    pub reason: RenegotiationReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsioResetPolicy {
    pub max_pending_events: usize,
    pub debounce_window_us: u64,
    pub max_consecutive_failures: u32,
    pub max_rebuild_attempts: u32,
    pub allowed_sample_rates_hz: BTreeSet<u32>,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub max_channels: u16,
}

impl Default for AsioResetPolicy {
    fn default() -> Self {
        let mut allowed_sample_rates_hz = BTreeSet::new();
        for rate in STANDARD_SAMPLE_RATES_HZ {
            allowed_sample_rates_hz.insert(rate);
        }
        Self {
            max_pending_events: DEFAULT_MAX_PENDING_EVENTS,
            debounce_window_us: DEFAULT_DEBOUNCE_WINDOW_US,
            max_consecutive_failures: DEFAULT_MAX_CONSECUTIVE_FAILURES,
            max_rebuild_attempts: DEFAULT_MAX_REBUILD_ATTEMPTS,
            allowed_sample_rates_hz,
            min_buffer_frames: DEFAULT_MIN_BUFFER_FRAMES,
            max_buffer_frames: DEFAULT_MAX_BUFFER_FRAMES,
            max_channels: DEFAULT_MAX_CHANNELS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsioResetError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidChannelCount {
        input: u16,
        output: u16,
    },
    InvalidTransition {
        from: StreamPhase,
        action: &'static str,
    },
    QueueOverflow {
        capacity: usize,
    },
    SequenceOutOfOrder {
        last_seq: u64,
        received_seq: u64,
    },
    TimestampRegression {
        last_us: u64,
        received_us: u64,
    },
    RetryBudgetExhausted {
        attempts: u32,
    },
    MissingPendingRequest,
    StreamFaulted,
    InvalidPolicy {
        reason: &'static str,
    },
}

impl fmt::Display for AsioResetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率配置：{} 赫兹", sample_rate_hz)
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "策略不允许的目标采样率：{} 赫兹", sample_rate_hz)
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(f, "无效的缓冲帧数配置：{} 帧", buffer_frames)
            }
            Self::InvalidChannelCount { input, output } => {
                write!(f, "无效的通道数配置：输入 {}，输出 {}", input, output)
            }
            Self::InvalidTransition { from, action } => {
                write!(f, "当前状态 {:?} 不允许执行操作：{}", from, action)
            }
            Self::QueueOverflow { capacity } => {
                write!(f, "回调事件队列已满，容量上限为 {}", capacity)
            }
            Self::SequenceOutOfOrder {
                last_seq,
                received_seq,
            } => {
                write!(f, "回调序号乱序：上次 {}，本次 {}", last_seq, received_seq)
            }
            Self::TimestampRegression {
                last_us,
                received_us,
            } => {
                write!(
                    f,
                    "回调时间戳回退：上次 {} 微秒，本次 {} 微秒",
                    last_us, received_us
                )
            }
            Self::RetryBudgetExhausted { attempts } => {
                write!(f, "流重建重试次数已耗尽：{} 次", attempts)
            }
            Self::MissingPendingRequest => {
                write!(f, "缺少待处理的重协商请求")
            }
            Self::StreamFaulted => {
                write!(f, "音频流处于故障状态，请先执行恢复")
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "重协商策略参数非法：{}", reason)
            }
        }
    }
}

impl Error for AsioResetError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AsioResetMetrics {
    pub total_callbacks: u64,
    pub coalesced_callbacks: u64,
    pub latency_updates: u64,
    pub reset_cycles_started: u64,
    pub reset_cycles_completed: u64,
    pub rollback_count: u64,
    pub fault_count: u64,
}

#[derive(Clone, Debug)]
pub struct AsioResetStateMachine {
    phase: StreamPhase,
    epoch: u64,
    current_config: StreamConfig,
    last_stable_config: StreamConfig,
    active_reason: Option<RenegotiationReason>,
    pending_events: BTreeMap<u64, AsioEvent>,
    pending_sample_rate_hz: Option<u32>,
    pending_buffer_frames: Option<u32>,
    pending_latencies: Option<LatencyPair>,
    debounce_deadline_us: Option<u64>,
    last_seq: Option<u64>,
    last_timestamp_us: Option<u64>,
    consecutive_failures: u32,
    current_rebuild_attempt: u32,
    last_fault_code: Option<u32>,
    history: BTreeMap<u64, StreamEpochRecord>,
    policy: AsioResetPolicy,
    metrics: AsioResetMetrics,
}

impl AsioResetStateMachine {
    pub fn new(
        initial_config: StreamConfig,
        policy: AsioResetPolicy,
    ) -> Result<Self, AsioResetError> {
        validate_policy(&policy)?;
        validate_config(&initial_config, &policy)?;
        Ok(Self {
            phase: StreamPhase::Idle,
            epoch: 0,
            current_config: initial_config,
            last_stable_config: initial_config,
            active_reason: None,
            pending_events: BTreeMap::new(),
            pending_sample_rate_hz: None,
            pending_buffer_frames: None,
            pending_latencies: None,
            debounce_deadline_us: None,
            last_seq: None,
            last_timestamp_us: None,
            consecutive_failures: 0,
            current_rebuild_attempt: 0,
            last_fault_code: None,
            history: BTreeMap::new(),
            policy,
            metrics: AsioResetMetrics::default(),
        })
    }

    pub fn phase(&self) -> StreamPhase {
        self.phase
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn current_config(&self) -> StreamConfig {
        self.current_config
    }

    pub fn last_stable_config(&self) -> StreamConfig {
        self.last_stable_config
    }

    pub fn pending_count(&self) -> usize {
        self.pending_events.len()
    }

    pub fn metrics(&self) -> AsioResetMetrics {
        self.metrics
    }

    pub fn history(&self) -> &BTreeMap<u64, StreamEpochRecord> {
        &self.history
    }

    pub fn last_fault_code(&self) -> Option<u32> {
        self.last_fault_code
    }

    pub fn is_faulted(&self) -> bool {
        self.phase == StreamPhase::Faulted
    }

    pub fn active_reason(&self) -> Option<RenegotiationReason> {
        self.active_reason
    }

    pub fn start_initial_stream(&mut self, now_us: u64) -> Result<RebuildAction, AsioResetError> {
        if self.phase != StreamPhase::Idle {
            return Err(AsioResetError::InvalidTransition {
                from: self.phase,
                action: "启动初始音频流",
            });
        }
        self.check_timestamp(now_us)?;
        self.last_timestamp_us = Some(now_us);
        self.epoch = self.epoch.saturating_add(1);
        self.phase = StreamPhase::Running;
        self.active_reason = None;
        self.consecutive_failures = 0;
        self.current_rebuild_attempt = 0;
        self.last_stable_config = self.current_config;
        self.history.insert(
            self.epoch,
            StreamEpochRecord {
                epoch: self.epoch,
                config: self.current_config,
                started_at_us: now_us,
                reason: RenegotiationReason::InitialStart,
            },
        );
        Ok(RebuildAction::StartStream { epoch: self.epoch })
    }

    pub fn enqueue_callback(&mut self, event: AsioEvent) -> Result<RebuildAction, AsioResetError> {
        if let Some(last_seq) = self.last_seq
            && event.seq <= last_seq
        {
            return Err(AsioResetError::SequenceOutOfOrder {
                last_seq,
                received_seq: event.seq,
            });
        }
        self.check_timestamp(event.timestamp_us)?;

        if let Some(sr) = event.requested_sample_rate_hz {
            validate_sample_rate(sr, &self.policy)?;
        }
        if let Some(frames) = event.requested_buffer_frames {
            validate_buffer_frames(frames, &self.policy)?;
        }
        if self.pending_events.len() >= self.policy.max_pending_events {
            return Err(AsioResetError::QueueOverflow {
                capacity: self.policy.max_pending_events,
            });
        }

        self.last_seq = Some(event.seq);
        self.last_timestamp_us = Some(event.timestamp_us);
        self.metrics.total_callbacks = self.metrics.total_callbacks.saturating_add(1);

        let had_pending = !self.pending_events.is_empty();
        self.pending_events.insert(event.seq, event);
        if let Some(sr) = event.requested_sample_rate_hz {
            self.pending_sample_rate_hz = Some(sr);
        }
        if let Some(frames) = event.requested_buffer_frames {
            self.pending_buffer_frames = Some(frames);
        }
        if let Some(latencies) = event.reported_latencies {
            self.pending_latencies = Some(latencies);
        }

        let deadline = event
            .timestamp_us
            .saturating_add(self.policy.debounce_window_us);
        self.debounce_deadline_us = Some(deadline);

        if had_pending {
            self.metrics.coalesced_callbacks = self.metrics.coalesced_callbacks.saturating_add(1);
        }
        Ok(RebuildAction::CoalesceEvent { seq: event.seq })
    }

    pub fn flush_due_callbacks(
        &mut self,
        now_us: u64,
    ) -> Result<Vec<RebuildAction>, AsioResetError> {
        self.check_timestamp(now_us)?;
        if self.phase == StreamPhase::Faulted {
            return Err(AsioResetError::StreamFaulted);
        }
        if self.pending_events.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(deadline) = self.debounce_deadline_us
            && now_us < deadline
        {
            return Ok(Vec::new());
        }
        if self.phase != StreamPhase::Running && self.phase != StreamPhase::Idle {
            return Ok(Vec::new());
        }

        self.last_timestamp_us = Some(now_us);
        self.debounce_deadline_us = None;

        let mut needs_reset = false;
        let mut selected_reason = RenegotiationReason::LatencyDrift;
        for event in self.pending_events.values() {
            match event.kind {
                AsioCallbackKind::ResetRequest => {
                    needs_reset = true;
                    selected_reason = RenegotiationReason::DriverResetRequest;
                }
                AsioCallbackKind::SampleRateDidChange => {
                    needs_reset = true;
                    if selected_reason != RenegotiationReason::DriverResetRequest {
                        selected_reason = RenegotiationReason::ExternalClockChange;
                    }
                }
                AsioCallbackKind::BufferSizeChange => {
                    needs_reset = true;
                    if selected_reason == RenegotiationReason::LatencyDrift {
                        selected_reason = RenegotiationReason::BufferSizeUpdated;
                    }
                }
                AsioCallbackKind::ResyncRequest => {
                    needs_reset = true;
                    if selected_reason == RenegotiationReason::LatencyDrift {
                        selected_reason = RenegotiationReason::ResyncRequested;
                    }
                }
                AsioCallbackKind::LatenciesChanged => {}
            }
        }
        if let Some(sr) = self.pending_sample_rate_hz
            && sr != self.current_config.sample_rate_hz
        {
            needs_reset = true;
            if selected_reason == RenegotiationReason::LatencyDrift {
                selected_reason = RenegotiationReason::ExternalClockChange;
            }
        }
        if let Some(frames) = self.pending_buffer_frames
            && frames != self.current_config.buffer_frames
        {
            needs_reset = true;
            if selected_reason == RenegotiationReason::LatencyDrift {
                selected_reason = RenegotiationReason::BufferSizeUpdated;
            }
        }

        self.pending_events.clear();

        if !needs_reset {
            if let Some(next_latencies) = self.pending_latencies.take() {
                let previous = self.current_config.latencies;
                let (input_delta_frames, output_delta_frames) =
                    compute_latency_delta(previous, next_latencies);
                self.current_config.latencies = next_latencies;
                self.last_stable_config.latencies = next_latencies;
                self.metrics.latency_updates = self.metrics.latency_updates.saturating_add(1);
                return Ok(vec![RebuildAction::UpdateLatencyCompensation {
                    previous,
                    current: next_latencies,
                    input_delta_frames,
                    output_delta_frames,
                }]);
            }
            return Ok(vec![RebuildAction::NoOp]);
        }

        self.phase = StreamPhase::Quiescing;
        self.active_reason = Some(selected_reason);
        self.current_rebuild_attempt = 0;
        self.metrics.reset_cycles_started = self.metrics.reset_cycles_started.saturating_add(1);
        Ok(vec![RebuildAction::DrainAndStopStream {
            reason: selected_reason,
        }])
    }

    pub fn advance_step(&mut self, now_us: u64) -> Result<RebuildAction, AsioResetError> {
        self.check_timestamp(now_us)?;
        self.last_timestamp_us = Some(now_us);
        match self.phase {
            StreamPhase::Quiescing => {
                self.phase = StreamPhase::ReleasingBuffers;
                Ok(RebuildAction::DisposeBuffers)
            }
            StreamPhase::ReleasingBuffers => {
                let target_sr = self
                    .pending_sample_rate_hz
                    .unwrap_or(self.current_config.sample_rate_hz);
                validate_sample_rate(target_sr, &self.policy)?;
                self.current_config.sample_rate_hz = target_sr;
                self.phase = StreamPhase::NegotiatingSampleRate;
                Ok(RebuildAction::ApplySampleRate {
                    sample_rate_hz: target_sr,
                })
            }
            StreamPhase::NegotiatingSampleRate => {
                let target_frames = self
                    .pending_buffer_frames
                    .unwrap_or(self.current_config.buffer_frames);
                validate_buffer_frames(target_frames, &self.policy)?;
                self.current_config.buffer_frames = target_frames;
                self.phase = StreamPhase::RebuildingBuffers;
                Ok(RebuildAction::AllocateBuffers {
                    buffer_frames: target_frames,
                    input_channels: self.current_config.input_channels,
                    output_channels: self.current_config.output_channels,
                })
            }
            StreamPhase::RebuildingBuffers => {
                self.phase = StreamPhase::Priming;
                if let Some(next_latencies) = self.pending_latencies.take() {
                    let previous = self.current_config.latencies;
                    let (input_delta_frames, output_delta_frames) =
                        compute_latency_delta(previous, next_latencies);
                    self.current_config.latencies = next_latencies;
                    self.metrics.latency_updates = self.metrics.latency_updates.saturating_add(1);
                    Ok(RebuildAction::UpdateLatencyCompensation {
                        previous,
                        current: next_latencies,
                        input_delta_frames,
                        output_delta_frames,
                    })
                } else {
                    Ok(RebuildAction::NoOp)
                }
            }
            StreamPhase::Priming => {
                self.pending_sample_rate_hz = None;
                self.pending_buffer_frames = None;
                self.epoch = self.epoch.saturating_add(1);
                self.phase = StreamPhase::Running;
                self.consecutive_failures = 0;
                self.current_rebuild_attempt = 0;
                self.last_fault_code = None;
                let reason = self
                    .active_reason
                    .take()
                    .unwrap_or(RenegotiationReason::DriverResetRequest);
                self.last_stable_config = self.current_config;
                self.metrics.reset_cycles_completed =
                    self.metrics.reset_cycles_completed.saturating_add(1);
                self.history.insert(
                    self.epoch,
                    StreamEpochRecord {
                        epoch: self.epoch,
                        config: self.current_config,
                        started_at_us: now_us,
                        reason,
                    },
                );
                Ok(RebuildAction::StartStream { epoch: self.epoch })
            }
            StreamPhase::Idle | StreamPhase::Running | StreamPhase::Faulted => {
                Err(AsioResetError::InvalidTransition {
                    from: self.phase,
                    action: "推进流重建状态机",
                })
            }
        }
    }

    pub fn report_step_failure(
        &mut self,
        now_us: u64,
        code: u32,
    ) -> Result<RebuildAction, AsioResetError> {
        self.check_timestamp(now_us)?;
        if self.phase == StreamPhase::Idle || self.phase == StreamPhase::Running {
            return Err(AsioResetError::InvalidTransition {
                from: self.phase,
                action: "上报重建步骤失败",
            });
        }
        self.last_timestamp_us = Some(now_us);
        self.last_fault_code = Some(code);
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.current_rebuild_attempt = self.current_rebuild_attempt.saturating_add(1);

        if self.consecutive_failures >= self.policy.max_consecutive_failures
            || self.current_rebuild_attempt > self.policy.max_rebuild_attempts
        {
            self.phase = StreamPhase::Faulted;
            self.metrics.fault_count = self.metrics.fault_count.saturating_add(1);
            self.pending_sample_rate_hz = None;
            self.pending_buffer_frames = None;
            self.pending_latencies = None;
            return Ok(RebuildAction::EnterFault {
                code,
                consecutive_failures: self.consecutive_failures,
            });
        }

        self.current_config = self.last_stable_config;
        self.pending_sample_rate_hz = Some(self.last_stable_config.sample_rate_hz);
        self.pending_buffer_frames = Some(self.last_stable_config.buffer_frames);
        self.pending_latencies = Some(self.last_stable_config.latencies);
        self.phase = StreamPhase::ReleasingBuffers;
        self.metrics.rollback_count = self.metrics.rollback_count.saturating_add(1);
        Ok(RebuildAction::RollbackToStable {
            config: self.last_stable_config,
            attempt: self.current_rebuild_attempt,
        })
    }

    pub fn recover_from_fault(&mut self, now_us: u64) -> Result<RebuildAction, AsioResetError> {
        self.check_timestamp(now_us)?;
        if self.phase != StreamPhase::Faulted {
            return Err(AsioResetError::InvalidTransition {
                from: self.phase,
                action: "从故障状态恢复",
            });
        }
        self.last_timestamp_us = Some(now_us);
        self.current_config = self.last_stable_config;
        self.pending_events.clear();
        self.pending_sample_rate_hz = None;
        self.pending_buffer_frames = None;
        self.pending_latencies = None;
        self.debounce_deadline_us = None;
        self.consecutive_failures = 0;
        self.current_rebuild_attempt = 0;
        self.last_fault_code = None;
        self.active_reason = Some(RenegotiationReason::FaultRecovery);
        self.phase = StreamPhase::Quiescing;
        Ok(RebuildAction::DrainAndStopStream {
            reason: RenegotiationReason::FaultRecovery,
        })
    }

    fn check_timestamp(&self, now_us: u64) -> Result<(), AsioResetError> {
        if let Some(last_us) = self.last_timestamp_us
            && now_us < last_us
        {
            return Err(AsioResetError::TimestampRegression {
                last_us,
                received_us: now_us,
            });
        }
        Ok(())
    }
}

pub fn compute_latency_delta(previous: LatencyPair, current: LatencyPair) -> (i64, i64) {
    let input_delta = i64::from(current.input_frames) - i64::from(previous.input_frames);
    let output_delta = i64::from(current.output_frames) - i64::from(previous.output_frames);
    (input_delta, output_delta)
}

fn validate_policy(policy: &AsioResetPolicy) -> Result<(), AsioResetError> {
    if policy.max_pending_events == 0 {
        return Err(AsioResetError::InvalidPolicy {
            reason: "待处理队列容量必须大于零",
        });
    }
    if policy.allowed_sample_rates_hz.is_empty() {
        return Err(AsioResetError::InvalidPolicy {
            reason: "允许采样率集合不能为空",
        });
    }
    if policy.min_buffer_frames == 0 || policy.min_buffer_frames > policy.max_buffer_frames {
        return Err(AsioResetError::InvalidPolicy {
            reason: "缓冲帧数上下界非法",
        });
    }
    if policy.max_channels == 0 {
        return Err(AsioResetError::InvalidPolicy {
            reason: "最大通道数必须大于零",
        });
    }
    if policy.max_consecutive_failures == 0 {
        return Err(AsioResetError::InvalidPolicy {
            reason: "连续失败阈值必须大于零",
        });
    }
    Ok(())
}

fn validate_sample_rate(
    sample_rate_hz: u32,
    policy: &AsioResetPolicy,
) -> Result<(), AsioResetError> {
    if sample_rate_hz == 0 {
        return Err(AsioResetError::InvalidSampleRate { sample_rate_hz });
    }
    if !policy.allowed_sample_rates_hz.contains(&sample_rate_hz) {
        return Err(AsioResetError::UnsupportedSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_buffer_frames(
    buffer_frames: u32,
    policy: &AsioResetPolicy,
) -> Result<(), AsioResetError> {
    if buffer_frames < policy.min_buffer_frames
        || buffer_frames > policy.max_buffer_frames
        || !buffer_frames.is_power_of_two()
    {
        return Err(AsioResetError::InvalidBufferFrames { buffer_frames });
    }
    Ok(())
}

fn validate_config(config: &StreamConfig, policy: &AsioResetPolicy) -> Result<(), AsioResetError> {
    validate_sample_rate(config.sample_rate_hz, policy)?;
    validate_buffer_frames(config.buffer_frames, policy)?;
    if config.input_channels == 0 && config.output_channels == 0 {
        return Err(AsioResetError::InvalidChannelCount {
            input: config.input_channels,
            output: config.output_channels,
        });
    }
    if config.input_channels > policy.max_channels || config.output_channels > policy.max_channels {
        return Err(AsioResetError::InvalidChannelCount {
            input: config.input_channels,
            output: config.output_channels,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
