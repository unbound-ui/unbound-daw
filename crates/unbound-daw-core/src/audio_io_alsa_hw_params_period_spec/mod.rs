use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaStreamDirection {
    Playback,
    Capture,
    Duplex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaAccessMode {
    MmapInterleaved,
    MmapNonInterleaved,
    RwInterleaved,
    RwNonInterleaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaPcmFormat {
    S16Le,
    S24ThreeLe,
    S24Le,
    S32Le,
    Float32Le,
    Float64Le,
}

impl AlsaPcmFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::S16Le => 2,
            Self::S24ThreeLe => 3,
            Self::S24Le | Self::S32Le | Self::Float32Le => 4,
            Self::Float64Le => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeriodAlignmentMode {
    PowerOfTwo,
    FixedStep(u32),
    Unconstrained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunKind {
    Underrun,
    Overrun,
    Suspended,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunRecoveryAction {
    ContinueMonitoring,
    PrepareAndSilence,
    PrepareAndReprime,
    IncreasePeriodSize,
    IncreaseBufferPeriods,
    ReopenDevice,
    HaltStream,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaHwParamsError {
    EmptyDeviceId,
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedFormat {
        format: AlsaPcmFormat,
    },
    UnsupportedAccessMode {
        access_mode: AlsaAccessMode,
    },
    InvalidChannelCount {
        channels: u16,
        min_channels: u16,
        max_channels: u16,
    },
    InvalidCapabilityBounds {
        detail: String,
    },
    InvalidAlignmentStep {
        step_frames: u32,
    },
    PeriodOutOfRange {
        requested_frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    PeriodNotAligned {
        frames: u32,
    },
    BufferPeriodsOutOfRange {
        requested_periods: u32,
        min_periods: u32,
        max_periods: u32,
    },
    BufferSizeExceedsHardwareLimit {
        buffer_frames: u32,
        max_buffer_frames: u32,
    },
    InvalidSwThreshold {
        detail: String,
    },
    InvalidXrunPolicy {
        detail: String,
    },
    LatencyBudgetExceeded {
        actual_micros: u64,
        budget_micros: u64,
    },
    DeviceMismatch {
        target_device: String,
        requested_device: String,
    },
    DuplicateDeviceId {
        device_id: String,
    },
    DeviceNotFound {
        device_id: String,
    },
    ArithmeticOverflow,
}

impl AlsaHwParamsError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyDeviceId => String::from("音频设备标识不能为空"),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                format!("设备不支持采样率 {} 赫兹", sample_rate_hz)
            }
            Self::UnsupportedFormat { format } => {
                format!("设备不支持指定的采样格式 {:?}", format)
            }
            Self::UnsupportedAccessMode { access_mode } => {
                format!("设备不支持指定的访问模式 {:?}", access_mode)
            }
            Self::InvalidChannelCount {
                channels,
                min_channels,
                max_channels,
            } => format!(
                "声道数 {} 超出设备允许范围 {} 至 {}",
                channels, min_channels, max_channels
            ),
            Self::InvalidCapabilityBounds { detail } => {
                format!("硬件能力边界无效：{}", detail)
            }
            Self::InvalidAlignmentStep { step_frames } => {
                format!("周期对齐步长 {} 帧无效，必须大于零", step_frames)
            }
            Self::PeriodOutOfRange {
                requested_frames,
                min_frames,
                max_frames,
            } => format!(
                "请求周期大小 {} 帧超出硬件范围 {} 至 {} 帧",
                requested_frames, min_frames, max_frames
            ),
            Self::PeriodNotAligned { frames } => {
                format!("请求周期大小 {} 帧不满足硬件对齐约束", frames)
            }
            Self::BufferPeriodsOutOfRange {
                requested_periods,
                min_periods,
                max_periods,
            } => format!(
                "请求缓冲周期数 {} 超出硬件范围 {} 至 {}",
                requested_periods, min_periods, max_periods
            ),
            Self::BufferSizeExceedsHardwareLimit {
                buffer_frames,
                max_buffer_frames,
            } => format!(
                "总缓冲帧数 {} 超过硬件最大缓冲上限 {} 帧",
                buffer_frames, max_buffer_frames
            ),
            Self::InvalidSwThreshold { detail } => {
                format!("软件阈值配置无效：{}", detail)
            }
            Self::InvalidXrunPolicy { detail } => {
                format!("欠载或溢出恢复策略无效：{}", detail)
            }
            Self::LatencyBudgetExceeded {
                actual_micros,
                budget_micros,
            } => format!(
                "协商缓冲延迟 {} 微秒超出延迟预算 {} 微秒",
                actual_micros, budget_micros
            ),
            Self::DeviceMismatch {
                target_device,
                requested_device,
            } => {
                format!(
                    "请求设备标识 {} 与目标硬件能力 {} 不一致",
                    requested_device, target_device
                )
            }
            Self::DuplicateDeviceId { device_id } => {
                format!("设备标识 {} 已存在，禁止重复注册", device_id)
            }
            Self::DeviceNotFound { device_id } => {
                format!("未找到已注册的音频设备标识 {}", device_id)
            }
            Self::ArithmeticOverflow => String::from("参数计算发生整数溢出"),
        }
    }
}

impl fmt::Display for AlsaHwParamsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AlsaHwParamsError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaHwCapabilities {
    pub device_id: String,
    pub direction: AlsaStreamDirection,
    pub supported_rates_hz: BTreeSet<u32>,
    pub supported_formats: BTreeSet<AlsaPcmFormat>,
    pub supported_access_modes: BTreeSet<AlsaAccessMode>,
    pub min_channels: u16,
    pub max_channels: u16,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub min_periods: u32,
    pub max_periods: u32,
    pub max_buffer_frames: u32,
    pub period_alignment: PeriodAlignmentMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaHwParamsRequest {
    pub device_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: AlsaPcmFormat,
    pub access_mode: AlsaAccessMode,
    pub desired_period_frames: u32,
    pub desired_periods: u32,
    pub max_latency_micros: Option<u64>,
    pub allow_clamp: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlsaSwThresholdSpec {
    pub avail_min_frames: u32,
    pub start_threshold_frames: u32,
    pub stop_threshold_frames: u32,
    pub silence_threshold_frames: u32,
    pub silence_size_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedHwParams {
    pub device_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: AlsaPcmFormat,
    pub access_mode: AlsaAccessMode,
    pub period_frames: u32,
    pub periods: u32,
    pub buffer_frames: u32,
    pub period_bytes: u64,
    pub buffer_bytes: u64,
    pub period_latency_micros: u64,
    pub buffer_latency_micros: u64,
    pub clamped_period: bool,
    pub clamped_periods: bool,
    pub sw_thresholds: AlsaSwThresholdSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XrunRecoveryPolicy {
    pub window_millis: u64,
    pub warn_xrun_count: u32,
    pub escalate_period_xrun_count: u32,
    pub reopen_xrun_count: u32,
    pub halt_xrun_count: u32,
    pub max_consecutive_xruns: u32,
    pub cooldown_millis: u64,
    pub prefer_increase_periods_first: bool,
    pub enable_silence_fill: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XrunEventSample {
    pub timestamp_millis: u64,
    pub kind: XrunKind,
    pub delay_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunRecoveryDecision {
    pub severity: DiagnosticSeverity,
    pub action: XrunRecoveryAction,
    pub xrun_count_in_window: u32,
    pub consecutive_xruns: u32,
    pub kind_breakdown: BTreeMap<XrunKind, u32>,
    pub recommended_period_frames: u32,
    pub recommended_periods: u32,
    pub recommended_buffer_latency_micros: u64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaPoolAudit {
    pub registered_devices: usize,
    pub negotiated_devices: usize,
    pub max_buffer_latency_micros: u64,
    pub device_latencies_micros: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlsaHwSpecRegistry {
    capabilities: BTreeMap<String, AlsaHwCapabilities>,
    negotiated: BTreeMap<String, NegotiatedHwParams>,
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> Result<u64, AlsaHwParamsError> {
    if sample_rate_hz == 0 {
        return Err(AlsaHwParamsError::UnsupportedSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(frames)
        .checked_mul(1_000_000u128)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let denom = u128::from(sample_rate_hz);
    let micros = (numerator + denom - 1) / denom;
    u64::try_from(micros).map_err(|_| AlsaHwParamsError::ArithmeticOverflow)
}

pub fn validate_capabilities(caps: &AlsaHwCapabilities) -> Result<(), AlsaHwParamsError> {
    if caps.device_id.trim().is_empty() {
        return Err(AlsaHwParamsError::EmptyDeviceId);
    }
    if caps.supported_rates_hz.is_empty() || caps.supported_rates_hz.contains(&0) {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("支持的采样率集合不能为空且不可包含零"),
        });
    }
    if caps.supported_formats.is_empty() {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("支持的采样格式集合不能为空"),
        });
    }
    if caps.supported_access_modes.is_empty() {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("支持的访问模式集合不能为空"),
        });
    }
    if caps.min_channels == 0 || caps.min_channels > caps.max_channels {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("最小声道数必须大于零且不大于最大声道数"),
        });
    }
    if caps.min_period_frames == 0 || caps.min_period_frames > caps.max_period_frames {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("最小周期帧数必须大于零且不大于最大周期帧数"),
        });
    }
    if caps.min_periods < 2 || caps.min_periods > caps.max_periods {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("最小缓冲周期数必须不少于 2 且不大于最大缓冲周期数"),
        });
    }
    let min_buffer = caps
        .min_period_frames
        .checked_mul(caps.min_periods)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    if caps.max_buffer_frames < min_buffer {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("最大缓冲帧数小于最小周期与最小周期数的乘积"),
        });
    }
    if let PeriodAlignmentMode::FixedStep(step) = caps.period_alignment
        && step == 0
    {
        return Err(AlsaHwParamsError::InvalidAlignmentStep { step_frames: step });
    }
    Ok(())
}

fn is_period_aligned(frames: u32, alignment: PeriodAlignmentMode) -> bool {
    match alignment {
        PeriodAlignmentMode::PowerOfTwo => frames.is_power_of_two(),
        PeriodAlignmentMode::FixedStep(step) => step > 0 && frames.is_multiple_of(step),
        PeriodAlignmentMode::Unconstrained => true,
    }
}

pub fn align_period_frames(
    desired: u32,
    min_frames: u32,
    max_frames: u32,
    alignment: PeriodAlignmentMode,
) -> Result<u32, AlsaHwParamsError> {
    if min_frames == 0 || min_frames > max_frames {
        return Err(AlsaHwParamsError::InvalidCapabilityBounds {
            detail: String::from("周期帧数范围边界无效"),
        });
    }
    let clamped = desired.clamp(min_frames, max_frames);
    match alignment {
        PeriodAlignmentMode::Unconstrained => Ok(clamped),
        PeriodAlignmentMode::PowerOfTwo => {
            let mut candidate = clamped.next_power_of_two();
            if candidate > max_frames {
                let shift = 31u32.saturating_sub(max_frames.leading_zeros());
                candidate = 1u32 << shift;
            }
            if candidate < min_frames || candidate > max_frames {
                return Err(AlsaHwParamsError::PeriodNotAligned { frames: desired });
            }
            Ok(candidate)
        }
        PeriodAlignmentMode::FixedStep(step) => {
            if step == 0 {
                return Err(AlsaHwParamsError::InvalidAlignmentStep { step_frames: step });
            }
            let rem = clamped % step;
            let rounded_up = if rem == 0 {
                clamped
            } else {
                match clamped.checked_add(step - rem) {
                    Some(val) => val,
                    None => max_frames.saturating_add(1),
                }
            };
            let candidate = if rounded_up <= max_frames {
                rounded_up
            } else {
                (max_frames / step) * step
            };
            if candidate < min_frames || candidate > max_frames || candidate == 0 {
                return Err(AlsaHwParamsError::PeriodNotAligned { frames: desired });
            }
            Ok(candidate)
        }
    }
}

pub fn derive_default_sw_thresholds(
    period_frames: u32,
    periods: u32,
    direction: AlsaStreamDirection,
    enable_silence_fill: bool,
) -> Result<AlsaSwThresholdSpec, AlsaHwParamsError> {
    if period_frames == 0 || periods < 2 {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("周期帧数必须大于零且周期数不少于 2"),
        });
    }
    let buffer_frames = period_frames
        .checked_mul(periods)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let start_threshold_frames = match direction {
        AlsaStreamDirection::Playback => period_frames
            .checked_mul(2)
            .ok_or(AlsaHwParamsError::ArithmeticOverflow)?
            .min(buffer_frames),
        AlsaStreamDirection::Capture => period_frames,
        AlsaStreamDirection::Duplex => period_frames
            .checked_mul(2)
            .ok_or(AlsaHwParamsError::ArithmeticOverflow)?
            .min(buffer_frames),
    };
    let (silence_threshold_frames, silence_size_frames) = if enable_silence_fill {
        (period_frames, period_frames)
    } else {
        (0, 0)
    };
    Ok(AlsaSwThresholdSpec {
        avail_min_frames: period_frames,
        start_threshold_frames,
        stop_threshold_frames: buffer_frames,
        silence_threshold_frames,
        silence_size_frames,
    })
}

pub fn validate_sw_thresholds(
    sw: &AlsaSwThresholdSpec,
    period_frames: u32,
    buffer_frames: u32,
) -> Result<(), AlsaHwParamsError> {
    if period_frames == 0 || buffer_frames < period_frames {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("周期帧数或总缓冲帧数无效"),
        });
    }
    if sw.avail_min_frames == 0 || sw.avail_min_frames > buffer_frames {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("唤醒可用帧阈值必须大于零且不超过总缓冲帧数"),
        });
    }
    if sw.start_threshold_frames == 0 || sw.start_threshold_frames > buffer_frames {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("启动阈值必须大于零且不超过总缓冲帧数"),
        });
    }
    if sw.stop_threshold_frames < sw.start_threshold_frames {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("停止阈值不能小于启动阈值"),
        });
    }
    if sw.silence_threshold_frames > buffer_frames || sw.silence_size_frames > buffer_frames {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("静音填充阈值与长度均不能超过总缓冲帧数"),
        });
    }
    if sw.silence_threshold_frames == 0 && sw.silence_size_frames > 0 {
        return Err(AlsaHwParamsError::InvalidSwThreshold {
            detail: String::from("静音填充阈值为零时静音填充长度必须为零"),
        });
    }
    Ok(())
}

pub fn negotiate_hw_params(
    caps: &AlsaHwCapabilities,
    req: &AlsaHwParamsRequest,
    enable_silence_fill: bool,
) -> Result<NegotiatedHwParams, AlsaHwParamsError> {
    validate_capabilities(caps)?;
    if req.device_id.trim().is_empty() {
        return Err(AlsaHwParamsError::EmptyDeviceId);
    }
    if req.device_id != caps.device_id {
        return Err(AlsaHwParamsError::DeviceMismatch {
            target_device: caps.device_id.clone(),
            requested_device: req.device_id.clone(),
        });
    }
    if !caps.supported_rates_hz.contains(&req.sample_rate_hz) {
        return Err(AlsaHwParamsError::UnsupportedSampleRate {
            sample_rate_hz: req.sample_rate_hz,
        });
    }
    if !caps.supported_formats.contains(&req.format) {
        return Err(AlsaHwParamsError::UnsupportedFormat { format: req.format });
    }
    if !caps.supported_access_modes.contains(&req.access_mode) {
        return Err(AlsaHwParamsError::UnsupportedAccessMode {
            access_mode: req.access_mode,
        });
    }
    if req.channels < caps.min_channels || req.channels > caps.max_channels {
        return Err(AlsaHwParamsError::InvalidChannelCount {
            channels: req.channels,
            min_channels: caps.min_channels,
            max_channels: caps.max_channels,
        });
    }

    let (period_frames, clamped_period) = if req.allow_clamp {
        let aligned = align_period_frames(
            req.desired_period_frames,
            caps.min_period_frames,
            caps.max_period_frames,
            caps.period_alignment,
        )?;
        (aligned, aligned != req.desired_period_frames)
    } else {
        if req.desired_period_frames < caps.min_period_frames
            || req.desired_period_frames > caps.max_period_frames
        {
            return Err(AlsaHwParamsError::PeriodOutOfRange {
                requested_frames: req.desired_period_frames,
                min_frames: caps.min_period_frames,
                max_frames: caps.max_period_frames,
            });
        }
        if !is_period_aligned(req.desired_period_frames, caps.period_alignment) {
            return Err(AlsaHwParamsError::PeriodNotAligned {
                frames: req.desired_period_frames,
            });
        }
        (req.desired_period_frames, false)
    };

    let max_periods_by_buffer = caps.max_buffer_frames / period_frames;
    let effective_max_periods = caps.max_periods.min(max_periods_by_buffer);

    let (periods, clamped_periods) = if req.allow_clamp {
        if effective_max_periods < caps.min_periods {
            let attempted = period_frames
                .checked_mul(caps.min_periods)
                .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
            return Err(AlsaHwParamsError::BufferSizeExceedsHardwareLimit {
                buffer_frames: attempted,
                max_buffer_frames: caps.max_buffer_frames,
            });
        }
        let clamped = req
            .desired_periods
            .clamp(caps.min_periods, effective_max_periods);
        (clamped, clamped != req.desired_periods)
    } else {
        if req.desired_periods < caps.min_periods || req.desired_periods > caps.max_periods {
            return Err(AlsaHwParamsError::BufferPeriodsOutOfRange {
                requested_periods: req.desired_periods,
                min_periods: caps.min_periods,
                max_periods: caps.max_periods,
            });
        }
        let buffer_frames = period_frames
            .checked_mul(req.desired_periods)
            .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
        if buffer_frames > caps.max_buffer_frames {
            return Err(AlsaHwParamsError::BufferSizeExceedsHardwareLimit {
                buffer_frames,
                max_buffer_frames: caps.max_buffer_frames,
            });
        }
        (req.desired_periods, false)
    };

    let buffer_frames = period_frames
        .checked_mul(periods)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let frame_bytes = u64::from(req.channels)
        .checked_mul(u64::from(req.format.bytes_per_sample()))
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let period_bytes = u64::from(period_frames)
        .checked_mul(frame_bytes)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let buffer_bytes = u64::from(buffer_frames)
        .checked_mul(frame_bytes)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let period_latency_micros = frames_to_micros(period_frames, req.sample_rate_hz)?;
    let buffer_latency_micros = frames_to_micros(buffer_frames, req.sample_rate_hz)?;

    if let Some(budget_micros) = req.max_latency_micros
        && buffer_latency_micros > budget_micros
    {
        return Err(AlsaHwParamsError::LatencyBudgetExceeded {
            actual_micros: buffer_latency_micros,
            budget_micros,
        });
    }

    let sw_thresholds =
        derive_default_sw_thresholds(period_frames, periods, caps.direction, enable_silence_fill)?;
    validate_sw_thresholds(&sw_thresholds, period_frames, buffer_frames)?;

    Ok(NegotiatedHwParams {
        device_id: caps.device_id.clone(),
        sample_rate_hz: req.sample_rate_hz,
        channels: req.channels,
        format: req.format,
        access_mode: req.access_mode,
        period_frames,
        periods,
        buffer_frames,
        period_bytes,
        buffer_bytes,
        period_latency_micros,
        buffer_latency_micros,
        clamped_period,
        clamped_periods,
        sw_thresholds,
    })
}

pub fn validate_xrun_policy(policy: &XrunRecoveryPolicy) -> Result<(), AlsaHwParamsError> {
    if policy.window_millis == 0 {
        return Err(AlsaHwParamsError::InvalidXrunPolicy {
            detail: String::from("统计观测窗口时长必须大于零毫秒"),
        });
    }
    if policy.warn_xrun_count == 0 {
        return Err(AlsaHwParamsError::InvalidXrunPolicy {
            detail: String::from("告警阈值必须大于零"),
        });
    }
    if policy.escalate_period_xrun_count < policy.warn_xrun_count {
        return Err(AlsaHwParamsError::InvalidXrunPolicy {
            detail: String::from("扩容升级阈值不能小于告警阈值"),
        });
    }
    if policy.reopen_xrun_count < policy.escalate_period_xrun_count {
        return Err(AlsaHwParamsError::InvalidXrunPolicy {
            detail: String::from("设备重开阈值不能小于扩容升级阈值"),
        });
    }
    if policy.halt_xrun_count < policy.reopen_xrun_count {
        return Err(AlsaHwParamsError::InvalidXrunPolicy {
            detail: String::from("停流熔断阈值不能小于设备重开阈值"),
        });
    }
    if policy.max_consecutive_xruns == 0 {
        return Err(AlsaHwParamsError::InvalidXrunPolicy {
            detail: String::from("最大连续异常次数必须大于零"),
        });
    }
    Ok(())
}

fn next_larger_period(
    current: u32,
    max_frames: u32,
    alignment: PeriodAlignmentMode,
) -> Option<u32> {
    if current >= max_frames {
        return None;
    }
    match alignment {
        PeriodAlignmentMode::PowerOfTwo => {
            let doubled = current.checked_mul(2)?;
            if doubled <= max_frames {
                Some(doubled)
            } else {
                None
            }
        }
        PeriodAlignmentMode::FixedStep(step) => {
            let next = current.checked_add(step)?;
            if next <= max_frames { Some(next) } else { None }
        }
        PeriodAlignmentMode::Unconstrained => {
            let doubled = current.saturating_mul(2).min(max_frames);
            if doubled > current {
                Some(doubled)
            } else {
                None
            }
        }
    }
}

pub fn evaluate_xrun_recovery(
    caps: &AlsaHwCapabilities,
    current: &NegotiatedHwParams,
    policy: &XrunRecoveryPolicy,
    events: &[XrunEventSample],
    now_millis: u64,
    last_escalation_millis: Option<u64>,
) -> Result<XrunRecoveryDecision, AlsaHwParamsError> {
    validate_capabilities(caps)?;
    validate_xrun_policy(policy)?;
    if current.device_id != caps.device_id {
        return Err(AlsaHwParamsError::DeviceMismatch {
            target_device: caps.device_id.clone(),
            requested_device: current.device_id.clone(),
        });
    }

    let window_start = now_millis.saturating_sub(policy.window_millis);
    let mut kind_breakdown: BTreeMap<XrunKind, u32> = BTreeMap::new();
    let mut in_window_count: u32 = 0;
    let mut has_disconnected = false;
    let mut has_suspended = false;
    let mut consecutive_xruns: u32 = 0;

    for sample in events {
        if sample.timestamp_millis >= window_start && sample.timestamp_millis <= now_millis {
            in_window_count = in_window_count.saturating_add(1);
            let entry = kind_breakdown.entry(sample.kind).or_insert(0);
            *entry = entry.saturating_add(1);
            match sample.kind {
                XrunKind::Disconnected => has_disconnected = true,
                XrunKind::Suspended => has_suspended = true,
                XrunKind::Underrun | XrunKind::Overrun => {}
            }
        }
    }

    for sample in events.iter().rev() {
        if sample.timestamp_millis >= window_start && sample.timestamp_millis <= now_millis {
            consecutive_xruns = consecutive_xruns.saturating_add(1);
        } else {
            break;
        }
    }

    let in_cooldown = match last_escalation_millis {
        Some(ts) => now_millis.saturating_sub(ts) < policy.cooldown_millis,
        None => false,
    };

    let mut rec_period = current.period_frames;
    let mut rec_periods = current.periods;

    let (severity, action, reason_zh) = if has_disconnected {
        (
            DiagnosticSeverity::Critical,
            XrunRecoveryAction::HaltStream,
            String::from("检测到硬件音频设备断开连接，需立即停止音频流并等待重连"),
        )
    } else if in_window_count >= policy.halt_xrun_count {
        (
            DiagnosticSeverity::Critical,
            XrunRecoveryAction::HaltStream,
            format!(
                "窗口内累计异常 {} 次达到停流熔断阈值 {}，已终止实时流保护声卡",
                in_window_count, policy.halt_xrun_count
            ),
        )
    } else if has_suspended || in_window_count >= policy.reopen_xrun_count {
        (
            DiagnosticSeverity::Critical,
            XrunRecoveryAction::ReopenDevice,
            format!(
                "窗口内异常 {} 次或设备进入挂起状态，需重新打开硬件句柄并重配参数",
                in_window_count
            ),
        )
    } else if !in_cooldown
        && (in_window_count >= policy.escalate_period_xrun_count
            || consecutive_xruns >= policy.max_consecutive_xruns)
    {
        let can_inc_periods = current.periods < caps.max_periods
            && current
                .period_frames
                .checked_mul(current.periods + 1)
                .is_some_and(|buf| buf <= caps.max_buffer_frames);
        let next_period = next_larger_period(
            current.period_frames,
            caps.max_period_frames,
            caps.period_alignment,
        )
        .filter(|p| {
            p.checked_mul(current.periods)
                .is_some_and(|buf| buf <= caps.max_buffer_frames)
        });

        if policy.prefer_increase_periods_first && can_inc_periods {
            rec_periods = current.periods + 1;
            (
                DiagnosticSeverity::Warning,
                XrunRecoveryAction::IncreaseBufferPeriods,
                format!(
                    "窗口内异常 {} 次触发扩容，优先将缓冲周期数提升至 {}",
                    in_window_count, rec_periods
                ),
            )
        } else if let Some(np) = next_period {
            rec_period = np;
            (
                DiagnosticSeverity::Warning,
                XrunRecoveryAction::IncreasePeriodSize,
                format!(
                    "窗口内异常 {} 次触发扩容，将单周期帧数提升至 {} 帧",
                    in_window_count, rec_period
                ),
            )
        } else if can_inc_periods {
            rec_periods = current.periods + 1;
            (
                DiagnosticSeverity::Warning,
                XrunRecoveryAction::IncreaseBufferPeriods,
                format!(
                    "周期大小已达上限，将缓冲周期数提升至 {} 以吸收抖动",
                    rec_periods
                ),
            )
        } else {
            (
                DiagnosticSeverity::Critical,
                XrunRecoveryAction::ReopenDevice,
                String::from("缓冲周期与帧数均已达到硬件上限，建议重新打开音频设备"),
            )
        }
    } else if in_window_count >= policy.warn_xrun_count {
        if policy.enable_silence_fill {
            (
                DiagnosticSeverity::Warning,
                XrunRecoveryAction::PrepareAndSilence,
                format!(
                    "窗口内发生 {} 次欠载或溢出，执行流复位并填充静音帧后恢复",
                    in_window_count
                ),
            )
        } else {
            (
                DiagnosticSeverity::Warning,
                XrunRecoveryAction::PrepareAndReprime,
                format!(
                    "窗口内发生 {} 次欠载或溢出，执行流复位并重新预填充缓冲",
                    in_window_count
                ),
            )
        }
    } else {
        (
            DiagnosticSeverity::Info,
            XrunRecoveryAction::ContinueMonitoring,
            String::from("当前音频流运行稳定，未触发异常恢复阈值"),
        )
    };

    let rec_buffer = rec_period
        .checked_mul(rec_periods)
        .ok_or(AlsaHwParamsError::ArithmeticOverflow)?;
    let recommended_buffer_latency_micros = frames_to_micros(rec_buffer, current.sample_rate_hz)?;

    Ok(XrunRecoveryDecision {
        severity,
        action,
        xrun_count_in_window: in_window_count,
        consecutive_xruns,
        kind_breakdown,
        recommended_period_frames: rec_period,
        recommended_periods: rec_periods,
        recommended_buffer_latency_micros,
        reason_zh,
    })
}

impl AlsaHwSpecRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_capabilities(
        &mut self,
        caps: AlsaHwCapabilities,
    ) -> Result<(), AlsaHwParamsError> {
        validate_capabilities(&caps)?;
        if self.capabilities.contains_key(&caps.device_id) {
            return Err(AlsaHwParamsError::DuplicateDeviceId {
                device_id: caps.device_id,
            });
        }
        self.capabilities.insert(caps.device_id.clone(), caps);
        Ok(())
    }

    pub fn get_capabilities(&self, device_id: &str) -> Option<&AlsaHwCapabilities> {
        self.capabilities.get(device_id)
    }

    pub fn negotiate_and_commit(
        &mut self,
        req: &AlsaHwParamsRequest,
        enable_silence_fill: bool,
    ) -> Result<NegotiatedHwParams, AlsaHwParamsError> {
        let caps = self.capabilities.get(&req.device_id).ok_or_else(|| {
            AlsaHwParamsError::DeviceNotFound {
                device_id: req.device_id.clone(),
            }
        })?;
        let negotiated = negotiate_hw_params(caps, req, enable_silence_fill)?;
        self.negotiated
            .insert(req.device_id.clone(), negotiated.clone());
        Ok(negotiated)
    }

    pub fn active_params(&self, device_id: &str) -> Option<&NegotiatedHwParams> {
        self.negotiated.get(device_id)
    }

    pub fn remove_device(&mut self, device_id: &str) -> Result<(), AlsaHwParamsError> {
        if self.capabilities.remove(device_id).is_none() {
            return Err(AlsaHwParamsError::DeviceNotFound {
                device_id: device_id.to_string(),
            });
        }
        self.negotiated.remove(device_id);
        Ok(())
    }

    pub fn audit_pool(&self) -> AlsaPoolAudit {
        let mut max_buffer_latency_micros = 0u64;
        let mut device_latencies_micros = BTreeMap::new();
        for (id, params) in &self.negotiated {
            if params.buffer_latency_micros > max_buffer_latency_micros {
                max_buffer_latency_micros = params.buffer_latency_micros;
            }
            device_latencies_micros.insert(id.clone(), params.buffer_latency_micros);
        }
        AlsaPoolAudit {
            registered_devices: self.capabilities.len(),
            negotiated_devices: self.negotiated.len(),
            max_buffer_latency_micros,
            device_latencies_micros,
        }
    }
}

#[cfg(test)]
mod tests;
