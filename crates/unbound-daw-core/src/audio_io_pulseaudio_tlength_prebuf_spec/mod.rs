use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const AUTO_ATTR_SENTINEL: u32 = u32::MAX;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PulseSampleFormat {
    S16Le,
    S24Le,
    S24In32Le,
    S32Le,
    F32Le,
}

impl PulseSampleFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::S16Le => 2,
            Self::S24Le => 3,
            Self::S24In32Le | Self::S32Le | Self::F32Le => 4,
        }
    }

    pub fn bit_depth(self) -> u8 {
        match self {
            Self::S16Le => 16,
            Self::S24Le | Self::S24In32Le => 24,
            Self::S32Le | Self::F32Le => 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PulseStreamFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_format: PulseSampleFormat,
}

impl PulseStreamFormat {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        sample_format: PulseSampleFormat,
    ) -> Result<Self, PulseBufferError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidSampleRate,
                format!(
                    "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            ));
        }
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidChannelCount,
                format!(
                    "声道数 {} 无效，必须在 1..={} 范围内",
                    channels, MAX_CHANNELS
                ),
            ));
        }
        Ok(Self {
            sample_rate_hz,
            channels,
            sample_format,
        })
    }

    pub fn frame_bytes(self) -> u32 {
        u32::from(self.channels) * self.sample_format.bytes_per_sample()
    }

    pub fn bytes_per_second(self) -> Result<u64, PulseBufferError> {
        u64::from(self.sample_rate_hz)
            .checked_mul(u64::from(self.frame_bytes()))
            .ok_or_else(|| {
                PulseBufferError::new(
                    PulseErrorCode::ArithmeticOverflow,
                    "每秒字节数计算发生算术溢出".to_string(),
                )
            })
    }

    pub fn is_frame_aligned(self, bytes: u32) -> bool {
        let fb = self.frame_bytes();
        fb > 0 && bytes % fb == 0
    }

    pub fn align_up_bytes(self, bytes: u32) -> Result<u32, PulseBufferError> {
        let fb = self.frame_bytes();
        let rem = bytes % fb;
        if rem == 0 {
            return Ok(bytes);
        }
        bytes.checked_add(fb - rem).ok_or_else(|| {
            PulseBufferError::new(
                PulseErrorCode::ArithmeticOverflow,
                format!("字节数 {} 向上帧对齐时发生溢出", bytes),
            )
        })
    }

    pub fn align_down_bytes(self, bytes: u32) -> u32 {
        let fb = self.frame_bytes();
        bytes - (bytes % fb)
    }

    pub fn micros_to_aligned_bytes(self, micros: u64) -> Result<u32, PulseBufferError> {
        let bps = self.bytes_per_second()?;
        let numerator = bps
            .checked_mul(micros)
            .and_then(|v| v.checked_add(MICROS_PER_SECOND - 1))
            .ok_or_else(|| {
                PulseBufferError::new(
                    PulseErrorCode::ArithmeticOverflow,
                    format!("微秒时长 {} 换算为字节数时发生溢出", micros),
                )
            })?;
        let raw_bytes = numerator / MICROS_PER_SECOND;
        let clamped_u32 = u32::try_from(raw_bytes).map_err(|_| {
            PulseBufferError::new(
                PulseErrorCode::ArithmeticOverflow,
                format!("换算字节数 {} 超出 u32 表示范围", raw_bytes),
            )
        })?;
        let aligned = self.align_up_bytes(clamped_u32.max(self.frame_bytes()))?;
        if aligned == AUTO_ATTR_SENTINEL {
            return Err(PulseBufferError::new(
                PulseErrorCode::ArithmeticOverflow,
                "对齐后的字节数与 PulseAudio 自动哨兵值冲突".to_string(),
            ));
        }
        Ok(aligned)
    }

    pub fn bytes_to_micros(self, bytes: u32) -> Result<u64, PulseBufferError> {
        let bps = self.bytes_per_second()?;
        let scaled = u64::from(bytes)
            .checked_mul(MICROS_PER_SECOND)
            .ok_or_else(|| {
                PulseBufferError::new(
                    PulseErrorCode::ArithmeticOverflow,
                    format!("字节数 {} 换算为微秒时发生溢出", bytes),
                )
            })?;
        Ok(scaled / bps)
    }

    pub fn bytes_to_frames(self, bytes: u32) -> u32 {
        bytes / self.frame_bytes()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PulseAttrField {
    Maxlength,
    Tlength,
    Prebuf,
    Minreq,
}

impl PulseAttrField {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Maxlength => "最大缓冲上限(maxlength)",
            Self::Tlength => "目标缓冲长度(tlength)",
            Self::Prebuf => "预缓冲阈值(prebuf)",
            Self::Minreq => "最小请求块(minreq)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PulseStreamFlags {
    pub adjust_latency: bool,
    pub early_requests: bool,
    pub start_corked: bool,
    pub no_remap_channels: bool,
}

impl PulseStreamFlags {
    pub fn low_latency_default() -> Self {
        Self {
            adjust_latency: true,
            early_requests: false,
            start_corked: false,
            no_remap_channels: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PulseBufferAttr {
    pub maxlength: u32,
    pub tlength: u32,
    pub prebuf: u32,
    pub minreq: u32,
}

impl PulseBufferAttr {
    pub fn auto_sentinel() -> u32 {
        AUTO_ATTR_SENTINEL
    }

    pub fn is_auto(value: u32) -> bool {
        value == AUTO_ATTR_SENTINEL
    }

    pub fn field_value(self, field: PulseAttrField) -> u32 {
        match field {
            PulseAttrField::Maxlength => self.maxlength,
            PulseAttrField::Tlength => self.tlength,
            PulseAttrField::Prebuf => self.prebuf,
            PulseAttrField::Minreq => self.minreq,
        }
    }

    pub fn has_any_auto(self) -> bool {
        Self::is_auto(self.maxlength)
            || Self::is_auto(self.tlength)
            || Self::is_auto(self.prebuf)
            || Self::is_auto(self.minreq)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrebufMode {
    DisabledZero,
    TlengthMinusMinreq,
    MatchTlength,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LowLatencyProfile {
    UltraLowLatency,
    StudioMonitoring,
    BalancedMixing,
    SafePlayback,
}

impl LowLatencyProfile {
    pub fn target_latency_us(self) -> u64 {
        match self {
            Self::UltraLowLatency => 5_000,
            Self::StudioMonitoring => 10_000,
            Self::BalancedMixing => 20_000,
            Self::SafePlayback => 40_000,
        }
    }

    pub fn periods_per_buffer(self) -> u32 {
        match self {
            Self::UltraLowLatency => 2,
            Self::StudioMonitoring => 3,
            Self::BalancedMixing => 4,
            Self::SafePlayback => 4,
        }
    }

    pub fn headroom_ratio_percent(self) -> u32 {
        match self {
            Self::UltraLowLatency => 200,
            Self::StudioMonitoring => 200,
            Self::BalancedMixing => 175,
            Self::SafePlayback => 150,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowLatencyConstraints {
    pub min_tlength_us: u64,
    pub max_tlength_us: u64,
    pub min_minreq_us: u64,
    pub max_minreq_ratio_percent: u32,
    pub min_headroom_ratio_percent: u32,
    pub max_maxlength_bytes: u32,
    pub require_adjust_latency: bool,
    pub allow_zero_prebuf: bool,
    pub allow_auto_sentinel: bool,
}

impl LowLatencyConstraints {
    pub fn daw_default() -> Self {
        Self {
            min_tlength_us: 2_000,
            max_tlength_us: 50_000,
            min_minreq_us: 500,
            max_minreq_ratio_percent: 50,
            min_headroom_ratio_percent: 150,
            max_maxlength_bytes: 4 * 1024 * 1024,
            require_adjust_latency: true,
            allow_zero_prebuf: true,
            allow_auto_sentinel: false,
        }
    }

    pub fn validate(self) -> Result<(), PulseBufferError> {
        if self.min_tlength_us == 0 || self.min_tlength_us > self.max_tlength_us {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidConstraintConfig,
                format!(
                    "目标延迟约束范围无效：最小 {} 微秒，最大 {} 微秒",
                    self.min_tlength_us, self.max_tlength_us
                ),
            ));
        }
        if self.min_minreq_us == 0 || self.min_minreq_us > self.max_tlength_us {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidConstraintConfig,
                format!("最小请求块时长约束 {} 微秒无效", self.min_minreq_us),
            ));
        }
        if self.max_minreq_ratio_percent == 0 || self.max_minreq_ratio_percent > 100 {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidConstraintConfig,
                format!(
                    "最小请求块占比上限 {}% 必须在 1..=100 范围内",
                    self.max_minreq_ratio_percent
                ),
            ));
        }
        if self.min_headroom_ratio_percent < 100 {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidConstraintConfig,
                format!(
                    "最大缓冲余量比例 {}% 不能低于 100%",
                    self.min_headroom_ratio_percent
                ),
            ));
        }
        if self.max_maxlength_bytes == 0 || self.max_maxlength_bytes == AUTO_ATTR_SENTINEL {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidConstraintConfig,
                "最大缓冲字节上限配置无效".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerLimits {
    pub min_sink_latency_us: u64,
    pub max_sink_latency_us: u64,
    pub max_memblock_bytes: u32,
}

impl ServerLimits {
    pub fn validate(self) -> Result<(), PulseBufferError> {
        if self.min_sink_latency_us == 0 || self.min_sink_latency_us > self.max_sink_latency_us {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidServerLimits,
                format!(
                    "服务端延迟边界无效：最小 {} 微秒，最大 {} 微秒",
                    self.min_sink_latency_us, self.max_sink_latency_us
                ),
            ));
        }
        if self.max_memblock_bytes == 0 || self.max_memblock_bytes == AUTO_ATTR_SENTINEL {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidServerLimits,
                "服务端最大内存块上限配置无效".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PulseErrorCode {
    InvalidSampleRate,
    InvalidChannelCount,
    ArithmeticOverflow,
    InvalidConstraintConfig,
    InvalidServerLimits,
    AutoSentinelDisallowed,
    ZeroFieldDisallowed,
    UnalignedBufferAttribute,
    OrderingViolation,
    PrebufDeadlockRisk,
    LatencyBelowMinimum,
    LatencyAboveMaximum,
    MinreqTooSmall,
    MinreqRatioExceeded,
    HeadroomInsufficient,
    MaxlengthCapExceeded,
    AdjustLatencyRequired,
    InvalidPeriodsCount,
    InvalidPolicyConfig,
    NonMonotonicTimestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseBufferError {
    pub code: PulseErrorCode,
    pub message: String,
}

impl PulseBufferError {
    pub fn new(code: PulseErrorCode, message: String) -> Self {
        Self { code, message }
    }
}

impl fmt::Display for PulseBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PulseBufferError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferValidationSummary {
    pub attr: PulseBufferAttr,
    pub tlength_us: u64,
    pub minreq_us: u64,
    pub prebuf_us: u64,
    pub maxlength_us: u64,
    pub periods_in_tlength: u32,
    pub headroom_ratio_percent: u32,
}

pub fn validate_buffer_attr(
    format: PulseStreamFormat,
    attr: PulseBufferAttr,
    flags: PulseStreamFlags,
    constraints: LowLatencyConstraints,
) -> Result<BufferValidationSummary, PulseBufferError> {
    constraints.validate()?;

    if constraints.require_adjust_latency && !flags.adjust_latency {
        return Err(PulseBufferError::new(
            PulseErrorCode::AdjustLatencyRequired,
            "低延迟策略要求启用 PA_STREAM_ADJUST_LATENCY 标志".to_string(),
        ));
    }

    if !constraints.allow_auto_sentinel && attr.has_any_auto() {
        return Err(PulseBufferError::new(
            PulseErrorCode::AutoSentinelDisallowed,
            "严格低延迟校验禁止使用自动哨兵值 u32::MAX".to_string(),
        ));
    }

    for field in [
        PulseAttrField::Maxlength,
        PulseAttrField::Tlength,
        PulseAttrField::Minreq,
    ] {
        let val = attr.field_value(field);
        if val == 0 {
            return Err(PulseBufferError::new(
                PulseErrorCode::ZeroFieldDisallowed,
                format!("{}不能为 0 字节", field.label_zh()),
            ));
        }
        if !PulseBufferAttr::is_auto(val) && !format.is_frame_aligned(val) {
            return Err(PulseBufferError::new(
                PulseErrorCode::UnalignedBufferAttribute,
                format!(
                    "{}的字节数 {} 未按单帧大小 {} 字节对齐",
                    field.label_zh(),
                    val,
                    format.frame_bytes()
                ),
            ));
        }
    }

    if attr.prebuf == 0 && !constraints.allow_zero_prebuf {
        return Err(PulseBufferError::new(
            PulseErrorCode::ZeroFieldDisallowed,
            "当前低延迟策略不允许将预缓冲阈值(prebuf)设为 0".to_string(),
        ));
    }
    if attr.prebuf > 0
        && !PulseBufferAttr::is_auto(attr.prebuf)
        && !format.is_frame_aligned(attr.prebuf)
    {
        return Err(PulseBufferError::new(
            PulseErrorCode::UnalignedBufferAttribute,
            format!(
                "{}的字节数 {} 未按单帧大小 {} 字节对齐",
                PulseAttrField::Prebuf.label_zh(),
                attr.prebuf,
                format.frame_bytes()
            ),
        ));
    }

    let eff_tlength = attr.tlength;
    let eff_maxlength = attr.maxlength;
    let eff_minreq = attr.minreq;
    let eff_prebuf = if PulseBufferAttr::is_auto(attr.prebuf) {
        eff_tlength
    } else {
        attr.prebuf
    };

    if !PulseBufferAttr::is_auto(eff_maxlength) && eff_maxlength > constraints.max_maxlength_bytes {
        return Err(PulseBufferError::new(
            PulseErrorCode::MaxlengthCapExceeded,
            format!(
                "最大缓冲上限 {} 字节超过允许上限 {} 字节",
                eff_maxlength, constraints.max_maxlength_bytes
            ),
        ));
    }

    if !PulseBufferAttr::is_auto(eff_maxlength)
        && !PulseBufferAttr::is_auto(eff_tlength)
        && eff_maxlength < eff_tlength
    {
        return Err(PulseBufferError::new(
            PulseErrorCode::OrderingViolation,
            format!(
                "最大缓冲上限({})必须大于或等于目标缓冲长度({})",
                eff_maxlength, eff_tlength
            ),
        ));
    }

    if !PulseBufferAttr::is_auto(eff_tlength)
        && !PulseBufferAttr::is_auto(eff_prebuf)
        && eff_prebuf > eff_tlength
    {
        return Err(PulseBufferError::new(
            PulseErrorCode::OrderingViolation,
            format!(
                "预缓冲阈值({})不能大于目标缓冲长度({})",
                eff_prebuf, eff_tlength
            ),
        ));
    }

    if !PulseBufferAttr::is_auto(eff_tlength)
        && !PulseBufferAttr::is_auto(eff_minreq)
        && eff_minreq > eff_tlength
    {
        return Err(PulseBufferError::new(
            PulseErrorCode::OrderingViolation,
            format!(
                "最小请求块({})不能大于目标缓冲长度({})",
                eff_minreq, eff_tlength
            ),
        ));
    }

    if !PulseBufferAttr::is_auto(eff_maxlength)
        && !PulseBufferAttr::is_auto(eff_prebuf)
        && !PulseBufferAttr::is_auto(eff_minreq)
        && eff_prebuf > 0
    {
        let required_capacity = u64::from(eff_prebuf) + u64::from(eff_minreq);
        if required_capacity > u64::from(eff_maxlength) {
            return Err(PulseBufferError::new(
                PulseErrorCode::PrebufDeadlockRisk,
                format!(
                    "预缓冲阈值({})与最小请求块({})之和 {} 超过最大缓冲上限({})，存在欠载恢复死锁风险",
                    eff_prebuf, eff_minreq, required_capacity, eff_maxlength
                ),
            ));
        }
    }

    let tlength_us = if PulseBufferAttr::is_auto(eff_tlength) {
        0
    } else {
        format.bytes_to_micros(eff_tlength)?
    };
    let minreq_us = if PulseBufferAttr::is_auto(eff_minreq) {
        0
    } else {
        format.bytes_to_micros(eff_minreq)?
    };
    let prebuf_us = if PulseBufferAttr::is_auto(eff_prebuf) {
        0
    } else {
        format.bytes_to_micros(eff_prebuf)?
    };
    let maxlength_us = if PulseBufferAttr::is_auto(eff_maxlength) {
        0
    } else {
        format.bytes_to_micros(eff_maxlength)?
    };

    if !PulseBufferAttr::is_auto(eff_tlength) {
        if tlength_us < constraints.min_tlength_us {
            return Err(PulseBufferError::new(
                PulseErrorCode::LatencyBelowMinimum,
                format!(
                    "目标缓冲时长 {} 微秒低于最低阈值 {} 微秒",
                    tlength_us, constraints.min_tlength_us
                ),
            ));
        }
        if tlength_us > constraints.max_tlength_us {
            return Err(PulseBufferError::new(
                PulseErrorCode::LatencyAboveMaximum,
                format!(
                    "目标缓冲时长 {} 微秒高于最高阈值 {} 微秒",
                    tlength_us, constraints.max_tlength_us
                ),
            ));
        }
    }

    if !PulseBufferAttr::is_auto(eff_minreq) && minreq_us < constraints.min_minreq_us {
        return Err(PulseBufferError::new(
            PulseErrorCode::MinreqTooSmall,
            format!(
                "最小请求块时长 {} 微秒低于最低阈值 {} 微秒",
                minreq_us, constraints.min_minreq_us
            ),
        ));
    }

    if !PulseBufferAttr::is_auto(eff_tlength) && !PulseBufferAttr::is_auto(eff_minreq) {
        let lhs = u64::from(eff_minreq) * 100;
        let rhs = u64::from(eff_tlength) * u64::from(constraints.max_minreq_ratio_percent);
        if lhs > rhs {
            return Err(PulseBufferError::new(
                PulseErrorCode::MinreqRatioExceeded,
                format!(
                    "最小请求块({})占目标缓冲长度({})的比例超过上限 {}%",
                    eff_minreq, eff_tlength, constraints.max_minreq_ratio_percent
                ),
            ));
        }
    }

    let headroom_ratio_percent =
        if !PulseBufferAttr::is_auto(eff_maxlength) && !PulseBufferAttr::is_auto(eff_tlength) {
            let ratio_u64 = (u64::from(eff_maxlength) * 100) / u64::from(eff_tlength);
            if ratio_u64 < u64::from(constraints.min_headroom_ratio_percent) {
                return Err(PulseBufferError::new(
                    PulseErrorCode::HeadroomInsufficient,
                    format!(
                        "最大缓冲余量比例 {}% 低于最低要求 {}%",
                        ratio_u64, constraints.min_headroom_ratio_percent
                    ),
                ));
            }
            match u32::try_from(ratio_u64) {
                Ok(v) => v,
                Err(_) => u32::MAX,
            }
        } else {
            100
        };

    let periods_in_tlength =
        if !PulseBufferAttr::is_auto(eff_tlength) && !PulseBufferAttr::is_auto(eff_minreq) {
            eff_tlength / eff_minreq
        } else {
            0
        };

    Ok(BufferValidationSummary {
        attr,
        tlength_us,
        minreq_us,
        prebuf_us,
        maxlength_us,
        periods_in_tlength,
        headroom_ratio_percent,
    })
}

pub fn plan_low_latency_attr(
    format: PulseStreamFormat,
    profile: LowLatencyProfile,
    prebuf_mode: PrebufMode,
    flags: PulseStreamFlags,
    constraints: LowLatencyConstraints,
) -> Result<BufferValidationSummary, PulseBufferError> {
    plan_custom_buffer_attr(
        format,
        profile.target_latency_us(),
        profile.periods_per_buffer(),
        profile.headroom_ratio_percent(),
        prebuf_mode,
        flags,
        constraints,
    )
}

pub fn plan_custom_buffer_attr(
    format: PulseStreamFormat,
    target_latency_us: u64,
    periods_per_buffer: u32,
    headroom_ratio_percent: u32,
    prebuf_mode: PrebufMode,
    flags: PulseStreamFlags,
    constraints: LowLatencyConstraints,
) -> Result<BufferValidationSummary, PulseBufferError> {
    constraints.validate()?;
    if periods_per_buffer < 2 {
        return Err(PulseBufferError::new(
            PulseErrorCode::InvalidPeriodsCount,
            format!("缓冲周期分段数 {} 必须大于或等于 2", periods_per_buffer),
        ));
    }
    if headroom_ratio_percent < 100 {
        return Err(PulseBufferError::new(
            PulseErrorCode::HeadroomInsufficient,
            format!("目标缓冲余量比例 {}% 不能低于 100%", headroom_ratio_percent),
        ));
    }

    let raw_tlength = format.micros_to_aligned_bytes(target_latency_us)?;
    let fb = format.frame_bytes();
    let total_frames = raw_tlength / fb;
    let frames_per_period = (total_frames / periods_per_buffer).max(1);
    let minreq = frames_per_period.checked_mul(fb).ok_or_else(|| {
        PulseBufferError::new(
            PulseErrorCode::ArithmeticOverflow,
            "计算最小请求块字节数时发生溢出".to_string(),
        )
    })?;
    let tlength = minreq.checked_mul(periods_per_buffer).ok_or_else(|| {
        PulseBufferError::new(
            PulseErrorCode::ArithmeticOverflow,
            "计算目标缓冲长度字节数时发生溢出".to_string(),
        )
    })?;

    let prebuf = match prebuf_mode {
        PrebufMode::DisabledZero => 0,
        PrebufMode::TlengthMinusMinreq => tlength.saturating_sub(minreq),
        PrebufMode::MatchTlength => tlength,
    };

    let scaled_max = (u64::from(tlength) * u64::from(headroom_ratio_percent)).div_ceil(100);
    let min_safe_max = u64::from(prebuf) + u64::from(minreq);
    let raw_max = scaled_max.max(min_safe_max);
    let max_u32 = u32::try_from(raw_max).map_err(|_| {
        PulseBufferError::new(
            PulseErrorCode::ArithmeticOverflow,
            "计算最大缓冲上限时超出 u32 范围".to_string(),
        )
    })?;
    let maxlength = format.align_up_bytes(max_u32)?;

    let attr = PulseBufferAttr {
        maxlength,
        tlength,
        prebuf,
        minreq,
    };
    validate_buffer_attr(format, attr, flags, constraints)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AttrDriftKind {
    ExactMatch,
    ExpandedByServer,
    ShrunkByServer,
    ResolvedFromAuto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationReport {
    pub requested: PulseBufferAttr,
    pub actual: PulseBufferAttr,
    pub field_drifts: BTreeMap<PulseAttrField, AttrDriftKind>,
    pub tlength_delta_us: i64,
    pub satisfies_constraints: bool,
    pub rejection_reason: Option<PulseBufferError>,
}

pub fn reconcile_server_attr(
    format: PulseStreamFormat,
    requested: PulseBufferAttr,
    actual: PulseBufferAttr,
    flags: PulseStreamFlags,
    server_limits: ServerLimits,
    constraints: LowLatencyConstraints,
) -> Result<NegotiationReport, PulseBufferError> {
    server_limits.validate()?;
    constraints.validate()?;

    let mut field_drifts = BTreeMap::new();
    for field in [
        PulseAttrField::Maxlength,
        PulseAttrField::Tlength,
        PulseAttrField::Prebuf,
        PulseAttrField::Minreq,
    ] {
        let req_v = requested.field_value(field);
        let act_v = actual.field_value(field);
        let drift = if PulseBufferAttr::is_auto(req_v) {
            AttrDriftKind::ResolvedFromAuto
        } else if act_v == req_v {
            AttrDriftKind::ExactMatch
        } else if act_v > req_v {
            AttrDriftKind::ExpandedByServer
        } else {
            AttrDriftKind::ShrunkByServer
        };
        field_drifts.insert(field, drift);
    }

    let req_us = if PulseBufferAttr::is_auto(requested.tlength) {
        0
    } else {
        format.bytes_to_micros(requested.tlength)?
    };
    let act_us = if PulseBufferAttr::is_auto(actual.tlength) {
        0
    } else {
        format.bytes_to_micros(actual.tlength)?
    };
    let act_i64 = match i64::try_from(act_us) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    };
    let req_i64 = match i64::try_from(req_us) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    };
    let tlength_delta_us = act_i64.saturating_sub(req_i64);

    let mut strict_constraints = constraints;
    strict_constraints.allow_auto_sentinel = false;

    let mut rejection_reason =
        validate_buffer_attr(format, actual, flags, strict_constraints).err();
    if rejection_reason.is_none() {
        if actual.maxlength > server_limits.max_memblock_bytes {
            rejection_reason = Some(PulseBufferError::new(
                PulseErrorCode::MaxlengthCapExceeded,
                format!(
                    "服务端返回的 maxlength({}) 超出服务端内存块上限({})",
                    actual.maxlength, server_limits.max_memblock_bytes
                ),
            ));
        } else if act_us < server_limits.min_sink_latency_us {
            rejection_reason = Some(PulseBufferError::new(
                PulseErrorCode::LatencyBelowMinimum,
                format!(
                    "服务端实际缓冲时长 {} 微秒低于硬件接收端下限 {} 微秒",
                    act_us, server_limits.min_sink_latency_us
                ),
            ));
        } else if act_us > server_limits.max_sink_latency_us {
            rejection_reason = Some(PulseBufferError::new(
                PulseErrorCode::LatencyAboveMaximum,
                format!(
                    "服务端实际缓冲时长 {} 微秒高于硬件接收端上限 {} 微秒",
                    act_us, server_limits.max_sink_latency_us
                ),
            ));
        }
    }

    let satisfies_constraints = rejection_reason.is_none();

    Ok(NegotiationReport {
        requested,
        actual,
        field_drifts,
        tlength_delta_us,
        satisfies_constraints,
        rejection_reason,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenegotiationPolicy {
    pub underrun_window_us: u64,
    pub escalation_threshold: u32,
    pub cooldown_us: u64,
    pub step_up_num: u32,
    pub step_up_den: u32,
    pub step_down_num: u32,
    pub step_down_den: u32,
    pub stable_recovery_window_us: u64,
    pub periods_per_buffer: u32,
    pub headroom_ratio_percent: u32,
    pub prebuf_mode: PrebufMode,
    pub max_tlength_us: u64,
    pub max_renegotiation_attempts: u32,
}

impl RenegotiationPolicy {
    pub fn daw_default() -> Self {
        Self {
            underrun_window_us: 2_000_000,
            escalation_threshold: 2,
            cooldown_us: 500_000,
            step_up_num: 3,
            step_up_den: 2,
            step_down_num: 4,
            step_down_den: 5,
            stable_recovery_window_us: 10_000_000,
            periods_per_buffer: 3,
            headroom_ratio_percent: 200,
            prebuf_mode: PrebufMode::TlengthMinusMinreq,
            max_tlength_us: 45_000,
            max_renegotiation_attempts: 4,
        }
    }

    pub fn validate(self) -> Result<(), PulseBufferError> {
        if self.underrun_window_us == 0 || self.escalation_threshold == 0 {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidPolicyConfig,
                "欠载统计窗口与升级阈值必须大于 0".to_string(),
            ));
        }
        if self.step_up_den == 0 || self.step_up_num <= self.step_up_den {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidPolicyConfig,
                "欠载扩容步进比例必须严格大于 1".to_string(),
            ));
        }
        if self.step_down_den == 0
            || self.step_down_num == 0
            || self.step_down_num >= self.step_down_den
        {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidPolicyConfig,
                "稳定回缩步进比例必须在 (0, 1) 区间内".to_string(),
            ));
        }
        if self.periods_per_buffer < 2 {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidPeriodsCount,
                format!(
                    "重协商周期分段数 {} 必须大于或等于 2",
                    self.periods_per_buffer
                ),
            ));
        }
        if self.headroom_ratio_percent < 100 || self.max_tlength_us == 0 {
            return Err(PulseBufferError::new(
                PulseErrorCode::InvalidPolicyConfig,
                "重协商余量比例与最大目标延迟配置无效".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenegotiationAction {
    ObserveOnly,
    HoldCooldown,
    StepUpBuffer,
    StepDownBuffer,
    ExhaustedBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenegotiationDecision {
    pub action: RenegotiationAction,
    pub next_attr: Option<PulseBufferAttr>,
    pub window_underrun_count: u32,
    pub attempt_index: u32,
    pub changed_fields: BTreeSet<PulseAttrField>,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct UnderrunRenegotiator {
    format: PulseStreamFormat,
    flags: PulseStreamFlags,
    constraints: LowLatencyConstraints,
    server_limits: ServerLimits,
    policy: RenegotiationPolicy,
    baseline_attr: PulseBufferAttr,
    current_attr: PulseBufferAttr,
    underrun_events: BTreeMap<u64, u32>,
    action_histogram: BTreeMap<RenegotiationAction, usize>,
    last_event_ts_us: Option<u64>,
    last_renegotiation_ts_us: Option<u64>,
    attempts_used: u32,
}

impl UnderrunRenegotiator {
    pub fn new(
        format: PulseStreamFormat,
        initial_attr: PulseBufferAttr,
        flags: PulseStreamFlags,
        constraints: LowLatencyConstraints,
        server_limits: ServerLimits,
        policy: RenegotiationPolicy,
    ) -> Result<Self, PulseBufferError> {
        policy.validate()?;
        server_limits.validate()?;
        validate_buffer_attr(format, initial_attr, flags, constraints)?;
        Ok(Self {
            format,
            flags,
            constraints,
            server_limits,
            policy,
            baseline_attr: initial_attr,
            current_attr: initial_attr,
            underrun_events: BTreeMap::new(),
            action_histogram: BTreeMap::new(),
            last_event_ts_us: None,
            last_renegotiation_ts_us: None,
            attempts_used: 0,
        })
    }

    pub fn current_attr(&self) -> PulseBufferAttr {
        self.current_attr
    }

    pub fn baseline_attr(&self) -> PulseBufferAttr {
        self.baseline_attr
    }

    pub fn attempts_used(&self) -> u32 {
        self.attempts_used
    }

    pub fn action_histogram(&self) -> &BTreeMap<RenegotiationAction, usize> {
        &self.action_histogram
    }

    fn record_action(&mut self, action: RenegotiationAction) {
        let entry = self.action_histogram.entry(action).or_insert(0);
        *entry += 1;
    }

    fn prune_window(&mut self, now_us: u64) {
        let cutoff = now_us.saturating_sub(self.policy.underrun_window_us);
        self.underrun_events.retain(|ts, _| *ts >= cutoff);
    }

    fn diff_fields(old: PulseBufferAttr, new: PulseBufferAttr) -> BTreeSet<PulseAttrField> {
        let mut set = BTreeSet::new();
        for field in [
            PulseAttrField::Maxlength,
            PulseAttrField::Tlength,
            PulseAttrField::Prebuf,
            PulseAttrField::Minreq,
        ] {
            if old.field_value(field) != new.field_value(field) {
                set.insert(field);
            }
        }
        set
    }

    pub fn record_underrun(
        &mut self,
        timestamp_us: u64,
        deficit_bytes: u32,
    ) -> Result<RenegotiationDecision, PulseBufferError> {
        if let Some(prev) = self.last_event_ts_us
            && timestamp_us < prev
        {
            return Err(PulseBufferError::new(
                PulseErrorCode::NonMonotonicTimestamp,
                format!(
                    "欠载时间戳 {} 微秒早于上一事件时间戳 {} 微秒",
                    timestamp_us, prev
                ),
            ));
        }
        self.last_event_ts_us = Some(timestamp_us);
        let entry = self.underrun_events.entry(timestamp_us).or_insert(0);
        *entry = entry.saturating_add(deficit_bytes.max(1));
        self.prune_window(timestamp_us);

        let window_count = match u32::try_from(self.underrun_events.len()) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };

        if let Some(last_reneg) = self.last_renegotiation_ts_us
            && timestamp_us.saturating_sub(last_reneg) < self.policy.cooldown_us
        {
            self.record_action(RenegotiationAction::HoldCooldown);
            return Ok(RenegotiationDecision {
                action: RenegotiationAction::HoldCooldown,
                next_attr: None,
                window_underrun_count: window_count,
                attempt_index: self.attempts_used,
                changed_fields: BTreeSet::new(),
                reason: "处于欠载重协商冷却期内，暂不调整缓冲属性".to_string(),
            });
        }

        if window_count < self.policy.escalation_threshold {
            self.record_action(RenegotiationAction::ObserveOnly);
            return Ok(RenegotiationDecision {
                action: RenegotiationAction::ObserveOnly,
                next_attr: None,
                window_underrun_count: window_count,
                attempt_index: self.attempts_used,
                changed_fields: BTreeSet::new(),
                reason: format!(
                    "窗口内欠载次数 {} 尚未达到扩容阈值 {}，继续观察",
                    window_count, self.policy.escalation_threshold
                ),
            });
        }

        let current_tlength_us = self.format.bytes_to_micros(self.current_attr.tlength)?;
        let cap_us = self
            .policy
            .max_tlength_us
            .min(self.constraints.max_tlength_us)
            .min(self.server_limits.max_sink_latency_us);

        if self.attempts_used >= self.policy.max_renegotiation_attempts
            || current_tlength_us >= cap_us
        {
            self.record_action(RenegotiationAction::ExhaustedBudget);
            return Ok(RenegotiationDecision {
                action: RenegotiationAction::ExhaustedBudget,
                next_attr: None,
                window_underrun_count: window_count,
                attempt_index: self.attempts_used,
                changed_fields: BTreeSet::new(),
                reason: format!(
                    "欠载重协商已达上限（已重试 {} 次，当前目标延迟 {} 微秒，上限 {} 微秒）",
                    self.attempts_used, current_tlength_us, cap_us
                ),
            });
        }

        let next_target_us = ((current_tlength_us * u64::from(self.policy.step_up_num))
            .div_ceil(u64::from(self.policy.step_up_den)))
        .min(cap_us);

        let planned = plan_custom_buffer_attr(
            self.format,
            next_target_us,
            self.policy.periods_per_buffer,
            self.policy.headroom_ratio_percent,
            self.policy.prebuf_mode,
            self.flags,
            self.constraints,
        )?;

        if planned.attr.maxlength > self.server_limits.max_memblock_bytes {
            self.record_action(RenegotiationAction::ExhaustedBudget);
            return Ok(RenegotiationDecision {
                action: RenegotiationAction::ExhaustedBudget,
                next_attr: None,
                window_underrun_count: window_count,
                attempt_index: self.attempts_used,
                changed_fields: BTreeSet::new(),
                reason: format!(
                    "扩容后的最大缓冲上限 {} 字节超出服务端内存块上限 {} 字节",
                    planned.attr.maxlength, self.server_limits.max_memblock_bytes
                ),
            });
        }

        let changed_fields = Self::diff_fields(self.current_attr, planned.attr);
        self.current_attr = planned.attr;
        self.attempts_used += 1;
        self.last_renegotiation_ts_us = Some(timestamp_us);
        self.underrun_events.clear();
        self.record_action(RenegotiationAction::StepUpBuffer);

        Ok(RenegotiationDecision {
            action: RenegotiationAction::StepUpBuffer,
            next_attr: Some(planned.attr),
            window_underrun_count: window_count,
            attempt_index: self.attempts_used,
            changed_fields,
            reason: format!(
                "触发第 {} 次欠载扩容，目标延迟调整至 {} 微秒",
                self.attempts_used, planned.tlength_us
            ),
        })
    }

    pub fn evaluate_recovery(
        &mut self,
        now_us: u64,
    ) -> Result<RenegotiationDecision, PulseBufferError> {
        if let Some(prev) = self.last_event_ts_us
            && now_us < prev
        {
            return Err(PulseBufferError::new(
                PulseErrorCode::NonMonotonicTimestamp,
                format!(
                    "恢复评估时间戳 {} 微秒早于上一事件时间戳 {} 微秒",
                    now_us, prev
                ),
            ));
        }

        let last_activity = match (self.last_event_ts_us, self.last_renegotiation_ts_us) {
            (Some(a), Some(b)) => a.max(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => 0,
        };

        let baseline_us = self.format.bytes_to_micros(self.baseline_attr.tlength)?;
        let current_us = self.format.bytes_to_micros(self.current_attr.tlength)?;

        if current_us <= baseline_us {
            self.record_action(RenegotiationAction::ObserveOnly);
            return Ok(RenegotiationDecision {
                action: RenegotiationAction::ObserveOnly,
                next_attr: None,
                window_underrun_count: 0,
                attempt_index: self.attempts_used,
                changed_fields: BTreeSet::new(),
                reason: "当前缓冲长度已处于基线低延迟水平，无需回缩".to_string(),
            });
        }

        if now_us.saturating_sub(last_activity) < self.policy.stable_recovery_window_us {
            self.record_action(RenegotiationAction::HoldCooldown);
            return Ok(RenegotiationDecision {
                action: RenegotiationAction::HoldCooldown,
                next_attr: None,
                window_underrun_count: 0,
                attempt_index: self.attempts_used,
                changed_fields: BTreeSet::new(),
                reason: "无欠载稳定运行时长尚未达到回缩窗口，维持当前缓冲".to_string(),
            });
        }

        let candidate_us = ((current_us * u64::from(self.policy.step_down_num))
            / u64::from(self.policy.step_down_den))
        .max(baseline_us)
        .max(self.server_limits.min_sink_latency_us);

        let next_attr = if candidate_us <= baseline_us {
            self.baseline_attr
        } else {
            plan_custom_buffer_attr(
                self.format,
                candidate_us,
                self.policy.periods_per_buffer,
                self.policy.headroom_ratio_percent,
                self.policy.prebuf_mode,
                self.flags,
                self.constraints,
            )?
            .attr
        };

        let changed_fields = Self::diff_fields(self.current_attr, next_attr);
        self.current_attr = next_attr;
        self.last_renegotiation_ts_us = Some(now_us);
        self.attempts_used = self.attempts_used.saturating_sub(1);
        self.record_action(RenegotiationAction::StepDownBuffer);

        let new_us = self.format.bytes_to_micros(next_attr.tlength)?;
        Ok(RenegotiationDecision {
            action: RenegotiationAction::StepDownBuffer,
            next_attr: Some(next_attr),
            window_underrun_count: 0,
            attempt_index: self.attempts_used,
            changed_fields,
            reason: format!("长时间稳定无欠载，目标延迟回缩至 {} 微秒", new_us),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditCase {
    pub case_id: String,
    pub format: PulseStreamFormat,
    pub attr: PulseBufferAttr,
    pub flags: PulseStreamFlags,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditMatrixReport {
    pub passed_cases: Vec<String>,
    pub rejected_cases: BTreeMap<String, PulseBufferError>,
    pub valid_sample_rates_hz: BTreeSet<u32>,
    pub error_distribution: BTreeMap<PulseErrorCode, usize>,
}

pub fn audit_buffer_attr_matrix(
    cases: &[AuditCase],
    constraints: LowLatencyConstraints,
) -> Result<AuditMatrixReport, PulseBufferError> {
    constraints.validate()?;
    let mut passed_cases = Vec::new();
    let mut rejected_cases = BTreeMap::new();
    let mut valid_sample_rates_hz = BTreeSet::new();
    let mut error_distribution = BTreeMap::new();

    for case in cases {
        match validate_buffer_attr(case.format, case.attr, case.flags, constraints) {
            Ok(_) => {
                passed_cases.push(case.case_id.clone());
                valid_sample_rates_hz.insert(case.format.sample_rate_hz);
            }
            Err(err) => {
                let count = error_distribution.entry(err.code).or_insert(0);
                *count += 1;
                rejected_cases.insert(case.case_id.clone(), err);
            }
        }
    }

    Ok(AuditMatrixReport {
        passed_cases,
        rejected_cases,
        valid_sample_rates_hz,
        error_distribution,
    })
}

#[cfg(test)]
mod tests;
