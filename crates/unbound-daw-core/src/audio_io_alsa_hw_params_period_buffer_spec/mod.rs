use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaStreamDirection {
    Playback,
    Capture,
    Duplex,
}

impl AlsaStreamDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Playback => "播放",
            Self::Capture => "采集",
            Self::Duplex => "全双工",
        }
    }

    pub fn latency_period_multiplier(self) -> f64 {
        match self {
            Self::Playback | Self::Capture => 1.0,
            Self::Duplex => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaAccessMode {
    MmapInterleaved,
    MmapNonInterleaved,
    RwInterleaved,
    RwNonInterleaved,
}

impl AlsaAccessMode {
    pub fn is_mmap(self) -> bool {
        matches!(self, Self::MmapInterleaved | Self::MmapNonInterleaved)
    }

    pub fn is_interleaved(self) -> bool {
        matches!(self, Self::MmapInterleaved | Self::RwInterleaved)
    }

    pub fn alsa_name(self) -> &'static str {
        match self {
            Self::MmapInterleaved => "MMAP_INTERLEAVED",
            Self::MmapNonInterleaved => "MMAP_NONINTERLEAVED",
            Self::RwInterleaved => "RW_INTERLEAVED",
            Self::RwNonInterleaved => "RW_NONINTERLEAVED",
        }
    }

    pub fn preference_order(prefer_mmap: bool, prefer_non_interleaved: bool) -> [Self; 4] {
        match (prefer_mmap, prefer_non_interleaved) {
            (true, true) => [
                Self::MmapNonInterleaved,
                Self::MmapInterleaved,
                Self::RwNonInterleaved,
                Self::RwInterleaved,
            ],
            (true, false) => [
                Self::MmapInterleaved,
                Self::MmapNonInterleaved,
                Self::RwInterleaved,
                Self::RwNonInterleaved,
            ],
            (false, true) => [
                Self::RwNonInterleaved,
                Self::MmapNonInterleaved,
                Self::RwInterleaved,
                Self::MmapInterleaved,
            ],
            (false, false) => [
                Self::RwInterleaved,
                Self::MmapInterleaved,
                Self::RwNonInterleaved,
                Self::MmapNonInterleaved,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaSampleFormat {
    F32Le,
    F32Be,
    S32Le,
    S24In32Le,
    S24PackedLe,
    S16Le,
}

impl AlsaSampleFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::F32Le | Self::F32Be | Self::S32Le | Self::S24In32Le => 4,
            Self::S24PackedLe => 3,
            Self::S16Le => 2,
        }
    }

    pub fn bit_depth(self) -> u8 {
        match self {
            Self::F32Le | Self::F32Be | Self::S32Le => 32,
            Self::S24In32Le | Self::S24PackedLe => 24,
            Self::S16Le => 16,
        }
    }

    pub fn alsa_name(self) -> &'static str {
        match self {
            Self::F32Le => "FLOAT_LE",
            Self::F32Be => "FLOAT_BE",
            Self::S32Le => "S32_LE",
            Self::S24In32Le => "S24_LE",
            Self::S24PackedLe => "S24_3LE",
            Self::S16Le => "S16_LE",
        }
    }

    pub fn fallback_order() -> [Self; 6] {
        [
            Self::F32Le,
            Self::S32Le,
            Self::S24In32Le,
            Self::S24PackedLe,
            Self::S16Le,
            Self::F32Be,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaHardwareCapabilities {
    pub device_id: String,
    pub direction: AlsaStreamDirection,
    pub supported_access_modes: BTreeSet<AlsaAccessMode>,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub supported_formats: BTreeSet<AlsaSampleFormat>,
    pub min_channels: u16,
    pub max_channels: u16,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub period_frames_step: u32,
    pub min_periods: u32,
    pub max_periods: u32,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub max_buffer_bytes: u64,
    pub supports_period_wakeup_disable: bool,
    pub supports_integer_periods: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsaNegotiationRequest {
    pub direction: AlsaStreamDirection,
    pub preferred_sample_rate_hz: u32,
    pub fallback_sample_rates_hz: Vec<u32>,
    pub preferred_format: AlsaSampleFormat,
    pub channels: u16,
    pub target_period_frames: u32,
    pub min_acceptable_period_frames: u32,
    pub max_acceptable_period_frames: u32,
    pub target_periods: u32,
    pub prefer_mmap: bool,
    pub prefer_non_interleaved: bool,
    pub allow_period_wakeup_disable: bool,
    pub max_roundtrip_latency_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsaPeriodBufferConfig {
    pub sample_rate_hz: u32,
    pub format: AlsaSampleFormat,
    pub channels: u16,
    pub access_mode: AlsaAccessMode,
    pub period_frames: u32,
    pub periods: u32,
    pub buffer_frames: u32,
    pub frame_bytes: u32,
    pub period_bytes: u64,
    pub buffer_bytes: u64,
    pub period_duration_us: f64,
    pub buffer_duration_us: f64,
    pub estimated_latency_ms: f64,
    pub disable_period_wakeup: bool,
    pub start_threshold_frames: u32,
    pub avail_min_frames: u32,
    pub stop_threshold_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaNegotiationNote {
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsaNegotiationResult {
    pub config: AlsaPeriodBufferConfig,
    pub exact_period_match: bool,
    pub exact_periods_match: bool,
    pub exact_rate_match: bool,
    pub used_fallback_access: bool,
    pub notes: Vec<AlsaNegotiationNote>,
    pub hardware_snapshot: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AlsaHwParamsError {
    InvalidCapabilities(String),
    InvalidRequest(String),
    NoSupportedAccessMode(String),
    NoSupportedSampleRate(String),
    NoSupportedFormat(String),
    ChannelCountOutOfRange { requested: u16, min: u16, max: u16 },
    NoFeasiblePeriodBuffer { reason: String },
    LatencyBudgetExceeded { actual_ms: f64, limit_ms: f64 },
    ArithmeticOverflow(String),
}

impl fmt::Display for AlsaHwParamsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapabilities(msg) => write!(f, "硬件能力参数无效：{}", msg),
            Self::InvalidRequest(msg) => write!(f, "协商请求参数无效：{}", msg),
            Self::NoSupportedAccessMode(msg) => write!(f, "无可用访问模式：{}", msg),
            Self::NoSupportedSampleRate(msg) => write!(f, "无可用采样率：{}", msg),
            Self::NoSupportedFormat(msg) => write!(f, "无可用采样格式：{}", msg),
            Self::ChannelCountOutOfRange {
                requested,
                min,
                max,
            } => write!(
                f,
                "通道数超出硬件范围：请求 {}，允许范围 {}..={}",
                requested, min, max
            ),
            Self::NoFeasiblePeriodBuffer { reason } => {
                write!(f, "无法协商满足约束的周期与缓冲区配置：{}", reason)
            }
            Self::LatencyBudgetExceeded {
                actual_ms,
                limit_ms,
            } => write!(
                f,
                "协商结果延迟超出预算：实际 {:.3} 毫秒，上限 {:.3} 毫秒",
                actual_ms, limit_ms
            ),
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出：{}", msg),
        }
    }
}

impl Error for AlsaHwParamsError {}

pub fn validate_capabilities(caps: &AlsaHardwareCapabilities) -> Result<(), AlsaHwParamsError> {
    if caps.device_id.trim().is_empty() {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "设备标识不能为空".to_string(),
        ));
    }
    if caps.supported_access_modes.is_empty() {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "支持的访问模式集合不能为空".to_string(),
        ));
    }
    if caps.supported_sample_rates_hz.is_empty() {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "支持的采样率集合不能为空".to_string(),
        ));
    }
    if caps.supported_sample_rates_hz.contains(&0) {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "采样率不能为零".to_string(),
        ));
    }
    if caps.supported_formats.is_empty() {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "支持的采样格式集合不能为空".to_string(),
        ));
    }
    if caps.min_channels == 0 || caps.min_channels > caps.max_channels {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "通道数范围无效".to_string(),
        ));
    }
    if caps.min_period_frames == 0 || caps.min_period_frames > caps.max_period_frames {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "周期帧数范围无效".to_string(),
        ));
    }
    if caps.period_frames_step == 0 {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "周期帧数对齐步长不能为零".to_string(),
        ));
    }
    if caps.min_periods == 0 || caps.min_periods > caps.max_periods {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "周期数量范围无效".to_string(),
        ));
    }
    if caps.min_buffer_frames == 0 || caps.min_buffer_frames > caps.max_buffer_frames {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "缓冲区总帧数范围无效".to_string(),
        ));
    }
    if caps.max_buffer_bytes == 0 {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "缓冲区最大字节数不能为零".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_request(req: &AlsaNegotiationRequest) -> Result<(), AlsaHwParamsError> {
    if req.preferred_sample_rate_hz == 0 {
        return Err(AlsaHwParamsError::InvalidRequest(
            "首选采样率不能为零".to_string(),
        ));
    }
    if req.channels == 0 {
        return Err(AlsaHwParamsError::InvalidRequest(
            "请求通道数不能为零".to_string(),
        ));
    }
    if req.target_period_frames == 0 {
        return Err(AlsaHwParamsError::InvalidRequest(
            "目标周期帧数不能为零".to_string(),
        ));
    }
    if req.min_acceptable_period_frames == 0
        || req.min_acceptable_period_frames > req.max_acceptable_period_frames
    {
        return Err(AlsaHwParamsError::InvalidRequest(
            "可接受周期帧数范围无效".to_string(),
        ));
    }
    if req.target_periods == 0 {
        return Err(AlsaHwParamsError::InvalidRequest(
            "目标周期数不能为零".to_string(),
        ));
    }
    if !req.max_roundtrip_latency_ms.is_finite() || req.max_roundtrip_latency_ms <= 0.0 {
        return Err(AlsaHwParamsError::InvalidRequest(
            "最大往返延迟预算必须为正有限数值".to_string(),
        ));
    }
    Ok(())
}

pub fn compute_frame_bytes(
    format: AlsaSampleFormat,
    channels: u16,
) -> Result<u32, AlsaHwParamsError> {
    if channels == 0 {
        return Err(AlsaHwParamsError::InvalidRequest(
            "计算帧字节数时通道数不能为零".to_string(),
        ));
    }
    format
        .bytes_per_sample()
        .checked_mul(u32::from(channels))
        .ok_or_else(|| AlsaHwParamsError::ArithmeticOverflow("单帧字节数溢出".to_string()))
}

pub fn align_period_frames(
    target: u32,
    min_frames: u32,
    max_frames: u32,
    step: u32,
) -> Result<u32, AlsaHwParamsError> {
    if step == 0 || min_frames == 0 || min_frames > max_frames {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "周期帧对齐约束无效".to_string(),
        ));
    }
    let clamped = target.clamp(min_frames, max_frames);
    let rem = clamped % step;
    let down = clamped.saturating_sub(rem);
    let up = if rem == 0 {
        clamped
    } else {
        clamped.checked_add(step - rem).ok_or_else(|| {
            AlsaHwParamsError::ArithmeticOverflow("周期帧对齐上取整溢出".to_string())
        })?
    };

    let down_valid = down >= min_frames && down <= max_frames;
    let up_valid = up >= min_frames && up <= max_frames;

    match (down_valid, up_valid) {
        (true, true) => {
            if clamped.abs_diff(down) <= up.abs_diff(clamped) {
                Ok(down)
            } else {
                Ok(up)
            }
        }
        (true, false) => Ok(down),
        (false, true) => Ok(up),
        (false, false) => Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: format!(
                "在范围 {}..={} 内不存在对齐到步长 {} 的周期帧数",
                min_frames, max_frames, step
            ),
        }),
    }
}

pub fn negotiate_access_mode(
    caps: &AlsaHardwareCapabilities,
    prefer_mmap: bool,
    prefer_non_interleaved: bool,
) -> Result<(AlsaAccessMode, bool), AlsaHwParamsError> {
    let order = AlsaAccessMode::preference_order(prefer_mmap, prefer_non_interleaved);
    for (idx, mode) in order.iter().copied().enumerate() {
        if caps.supported_access_modes.contains(&mode) {
            return Ok((mode, idx != 0));
        }
    }
    Err(AlsaHwParamsError::NoSupportedAccessMode(
        "硬件未声明任何兼容的访问模式".to_string(),
    ))
}

pub fn negotiate_sample_rate(
    caps: &AlsaHardwareCapabilities,
    preferred: u32,
    fallbacks: &[u32],
) -> Result<(u32, bool), AlsaHwParamsError> {
    if caps.supported_sample_rates_hz.contains(&preferred) {
        return Ok((preferred, true));
    }
    for rate in fallbacks {
        if caps.supported_sample_rates_hz.contains(rate) {
            return Ok((*rate, false));
        }
    }
    if let Some(nearest) = caps
        .supported_sample_rates_hz
        .iter()
        .copied()
        .min_by_key(|rate| (rate.abs_diff(preferred), *rate))
    {
        return Ok((nearest, false));
    }
    Err(AlsaHwParamsError::NoSupportedSampleRate(
        "硬件未提供任何可用采样率".to_string(),
    ))
}

fn negotiate_format(
    caps: &AlsaHardwareCapabilities,
    preferred: AlsaSampleFormat,
) -> Result<(AlsaSampleFormat, bool), AlsaHwParamsError> {
    if caps.supported_formats.contains(&preferred) {
        return Ok((preferred, true));
    }
    for candidate in AlsaSampleFormat::fallback_order() {
        if caps.supported_formats.contains(&candidate) {
            return Ok((candidate, false));
        }
    }
    Err(AlsaHwParamsError::NoSupportedFormat(
        "硬件未声明任何兼容的采样格式".to_string(),
    ))
}

fn collect_aligned_period_candidates(
    low: u32,
    high: u32,
    step: u32,
    target: u32,
) -> Result<Vec<u32>, AlsaHwParamsError> {
    if step == 0 || low > high {
        return Ok(Vec::new());
    }
    let rem = low % step;
    let first = if rem == 0 {
        low
    } else {
        low.checked_add(step - rem).ok_or_else(|| {
            AlsaHwParamsError::ArithmeticOverflow("候选周期帧起点溢出".to_string())
        })?
    };
    if first > high {
        return Ok(Vec::new());
    }
    let mut candidates = Vec::new();
    let mut current = first;
    let max_candidates = 4096usize;
    while current <= high && candidates.len() < max_candidates {
        candidates.push(current);
        match current.checked_add(step) {
            Some(next) => current = next,
            None => break,
        }
    }
    candidates.sort_by_key(|frames| (frames.abs_diff(target), *frames));
    Ok(candidates)
}

fn collect_period_count_candidates(min_p: u32, max_p: u32, target_p: u32) -> Vec<u32> {
    let mut counts = Vec::new();
    let span_limit = 256u32;
    let capped_max = max_p.min(min_p.saturating_add(span_limit));
    for p in min_p..=capped_max {
        counts.push(p);
    }
    counts.sort_by_key(|p| (p.abs_diff(target_p), *p));
    counts
}

pub fn negotiate_hw_params(
    caps: &AlsaHardwareCapabilities,
    req: &AlsaNegotiationRequest,
) -> Result<AlsaNegotiationResult, AlsaHwParamsError> {
    validate_capabilities(caps)?;
    validate_request(req)?;

    if caps.direction != req.direction && caps.direction != AlsaStreamDirection::Duplex {
        return Err(AlsaHwParamsError::InvalidRequest(format!(
            "流方向不兼容：硬件为{}，请求为{}",
            caps.direction.label_zh(),
            req.direction.label_zh()
        )));
    }

    if req.channels < caps.min_channels || req.channels > caps.max_channels {
        return Err(AlsaHwParamsError::ChannelCountOutOfRange {
            requested: req.channels,
            min: caps.min_channels,
            max: caps.max_channels,
        });
    }

    let mut notes = Vec::new();

    let (access_mode, used_fallback_access) =
        negotiate_access_mode(caps, req.prefer_mmap, req.prefer_non_interleaved)?;
    if used_fallback_access {
        notes.push(AlsaNegotiationNote {
            code: "ACCESS_FALLBACK".to_string(),
            detail: format!("首选访问模式不可用，已回退至 {}", access_mode.alsa_name()),
        });
    }

    let (sample_rate_hz, exact_rate_match) = negotiate_sample_rate(
        caps,
        req.preferred_sample_rate_hz,
        &req.fallback_sample_rates_hz,
    )?;
    if !exact_rate_match {
        notes.push(AlsaNegotiationNote {
            code: "SAMPLE_RATE_FALLBACK".to_string(),
            detail: format!(
                "首选采样率 {} Hz 不可用，已回退至 {} Hz",
                req.preferred_sample_rate_hz, sample_rate_hz
            ),
        });
    }

    let (format, exact_format) = negotiate_format(caps, req.preferred_format)?;
    if !exact_format {
        notes.push(AlsaNegotiationNote {
            code: "FORMAT_FALLBACK".to_string(),
            detail: format!(
                "首选采样格式 {} 不可用，已回退至 {}",
                req.preferred_format.alsa_name(),
                format.alsa_name()
            ),
        });
    }

    let frame_bytes = compute_frame_bytes(format, req.channels)?;
    let low_frames = caps.min_period_frames.max(req.min_acceptable_period_frames);
    let high_frames = caps.max_period_frames.min(req.max_acceptable_period_frames);
    if low_frames > high_frames {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: format!(
                "硬件周期帧范围 {}..={} 与请求范围 {}..={} 无交集",
                caps.min_period_frames,
                caps.max_period_frames,
                req.min_acceptable_period_frames,
                req.max_acceptable_period_frames
            ),
        });
    }

    let period_candidates = collect_aligned_period_candidates(
        low_frames,
        high_frames,
        caps.period_frames_step,
        req.target_period_frames,
    )?;
    if period_candidates.is_empty() {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: format!(
                "交集范围 {}..={} 内没有满足对齐步长 {} 的周期帧数",
                low_frames, high_frames, caps.period_frames_step
            ),
        });
    }

    let count_candidates =
        collect_period_count_candidates(caps.min_periods, caps.max_periods, req.target_periods);

    let mut chosen: Option<(u32, u32, u32, u64, u64, f64)> = None;
    let mut best_latency_ms = f64::INFINITY;

    for period_frames in &period_candidates {
        let period_bytes = u64::from(*period_frames)
            .checked_mul(u64::from(frame_bytes))
            .ok_or_else(|| AlsaHwParamsError::ArithmeticOverflow("周期字节数溢出".to_string()))?;

        for periods in &count_candidates {
            let buffer_frames = match period_frames.checked_mul(*periods) {
                Some(v) => v,
                None => continue,
            };
            if buffer_frames < caps.min_buffer_frames || buffer_frames > caps.max_buffer_frames {
                continue;
            }
            let buffer_bytes = match u64::from(buffer_frames).checked_mul(u64::from(frame_bytes)) {
                Some(v) => v,
                None => continue,
            };
            if buffer_bytes > caps.max_buffer_bytes {
                continue;
            }
            let buffer_ms = (f64::from(buffer_frames) / f64::from(sample_rate_hz)) * 1000.0;
            let estimated_latency_ms = buffer_ms * req.direction.latency_period_multiplier();
            if estimated_latency_ms < best_latency_ms {
                best_latency_ms = estimated_latency_ms;
            }
            if estimated_latency_ms > req.max_roundtrip_latency_ms {
                continue;
            }
            chosen = Some((
                *period_frames,
                *periods,
                buffer_frames,
                period_bytes,
                buffer_bytes,
                estimated_latency_ms,
            ));
            break;
        }
        if chosen.is_some() {
            break;
        }
    }

    let (period_frames, periods, buffer_frames, period_bytes, buffer_bytes, estimated_latency_ms) =
        match chosen {
            Some(v) => v,
            None => {
                if best_latency_ms.is_finite() {
                    return Err(AlsaHwParamsError::LatencyBudgetExceeded {
                        actual_ms: best_latency_ms,
                        limit_ms: req.max_roundtrip_latency_ms,
                    });
                }
                return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
                    reason: "所有周期帧数与周期数组合均超出硬件缓冲区帧数或字节数限制".to_string(),
                });
            }
        };

    let exact_period_match = period_frames == req.target_period_frames;
    let exact_periods_match = periods == req.target_periods;
    if !exact_period_match {
        notes.push(AlsaNegotiationNote {
            code: "PERIOD_FRAMES_ADJUSTED".to_string(),
            detail: format!(
                "目标周期帧数 {} 已调整为 {}",
                req.target_period_frames, period_frames
            ),
        });
    }
    if !exact_periods_match {
        notes.push(AlsaNegotiationNote {
            code: "PERIODS_ADJUSTED".to_string(),
            detail: format!("目标周期数 {} 已调整为 {}", req.target_periods, periods),
        });
    }

    let disable_period_wakeup = req.allow_period_wakeup_disable
        && caps.supports_period_wakeup_disable
        && access_mode.is_mmap();
    if req.allow_period_wakeup_disable && !disable_period_wakeup {
        notes.push(AlsaNegotiationNote {
            code: "PERIOD_WAKEUP_KEPT".to_string(),
            detail: "当前访问模式或硬件不支持禁用周期唤醒，已保持默认周期中断唤醒".to_string(),
        });
    }

    let period_duration_us = (f64::from(period_frames) / f64::from(sample_rate_hz)) * 1_000_000.0;
    let buffer_duration_us = (f64::from(buffer_frames) / f64::from(sample_rate_hz)) * 1_000_000.0;
    let start_threshold_frames = match req.direction {
        AlsaStreamDirection::Playback | AlsaStreamDirection::Duplex => period_frames
            .saturating_mul(periods.min(2))
            .min(buffer_frames),
        AlsaStreamDirection::Capture => 1,
    };
    let avail_min_frames = period_frames;
    let stop_threshold_frames = buffer_frames;

    let config = AlsaPeriodBufferConfig {
        sample_rate_hz,
        format,
        channels: req.channels,
        access_mode,
        period_frames,
        periods,
        buffer_frames,
        frame_bytes,
        period_bytes,
        buffer_bytes,
        period_duration_us,
        buffer_duration_us,
        estimated_latency_ms,
        disable_period_wakeup,
        start_threshold_frames,
        avail_min_frames,
        stop_threshold_frames,
    };

    verify_config_invariants(caps, &config)?;

    let mut hardware_snapshot = BTreeMap::new();
    hardware_snapshot.insert("device_id".to_string(), caps.device_id.clone());
    hardware_snapshot.insert(
        "direction".to_string(),
        req.direction.label_zh().to_string(),
    );
    hardware_snapshot.insert(
        "access_mode".to_string(),
        access_mode.alsa_name().to_string(),
    );
    hardware_snapshot.insert("format".to_string(), format.alsa_name().to_string());
    hardware_snapshot.insert("sample_rate_hz".to_string(), sample_rate_hz.to_string());
    hardware_snapshot.insert("period_frames".to_string(), period_frames.to_string());
    hardware_snapshot.insert("periods".to_string(), periods.to_string());
    hardware_snapshot.insert("buffer_frames".to_string(), buffer_frames.to_string());
    hardware_snapshot.insert(
        "integer_periods".to_string(),
        caps.supports_integer_periods.to_string(),
    );

    Ok(AlsaNegotiationResult {
        config,
        exact_period_match,
        exact_periods_match,
        exact_rate_match,
        used_fallback_access,
        notes,
        hardware_snapshot,
    })
}

pub fn verify_config_invariants(
    caps: &AlsaHardwareCapabilities,
    cfg: &AlsaPeriodBufferConfig,
) -> Result<(), AlsaHwParamsError> {
    if !caps.supported_access_modes.contains(&cfg.access_mode) {
        return Err(AlsaHwParamsError::NoSupportedAccessMode(
            "配置中的访问模式不在硬件支持列表中".to_string(),
        ));
    }
    if !caps.supported_sample_rates_hz.contains(&cfg.sample_rate_hz) {
        return Err(AlsaHwParamsError::NoSupportedSampleRate(
            "配置中的采样率不在硬件支持列表中".to_string(),
        ));
    }
    if !caps.supported_formats.contains(&cfg.format) {
        return Err(AlsaHwParamsError::NoSupportedFormat(
            "配置中的采样格式不在硬件支持列表中".to_string(),
        ));
    }
    if cfg.period_frames % caps.period_frames_step != 0 {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: "周期帧数未按硬件步长对齐".to_string(),
        });
    }
    let expected_buffer_frames = cfg
        .period_frames
        .checked_mul(cfg.periods)
        .ok_or_else(|| AlsaHwParamsError::ArithmeticOverflow("缓冲区总帧数溢出".to_string()))?;
    if cfg.buffer_frames != expected_buffer_frames {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: "缓冲区总帧数不等于周期帧数与周期数乘积".to_string(),
        });
    }
    let expected_frame_bytes = compute_frame_bytes(cfg.format, cfg.channels)?;
    if cfg.frame_bytes != expected_frame_bytes {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: "单帧字节数与格式及通道数不匹配".to_string(),
        });
    }
    let expected_period_bytes = u64::from(cfg.period_frames)
        .checked_mul(u64::from(cfg.frame_bytes))
        .ok_or_else(|| AlsaHwParamsError::ArithmeticOverflow("周期字节数溢出".to_string()))?;
    if cfg.period_bytes != expected_period_bytes {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: "周期字节数不匹配".to_string(),
        });
    }
    let expected_buffer_bytes = u64::from(cfg.buffer_frames)
        .checked_mul(u64::from(cfg.frame_bytes))
        .ok_or_else(|| AlsaHwParamsError::ArithmeticOverflow("缓冲区字节数溢出".to_string()))?;
    if cfg.buffer_bytes != expected_buffer_bytes || cfg.buffer_bytes > caps.max_buffer_bytes {
        return Err(AlsaHwParamsError::NoFeasiblePeriodBuffer {
            reason: "缓冲区字节数不一致或超出硬件上限".to_string(),
        });
    }
    if cfg.disable_period_wakeup
        && (!caps.supports_period_wakeup_disable || !cfg.access_mode.is_mmap())
    {
        return Err(AlsaHwParamsError::InvalidCapabilities(
            "仅在硬件支持且使用内存映射模式时才允许禁用周期唤醒".to_string(),
        ));
    }
    Ok(())
}

pub fn default_realtime_capabilities(device_id: &str) -> AlsaHardwareCapabilities {
    let mut supported_access_modes = BTreeSet::new();
    supported_access_modes.insert(AlsaAccessMode::MmapNonInterleaved);
    supported_access_modes.insert(AlsaAccessMode::MmapInterleaved);
    supported_access_modes.insert(AlsaAccessMode::RwInterleaved);
    supported_access_modes.insert(AlsaAccessMode::RwNonInterleaved);

    let mut supported_sample_rates_hz = BTreeSet::new();
    supported_sample_rates_hz.insert(44_100);
    supported_sample_rates_hz.insert(48_000);
    supported_sample_rates_hz.insert(88_200);
    supported_sample_rates_hz.insert(96_000);
    supported_sample_rates_hz.insert(192_000);

    let mut supported_formats = BTreeSet::new();
    supported_formats.insert(AlsaSampleFormat::F32Le);
    supported_formats.insert(AlsaSampleFormat::S32Le);
    supported_formats.insert(AlsaSampleFormat::S24In32Le);
    supported_formats.insert(AlsaSampleFormat::S16Le);

    AlsaHardwareCapabilities {
        device_id: device_id.to_string(),
        direction: AlsaStreamDirection::Duplex,
        supported_access_modes,
        supported_sample_rates_hz,
        supported_formats,
        min_channels: 1,
        max_channels: 32,
        min_period_frames: 32,
        max_period_frames: 4096,
        period_frames_step: 16,
        min_periods: 2,
        max_periods: 16,
        min_buffer_frames: 64,
        max_buffer_frames: 32_768,
        max_buffer_bytes: 4 * 1024 * 1024,
        supports_period_wakeup_disable: true,
        supports_integer_periods: true,
    }
}

pub fn default_low_latency_request() -> AlsaNegotiationRequest {
    AlsaNegotiationRequest {
        direction: AlsaStreamDirection::Duplex,
        preferred_sample_rate_hz: 48_000,
        fallback_sample_rates_hz: vec![44_100, 96_000],
        preferred_format: AlsaSampleFormat::F32Le,
        channels: 2,
        target_period_frames: 128,
        min_acceptable_period_frames: 64,
        max_acceptable_period_frames: 512,
        target_periods: 3,
        prefer_mmap: true,
        prefer_non_interleaved: true,
        allow_period_wakeup_disable: true,
        max_roundtrip_latency_ms: 25.0,
    }
}

#[cfg(test)]
mod tests;
