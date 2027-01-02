use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const MICROS_PER_SECOND: u128 = 1_000_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_CHANNEL_COUNT: u16 = 2_048;
const MAX_HISTORY_DEFAULT: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioOutputReadyError {
    InvalidSampleRate(u32),
    InvalidBufferSize {
        frames: u32,
        min: u32,
        max: u32,
        granularity: i32,
    },
    InvalidChannelCount(u16),
    InvalidLatencyFrames(u32),
    InvalidTimeoutUs(u64),
    InvalidNotificationTimestamp {
        notify_us: u64,
        deadline_us: u64,
    },
    UnsupportedOutputReady,
    UnsupportedSelector {
        selector: u32,
    },
    DriverNotInitialized,
    BufferNotPrepared,
    AlreadyNotifiedInCycle {
        cycle_id: u64,
    },
    MissedDeadline {
        notify_us: u64,
        deadline_us: u64,
        overrun_us: u64,
    },
    EmptyDriverId,
    DriverLocked {
        driver_id: String,
    },
    CapacityExceeded {
        max_entries: usize,
    },
    UnknownDriver {
        driver_id: String,
    },
    InvalidThreshold(String),
}

impl fmt::Display for AsioOutputReadyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "无效采样率：{rate} Hz（允许范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidBufferSize {
                frames,
                min,
                max,
                granularity,
            } => {
                write!(
                    f,
                    "无效缓冲帧数：{frames}（允许范围 {min}..={max}，步进粒度 {granularity}）"
                )
            }
            Self::InvalidChannelCount(count) => {
                write!(f, "无效通道数：{count}（允许范围 1..={MAX_CHANNEL_COUNT}）")
            }
            Self::InvalidLatencyFrames(frames) => {
                write!(f, "无效延迟帧数：{frames}")
            }
            Self::InvalidTimeoutUs(timeout_us) => {
                write!(f, "无效超时阈值：{timeout_us} 微秒")
            }
            Self::InvalidNotificationTimestamp {
                notify_us,
                deadline_us,
            } => {
                write!(
                    f,
                    "无效提前完成通知时间戳：{notify_us} 微秒，周期截止时间为 {deadline_us} 微秒"
                )
            }
            Self::UnsupportedOutputReady => {
                write!(f, "当前 ASIO 驱动不支持 ASIOOutputReady 提前完成通知")
            }
            Self::UnsupportedSelector { selector } => {
                write!(f, "不支持的 ASIO 能力探测选择器：0x{selector:08x}")
            }
            Self::DriverNotInitialized => {
                write!(f, "ASIO 驱动尚未完成初始化")
            }
            Self::BufferNotPrepared => {
                write!(f, "当前音频周期缓冲尚未准备就绪")
            }
            Self::AlreadyNotifiedInCycle { cycle_id } => {
                write!(
                    f,
                    "周期 {cycle_id} 已发送过 ASIOOutputReady 通知，禁止重复提交"
                )
            }
            Self::MissedDeadline {
                notify_us,
                deadline_us,
                overrun_us,
            } => {
                write!(
                    f,
                    "ASIOOutputReady 通知错过截止时间：通知 {notify_us} 微秒，截止 {deadline_us} 微秒，超时 {overrun_us} 微秒"
                )
            }
            Self::EmptyDriverId => {
                write!(f, "ASIO 驱动标识不能为空")
            }
            Self::DriverLocked { driver_id } => {
                write!(f, "ASIO 驱动“{driver_id}”处于锁定状态，禁止修改")
            }
            Self::CapacityExceeded { max_entries } => {
                write!(f, "注册表容量已达上限：{max_entries}")
            }
            Self::UnknownDriver { driver_id } => {
                write!(f, "未找到指定的 ASIO 驱动：“{driver_id}”")
            }
            Self::InvalidThreshold(detail) => {
                write!(f, "无效阈值参数：{detail}")
            }
        }
    }
}

impl Error for AsioOutputReadyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioFutureSelector {
    OutputReady,
    CanTimeInfo,
    CanTimeCode,
    CanInputMonitor,
    CanInputGain,
    CanInputMeter,
    CanOutputGain,
    CanOutputMeter,
    SetInputMonitor,
    CanBufferSwitchTimeInfo,
    CanTransport,
    SetIoFormat,
    GetIoFormat,
    CanReportOverload,
    GetInternalBufferSamples,
}

impl AsioFutureSelector {
    pub fn selector_code(self) -> u32 {
        match self {
            Self::OutputReady => 0x0001,
            Self::CanTimeInfo => 0x0002,
            Self::CanTimeCode => 0x0003,
            Self::CanInputMonitor => 0x0004,
            Self::CanInputGain => 0x0005,
            Self::CanInputMeter => 0x0006,
            Self::CanOutputGain => 0x0007,
            Self::CanOutputMeter => 0x0008,
            Self::SetInputMonitor => 0x0009,
            Self::CanBufferSwitchTimeInfo => 0x000a,
            Self::CanTransport => 0x000b,
            Self::SetIoFormat => 0x000c,
            Self::GetIoFormat => 0x000d,
            Self::CanReportOverload => 0x000e,
            Self::GetInternalBufferSamples => 0x000f,
        }
    }

    pub fn from_selector_code(code: u32) -> Result<Self, AsioOutputReadyError> {
        match code {
            0x0001 => Ok(Self::OutputReady),
            0x0002 => Ok(Self::CanTimeInfo),
            0x0003 => Ok(Self::CanTimeCode),
            0x0004 => Ok(Self::CanInputMonitor),
            0x0005 => Ok(Self::CanInputGain),
            0x0006 => Ok(Self::CanInputMeter),
            0x0007 => Ok(Self::CanOutputGain),
            0x0008 => Ok(Self::CanOutputMeter),
            0x0009 => Ok(Self::SetInputMonitor),
            0x000a => Ok(Self::CanBufferSwitchTimeInfo),
            0x000b => Ok(Self::CanTransport),
            0x000c => Ok(Self::SetIoFormat),
            0x000d => Ok(Self::GetIoFormat),
            0x000e => Ok(Self::CanReportOverload),
            0x000f => Ok(Self::GetInternalBufferSamples),
            _ => Err(AsioOutputReadyError::UnsupportedSelector { selector: code }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OutputReady => "输出提前完成通知",
            Self::CanTimeInfo => "时间信息查询",
            Self::CanTimeCode => "时间码支持",
            Self::CanInputMonitor => "输入直接监听",
            Self::CanInputGain => "输入增益控制",
            Self::CanInputMeter => "输入电平表",
            Self::CanOutputGain => "输出增益控制",
            Self::CanOutputMeter => "输出电平表",
            Self::SetInputMonitor => "设置输入监听",
            Self::CanBufferSwitchTimeInfo => "带时间信息缓冲切换",
            Self::CanTransport => "走带控制联动",
            Self::SetIoFormat => "设置采样格式",
            Self::GetIoFormat => "获取采样格式",
            Self::CanReportOverload => "过载状态上报",
            Self::GetInternalBufferSamples => "内部缓冲帧数查询",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioSupportStatus {
    Supported,
    Unsupported,
    Unknown,
    ErrorCode(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioBufferConstraints {
    pub min_size_frames: u32,
    pub max_size_frames: u32,
    pub preferred_size_frames: u32,
    pub granularity: i32,
}

impl AsioBufferConstraints {
    pub fn new(
        min_size_frames: u32,
        max_size_frames: u32,
        preferred_size_frames: u32,
        granularity: i32,
    ) -> Result<Self, AsioOutputReadyError> {
        if min_size_frames == 0 || max_size_frames < min_size_frames {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                frames: preferred_size_frames,
                min: min_size_frames,
                max: max_size_frames,
                granularity,
            });
        }
        let constraints = Self {
            min_size_frames,
            max_size_frames,
            preferred_size_frames,
            granularity,
        };
        constraints.validate_buffer_size(preferred_size_frames)?;
        Ok(constraints)
    }

    pub fn validate_buffer_size(&self, frames: u32) -> Result<(), AsioOutputReadyError> {
        if frames < self.min_size_frames || frames > self.max_size_frames {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                frames,
                min: self.min_size_frames,
                max: self.max_size_frames,
                granularity: self.granularity,
            });
        }
        if self.granularity == -1 {
            if !frames.is_power_of_two() {
                return Err(AsioOutputReadyError::InvalidBufferSize {
                    frames,
                    min: self.min_size_frames,
                    max: self.max_size_frames,
                    granularity: self.granularity,
                });
            }
            return Ok(());
        }
        if self.granularity == 0 {
            if frames != self.min_size_frames {
                return Err(AsioOutputReadyError::InvalidBufferSize {
                    frames,
                    min: self.min_size_frames,
                    max: self.max_size_frames,
                    granularity: self.granularity,
                });
            }
            return Ok(());
        }
        if self.granularity < -1 {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                frames,
                min: self.min_size_frames,
                max: self.max_size_frames,
                granularity: self.granularity,
            });
        }
        let step = self.granularity as u32;
        if (frames - self.min_size_frames) % step != 0 {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                frames,
                min: self.min_size_frames,
                max: self.max_size_frames,
                granularity: self.granularity,
            });
        }
        Ok(())
    }

    pub fn nearest_valid_size(&self, target: u32) -> Result<u32, AsioOutputReadyError> {
        let clamped = target.clamp(self.min_size_frames, self.max_size_frames);
        if self.granularity == 0 {
            return Ok(self.min_size_frames);
        }
        if self.granularity == -1 {
            let mut candidate = self.min_size_frames.next_power_of_two();
            if candidate > self.max_size_frames {
                return Err(AsioOutputReadyError::InvalidBufferSize {
                    frames: target,
                    min: self.min_size_frames,
                    max: self.max_size_frames,
                    granularity: self.granularity,
                });
            }
            let mut best = candidate;
            let mut best_diff = best.abs_diff(clamped);
            while let Some(next) = candidate.checked_mul(2) {
                if next > self.max_size_frames {
                    break;
                }
                let diff = next.abs_diff(clamped);
                if diff < best_diff {
                    best = next;
                    best_diff = diff;
                }
                candidate = next;
            }
            return Ok(best);
        }
        if self.granularity < -1 {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                frames: target,
                min: self.min_size_frames,
                max: self.max_size_frames,
                granularity: self.granularity,
            });
        }
        let step = self.granularity as u32;
        let offset = clamped - self.min_size_frames;
        let lower_steps = offset / step;
        let lower = self.min_size_frames + lower_steps * step;
        let upper = lower.saturating_add(step).min(self.max_size_frames);
        if upper != lower
            && self.validate_buffer_size(upper).is_ok()
            && upper.abs_diff(clamped) < lower.abs_diff(clamped)
        {
            Ok(upper)
        } else {
            Ok(lower)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeSummary {
    pub supported_count: usize,
    pub unsupported_count: usize,
    pub unknown_count: usize,
    pub error_count: usize,
    pub output_ready_usable: bool,
    pub probe_confidence_percent: u8,
    pub fingerprint_u64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioDriverCapability {
    pub driver_id: String,
    pub driver_name: String,
    pub asio_version: u32,
    pub sample_rate_hz: u32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub base_input_latency_frames: u32,
    pub base_output_latency_frames: u32,
    pub safety_offset_frames: u32,
    pub buffer_constraints: AsioBufferConstraints,
    pub selector_results: BTreeMap<AsioFutureSelector, AsioSupportStatus>,
}

impl AsioDriverCapability {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        driver_id: String,
        driver_name: String,
        asio_version: u32,
        sample_rate_hz: u32,
        input_channels: u16,
        output_channels: u16,
        base_input_latency_frames: u32,
        base_output_latency_frames: u32,
        safety_offset_frames: u32,
        buffer_constraints: AsioBufferConstraints,
    ) -> Result<Self, AsioOutputReadyError> {
        if driver_id.trim().is_empty() {
            return Err(AsioOutputReadyError::EmptyDriverId);
        }
        validate_sample_rate(sample_rate_hz)?;
        if output_channels == 0 || output_channels > MAX_CHANNEL_COUNT {
            return Err(AsioOutputReadyError::InvalidChannelCount(output_channels));
        }
        if input_channels > MAX_CHANNEL_COUNT {
            return Err(AsioOutputReadyError::InvalidChannelCount(input_channels));
        }
        Ok(Self {
            driver_id,
            driver_name,
            asio_version,
            sample_rate_hz,
            input_channels,
            output_channels,
            base_input_latency_frames,
            base_output_latency_frames,
            safety_offset_frames,
            buffer_constraints,
            selector_results: BTreeMap::new(),
        })
    }

    pub fn record_probe(&mut self, selector: AsioFutureSelector, status: AsioSupportStatus) {
        self.selector_results.insert(selector, status);
    }

    pub fn supports_output_ready(&self) -> bool {
        matches!(
            self.selector_results.get(&AsioFutureSelector::OutputReady),
            Some(AsioSupportStatus::Supported)
        )
    }

    pub fn supports_internal_buffer_query(&self) -> bool {
        matches!(
            self.selector_results
                .get(&AsioFutureSelector::GetInternalBufferSamples),
            Some(AsioSupportStatus::Supported)
        )
    }

    pub fn probe_summary(&self) -> ProbeSummary {
        let mut supported_count = 0usize;
        let mut unsupported_count = 0usize;
        let mut unknown_count = 0usize;
        let mut error_count = 0usize;
        let mut hasher = Fnv64::new();

        hasher.write_str(&self.driver_id);
        hasher.write_u32(self.asio_version);
        hasher.write_u32(self.sample_rate_hz);
        hasher.write_u32(self.base_input_latency_frames);
        hasher.write_u32(self.base_output_latency_frames);
        hasher.write_u32(self.safety_offset_frames);

        for (selector, status) in &self.selector_results {
            hasher.write_u32(selector.selector_code());
            match status {
                AsioSupportStatus::Supported => {
                    supported_count += 1;
                    hasher.write_u8(1);
                }
                AsioSupportStatus::Unsupported => {
                    unsupported_count += 1;
                    hasher.write_u8(2);
                }
                AsioSupportStatus::Unknown => {
                    unknown_count += 1;
                    hasher.write_u8(3);
                }
                AsioSupportStatus::ErrorCode(code) => {
                    error_count += 1;
                    hasher.write_u8(4);
                    hasher.write_u32(*code as u32);
                }
            }
        }

        let total = self.selector_results.len();
        let probe_confidence_percent = if total == 0 {
            0
        } else {
            let decisive = supported_count + unsupported_count;
            ((decisive * 100) / total) as u8
        };

        ProbeSummary {
            supported_count,
            unsupported_count,
            unknown_count,
            error_count,
            output_ready_usable: self.supports_output_ready(),
            probe_confidence_percent,
            fingerprint_u64: hasher.finish(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyReductionMode {
    DisabledDoubleBuffered,
    SingleBufferSavings,
    ConservativeHalfBuffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyEvaluationPolicy {
    pub require_output_ready_probe: bool,
    pub min_safety_margin_frames: u32,
    pub max_allowed_round_trip_us: u64,
}

impl Default for LatencyEvaluationPolicy {
    fn default() -> Self {
        Self {
            require_output_ready_probe: true,
            min_safety_margin_frames: 0,
            max_allowed_round_trip_us: 100_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyBreakdown {
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub safety_offset_frames: u32,
    pub driver_double_buffer_frames: u32,
    pub output_ready_saved_frames: u32,
    pub effective_output_latency_frames: u32,
    pub effective_round_trip_frames: u32,
    pub round_trip_latency_us: u64,
    pub applied_mode: LatencyReductionMode,
    pub meets_safety_margin: bool,
    pub within_round_trip_budget: bool,
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AsioOutputReadyError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(AsioOutputReadyError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> Result<u64, AsioOutputReadyError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(frames) * MICROS_PER_SECOND;
    let den = u128::from(sample_rate_hz);
    let rounded = (num + den / 2) / den;
    Ok(rounded.min(u128::from(u64::MAX)) as u64)
}

pub fn evaluate_latency_breakdown(
    cap: &AsioDriverCapability,
    buffer_size_frames: u32,
    requested_mode: LatencyReductionMode,
    policy: &LatencyEvaluationPolicy,
) -> Result<LatencyBreakdown, AsioOutputReadyError> {
    validate_sample_rate(cap.sample_rate_hz)?;
    cap.buffer_constraints
        .validate_buffer_size(buffer_size_frames)?;

    let probe_ok = !policy.require_output_ready_probe || cap.supports_output_ready();
    let applied_mode = if probe_ok {
        requested_mode
    } else {
        LatencyReductionMode::DisabledDoubleBuffered
    };

    let driver_double_buffer_frames = buffer_size_frames.saturating_mul(2);
    let raw_output_latency = cap
        .base_output_latency_frames
        .saturating_add(cap.safety_offset_frames)
        .saturating_add(driver_double_buffer_frames);

    let output_ready_saved_frames = match applied_mode {
        LatencyReductionMode::DisabledDoubleBuffered => 0,
        LatencyReductionMode::SingleBufferSavings => buffer_size_frames,
        LatencyReductionMode::ConservativeHalfBuffer => buffer_size_frames / 2,
    };

    let effective_output_latency_frames =
        raw_output_latency.saturating_sub(output_ready_saved_frames);
    let input_latency_frames = cap
        .base_input_latency_frames
        .saturating_add(buffer_size_frames);
    let effective_round_trip_frames =
        input_latency_frames.saturating_add(effective_output_latency_frames);
    let round_trip_latency_us = frames_to_micros(effective_round_trip_frames, cap.sample_rate_hz)?;

    Ok(LatencyBreakdown {
        sample_rate_hz: cap.sample_rate_hz,
        buffer_size_frames,
        input_latency_frames,
        output_latency_frames: raw_output_latency,
        safety_offset_frames: cap.safety_offset_frames,
        driver_double_buffer_frames,
        output_ready_saved_frames,
        effective_output_latency_frames,
        effective_round_trip_frames,
        round_trip_latency_us,
        applied_mode,
        meets_safety_margin: cap.safety_offset_frames >= policy.min_safety_margin_frames,
        within_round_trip_budget: round_trip_latency_us <= policy.max_allowed_round_trip_us,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputReadyCycleState {
    Idle,
    Prepared,
    EarlyNotified,
    Completed,
    LateFallback,
    DisabledFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputReadyNotifyOutcome {
    EarlyNotified {
        cycle_id: u64,
        headroom_us: u64,
        saved_frames: u32,
    },
    LateAcceptedFallback {
        cycle_id: u64,
        overrun_us: u64,
    },
    DisabledFallback {
        cycle_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputReadyTimingConfig {
    pub early_notify_enabled: bool,
    pub lead_margin_us: u64,
    pub max_late_overrun_us: u64,
    pub auto_disable_after_misses: u32,
    pub cooldown_cycles: u64,
    pub max_history_entries: usize,
}

impl Default for OutputReadyTimingConfig {
    fn default() -> Self {
        Self {
            early_notify_enabled: true,
            lead_margin_us: 100,
            max_late_overrun_us: 250,
            auto_disable_after_misses: 3,
            cooldown_cycles: 8,
            max_history_entries: MAX_HISTORY_DEFAULT,
        }
    }
}

impl OutputReadyTimingConfig {
    pub fn validate(&self) -> Result<(), AsioOutputReadyError> {
        if self.auto_disable_after_misses == 0 {
            return Err(AsioOutputReadyError::InvalidThreshold(
                "连续超时自动回退阈值必须大于 0".to_string(),
            ));
        }
        if self.max_history_entries == 0 {
            return Err(AsioOutputReadyError::InvalidThreshold(
                "历史记录容量上限必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputReadyCycleReport {
    pub cycle_id: u64,
    pub buffer_frames: u32,
    pub start_us: u64,
    pub deadline_us: u64,
    pub notify_us: Option<u64>,
    pub end_us: u64,
    pub final_state: OutputReadyCycleState,
    pub saved_frames: u32,
    pub overrun_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorSnapshot {
    pub driver_id: String,
    pub state: OutputReadyCycleState,
    pub total_cycles: u64,
    pub total_early_notifies: u64,
    pub total_misses: u64,
    pub consecutive_misses: u32,
    pub cooldown_remaining: u64,
    pub total_saved_frames: u64,
    pub history_len: usize,
    pub output_ready_supported: bool,
}

#[derive(Debug, Clone)]
pub struct OutputReadyCoordinator {
    capability: AsioDriverCapability,
    config: OutputReadyTimingConfig,
    state: OutputReadyCycleState,
    active_cycle_id: u64,
    active_buffer_frames: u32,
    active_start_us: u64,
    active_deadline_us: u64,
    active_notify_us: Option<u64>,
    active_saved_frames: u32,
    active_overrun_us: u64,
    consecutive_misses: u32,
    cooldown_remaining: u64,
    total_cycles: u64,
    total_early_notifies: u64,
    total_misses: u64,
    total_saved_frames: u64,
    history: BTreeMap<u64, OutputReadyCycleReport>,
}

impl OutputReadyCoordinator {
    pub fn new(
        capability: AsioDriverCapability,
        config: OutputReadyTimingConfig,
    ) -> Result<Self, AsioOutputReadyError> {
        config.validate()?;
        Ok(Self {
            capability,
            config,
            state: OutputReadyCycleState::Idle,
            active_cycle_id: 0,
            active_buffer_frames: 0,
            active_start_us: 0,
            active_deadline_us: 0,
            active_notify_us: None,
            active_saved_frames: 0,
            active_overrun_us: 0,
            consecutive_misses: 0,
            cooldown_remaining: 0,
            total_cycles: 0,
            total_early_notifies: 0,
            total_misses: 0,
            total_saved_frames: 0,
            history: BTreeMap::new(),
        })
    }

    pub fn begin_cycle(
        &mut self,
        cycle_id: u64,
        start_us: u64,
        buffer_frames: u32,
    ) -> Result<(), AsioOutputReadyError> {
        self.capability
            .buffer_constraints
            .validate_buffer_size(buffer_frames)?;
        let period_us = frames_to_micros(buffer_frames, self.capability.sample_rate_hz)?;
        if period_us == 0 {
            return Err(AsioOutputReadyError::InvalidLatencyFrames(buffer_frames));
        }

        self.active_cycle_id = cycle_id;
        self.active_buffer_frames = buffer_frames;
        self.active_start_us = start_us;
        self.active_deadline_us = start_us.saturating_add(period_us);
        self.active_notify_us = None;
        self.active_saved_frames = 0;
        self.active_overrun_us = 0;
        self.state = OutputReadyCycleState::Prepared;
        Ok(())
    }

    pub fn notify_output_ready(
        &mut self,
        notify_us: u64,
    ) -> Result<OutputReadyNotifyOutcome, AsioOutputReadyError> {
        match self.state {
            OutputReadyCycleState::EarlyNotified
            | OutputReadyCycleState::LateFallback
            | OutputReadyCycleState::DisabledFallback => {
                return Err(AsioOutputReadyError::AlreadyNotifiedInCycle {
                    cycle_id: self.active_cycle_id,
                });
            }
            OutputReadyCycleState::Idle | OutputReadyCycleState::Completed => {
                return Err(AsioOutputReadyError::BufferNotPrepared);
            }
            OutputReadyCycleState::Prepared => {}
        }

        if notify_us < self.active_start_us {
            return Err(AsioOutputReadyError::InvalidNotificationTimestamp {
                notify_us,
                deadline_us: self.active_deadline_us,
            });
        }

        if !self.config.early_notify_enabled
            || !self.capability.supports_output_ready()
            || self.cooldown_remaining > 0
        {
            self.active_notify_us = Some(notify_us);
            self.state = OutputReadyCycleState::DisabledFallback;
            return Ok(OutputReadyNotifyOutcome::DisabledFallback {
                cycle_id: self.active_cycle_id,
            });
        }

        let target_deadline = self
            .active_deadline_us
            .saturating_sub(self.config.lead_margin_us);
        if notify_us <= target_deadline {
            let headroom_us = target_deadline.saturating_sub(notify_us);
            self.active_notify_us = Some(notify_us);
            self.active_saved_frames = self.active_buffer_frames;
            self.active_overrun_us = 0;
            self.consecutive_misses = 0;
            self.total_early_notifies = self.total_early_notifies.saturating_add(1);
            self.total_saved_frames = self
                .total_saved_frames
                .saturating_add(u64::from(self.active_buffer_frames));
            self.state = OutputReadyCycleState::EarlyNotified;
            return Ok(OutputReadyNotifyOutcome::EarlyNotified {
                cycle_id: self.active_cycle_id,
                headroom_us,
                saved_frames: self.active_buffer_frames,
            });
        }

        let overrun_us = notify_us.saturating_sub(target_deadline);
        self.active_notify_us = Some(notify_us);
        self.active_overrun_us = overrun_us;
        self.total_misses = self.total_misses.saturating_add(1);
        self.consecutive_misses = self.consecutive_misses.saturating_add(1);
        if self.consecutive_misses >= self.config.auto_disable_after_misses {
            self.cooldown_remaining = self.config.cooldown_cycles;
            self.consecutive_misses = 0;
        }
        self.state = OutputReadyCycleState::LateFallback;

        if overrun_us > self.config.max_late_overrun_us {
            return Err(AsioOutputReadyError::MissedDeadline {
                notify_us,
                deadline_us: target_deadline,
                overrun_us,
            });
        }

        Ok(OutputReadyNotifyOutcome::LateAcceptedFallback {
            cycle_id: self.active_cycle_id,
            overrun_us,
        })
    }

    pub fn finish_cycle(
        &mut self,
        end_us: u64,
    ) -> Result<OutputReadyCycleReport, AsioOutputReadyError> {
        if matches!(self.state, OutputReadyCycleState::Idle) {
            return Err(AsioOutputReadyError::BufferNotPrepared);
        }

        if self.cooldown_remaining > 0
            && matches!(self.state, OutputReadyCycleState::DisabledFallback)
        {
            self.cooldown_remaining -= 1;
        }

        let final_state = match self.state {
            OutputReadyCycleState::EarlyNotified => OutputReadyCycleState::Completed,
            other => other,
        };

        let report = OutputReadyCycleReport {
            cycle_id: self.active_cycle_id,
            buffer_frames: self.active_buffer_frames,
            start_us: self.active_start_us,
            deadline_us: self.active_deadline_us,
            notify_us: self.active_notify_us,
            end_us,
            final_state,
            saved_frames: self.active_saved_frames,
            overrun_us: self.active_overrun_us,
        };

        self.total_cycles = self.total_cycles.saturating_add(1);
        self.history.insert(report.cycle_id, report.clone());
        while self.history.len() > self.config.max_history_entries {
            if let Some(oldest_key) = self.history.keys().next().copied() {
                self.history.remove(&oldest_key);
            } else {
                break;
            }
        }
        self.state = OutputReadyCycleState::Idle;
        Ok(report)
    }

    pub fn rollback_to_disabled_fallback(&mut self) {
        self.config.early_notify_enabled = false;
        self.active_saved_frames = 0;
        if matches!(self.state, OutputReadyCycleState::Prepared) {
            self.state = OutputReadyCycleState::DisabledFallback;
        }
    }

    pub fn snapshot(&self) -> CoordinatorSnapshot {
        CoordinatorSnapshot {
            driver_id: self.capability.driver_id.clone(),
            state: self.state,
            total_cycles: self.total_cycles,
            total_early_notifies: self.total_early_notifies,
            total_misses: self.total_misses,
            consecutive_misses: self.consecutive_misses,
            cooldown_remaining: self.cooldown_remaining,
            total_saved_frames: self.total_saved_frames,
            history_len: self.history.len(),
            output_ready_supported: self.capability.supports_output_ready(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AsioOutputReadyRegistry {
    max_entries: usize,
    drivers: BTreeMap<String, AsioDriverCapability>,
    locked_drivers: BTreeSet<String>,
}

impl AsioOutputReadyRegistry {
    pub fn new(max_entries: usize) -> Result<Self, AsioOutputReadyError> {
        if max_entries == 0 {
            return Err(AsioOutputReadyError::InvalidThreshold(
                "驱动注册表最大容量必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            max_entries,
            drivers: BTreeMap::new(),
            locked_drivers: BTreeSet::new(),
        })
    }

    pub fn register_driver(
        &mut self,
        capability: AsioDriverCapability,
    ) -> Result<(), AsioOutputReadyError> {
        if self.locked_drivers.contains(&capability.driver_id) {
            return Err(AsioOutputReadyError::DriverLocked {
                driver_id: capability.driver_id,
            });
        }
        if !self.drivers.contains_key(&capability.driver_id)
            && self.drivers.len() >= self.max_entries
        {
            return Err(AsioOutputReadyError::CapacityExceeded {
                max_entries: self.max_entries,
            });
        }
        self.drivers
            .insert(capability.driver_id.clone(), capability);
        Ok(())
    }

    pub fn set_driver_locked(
        &mut self,
        driver_id: &str,
        locked: bool,
    ) -> Result<(), AsioOutputReadyError> {
        if !self.drivers.contains_key(driver_id) {
            return Err(AsioOutputReadyError::UnknownDriver {
                driver_id: driver_id.to_string(),
            });
        }
        if locked {
            self.locked_drivers.insert(driver_id.to_string());
        } else {
            self.locked_drivers.remove(driver_id);
        }
        Ok(())
    }

    pub fn update_probe(
        &mut self,
        driver_id: &str,
        selector: AsioFutureSelector,
        status: AsioSupportStatus,
    ) -> Result<(), AsioOutputReadyError> {
        if self.locked_drivers.contains(driver_id) {
            return Err(AsioOutputReadyError::DriverLocked {
                driver_id: driver_id.to_string(),
            });
        }
        let entry =
            self.drivers
                .get_mut(driver_id)
                .ok_or_else(|| AsioOutputReadyError::UnknownDriver {
                    driver_id: driver_id.to_string(),
                })?;
        entry.record_probe(selector, status);
        Ok(())
    }

    pub fn evaluate_driver_latency(
        &self,
        driver_id: &str,
        buffer_size_frames: u32,
        mode: LatencyReductionMode,
        policy: &LatencyEvaluationPolicy,
    ) -> Result<LatencyBreakdown, AsioOutputReadyError> {
        let cap =
            self.drivers
                .get(driver_id)
                .ok_or_else(|| AsioOutputReadyError::UnknownDriver {
                    driver_id: driver_id.to_string(),
                })?;
        evaluate_latency_breakdown(cap, buffer_size_frames, mode, policy)
    }

    pub fn output_ready_capable_drivers(&self) -> Vec<String> {
        self.drivers
            .iter()
            .filter(|(_, cap)| cap.supports_output_ready())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn fingerprint_u64(&self) -> u64 {
        let mut hasher = Fnv64::new();
        hasher.write_u32(self.drivers.len() as u32);
        for (id, cap) in &self.drivers {
            hasher.write_str(id);
            hasher.write_u8(u8::from(self.locked_drivers.contains(id)));
            let summary = cap.probe_summary();
            hasher.write_u64(summary.fingerprint_u64);
        }
        hasher.finish()
    }
}

struct Fnv64 {
    state: u64,
}

impl Fnv64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.state ^= u64::from(value);
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    fn write_u32(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.write_u8(byte);
        }
    }

    fn write_u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.write_u8(byte);
        }
    }

    fn write_str(&mut self, value: &str) {
        self.write_u32(value.len() as u32);
        for byte in value.as_bytes() {
            self.write_u8(*byte);
        }
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
