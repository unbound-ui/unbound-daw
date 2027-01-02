use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const USEC_PER_SEC: u64 = 1_000_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u8 = 1;
const MAX_CHANNELS: u8 = 32;
const MIN_SINK_LATENCY_USEC: u64 = 250;
const MAX_SINK_LATENCY_USEC: u64 = 2_000_000;
const MAX_BUFFER_BYTES: u32 = 64 * 1024 * 1024;
const MAX_RESAMPLE_RATIO_MILLI: u32 = 8_000;
const RATIO_SCALE_MILLI: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PulseAudioSampleFormat {
    U8,
    S16Le,
    S24Le,
    S32Le,
    F32Le,
}

impl PulseAudioSampleFormat {
    pub fn bytes_per_sample(self) -> u8 {
        match self {
            Self::U8 => 1,
            Self::S16Le => 2,
            Self::S24Le => 3,
            Self::S32Le | Self::F32Le => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::S16Le => "s16le",
            Self::S24Le => "s24le",
            Self::S32Le => "s32le",
            Self::F32Le => "f32le",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackfillPolicy {
    StrictPrebuf,
    LowLatencyBurst,
    UnderrunGuard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseAudioLatencyAttr {
    pub maxlength_bytes: u32,
    pub tlength_bytes: u32,
    pub prebuf_bytes: u32,
    pub minreq_bytes: u32,
    pub reported_sink_latency_usec: u64,
    pub configured_latency_usec: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseAudioNegotiationRequest {
    pub requested_rate_hz: u32,
    pub channels: u8,
    pub sample_format: PulseAudioSampleFormat,
    pub attr: PulseAudioLatencyAttr,
    pub backfill_policy: BackfillPolicy,
    pub supported_rates_hz: BTreeSet<u32>,
    pub default_rate_hz: u32,
    pub alt_rate_hz: Option<u32>,
    pub max_latency_overhead_usec: u64,
    pub max_resample_ratio_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseAudioNegotiationReport {
    pub negotiated_rate_hz: u32,
    pub used_fallback_rate: bool,
    pub requires_resample: bool,
    pub resample_ratio_milli: u32,
    pub frame_bytes: u32,
    pub bytes_per_sec: u64,
    pub maxlength_usec: u64,
    pub tlength_usec: u64,
    pub prebuf_usec: u64,
    pub minreq_usec: u64,
    pub effective_latency_usec: u64,
    pub backfill_threshold_bytes: u32,
    pub backfill_threshold_usec: u64,
    pub safety_margin_usec: u64,
    pub drift_usec: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseAudioSinkSpecAudit {
    pub total_candidates: usize,
    pub valid_candidates: usize,
    pub invalid_candidates: usize,
    pub errors_by_name: BTreeMap<String, PulseAudioLatencyError>,
    pub accepted_rates_hz: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PulseAudioLatencyError {
    InvalidChannelCount(u8),
    InvalidSampleRate {
        field: &'static str,
        rate_hz: u32,
    },
    EmptySupportedRates,
    NoCompatibleSampleRate {
        requested_rate_hz: u32,
    },
    ResampleRatioExceeded {
        actual_milli: u32,
        limit_milli: u32,
    },
    InvalidResampleLimit(u32),
    ZeroBufferField(&'static str),
    BufferExceedsLimit {
        field: &'static str,
        bytes: u32,
        limit: u32,
    },
    UnalignedBufferField {
        field: &'static str,
        bytes: u32,
        frame_bytes: u32,
    },
    InvalidBufferOrder {
        detail: &'static str,
    },
    InvalidSinkLatencyUsec {
        field: &'static str,
        usec: u64,
    },
    LatencyOverheadExceeded {
        drift_usec: u64,
        limit_usec: u64,
    },
    BackfillThresholdViolation {
        prebuf_bytes: u32,
        required_bytes: u32,
    },
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for PulseAudioLatencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelCount(ch) => {
                write!(
                    f,
                    "声道数无效：{ch}，允许范围为 {MIN_CHANNELS}..={MAX_CHANNELS}"
                )
            }
            Self::InvalidSampleRate { field, rate_hz } => {
                write!(
                    f,
                    "采样率字段“{field}”超出允许范围：{rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::EmptySupportedRates => {
                write!(f, "接收器支持的采样率集合不能为空")
            }
            Self::NoCompatibleSampleRate { requested_rate_hz } => {
                write!(
                    f,
                    "无法为请求采样率 {requested_rate_hz} Hz 协商出兼容的接收器采样率"
                )
            }
            Self::ResampleRatioExceeded {
                actual_milli,
                limit_milli,
            } => {
                write!(
                    f,
                    "重采样倍率超出上限：实际 {actual_milli}‰，允许上限 {limit_milli}‰"
                )
            }
            Self::InvalidResampleLimit(limit_milli) => {
                write!(
                    f,
                    "重采样倍率上限无效：{limit_milli}‰，允许范围为 {RATIO_SCALE_MILLI}..={MAX_RESAMPLE_RATIO_MILLI}‰"
                )
            }
            Self::ZeroBufferField(field) => {
                write!(f, "缓冲属性字段“{field}”必须大于零")
            }
            Self::BufferExceedsLimit {
                field,
                bytes,
                limit,
            } => {
                write!(
                    f,
                    "缓冲属性字段“{field}”超出上限：{bytes} 字节 > {limit} 字节"
                )
            }
            Self::UnalignedBufferField {
                field,
                bytes,
                frame_bytes,
            } => {
                write!(
                    f,
                    "缓冲属性字段“{field}”未按帧大小对齐：{bytes} 字节不是 {frame_bytes} 字节的整数倍"
                )
            }
            Self::InvalidBufferOrder { detail } => {
                write!(f, "缓冲属性大小关系非法：{detail}")
            }
            Self::InvalidSinkLatencyUsec { field, usec } => {
                write!(
                    f,
                    "接收器延迟字段“{field}”超出允许范围：{usec} 微秒，允许范围为 {MIN_SINK_LATENCY_USEC}..={MAX_SINK_LATENCY_USEC} 微秒"
                )
            }
            Self::LatencyOverheadExceeded {
                drift_usec,
                limit_usec,
            } => {
                write!(
                    f,
                    "配置延迟与实际接收器延迟偏差超出上限：{drift_usec} 微秒 > {limit_usec} 微秒"
                )
            }
            Self::BackfillThresholdViolation {
                prebuf_bytes,
                required_bytes,
            } => {
                write!(
                    f,
                    "缓冲回填阈值不足：prebuf 为 {prebuf_bytes} 字节，当前策略至少需要 {required_bytes} 字节"
                )
            }
            Self::ArithmeticOverflow(op) => {
                write!(f, "延迟或缓冲换算发生算术溢出：{op}")
            }
        }
    }
}

impl std::error::Error for PulseAudioLatencyError {}

pub fn frame_bytes(
    channels: u8,
    sample_format: PulseAudioSampleFormat,
) -> Result<u32, PulseAudioLatencyError> {
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&channels) {
        return Err(PulseAudioLatencyError::InvalidChannelCount(channels));
    }
    let sample_bytes = u32::from(sample_format.bytes_per_sample());
    u32::from(channels)
        .checked_mul(sample_bytes)
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("计算每帧字节数"))
}

pub fn bytes_to_usec(
    bytes: u64,
    sample_rate_hz: u32,
    frame_size: u32,
) -> Result<u64, PulseAudioLatencyError> {
    validate_rate_field("sample_rate_hz", sample_rate_hz)?;
    if frame_size == 0 {
        return Err(PulseAudioLatencyError::ZeroBufferField("frame_bytes"));
    }
    let bytes_per_sec = u64::from(sample_rate_hz)
        .checked_mul(u64::from(frame_size))
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("计算每秒字节数"))?;
    let numerator = u128::from(bytes)
        .checked_mul(u128::from(USEC_PER_SEC))
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("字节转微秒分子"))?;
    let usec = numerator
        .checked_div(u128::from(bytes_per_sec))
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("字节转微秒除法"))?;
    u64::try_from(usec).map_err(|_| PulseAudioLatencyError::ArithmeticOverflow("字节转微秒结果"))
}

pub fn usec_to_bytes_aligned(
    usec: u64,
    sample_rate_hz: u32,
    frame_size: u32,
) -> Result<u32, PulseAudioLatencyError> {
    validate_rate_field("sample_rate_hz", sample_rate_hz)?;
    if frame_size == 0 {
        return Err(PulseAudioLatencyError::ZeroBufferField("frame_bytes"));
    }
    let frames_num = u128::from(usec)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("微秒转帧数分子"))?;
    let frames = frames_num
        .checked_add(u128::from(USEC_PER_SEC) - 1)
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("微秒转帧数取整"))?
        / u128::from(USEC_PER_SEC);
    let total_bytes = frames
        .checked_mul(u128::from(frame_size))
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("帧数转字节数"))?;
    let bytes = u32::try_from(total_bytes)
        .map_err(|_| PulseAudioLatencyError::ArithmeticOverflow("微秒转字节数结果"))?;
    if bytes > MAX_BUFFER_BYTES {
        return Err(PulseAudioLatencyError::BufferExceedsLimit {
            field: "aligned_bytes",
            bytes,
            limit: MAX_BUFFER_BYTES,
        });
    }
    Ok(bytes)
}

pub fn negotiate_sample_rate(
    requested_rate_hz: u32,
    default_rate_hz: u32,
    alt_rate_hz: Option<u32>,
    supported_rates_hz: &BTreeSet<u32>,
    max_resample_ratio_milli: u32,
) -> Result<(u32, bool, bool, u32), PulseAudioLatencyError> {
    validate_rate_field("requested_rate_hz", requested_rate_hz)?;
    validate_rate_field("default_rate_hz", default_rate_hz)?;
    if let Some(alt) = alt_rate_hz {
        validate_rate_field("alt_rate_hz", alt)?;
    }
    if supported_rates_hz.is_empty() {
        return Err(PulseAudioLatencyError::EmptySupportedRates);
    }
    for &rate in supported_rates_hz {
        validate_rate_field("supported_rates_hz", rate)?;
    }
    let limit = u64::from(max_resample_ratio_milli);
    if !(RATIO_SCALE_MILLI..=u64::from(MAX_RESAMPLE_RATIO_MILLI)).contains(&limit) {
        return Err(PulseAudioLatencyError::InvalidResampleLimit(
            max_resample_ratio_milli,
        ));
    }

    let (chosen_rate, used_fallback) = if supported_rates_hz.contains(&requested_rate_hz) {
        (requested_rate_hz, false)
    } else if let Some(alt) = alt_rate_hz {
        if supported_rates_hz.contains(&alt) {
            (alt, true)
        } else if supported_rates_hz.contains(&default_rate_hz) {
            (default_rate_hz, true)
        } else {
            return Err(PulseAudioLatencyError::NoCompatibleSampleRate { requested_rate_hz });
        }
    } else if supported_rates_hz.contains(&default_rate_hz) {
        (default_rate_hz, true)
    } else {
        return Err(PulseAudioLatencyError::NoCompatibleSampleRate { requested_rate_hz });
    };

    let requires_resample = chosen_rate != requested_rate_hz;
    let ratio_milli = compute_resample_ratio_milli(requested_rate_hz, chosen_rate)?;
    if u64::from(ratio_milli) > limit {
        return Err(PulseAudioLatencyError::ResampleRatioExceeded {
            actual_milli: ratio_milli,
            limit_milli: max_resample_ratio_milli,
        });
    }

    Ok((chosen_rate, used_fallback, requires_resample, ratio_milli))
}

pub fn recommended_backfill_bytes(
    policy: BackfillPolicy,
    tlength_bytes: u32,
    minreq_bytes: u32,
    frame_size: u32,
) -> Result<u32, PulseAudioLatencyError> {
    if frame_size == 0 {
        return Err(PulseAudioLatencyError::ZeroBufferField("frame_bytes"));
    }
    if tlength_bytes == 0 {
        return Err(PulseAudioLatencyError::ZeroBufferField("tlength_bytes"));
    }
    if minreq_bytes == 0 {
        return Err(PulseAudioLatencyError::ZeroBufferField("minreq_bytes"));
    }
    let raw =
        match policy {
            BackfillPolicy::StrictPrebuf => tlength_bytes,
            BackfillPolicy::LowLatencyBurst => {
                minreq_bytes
                    .checked_mul(2)
                    .ok_or(PulseAudioLatencyError::ArithmeticOverflow(
                        "计算低延迟回填阈值",
                    ))?
            }
            BackfillPolicy::UnderrunGuard => {
                let half = tlength_bytes / 2;
                let triple_minreq = minreq_bytes.checked_mul(3).ok_or(
                    PulseAudioLatencyError::ArithmeticOverflow("计算防欠载回填阈值"),
                )?;
                half.max(triple_minreq)
            }
        };
    let capped = raw.min(tlength_bytes);
    let aligned = align_up_to_frame(capped, frame_size)?;
    Ok(aligned.min(tlength_bytes))
}

pub fn validate_pulseaudio_sink_latency(
    req: &PulseAudioNegotiationRequest,
) -> Result<PulseAudioNegotiationReport, PulseAudioLatencyError> {
    let frame_size = frame_bytes(req.channels, req.sample_format)?;
    let (negotiated_rate_hz, used_fallback_rate, requires_resample, resample_ratio_milli) =
        negotiate_sample_rate(
            req.requested_rate_hz,
            req.default_rate_hz,
            req.alt_rate_hz,
            &req.supported_rates_hz,
            req.max_resample_ratio_milli,
        )?;

    let attr = &req.attr;
    validate_buffer_field("maxlength_bytes", attr.maxlength_bytes, frame_size)?;
    validate_buffer_field("tlength_bytes", attr.tlength_bytes, frame_size)?;
    validate_buffer_field("prebuf_bytes", attr.prebuf_bytes, frame_size)?;
    validate_buffer_field("minreq_bytes", attr.minreq_bytes, frame_size)?;

    if attr.minreq_bytes > attr.tlength_bytes {
        return Err(PulseAudioLatencyError::InvalidBufferOrder {
            detail: "minreq_bytes 不得大于 tlength_bytes",
        });
    }
    if attr.prebuf_bytes > attr.tlength_bytes {
        return Err(PulseAudioLatencyError::InvalidBufferOrder {
            detail: "prebuf_bytes 不得大于 tlength_bytes",
        });
    }
    if attr.tlength_bytes > attr.maxlength_bytes {
        return Err(PulseAudioLatencyError::InvalidBufferOrder {
            detail: "tlength_bytes 不得大于 maxlength_bytes",
        });
    }

    validate_sink_latency_field(
        "reported_sink_latency_usec",
        attr.reported_sink_latency_usec,
    )?;
    validate_sink_latency_field("configured_latency_usec", attr.configured_latency_usec)?;

    let backfill_threshold_bytes = recommended_backfill_bytes(
        req.backfill_policy,
        attr.tlength_bytes,
        attr.minreq_bytes,
        frame_size,
    )?;
    if attr.prebuf_bytes < backfill_threshold_bytes {
        return Err(PulseAudioLatencyError::BackfillThresholdViolation {
            prebuf_bytes: attr.prebuf_bytes,
            required_bytes: backfill_threshold_bytes,
        });
    }

    let bytes_per_sec = u64::from(negotiated_rate_hz)
        .checked_mul(u64::from(frame_size))
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("计算每秒字节数"))?;
    let maxlength_usec = bytes_to_usec(
        u64::from(attr.maxlength_bytes),
        negotiated_rate_hz,
        frame_size,
    )?;
    let tlength_usec = bytes_to_usec(
        u64::from(attr.tlength_bytes),
        negotiated_rate_hz,
        frame_size,
    )?;
    let prebuf_usec = bytes_to_usec(u64::from(attr.prebuf_bytes), negotiated_rate_hz, frame_size)?;
    let minreq_usec = bytes_to_usec(u64::from(attr.minreq_bytes), negotiated_rate_hz, frame_size)?;
    let backfill_threshold_usec = bytes_to_usec(
        u64::from(backfill_threshold_bytes),
        negotiated_rate_hz,
        frame_size,
    )?;

    let effective_latency_usec = attr.reported_sink_latency_usec.max(tlength_usec);
    let drift_usec = attr
        .configured_latency_usec
        .abs_diff(attr.reported_sink_latency_usec);
    if drift_usec > req.max_latency_overhead_usec {
        return Err(PulseAudioLatencyError::LatencyOverheadExceeded {
            drift_usec,
            limit_usec: req.max_latency_overhead_usec,
        });
    }

    let safety_margin_usec = prebuf_usec.saturating_sub(minreq_usec);

    Ok(PulseAudioNegotiationReport {
        negotiated_rate_hz,
        used_fallback_rate,
        requires_resample,
        resample_ratio_milli,
        frame_bytes: frame_size,
        bytes_per_sec,
        maxlength_usec,
        tlength_usec,
        prebuf_usec,
        minreq_usec,
        effective_latency_usec,
        backfill_threshold_bytes,
        backfill_threshold_usec,
        safety_margin_usec,
        drift_usec,
    })
}

pub fn audit_pulseaudio_candidates(
    candidates: &BTreeMap<String, PulseAudioNegotiationRequest>,
) -> PulseAudioSinkSpecAudit {
    let mut valid_candidates = 0usize;
    let mut errors_by_name = BTreeMap::new();
    let mut accepted_rates_hz = BTreeSet::new();

    for (name, req) in candidates {
        match validate_pulseaudio_sink_latency(req) {
            Ok(report) => {
                valid_candidates += 1;
                accepted_rates_hz.insert(report.negotiated_rate_hz);
            }
            Err(err) => {
                errors_by_name.insert(name.clone(), err);
            }
        }
    }

    PulseAudioSinkSpecAudit {
        total_candidates: candidates.len(),
        valid_candidates,
        invalid_candidates: errors_by_name.len(),
        errors_by_name,
        accepted_rates_hz,
    }
}

fn validate_rate_field(field: &'static str, rate_hz: u32) -> Result<(), PulseAudioLatencyError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(PulseAudioLatencyError::InvalidSampleRate { field, rate_hz });
    }
    Ok(())
}

fn validate_buffer_field(
    field: &'static str,
    bytes: u32,
    frame_size: u32,
) -> Result<(), PulseAudioLatencyError> {
    if bytes == 0 {
        return Err(PulseAudioLatencyError::ZeroBufferField(field));
    }
    if bytes > MAX_BUFFER_BYTES {
        return Err(PulseAudioLatencyError::BufferExceedsLimit {
            field,
            bytes,
            limit: MAX_BUFFER_BYTES,
        });
    }
    if bytes % frame_size != 0 {
        return Err(PulseAudioLatencyError::UnalignedBufferField {
            field,
            bytes,
            frame_bytes: frame_size,
        });
    }
    Ok(())
}

fn validate_sink_latency_field(
    field: &'static str,
    usec: u64,
) -> Result<(), PulseAudioLatencyError> {
    if !(MIN_SINK_LATENCY_USEC..=MAX_SINK_LATENCY_USEC).contains(&usec) {
        return Err(PulseAudioLatencyError::InvalidSinkLatencyUsec { field, usec });
    }
    Ok(())
}

fn compute_resample_ratio_milli(
    requested_rate_hz: u32,
    chosen_rate_hz: u32,
) -> Result<u32, PulseAudioLatencyError> {
    let high = u64::from(requested_rate_hz.max(chosen_rate_hz));
    let low = u64::from(requested_rate_hz.min(chosen_rate_hz));
    let scaled = high
        .checked_mul(RATIO_SCALE_MILLI)
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("计算重采样倍率"))?;
    let rounded = scaled
        .checked_add(low - 1)
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow(
            "重采样倍率向上取整",
        ))?
        / low;
    u32::try_from(rounded).map_err(|_| PulseAudioLatencyError::ArithmeticOverflow("重采样倍率结果"))
}

fn align_up_to_frame(bytes: u32, frame_size: u32) -> Result<u32, PulseAudioLatencyError> {
    let rem = bytes % frame_size;
    if rem == 0 {
        return Ok(bytes);
    }
    bytes
        .checked_add(frame_size - rem)
        .ok_or(PulseAudioLatencyError::ArithmeticOverflow("缓冲字节帧对齐"))
}

#[cfg(test)]
mod tests;
