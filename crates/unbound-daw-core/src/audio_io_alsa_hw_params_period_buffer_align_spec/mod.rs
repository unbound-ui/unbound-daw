use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_RATE_HZ_CEILING: u32 = 768_000;
const MICROS_PER_SECOND: u128 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaSampleFormat {
    F32Le,
    S32Le,
    S24In32Le,
    S24Packed3Le,
    S16Le,
}

impl AlsaSampleFormat {
    pub fn bit_width(self) -> u8 {
        match self {
            Self::F32Le => 32,
            Self::S32Le => 32,
            Self::S24In32Le => 24,
            Self::S24Packed3Le => 24,
            Self::S16Le => 16,
        }
    }

    pub fn physical_bytes(self) -> u8 {
        match self {
            Self::F32Le => 4,
            Self::S32Le => 4,
            Self::S24In32Le => 4,
            Self::S24Packed3Le => 3,
            Self::S16Le => 2,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::F32Le)
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::F32Le => 5,
            Self::S32Le => 4,
            Self::S24In32Le => 3,
            Self::S24Packed3Le => 2,
            Self::S16Le => 1,
        }
    }

    pub fn alsa_name(self) -> &'static str {
        match self {
            Self::F32Le => "FLOAT_LE",
            Self::S32Le => "S32_LE",
            Self::S24In32Le => "S24_LE",
            Self::S24Packed3Le => "S24_3LE",
            Self::S16Le => "S16_LE",
        }
    }

    pub fn all_descending() -> [Self; 5] {
        [
            Self::F32Le,
            Self::S32Le,
            Self::S24In32Le,
            Self::S24Packed3Le,
            Self::S16Le,
        ]
    }

    pub fn is_downgrade_from(self, requested: Self) -> bool {
        self.priority_rank() < requested.priority_rank()
    }
}

impl fmt::Display for AlsaSampleFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.alsa_name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaHwAccessMode {
    MmapInterleaved,
    RwInterleaved,
    MmapNonInterleaved,
    RwNonInterleaved,
}

impl AlsaHwAccessMode {
    pub fn alsa_name(self) -> &'static str {
        match self {
            Self::MmapInterleaved => "MMAP_INTERLEAVED",
            Self::RwInterleaved => "RW_INTERLEAVED",
            Self::MmapNonInterleaved => "MMAP_NONINTERLEAVED",
            Self::RwNonInterleaved => "RW_NONINTERLEAVED",
        }
    }
}

impl fmt::Display for AlsaHwAccessMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.alsa_name())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlsaHwConstraintProfile {
    pub min_rate_hz: u32,
    pub max_rate_hz: u32,
    pub min_channels: u16,
    pub max_channels: u16,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub min_periods: u32,
    pub max_periods: u32,
    pub min_buffer_frames: u64,
    pub max_buffer_frames: u64,
    pub period_frame_granularity: u32,
    pub buffer_must_be_period_multiple: bool,
    pub supported_formats: BTreeSet<AlsaSampleFormat>,
    pub supported_access_modes: BTreeSet<AlsaHwAccessMode>,
}

impl AlsaHwConstraintProfile {
    pub fn validate(&self) -> Result<(), AlsaHwSpecError> {
        if self.min_rate_hz == 0
            || self.min_rate_hz > self.max_rate_hz
            || self.max_rate_hz > MAX_RATE_HZ_CEILING
        {
            return Err(AlsaHwSpecError::InvalidProfile(
                "采样率硬件约束范围非法或超出上限",
            ));
        }
        if self.min_channels == 0 || self.min_channels > self.max_channels {
            return Err(AlsaHwSpecError::InvalidProfile("声道数硬件约束范围非法"));
        }
        if self.min_period_frames == 0 || self.min_period_frames > self.max_period_frames {
            return Err(AlsaHwSpecError::InvalidProfile("周期帧数硬件约束范围非法"));
        }
        if self.min_periods == 0 || self.min_periods > self.max_periods {
            return Err(AlsaHwSpecError::InvalidProfile("周期数量硬件约束范围非法"));
        }
        if self.min_buffer_frames == 0 || self.min_buffer_frames > self.max_buffer_frames {
            return Err(AlsaHwSpecError::InvalidProfile(
                "缓冲总帧数硬件约束范围非法",
            ));
        }
        if self.period_frame_granularity == 0 {
            return Err(AlsaHwSpecError::InvalidProfile("周期帧对齐粒度不能为零"));
        }
        if self.supported_formats.is_empty() {
            return Err(AlsaHwSpecError::InvalidProfile(
                "硬件支持的采样格式集合不能为空",
            ));
        }
        if self.supported_access_modes.is_empty() {
            return Err(AlsaHwSpecError::InvalidProfile(
                "硬件支持的访问模式集合不能为空",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlsaHwRequest {
    pub desired_rate_hz: u32,
    pub desired_channels: u16,
    pub desired_format: AlsaSampleFormat,
    pub desired_access: AlsaHwAccessMode,
    pub desired_period_frames: u32,
    pub desired_periods: u32,
    pub allow_format_downgrade: bool,
    pub allow_period_align_up: bool,
    pub minimum_latency_guard_frames: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlsaHwSpecError {
    InvalidProfile(&'static str),
    UnsupportedSampleRate {
        requested: u32,
        min: u32,
        max: u32,
    },
    UnsupportedChannelCount {
        requested: u16,
        min: u16,
        max: u16,
    },
    UnsupportedAccessMode {
        requested: AlsaHwAccessMode,
    },
    NoCompatibleSampleFormat {
        requested: AlsaSampleFormat,
        downgrade_allowed: bool,
    },
    ZeroPeriodOrCount,
    PeriodSizeOutOfRange {
        aligned: u32,
        min: u32,
        max: u32,
    },
    PeriodCountOutOfRange {
        periods: u32,
        min: u32,
        max: u32,
    },
    BufferBelowMinimumConstraint {
        buffer_frames: u64,
        required_min: u64,
    },
    BufferExceedsMaximumConstraint {
        buffer_frames: u64,
        max: u64,
    },
    BufferNotPeriodMultiple {
        buffer_frames: u64,
        period_frames: u32,
    },
    ArithmeticOverflow,
    FormatMismatchInVerification {
        selected: AlsaSampleFormat,
    },
}

impl fmt::Display for AlsaHwSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfile(detail) => write!(f, "硬件参数约束配置无效：{detail}"),
            Self::UnsupportedSampleRate {
                requested,
                min,
                max,
            } => write!(
                f,
                "请求的采样率 {requested} Hz 超出硬件支持范围 [{min}, {max}] Hz"
            ),
            Self::UnsupportedChannelCount {
                requested,
                min,
                max,
            } => write!(
                f,
                "请求的声道数 {requested} 超出硬件支持范围 [{min}, {max}]"
            ),
            Self::UnsupportedAccessMode { requested } => {
                write!(f, "硬件不支持请求的访问模式：{requested}")
            }
            Self::NoCompatibleSampleFormat {
                requested,
                downgrade_allowed,
            } => write!(
                f,
                "无法为采样格式 {requested} 找到兼容硬件格式（允许降级：{downgrade_allowed}）"
            ),
            Self::ZeroPeriodOrCount => f.write_str("周期帧数与周期数量均必须大于零"),
            Self::PeriodSizeOutOfRange { aligned, min, max } => write!(
                f,
                "对齐后的周期帧数 {aligned} 超出硬件约束范围 [{min}, {max}]"
            ),
            Self::PeriodCountOutOfRange { periods, min, max } => write!(
                f,
                "协商后的周期数量 {periods} 超出硬件约束范围 [{min}, {max}]"
            ),
            Self::BufferBelowMinimumConstraint {
                buffer_frames,
                required_min,
            } => write!(
                f,
                "缓冲总帧数 {buffer_frames} 低于最小约束阈值 {required_min}"
            ),
            Self::BufferExceedsMaximumConstraint { buffer_frames, max } => {
                write!(f, "缓冲总帧数 {buffer_frames} 超过硬件最大约束 {max}")
            }
            Self::BufferNotPeriodMultiple {
                buffer_frames,
                period_frames,
            } => write!(
                f,
                "缓冲总帧数 {buffer_frames} 不是周期帧数 {period_frames} 的整数倍"
            ),
            Self::ArithmeticOverflow => f.write_str("硬件参数计算发生整数溢出"),
            Self::FormatMismatchInVerification { selected } => {
                write!(f, "校验失败：已选采样格式 {selected} 不在硬件支持列表中")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatNegotiationOutcome {
    pub requested: AlsaSampleFormat,
    pub selected: AlsaSampleFormat,
    pub downgraded: bool,
    pub bit_loss: u8,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlsaHwNegotiatedParams {
    pub rate_hz: u32,
    pub channels: u16,
    pub format: AlsaSampleFormat,
    pub format_outcome: FormatNegotiationOutcome,
    pub access: AlsaHwAccessMode,
    pub period_frames: u32,
    pub periods: u32,
    pub buffer_frames: u64,
    pub period_bytes: u64,
    pub buffer_bytes: u64,
    pub period_duration_us: u64,
    pub buffer_duration_us: u64,
    pub aligned_from_period_frames: u32,
    pub aligned_from_periods: u32,
    pub raised_for_min_buffer: bool,
    pub audit_notes_zh: BTreeMap<String, String>,
}

impl AlsaHwNegotiatedParams {
    pub fn is_period_buffer_aligned(&self) -> bool {
        if self.period_frames == 0 || self.periods == 0 {
            return false;
        }
        match u64::from(self.period_frames).checked_mul(u64::from(self.periods)) {
            Some(expected) => self.buffer_frames == expected,
            None => false,
        }
    }

    pub fn meets_min_buffer(&self, profile: &AlsaHwConstraintProfile) -> bool {
        self.buffer_frames >= profile.min_buffer_frames
            && self.buffer_frames <= profile.max_buffer_frames
    }

    pub fn to_kv_snapshot(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert("rate_hz".to_string(), self.rate_hz.to_string());
        map.insert("channels".to_string(), self.channels.to_string());
        map.insert("format".to_string(), self.format.alsa_name().to_string());
        map.insert(
            "format_downgraded".to_string(),
            self.format_outcome.downgraded.to_string(),
        );
        map.insert("access".to_string(), self.access.alsa_name().to_string());
        map.insert("period_frames".to_string(), self.period_frames.to_string());
        map.insert("periods".to_string(), self.periods.to_string());
        map.insert("buffer_frames".to_string(), self.buffer_frames.to_string());
        map.insert("period_bytes".to_string(), self.period_bytes.to_string());
        map.insert("buffer_bytes".to_string(), self.buffer_bytes.to_string());
        map.insert(
            "period_duration_us".to_string(),
            self.period_duration_us.to_string(),
        );
        map.insert(
            "buffer_duration_us".to_string(),
            self.buffer_duration_us.to_string(),
        );
        map.insert(
            "raised_for_min_buffer".to_string(),
            self.raised_for_min_buffer.to_string(),
        );
        map
    }
}

pub fn align_up_u32(value: u32, granularity: u32) -> Result<u32, AlsaHwSpecError> {
    if granularity == 0 {
        return Err(AlsaHwSpecError::InvalidProfile("周期帧对齐粒度不能为零"));
    }
    let remainder = value % granularity;
    if remainder == 0 {
        return Ok(value);
    }
    value
        .checked_add(granularity - remainder)
        .ok_or(AlsaHwSpecError::ArithmeticOverflow)
}

pub fn align_down_u32(value: u32, granularity: u32) -> Result<u32, AlsaHwSpecError> {
    if granularity == 0 {
        return Err(AlsaHwSpecError::InvalidProfile("周期帧对齐粒度不能为零"));
    }
    Ok(value - (value % granularity))
}

pub fn negotiate_sample_format(
    requested: AlsaSampleFormat,
    supported: &BTreeSet<AlsaSampleFormat>,
    allow_downgrade: bool,
) -> Result<FormatNegotiationOutcome, AlsaHwSpecError> {
    if supported.contains(&requested) {
        return Ok(FormatNegotiationOutcome {
            requested,
            selected: requested,
            downgraded: false,
            bit_loss: 0,
            reason_zh: format!("硬件原生支持采样格式 {}", requested.alsa_name()),
        });
    }
    if !allow_downgrade {
        return Err(AlsaHwSpecError::NoCompatibleSampleFormat {
            requested,
            downgrade_allowed: false,
        });
    }
    for candidate in AlsaSampleFormat::all_descending() {
        if candidate.is_downgrade_from(requested) && supported.contains(&candidate) {
            let bit_loss = requested.bit_width().saturating_sub(candidate.bit_width());
            return Ok(FormatNegotiationOutcome {
                requested,
                selected: candidate,
                downgraded: true,
                bit_loss,
                reason_zh: format!(
                    "硬件不支持 {}，已按位宽降级至 {}",
                    requested.alsa_name(),
                    candidate.alsa_name()
                ),
            });
        }
    }
    Err(AlsaHwSpecError::NoCompatibleSampleFormat {
        requested,
        downgrade_allowed: true,
    })
}

pub fn build_downgrade_matrix(
    supported: &BTreeSet<AlsaSampleFormat>,
) -> BTreeMap<AlsaSampleFormat, Option<AlsaSampleFormat>> {
    let mut matrix = BTreeMap::new();
    for format in AlsaSampleFormat::all_descending() {
        let selected = negotiate_sample_format(format, supported, true)
            .ok()
            .map(|outcome| outcome.selected);
        matrix.insert(format, selected);
    }
    matrix
}

pub fn sample_format_rank_table() -> BTreeMap<AlsaSampleFormat, u8> {
    let mut table = BTreeMap::new();
    for format in AlsaSampleFormat::all_descending() {
        table.insert(format, format.priority_rank());
    }
    table
}

pub fn compute_frame_bytes(
    channels: u16,
    format: AlsaSampleFormat,
) -> Result<u64, AlsaHwSpecError> {
    if channels == 0 {
        return Err(AlsaHwSpecError::InvalidProfile("声道数不能为零"));
    }
    u64::from(channels)
        .checked_mul(u64::from(format.physical_bytes()))
        .ok_or(AlsaHwSpecError::ArithmeticOverflow)
}

pub fn compute_duration_micros(frames: u64, rate_hz: u32) -> Result<u64, AlsaHwSpecError> {
    if rate_hz == 0 {
        return Err(AlsaHwSpecError::InvalidProfile("采样率不能为零"));
    }
    let numerator = u128::from(frames)
        .checked_mul(MICROS_PER_SECOND)
        .ok_or(AlsaHwSpecError::ArithmeticOverflow)?;
    let value = numerator / u128::from(rate_hz);
    u64::try_from(value).map_err(|_| AlsaHwSpecError::ArithmeticOverflow)
}

pub fn align_period_and_buffer(
    period_frames: u32,
    periods: u32,
    profile: &AlsaHwConstraintProfile,
    allow_align_up: bool,
    latency_guard_frames: u32,
) -> Result<(u32, u32, u64, bool), AlsaHwSpecError> {
    profile.validate()?;
    if period_frames == 0 || periods == 0 {
        return Err(AlsaHwSpecError::ZeroPeriodOrCount);
    }

    let aligned_period = if allow_align_up {
        align_up_u32(period_frames, profile.period_frame_granularity)?
    } else {
        align_down_u32(period_frames, profile.period_frame_granularity)?
    };

    if aligned_period < profile.min_period_frames || aligned_period > profile.max_period_frames {
        return Err(AlsaHwSpecError::PeriodSizeOutOfRange {
            aligned: aligned_period,
            min: profile.min_period_frames,
            max: profile.max_period_frames,
        });
    }

    if periods < profile.min_periods || periods > profile.max_periods {
        return Err(AlsaHwSpecError::PeriodCountOutOfRange {
            periods,
            min: profile.min_periods,
            max: profile.max_periods,
        });
    }

    let required_min_buffer = profile
        .min_buffer_frames
        .max(u64::from(latency_guard_frames));
    let mut final_periods = periods;
    let mut buffer_frames = u64::from(aligned_period)
        .checked_mul(u64::from(final_periods))
        .ok_or(AlsaHwSpecError::ArithmeticOverflow)?;
    let mut raised_for_min_buffer = false;

    if buffer_frames < required_min_buffer {
        if !allow_align_up {
            return Err(AlsaHwSpecError::BufferBelowMinimumConstraint {
                buffer_frames,
                required_min: required_min_buffer,
            });
        }
        let period_u64 = u64::from(aligned_period);
        let needed_periods_u64 = required_min_buffer.div_ceil(period_u64);
        let needed_periods =
            u32::try_from(needed_periods_u64).map_err(|_| AlsaHwSpecError::ArithmeticOverflow)?;
        if needed_periods > profile.max_periods {
            return Err(AlsaHwSpecError::PeriodCountOutOfRange {
                periods: needed_periods,
                min: profile.min_periods,
                max: profile.max_periods,
            });
        }
        final_periods = needed_periods.max(profile.min_periods);
        buffer_frames = period_u64
            .checked_mul(u64::from(final_periods))
            .ok_or(AlsaHwSpecError::ArithmeticOverflow)?;
        raised_for_min_buffer = true;
    }

    if buffer_frames > profile.max_buffer_frames {
        return Err(AlsaHwSpecError::BufferExceedsMaximumConstraint {
            buffer_frames,
            max: profile.max_buffer_frames,
        });
    }

    if profile.buffer_must_be_period_multiple && buffer_frames % u64::from(aligned_period) != 0 {
        return Err(AlsaHwSpecError::BufferNotPeriodMultiple {
            buffer_frames,
            period_frames: aligned_period,
        });
    }

    Ok((
        aligned_period,
        final_periods,
        buffer_frames,
        raised_for_min_buffer,
    ))
}

pub fn negotiate_alsa_hw_params(
    profile: &AlsaHwConstraintProfile,
    request: &AlsaHwRequest,
) -> Result<AlsaHwNegotiatedParams, AlsaHwSpecError> {
    profile.validate()?;

    if request.desired_rate_hz < profile.min_rate_hz
        || request.desired_rate_hz > profile.max_rate_hz
    {
        return Err(AlsaHwSpecError::UnsupportedSampleRate {
            requested: request.desired_rate_hz,
            min: profile.min_rate_hz,
            max: profile.max_rate_hz,
        });
    }

    if request.desired_channels < profile.min_channels
        || request.desired_channels > profile.max_channels
    {
        return Err(AlsaHwSpecError::UnsupportedChannelCount {
            requested: request.desired_channels,
            min: profile.min_channels,
            max: profile.max_channels,
        });
    }

    if !profile
        .supported_access_modes
        .contains(&request.desired_access)
    {
        return Err(AlsaHwSpecError::UnsupportedAccessMode {
            requested: request.desired_access,
        });
    }

    let format_outcome = negotiate_sample_format(
        request.desired_format,
        &profile.supported_formats,
        request.allow_format_downgrade,
    )?;

    let (period_frames, periods, buffer_frames, raised_for_min_buffer) = align_period_and_buffer(
        request.desired_period_frames,
        request.desired_periods,
        profile,
        request.allow_period_align_up,
        request.minimum_latency_guard_frames,
    )?;

    let frame_bytes = compute_frame_bytes(request.desired_channels, format_outcome.selected)?;
    let period_bytes = u64::from(period_frames)
        .checked_mul(frame_bytes)
        .ok_or(AlsaHwSpecError::ArithmeticOverflow)?;
    let buffer_bytes = buffer_frames
        .checked_mul(frame_bytes)
        .ok_or(AlsaHwSpecError::ArithmeticOverflow)?;
    let period_duration_us =
        compute_duration_micros(u64::from(period_frames), request.desired_rate_hz)?;
    let buffer_duration_us = compute_duration_micros(buffer_frames, request.desired_rate_hz)?;

    let mut audit_notes_zh = BTreeMap::new();
    audit_notes_zh.insert("format_note".to_string(), format_outcome.reason_zh.clone());
    if period_frames != request.desired_period_frames {
        audit_notes_zh.insert(
            "period_align_note".to_string(),
            format!(
                "周期帧数已由 {} 对齐为 {}",
                request.desired_period_frames, period_frames
            ),
        );
    }
    if raised_for_min_buffer {
        audit_notes_zh.insert(
            "min_buffer_note".to_string(),
            format!(
                "周期数量已由 {} 提升至 {} 以满足最小缓冲约束",
                request.desired_periods, periods
            ),
        );
    }

    let params = AlsaHwNegotiatedParams {
        rate_hz: request.desired_rate_hz,
        channels: request.desired_channels,
        format: format_outcome.selected,
        format_outcome,
        access: request.desired_access,
        period_frames,
        periods,
        buffer_frames,
        period_bytes,
        buffer_bytes,
        period_duration_us,
        buffer_duration_us,
        aligned_from_period_frames: request.desired_period_frames,
        aligned_from_periods: request.desired_periods,
        raised_for_min_buffer,
        audit_notes_zh,
    };

    verify_negotiated_invariants(profile, &params)?;
    Ok(params)
}

pub fn verify_negotiated_invariants(
    profile: &AlsaHwConstraintProfile,
    params: &AlsaHwNegotiatedParams,
) -> Result<(), AlsaHwSpecError> {
    profile.validate()?;
    if params.rate_hz < profile.min_rate_hz || params.rate_hz > profile.max_rate_hz {
        return Err(AlsaHwSpecError::UnsupportedSampleRate {
            requested: params.rate_hz,
            min: profile.min_rate_hz,
            max: profile.max_rate_hz,
        });
    }
    if params.channels < profile.min_channels || params.channels > profile.max_channels {
        return Err(AlsaHwSpecError::UnsupportedChannelCount {
            requested: params.channels,
            min: profile.min_channels,
            max: profile.max_channels,
        });
    }
    if !profile.supported_formats.contains(&params.format) {
        return Err(AlsaHwSpecError::FormatMismatchInVerification {
            selected: params.format,
        });
    }
    if !profile.supported_access_modes.contains(&params.access) {
        return Err(AlsaHwSpecError::UnsupportedAccessMode {
            requested: params.access,
        });
    }
    if params.period_frames < profile.min_period_frames
        || params.period_frames > profile.max_period_frames
    {
        return Err(AlsaHwSpecError::PeriodSizeOutOfRange {
            aligned: params.period_frames,
            min: profile.min_period_frames,
            max: profile.max_period_frames,
        });
    }
    if params.periods < profile.min_periods || params.periods > profile.max_periods {
        return Err(AlsaHwSpecError::PeriodCountOutOfRange {
            periods: params.periods,
            min: profile.min_periods,
            max: profile.max_periods,
        });
    }
    if params.buffer_frames < profile.min_buffer_frames {
        return Err(AlsaHwSpecError::BufferBelowMinimumConstraint {
            buffer_frames: params.buffer_frames,
            required_min: profile.min_buffer_frames,
        });
    }
    if params.buffer_frames > profile.max_buffer_frames {
        return Err(AlsaHwSpecError::BufferExceedsMaximumConstraint {
            buffer_frames: params.buffer_frames,
            max: profile.max_buffer_frames,
        });
    }
    if profile.buffer_must_be_period_multiple && !params.is_period_buffer_aligned() {
        return Err(AlsaHwSpecError::BufferNotPeriodMultiple {
            buffer_frames: params.buffer_frames,
            period_frames: params.period_frames,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
