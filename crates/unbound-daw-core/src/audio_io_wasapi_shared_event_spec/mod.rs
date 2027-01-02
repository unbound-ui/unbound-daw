use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const HNS_PER_SECOND: u128 = 10_000_000;
const MICROS_PER_SECOND: u128 = 1_000_000;
const HNS_PER_MILLI: u64 = 10_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 32;
const MIN_TIMEOUT_MULTIPLIER: u32 = 2;
const MAX_TIMEOUT_MULTIPLIER: u32 = 16;
const STANDARD_SAMPLE_RATES: [u32; 9] = [
    8_000, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 192_000,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamDirection {
    Render,
    Capture,
    LoopbackCapture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SharedSampleFormat {
    Float32,
    Int24In32,
    Int16,
}

impl SharedSampleFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::Float32 | Self::Int24In32 => 4,
            Self::Int16 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiApiTier {
    AudioClient1,
    AudioClient3LowLatency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeriodAlignmentPolicy {
    ExactOrReject,
    SnapNearestFundamental,
    FloorLowLatency,
    CeilSafeStability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResampleStrategy {
    NativeMatchOnly,
    WasapiAutoConvertPcm,
    HostSoftwareResampler,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentWarningCode {
    AudioClient1FallbackToDefaultPeriod,
    PeriodClampedOrSnapped,
    WasapiAutoConvertEnabled,
    FractionalResampleJitter,
    RawModeUnavailableFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignmentWarning {
    pub code: AlignmentWarningCode,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResampleRatio {
    pub numerator: u32,
    pub denominator: u32,
}

impl ResampleRatio {
    pub fn from_rates(
        mix_sample_rate_hz: u32,
        engine_sample_rate_hz: u32,
    ) -> Result<Self, WasapiSharedSpecError> {
        if mix_sample_rate_hz == 0 || engine_sample_rate_hz == 0 {
            return Err(WasapiSharedSpecError::InvalidSampleRate {
                sample_rate_hz: if mix_sample_rate_hz == 0 {
                    mix_sample_rate_hz
                } else {
                    engine_sample_rate_hz
                },
            });
        }
        let divisor = gcd_u32(mix_sample_rate_hz, engine_sample_rate_hz);
        Ok(Self {
            numerator: mix_sample_rate_hz / divisor,
            denominator: engine_sample_rate_hz / divisor,
        })
    }

    pub fn is_unity(self) -> bool {
        self.numerator == 1 && self.denominator == 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiSharedSpecError {
    EmptyDeviceId,
    DuplicateDeviceId {
        device_id: String,
    },
    DeviceNotFound {
        device_id: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    ChannelCountMismatch {
        engine_channels: u16,
        mix_channels: u16,
    },
    EventCallbackUnsupported {
        device_id: String,
    },
    InvalidPeriodBounds {
        min_frames: u32,
        default_frames: u32,
        max_frames: u32,
    },
    InvalidFundamentalPeriod {
        fundamental_frames: u32,
    },
    PeriodNotAlignedToFundamental {
        field_name_zh: String,
        frames: u32,
        fundamental_frames: u32,
    },
    DeviceBufferTooSmall {
        buffer_frames: u32,
        required_min_frames: u32,
    },
    InvalidRequestedPeriod {
        requested_frames: u32,
    },
    ExactPeriodRejected {
        mapped_frames: u32,
        expected_frames: u32,
    },
    SampleRateMismatchDisallowed {
        engine_rate_hz: u32,
        mix_rate_hz: u32,
    },
    InvalidTimeoutMultiplier {
        multiplier: u32,
    },
    LatencyBudgetExceeded {
        estimated_us: u64,
        budget_us: u64,
    },
    ArithmeticOverflow {
        context_zh: String,
    },
    EmptyObservations,
}

impl WasapiSharedSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyDeviceId => String::from("设备标识不能为空"),
            Self::DuplicateDeviceId { device_id } => {
                format!("设备标识重复登记：{device_id}")
            }
            Self::DeviceNotFound { device_id } => {
                format!("未找到已登记的音频设备：{device_id}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("无效采样率：{sample_rate_hz} Hz，采样率必须大于 0")
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                format!("不支持的标准采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidChannelCount { channels } => {
                format!("无效声道数：{channels}，允许范围为 {MIN_CHANNELS} 至 {MAX_CHANNELS}")
            }
            Self::ChannelCountMismatch {
                engine_channels,
                mix_channels,
            } => {
                format!(
                    "宿主引擎声道数（{engine_channels}）与共享混音格式声道数（{mix_channels}）不一致"
                )
            }
            Self::EventCallbackUnsupported { device_id } => {
                format!("设备 {device_id} 不支持 WASAPI 共享模式事件驱动回调")
            }
            Self::InvalidPeriodBounds {
                min_frames,
                default_frames,
                max_frames,
            } => {
                format!(
                    "设备缓冲周期边界非法：最小 {min_frames} 帧、默认 {default_frames} 帧、最大 {max_frames} 帧"
                )
            }
            Self::InvalidFundamentalPeriod { fundamental_frames } => {
                format!("基本周期步进帧数非法：{fundamental_frames}，必须大于 0")
            }
            Self::PeriodNotAlignedToFundamental {
                field_name_zh,
                frames,
                fundamental_frames,
            } => {
                format!(
                    "{field_name_zh}（{frames} 帧）未对齐到基本周期步进（{fundamental_frames} 帧）"
                )
            }
            Self::DeviceBufferTooSmall {
                buffer_frames,
                required_min_frames,
            } => {
                format!(
                    "设备底层缓冲总帧数（{buffer_frames}）小于最小要求（{required_min_frames} 帧）"
                )
            }
            Self::InvalidRequestedPeriod { requested_frames } => {
                format!("请求缓冲周期帧数非法：{requested_frames}，必须大于 0")
            }
            Self::ExactPeriodRejected {
                mapped_frames,
                expected_frames,
            } => {
                format!(
                    "严格对齐策略拒绝当前周期：映射后为 {mapped_frames} 帧，但设备要求对齐到 {expected_frames} 帧"
                )
            }
            Self::SampleRateMismatchDisallowed {
                engine_rate_hz,
                mix_rate_hz,
            } => {
                format!(
                    "当前策略禁止重采样：宿主采样率（{engine_rate_hz} Hz）与系统共享混音采样率（{mix_rate_hz} Hz）不一致"
                )
            }
            Self::InvalidTimeoutMultiplier { multiplier } => {
                format!(
                    "事件等待超时倍率非法：{multiplier}，允许范围为 {MIN_TIMEOUT_MULTIPLIER} 至 {MAX_TIMEOUT_MULTIPLIER}"
                )
            }
            Self::LatencyBudgetExceeded {
                estimated_us,
                budget_us,
            } => {
                format!("预估总延迟（{estimated_us} 微秒）超出设定延迟预算上限（{budget_us} 微秒）")
            }
            Self::ArithmeticOverflow { context_zh } => {
                format!("周期与采样对齐计算发生整数溢出：{context_zh}")
            }
            Self::EmptyObservations => String::from("事件回调审计采样记录不能为空"),
        }
    }
}

impl fmt::Display for WasapiSharedSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for WasapiSharedSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedEnginePeriodCapabilities {
    pub device_id: String,
    pub direction: StreamDirection,
    pub api_tier: WasapiApiTier,
    pub mix_sample_rate_hz: u32,
    pub mix_channels: u16,
    pub mix_format: SharedSampleFormat,
    pub default_period_frames: u32,
    pub fundamental_period_frames: u32,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub device_buffer_frames: u32,
    pub supports_event_callback: bool,
    pub supports_raw_mode: bool,
}

impl SharedEnginePeriodCapabilities {
    pub fn validate(&self) -> Result<(), WasapiSharedSpecError> {
        if self.device_id.trim().is_empty() {
            return Err(WasapiSharedSpecError::EmptyDeviceId);
        }
        validate_standard_sample_rate(self.mix_sample_rate_hz)?;
        validate_channel_count(self.mix_channels)?;
        if !self.supports_event_callback {
            return Err(WasapiSharedSpecError::EventCallbackUnsupported {
                device_id: self.device_id.clone(),
            });
        }
        if self.fundamental_period_frames == 0 {
            return Err(WasapiSharedSpecError::InvalidFundamentalPeriod {
                fundamental_frames: self.fundamental_period_frames,
            });
        }
        if self.min_period_frames == 0
            || self.min_period_frames > self.default_period_frames
            || self.default_period_frames > self.max_period_frames
        {
            return Err(WasapiSharedSpecError::InvalidPeriodBounds {
                min_frames: self.min_period_frames,
                default_frames: self.default_period_frames,
                max_frames: self.max_period_frames,
            });
        }
        check_fundamental_alignment(
            "最小周期",
            self.min_period_frames,
            self.fundamental_period_frames,
        )?;
        check_fundamental_alignment(
            "默认周期",
            self.default_period_frames,
            self.fundamental_period_frames,
        )?;
        check_fundamental_alignment(
            "最大周期",
            self.max_period_frames,
            self.fundamental_period_frames,
        )?;
        if self.device_buffer_frames < self.default_period_frames {
            return Err(WasapiSharedSpecError::DeviceBufferTooSmall {
                buffer_frames: self.device_buffer_frames,
                required_min_frames: self.default_period_frames,
            });
        }
        Ok(())
    }

    pub fn frame_bytes(&self) -> u32 {
        u32::from(self.mix_channels) * self.mix_format.bytes_per_sample()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedEventStreamRequest {
    pub engine_sample_rate_hz: u32,
    pub engine_channels: u16,
    pub requested_period_frames: u32,
    pub alignment_policy: PeriodAlignmentPolicy,
    pub resample_strategy: ResampleStrategy,
    pub max_roundtrip_latency_us: u64,
    pub event_timeout_multiplier: u32,
    pub prefer_raw_mode: bool,
    pub resampler_filter_half_length_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedEventAlignmentPlan {
    pub device_id: String,
    pub direction: StreamDirection,
    pub api_tier: WasapiApiTier,
    pub engine_sample_rate_hz: u32,
    pub mix_sample_rate_hz: u32,
    pub channels: u16,
    pub resample_ratio: ResampleRatio,
    pub selected_device_period_frames: u32,
    pub nominal_engine_frames_per_callback: u32,
    pub is_integer_cycle_aligned: bool,
    pub super_period_callbacks: u32,
    pub super_period_device_frames: u64,
    pub super_period_engine_frames: u64,
    pub max_phase_jitter_frames: u32,
    pub recommended_ring_buffer_frames: u32,
    pub period_bytes: u64,
    pub period_duration_hns: u64,
    pub period_duration_us: u64,
    pub resampler_group_delay_us: u64,
    pub estimated_total_latency_us: u64,
    pub event_wait_timeout_ms: u32,
    pub use_wasapi_autoconvert: bool,
    pub use_raw_mode: bool,
    pub warnings: Vec<AlignmentWarning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventCallbackObservation {
    pub sequence_index: u64,
    pub actual_interval_us: u64,
    pub callback_exec_us: u64,
    pub padding_frames: u32,
    pub device_buffer_frames: u32,
    pub timed_out: bool,
    pub glitch_detected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventStreamAuditReport {
    pub device_id: String,
    pub total_callbacks: usize,
    pub timeout_count: usize,
    pub glitch_count: usize,
    pub overrun_exec_count: usize,
    pub max_interval_jitter_us: u64,
    pub max_padding_bps: u32,
    pub severity_counts: BTreeMap<AuditSeverity, usize>,
    pub triggered_tags: BTreeSet<String>,
    pub diagnostics_zh: Vec<String>,
    pub passed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WasapiSharedDeviceRegistry {
    devices: BTreeMap<String, SharedEnginePeriodCapabilities>,
}

impl WasapiSharedDeviceRegistry {
    pub fn new() -> Self {
        Self {
            devices: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        capabilities: SharedEnginePeriodCapabilities,
    ) -> Result<(), WasapiSharedSpecError> {
        capabilities.validate()?;
        if self.devices.contains_key(&capabilities.device_id) {
            return Err(WasapiSharedSpecError::DuplicateDeviceId {
                device_id: capabilities.device_id,
            });
        }
        self.devices
            .insert(capabilities.device_id.clone(), capabilities);
        Ok(())
    }

    pub fn get(&self, device_id: &str) -> Option<&SharedEnginePeriodCapabilities> {
        self.devices.get(device_id)
    }

    pub fn remove(&mut self, device_id: &str) -> Option<SharedEnginePeriodCapabilities> {
        self.devices.remove(device_id)
    }

    pub fn device_ids_by_direction(&self, direction: StreamDirection) -> BTreeSet<String> {
        self.devices
            .iter()
            .filter(|(_, caps)| caps.direction == direction)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn negotiate_device(
        &self,
        device_id: &str,
        request: &SharedEventStreamRequest,
    ) -> Result<SharedEventAlignmentPlan, WasapiSharedSpecError> {
        let Some(caps) = self.devices.get(device_id) else {
            return Err(WasapiSharedSpecError::DeviceNotFound {
                device_id: device_id.to_owned(),
            });
        };
        negotiate_shared_event_stream(caps, request)
    }

    pub fn negotiate_all(
        &self,
        request: &SharedEventStreamRequest,
    ) -> BTreeMap<String, Result<SharedEventAlignmentPlan, WasapiSharedSpecError>> {
        self.devices
            .iter()
            .map(|(id, caps)| (id.clone(), negotiate_shared_event_stream(caps, request)))
            .collect()
    }
}

pub fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn is_standard_sample_rate(sample_rate_hz: u32) -> bool {
    STANDARD_SAMPLE_RATES.contains(&sample_rate_hz)
}

pub fn frames_to_hns(frames: u32, sample_rate_hz: u32) -> Result<u64, WasapiSharedSpecError> {
    if sample_rate_hz == 0 {
        return Err(WasapiSharedSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let sr = u128::from(sample_rate_hz);
    let numer = u128::from(frames)
        .checked_mul(HNS_PER_SECOND)
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("帧数转百纳秒分子乘法"),
        })?;
    let rounded =
        numer
            .checked_add(sr / 2)
            .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
                context_zh: String::from("帧数转百纳秒四舍五入"),
            })?
            / sr;
    u64::try_from(rounded).map_err(|_| WasapiSharedSpecError::ArithmeticOverflow {
        context_zh: String::from("百纳秒结果超出 u64 上限"),
    })
}

pub fn hns_to_frames_ceil(hns: u64, sample_rate_hz: u32) -> Result<u32, WasapiSharedSpecError> {
    if sample_rate_hz == 0 {
        return Err(WasapiSharedSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let numer = u128::from(hns)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("百纳秒转帧数向上取整乘法"),
        })?;
    let frames = numer.checked_add(HNS_PER_SECOND - 1).ok_or_else(|| {
        WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("百纳秒转帧数向上取整加法"),
        }
    })? / HNS_PER_SECOND;
    u32::try_from(frames).map_err(|_| WasapiSharedSpecError::ArithmeticOverflow {
        context_zh: String::from("向上取整帧数超出 u32 上限"),
    })
}

pub fn hns_to_frames_floor(hns: u64, sample_rate_hz: u32) -> Result<u32, WasapiSharedSpecError> {
    if sample_rate_hz == 0 {
        return Err(WasapiSharedSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let numer = u128::from(hns)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("百纳秒转帧数向下取整乘法"),
        })?;
    let frames = numer / HNS_PER_SECOND;
    u32::try_from(frames).map_err(|_| WasapiSharedSpecError::ArithmeticOverflow {
        context_zh: String::from("向下取整帧数超出 u32 上限"),
    })
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> Result<u64, WasapiSharedSpecError> {
    if sample_rate_hz == 0 {
        return Err(WasapiSharedSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let sr = u128::from(sample_rate_hz);
    let numer = u128::from(frames)
        .checked_mul(MICROS_PER_SECOND)
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("帧数转微秒分子乘法"),
        })?;
    let rounded =
        numer
            .checked_add(sr / 2)
            .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
                context_zh: String::from("帧数转微秒四舍五入"),
            })?
            / sr;
    u64::try_from(rounded).map_err(|_| WasapiSharedSpecError::ArithmeticOverflow {
        context_zh: String::from("微秒结果超出 u64 上限"),
    })
}

pub fn negotiate_shared_event_stream(
    capabilities: &SharedEnginePeriodCapabilities,
    request: &SharedEventStreamRequest,
) -> Result<SharedEventAlignmentPlan, WasapiSharedSpecError> {
    capabilities.validate()?;
    validate_standard_sample_rate(request.engine_sample_rate_hz)?;
    validate_channel_count(request.engine_channels)?;
    if request.engine_channels != capabilities.mix_channels {
        return Err(WasapiSharedSpecError::ChannelCountMismatch {
            engine_channels: request.engine_channels,
            mix_channels: capabilities.mix_channels,
        });
    }
    if request.requested_period_frames == 0 {
        return Err(WasapiSharedSpecError::InvalidRequestedPeriod {
            requested_frames: request.requested_period_frames,
        });
    }
    if request.event_timeout_multiplier < MIN_TIMEOUT_MULTIPLIER
        || request.event_timeout_multiplier > MAX_TIMEOUT_MULTIPLIER
    {
        return Err(WasapiSharedSpecError::InvalidTimeoutMultiplier {
            multiplier: request.event_timeout_multiplier,
        });
    }

    let resample_ratio = ResampleRatio::from_rates(
        capabilities.mix_sample_rate_hz,
        request.engine_sample_rate_hz,
    )?;
    let rate_differs = !resample_ratio.is_unity();

    if rate_differs && request.resample_strategy == ResampleStrategy::NativeMatchOnly {
        return Err(WasapiSharedSpecError::SampleRateMismatchDisallowed {
            engine_rate_hz: request.engine_sample_rate_hz,
            mix_rate_hz: capabilities.mix_sample_rate_hz,
        });
    }

    let mut warnings = Vec::new();
    let use_wasapi_autoconvert =
        rate_differs && request.resample_strategy == ResampleStrategy::WasapiAutoConvertPcm;
    if use_wasapi_autoconvert {
        warnings.push(AlignmentWarning {
            code: AlignmentWarningCode::WasapiAutoConvertEnabled,
            message_zh: format!(
                "已启用系统自动重采样（{} Hz 至 {} Hz），系统混音器将引入额外重采样延迟",
                request.engine_sample_rate_hz, capabilities.mix_sample_rate_hz
            ),
        });
    }

    let use_raw_mode = if request.prefer_raw_mode {
        if capabilities.supports_raw_mode {
            true
        } else {
            warnings.push(AlignmentWarning {
                code: AlignmentWarningCode::RawModeUnavailableFallback,
                message_zh: String::from("设备不支持原始音频模式，已回退为默认共享处理链"),
            });
            false
        }
    } else {
        false
    };

    let mapped_device_frames = scale_frames_rounded(
        request.requested_period_frames,
        capabilities.mix_sample_rate_hz,
        request.engine_sample_rate_hz,
    )?;

    let selected_device_period_frames = select_device_period(
        capabilities,
        mapped_device_frames,
        request.alignment_policy,
        &mut warnings,
    )?;

    let product_engine = u64::from(selected_device_period_frames)
        .checked_mul(u64::from(request.engine_sample_rate_hz))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("计算回调宿主帧数乘积"),
        })?;
    let mix_rate_u64 = u64::from(capabilities.mix_sample_rate_hz);
    let is_integer_cycle_aligned = product_engine % mix_rate_u64 == 0;
    let nominal_engine_frames_u64 = (product_engine + mix_rate_u64 / 2) / mix_rate_u64;
    let nominal_engine_frames_per_callback =
        u32::try_from(nominal_engine_frames_u64).map_err(|_| {
            WasapiSharedSpecError::ArithmeticOverflow {
                context_zh: String::from("宿主标称帧数超出 u32 上限"),
            }
        })?;

    let period_gcd = gcd_u32(selected_device_period_frames, resample_ratio.numerator);
    let super_period_callbacks = resample_ratio.numerator / period_gcd;
    let super_period_device_frames = u64::from(selected_device_period_frames)
        .checked_mul(u64::from(super_period_callbacks))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("计算超周期设备总帧数"),
        })?;
    let super_period_engine_frames = (super_period_device_frames
        .checked_mul(u64::from(resample_ratio.denominator))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("计算超周期宿主总帧数"),
        })?)
        / u64::from(resample_ratio.numerator);

    let max_phase_jitter_frames = if is_integer_cycle_aligned { 0 } else { 1 };
    if !is_integer_cycle_aligned {
        warnings.push(AlignmentWarning {
            code: AlignmentWarningCode::FractionalResampleJitter,
            message_zh: format!(
                "当前周期与重采样倍率非整数对齐，需每 {super_period_callbacks} 次事件回调完成一次相位归零，单次存在最多 1 帧抖动"
            ),
        });
    }

    let filter_margin_frames =
        if rate_differs && request.resample_strategy == ResampleStrategy::HostSoftwareResampler {
            request
                .resampler_filter_half_length_frames
                .checked_mul(2)
                .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
                    context_zh: String::from("重采样滤波器余量计算"),
                })?
        } else {
            0
        };

    let base_double_buffer = nominal_engine_frames_per_callback
        .checked_mul(2)
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("双缓冲帧数计算"),
        })?;
    let recommended_ring_buffer_frames = base_double_buffer
        .checked_add(max_phase_jitter_frames)
        .and_then(|v| v.checked_add(filter_margin_frames))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("推荐环形缓冲帧数累加"),
        })?;

    let period_bytes = u64::from(selected_device_period_frames)
        .checked_mul(u64::from(capabilities.frame_bytes()))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("周期字节数计算"),
        })?;
    let period_duration_hns = frames_to_hns(
        selected_device_period_frames,
        capabilities.mix_sample_rate_hz,
    )?;
    let period_duration_us = frames_to_micros(
        selected_device_period_frames,
        capabilities.mix_sample_rate_hz,
    )?;

    let resampler_group_delay_us = if !rate_differs {
        0
    } else if use_wasapi_autoconvert {
        period_duration_us / 2
    } else {
        frames_to_micros(
            request.resampler_filter_half_length_frames,
            request.engine_sample_rate_hz,
        )?
    };

    let jitter_delay_us = if max_phase_jitter_frames > 0 {
        frames_to_micros(max_phase_jitter_frames, request.engine_sample_rate_hz)?
    } else {
        0
    };

    let estimated_total_latency_us = period_duration_us
        .checked_mul(2)
        .and_then(|v| v.checked_add(resampler_group_delay_us))
        .and_then(|v| v.checked_add(jitter_delay_us))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("预估总延迟计算"),
        })?;

    if request.max_roundtrip_latency_us > 0
        && estimated_total_latency_us > request.max_roundtrip_latency_us
    {
        return Err(WasapiSharedSpecError::LatencyBudgetExceeded {
            estimated_us: estimated_total_latency_us,
            budget_us: request.max_roundtrip_latency_us,
        });
    }

    let timeout_hns = period_duration_hns
        .checked_mul(u64::from(request.event_timeout_multiplier))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("事件等待超时计算"),
        })?;
    let timeout_ms_u64 = timeout_hns.div_ceil(HNS_PER_MILLI).max(1);
    let event_wait_timeout_ms =
        u32::try_from(timeout_ms_u64).map_err(|_| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("事件等待超时毫秒数超出 u32 上限"),
        })?;

    Ok(SharedEventAlignmentPlan {
        device_id: capabilities.device_id.clone(),
        direction: capabilities.direction,
        api_tier: capabilities.api_tier,
        engine_sample_rate_hz: request.engine_sample_rate_hz,
        mix_sample_rate_hz: capabilities.mix_sample_rate_hz,
        channels: capabilities.mix_channels,
        resample_ratio,
        selected_device_period_frames,
        nominal_engine_frames_per_callback,
        is_integer_cycle_aligned,
        super_period_callbacks,
        super_period_device_frames,
        super_period_engine_frames,
        max_phase_jitter_frames,
        recommended_ring_buffer_frames,
        period_bytes,
        period_duration_hns,
        period_duration_us,
        resampler_group_delay_us,
        estimated_total_latency_us,
        event_wait_timeout_ms,
        use_wasapi_autoconvert,
        use_raw_mode,
        warnings,
    })
}

pub fn audit_event_callbacks(
    plan: &SharedEventAlignmentPlan,
    observations: &[EventCallbackObservation],
) -> Result<EventStreamAuditReport, WasapiSharedSpecError> {
    if observations.is_empty() {
        return Err(WasapiSharedSpecError::EmptyObservations);
    }

    let mut timeout_count = 0usize;
    let mut glitch_count = 0usize;
    let mut overrun_exec_count = 0usize;
    let mut max_interval_jitter_us = 0u64;
    let mut max_padding_bps = 0u32;
    let mut severity_counts = BTreeMap::new();
    let mut triggered_tags = BTreeSet::new();
    let mut diagnostics_zh = Vec::new();

    let jitter_warn_threshold_us = (plan.period_duration_us / 4).max(250);
    let exec_warn_threshold_us = (plan.period_duration_us * 80) / 100;

    for obs in observations {
        let jitter_us = obs.actual_interval_us.abs_diff(plan.period_duration_us);
        if jitter_us > max_interval_jitter_us {
            max_interval_jitter_us = jitter_us;
        }

        if obs.device_buffer_frames > 0 {
            let bps_u64 =
                (u64::from(obs.padding_frames) * 10_000) / u64::from(obs.device_buffer_frames);
            let bps = match u32::try_from(bps_u64.min(10_000)) {
                Ok(v) => v,
                Err(_) => 10_000,
            };
            if bps > max_padding_bps {
                max_padding_bps = bps;
            }
        }

        if obs.timed_out {
            timeout_count += 1;
            *severity_counts.entry(AuditSeverity::Critical).or_insert(0) += 1;
            triggered_tags.insert(String::from("event_timeout"));
            diagnostics_zh.push(format!(
                "第 {} 次事件回调发生等待超时（实际间隔 {} 微秒）",
                obs.sequence_index, obs.actual_interval_us
            ));
        }

        if obs.glitch_detected {
            glitch_count += 1;
            *severity_counts.entry(AuditSeverity::Critical).or_insert(0) += 1;
            triggered_tags.insert(String::from("stream_glitch"));
            diagnostics_zh.push(format!(
                "第 {} 次事件回调检测到音频流欠载或溢出毛刺",
                obs.sequence_index
            ));
        }

        if obs.callback_exec_us > plan.period_duration_us {
            overrun_exec_count += 1;
            *severity_counts.entry(AuditSeverity::Critical).or_insert(0) += 1;
            triggered_tags.insert(String::from("callback_overrun"));
            diagnostics_zh.push(format!(
                "第 {} 次回调执行耗时（{} 微秒）超出单周期截止时间（{} 微秒）",
                obs.sequence_index, obs.callback_exec_us, plan.period_duration_us
            ));
        } else if obs.callback_exec_us > exec_warn_threshold_us {
            *severity_counts.entry(AuditSeverity::Warning).or_insert(0) += 1;
            triggered_tags.insert(String::from("high_callback_load"));
        }

        if jitter_us > jitter_warn_threshold_us {
            *severity_counts.entry(AuditSeverity::Warning).or_insert(0) += 1;
            triggered_tags.insert(String::from("interval_jitter"));
        }
    }

    if diagnostics_zh.is_empty() {
        *severity_counts.entry(AuditSeverity::Info).or_insert(0) += 1;
        diagnostics_zh.push(format!(
            "已完成 {} 次 WASAPI 事件回调审计，周期与缓冲占用均处于安全边界内",
            observations.len()
        ));
    }

    let passed = timeout_count == 0 && glitch_count == 0 && overrun_exec_count == 0;

    Ok(EventStreamAuditReport {
        device_id: plan.device_id.clone(),
        total_callbacks: observations.len(),
        timeout_count,
        glitch_count,
        overrun_exec_count,
        max_interval_jitter_us,
        max_padding_bps,
        severity_counts,
        triggered_tags,
        diagnostics_zh,
        passed,
    })
}

fn validate_standard_sample_rate(sample_rate_hz: u32) -> Result<(), WasapiSharedSpecError> {
    if sample_rate_hz == 0 {
        return Err(WasapiSharedSpecError::InvalidSampleRate { sample_rate_hz });
    }
    if !is_standard_sample_rate(sample_rate_hz) {
        return Err(WasapiSharedSpecError::UnsupportedSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_channel_count(channels: u16) -> Result<(), WasapiSharedSpecError> {
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&channels) {
        return Err(WasapiSharedSpecError::InvalidChannelCount { channels });
    }
    Ok(())
}

fn check_fundamental_alignment(
    field_name_zh: &str,
    frames: u32,
    fundamental_frames: u32,
) -> Result<(), WasapiSharedSpecError> {
    if frames % fundamental_frames != 0 {
        return Err(WasapiSharedSpecError::PeriodNotAlignedToFundamental {
            field_name_zh: String::from(field_name_zh),
            frames,
            fundamental_frames,
        });
    }
    Ok(())
}

fn scale_frames_rounded(
    frames: u32,
    target_rate_hz: u32,
    source_rate_hz: u32,
) -> Result<u32, WasapiSharedSpecError> {
    let numer = u128::from(frames)
        .checked_mul(u128::from(target_rate_hz))
        .ok_or_else(|| WasapiSharedSpecError::ArithmeticOverflow {
            context_zh: String::from("跨采样率映射周期帧数"),
        })?;
    let denom = u128::from(source_rate_hz);
    let rounded = (numer + denom / 2) / denom;
    let clamped = rounded.max(1);
    u32::try_from(clamped).map_err(|_| WasapiSharedSpecError::ArithmeticOverflow {
        context_zh: String::from("映射后周期帧数超出 u32 上限"),
    })
}

fn select_device_period(
    capabilities: &SharedEnginePeriodCapabilities,
    mapped_device_frames: u32,
    policy: PeriodAlignmentPolicy,
    warnings: &mut Vec<AlignmentWarning>,
) -> Result<u32, WasapiSharedSpecError> {
    match capabilities.api_tier {
        WasapiApiTier::AudioClient1 => {
            if mapped_device_frames != capabilities.default_period_frames {
                if policy == PeriodAlignmentPolicy::ExactOrReject {
                    return Err(WasapiSharedSpecError::ExactPeriodRejected {
                        mapped_frames: mapped_device_frames,
                        expected_frames: capabilities.default_period_frames,
                    });
                }
                warnings.push(AlignmentWarning {
                    code: AlignmentWarningCode::AudioClient1FallbackToDefaultPeriod,
                    message_zh: format!(
                        "当前端点仅支持经典共享接口，已将请求周期（{} 帧）回退至默认周期（{} 帧）",
                        mapped_device_frames, capabilities.default_period_frames
                    ),
                });
            }
            Ok(capabilities.default_period_frames)
        }
        WasapiApiTier::AudioClient3LowLatency => {
            let step = capabilities.fundamental_period_frames;
            let clamped = mapped_device_frames.clamp(
                capabilities.min_period_frames,
                capabilities.max_period_frames,
            );
            let aligned = match policy {
                PeriodAlignmentPolicy::ExactOrReject => {
                    if mapped_device_frames < capabilities.min_period_frames
                        || mapped_device_frames > capabilities.max_period_frames
                        || mapped_device_frames % step != 0
                    {
                        let nearest = snap_nearest(clamped, step).clamp(
                            capabilities.min_period_frames,
                            capabilities.max_period_frames,
                        );
                        return Err(WasapiSharedSpecError::ExactPeriodRejected {
                            mapped_frames: mapped_device_frames,
                            expected_frames: nearest,
                        });
                    }
                    mapped_device_frames
                }
                PeriodAlignmentPolicy::SnapNearestFundamental => snap_nearest(clamped, step).clamp(
                    capabilities.min_period_frames,
                    capabilities.max_period_frames,
                ),
                PeriodAlignmentPolicy::FloorLowLatency => {
                    let floored = (clamped / step) * step;
                    floored.clamp(
                        capabilities.min_period_frames,
                        capabilities.max_period_frames,
                    )
                }
                PeriodAlignmentPolicy::CeilSafeStability => {
                    let ceiled = clamped.div_ceil(step).saturating_mul(step);
                    ceiled.clamp(
                        capabilities.min_period_frames,
                        capabilities.max_period_frames,
                    )
                }
            };
            if aligned != mapped_device_frames {
                warnings.push(AlignmentWarning {
                    code: AlignmentWarningCode::PeriodClampedOrSnapped,
                    message_zh: format!(
                        "已按基本周期步进（{} 帧）将目标周期从 {} 帧对齐调整为 {} 帧",
                        step, mapped_device_frames, aligned
                    ),
                });
            }
            Ok(aligned)
        }
    }
}

fn snap_nearest(value: u32, step: u32) -> u32 {
    let rem = value % step;
    let down = value - rem;
    if rem * 2 >= step {
        down.saturating_add(step)
    } else {
        down
    }
}

#[cfg(test)]
mod tests;
