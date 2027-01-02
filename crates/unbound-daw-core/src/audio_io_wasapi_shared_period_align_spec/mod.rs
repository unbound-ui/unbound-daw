use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const TICKS_PER_SECOND: u64 = 10_000_000;
const TICKS_PER_MILLISECOND: u64 = 10_000;
const TICKS_PER_MICROSECOND: u64 = 10;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WasapiPeriodError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    SampleRateMismatch {
        format_rate_hz: u32,
        engine_rate_hz: u32,
    },
    ZeroPeriodTicks {
        field: &'static str,
    },
    ZeroFrameCount {
        field: &'static str,
    },
    MinExceedsDefault {
        min_ticks: u64,
        default_ticks: u64,
    },
    FundamentalPeriodZero,
    InvalidPeriodOrdering {
        min_frames: u32,
        default_frames: u32,
        max_frames: u32,
    },
    PeriodNotMultipleOfFundamental {
        field: &'static str,
        frames: u32,
        fundamental: u32,
    },
    UnalignedFrameCount {
        requested: u32,
        fundamental: u32,
    },
    OutOfEnginePeriodBounds {
        requested: u32,
        min_frames: u32,
        max_frames: u32,
    },
    RequestedPeriodTooShort {
        requested_ticks: u64,
        min_ticks: u64,
    },
    FrameConversionOverflow {
        field: &'static str,
    },
    EmptyEndpointId,
    ZeroChannels,
    InvalidBytesPerSample {
        bytes_per_sample: u16,
    },
    InvalidBlockAlign {
        block_align: u16,
        expected: u16,
    },
    UnalignedByteCount {
        bytes: u64,
        block_align: u16,
    },
    BufferCapacityTooSmall {
        buffer_frames: u32,
        required_frames: u32,
    },
    DuplicateEndpointId {
        endpoint_id: String,
    },
    MissingEndpointId {
        endpoint_id: String,
    },
}

impl fmt::Display for WasapiPeriodError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：实际为 {rate_hz} Hz"
                )
            }
            Self::SampleRateMismatch {
                format_rate_hz,
                engine_rate_hz,
            } => {
                write!(
                    f,
                    "格式采样率与引擎周期采样率不一致：格式为 {format_rate_hz} Hz，引擎周期为 {engine_rate_hz} Hz"
                )
            }
            Self::ZeroPeriodTicks { field } => {
                write!(f, "周期字段 {field} 的 100 纳秒计数不能为零")
            }
            Self::ZeroFrameCount { field } => {
                write!(f, "帧数字段 {field} 不能为零")
            }
            Self::MinExceedsDefault {
                min_ticks,
                default_ticks,
            } => {
                write!(
                    f,
                    "最小设备周期不能大于默认设备周期：最小 {min_ticks}，默认 {default_ticks}"
                )
            }
            Self::FundamentalPeriodZero => {
                write!(f, "共享模式基础粒度周期（fundamental）不能为零")
            }
            Self::InvalidPeriodOrdering {
                min_frames,
                default_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "共享模式周期顺序非法，必须满足最小 <= 默认 <= 最大：最小 {min_frames}，默认 {default_frames}，最大 {max_frames}"
                )
            }
            Self::PeriodNotMultipleOfFundamental {
                field,
                frames,
                fundamental,
            } => {
                write!(
                    f,
                    "周期字段 {field} 的帧数 {frames} 不是基础粒度 {fundamental} 的整数倍"
                )
            }
            Self::UnalignedFrameCount {
                requested,
                fundamental,
            } => {
                write!(
                    f,
                    "请求帧数 {requested} 未对齐到共享模式基础粒度 {fundamental}"
                )
            }
            Self::OutOfEnginePeriodBounds {
                requested,
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "请求帧数 {requested} 超出共享模式周期边界（{min_frames}..={max_frames}）"
                )
            }
            Self::RequestedPeriodTooShort {
                requested_ticks,
                min_ticks,
            } => {
                write!(f, "请求周期 {requested_ticks} 小于设备最小周期 {min_ticks}")
            }
            Self::FrameConversionOverflow { field } => {
                write!(f, "帧粒度转换字段 {field} 发生数值溢出")
            }
            Self::EmptyEndpointId => {
                write!(f, "音频端点标识不能为空")
            }
            Self::ZeroChannels => {
                write!(f, "音频声道数不能为零")
            }
            Self::InvalidBytesPerSample { bytes_per_sample } => {
                write!(
                    f,
                    "单个采样字节宽度非法（仅支持 1/2/3/4 字节）：实际为 {bytes_per_sample}"
                )
            }
            Self::InvalidBlockAlign {
                block_align,
                expected,
            } => {
                write!(
                    f,
                    "帧字节对齐值非法：实际为 {block_align}，期望为 {expected}"
                )
            }
            Self::UnalignedByteCount { bytes, block_align } => {
                write!(f, "字节长度 {bytes} 不是帧对齐大小 {block_align} 的整数倍")
            }
            Self::BufferCapacityTooSmall {
                buffer_frames,
                required_frames,
            } => {
                write!(
                    f,
                    "缓冲区容量不足：实际 {buffer_frames} 帧，至少需要 {required_frames} 帧"
                )
            }
            Self::DuplicateEndpointId { endpoint_id } => {
                write!(f, "音频端点标识重复：{endpoint_id}")
            }
            Self::MissingEndpointId { endpoint_id } => {
                write!(f, "未找到指定的音频端点：{endpoint_id}")
            }
        }
    }
}

impl Error for WasapiPeriodError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameRoundingMode {
    Floor,
    Ceil,
    NearestHalfUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeriodAlignPolicy {
    StrictExact,
    RoundUpClamped,
    RoundDownClamped,
    RoundNearestClamped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReferenceTimeTicks {
    ticks: u64,
}

impl ReferenceTimeTicks {
    pub fn new(ticks: u64) -> Result<Self, WasapiPeriodError> {
        if ticks == 0 {
            return Err(WasapiPeriodError::ZeroPeriodTicks { field: "ticks" });
        }
        Ok(Self { ticks })
    }

    pub fn from_millis_exact(ms: u64) -> Result<Self, WasapiPeriodError> {
        if ms == 0 {
            return Err(WasapiPeriodError::ZeroPeriodTicks { field: "millis" });
        }
        let ticks = ms
            .checked_mul(TICKS_PER_MILLISECOND)
            .ok_or(WasapiPeriodError::FrameConversionOverflow { field: "millis" })?;
        Ok(Self { ticks })
    }

    pub fn from_micros_exact(us: u64) -> Result<Self, WasapiPeriodError> {
        if us == 0 {
            return Err(WasapiPeriodError::ZeroPeriodTicks { field: "micros" });
        }
        let ticks = us
            .checked_mul(TICKS_PER_MICROSECOND)
            .ok_or(WasapiPeriodError::FrameConversionOverflow { field: "micros" })?;
        Ok(Self { ticks })
    }

    pub fn as_ticks(self) -> u64 {
        self.ticks
    }

    pub fn as_micros_floor(self) -> u64 {
        self.ticks / TICKS_PER_MICROSECOND
    }

    pub fn as_micros_ceil(self) -> u64 {
        div_ceil_u128(u128::from(self.ticks), u128::from(TICKS_PER_MICROSECOND)) as u64
    }

    pub fn as_millis_f64(self) -> f64 {
        self.ticks as f64 / TICKS_PER_MILLISECOND as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevicePeriodPair {
    pub default_period: ReferenceTimeTicks,
    pub minimum_period: ReferenceTimeTicks,
}

impl DevicePeriodPair {
    pub fn new(
        default_period: ReferenceTimeTicks,
        minimum_period: ReferenceTimeTicks,
    ) -> Result<Self, WasapiPeriodError> {
        let pair = Self {
            default_period,
            minimum_period,
        };
        pair.validate()?;
        Ok(pair)
    }

    pub fn validate(&self) -> Result<(), WasapiPeriodError> {
        if self.default_period.as_ticks() == 0 {
            return Err(WasapiPeriodError::ZeroPeriodTicks {
                field: "default_period",
            });
        }
        if self.minimum_period.as_ticks() == 0 {
            return Err(WasapiPeriodError::ZeroPeriodTicks {
                field: "minimum_period",
            });
        }
        if self.minimum_period.as_ticks() > self.default_period.as_ticks() {
            return Err(WasapiPeriodError::MinExceedsDefault {
                min_ticks: self.minimum_period.as_ticks(),
                default_ticks: self.default_period.as_ticks(),
            });
        }
        Ok(())
    }

    pub fn default_frames(
        &self,
        sample_rate_hz: u32,
        rounding: FrameRoundingMode,
    ) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        ticks_to_frames(self.default_period.as_ticks(), sample_rate_hz, rounding)
    }

    pub fn minimum_frames(
        &self,
        sample_rate_hz: u32,
        rounding: FrameRoundingMode,
    ) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        ticks_to_frames(self.minimum_period.as_ticks(), sample_rate_hz, rounding)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedModeEnginePeriod {
    pub sample_rate_hz: u32,
    pub default_period_frames: u32,
    pub fundamental_period_frames: u32,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
}

impl SharedModeEnginePeriod {
    pub fn new(
        sample_rate_hz: u32,
        default_period_frames: u32,
        fundamental_period_frames: u32,
        min_period_frames: u32,
        max_period_frames: u32,
    ) -> Result<Self, WasapiPeriodError> {
        let period = Self {
            sample_rate_hz,
            default_period_frames,
            fundamental_period_frames,
            min_period_frames,
            max_period_frames,
        };
        period.validate()?;
        Ok(period)
    }

    pub fn validate(&self) -> Result<(), WasapiPeriodError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.fundamental_period_frames == 0 {
            return Err(WasapiPeriodError::FundamentalPeriodZero);
        }
        if self.min_period_frames == 0 {
            return Err(WasapiPeriodError::ZeroFrameCount {
                field: "min_period_frames",
            });
        }
        if self.default_period_frames == 0 {
            return Err(WasapiPeriodError::ZeroFrameCount {
                field: "default_period_frames",
            });
        }
        if self.max_period_frames == 0 {
            return Err(WasapiPeriodError::ZeroFrameCount {
                field: "max_period_frames",
            });
        }
        if !(self.min_period_frames <= self.default_period_frames
            && self.default_period_frames <= self.max_period_frames)
        {
            return Err(WasapiPeriodError::InvalidPeriodOrdering {
                min_frames: self.min_period_frames,
                default_frames: self.default_period_frames,
                max_frames: self.max_period_frames,
            });
        }
        let step = self.fundamental_period_frames;
        if !self.min_period_frames.is_multiple_of(step) {
            return Err(WasapiPeriodError::PeriodNotMultipleOfFundamental {
                field: "min_period_frames",
                frames: self.min_period_frames,
                fundamental: step,
            });
        }
        if !self.default_period_frames.is_multiple_of(step) {
            return Err(WasapiPeriodError::PeriodNotMultipleOfFundamental {
                field: "default_period_frames",
                frames: self.default_period_frames,
                fundamental: step,
            });
        }
        if !self.max_period_frames.is_multiple_of(step) {
            return Err(WasapiPeriodError::PeriodNotMultipleOfFundamental {
                field: "max_period_frames",
                frames: self.max_period_frames,
                fundamental: step,
            });
        }
        Ok(())
    }

    pub fn is_aligned(&self, period_frames: u32) -> bool {
        self.fundamental_period_frames != 0
            && period_frames != 0
            && period_frames.is_multiple_of(self.fundamental_period_frames)
    }

    pub fn is_in_bounds(&self, period_frames: u32) -> bool {
        period_frames >= self.min_period_frames && period_frames <= self.max_period_frames
    }

    pub fn validate_requested_frames(
        &self,
        requested_frames: u32,
    ) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        if requested_frames == 0 {
            return Err(WasapiPeriodError::ZeroFrameCount {
                field: "requested_frames",
            });
        }
        if !requested_frames.is_multiple_of(self.fundamental_period_frames) {
            return Err(WasapiPeriodError::UnalignedFrameCount {
                requested: requested_frames,
                fundamental: self.fundamental_period_frames,
            });
        }
        if !self.is_in_bounds(requested_frames) {
            return Err(WasapiPeriodError::OutOfEnginePeriodBounds {
                requested: requested_frames,
                min_frames: self.min_period_frames,
                max_frames: self.max_period_frames,
            });
        }
        Ok(requested_frames)
    }

    pub fn align_period_frames(
        &self,
        requested_frames: u32,
        policy: PeriodAlignPolicy,
    ) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        if requested_frames == 0 {
            return Err(WasapiPeriodError::ZeroFrameCount {
                field: "requested_frames",
            });
        }
        match policy {
            PeriodAlignPolicy::StrictExact => self.validate_requested_frames(requested_frames),
            PeriodAlignPolicy::RoundUpClamped => {
                let clamped =
                    requested_frames.clamp(self.min_period_frames, self.max_period_frames);
                let aligned = round_up_multiple(clamped, self.fundamental_period_frames)?;
                Ok(aligned.min(self.max_period_frames))
            }
            PeriodAlignPolicy::RoundDownClamped => {
                let clamped =
                    requested_frames.clamp(self.min_period_frames, self.max_period_frames);
                let aligned = round_down_multiple(clamped, self.fundamental_period_frames)?;
                Ok(aligned.max(self.min_period_frames))
            }
            PeriodAlignPolicy::RoundNearestClamped => {
                let clamped =
                    requested_frames.clamp(self.min_period_frames, self.max_period_frames);
                let step = u128::from(self.fundamental_period_frames);
                let quotient = u128::from(clamped) / step;
                let remainder = u128::from(clamped) % step;
                let rounded_units = if remainder * 2 >= step {
                    quotient + 1
                } else {
                    quotient
                };
                let candidate = rounded_units.checked_mul(step).ok_or(
                    WasapiPeriodError::FrameConversionOverflow {
                        field: "aligned_frames",
                    },
                )?;
                let candidate_u32 = u32::try_from(candidate).map_err(|_| {
                    WasapiPeriodError::FrameConversionOverflow {
                        field: "aligned_frames",
                    }
                })?;
                Ok(candidate_u32.clamp(self.min_period_frames, self.max_period_frames))
            }
        }
    }

    pub fn period_duration_ticks(
        &self,
        frames: u32,
        rounding: FrameRoundingMode,
    ) -> Result<ReferenceTimeTicks, WasapiPeriodError> {
        self.validate()?;
        let ticks = frames_to_ticks(frames, self.sample_rate_hz, rounding)?;
        ReferenceTimeTicks::new(ticks)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcmFrameFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bytes_per_sample: u16,
    pub block_align: u16,
}

impl PcmFrameFormat {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        bytes_per_sample: u16,
    ) -> Result<Self, WasapiPeriodError> {
        let block_align = channels.checked_mul(bytes_per_sample).ok_or(
            WasapiPeriodError::FrameConversionOverflow {
                field: "block_align",
            },
        )?;
        let format = Self {
            sample_rate_hz,
            channels,
            bytes_per_sample,
            block_align,
        };
        format.validate()?;
        Ok(format)
    }

    pub fn validate(&self) -> Result<(), WasapiPeriodError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.channels == 0 {
            return Err(WasapiPeriodError::ZeroChannels);
        }
        if !matches!(self.bytes_per_sample, 1..=4) {
            return Err(WasapiPeriodError::InvalidBytesPerSample {
                bytes_per_sample: self.bytes_per_sample,
            });
        }
        let expected = self.channels.checked_mul(self.bytes_per_sample).ok_or(
            WasapiPeriodError::FrameConversionOverflow {
                field: "block_align",
            },
        )?;
        if self.block_align != expected {
            return Err(WasapiPeriodError::InvalidBlockAlign {
                block_align: self.block_align,
                expected,
            });
        }
        Ok(())
    }

    pub fn frames_to_bytes(&self, frames: u32) -> Result<u64, WasapiPeriodError> {
        self.validate()?;
        u64::from(frames)
            .checked_mul(u64::from(self.block_align))
            .ok_or(WasapiPeriodError::FrameConversionOverflow {
                field: "frames_to_bytes",
            })
    }

    pub fn bytes_to_frames_exact(&self, bytes: u64) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        let align = u64::from(self.block_align);
        if !bytes.is_multiple_of(align) {
            return Err(WasapiPeriodError::UnalignedByteCount {
                bytes,
                block_align: self.block_align,
            });
        }
        u32::try_from(bytes / align).map_err(|_| WasapiPeriodError::FrameConversionOverflow {
            field: "bytes_to_frames_exact",
        })
    }

    pub fn avg_bytes_per_sec(&self) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        self.sample_rate_hz
            .checked_mul(u32::from(self.block_align))
            .ok_or(WasapiPeriodError::FrameConversionOverflow {
                field: "avg_bytes_per_sec",
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SharedBufferAlignmentReport {
    pub requested_frames: u32,
    pub aligned_frames: u32,
    pub fundamental_period_frames: u32,
    pub effective_ticks: ReferenceTimeTicks,
    pub buffer_bytes: u64,
    pub delta_frames: i64,
    pub was_adjusted: bool,
    pub within_legacy_default: bool,
    pub within_legacy_minimum: bool,
    pub latency_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedModeEndpointSpec {
    pub endpoint_id: String,
    pub format: PcmFrameFormat,
    pub device_periods: DevicePeriodPair,
    pub engine_period: SharedModeEnginePeriod,
}

impl SharedModeEndpointSpec {
    pub fn validate(&self) -> Result<(), WasapiPeriodError> {
        if self.endpoint_id.trim().is_empty() {
            return Err(WasapiPeriodError::EmptyEndpointId);
        }
        self.format.validate()?;
        self.device_periods.validate()?;
        self.engine_period.validate()?;
        if self.format.sample_rate_hz != self.engine_period.sample_rate_hz {
            return Err(WasapiPeriodError::SampleRateMismatch {
                format_rate_hz: self.format.sample_rate_hz,
                engine_rate_hz: self.engine_period.sample_rate_hz,
            });
        }
        Ok(())
    }

    pub fn evaluate_alignment(
        &self,
        requested_frames: u32,
        policy: PeriodAlignPolicy,
    ) -> Result<SharedBufferAlignmentReport, WasapiPeriodError> {
        self.validate()?;
        let aligned_frames = self
            .engine_period
            .align_period_frames(requested_frames, policy)?;
        let effective_ticks = self
            .engine_period
            .period_duration_ticks(aligned_frames, FrameRoundingMode::NearestHalfUp)?;
        let buffer_bytes = self.format.frames_to_bytes(aligned_frames)?;
        let delta_frames = i64::from(aligned_frames) - i64::from(requested_frames);
        let default_ticks = self.device_periods.default_period.as_ticks();
        let min_ticks = self.device_periods.minimum_period.as_ticks();
        Ok(SharedBufferAlignmentReport {
            requested_frames,
            aligned_frames,
            fundamental_period_frames: self.engine_period.fundamental_period_frames,
            effective_ticks,
            buffer_bytes,
            delta_frames,
            was_adjusted: delta_frames != 0,
            within_legacy_default: effective_ticks.as_ticks() <= default_ticks,
            within_legacy_minimum: effective_ticks.as_ticks() <= min_ticks,
            latency_ms: effective_ticks.as_millis_f64(),
        })
    }

    pub fn build_alignment_matrix(
        &self,
        candidates: &[u32],
        policy: PeriodAlignPolicy,
    ) -> Result<BTreeMap<u32, SharedBufferAlignmentReport>, WasapiPeriodError> {
        self.validate()?;
        let mut matrix = BTreeMap::new();
        for &candidate in candidates {
            let report = self.evaluate_alignment(candidate, policy)?;
            matrix.insert(candidate, report);
        }
        Ok(matrix)
    }

    pub fn recommend_low_latency_frames(
        &self,
        target_latency: ReferenceTimeTicks,
    ) -> Result<u32, WasapiPeriodError> {
        self.validate()?;
        let min_ticks = self.device_periods.minimum_period.as_ticks();
        if target_latency.as_ticks() < min_ticks {
            return Err(WasapiPeriodError::RequestedPeriodTooShort {
                requested_ticks: target_latency.as_ticks(),
                min_ticks,
            });
        }
        let target_frames = ticks_to_frames(
            target_latency.as_ticks(),
            self.engine_period.sample_rate_hz,
            FrameRoundingMode::Floor,
        )?;
        self.engine_period
            .align_period_frames(target_frames.max(1), PeriodAlignPolicy::RoundDownClamped)
    }

    pub fn verify_buffer_capacity(
        &self,
        buffer_frames: u32,
        period_frames: u32,
        min_periods: u32,
    ) -> Result<(), WasapiPeriodError> {
        self.validate()?;
        self.engine_period
            .validate_requested_frames(period_frames)?;
        if min_periods == 0 {
            return Err(WasapiPeriodError::ZeroFrameCount {
                field: "min_periods",
            });
        }
        let required_frames = period_frames.checked_mul(min_periods).ok_or(
            WasapiPeriodError::FrameConversionOverflow {
                field: "required_frames",
            },
        )?;
        if buffer_frames < required_frames {
            return Err(WasapiPeriodError::BufferCapacityTooSmall {
                buffer_frames,
                required_frames,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WasapiPeriodRegistry {
    endpoints: BTreeMap<String, SharedModeEndpointSpec>,
}

impl WasapiPeriodRegistry {
    pub fn new() -> Self {
        Self {
            endpoints: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: SharedModeEndpointSpec) -> Result<(), WasapiPeriodError> {
        spec.validate()?;
        if self.endpoints.contains_key(&spec.endpoint_id) {
            return Err(WasapiPeriodError::DuplicateEndpointId {
                endpoint_id: spec.endpoint_id,
            });
        }
        self.endpoints.insert(spec.endpoint_id.clone(), spec);
        Ok(())
    }

    pub fn get(&self, endpoint_id: &str) -> Option<&SharedModeEndpointSpec> {
        self.endpoints.get(endpoint_id)
    }

    pub fn remove(
        &mut self,
        endpoint_id: &str,
    ) -> Result<SharedModeEndpointSpec, WasapiPeriodError> {
        self.endpoints
            .remove(endpoint_id)
            .ok_or_else(|| WasapiPeriodError::MissingEndpointId {
                endpoint_id: endpoint_id.to_owned(),
            })
    }

    pub fn len(&self) -> usize {
        self.endpoints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.endpoints.is_empty()
    }

    pub fn endpoint_ids(&self) -> BTreeSet<String> {
        self.endpoints.keys().cloned().collect()
    }

    pub fn validate_all(&self) -> Result<(), WasapiPeriodError> {
        for spec in self.endpoints.values() {
            spec.validate()?;
        }
        Ok(())
    }

    pub fn audit_default_periods(
        &self,
    ) -> Result<BTreeMap<String, SharedBufferAlignmentReport>, WasapiPeriodError> {
        let mut reports = BTreeMap::new();
        for (id, spec) in &self.endpoints {
            let report = spec.evaluate_alignment(
                spec.engine_period.default_period_frames,
                PeriodAlignPolicy::StrictExact,
            )?;
            reports.insert(id.clone(), report);
        }
        Ok(reports)
    }
}

pub fn validate_sample_rate(rate_hz: u32) -> Result<(), WasapiPeriodError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(WasapiPeriodError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

pub fn is_standard_sample_rate(rate_hz: u32) -> bool {
    matches!(
        rate_hz,
        8_000
            | 11_025
            | 16_000
            | 22_050
            | 32_000
            | 44_100
            | 48_000
            | 88_200
            | 96_000
            | 176_400
            | 192_000
            | 352_800
            | 384_000
    )
}

pub fn ticks_to_frames(
    ticks: u64,
    sample_rate_hz: u32,
    rounding: FrameRoundingMode,
) -> Result<u32, WasapiPeriodError> {
    validate_sample_rate(sample_rate_hz)?;
    if ticks == 0 {
        return Err(WasapiPeriodError::ZeroPeriodTicks { field: "ticks" });
    }
    let numerator = u128::from(ticks) * u128::from(sample_rate_hz);
    let denominator = u128::from(TICKS_PER_SECOND);
    let raw = apply_rounding_u128(numerator, denominator, rounding);
    u32::try_from(raw).map_err(|_| WasapiPeriodError::FrameConversionOverflow {
        field: "ticks_to_frames",
    })
}

pub fn frames_to_ticks(
    frames: u32,
    sample_rate_hz: u32,
    rounding: FrameRoundingMode,
) -> Result<u64, WasapiPeriodError> {
    validate_sample_rate(sample_rate_hz)?;
    if frames == 0 {
        return Err(WasapiPeriodError::ZeroFrameCount { field: "frames" });
    }
    let numerator = u128::from(frames) * u128::from(TICKS_PER_SECOND);
    let denominator = u128::from(sample_rate_hz);
    let raw = apply_rounding_u128(numerator, denominator, rounding);
    u64::try_from(raw).map_err(|_| WasapiPeriodError::FrameConversionOverflow {
        field: "frames_to_ticks",
    })
}

pub fn convert_frames_between_rates(
    frames: u32,
    from_rate_hz: u32,
    to_rate_hz: u32,
    rounding: FrameRoundingMode,
) -> Result<u32, WasapiPeriodError> {
    validate_sample_rate(from_rate_hz)?;
    validate_sample_rate(to_rate_hz)?;
    if frames == 0 {
        return Err(WasapiPeriodError::ZeroFrameCount { field: "frames" });
    }
    let numerator = u128::from(frames) * u128::from(to_rate_hz);
    let denominator = u128::from(from_rate_hz);
    let raw = apply_rounding_u128(numerator, denominator, rounding);
    u32::try_from(raw).map_err(|_| WasapiPeriodError::FrameConversionOverflow {
        field: "convert_frames_between_rates",
    })
}

pub fn round_up_multiple(value: u32, step: u32) -> Result<u32, WasapiPeriodError> {
    if step == 0 {
        return Err(WasapiPeriodError::FundamentalPeriodZero);
    }
    let rem = value % step;
    if rem == 0 {
        Ok(value)
    } else {
        value
            .checked_add(step - rem)
            .ok_or(WasapiPeriodError::FrameConversionOverflow {
                field: "round_up_multiple",
            })
    }
}

pub fn round_down_multiple(value: u32, step: u32) -> Result<u32, WasapiPeriodError> {
    if step == 0 {
        return Err(WasapiPeriodError::FundamentalPeriodZero);
    }
    Ok(value - (value % step))
}

pub fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_u32(a: u32, b: u32) -> Result<u32, WasapiPeriodError> {
    if a == 0 || b == 0 {
        return Err(WasapiPeriodError::ZeroFrameCount { field: "lcm_u32" });
    }
    let g = gcd_u32(a, b);
    let scaled = u64::from(a / g) * u64::from(b);
    u32::try_from(scaled)
        .map_err(|_| WasapiPeriodError::FrameConversionOverflow { field: "lcm_u32" })
}

pub fn common_alignment_candidates(engine: &SharedModeEnginePeriod) -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    if engine.validate().is_err() {
        return set;
    }
    set.insert(engine.min_period_frames);
    set.insert(engine.default_period_frames);
    set.insert(engine.max_period_frames);
    let presets = [64_u32, 128, 256, 480, 512, 960, 1024];
    for preset in presets {
        if engine.is_in_bounds(preset) && engine.is_aligned(preset) {
            set.insert(preset);
        }
    }
    set
}

fn apply_rounding_u128(numerator: u128, denominator: u128, rounding: FrameRoundingMode) -> u128 {
    match rounding {
        FrameRoundingMode::Floor => numerator / denominator,
        FrameRoundingMode::Ceil => div_ceil_u128(numerator, denominator),
        FrameRoundingMode::NearestHalfUp => {
            let quotient = numerator / denominator;
            let remainder = numerator % denominator;
            if remainder * 2 >= denominator {
                quotient + 1
            } else {
                quotient
            }
        }
    }
}

fn div_ceil_u128(numerator: u128, denominator: u128) -> u128 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder == 0 {
        quotient
    } else {
        quotient + 1
    }
}

#[cfg(test)]
mod tests;
