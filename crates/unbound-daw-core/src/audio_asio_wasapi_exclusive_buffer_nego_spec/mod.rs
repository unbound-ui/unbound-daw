use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const REFERENCE_TIME_TICKS_PER_SECOND: u64 = 10_000_000;
const MIN_VALID_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_VALID_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_REASONABLE_RTL_FRAMES: u32 = 192_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioDriverBackend {
    Asio,
    WasapiExclusive,
    WasapiSharedEvent,
}

impl AudioDriverBackend {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Asio => "ASIO 专业低延迟驱动",
            Self::WasapiExclusive => "WASAPI 独占事件驱动",
            Self::WasapiSharedEvent => "WASAPI 共享事件驱动",
        }
    }

    pub fn is_exclusive(self) -> bool {
        matches!(self, Self::Asio | Self::WasapiExclusive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    Float32,
    Int32,
    Int24In32,
    Int24Packed,
    Int16,
}

impl SampleFormat {
    pub fn bits_per_sample(self) -> u16 {
        match self {
            Self::Float32 | Self::Int32 => 32,
            Self::Int24In32 | Self::Int24Packed => 24,
            Self::Int16 => 16,
        }
    }

    pub fn container_bytes(self) -> u8 {
        match self {
            Self::Float32 | Self::Int32 | Self::Int24In32 => 4,
            Self::Int24Packed => 3,
            Self::Int16 => 2,
        }
    }

    pub fn dynamic_range_db(self) -> f64 {
        match self {
            Self::Float32 => 144.5,
            Self::Int32 => 192.6,
            Self::Int24In32 | Self::Int24Packed => 144.5,
            Self::Int16 => 96.3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Float32 => "32位浮点",
            Self::Int32 => "32位定点整型",
            Self::Int24In32 => "24位对齐32位容器",
            Self::Int24Packed => "24位紧凑封装",
            Self::Int16 => "16位定点整型",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatPreferenceMode {
    StudioFloatFirst,
    HardwareFixedPointFirst,
}

impl FormatPreferenceMode {
    pub fn priority_order(self) -> [SampleFormat; 5] {
        match self {
            Self::StudioFloatFirst => [
                SampleFormat::Float32,
                SampleFormat::Int32,
                SampleFormat::Int24In32,
                SampleFormat::Int24Packed,
                SampleFormat::Int16,
            ],
            Self::HardwareFixedPointFirst => [
                SampleFormat::Int32,
                SampleFormat::Int24In32,
                SampleFormat::Int24Packed,
                SampleFormat::Float32,
                SampleFormat::Int16,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAlignmentPolicy {
    Nearest,
    RoundUpSafe,
    RoundDownLowLatency,
    PreferDriverDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRateFallbackPolicy {
    StrictExact,
    StrictClockFamilyOnly,
    PreferSameClockFamilyThenNearest,
    NearestHigherOrEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockFamily {
    Family48k,
    Family44k1,
    Other,
}

impl ClockFamily {
    pub fn classify(sample_rate_hz: u32) -> Self {
        if sample_rate_hz > 0 && sample_rate_hz % 48_000 == 0 {
            Self::Family48k
        } else if sample_rate_hz > 0 && sample_rate_hz % 44_100 == 0 {
            Self::Family44k1
        } else if sample_rate_hz == 24_000 || sample_rate_hz == 16_000 || sample_rate_hz == 8_000 {
            Self::Family48k
        } else if sample_rate_hz == 22_050 || sample_rate_hz == 11_025 {
            Self::Family44k1
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExclusiveConflictState {
    Available,
    InUseByOtherApp,
    ExclusiveModeDisabledByPolicy,
    FormatUnsupportedInExclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExclusiveFallbackPolicy {
    FailOnConflict,
    FallbackToWasapiSharedEvent,
    RetryExclusiveThenFallback { max_retries: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    ExclusiveDeviceInUse,
    ExclusiveDisabledBySystemPolicy,
    ExclusiveFormatUnsupported,
    ExclusiveLockLostDuringStream,
}

impl FallbackReason {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::ExclusiveDeviceInUse => "独占模式被其他音频进程占用，已回退至共享事件驱动模式",
            Self::ExclusiveDisabledBySystemPolicy => {
                "系统策略禁止音频独占模式，已回退至共享事件驱动模式"
            }
            Self::ExclusiveFormatUnsupported => {
                "设备在独占模式下不支持目标格式，已回退至共享事件驱动模式"
            }
            Self::ExclusiveLockLostDuringStream => {
                "运行期间失去独占模式控制权，已降级为共享事件驱动模式"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioGranularitySpec {
    pub min_frames: u32,
    pub max_frames: u32,
    pub preferred_frames: u32,
    pub granularity: i32,
}

impl AsioGranularitySpec {
    pub fn validate(&self) -> Result<(), AudioIoNegoError> {
        if self.min_frames == 0 || self.max_frames == 0 {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: "ASIO 最小或最大缓冲帧数不能为零".to_string(),
            });
        }
        if self.min_frames > self.max_frames {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!(
                    "ASIO 最小缓冲帧数（{}）大于最大缓冲帧数（{}）",
                    self.min_frames, self.max_frames
                ),
            });
        }
        if self.preferred_frames < self.min_frames || self.preferred_frames > self.max_frames {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!(
                    "ASIO 推荐缓冲帧数（{}）超出合法区间 [{}..={}]",
                    self.preferred_frames, self.min_frames, self.max_frames
                ),
            });
        }
        if self.granularity < -1 {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!("ASIO 缓冲粒度参数非法：{}", self.granularity),
            });
        }
        if self.granularity == 0 && self.min_frames != self.max_frames {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: "ASIO 粒度为零时最小与最大缓冲帧数必须一致".to_string(),
            });
        }
        if self.granularity == -1 && self.valid_candidates().is_empty() {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!(
                    "ASIO 2的幂粒度区间 [{}..={}] 内不存在合法候选帧数",
                    self.min_frames, self.max_frames
                ),
            });
        }
        Ok(())
    }

    pub fn valid_candidates(&self) -> Vec<u32> {
        let mut out = Vec::new();
        if self.min_frames == 0 || self.min_frames > self.max_frames {
            return out;
        }
        if self.granularity == 0 {
            out.push(self.preferred_frames);
            return out;
        }
        if self.granularity == -1 {
            let mut val: u64 = 1;
            while val < self.min_frames as u64 {
                val = val.saturating_mul(2);
                if val == 0 {
                    break;
                }
            }
            while val > 0 && val <= self.max_frames as u64 {
                out.push(val as u32);
                val = val.saturating_mul(2);
            }
            return out;
        }
        if self.granularity > 0 {
            let step = self.granularity as u64;
            let mut val = self.min_frames as u64;
            let limit = self.max_frames as u64;
            let mut guard: usize = 0;
            while val <= limit && guard < 4096 {
                out.push(val as u32);
                val = val.saturating_add(step);
                guard += 1;
            }
        }
        out
    }

    pub fn negotiate_frames(
        &self,
        requested_frames: u32,
        policy: BufferAlignmentPolicy,
    ) -> Result<u32, AudioIoNegoError> {
        self.validate()?;
        if requested_frames == 0 {
            return Err(AudioIoNegoError::InvalidRequest {
                detail: "请求的音频缓冲帧数必须大于零".to_string(),
            });
        }
        if policy == BufferAlignmentPolicy::PreferDriverDefault {
            return Ok(self.preferred_frames);
        }
        let candidates = self.valid_candidates();
        if candidates.is_empty() {
            return Err(AudioIoNegoError::BufferNegotiationFailed {
                detail: "ASIO 驱动未提供任何可用缓冲候选值".to_string(),
            });
        }
        select_aligned_candidate(&candidates, requested_frames, policy)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiPeriodSpec {
    pub default_period_100ns: u64,
    pub minimum_period_100ns: u64,
    pub alignment_frames: u32,
    pub shared_mix_sample_rate_hz: u32,
    pub shared_mix_format: SampleFormat,
}

impl WasapiPeriodSpec {
    pub fn validate(&self) -> Result<(), AudioIoNegoError> {
        if self.minimum_period_100ns == 0 || self.default_period_100ns == 0 {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: "WASAPI 默认周期与最小周期必须大于零".to_string(),
            });
        }
        if self.minimum_period_100ns > self.default_period_100ns {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!(
                    "WASAPI 最小周期（{}）大于默认周期（{}）",
                    self.minimum_period_100ns, self.default_period_100ns
                ),
            });
        }
        if self.alignment_frames == 0 {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: "WASAPI 硬件帧对齐步长必须大于零".to_string(),
            });
        }
        if !is_valid_sample_rate(self.shared_mix_sample_rate_hz) {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!(
                    "WASAPI 共享混音采样率超出合法范围：{} 赫兹",
                    self.shared_mix_sample_rate_hz
                ),
            });
        }
        Ok(())
    }

    pub fn period_100ns_to_frames_ceil(&self, period_100ns: u64, sample_rate_hz: u32) -> u32 {
        let numerator = (period_100ns as u128).saturating_mul(sample_rate_hz as u128);
        let denom = REFERENCE_TIME_TICKS_PER_SECOND as u128;
        let frames = numerator.div_ceil(denom);
        if frames == 0 {
            1
        } else if frames > u32::MAX as u128 {
            u32::MAX
        } else {
            frames as u32
        }
    }

    pub fn frames_to_period_100ns(&self, frames: u32, sample_rate_hz: u32) -> u64 {
        let numerator = (frames as u128)
            .saturating_mul(REFERENCE_TIME_TICKS_PER_SECOND as u128)
            .saturating_add((sample_rate_hz as u128) / 2);
        let ticks = numerator / (sample_rate_hz as u128);
        if ticks > u64::MAX as u128 {
            u64::MAX
        } else {
            ticks as u64
        }
    }

    pub fn negotiate_exclusive_frames(
        &self,
        requested_frames: u32,
        sample_rate_hz: u32,
        policy: BufferAlignmentPolicy,
    ) -> Result<(u32, u64), AudioIoNegoError> {
        self.validate()?;
        if requested_frames == 0 {
            return Err(AudioIoNegoError::InvalidRequest {
                detail: "请求的 WASAPI 独占缓冲帧数必须大于零".to_string(),
            });
        }
        if !is_valid_sample_rate(sample_rate_hz) {
            return Err(AudioIoNegoError::InvalidRequest {
                detail: format!("请求的采样率超出合法范围：{} 赫兹", sample_rate_hz),
            });
        }
        let min_frames = align_up(
            self.period_100ns_to_frames_ceil(self.minimum_period_100ns, sample_rate_hz),
            self.alignment_frames,
        );
        let default_frames = align_up(
            self.period_100ns_to_frames_ceil(self.default_period_100ns, sample_rate_hz),
            self.alignment_frames,
        );
        let target = match policy {
            BufferAlignmentPolicy::PreferDriverDefault => default_frames,
            BufferAlignmentPolicy::RoundUpSafe => {
                align_up(requested_frames.max(min_frames), self.alignment_frames)
            }
            BufferAlignmentPolicy::RoundDownLowLatency => {
                let floored = align_down(requested_frames, self.alignment_frames);
                floored.max(min_frames)
            }
            BufferAlignmentPolicy::Nearest => {
                if requested_frames <= min_frames {
                    min_frames
                } else {
                    let down = align_down(requested_frames, self.alignment_frames).max(min_frames);
                    let up = align_up(requested_frames, self.alignment_frames);
                    let diff_down = requested_frames.saturating_sub(down);
                    let diff_up = up.saturating_sub(requested_frames);
                    if diff_down <= diff_up { down } else { up }
                }
            }
        };
        let period_100ns = self.frames_to_period_100ns(target, sample_rate_hz);
        Ok((target, period_100ns))
    }

    pub fn shared_event_frames(&self) -> Result<(u32, u64), AudioIoNegoError> {
        self.validate()?;
        let frames = self
            .period_100ns_to_frames_ceil(self.default_period_100ns, self.shared_mix_sample_rate_hz);
        Ok((frames, self.default_period_100ns))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareLatencySpec {
    pub driver_input_latency_frames: u32,
    pub driver_output_latency_frames: u32,
    pub safety_offset_in_frames: u32,
    pub safety_offset_out_frames: u32,
    pub converter_adc_dac_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceCapabilities {
    pub device_id: String,
    pub display_name: String,
    pub supported_backends: BTreeSet<AudioDriverBackend>,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub supported_formats: BTreeSet<SampleFormat>,
    pub input_channels: u16,
    pub output_channels: u16,
    pub asio_spec: Option<AsioGranularitySpec>,
    pub wasapi_spec: Option<WasapiPeriodSpec>,
    pub hardware_latency: HardwareLatencySpec,
}

impl AudioDeviceCapabilities {
    pub fn validate(&self) -> Result<(), AudioIoNegoError> {
        if self.device_id.trim().is_empty() {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: "音频设备标识不能为空".to_string(),
            });
        }
        if self.supported_backends.is_empty() {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!("设备「{}」未声明任何支持的驱动后端", self.device_id),
            });
        }
        if self.supported_sample_rates_hz.is_empty() {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!("设备「{}」未声明任何支持的采样率", self.device_id),
            });
        }
        for rate in &self.supported_sample_rates_hz {
            if !is_valid_sample_rate(*rate) {
                return Err(AudioIoNegoError::InvalidDeviceCapability {
                    detail: format!("设备「{}」包含非法采样率：{} 赫兹", self.device_id, rate),
                });
            }
        }
        if self.supported_formats.is_empty() {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!("设备「{}」未声明任何支持的采样格式", self.device_id),
            });
        }
        if self.input_channels == 0 && self.output_channels == 0 {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: format!("设备「{}」输入与输出通道数不能同时为零", self.device_id),
            });
        }
        if self.supported_backends.contains(&AudioDriverBackend::Asio) {
            match &self.asio_spec {
                Some(spec) => spec.validate()?,
                None => {
                    return Err(AudioIoNegoError::InvalidDeviceCapability {
                        detail: format!(
                            "设备「{}」声明支持 ASIO 但缺少缓冲粒度规范",
                            self.device_id
                        ),
                    });
                }
            }
        }
        if self
            .supported_backends
            .contains(&AudioDriverBackend::WasapiExclusive)
            || self
                .supported_backends
                .contains(&AudioDriverBackend::WasapiSharedEvent)
        {
            match &self.wasapi_spec {
                Some(spec) => spec.validate()?,
                None => {
                    return Err(AudioIoNegoError::InvalidDeviceCapability {
                        detail: format!(
                            "设备「{}」声明支持 WASAPI 但缺少周期对齐规范",
                            self.device_id
                        ),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamNegotiationRequest {
    pub preferred_backend: AudioDriverBackend,
    pub requested_sample_rate_hz: u32,
    pub requested_buffer_frames: u32,
    pub buffer_alignment: BufferAlignmentPolicy,
    pub sample_rate_fallback: SampleRateFallbackPolicy,
    pub format_preference: FormatPreferenceMode,
    pub custom_format_order: Vec<SampleFormat>,
    pub exclusive_fallback: ExclusiveFallbackPolicy,
    pub exclusive_conflict: ExclusiveConflictState,
    pub resampler_latency_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBreakdown {
    pub input_buffer_frames: u32,
    pub output_buffer_frames: u32,
    pub driver_input_latency_frames: u32,
    pub driver_output_latency_frames: u32,
    pub safety_offset_in_frames: u32,
    pub safety_offset_out_frames: u32,
    pub converter_adc_dac_frames: u32,
    pub resampler_latency_frames: u32,
    pub reported_rtl_frames: u32,
    pub reported_rtl_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedStreamConfig {
    pub device_id: String,
    pub active_backend: AudioDriverBackend,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub period_100ns: Option<u64>,
    pub sample_format: SampleFormat,
    pub degraded_to_shared: bool,
    pub fallback_reason: Option<FallbackReason>,
    pub exclusive_retry_attempts: u8,
    pub resampler_required: bool,
    pub clock_family_changed: bool,
    pub latency: LatencyBreakdown,
    pub rtl_calibration_required: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationConfidence {
    High,
    Medium,
    UnstableRejected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RtlCalibrationReport {
    pub sample_rate_hz: u32,
    pub driver_reported_rtl_frames: u32,
    pub measured_rtl_frames: u32,
    pub calibration_offset_frames: i64,
    pub measured_rtl_ms: f64,
    pub calibration_offset_ms: f64,
    pub jitter_spread_frames: u32,
    pub sample_count: usize,
    pub confidence: CalibrationConfidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectReason {
    UsbUnplugged,
    DriverResetRequested,
    EndpointInvalidated,
    ClockSyncLost,
}

impl DisconnectReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UsbUnplugged => "音频硬件已物理拔出",
            Self::DriverResetRequested => "音频驱动请求会话重置",
            Self::EndpointInvalidated => "系统音频端点已失效",
            Self::ClockSyncLost => "外部主时钟同步丢失",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeviceSessionState {
    Idle,
    Active(NegotiatedStreamConfig),
    Disconnected {
        last_device_id: String,
        last_config: NegotiatedStreamConfig,
        disconnect_reason: DisconnectReason,
        retry_count: u8,
    },
    ReNegotiating {
        target_device_id: String,
        attempt: u8,
        previous_config: NegotiatedStreamConfig,
    },
    DegradedActive {
        config: NegotiatedStreamConfig,
        original_device_id: String,
    },
    Faulted {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum HotPlugEvent {
    DeviceRemoved {
        device_id: String,
        reason: DisconnectReason,
    },
    DeviceArrived {
        device: AudioDeviceCapabilities,
    },
    SampleRateClockChanged {
        device_id: String,
        new_rate_hz: u32,
    },
    ExclusiveLockLost {
        device_id: String,
        conflict: ExclusiveConflictState,
    },
    ManualReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateTransitionRecord {
    pub sequence_no: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioIoNegoError {
    InvalidDeviceCapability {
        detail: String,
    },
    InvalidRequest {
        detail: String,
    },
    UnsupportedBackend {
        backend: AudioDriverBackend,
        device_id: String,
    },
    SampleRateNegotiationFailed {
        detail: String,
    },
    SampleFormatMismatch {
        detail: String,
    },
    BufferNegotiationFailed {
        detail: String,
    },
    ExclusiveModeUnavailable {
        reason: FallbackReason,
    },
    CalibrationRejected {
        detail: String,
    },
    DeviceNotRegistered {
        device_id: String,
    },
}

impl fmt::Display for AudioIoNegoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceCapability { detail } => {
                write!(f, "音频设备能力参数非法：{}", detail)
            }
            Self::InvalidRequest { detail } => write!(f, "音频协商请求非法：{}", detail),
            Self::UnsupportedBackend { backend, device_id } => {
                write!(
                    f,
                    "设备「{}」不支持所请求的驱动后端「{}」",
                    device_id,
                    backend.label_zh()
                )
            }
            Self::SampleRateNegotiationFailed { detail } => {
                write!(f, "采样率协商失败：{}", detail)
            }
            Self::SampleFormatMismatch { detail } => write!(f, "采样格式匹配失败：{}", detail),
            Self::BufferNegotiationFailed { detail } => write!(f, "缓冲帧数协商失败：{}", detail),
            Self::ExclusiveModeUnavailable { reason } => {
                write!(f, "独占模式不可用：{}", reason.message_zh())
            }
            Self::CalibrationRejected { detail } => write!(f, "往返延迟校准被拒绝：{}", detail),
            Self::DeviceNotRegistered { device_id } => {
                write!(f, "未在注册表中找到音频设备「{}」", device_id)
            }
        }
    }
}

impl std::error::Error for AudioIoNegoError {}

pub fn negotiate_sample_rate(
    supported_rates: &BTreeSet<u32>,
    requested_hz: u32,
    policy: SampleRateFallbackPolicy,
) -> Result<(u32, bool, bool), AudioIoNegoError> {
    if !is_valid_sample_rate(requested_hz) {
        return Err(AudioIoNegoError::InvalidRequest {
            detail: format!("请求的采样率超出合法范围：{} 赫兹", requested_hz),
        });
    }
    if supported_rates.is_empty() {
        return Err(AudioIoNegoError::SampleRateNegotiationFailed {
            detail: "设备未声明任何可用采样率".to_string(),
        });
    }
    if supported_rates.contains(&requested_hz) {
        return Ok((requested_hz, false, false));
    }
    if policy == SampleRateFallbackPolicy::StrictExact {
        return Err(AudioIoNegoError::SampleRateNegotiationFailed {
            detail: format!("设备不支持精确采样率 {} 赫兹", requested_hz),
        });
    }

    let req_family = ClockFamily::classify(requested_hz);
    let mut same_family_divisors = Vec::new();
    let mut same_family_all = Vec::new();
    for &rate in supported_rates {
        if ClockFamily::classify(rate) == req_family && req_family != ClockFamily::Other {
            same_family_all.push(rate);
            if requested_hz % rate == 0 || rate % requested_hz == 0 {
                same_family_divisors.push(rate);
            }
        }
    }

    match policy {
        SampleRateFallbackPolicy::StrictClockFamilyOnly => {
            if let Some(best) = pick_best_integer_fallback(&same_family_divisors, requested_hz) {
                return Ok((best, true, false));
            }
            if let Some(best) = pick_nearest_rate(&same_family_all, requested_hz) {
                return Ok((best, true, false));
            }
            Err(AudioIoNegoError::SampleRateNegotiationFailed {
                detail: format!("设备在同时钟家族下无可用采样率以回退 {} 赫兹", requested_hz),
            })
        }
        SampleRateFallbackPolicy::PreferSameClockFamilyThenNearest => {
            if let Some(best) = pick_best_integer_fallback(&same_family_divisors, requested_hz) {
                return Ok((best, true, false));
            }
            if let Some(best) = pick_nearest_rate(&same_family_all, requested_hz) {
                return Ok((best, true, false));
            }
            let all: Vec<u32> = supported_rates.iter().copied().collect();
            match pick_nearest_rate(&all, requested_hz) {
                Some(best) => {
                    let family_changed = ClockFamily::classify(best) != req_family;
                    Ok((best, true, family_changed))
                }
                None => Err(AudioIoNegoError::SampleRateNegotiationFailed {
                    detail: "未能找到可用的回退采样率".to_string(),
                }),
            }
        }
        SampleRateFallbackPolicy::NearestHigherOrEqual => {
            for &rate in supported_rates {
                if rate >= requested_hz {
                    let family_changed = ClockFamily::classify(rate) != req_family;
                    return Ok((rate, true, family_changed));
                }
            }
            let all: Vec<u32> = supported_rates.iter().copied().collect();
            match all.last().copied() {
                Some(best) => {
                    let family_changed = ClockFamily::classify(best) != req_family;
                    Ok((best, true, family_changed))
                }
                None => Err(AudioIoNegoError::SampleRateNegotiationFailed {
                    detail: "未能找到可用的回退采样率".to_string(),
                }),
            }
        }
        SampleRateFallbackPolicy::StrictExact => {
            Err(AudioIoNegoError::SampleRateNegotiationFailed {
                detail: format!("设备不支持精确采样率 {} 赫兹", requested_hz),
            })
        }
    }
}

pub fn match_sample_format(
    supported_formats: &BTreeSet<SampleFormat>,
    mode: FormatPreferenceMode,
    custom_order: &[SampleFormat],
) -> Result<SampleFormat, AudioIoNegoError> {
    if supported_formats.is_empty() {
        return Err(AudioIoNegoError::SampleFormatMismatch {
            detail: "设备未提供任何可用的采样格式".to_string(),
        });
    }
    if !custom_order.is_empty() {
        for &fmt_candidate in custom_order {
            if supported_formats.contains(&fmt_candidate) {
                return Ok(fmt_candidate);
            }
        }
        return Err(AudioIoNegoError::SampleFormatMismatch {
            detail: "设备支持的采样格式与自定义优先列表无交集".to_string(),
        });
    }
    for fmt_candidate in mode.priority_order() {
        if supported_formats.contains(&fmt_candidate) {
            return Ok(fmt_candidate);
        }
    }
    Err(AudioIoNegoError::SampleFormatMismatch {
        detail: "未能匹配任何受支持的音频采样格式".to_string(),
    })
}

pub fn compute_theoretical_latency(
    buffer_frames: u32,
    sample_rate_hz: u32,
    hardware: &HardwareLatencySpec,
    resampler_latency_frames: u32,
    double_buffered_output: bool,
) -> LatencyBreakdown {
    let output_buffer_frames = if double_buffered_output {
        buffer_frames.saturating_mul(2)
    } else {
        buffer_frames
    };
    let reported_rtl_frames = buffer_frames
        .saturating_add(output_buffer_frames)
        .saturating_add(hardware.driver_input_latency_frames)
        .saturating_add(hardware.driver_output_latency_frames)
        .saturating_add(hardware.safety_offset_in_frames)
        .saturating_add(hardware.safety_offset_out_frames)
        .saturating_add(hardware.converter_adc_dac_frames)
        .saturating_add(resampler_latency_frames);
    let reported_rtl_ms = frames_to_ms(reported_rtl_frames as f64, sample_rate_hz);
    LatencyBreakdown {
        input_buffer_frames: buffer_frames,
        output_buffer_frames,
        driver_input_latency_frames: hardware.driver_input_latency_frames,
        driver_output_latency_frames: hardware.driver_output_latency_frames,
        safety_offset_in_frames: hardware.safety_offset_in_frames,
        safety_offset_out_frames: hardware.safety_offset_out_frames,
        converter_adc_dac_frames: hardware.converter_adc_dac_frames,
        resampler_latency_frames,
        reported_rtl_frames,
        reported_rtl_ms,
    }
}

pub fn calibrate_rtl_loopback(
    config: &NegotiatedStreamConfig,
    measured_loopback_frames: &[u32],
    max_jitter_frames: u32,
) -> Result<RtlCalibrationReport, AudioIoNegoError> {
    if measured_loopback_frames.is_empty() {
        return Err(AudioIoNegoError::CalibrationRejected {
            detail: "回路实测采样列表不能为空".to_string(),
        });
    }
    if measured_loopback_frames.len() < 3 {
        return Err(AudioIoNegoError::CalibrationRejected {
            detail: format!(
                "回路实测次数不足，至少需要 3 次测量，当前仅 {} 次",
                measured_loopback_frames.len()
            ),
        });
    }
    for &m in measured_loopback_frames {
        if m == 0 || m > MAX_REASONABLE_RTL_FRAMES {
            return Err(AudioIoNegoError::CalibrationRejected {
                detail: format!("回路实测延迟帧数超出合理物理边界：{} 帧", m),
            });
        }
    }
    let mut sorted = measured_loopback_frames.to_vec();
    sorted.sort_unstable();
    let min_v = sorted[0];
    let max_v = sorted[sorted.len() - 1];
    let jitter_spread_frames = max_v.saturating_sub(min_v);
    let mid = sorted.len() / 2;
    let measured_rtl_frames = if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        ((sorted[mid - 1] as u64 + sorted[mid] as u64) / 2) as u32
    };

    let driver_reported = config.latency.reported_rtl_frames;
    let calibration_offset_frames = (measured_rtl_frames as i64) - (driver_reported as i64);
    let max_allowed_offset = (config.buffer_frames as i64).saturating_mul(8).max(2048);
    if calibration_offset_frames.abs() > max_allowed_offset {
        return Err(AudioIoNegoError::CalibrationRejected {
            detail: format!(
                "实测往返延迟偏移（{} 帧）超出安全校准阈值（正负 {} 帧）",
                calibration_offset_frames, max_allowed_offset
            ),
        });
    }

    let confidence = if jitter_spread_frames > max_jitter_frames {
        CalibrationConfidence::UnstableRejected
    } else if jitter_spread_frames <= (max_jitter_frames / 4).max(1) {
        CalibrationConfidence::High
    } else {
        CalibrationConfidence::Medium
    };

    if confidence == CalibrationConfidence::UnstableRejected {
        return Err(AudioIoNegoError::CalibrationRejected {
            detail: format!(
                "回路实测抖动极差为 {} 帧，超出允许上限 {} 帧",
                jitter_spread_frames, max_jitter_frames
            ),
        });
    }

    Ok(RtlCalibrationReport {
        sample_rate_hz: config.sample_rate_hz,
        driver_reported_rtl_frames: driver_reported,
        measured_rtl_frames,
        calibration_offset_frames,
        measured_rtl_ms: frames_to_ms(measured_rtl_frames as f64, config.sample_rate_hz),
        calibration_offset_ms: frames_to_ms(
            calibration_offset_frames as f64,
            config.sample_rate_hz,
        ),
        jitter_spread_frames,
        sample_count: sorted.len(),
        confidence,
    })
}

pub fn negotiate_audio_stream(
    device: &AudioDeviceCapabilities,
    request: &StreamNegotiationRequest,
) -> Result<NegotiatedStreamConfig, AudioIoNegoError> {
    device.validate()?;
    if request.requested_buffer_frames == 0 {
        return Err(AudioIoNegoError::InvalidRequest {
            detail: "请求的缓冲帧数必须大于零".to_string(),
        });
    }
    if !is_valid_sample_rate(request.requested_sample_rate_hz) {
        return Err(AudioIoNegoError::InvalidRequest {
            detail: format!(
                "请求的采样率超出合法范围：{} 赫兹",
                request.requested_sample_rate_hz
            ),
        });
    }
    if !device
        .supported_backends
        .contains(&request.preferred_backend)
    {
        return Err(AudioIoNegoError::UnsupportedBackend {
            backend: request.preferred_backend,
            device_id: device.device_id.clone(),
        });
    }

    let mut warnings = Vec::new();
    let mut exclusive_retry_attempts: u8 = 0;

    if request.preferred_backend == AudioDriverBackend::WasapiExclusive
        && request.exclusive_conflict != ExclusiveConflictState::Available
    {
        let fallback_reason = conflict_to_fallback_reason(request.exclusive_conflict);
        match request.exclusive_fallback {
            ExclusiveFallbackPolicy::FailOnConflict => {
                return Err(AudioIoNegoError::ExclusiveModeUnavailable {
                    reason: fallback_reason,
                });
            }
            ExclusiveFallbackPolicy::FallbackToWasapiSharedEvent => {
                return negotiate_shared_fallback(device, request, fallback_reason, 0, warnings);
            }
            ExclusiveFallbackPolicy::RetryExclusiveThenFallback { max_retries } => {
                exclusive_retry_attempts = max_retries;
                warnings.push(format!(
                    "独占模式重试 {} 次仍失败，准备回退至共享事件驱动模式",
                    max_retries
                ));
                return negotiate_shared_fallback(
                    device,
                    request,
                    fallback_reason,
                    exclusive_retry_attempts,
                    warnings,
                );
            }
        }
    }

    match request.preferred_backend {
        AudioDriverBackend::Asio => {
            let asio_spec = match &device.asio_spec {
                Some(spec) => spec,
                None => {
                    return Err(AudioIoNegoError::InvalidDeviceCapability {
                        detail: "缺少 ASIO 缓冲粒度规范".to_string(),
                    });
                }
            };
            let (rate_hz, resampler_required, clock_family_changed) = negotiate_sample_rate(
                &device.supported_sample_rates_hz,
                request.requested_sample_rate_hz,
                request.sample_rate_fallback,
            )?;
            if resampler_required {
                warnings.push(format!(
                    "采样率由 {} 赫兹回退至 {} 赫兹，已启用重采样链路",
                    request.requested_sample_rate_hz, rate_hz
                ));
            }
            let fmt_selected = match_sample_format(
                &device.supported_formats,
                request.format_preference,
                &request.custom_format_order,
            )?;
            let buffer_frames = asio_spec
                .negotiate_frames(request.requested_buffer_frames, request.buffer_alignment)?;
            let extra_resampler = if resampler_required {
                request.resampler_latency_frames
            } else {
                0
            };
            let latency = compute_theoretical_latency(
                buffer_frames,
                rate_hz,
                &device.hardware_latency,
                extra_resampler,
                false,
            );
            Ok(NegotiatedStreamConfig {
                device_id: device.device_id.clone(),
                active_backend: AudioDriverBackend::Asio,
                sample_rate_hz: rate_hz,
                buffer_frames,
                period_100ns: None,
                sample_format: fmt_selected,
                degraded_to_shared: false,
                fallback_reason: None,
                exclusive_retry_attempts,
                resampler_required,
                clock_family_changed,
                latency,
                rtl_calibration_required: true,
                warnings,
            })
        }
        AudioDriverBackend::WasapiExclusive => {
            let wasapi_spec = match &device.wasapi_spec {
                Some(spec) => spec,
                None => {
                    return Err(AudioIoNegoError::InvalidDeviceCapability {
                        detail: "缺少 WASAPI 周期规范".to_string(),
                    });
                }
            };
            let (rate_hz, resampler_required, clock_family_changed) = negotiate_sample_rate(
                &device.supported_sample_rates_hz,
                request.requested_sample_rate_hz,
                request.sample_rate_fallback,
            )?;
            if resampler_required {
                warnings.push(format!(
                    "WASAPI 独占模式采样率由 {} 赫兹回退至 {} 赫兹",
                    request.requested_sample_rate_hz, rate_hz
                ));
            }
            let fmt_selected = match_sample_format(
                &device.supported_formats,
                request.format_preference,
                &request.custom_format_order,
            )?;
            let (buffer_frames, period_100ns) = wasapi_spec.negotiate_exclusive_frames(
                request.requested_buffer_frames,
                rate_hz,
                request.buffer_alignment,
            )?;
            let extra_resampler = if resampler_required {
                request.resampler_latency_frames
            } else {
                0
            };
            let latency = compute_theoretical_latency(
                buffer_frames,
                rate_hz,
                &device.hardware_latency,
                extra_resampler,
                true,
            );
            Ok(NegotiatedStreamConfig {
                device_id: device.device_id.clone(),
                active_backend: AudioDriverBackend::WasapiExclusive,
                sample_rate_hz: rate_hz,
                buffer_frames,
                period_100ns: Some(period_100ns),
                sample_format: fmt_selected,
                degraded_to_shared: false,
                fallback_reason: None,
                exclusive_retry_attempts,
                resampler_required,
                clock_family_changed,
                latency,
                rtl_calibration_required: true,
                warnings,
            })
        }
        AudioDriverBackend::WasapiSharedEvent => {
            let wasapi_spec = match &device.wasapi_spec {
                Some(spec) => spec,
                None => {
                    return Err(AudioIoNegoError::InvalidDeviceCapability {
                        detail: "缺少 WASAPI 共享模式周期规范".to_string(),
                    });
                }
            };
            let (buffer_frames, period_100ns) = wasapi_spec.shared_event_frames()?;
            let rate_hz = wasapi_spec.shared_mix_sample_rate_hz;
            let resampler_required = rate_hz != request.requested_sample_rate_hz;
            let clock_family_changed = ClockFamily::classify(rate_hz)
                != ClockFamily::classify(request.requested_sample_rate_hz);
            let extra_resampler = if resampler_required {
                request.resampler_latency_frames
            } else {
                0
            };
            let latency = compute_theoretical_latency(
                buffer_frames,
                rate_hz,
                &device.hardware_latency,
                extra_resampler,
                true,
            );
            Ok(NegotiatedStreamConfig {
                device_id: device.device_id.clone(),
                active_backend: AudioDriverBackend::WasapiSharedEvent,
                sample_rate_hz: rate_hz,
                buffer_frames,
                period_100ns: Some(period_100ns),
                sample_format: wasapi_spec.shared_mix_format,
                degraded_to_shared: false,
                fallback_reason: None,
                exclusive_retry_attempts: 0,
                resampler_required,
                clock_family_changed,
                latency,
                rtl_calibration_required: true,
                warnings,
            })
        }
    }
}

pub struct HotPlugRenegotiationMachine {
    devices: BTreeMap<String, AudioDeviceCapabilities>,
    fallback_device_order: Vec<String>,
    base_request: StreamNegotiationRequest,
    primary_device_id: Option<String>,
    state: DeviceSessionState,
    history: Vec<StateTransitionRecord>,
    next_seq: u64,
}

impl HotPlugRenegotiationMachine {
    pub fn new(base_request: StreamNegotiationRequest) -> Self {
        Self {
            devices: BTreeMap::new(),
            fallback_device_order: Vec::new(),
            base_request,
            primary_device_id: None,
            state: DeviceSessionState::Idle,
            history: Vec::new(),
            next_seq: 1,
        }
    }

    pub fn register_device(
        &mut self,
        device: AudioDeviceCapabilities,
        is_fallback_candidate: bool,
    ) -> Result<(), AudioIoNegoError> {
        device.validate()?;
        let id = device.device_id.clone();
        self.devices.insert(id.clone(), device);
        if is_fallback_candidate && !self.fallback_device_order.contains(&id) {
            self.fallback_device_order.push(id);
        }
        Ok(())
    }

    pub fn start_session(
        &mut self,
        device_id: &str,
    ) -> Result<NegotiatedStreamConfig, AudioIoNegoError> {
        let device = match self.devices.get(device_id) {
            Some(d) => d.clone(),
            None => {
                return Err(AudioIoNegoError::DeviceNotRegistered {
                    device_id: device_id.to_string(),
                });
            }
        };
        let negotiated = negotiate_audio_stream(&device, &self.base_request)?;
        self.primary_device_id = Some(device_id.to_string());
        self.state = DeviceSessionState::Active(negotiated.clone());
        self.record(format!(
            "会话已启动，绑定主设备「{}」（{}，{} 赫兹，{} 帧）",
            device_id,
            negotiated.active_backend.label_zh(),
            negotiated.sample_rate_hz,
            negotiated.buffer_frames
        ));
        Ok(negotiated)
    }

    pub fn state(&self) -> &DeviceSessionState {
        &self.state
    }

    pub fn history(&self) -> &[StateTransitionRecord] {
        &self.history
    }

    pub fn handle_event(
        &mut self,
        event: HotPlugEvent,
    ) -> Result<DeviceSessionState, AudioIoNegoError> {
        match event {
            HotPlugEvent::DeviceRemoved { device_id, reason } => {
                self.devices.remove(&device_id);
                let current_active = match &self.state {
                    DeviceSessionState::Active(cfg) if cfg.device_id == device_id => {
                        Some((cfg.clone(), device_id.clone()))
                    }
                    DeviceSessionState::DegradedActive {
                        config,
                        original_device_id,
                    } if config.device_id == device_id => {
                        Some((config.clone(), original_device_id.clone()))
                    }
                    _ => None,
                };
                if let Some((last_cfg, orig_id)) = current_active {
                    self.state = DeviceSessionState::Disconnected {
                        last_device_id: device_id.clone(),
                        last_config: last_cfg.clone(),
                        disconnect_reason: reason,
                        retry_count: 0,
                    };
                    self.record(format!(
                        "设备「{}」已断开：{}",
                        device_id,
                        reason.label_zh()
                    ));
                    if let Some(backup_id) = self.find_available_fallback(&device_id) {
                        self.state = DeviceSessionState::ReNegotiating {
                            target_device_id: backup_id.clone(),
                            attempt: 1,
                            previous_config: last_cfg,
                        };
                        self.record(format!("正在重协商切换至备用设备「{}」", backup_id));
                        if let Some(backup_dev) = self.devices.get(&backup_id).cloned() {
                            match negotiate_audio_stream(&backup_dev, &self.base_request) {
                                Ok(new_cfg) => {
                                    self.state = DeviceSessionState::DegradedActive {
                                        config: new_cfg,
                                        original_device_id: orig_id,
                                    };
                                    self.record(format!(
                                        "已切换至备用设备「{}」并进入降级运行态",
                                        backup_id
                                    ));
                                }
                                Err(err) => {
                                    self.state = DeviceSessionState::Faulted {
                                        reason: format!("备用设备重协商失败：{}", err),
                                    };
                                    self.record(format!("备用设备「{}」重协商失败", backup_id));
                                }
                            }
                        }
                    }
                }
                Ok(self.state.clone())
            }
            HotPlugEvent::DeviceArrived { device } => {
                device.validate()?;
                let arrived_id = device.device_id.clone();
                self.devices.insert(arrived_id.clone(), device.clone());
                let should_restore = match &self.state {
                    DeviceSessionState::Disconnected { last_device_id, .. } => {
                        *last_device_id == arrived_id
                    }
                    DeviceSessionState::DegradedActive {
                        original_device_id, ..
                    } => *original_device_id == arrived_id,
                    _ => false,
                };
                if should_restore {
                    let prev = match &self.state {
                        DeviceSessionState::Disconnected { last_config, .. } => last_config.clone(),
                        DeviceSessionState::DegradedActive { config, .. } => config.clone(),
                        _ => {
                            return Ok(self.state.clone());
                        }
                    };
                    self.state = DeviceSessionState::ReNegotiating {
                        target_device_id: arrived_id.clone(),
                        attempt: 1,
                        previous_config: prev,
                    };
                    match negotiate_audio_stream(&device, &self.base_request) {
                        Ok(restored_cfg) => {
                            self.state = DeviceSessionState::Active(restored_cfg);
                            self.record(format!("原主设备「{}」已回插并恢复活跃状态", arrived_id));
                        }
                        Err(err) => {
                            self.state = DeviceSessionState::Faulted {
                                reason: format!("原主设备回插重协商失败：{}", err),
                            };
                            self.record(format!("原主设备「{}」回插重协商失败", arrived_id));
                        }
                    }
                }
                Ok(self.state.clone())
            }
            HotPlugEvent::SampleRateClockChanged {
                device_id,
                new_rate_hz,
            } => {
                let device = match self.devices.get(&device_id).cloned() {
                    Some(d) => d,
                    None => {
                        return Err(AudioIoNegoError::DeviceNotRegistered { device_id });
                    }
                };
                let mut updated_req = self.base_request.clone();
                updated_req.requested_sample_rate_hz = new_rate_hz;
                let mut renegotiated = negotiate_audio_stream(&device, &updated_req)?;
                renegotiated.rtl_calibration_required = true;
                renegotiated.warnings.push(format!(
                    "外部主时钟变更为 {} 赫兹，已重协商并标记需要重新校准往返延迟",
                    new_rate_hz
                ));
                self.base_request.requested_sample_rate_hz = renegotiated.sample_rate_hz;
                self.state = DeviceSessionState::Active(renegotiated);
                self.record(format!(
                    "设备「{}」时钟变更至 {} 赫兹，重协商完成",
                    device_id, new_rate_hz
                ));
                Ok(self.state.clone())
            }
            HotPlugEvent::ExclusiveLockLost {
                device_id,
                conflict,
            } => {
                let device = match self.devices.get(&device_id).cloned() {
                    Some(d) => d,
                    None => {
                        return Err(AudioIoNegoError::DeviceNotRegistered { device_id });
                    }
                };
                let mut fallback_req = self.base_request.clone();
                fallback_req.exclusive_conflict = conflict;
                match negotiate_audio_stream(&device, &fallback_req) {
                    Ok(mut cfg) => {
                        cfg.fallback_reason = Some(FallbackReason::ExclusiveLockLostDuringStream);
                        cfg.degraded_to_shared = true;
                        cfg.warnings.push(
                            FallbackReason::ExclusiveLockLostDuringStream
                                .message_zh()
                                .to_string(),
                        );
                        self.state = DeviceSessionState::DegradedActive {
                            config: cfg,
                            original_device_id: device_id.clone(),
                        };
                        self.record(format!(
                            "设备「{}」运行期失去独占锁，已降级为共享事件驱动模式",
                            device_id
                        ));
                    }
                    Err(err) => {
                        self.state = DeviceSessionState::Faulted {
                            reason: format!("独占锁丢失且无法降级：{}", err),
                        };
                        self.record(format!("设备「{}」独占锁丢失导致会话故障", device_id));
                    }
                }
                Ok(self.state.clone())
            }
            HotPlugEvent::ManualReset => {
                self.state = DeviceSessionState::Idle;
                self.record("已执行手动重置，状态机回到空闲态".to_string());
                Ok(self.state.clone())
            }
        }
    }

    fn find_available_fallback(&self, excluded_id: &str) -> Option<String> {
        for candidate in &self.fallback_device_order {
            if candidate != excluded_id && self.devices.contains_key(candidate) {
                return Some(candidate.clone());
            }
        }
        None
    }

    fn record(&mut self, summary_zh: String) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.history.push(StateTransitionRecord {
            sequence_no: seq,
            summary_zh,
        });
    }
}

fn negotiate_shared_fallback(
    device: &AudioDeviceCapabilities,
    request: &StreamNegotiationRequest,
    reason: FallbackReason,
    retry_attempts: u8,
    mut warnings: Vec<String>,
) -> Result<NegotiatedStreamConfig, AudioIoNegoError> {
    if !device
        .supported_backends
        .contains(&AudioDriverBackend::WasapiSharedEvent)
    {
        return Err(AudioIoNegoError::ExclusiveModeUnavailable { reason });
    }
    let wasapi_spec = match &device.wasapi_spec {
        Some(spec) => spec,
        None => {
            return Err(AudioIoNegoError::InvalidDeviceCapability {
                detail: "缺少 WASAPI 共享模式周期规范".to_string(),
            });
        }
    };
    let (buffer_frames, period_100ns) = wasapi_spec.shared_event_frames()?;
    let rate_hz = wasapi_spec.shared_mix_sample_rate_hz;
    let resampler_required = rate_hz != request.requested_sample_rate_hz;
    let clock_family_changed =
        ClockFamily::classify(rate_hz) != ClockFamily::classify(request.requested_sample_rate_hz);
    let extra_resampler = if resampler_required {
        request.resampler_latency_frames
    } else {
        0
    };
    let latency = compute_theoretical_latency(
        buffer_frames,
        rate_hz,
        &device.hardware_latency,
        extra_resampler,
        true,
    );
    warnings.push(reason.message_zh().to_string());
    Ok(NegotiatedStreamConfig {
        device_id: device.device_id.clone(),
        active_backend: AudioDriverBackend::WasapiSharedEvent,
        sample_rate_hz: rate_hz,
        buffer_frames,
        period_100ns: Some(period_100ns),
        sample_format: wasapi_spec.shared_mix_format,
        degraded_to_shared: true,
        fallback_reason: Some(reason),
        exclusive_retry_attempts: retry_attempts,
        resampler_required,
        clock_family_changed,
        latency,
        rtl_calibration_required: true,
        warnings,
    })
}

fn conflict_to_fallback_reason(conflict: ExclusiveConflictState) -> FallbackReason {
    match conflict {
        ExclusiveConflictState::InUseByOtherApp => FallbackReason::ExclusiveDeviceInUse,
        ExclusiveConflictState::ExclusiveModeDisabledByPolicy => {
            FallbackReason::ExclusiveDisabledBySystemPolicy
        }
        ExclusiveConflictState::FormatUnsupportedInExclusive => {
            FallbackReason::ExclusiveFormatUnsupported
        }
        ExclusiveConflictState::Available => FallbackReason::ExclusiveDeviceInUse,
    }
}

fn select_aligned_candidate(
    candidates: &[u32],
    requested: u32,
    policy: BufferAlignmentPolicy,
) -> Result<u32, AudioIoNegoError> {
    if candidates.is_empty() {
        return Err(AudioIoNegoError::BufferNegotiationFailed {
            detail: "候选缓冲列表为空".to_string(),
        });
    }
    match policy {
        BufferAlignmentPolicy::RoundUpSafe => {
            for &c in candidates {
                if c >= requested {
                    return Ok(c);
                }
            }
            Ok(candidates[candidates.len() - 1])
        }
        BufferAlignmentPolicy::RoundDownLowLatency => {
            let mut best = candidates[0];
            for &c in candidates {
                if c <= requested {
                    best = c;
                } else {
                    break;
                }
            }
            Ok(best)
        }
        BufferAlignmentPolicy::Nearest | BufferAlignmentPolicy::PreferDriverDefault => {
            let mut best = candidates[0];
            let mut best_diff = best.abs_diff(requested);
            for &c in candidates.iter().skip(1) {
                let diff = c.abs_diff(requested);
                if diff < best_diff {
                    best = c;
                    best_diff = diff;
                }
            }
            Ok(best)
        }
    }
}

fn pick_best_integer_fallback(candidates: &[u32], requested: u32) -> Option<u32> {
    if candidates.is_empty() {
        return None;
    }
    let mut best_down: Option<u32> = None;
    let mut best_up: Option<u32> = None;
    for &c in candidates {
        if c < requested {
            best_down = Some(match best_down {
                Some(prev) if prev > c => prev,
                _ => c,
            });
        } else if c > requested {
            best_up = Some(match best_up {
                Some(prev) if prev < c => prev,
                _ => c,
            });
        }
    }
    match (best_down, best_up) {
        (Some(d), _) => Some(d),
        (None, Some(u)) => Some(u),
        (None, None) => None,
    }
}

fn pick_nearest_rate(candidates: &[u32], requested: u32) -> Option<u32> {
    let mut iter = candidates.iter().copied();
    let mut best = iter.next()?;
    let mut best_diff = best.abs_diff(requested);
    for c in iter {
        let diff = c.abs_diff(requested);
        if diff < best_diff || (diff == best_diff && c > best) {
            best = c;
            best_diff = diff;
        }
    }
    Some(best)
}

fn align_up(value: u32, alignment: u32) -> u32 {
    if alignment <= 1 {
        return value;
    }
    let rem = value % alignment;
    if rem == 0 {
        value
    } else {
        value.saturating_add(alignment - rem)
    }
}

fn align_down(value: u32, alignment: u32) -> u32 {
    if alignment <= 1 {
        return value;
    }
    value - (value % alignment)
}

fn is_valid_sample_rate(sample_rate_hz: u32) -> bool {
    (MIN_VALID_SAMPLE_RATE_HZ..=MAX_VALID_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
}

fn frames_to_ms(frames: f64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (frames * 1_000.0) / (sample_rate_hz as f64)
}

#[cfg(test)]
mod tests;
