use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const REF_TIME_PER_SECOND: u128 = 10_000_000;
const MAX_PERIOD_100NS: u64 = 10_000_000;
const DEFAULT_MAX_PROBE_ATTEMPTS: usize = 64;
const DEFAULT_HD_AUDIO_ALIGNMENT_BYTES: u32 = 128;

const HRESULT_S_OK: u32 = 0x0000_0000;
const HRESULT_S_FALSE: u32 = 0x0000_0001;
const HRESULT_AUDCLNT_E_DEVICE_INVALIDATED: u32 = 0x8889_0004;
const HRESULT_AUDCLNT_E_UNSUPPORTED_FORMAT: u32 = 0x8889_0008;
const HRESULT_AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED: u32 = 0x8889_000E;
const HRESULT_AUDCLNT_E_SERVICE_NOT_RUNNING: u32 = 0x8889_0010;
const HRESULT_AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED: u32 = 0x8889_0019;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiSampleFormat {
    Float32,
    Int32,
    Int24In32,
    Int24Packed,
}

impl WasapiSampleFormat {
    pub fn container_bits(self) -> u16 {
        match self {
            Self::Float32 | Self::Int32 | Self::Int24In32 => 32,
            Self::Int24Packed => 24,
        }
    }

    pub fn valid_bits(self) -> u16 {
        match self {
            Self::Float32 | Self::Int32 => 32,
            Self::Int24In32 | Self::Int24Packed => 24,
        }
    }

    pub fn bytes_per_sample(self) -> u32 {
        u32::from(self.container_bits() / 8)
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Float32 => "32 位浮点 (Float32)",
            Self::Int32 => "32 位整数 (Int32)",
            Self::Int24In32 => "24 位有效整数/32 位容器 (Int24In32)",
            Self::Int24Packed => "24 位紧凑整数 (Int24Packed)",
        }
    }

    pub fn default_fallback_order() -> [Self; 4] {
        [
            Self::Float32,
            Self::Int32,
            Self::Int24In32,
            Self::Int24Packed,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiRateFamily {
    Base48k,
    Base44k1,
    Custom,
}

impl WasapiRateFamily {
    pub fn classify(sample_rate_hz: u32) -> Self {
        if sample_rate_hz > 0 && sample_rate_hz.is_multiple_of(48_000) {
            Self::Base48k
        } else if sample_rate_hz > 0 && sample_rate_hz.is_multiple_of(44_100) {
            Self::Base44k1
        } else {
            Self::Custom
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Base48k => "48kHz 倍频族",
            Self::Base44k1 => "44.1kHz 倍频族",
            Self::Custom => "自定义采样率族",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WasapiWaveFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: WasapiSampleFormat,
    pub channel_mask: u32,
}

impl WasapiWaveFormat {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        format: WasapiSampleFormat,
    ) -> Result<Self, WasapiProbeError> {
        let candidate = Self {
            sample_rate_hz,
            channels,
            format,
            channel_mask: default_channel_mask(channels),
        };
        candidate.validate()?;
        Ok(candidate)
    }

    pub fn with_channel_mask(
        sample_rate_hz: u32,
        channels: u16,
        format: WasapiSampleFormat,
        channel_mask: u32,
    ) -> Result<Self, WasapiProbeError> {
        let candidate = Self {
            sample_rate_hz,
            channels,
            format,
            channel_mask,
        };
        candidate.validate()?;
        Ok(candidate)
    }

    pub fn validate(&self) -> Result<(), WasapiProbeError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(WasapiProbeError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(WasapiProbeError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.channel_mask != 0 && self.channel_mask.count_ones() != u32::from(self.channels) {
            return Err(WasapiProbeError::InvalidChannelMask {
                channels: self.channels,
                channel_mask: self.channel_mask,
            });
        }
        Ok(())
    }

    pub fn block_align_bytes(&self) -> Result<u32, WasapiProbeError> {
        self.validate()?;
        u32::from(self.channels)
            .checked_mul(self.format.bytes_per_sample())
            .ok_or(WasapiProbeError::ArithmeticOverflow {
                context: "计算音频块对齐字节数时发生溢出",
            })
    }

    pub fn avg_bytes_per_sec(&self) -> Result<u32, WasapiProbeError> {
        let block_align = self.block_align_bytes()?;
        self.sample_rate_hz
            .checked_mul(block_align)
            .ok_or(WasapiProbeError::ArithmeticOverflow {
                context: "计算每秒平均字节数时发生溢出",
            })
    }

    pub fn is_extensible_required(&self) -> bool {
        self.channels > 2
            || self.format.valid_bits() != self.format.container_bits()
            || matches!(
                self.format,
                WasapiSampleFormat::Int24In32
                    | WasapiSampleFormat::Int24Packed
                    | WasapiSampleFormat::Int32
            )
    }

    pub fn rate_family(&self) -> WasapiRateFamily {
        WasapiRateFamily::classify(self.sample_rate_hz)
    }
}

pub fn default_channel_mask(channels: u16) -> u32 {
    match channels {
        1 => 0x0000_0004,
        2 => 0x0000_0003,
        3 => 0x0000_0007,
        4 => 0x0000_0033,
        5 => 0x0000_0037,
        6 => 0x0000_003F,
        7 => 0x0000_013F,
        8 => 0x0000_063F,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsFormatSupportedResult {
    SupportedExact,
    SupportedClosestMatch(WasapiWaveFormat),
    UnsupportedFormat,
    DeviceInvalidated,
    ExclusiveModeNotAllowed,
    BufferSizeNotAligned,
    ServiceNotRunning,
}

impl IsFormatSupportedResult {
    pub fn hresult_code(self) -> u32 {
        match self {
            Self::SupportedExact => HRESULT_S_OK,
            Self::SupportedClosestMatch(_) => HRESULT_S_FALSE,
            Self::UnsupportedFormat => HRESULT_AUDCLNT_E_UNSUPPORTED_FORMAT,
            Self::DeviceInvalidated => HRESULT_AUDCLNT_E_DEVICE_INVALIDATED,
            Self::ExclusiveModeNotAllowed => HRESULT_AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED,
            Self::BufferSizeNotAligned => HRESULT_AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED,
            Self::ServiceNotRunning => HRESULT_AUDCLNT_E_SERVICE_NOT_RUNNING,
        }
    }

    pub fn is_fatal_abort(self) -> bool {
        matches!(
            self,
            Self::DeviceInvalidated | Self::ExclusiveModeNotAllowed | Self::ServiceNotRunning
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiProbePolicy {
    pub preferred_rate_hz: u32,
    pub preferred_format: WasapiSampleFormat,
    pub channels: u16,
    pub fallback_rates_hz: Vec<u32>,
    pub fallback_formats: Vec<WasapiSampleFormat>,
    pub rate_before_bit_depth: bool,
    pub allow_rate_family_switch: bool,
    pub allow_closest_match_in_exclusive: bool,
    pub strict_channel_count: bool,
    pub max_probe_attempts: usize,
}

impl WasapiProbePolicy {
    pub fn standard_exclusive(
        preferred_rate_hz: u32,
        preferred_format: WasapiSampleFormat,
        channels: u16,
    ) -> Result<Self, WasapiProbeError> {
        let policy = Self {
            preferred_rate_hz,
            preferred_format,
            channels,
            fallback_rates_hz: vec![192_000, 176_400, 96_000, 88_200, 48_000, 44_100],
            fallback_formats: WasapiSampleFormat::default_fallback_order().to_vec(),
            rate_before_bit_depth: false,
            allow_rate_family_switch: true,
            allow_closest_match_in_exclusive: false,
            strict_channel_count: true,
            max_probe_attempts: DEFAULT_MAX_PROBE_ATTEMPTS,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), WasapiProbeError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.preferred_rate_hz) {
            return Err(WasapiProbeError::InvalidSampleRate {
                sample_rate_hz: self.preferred_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(WasapiProbeError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.max_probe_attempts == 0 {
            return Err(WasapiProbeError::InvalidPolicy {
                reason: "最大探测次数必须大于 0",
            });
        }
        for &rate in &self.fallback_rates_hz {
            if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate) {
                return Err(WasapiProbeError::InvalidSampleRate {
                    sample_rate_hz: rate,
                });
            }
        }
        Ok(())
    }

    pub fn build_probe_plan(&self) -> Result<Vec<WasapiWaveFormat>, WasapiProbeError> {
        self.validate()?;
        let preferred_family = WasapiRateFamily::classify(self.preferred_rate_hz);
        let mut rates = Vec::new();
        let mut seen_rates = BTreeSet::new();
        if seen_rates.insert(self.preferred_rate_hz) {
            rates.push(self.preferred_rate_hz);
        }
        for &rate in &self.fallback_rates_hz {
            let family = WasapiRateFamily::classify(rate);
            if !self.allow_rate_family_switch
                && preferred_family != WasapiRateFamily::Custom
                && family != preferred_family
            {
                continue;
            }
            if seen_rates.insert(rate) {
                rates.push(rate);
            }
        }

        let mut formats = Vec::new();
        let mut seen_formats = BTreeSet::new();
        if seen_formats.insert(self.preferred_format) {
            formats.push(self.preferred_format);
        }
        for &fmt_kind in &self.fallback_formats {
            if seen_formats.insert(fmt_kind) {
                formats.push(fmt_kind);
            }
        }

        let mut plan = Vec::new();
        let mut seen_candidates = BTreeSet::new();
        if self.rate_before_bit_depth {
            for &fmt_kind in &formats {
                for &rate in &rates {
                    let candidate = WasapiWaveFormat::new(rate, self.channels, fmt_kind)?;
                    if seen_candidates.insert(candidate) {
                        plan.push(candidate);
                    }
                }
            }
        } else {
            for &rate in &rates {
                for &fmt_kind in &formats {
                    let candidate = WasapiWaveFormat::new(rate, self.channels, fmt_kind)?;
                    if seen_candidates.insert(candidate) {
                        plan.push(candidate);
                    }
                }
            }
        }

        if plan.len() > self.max_probe_attempts {
            plan.truncate(self.max_probe_attempts);
        }
        Ok(plan)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasapiPeriodSpec {
    pub default_period_100ns: u64,
    pub minimum_period_100ns: u64,
    pub requested_period_100ns: u64,
    pub hardware_alignment_bytes: u32,
}

impl WasapiPeriodSpec {
    pub fn new(
        default_period_100ns: u64,
        minimum_period_100ns: u64,
        requested_period_100ns: u64,
        hardware_alignment_bytes: u32,
    ) -> Result<Self, WasapiProbeError> {
        let spec = Self {
            default_period_100ns,
            minimum_period_100ns,
            requested_period_100ns,
            hardware_alignment_bytes,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn hd_audio_default(requested_period_100ns: u64) -> Result<Self, WasapiProbeError> {
        Self::new(
            100_000,
            30_000,
            requested_period_100ns,
            DEFAULT_HD_AUDIO_ALIGNMENT_BYTES,
        )
    }

    pub fn validate(&self) -> Result<(), WasapiProbeError> {
        if self.minimum_period_100ns == 0 || self.minimum_period_100ns > MAX_PERIOD_100NS {
            return Err(WasapiProbeError::InvalidPeriod {
                reason: "设备最小周期必须在 1 到 10000000 (100ns 单位) 之间",
            });
        }
        if self.default_period_100ns < self.minimum_period_100ns
            || self.default_period_100ns > MAX_PERIOD_100NS
        {
            return Err(WasapiProbeError::InvalidPeriod {
                reason: "设备默认周期不能小于最小周期且不能超过 1 秒",
            });
        }
        if self.requested_period_100ns == 0 || self.requested_period_100ns > MAX_PERIOD_100NS {
            return Err(WasapiProbeError::InvalidPeriod {
                reason: "请求周期必须在 1 到 10000000 (100ns 单位) 之间",
            });
        }
        if self.hardware_alignment_bytes == 0 {
            return Err(WasapiProbeError::InvalidPeriod {
                reason: "硬件 DMA 字节对齐粒度必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasapiPeriodAlignment {
    pub clamped_period_100ns: u64,
    pub raw_frames: u32,
    pub aligned_frames: u32,
    pub frame_quantum: u32,
    pub block_align_bytes: u32,
    pub buffer_bytes: u32,
    pub aligned_period_100ns: u64,
    pub single_buffer_us: u64,
    pub double_buffer_latency_us: u64,
    pub requires_realign: bool,
}

pub fn compute_period_alignment(
    format: WasapiWaveFormat,
    spec: WasapiPeriodSpec,
) -> Result<WasapiPeriodAlignment, WasapiProbeError> {
    spec.validate()?;
    let block_align_bytes = format.block_align_bytes()?;
    let clamped_period_100ns = spec.requested_period_100ns.max(spec.minimum_period_100ns);

    let raw_frames_u128 = u128::from(format.sample_rate_hz)
        .checked_mul(u128::from(clamped_period_100ns))
        .ok_or(WasapiProbeError::ArithmeticOverflow {
            context: "计算原始缓冲帧数时发生溢出",
        })?
        .div_ceil(REF_TIME_PER_SECOND);
    let raw_frames_u128 = raw_frames_u128.max(1);
    let raw_frames =
        u32::try_from(raw_frames_u128).map_err(|_| WasapiProbeError::ArithmeticOverflow {
            context: "原始缓冲帧数超出 32 位无符号整数范围",
        })?;

    let g = gcd_u32(block_align_bytes, spec.hardware_alignment_bytes);
    let frame_quantum = spec.hardware_alignment_bytes / g;

    let remainder = raw_frames % frame_quantum;
    let aligned_frames = if remainder == 0 {
        raw_frames
    } else {
        let delta = frame_quantum - remainder;
        raw_frames
            .checked_add(delta)
            .ok_or(WasapiProbeError::ArithmeticOverflow {
                context: "对齐缓冲帧数时发生溢出",
            })?
    };

    let buffer_bytes = aligned_frames.checked_mul(block_align_bytes).ok_or(
        WasapiProbeError::ArithmeticOverflow {
            context: "计算对齐缓冲字节数时发生溢出",
        },
    )?;

    let aligned_period_u128 = u128::from(aligned_frames)
        .checked_mul(REF_TIME_PER_SECOND)
        .ok_or(WasapiProbeError::ArithmeticOverflow {
            context: "回算对齐周期时发生溢出",
        })?
        .div_ceil(u128::from(format.sample_rate_hz));
    let aligned_period_100ns =
        u64::try_from(aligned_period_u128).map_err(|_| WasapiProbeError::ArithmeticOverflow {
            context: "对齐周期超出 64 位无符号整数范围",
        })?;

    let single_buffer_us = aligned_period_100ns.div_ceil(10);
    let double_buffer_latency_us =
        single_buffer_us
            .checked_mul(2)
            .ok_or(WasapiProbeError::ArithmeticOverflow {
                context: "计算双缓冲延迟时发生溢出",
            })?;

    Ok(WasapiPeriodAlignment {
        clamped_period_100ns,
        raw_frames,
        aligned_frames,
        frame_quantum,
        block_align_bytes,
        buffer_bytes,
        aligned_period_100ns,
        single_buffer_us,
        double_buffer_latency_us,
        requires_realign: aligned_frames != raw_frames,
    })
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasapiProbeAttempt {
    pub index: usize,
    pub candidate: WasapiWaveFormat,
    pub result: IsFormatSupportedResult,
    pub accepted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiProbeOutcome {
    pub selected_format: WasapiWaveFormat,
    pub used_fallback_rate: bool,
    pub used_fallback_format: bool,
    pub used_closest_match: bool,
    pub realign_triggered: bool,
    pub alignment: WasapiPeriodAlignment,
    pub attempts: Vec<WasapiProbeAttempt>,
    pub attempts_by_format: BTreeMap<WasapiSampleFormat, usize>,
    pub attempts_by_rate: BTreeMap<u32, usize>,
}

pub fn probe_exclusive_format<F>(
    policy: &WasapiProbePolicy,
    period_spec: WasapiPeriodSpec,
    mut probe_fn: F,
) -> Result<WasapiProbeOutcome, WasapiProbeError>
where
    F: FnMut(WasapiWaveFormat) -> IsFormatSupportedResult,
{
    let plan = policy.build_probe_plan()?;
    let mut attempts = Vec::new();
    let mut attempts_by_format: BTreeMap<WasapiSampleFormat, usize> = BTreeMap::new();
    let mut attempts_by_rate: BTreeMap<u32, usize> = BTreeMap::new();

    for (index, candidate) in plan.into_iter().enumerate() {
        let result = probe_fn(candidate);
        *attempts_by_format.entry(candidate.format).or_insert(0) += 1;
        *attempts_by_rate
            .entry(candidate.sample_rate_hz)
            .or_insert(0) += 1;

        match result {
            IsFormatSupportedResult::SupportedExact => {
                let alignment = compute_period_alignment(candidate, period_spec)?;
                let realign = alignment.requires_realign;
                attempts.push(WasapiProbeAttempt {
                    index,
                    candidate,
                    result,
                    accepted: true,
                });
                return Ok(WasapiProbeOutcome {
                    selected_format: candidate,
                    used_fallback_rate: candidate.sample_rate_hz != policy.preferred_rate_hz,
                    used_fallback_format: candidate.format != policy.preferred_format,
                    used_closest_match: false,
                    realign_triggered: realign,
                    alignment,
                    attempts,
                    attempts_by_format,
                    attempts_by_rate,
                });
            }
            IsFormatSupportedResult::SupportedClosestMatch(suggested) => {
                let channel_ok =
                    !policy.strict_channel_count || suggested.channels == policy.channels;
                if policy.allow_closest_match_in_exclusive
                    && channel_ok
                    && suggested.validate().is_ok()
                {
                    let alignment = compute_period_alignment(suggested, period_spec)?;
                    let realign = alignment.requires_realign;
                    attempts.push(WasapiProbeAttempt {
                        index,
                        candidate,
                        result,
                        accepted: true,
                    });
                    return Ok(WasapiProbeOutcome {
                        selected_format: suggested,
                        used_fallback_rate: suggested.sample_rate_hz != policy.preferred_rate_hz,
                        used_fallback_format: suggested.format != policy.preferred_format,
                        used_closest_match: true,
                        realign_triggered: realign,
                        alignment,
                        attempts,
                        attempts_by_format,
                        attempts_by_rate,
                    });
                }
                attempts.push(WasapiProbeAttempt {
                    index,
                    candidate,
                    result,
                    accepted: false,
                });
            }
            IsFormatSupportedResult::BufferSizeNotAligned => {
                let alignment = compute_period_alignment(candidate, period_spec)?;
                attempts.push(WasapiProbeAttempt {
                    index,
                    candidate,
                    result,
                    accepted: true,
                });
                return Ok(WasapiProbeOutcome {
                    selected_format: candidate,
                    used_fallback_rate: candidate.sample_rate_hz != policy.preferred_rate_hz,
                    used_fallback_format: candidate.format != policy.preferred_format,
                    used_closest_match: false,
                    realign_triggered: true,
                    alignment,
                    attempts,
                    attempts_by_format,
                    attempts_by_rate,
                });
            }
            IsFormatSupportedResult::UnsupportedFormat => {
                attempts.push(WasapiProbeAttempt {
                    index,
                    candidate,
                    result,
                    accepted: false,
                });
            }
            IsFormatSupportedResult::DeviceInvalidated
            | IsFormatSupportedResult::ExclusiveModeNotAllowed
            | IsFormatSupportedResult::ServiceNotRunning => {
                attempts.push(WasapiProbeAttempt {
                    index,
                    candidate,
                    result,
                    accepted: false,
                });
                return Err(WasapiProbeError::ProbeAborted {
                    hresult: result.hresult_code(),
                    reason: abort_reason_zh(result),
                });
            }
        }
    }

    Err(WasapiProbeError::NoSupportedFormat {
        attempts: attempts.len(),
    })
}

fn abort_reason_zh(result: IsFormatSupportedResult) -> &'static str {
    match result {
        IsFormatSupportedResult::DeviceInvalidated => "音频设备已失效或被拔出",
        IsFormatSupportedResult::ExclusiveModeNotAllowed => "系统策略或驱动禁止独占模式",
        IsFormatSupportedResult::ServiceNotRunning => "Windows 音频服务未运行",
        _ => "探测过程出现不可恢复错误",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiProbeError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidChannelCount { channels: u16 },
    InvalidChannelMask { channels: u16, channel_mask: u32 },
    InvalidPolicy { reason: &'static str },
    InvalidPeriod { reason: &'static str },
    ArithmeticOverflow { context: &'static str },
    ProbeAborted { hresult: u32, reason: &'static str },
    NoSupportedFormat { attempts: usize },
}

impl fmt::Display for WasapiProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "无效采样率 {sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效声道数 {channels}，允许范围为 1..={MAX_CHANNELS}")
            }
            Self::InvalidChannelMask {
                channels,
                channel_mask,
            } => {
                write!(
                    f,
                    "声道掩码 0x{channel_mask:08X} 与声道数 {channels} 不匹配"
                )
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "探测策略无效：{reason}")
            }
            Self::InvalidPeriod { reason } => {
                write!(f, "周期对齐参数无效：{reason}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::ProbeAborted { hresult, reason } => {
                write!(f, "独占模式格式探测中止 (0x{hresult:08X})：{reason}")
            }
            Self::NoSupportedFormat { attempts } => {
                write!(
                    f,
                    "已完成 {attempts} 次格式探测，未找到设备支持的独占模式格式"
                )
            }
        }
    }
}

impl std::error::Error for WasapiProbeError {}

#[cfg(test)]
mod tests;
