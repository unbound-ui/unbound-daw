use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreAudioDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IoProcState {
    Running,
    BackingOff,
    HotRestarting,
    Degraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IoProcEventKind {
    NormalCycle,
    ProcessorOverload,
    DeviceFormatChanged,
    SampleRateChanged,
    ManualReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeStampAnomaly {
    MissingRequiredSampleTime,
    MissingRequiredHostTime,
    MissingRequiredRateScalar,
    NonFiniteSampleTime,
    NegativeSampleTime,
    ZeroHostTime,
    InvalidRateScalar,
    SampleTimeRegressed,
    HostTimeRegressed,
    SampleTimeJumpExceeded,
    ClockDriftExceeded,
    ZeroHostDelta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioHalSpecError {
    pub code: &'static str,
    pub message: String,
}

impl CoreAudioHalSpecError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for CoreAudioHalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for CoreAudioHalSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CoreAudioPathLatencySpec {
    pub direction: CoreAudioDirection,
    pub device_latency_frames: u32,
    pub stream_latency_frames: u32,
    pub safety_offset_frames: u32,
    pub buffer_frame_size: u32,
    pub per_stream_latencies_frames: BTreeMap<u32, u32>,
}

impl CoreAudioPathLatencySpec {
    pub fn effective_stream_latency_frames(&self) -> u32 {
        let max_mapped = self
            .per_stream_latencies_frames
            .values()
            .copied()
            .max()
            .unwrap_or(0);
        self.stream_latency_frames.max(max_mapped)
    }

    pub fn validate(&self) -> Result<(), CoreAudioHalSpecError> {
        if self.buffer_frame_size == 0 {
            return Err(CoreAudioHalSpecError::new(
                "E_BUFFER_SIZE_ZERO",
                "CoreAudio 缓冲帧数必须大于 0",
            ));
        }
        Ok(())
    }

    pub fn total_frames(&self) -> Result<u64, CoreAudioHalSpecError> {
        self.validate()?;
        let stream_frames = u64::from(self.effective_stream_latency_frames());
        u64::from(self.device_latency_frames)
            .checked_add(stream_frames)
            .and_then(|v| v.checked_add(u64::from(self.safety_offset_frames)))
            .and_then(|v| v.checked_add(u64::from(self.buffer_frame_size)))
            .ok_or_else(|| {
                CoreAudioHalSpecError::new("E_LATENCY_OVERFLOW", "CoreAudio 单向延迟帧数累加溢出")
            })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoreAudioRtlRequest {
    pub sample_rate_hz: f64,
    pub input: CoreAudioPathLatencySpec,
    pub output: CoreAudioPathLatencySpec,
    pub max_allowed_rtl_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoreAudioRtlReport {
    pub sample_rate_hz: f64,
    pub input_device_frames: u32,
    pub input_stream_frames: u32,
    pub input_safety_offset_frames: u32,
    pub input_buffer_frames: u32,
    pub input_total_frames: u64,
    pub output_device_frames: u32,
    pub output_stream_frames: u32,
    pub output_safety_offset_frames: u32,
    pub output_buffer_frames: u32,
    pub output_total_frames: u64,
    pub round_trip_frames: u64,
    pub input_latency_ms: f64,
    pub output_latency_ms: f64,
    pub round_trip_ms: f64,
    pub input_safety_margin_ratio: f64,
    pub output_safety_margin_ratio: f64,
    pub safety_offset_exceeds_buffer: bool,
    pub is_within_budget: bool,
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: f64) -> Result<f64, CoreAudioHalSpecError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(CoreAudioHalSpecError::new(
            "E_INVALID_SAMPLE_RATE",
            "采样率必须为大于 0 的有限浮点数",
        ));
    }
    let ms = (frames as f64) * 1000.0 / sample_rate_hz;
    if !ms.is_finite() {
        return Err(CoreAudioHalSpecError::new(
            "E_LATENCY_MS_NON_FINITE",
            "延迟毫秒换算结果不是有限浮点数",
        ));
    }
    Ok(ms)
}

pub fn calculate_round_trip_latency(
    request: &CoreAudioRtlRequest,
) -> Result<CoreAudioRtlReport, CoreAudioHalSpecError> {
    if !request.sample_rate_hz.is_finite() || request.sample_rate_hz <= 0.0 {
        return Err(CoreAudioHalSpecError::new(
            "E_INVALID_SAMPLE_RATE",
            "采样率必须为大于 0 的有限浮点数",
        ));
    }
    if request.input.direction != CoreAudioDirection::Input {
        return Err(CoreAudioHalSpecError::new(
            "E_DIRECTION_MISMATCH",
            "输入路径方向必须为 CoreAudioDirection::Input",
        ));
    }
    if request.output.direction != CoreAudioDirection::Output {
        return Err(CoreAudioHalSpecError::new(
            "E_DIRECTION_MISMATCH",
            "输出路径方向必须为 CoreAudioDirection::Output",
        ));
    }
    if let Some(budget) = request.max_allowed_rtl_ms
        && (!budget.is_finite() || budget <= 0.0)
    {
        return Err(CoreAudioHalSpecError::new(
            "E_INVALID_RTL_BUDGET",
            "往返总延迟预算必须为大于 0 的有限浮点数",
        ));
    }

    let input_stream_frames = request.input.effective_stream_latency_frames();
    let output_stream_frames = request.output.effective_stream_latency_frames();
    let input_total_frames = request.input.total_frames()?;
    let output_total_frames = request.output.total_frames()?;
    let round_trip_frames = input_total_frames
        .checked_add(output_total_frames)
        .ok_or_else(|| {
            CoreAudioHalSpecError::new("E_RTL_OVERFLOW", "CoreAudio 往返总延迟帧数累加溢出")
        })?;

    let input_latency_ms = frames_to_ms(input_total_frames, request.sample_rate_hz)?;
    let output_latency_ms = frames_to_ms(output_total_frames, request.sample_rate_hz)?;
    let round_trip_ms = frames_to_ms(round_trip_frames, request.sample_rate_hz)?;

    let input_safety_margin_ratio =
        f64::from(request.input.safety_offset_frames) / f64::from(request.input.buffer_frame_size);
    let output_safety_margin_ratio = f64::from(request.output.safety_offset_frames)
        / f64::from(request.output.buffer_frame_size);
    let safety_offset_exceeds_buffer = request.input.safety_offset_frames
        > request.input.buffer_frame_size
        || request.output.safety_offset_frames > request.output.buffer_frame_size;

    let is_within_budget = match request.max_allowed_rtl_ms {
        Some(budget) => round_trip_ms <= budget,
        None => true,
    };

    Ok(CoreAudioRtlReport {
        sample_rate_hz: request.sample_rate_hz,
        input_device_frames: request.input.device_latency_frames,
        input_stream_frames,
        input_safety_offset_frames: request.input.safety_offset_frames,
        input_buffer_frames: request.input.buffer_frame_size,
        input_total_frames,
        output_device_frames: request.output.device_latency_frames,
        output_stream_frames,
        output_safety_offset_frames: request.output.safety_offset_frames,
        output_buffer_frames: request.output.buffer_frame_size,
        output_total_frames,
        round_trip_frames,
        input_latency_ms,
        output_latency_ms,
        round_trip_ms,
        input_safety_margin_ratio,
        output_safety_margin_ratio,
        safety_offset_exceeds_buffer,
        is_within_budget,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioTimeStampFlags {
    pub sample_time_valid: bool,
    pub host_time_valid: bool,
    pub rate_scalar_valid: bool,
    pub word_clock_time_valid: bool,
    pub smpte_time_valid: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreAudioTimeStamp {
    pub sample_time: f64,
    pub host_time_ticks: u64,
    pub rate_scalar: f64,
    pub host_ticks_per_second: f64,
    pub flags: AudioTimeStampFlags,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeStampValidationConfig {
    pub nominal_sample_rate_hz: f64,
    pub min_rate_scalar: f64,
    pub max_rate_scalar: f64,
    pub max_sample_time_jump_frames: f64,
    pub max_clock_drift_ppm: f64,
    pub require_sample_time: bool,
    pub require_host_time: bool,
    pub require_rate_scalar: bool,
}

impl TimeStampValidationConfig {
    pub fn standard(nominal_sample_rate_hz: f64, buffer_frame_size: u32) -> Self {
        Self {
            nominal_sample_rate_hz,
            min_rate_scalar: 0.5,
            max_rate_scalar: 2.0,
            max_sample_time_jump_frames: f64::from(buffer_frame_size.max(64)) * 8.0,
            max_clock_drift_ppm: 500.0,
            require_sample_time: true,
            require_host_time: true,
            require_rate_scalar: true,
        }
    }

    pub fn validate(&self) -> Result<(), CoreAudioHalSpecError> {
        if !self.nominal_sample_rate_hz.is_finite() || self.nominal_sample_rate_hz <= 0.0 {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_NOMINAL_RATE",
                "标称采样率必须为大于 0 的有限浮点数",
            ));
        }
        if !self.min_rate_scalar.is_finite()
            || !self.max_rate_scalar.is_finite()
            || self.min_rate_scalar <= 0.0
            || self.min_rate_scalar > self.max_rate_scalar
        {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_RATE_SCALAR_RANGE",
                "RateScalar 合法区间无效",
            ));
        }
        if !self.max_sample_time_jump_frames.is_finite() || self.max_sample_time_jump_frames <= 0.0
        {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_JUMP_LIMIT",
                "最大 SampleTime 跳变阈值必须为大于 0 的有限浮点数",
            ));
        }
        if !self.max_clock_drift_ppm.is_finite() || self.max_clock_drift_ppm < 0.0 {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_DRIFT_LIMIT",
                "最大时钟漂移阈值必须为非负有限浮点数",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeStampValidationReport {
    pub is_valid: bool,
    pub host_time_seconds: Option<f64>,
    pub sample_delta_frames: Option<f64>,
    pub host_delta_seconds: Option<f64>,
    pub implied_sample_rate_hz: Option<f64>,
    pub rate_drift_ppm: Option<f64>,
    pub anomalies: BTreeSet<TimeStampAnomaly>,
    pub messages: Vec<String>,
}

pub fn validate_audio_timestamp(
    current: &CoreAudioTimeStamp,
    previous: Option<&CoreAudioTimeStamp>,
    config: &TimeStampValidationConfig,
) -> Result<TimeStampValidationReport, CoreAudioHalSpecError> {
    config.validate()?;
    if !current.host_ticks_per_second.is_finite() || current.host_ticks_per_second <= 0.0 {
        return Err(CoreAudioHalSpecError::new(
            "E_INVALID_HOST_TIMEBASE",
            "HostTime 时基频率必须为大于 0 的有限浮点数",
        ));
    }

    let mut anomalies = BTreeSet::new();
    let mut messages = Vec::new();

    if config.require_sample_time && !current.flags.sample_time_valid {
        anomalies.insert(TimeStampAnomaly::MissingRequiredSampleTime);
        messages.push("缺少必需的 SampleTime 有效标记".to_string());
    }
    if config.require_host_time && !current.flags.host_time_valid {
        anomalies.insert(TimeStampAnomaly::MissingRequiredHostTime);
        messages.push("缺少必需的 HostTime 有效标记".to_string());
    }
    if config.require_rate_scalar && !current.flags.rate_scalar_valid {
        anomalies.insert(TimeStampAnomaly::MissingRequiredRateScalar);
        messages.push("缺少必需的 RateScalar 有效标记".to_string());
    }

    if current.flags.sample_time_valid {
        if !current.sample_time.is_finite() {
            anomalies.insert(TimeStampAnomaly::NonFiniteSampleTime);
            messages.push("SampleTime 不是有限浮点数".to_string());
        } else if current.sample_time < 0.0 {
            anomalies.insert(TimeStampAnomaly::NegativeSampleTime);
            messages.push("SampleTime 不得为负数".to_string());
        }
    }

    let host_time_seconds = if current.flags.host_time_valid {
        if current.host_time_ticks == 0 {
            anomalies.insert(TimeStampAnomaly::ZeroHostTime);
            messages.push("HostTime 滴答数不得为 0".to_string());
            None
        } else {
            Some((current.host_time_ticks as f64) / current.host_ticks_per_second)
        }
    } else {
        None
    };

    if current.flags.rate_scalar_valid
        && (!current.rate_scalar.is_finite()
            || current.rate_scalar < config.min_rate_scalar
            || current.rate_scalar > config.max_rate_scalar)
    {
        anomalies.insert(TimeStampAnomaly::InvalidRateScalar);
        messages.push(format!(
            "RateScalar 超出合法范围 [{}, {}]",
            config.min_rate_scalar, config.max_rate_scalar
        ));
    }

    let mut sample_delta_frames = None;
    let mut host_delta_seconds = None;
    let mut implied_sample_rate_hz = None;
    let mut rate_drift_ppm = None;

    if let Some(prev) = previous {
        if current.flags.sample_time_valid
            && prev.flags.sample_time_valid
            && current.sample_time.is_finite()
            && prev.sample_time.is_finite()
        {
            let delta = current.sample_time - prev.sample_time;
            sample_delta_frames = Some(delta);
            if delta < 0.0 {
                anomalies.insert(TimeStampAnomaly::SampleTimeRegressed);
                messages.push("SampleTime 出现倒退".to_string());
            } else if delta > config.max_sample_time_jump_frames {
                anomalies.insert(TimeStampAnomaly::SampleTimeJumpExceeded);
                messages.push("SampleTime 帧增量超出最大跳变阈值".to_string());
            }
        }

        if current.flags.host_time_valid && prev.flags.host_time_valid {
            if current.host_time_ticks < prev.host_time_ticks {
                anomalies.insert(TimeStampAnomaly::HostTimeRegressed);
                messages.push("HostTime 出现倒退".to_string());
            } else if current.host_time_ticks == prev.host_time_ticks {
                anomalies.insert(TimeStampAnomaly::ZeroHostDelta);
                messages.push("HostTime 增量等于 0".to_string());
            } else {
                let tick_delta = current.host_time_ticks - prev.host_time_ticks;
                let h_delta = (tick_delta as f64) / current.host_ticks_per_second;
                host_delta_seconds = Some(h_delta);
                if let Some(s_delta) = sample_delta_frames
                    && s_delta >= 0.0
                    && h_delta > 0.0
                {
                    let implied = s_delta / h_delta;
                    implied_sample_rate_hz = Some(implied);
                    let scalar = if current.flags.rate_scalar_valid
                        && current.rate_scalar.is_finite()
                        && current.rate_scalar > 0.0
                    {
                        current.rate_scalar
                    } else {
                        1.0
                    };
                    let target_rate = config.nominal_sample_rate_hz * scalar;
                    let drift_ppm = ((implied - target_rate) / target_rate) * 1_000_000.0;
                    rate_drift_ppm = Some(drift_ppm);
                    if drift_ppm.abs() > config.max_clock_drift_ppm {
                        anomalies.insert(TimeStampAnomaly::ClockDriftExceeded);
                        messages.push(format!(
                            "估算时钟漂移 {:.2} ppm 超出阈值 {:.2} ppm",
                            drift_ppm, config.max_clock_drift_ppm
                        ));
                    }
                }
            }
        }
    }

    Ok(TimeStampValidationReport {
        is_valid: anomalies.is_empty(),
        host_time_seconds,
        sample_delta_frames,
        host_delta_seconds,
        implied_sample_rate_hz,
        rate_drift_ppm,
        anomalies,
        messages,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadBackoffPolicy {
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub hot_restart_threshold: u32,
    pub buffer_step_up_threshold: u32,
    pub max_consecutive_overloads: u32,
    pub stable_cycles_to_decay: u32,
    pub max_hot_restarts_in_window: u32,
    pub restart_window_ms: u64,
    pub allowed_buffer_sizes: Vec<u32>,
}

impl OverloadBackoffPolicy {
    pub fn standard() -> Self {
        Self {
            base_backoff_ms: 10,
            max_backoff_ms: 500,
            hot_restart_threshold: 3,
            buffer_step_up_threshold: 2,
            max_consecutive_overloads: 8,
            stable_cycles_to_decay: 64,
            max_hot_restarts_in_window: 3,
            restart_window_ms: 30_000,
            allowed_buffer_sizes: vec![64, 128, 256, 512, 1024],
        }
    }

    pub fn validate(&self) -> Result<(), CoreAudioHalSpecError> {
        if self.base_backoff_ms == 0 || self.max_backoff_ms < self.base_backoff_ms {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_BACKOFF_RANGE",
                "退避延迟上下限配置无效",
            ));
        }
        if self.hot_restart_threshold == 0 || self.max_consecutive_overloads == 0 {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_OVERLOAD_THRESHOLD",
                "过载触发阈值必须大于 0",
            ));
        }
        if self.stable_cycles_to_decay == 0 {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_DECAY_CYCLES",
                "稳定衰减周期数必须大于 0",
            ));
        }
        if self.restart_window_ms == 0 {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_RESTART_WINDOW",
                "热重启统计窗口必须大于 0",
            ));
        }
        if self.allowed_buffer_sizes.is_empty()
            || self.allowed_buffer_sizes.iter().any(|&size| size == 0)
        {
            return Err(CoreAudioHalSpecError::new(
                "E_INVALID_BUFFER_LADDER",
                "允许的缓冲帧数阶梯不能为空且均须大于 0",
            ));
        }
        for pair in self.allowed_buffer_sizes.windows(2) {
            if pair[0] >= pair[1] {
                return Err(CoreAudioHalSpecError::new(
                    "E_BUFFER_LADDER_UNSORTED",
                    "允许的缓冲帧数阶梯必须严格递增",
                ));
            }
        }
        Ok(())
    }

    pub fn backoff_delay_ms(&self, consecutive_overloads: u32) -> u64 {
        if consecutive_overloads == 0 {
            return 0;
        }
        let shift = consecutive_overloads.saturating_sub(1).min(20);
        let multiplier = 1_u64 << shift;
        self.base_backoff_ms
            .saturating_mul(multiplier)
            .min(self.max_backoff_ms)
    }

    pub fn next_buffer_size(&self, current_buffer_frames: u32) -> u32 {
        for &candidate in &self.allowed_buffer_sizes {
            if candidate > current_buffer_frames {
                return candidate;
            }
        }
        self.allowed_buffer_sizes
            .last()
            .copied()
            .unwrap_or(current_buffer_frames)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IoProcRecoveryAction {
    Continue,
    WaitBackoff {
        delay_ms: u64,
        consecutive_overloads: u32,
    },
    RequestHotRestart {
        delay_ms: u64,
        suggested_buffer_frames: u32,
        restart_attempt: u32,
    },
    DegradeToFallback {
        reason: String,
        suggested_buffer_frames: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoProcHealthSnapshot {
    pub state: IoProcState,
    pub current_buffer_frames: u32,
    pub consecutive_overloads: u32,
    pub total_overloads: u64,
    pub stable_cycles: u32,
    pub recent_hot_restarts: u32,
    pub overloads_by_buffer_size: BTreeMap<u32, u32>,
    pub degraded_buffer_sizes: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoProcOverloadStateMachine {
    policy: OverloadBackoffPolicy,
    state: IoProcState,
    current_buffer_frames: u32,
    consecutive_overloads: u32,
    total_overloads: u64,
    stable_cycles: u32,
    restart_timestamps_ms: Vec<u64>,
    overloads_by_buffer_size: BTreeMap<u32, u32>,
    degraded_buffer_sizes: BTreeSet<u32>,
}

impl IoProcOverloadStateMachine {
    pub fn new(
        policy: OverloadBackoffPolicy,
        initial_buffer_frames: u32,
    ) -> Result<Self, CoreAudioHalSpecError> {
        policy.validate()?;
        if initial_buffer_frames == 0 {
            return Err(CoreAudioHalSpecError::new(
                "E_BUFFER_SIZE_ZERO",
                "初始缓冲帧数必须大于 0",
            ));
        }
        Ok(Self {
            policy,
            state: IoProcState::Running,
            current_buffer_frames: initial_buffer_frames,
            consecutive_overloads: 0,
            total_overloads: 0,
            stable_cycles: 0,
            restart_timestamps_ms: Vec::new(),
            overloads_by_buffer_size: BTreeMap::new(),
            degraded_buffer_sizes: BTreeSet::new(),
        })
    }

    pub fn on_event(&mut self, event: IoProcEventKind, timestamp_ms: u64) -> IoProcRecoveryAction {
        self.prune_restart_window(timestamp_ms);
        match event {
            IoProcEventKind::NormalCycle => {
                self.stable_cycles = self.stable_cycles.saturating_add(1);
                if self.stable_cycles >= self.policy.stable_cycles_to_decay {
                    self.stable_cycles = 0;
                    if self.consecutive_overloads > 0 {
                        self.consecutive_overloads -= 1;
                    }
                    if self.consecutive_overloads == 0 && self.state != IoProcState::Degraded {
                        self.state = IoProcState::Running;
                    }
                }
                IoProcRecoveryAction::Continue
            }
            IoProcEventKind::ProcessorOverload => {
                self.stable_cycles = 0;
                self.consecutive_overloads = self.consecutive_overloads.saturating_add(1);
                self.total_overloads = self.total_overloads.saturating_add(1);
                let count = self
                    .overloads_by_buffer_size
                    .entry(self.current_buffer_frames)
                    .or_insert(0);
                *count = count.saturating_add(1);

                let delay_ms = self.policy.backoff_delay_ms(self.consecutive_overloads);
                if self.consecutive_overloads >= self.policy.max_consecutive_overloads {
                    self.state = IoProcState::Degraded;
                    let suggested = self.policy.next_buffer_size(self.current_buffer_frames);
                    self.degraded_buffer_sizes
                        .insert(self.current_buffer_frames);
                    return IoProcRecoveryAction::DegradeToFallback {
                        reason: "连续 IOProc 过载达到硬上限，切换至降级保护模式".to_string(),
                        suggested_buffer_frames: suggested,
                    };
                }

                if self.consecutive_overloads >= self.policy.hot_restart_threshold {
                    let recent_restarts = self.restart_timestamps_ms.len() as u32;
                    if recent_restarts >= self.policy.max_hot_restarts_in_window {
                        self.state = IoProcState::Degraded;
                        let suggested = self.policy.next_buffer_size(self.current_buffer_frames);
                        self.degraded_buffer_sizes
                            .insert(self.current_buffer_frames);
                        return IoProcRecoveryAction::DegradeToFallback {
                            reason: "统计窗口内 IOProc 热重启次数超限，切换至降级保护模式"
                                .to_string(),
                            suggested_buffer_frames: suggested,
                        };
                    }

                    let suggested =
                        if self.consecutive_overloads >= self.policy.buffer_step_up_threshold {
                            let next = self.policy.next_buffer_size(self.current_buffer_frames);
                            if next > self.current_buffer_frames {
                                self.degraded_buffer_sizes
                                    .insert(self.current_buffer_frames);
                            }
                            self.current_buffer_frames = next;
                            next
                        } else {
                            self.current_buffer_frames
                        };

                    self.restart_timestamps_ms.push(timestamp_ms);
                    self.state = IoProcState::HotRestarting;
                    return IoProcRecoveryAction::RequestHotRestart {
                        delay_ms,
                        suggested_buffer_frames: suggested,
                        restart_attempt: self.restart_timestamps_ms.len() as u32,
                    };
                }

                self.state = IoProcState::BackingOff;
                IoProcRecoveryAction::WaitBackoff {
                    delay_ms,
                    consecutive_overloads: self.consecutive_overloads,
                }
            }
            IoProcEventKind::DeviceFormatChanged
            | IoProcEventKind::SampleRateChanged
            | IoProcEventKind::ManualReset => {
                self.consecutive_overloads = 0;
                self.stable_cycles = 0;
                self.state = IoProcState::Running;
                if event == IoProcEventKind::ManualReset {
                    self.restart_timestamps_ms.clear();
                    self.degraded_buffer_sizes.clear();
                }
                IoProcRecoveryAction::Continue
            }
        }
    }

    pub fn snapshot(&self) -> IoProcHealthSnapshot {
        IoProcHealthSnapshot {
            state: self.state,
            current_buffer_frames: self.current_buffer_frames,
            consecutive_overloads: self.consecutive_overloads,
            total_overloads: self.total_overloads,
            stable_cycles: self.stable_cycles,
            recent_hot_restarts: self.restart_timestamps_ms.len() as u32,
            overloads_by_buffer_size: self.overloads_by_buffer_size.clone(),
            degraded_buffer_sizes: self.degraded_buffer_sizes.clone(),
        }
    }

    fn prune_restart_window(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.policy.restart_window_ms);
        self.restart_timestamps_ms.retain(|&ts| ts >= cutoff);
    }
}

#[cfg(test)]
mod tests;
