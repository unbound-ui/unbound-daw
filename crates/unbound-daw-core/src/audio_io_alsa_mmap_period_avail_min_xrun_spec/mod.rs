use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PcmDirection {
    Playback,
    Capture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MmapAccessMode {
    MmapInterleaved,
    MmapNonInterleaved,
    MmapComplex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaSampleFormat {
    S16Le,
    S24ThreeLe,
    S24Le,
    S32Le,
    Float32Le,
    Float64Le,
}

impl AlsaSampleFormat {
    pub fn bit_width(self) -> u16 {
        match self {
            Self::S16Le => 16,
            Self::S24ThreeLe => 24,
            Self::S24Le => 24,
            Self::S32Le => 32,
            Self::Float32Le => 32,
            Self::Float64Le => 64,
        }
    }

    pub fn physical_bytes(self) -> usize {
        match self {
            Self::S16Le => 2,
            Self::S24ThreeLe => 3,
            Self::S24Le => 4,
            Self::S32Le => 4,
            Self::Float32Le => 4,
            Self::Float64Le => 8,
        }
    }

    pub fn physical_bits(self) -> usize {
        self.physical_bytes() * 8
    }

    pub fn silence_byte(self) -> u8 {
        0
    }

    pub fn format_tag(self) -> &'static str {
        match self {
            Self::S16Le => "S16_LE",
            Self::S24ThreeLe => "S24_3LE",
            Self::S24Le => "S24_LE",
            Self::S32Le => "S32_LE",
            Self::Float32Le => "FLOAT_LE",
            Self::Float64Le => "FLOAT64_LE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TstampMode {
    None,
    Enable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TstampType {
    GetTimeOfDay,
    Monotonic,
    MonotonicRaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StopThresholdPolicy {
    AtBufferSize,
    AtBoundaryFreeWheel,
    ExplicitFrames(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PcmState {
    Open,
    Setup,
    Prepared,
    Running,
    Xrun,
    Draining,
    Paused,
    Suspended,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaErrorCode {
    Epipe,
    Estrpipe,
    Eagain,
    Eintr,
    Enodev,
    Ebadfd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DuplexLinkMode {
    HardwarePcmLink,
    SoftwareCoordinatedStart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaMmapError {
    InvalidCapabilities(String),
    InvalidSampleRate {
        rate_hz: u32,
    },
    UnsupportedChannelCount {
        requested: u16,
        min_allowed: u16,
        max_allowed: u16,
    },
    UnsupportedAccessMode,
    UnsupportedSampleFormat,
    InvalidPeriodFrames {
        requested: u32,
        min_allowed: u32,
        max_allowed: u32,
    },
    InvalidPeriodCount {
        requested: u32,
        min_allowed: u32,
        max_allowed: u32,
    },
    BufferFramesOutOfRange {
        computed: u32,
        min_allowed: u32,
        max_allowed: u32,
    },
    ArithmeticOverflow(String),
    InvalidSwParams(String),
    InvalidRingPointers(String),
    InvalidOffsetCoordinates {
        channel: u16,
        frame: u32,
    },
    InvalidStateTransition {
        current: PcmState,
        action: String,
    },
    InvalidRecoveryPolicy(String),
    DuplexInterlockRejected(String),
    DuplexDriftInvalid(String),
}

impl AlsaMmapError {
    pub fn as_zh_message(&self) -> String {
        match self {
            Self::InvalidCapabilities(detail) => format!("硬件能力边界配置无效：{}", detail),
            Self::InvalidSampleRate { rate_hz } => {
                format!("采样率 {} Hz 不在硬件支持列表中或无效", rate_hz)
            }
            Self::UnsupportedChannelCount {
                requested,
                min_allowed,
                max_allowed,
            } => format!(
                "声道数 {} 超出硬件支持范围 {}..={}",
                requested, min_allowed, max_allowed
            ),
            Self::UnsupportedAccessMode => "请求的内存映射访问模式不受当前硬件驱动支持".to_string(),
            Self::UnsupportedSampleFormat => "请求的音频采样格式不受当前硬件驱动支持".to_string(),
            Self::InvalidPeriodFrames {
                requested,
                min_allowed,
                max_allowed,
            } => format!(
                "周期帧数 {} 无法满足硬件约束范围 {}..={}",
                requested, min_allowed, max_allowed
            ),
            Self::InvalidPeriodCount {
                requested,
                min_allowed,
                max_allowed,
            } => format!(
                "周期数量 {} 超出硬件支持范围 {}..={}",
                requested, min_allowed, max_allowed
            ),
            Self::BufferFramesOutOfRange {
                computed,
                min_allowed,
                max_allowed,
            } => format!(
                "总缓冲帧数 {} 超出硬件允许范围 {}..={}",
                computed, min_allowed, max_allowed
            ),
            Self::ArithmeticOverflow(detail) => format!("参数计算发生整数溢出：{}", detail),
            Self::InvalidSwParams(detail) => format!("软件参数配置无效：{}", detail),
            Self::InvalidRingPointers(detail) => format!("环形缓冲指针状态非法：{}", detail),
            Self::InvalidOffsetCoordinates { channel, frame } => {
                format!("内存映射采样坐标越界：声道 {}，帧 {}", channel, frame)
            }
            Self::InvalidStateTransition { current, action } => {
                format!("当前状态 {:?} 不允许执行操作：{}", current, action)
            }
            Self::InvalidRecoveryPolicy(detail) => format!("欠载恢复策略配置无效：{}", detail),
            Self::DuplexInterlockRejected(detail) => {
                format!("全双工同步联锁校验未通过：{}", detail)
            }
            Self::DuplexDriftInvalid(detail) => format!("全双工相位漂移校验失败：{}", detail),
        }
    }
}

impl fmt::Display for AlsaMmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_zh_message())
    }
}

impl Error for AlsaMmapError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HwCapabilities {
    pub supported_rates_hz: BTreeSet<u32>,
    pub min_channels: u16,
    pub max_channels: u16,
    pub supported_access_modes: BTreeSet<MmapAccessMode>,
    pub supported_formats: BTreeSet<AlsaSampleFormat>,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub min_periods: u32,
    pub max_periods: u32,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub period_size_step_frames: u32,
    pub require_power_of_two_period: bool,
    pub require_integer_periods: bool,
    pub dma_alignment_bytes: usize,
    pub mmap_page_size_bytes: usize,
}

impl HwCapabilities {
    pub fn validate(&self) -> Result<(), AlsaMmapError> {
        if self.supported_rates_hz.is_empty() || self.supported_rates_hz.contains(&0) {
            return Err(AlsaMmapError::InvalidCapabilities(
                "支持采样率集合不能为空且不可包含零值".to_string(),
            ));
        }
        if self.min_channels == 0 || self.min_channels > self.max_channels {
            return Err(AlsaMmapError::InvalidCapabilities(
                "最小声道数必须大于零且不大于最大声道数".to_string(),
            ));
        }
        if self.supported_access_modes.is_empty() {
            return Err(AlsaMmapError::InvalidCapabilities(
                "支持的内存映射访问模式集合不能为空".to_string(),
            ));
        }
        if self.supported_formats.is_empty() {
            return Err(AlsaMmapError::InvalidCapabilities(
                "支持的音频采样格式集合不能为空".to_string(),
            ));
        }
        if self.min_period_frames == 0 || self.min_period_frames > self.max_period_frames {
            return Err(AlsaMmapError::InvalidCapabilities(
                "最小周期帧数必须大于零且不大于最大周期帧数".to_string(),
            ));
        }
        if self.min_periods < 2 || self.min_periods > self.max_periods {
            return Err(AlsaMmapError::InvalidCapabilities(
                "内存映射周期数下限不得小于 2 且不得大于上限".to_string(),
            ));
        }
        if self.min_buffer_frames == 0 || self.min_buffer_frames > self.max_buffer_frames {
            return Err(AlsaMmapError::InvalidCapabilities(
                "最小总缓冲帧数必须大于零且不大于最大总缓冲帧数".to_string(),
            ));
        }
        if self.period_size_step_frames == 0 {
            return Err(AlsaMmapError::InvalidCapabilities(
                "周期帧步进值必须大于零".to_string(),
            ));
        }
        if self.dma_alignment_bytes == 0 || !self.dma_alignment_bytes.is_power_of_two() {
            return Err(AlsaMmapError::InvalidCapabilities(
                "内存直接访问对齐字节数必须为 2 的正整数次幂".to_string(),
            ));
        }
        if self.mmap_page_size_bytes == 0 || !self.mmap_page_size_bytes.is_power_of_two() {
            return Err(AlsaMmapError::InvalidCapabilities(
                "内存映射页大小必须为 2 的正整数次幂".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HwParamsRequest {
    pub direction: PcmDirection,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub access_mode: MmapAccessMode,
    pub sample_format: AlsaSampleFormat,
    pub desired_period_frames: u32,
    pub desired_periods: u32,
    pub allow_nearest_snap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmapChannelArea {
    pub channel_index: u16,
    pub first_bit_offset: usize,
    pub step_bits: usize,
    pub byte_offset: usize,
    pub stride_bytes: usize,
    pub plane_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmapBufferLayout {
    pub access_mode: MmapAccessMode,
    pub channels: u16,
    pub sample_format: AlsaSampleFormat,
    pub period_frames: u32,
    pub periods: u32,
    pub buffer_frames: u32,
    pub frame_bytes: usize,
    pub period_bytes: usize,
    pub buffer_bytes: usize,
    pub mapped_bytes_page_aligned: usize,
    pub page_count: usize,
    pub channel_areas: Vec<MmapChannelArea>,
    pub period_duration_us: u64,
    pub buffer_duration_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedHwParams {
    pub direction: PcmDirection,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub access_mode: MmapAccessMode,
    pub sample_format: AlsaSampleFormat,
    pub period_frames: u32,
    pub periods: u32,
    pub buffer_frames: u32,
    pub layout: MmapBufferLayout,
    pub snapped_fields: BTreeSet<String>,
    pub fingerprint: String,
}

fn align_up_usize(value: usize, alignment: usize) -> Result<usize, AlsaMmapError> {
    if alignment == 0 {
        return Err(AlsaMmapError::ArithmeticOverflow(
            "对齐基数不可为零".to_string(),
        ));
    }
    let rem = value % alignment;
    if rem == 0 {
        Ok(value)
    } else {
        value
            .checked_add(alignment - rem)
            .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("字节对齐向上取整溢出".to_string()))
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn format_fingerprint(prefix: &str, hash: u64) -> String {
    format!("{}:{:016x}", prefix, hash)
}

fn snap_rate(supported: &BTreeSet<u32>, requested: u32) -> Result<u32, AlsaMmapError> {
    let mut best: Option<(u32, u32)> = None;
    for &candidate in supported {
        let diff = candidate.abs_diff(requested);
        match best {
            None => best = Some((diff, candidate)),
            Some((best_diff, best_rate)) => {
                if diff < best_diff || (diff == best_diff && candidate > best_rate) {
                    best = Some((diff, candidate));
                }
            }
        }
    }
    best.map(|(_, rate)| rate)
        .ok_or(AlsaMmapError::InvalidSampleRate { rate_hz: requested })
}

fn is_valid_period_candidate(caps: &HwCapabilities, period: u32) -> bool {
    if period < caps.min_period_frames || period > caps.max_period_frames {
        return false;
    }
    if !period.is_multiple_of(caps.period_size_step_frames) {
        return false;
    }
    if caps.require_power_of_two_period && !period.is_power_of_two() {
        return false;
    }
    true
}

fn snap_period_frames(caps: &HwCapabilities, requested: u32) -> Result<u32, AlsaMmapError> {
    if caps.require_power_of_two_period {
        let mut best: Option<(u32, u32)> = None;
        let mut shift = 0u32;
        while shift < 31 {
            let candidate = 1u32 << shift;
            if is_valid_period_candidate(caps, candidate) {
                let diff = candidate.abs_diff(requested);
                match best {
                    None => best = Some((diff, candidate)),
                    Some((best_diff, best_val)) => {
                        if diff < best_diff || (diff == best_diff && candidate > best_val) {
                            best = Some((diff, candidate));
                        }
                    }
                }
            }
            shift += 1;
        }
        return best
            .map(|(_, v)| v)
            .ok_or(AlsaMmapError::InvalidPeriodFrames {
                requested,
                min_allowed: caps.min_period_frames,
                max_allowed: caps.max_period_frames,
            });
    }

    let clamped = requested.clamp(caps.min_period_frames, caps.max_period_frames);
    let step = caps.period_size_step_frames;
    let down = (clamped / step) * step;
    let up = down.saturating_add(step);
    let mut candidates = Vec::new();
    if is_valid_period_candidate(caps, down) {
        candidates.push(down);
    }
    if is_valid_period_candidate(caps, up) {
        candidates.push(up);
    }
    let first_above_min = if caps.min_period_frames.is_multiple_of(step) {
        caps.min_period_frames
    } else {
        ((caps.min_period_frames / step).saturating_add(1)).saturating_mul(step)
    };
    if is_valid_period_candidate(caps, first_above_min) {
        candidates.push(first_above_min);
    }

    let mut best: Option<(u32, u32)> = None;
    for candidate in candidates {
        let diff = candidate.abs_diff(requested);
        match best {
            None => best = Some((diff, candidate)),
            Some((best_diff, best_val)) => {
                if diff < best_diff || (diff == best_diff && candidate > best_val) {
                    best = Some((diff, candidate));
                }
            }
        }
    }
    best.map(|(_, v)| v)
        .ok_or(AlsaMmapError::InvalidPeriodFrames {
            requested,
            min_allowed: caps.min_period_frames,
            max_allowed: caps.max_period_frames,
        })
}

fn frames_to_us(frames: u64, sample_rate_hz: u32) -> Result<u64, AlsaMmapError> {
    let scaled = frames
        .checked_mul(1_000_000)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("帧时长微秒换算溢出".to_string()))?;
    Ok(scaled / u64::from(sample_rate_hz))
}

pub fn solve_hw_params(
    caps: &HwCapabilities,
    req: &HwParamsRequest,
) -> Result<SolvedHwParams, AlsaMmapError> {
    caps.validate()?;

    if req.sample_rate_hz == 0 {
        return Err(AlsaMmapError::InvalidSampleRate { rate_hz: 0 });
    }
    if req.channels < caps.min_channels || req.channels > caps.max_channels {
        return Err(AlsaMmapError::UnsupportedChannelCount {
            requested: req.channels,
            min_allowed: caps.min_channels,
            max_allowed: caps.max_channels,
        });
    }
    if !caps.supported_access_modes.contains(&req.access_mode) {
        return Err(AlsaMmapError::UnsupportedAccessMode);
    }
    if !caps.supported_formats.contains(&req.sample_format) {
        return Err(AlsaMmapError::UnsupportedSampleFormat);
    }

    let mut snapped_fields = BTreeSet::new();

    let sample_rate_hz = if caps.supported_rates_hz.contains(&req.sample_rate_hz) {
        req.sample_rate_hz
    } else if req.allow_nearest_snap {
        let resolved = snap_rate(&caps.supported_rates_hz, req.sample_rate_hz)?;
        snapped_fields.insert("sample_rate_hz".to_string());
        resolved
    } else {
        return Err(AlsaMmapError::InvalidSampleRate {
            rate_hz: req.sample_rate_hz,
        });
    };

    let period_frames = if is_valid_period_candidate(caps, req.desired_period_frames) {
        req.desired_period_frames
    } else if req.allow_nearest_snap {
        let resolved = snap_period_frames(caps, req.desired_period_frames)?;
        snapped_fields.insert("period_frames".to_string());
        resolved
    } else {
        return Err(AlsaMmapError::InvalidPeriodFrames {
            requested: req.desired_period_frames,
            min_allowed: caps.min_period_frames,
            max_allowed: caps.max_period_frames,
        });
    };

    let mut periods =
        if req.desired_periods >= caps.min_periods && req.desired_periods <= caps.max_periods {
            req.desired_periods
        } else if req.allow_nearest_snap {
            let clamped = req
                .desired_periods
                .clamp(caps.min_periods, caps.max_periods);
            snapped_fields.insert("periods".to_string());
            clamped
        } else {
            return Err(AlsaMmapError::InvalidPeriodCount {
                requested: req.desired_periods,
                min_allowed: caps.min_periods,
                max_allowed: caps.max_periods,
            });
        };

    let mut buffer_frames = period_frames
        .checked_mul(periods)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("周期帧数与周期数相乘溢出".to_string()))?;

    if (buffer_frames < caps.min_buffer_frames || buffer_frames > caps.max_buffer_frames)
        && req.allow_nearest_snap
        && caps.require_integer_periods
    {
        let min_p = caps
            .min_buffer_frames
            .div_ceil(period_frames)
            .max(caps.min_periods);
        let max_p = (caps.max_buffer_frames / period_frames).min(caps.max_periods);
        if min_p <= max_p {
            let adjusted = periods.clamp(min_p, max_p);
            if adjusted != periods {
                periods = adjusted;
                snapped_fields.insert("periods".to_string());
                buffer_frames = period_frames.checked_mul(periods).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("重算总缓冲帧数溢出".to_string())
                })?;
            }
        }
    }

    if buffer_frames < caps.min_buffer_frames || buffer_frames > caps.max_buffer_frames {
        return Err(AlsaMmapError::BufferFramesOutOfRange {
            computed: buffer_frames,
            min_allowed: caps.min_buffer_frames,
            max_allowed: caps.max_buffer_frames,
        });
    }

    if caps.require_integer_periods && !buffer_frames.is_multiple_of(period_frames) {
        return Err(AlsaMmapError::BufferFramesOutOfRange {
            computed: buffer_frames,
            min_allowed: caps.min_buffer_frames,
            max_allowed: caps.max_buffer_frames,
        });
    }

    let sample_bytes = req.sample_format.physical_bytes();
    let sample_bits = req.sample_format.physical_bits();
    let channels_usize = usize::from(req.channels);
    let frame_bytes = sample_bytes
        .checked_mul(channels_usize)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("单帧字节大小计算溢出".to_string()))?;

    let period_frames_usize = usize::try_from(period_frames)
        .map_err(|_| AlsaMmapError::ArithmeticOverflow("周期帧数转换索引失败".to_string()))?;
    let buffer_frames_usize = usize::try_from(buffer_frames)
        .map_err(|_| AlsaMmapError::ArithmeticOverflow("总缓冲帧数转换索引失败".to_string()))?;

    let period_bytes = period_frames_usize
        .checked_mul(frame_bytes)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("单周期字节大小计算溢出".to_string()))?;

    let mut channel_areas = Vec::with_capacity(channels_usize);
    let buffer_bytes = match req.access_mode {
        MmapAccessMode::MmapInterleaved => {
            let total = buffer_frames_usize
                .checked_mul(frame_bytes)
                .ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("交错缓冲字节大小溢出".to_string())
                })?;
            let step_bits = frame_bytes.checked_mul(8).ok_or_else(|| {
                AlsaMmapError::ArithmeticOverflow("交错步进比特数溢出".to_string())
            })?;
            for ch in 0..req.channels {
                let ch_usize = usize::from(ch);
                let byte_offset = ch_usize.checked_mul(sample_bytes).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("声道字节偏移计算溢出".to_string())
                })?;
                let first_bit_offset = byte_offset.checked_mul(8).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("声道比特偏移计算溢出".to_string())
                })?;
                channel_areas.push(MmapChannelArea {
                    channel_index: ch,
                    first_bit_offset,
                    step_bits,
                    byte_offset,
                    stride_bytes: frame_bytes,
                    plane_bytes: total,
                });
            }
            total
        }
        MmapAccessMode::MmapNonInterleaved => {
            let raw_plane = buffer_frames_usize
                .checked_mul(sample_bytes)
                .ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("非交错单声道平面字节溢出".to_string())
                })?;
            let aligned_plane = align_up_usize(raw_plane, caps.dma_alignment_bytes)?;
            let mut offset = 0usize;
            for ch in 0..req.channels {
                let first_bit_offset = offset.checked_mul(8).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("非交错平面比特偏移溢出".to_string())
                })?;
                channel_areas.push(MmapChannelArea {
                    channel_index: ch,
                    first_bit_offset,
                    step_bits: sample_bits,
                    byte_offset: offset,
                    stride_bytes: sample_bytes,
                    plane_bytes: aligned_plane,
                });
                offset = offset.checked_add(aligned_plane).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("非交错总缓冲偏移累加溢出".to_string())
                })?;
            }
            offset
        }
        MmapAccessMode::MmapComplex => {
            let raw_frame_stride = align_up_usize(frame_bytes, caps.dma_alignment_bytes)?;
            let total = buffer_frames_usize
                .checked_mul(raw_frame_stride)
                .ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("复合访问布局总字节计算溢出".to_string())
                })?;
            let step_bits = raw_frame_stride.checked_mul(8).ok_or_else(|| {
                AlsaMmapError::ArithmeticOverflow("复合步进比特计算溢出".to_string())
            })?;
            for ch in 0..req.channels {
                let ch_usize = usize::from(ch);
                let byte_offset = ch_usize.checked_mul(sample_bytes).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("复合布局声道偏移计算溢出".to_string())
                })?;
                let first_bit_offset = byte_offset.checked_mul(8).ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("复合布局比特偏移计算溢出".to_string())
                })?;
                channel_areas.push(MmapChannelArea {
                    channel_index: ch,
                    first_bit_offset,
                    step_bits,
                    byte_offset,
                    stride_bytes: raw_frame_stride,
                    plane_bytes: total,
                });
            }
            total
        }
    };

    let mapped_bytes_page_aligned = align_up_usize(buffer_bytes, caps.mmap_page_size_bytes)?;
    let page_count = mapped_bytes_page_aligned / caps.mmap_page_size_bytes;
    let period_duration_us = frames_to_us(u64::from(period_frames), sample_rate_hz)?;
    let buffer_duration_us = frames_to_us(u64::from(buffer_frames), sample_rate_hz)?;

    let layout = MmapBufferLayout {
        access_mode: req.access_mode,
        channels: req.channels,
        sample_format: req.sample_format,
        period_frames,
        periods,
        buffer_frames,
        frame_bytes,
        period_bytes,
        buffer_bytes,
        mapped_bytes_page_aligned,
        page_count,
        channel_areas,
        period_duration_us,
        buffer_duration_us,
    };

    let mut hash = 14_695_981_039_346_656_037u64;
    hash = fnv1a_u64(hash, req.direction as u64);
    hash = fnv1a_u64(hash, u64::from(sample_rate_hz));
    hash = fnv1a_u64(hash, u64::from(req.channels));
    hash = fnv1a_u64(hash, req.access_mode as u64);
    hash = fnv1a_u64(hash, req.sample_format as u64);
    hash = fnv1a_u64(hash, u64::from(period_frames));
    hash = fnv1a_u64(hash, u64::from(periods));
    hash = fnv1a_u64(hash, u64::from(buffer_frames));
    hash = fnv1a_u64(hash, mapped_bytes_page_aligned as u64);

    Ok(SolvedHwParams {
        direction: req.direction,
        sample_rate_hz,
        channels: req.channels,
        access_mode: req.access_mode,
        sample_format: req.sample_format,
        period_frames,
        periods,
        buffer_frames,
        layout,
        snapped_fields,
        fingerprint: format_fingerprint("alsa-hw-v1", hash),
    })
}

pub fn resolve_sample_byte_offset(
    layout: &MmapBufferLayout,
    channel: u16,
    frame: u32,
) -> Result<usize, AlsaMmapError> {
    if channel >= layout.channels || frame >= layout.buffer_frames {
        return Err(AlsaMmapError::InvalidOffsetCoordinates { channel, frame });
    }
    let area = layout
        .channel_areas
        .get(usize::from(channel))
        .ok_or(AlsaMmapError::InvalidOffsetCoordinates { channel, frame })?;
    let frame_usize = usize::try_from(frame)
        .map_err(|_| AlsaMmapError::ArithmeticOverflow("帧索引转换失败".to_string()))?;
    let delta = frame_usize
        .checked_mul(area.stride_bytes)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("帧步幅字节偏移溢出".to_string()))?;
    let offset = area
        .byte_offset
        .checked_add(delta)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("采样最终字节偏移溢出".to_string()))?;
    let end = offset
        .checked_add(layout.sample_format.physical_bytes())
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("采样结束字节位置溢出".to_string()))?;
    if end > layout.buffer_bytes {
        return Err(AlsaMmapError::InvalidOffsetCoordinates { channel, frame });
    }
    Ok(offset)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwParamsRequest {
    pub avail_min_frames: u32,
    pub start_threshold_frames: u64,
    pub stop_policy: StopThresholdPolicy,
    pub silence_threshold_frames: u32,
    pub silence_size_frames: u64,
    pub period_event: bool,
    pub tstamp_mode: TstampMode,
    pub tstamp_type: TstampType,
    pub align_avail_min_to_period: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedSwParams {
    pub avail_min_frames: u32,
    pub start_threshold_frames: u64,
    pub stop_threshold_frames: u64,
    pub silence_threshold_frames: u32,
    pub silence_size_frames: u64,
    pub boundary_frames: u64,
    pub period_event: bool,
    pub tstamp_mode: TstampMode,
    pub tstamp_type: TstampType,
    pub wakeup_latency_us: u64,
    pub xrun_detection_enabled: bool,
    pub free_wheel_mode: bool,
    pub warnings: Vec<String>,
}

pub fn compute_alsa_boundary(buffer_frames: u32) -> Result<u64, AlsaMmapError> {
    if buffer_frames == 0 {
        return Err(AlsaMmapError::InvalidSwParams(
            "总缓冲帧数必须大于零才能计算边界值".to_string(),
        ));
    }
    let buf = u64::from(buffer_frames);
    let max_half = (i64::MAX as u64) / 2;
    let mut boundary = buf;
    while let Some(next) = boundary.checked_mul(2) {
        if next > max_half {
            break;
        }
        boundary = next;
    }
    Ok(boundary)
}

pub fn solve_sw_params(
    hw: &SolvedHwParams,
    req: &SwParamsRequest,
) -> Result<SolvedSwParams, AlsaMmapError> {
    let boundary_frames = compute_alsa_boundary(hw.buffer_frames)?;
    let mut warnings = Vec::new();

    if req.avail_min_frames == 0 || req.avail_min_frames > hw.buffer_frames {
        return Err(AlsaMmapError::InvalidSwParams(format!(
            "最小可用唤醒阈值 avail_min={} 必须位于 1..={}",
            req.avail_min_frames, hw.buffer_frames
        )));
    }

    let avail_min_frames = if req.align_avail_min_to_period {
        let multiples = req.avail_min_frames.div_ceil(hw.period_frames);
        let aligned = multiples
            .saturating_mul(hw.period_frames)
            .min(hw.buffer_frames);
        if aligned != req.avail_min_frames {
            warnings.push(format!(
                "已将唤醒阈值 avail_min 从 {} 帧对齐至周期整数倍 {} 帧",
                req.avail_min_frames, aligned
            ));
        }
        aligned
    } else {
        if !req.avail_min_frames.is_multiple_of(hw.period_frames) {
            warnings.push("唤醒阈值 avail_min 非周期帧数整数倍，可能导致唤醒抖动增加".to_string());
        }
        req.avail_min_frames
    };

    if req.start_threshold_frames == 0 || req.start_threshold_frames > boundary_frames {
        return Err(AlsaMmapError::InvalidSwParams(format!(
            "启动阈值 start_threshold={} 必须位于 1..={}",
            req.start_threshold_frames, boundary_frames
        )));
    }
    if req.start_threshold_frames > u64::from(hw.buffer_frames) {
        warnings.push("启动阈值大于总缓冲帧数，驱动不会自动启动，需显式调用启动指令".to_string());
    }

    let (stop_threshold_frames, free_wheel_mode) = match req.stop_policy {
        StopThresholdPolicy::AtBufferSize => (u64::from(hw.buffer_frames), false),
        StopThresholdPolicy::AtBoundaryFreeWheel => {
            warnings
                .push("停止阈值已设为边界值，进入自由轮转模式并禁用硬件欠载自动停机".to_string());
            (boundary_frames, true)
        }
        StopThresholdPolicy::ExplicitFrames(frames) => {
            if frames < hw.period_frames {
                return Err(AlsaMmapError::InvalidSwParams(format!(
                    "显式停止阈值 {} 小于单周期帧数 {}",
                    frames, hw.period_frames
                )));
            }
            let frames_u64 = u64::from(frames);
            if frames_u64 > boundary_frames {
                return Err(AlsaMmapError::InvalidSwParams(
                    "显式停止阈值超过边界值上限".to_string(),
                ));
            }
            (frames_u64, frames_u64 >= boundary_frames)
        }
    };

    if req.silence_size_frames == boundary_frames {
        if req.silence_threshold_frames != 0 {
            return Err(AlsaMmapError::InvalidSwParams(
                "连续自动静音模式下静音阈值 silence_threshold 必须为 0".to_string(),
            ));
        }
    } else {
        let sum = u64::from(req.silence_threshold_frames)
            .checked_add(req.silence_size_frames)
            .ok_or_else(|| {
                AlsaMmapError::ArithmeticOverflow("静音阈值与静音长度求和溢出".to_string())
            })?;
        if sum > u64::from(hw.buffer_frames) {
            return Err(AlsaMmapError::InvalidSwParams(format!(
                "静音阈值与静音填充长度之和 {} 超过总缓冲帧数 {}",
                sum, hw.buffer_frames
            )));
        }
    }

    if req.tstamp_mode == TstampMode::None && req.tstamp_type != TstampType::GetTimeOfDay {
        warnings.push("时间戳模式处于关闭状态，所选时钟源类型不会生效".to_string());
    }

    let wakeup_latency_us = frames_to_us(u64::from(avail_min_frames), hw.sample_rate_hz)?;

    Ok(SolvedSwParams {
        avail_min_frames,
        start_threshold_frames: req.start_threshold_frames,
        stop_threshold_frames,
        silence_threshold_frames: req.silence_threshold_frames,
        silence_size_frames: req.silence_size_frames,
        boundary_frames,
        period_event: req.period_event,
        tstamp_mode: req.tstamp_mode,
        tstamp_type: req.tstamp_type,
        wakeup_latency_us,
        xrun_detection_enabled: !free_wheel_mode,
        free_wheel_mode,
        warnings,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MmapRingPointers {
    pub appl_ptr: u64,
    pub hw_ptr: u64,
    pub boundary: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeupEvaluation {
    pub avail_frames: u64,
    pub delay_frames: u64,
    pub should_wake_poll: bool,
    pub xrun_detected: bool,
    pub ready_periods: u32,
    pub ring_fill_ratio_permille: u32,
}

fn circular_forward_distance(from: u64, to: u64, boundary: u64) -> u64 {
    if to >= from {
        to - from
    } else {
        boundary - from + to
    }
}

pub fn evaluate_mmap_wakeup(
    hw: &SolvedHwParams,
    sw: &SolvedSwParams,
    ptrs: &MmapRingPointers,
) -> Result<WakeupEvaluation, AlsaMmapError> {
    if ptrs.boundary == 0 || ptrs.boundary != sw.boundary_frames {
        return Err(AlsaMmapError::InvalidRingPointers(
            "环形指针边界值与软件参数计算边界不一致".to_string(),
        ));
    }
    if ptrs.appl_ptr >= ptrs.boundary || ptrs.hw_ptr >= ptrs.boundary {
        return Err(AlsaMmapError::InvalidRingPointers(
            "应用指针或硬件指针超出边界值范围".to_string(),
        ));
    }

    let buf = u64::from(hw.buffer_frames);
    let half_boundary = ptrs.boundary / 2;

    let (avail_frames, delay_frames, xrun_detected, fill_frames) = match hw.direction {
        PcmDirection::Playback => {
            let ahead = circular_forward_distance(ptrs.hw_ptr, ptrs.appl_ptr, ptrs.boundary);
            if ahead > half_boundary {
                let behind = ptrs.boundary - ahead;
                let avail = buf.saturating_add(behind);
                let xrun = sw.xrun_detection_enabled && avail >= sw.stop_threshold_frames;
                (avail, 0, xrun, 0)
            } else if ahead > buf {
                return Err(AlsaMmapError::InvalidRingPointers(
                    "播放应用指针超前硬件指针超过总缓冲容量".to_string(),
                ));
            } else {
                let avail = buf - ahead;
                let xrun = sw.xrun_detection_enabled && avail >= sw.stop_threshold_frames;
                (avail, ahead, xrun, ahead)
            }
        }
        PcmDirection::Capture => {
            let captured = circular_forward_distance(ptrs.appl_ptr, ptrs.hw_ptr, ptrs.boundary);
            if captured > half_boundary {
                return Err(AlsaMmapError::InvalidRingPointers(
                    "采集应用指针领先于硬件写入指针，状态非法".to_string(),
                ));
            }
            let xrun = sw.xrun_detection_enabled && captured >= sw.stop_threshold_frames;
            (captured, captured, xrun, captured.min(buf))
        }
    };

    let should_wake_poll = xrun_detected || avail_frames >= u64::from(sw.avail_min_frames);
    let ready_periods = u32::try_from(avail_frames / u64::from(hw.period_frames)).saturate_to_u32();
    let fill_permille = u32::try_from((fill_frames.saturating_mul(1000)) / buf).saturate_to_u32();

    Ok(WakeupEvaluation {
        avail_frames,
        delay_frames,
        should_wake_poll,
        xrun_detected,
        ready_periods,
        ring_fill_ratio_permille: fill_permille,
    })
}

trait SaturatingU32 {
    fn saturate_to_u32(self) -> u32;
}

impl SaturatingU32 for Result<u32, std::num::TryFromIntError> {
    fn saturate_to_u32(self) -> u32 {
        match self {
            Ok(v) => v,
            Err(_) => u32::MAX,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunRecoveryPolicy {
    pub max_consecutive_xruns: u32,
    pub max_estrpipe_resume_retries: u32,
    pub silence_prefill_periods: u32,
    pub escalate_to_device_reopen_after_xruns: u32,
    pub sliding_window_ms: u64,
    pub auto_start_after_prefill: bool,
}

impl XrunRecoveryPolicy {
    pub fn validate(&self, hw: &SolvedHwParams) -> Result<(), AlsaMmapError> {
        if self.max_consecutive_xruns == 0 {
            return Err(AlsaMmapError::InvalidRecoveryPolicy(
                "最大连续欠载次数必须大于零".to_string(),
            ));
        }
        if self.escalate_to_device_reopen_after_xruns == 0 {
            return Err(AlsaMmapError::InvalidRecoveryPolicy(
                "触发设备重建的连续欠载阈值必须大于零".to_string(),
            ));
        }
        if self.silence_prefill_periods > hw.periods {
            return Err(AlsaMmapError::InvalidRecoveryPolicy(format!(
                "静音预填充周期数 {} 不可超过总周期数 {}",
                self.silence_prefill_periods, hw.periods
            )));
        }
        if self.sliding_window_ms == 0 {
            return Err(AlsaMmapError::InvalidRecoveryPolicy(
                "欠载统计滑动窗口时长必须大于零毫秒".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryStep {
    AwaitResumeSignal,
    CallSndPcmResume,
    CallSndPcmPrepare,
    PrefillMmapSilence {
        frames: u32,
        bytes: usize,
        periods: u32,
    },
    CallSndPcmStart,
    ReopenDevice,
    NoOpTransient,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub trigger_error: AlsaErrorCode,
    pub from_state: PcmState,
    pub to_state: PcmState,
    pub steps: Vec<RecoveryStep>,
    pub silence_prefill_frames: u32,
    pub silence_prefill_bytes: usize,
    pub requires_reopen: bool,
    pub consecutive_xruns: u32,
    pub diagnostic_message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunRecoveryStateMachine {
    pub hw: SolvedHwParams,
    pub sw: SolvedSwParams,
    pub policy: XrunRecoveryPolicy,
    pub state: PcmState,
    pub total_xruns: u64,
    pub total_suspends: u64,
    pub consecutive_xruns: u32,
    pub estrpipe_retry_count: u32,
    pub total_silence_prefilled_frames: u64,
    pub xrun_timestamps_ms: Vec<u64>,
    pub error_counts: BTreeMap<AlsaErrorCode, u64>,
    pub event_log: Vec<String>,
}

impl XrunRecoveryStateMachine {
    pub fn new(
        hw: SolvedHwParams,
        sw: SolvedSwParams,
        policy: XrunRecoveryPolicy,
    ) -> Result<Self, AlsaMmapError> {
        policy.validate(&hw)?;
        Ok(Self {
            hw,
            sw,
            policy,
            state: PcmState::Setup,
            total_xruns: 0,
            total_suspends: 0,
            consecutive_xruns: 0,
            estrpipe_retry_count: 0,
            total_silence_prefilled_frames: 0,
            xrun_timestamps_ms: Vec::new(),
            error_counts: BTreeMap::new(),
            event_log: Vec::new(),
        })
    }

    pub fn prepare(&mut self) -> Result<(), AlsaMmapError> {
        match self.state {
            PcmState::Setup
            | PcmState::Prepared
            | PcmState::Xrun
            | PcmState::Suspended
            | PcmState::Draining
            | PcmState::Paused => {
                self.state = PcmState::Prepared;
                self.estrpipe_retry_count = 0;
                self.push_log("已执行准备流程并重置环形缓冲指针".to_string());
                Ok(())
            }
            other => Err(AlsaMmapError::InvalidStateTransition {
                current: other,
                action: "准备音频流".to_string(),
            }),
        }
    }

    pub fn start(&mut self) -> Result<(), AlsaMmapError> {
        match self.state {
            PcmState::Prepared => {
                self.state = PcmState::Running;
                self.push_log("音频流已启动并进入运行态".to_string());
                Ok(())
            }
            other => Err(AlsaMmapError::InvalidStateTransition {
                current: other,
                action: "启动音频流".to_string(),
            }),
        }
    }

    pub fn notify_clean_period(&mut self, now_ms: u64) -> Result<(), AlsaMmapError> {
        if self.state != PcmState::Running {
            return Err(AlsaMmapError::InvalidStateTransition {
                current: self.state,
                action: "记录正常周期完成".to_string(),
            });
        }
        self.consecutive_xruns = 0;
        self.estrpipe_retry_count = 0;
        self.prune_window(now_ms);
        Ok(())
    }

    pub fn complete_resume_success(&mut self) -> Result<(), AlsaMmapError> {
        if self.state != PcmState::Suspended {
            return Err(AlsaMmapError::InvalidStateTransition {
                current: self.state,
                action: "确认挂起恢复完成".to_string(),
            });
        }
        self.state = PcmState::Running;
        self.estrpipe_retry_count = 0;
        self.push_log("硬件挂起恢复成功并重回运行态".to_string());
        Ok(())
    }

    pub fn xruns_in_window(&self, now_ms: u64) -> usize {
        let cutoff = now_ms.saturating_sub(self.policy.sliding_window_ms);
        self.xrun_timestamps_ms
            .iter()
            .filter(|&&ts| ts >= cutoff && ts <= now_ms)
            .count()
    }

    pub fn handle_error(
        &mut self,
        code: AlsaErrorCode,
        now_ms: u64,
        resume_supported: bool,
    ) -> Result<RecoveryPlan, AlsaMmapError> {
        let from_state = self.state;
        let count_entry = self.error_counts.entry(code).or_insert(0);
        *count_entry = count_entry.saturating_add(1);

        match code {
            AlsaErrorCode::Eagain | AlsaErrorCode::Eintr => {
                let msg = "收到瞬态中断或暂无可用数据信号，保持当前流状态".to_string();
                self.push_log(msg.clone());
                Ok(RecoveryPlan {
                    trigger_error: code,
                    from_state,
                    to_state: self.state,
                    steps: vec![RecoveryStep::NoOpTransient],
                    silence_prefill_frames: 0,
                    silence_prefill_bytes: 0,
                    requires_reopen: false,
                    consecutive_xruns: self.consecutive_xruns,
                    diagnostic_message: msg,
                })
            }
            AlsaErrorCode::Enodev => {
                self.state = PcmState::Disconnected;
                let msg = "音频设备已断开，需执行设备重新打开与参数重协商".to_string();
                self.push_log(msg.clone());
                Ok(RecoveryPlan {
                    trigger_error: code,
                    from_state,
                    to_state: self.state,
                    steps: vec![RecoveryStep::ReopenDevice],
                    silence_prefill_frames: 0,
                    silence_prefill_bytes: 0,
                    requires_reopen: true,
                    consecutive_xruns: self.consecutive_xruns,
                    diagnostic_message: msg,
                })
            }
            AlsaErrorCode::Ebadfd => {
                self.state = PcmState::Prepared;
                let msg = "流句柄处于异常状态，已执行准备复位".to_string();
                self.push_log(msg.clone());
                Ok(RecoveryPlan {
                    trigger_error: code,
                    from_state,
                    to_state: self.state,
                    steps: vec![RecoveryStep::CallSndPcmPrepare],
                    silence_prefill_frames: 0,
                    silence_prefill_bytes: 0,
                    requires_reopen: false,
                    consecutive_xruns: self.consecutive_xruns,
                    diagnostic_message: msg,
                })
            }
            AlsaErrorCode::Epipe => {
                self.total_xruns = self.total_xruns.saturating_add(1);
                self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);
                self.xrun_timestamps_ms.push(now_ms);
                self.prune_window(now_ms);
                self.state = PcmState::Xrun;

                if self.consecutive_xruns >= self.policy.escalate_to_device_reopen_after_xruns {
                    self.state = PcmState::Disconnected;
                    let msg = format!(
                        "连续欠载或溢出达 {} 次，已升级为重新打开设备",
                        self.consecutive_xruns
                    );
                    self.push_log(msg.clone());
                    return Ok(RecoveryPlan {
                        trigger_error: code,
                        from_state,
                        to_state: self.state,
                        steps: vec![RecoveryStep::ReopenDevice],
                        silence_prefill_frames: 0,
                        silence_prefill_bytes: 0,
                        requires_reopen: true,
                        consecutive_xruns: self.consecutive_xruns,
                        diagnostic_message: msg,
                    });
                }

                let (steps, prefill_frames, prefill_bytes, to_state) =
                    self.build_prepare_and_prefill_steps()?;
                self.state = to_state;
                let msg = format!(
                    "检测到欠载或溢出异常，已完成准备恢复并预填充 {} 帧静音",
                    prefill_frames
                );
                self.push_log(msg.clone());
                Ok(RecoveryPlan {
                    trigger_error: code,
                    from_state,
                    to_state,
                    steps,
                    silence_prefill_frames: prefill_frames,
                    silence_prefill_bytes: prefill_bytes,
                    requires_reopen: false,
                    consecutive_xruns: self.consecutive_xruns,
                    diagnostic_message: msg,
                })
            }
            AlsaErrorCode::Estrpipe => {
                self.total_suspends = self.total_suspends.saturating_add(1);
                self.state = PcmState::Suspended;

                if resume_supported
                    && self.estrpipe_retry_count < self.policy.max_estrpipe_resume_retries
                {
                    self.estrpipe_retry_count = self.estrpipe_retry_count.saturating_add(1);
                    let msg = format!(
                        "音频设备进入挂起态，发起第 {} 次硬件恢复重试",
                        self.estrpipe_retry_count
                    );
                    self.push_log(msg.clone());
                    return Ok(RecoveryPlan {
                        trigger_error: code,
                        from_state,
                        to_state: PcmState::Suspended,
                        steps: vec![
                            RecoveryStep::AwaitResumeSignal,
                            RecoveryStep::CallSndPcmResume,
                        ],
                        silence_prefill_frames: 0,
                        silence_prefill_bytes: 0,
                        requires_reopen: false,
                        consecutive_xruns: self.consecutive_xruns,
                        diagnostic_message: msg,
                    });
                }

                self.estrpipe_retry_count = 0;
                let (steps, prefill_frames, prefill_bytes, to_state) =
                    self.build_prepare_and_prefill_steps()?;
                self.state = to_state;
                let msg = format!(
                    "硬件挂起恢复不可用或重试耗尽，已回退至准备流程并预填充 {} 帧静音",
                    prefill_frames
                );
                self.push_log(msg.clone());
                Ok(RecoveryPlan {
                    trigger_error: code,
                    from_state,
                    to_state,
                    steps,
                    silence_prefill_frames: prefill_frames,
                    silence_prefill_bytes: prefill_bytes,
                    requires_reopen: false,
                    consecutive_xruns: self.consecutive_xruns,
                    diagnostic_message: msg,
                })
            }
        }
    }

    fn build_prepare_and_prefill_steps(
        &mut self,
    ) -> Result<(Vec<RecoveryStep>, u32, usize, PcmState), AlsaMmapError> {
        let mut steps = vec![RecoveryStep::CallSndPcmPrepare];
        let mut prefill_frames = 0u32;
        let mut prefill_bytes = 0usize;

        if self.hw.direction == PcmDirection::Playback && self.policy.silence_prefill_periods > 0 {
            let periods = self.policy.silence_prefill_periods.min(self.hw.periods);
            prefill_frames = self.hw.period_frames.checked_mul(periods).ok_or_else(|| {
                AlsaMmapError::ArithmeticOverflow("静音预填充帧数溢出".to_string())
            })?;
            let frames_usize = usize::try_from(prefill_frames).map_err(|_| {
                AlsaMmapError::ArithmeticOverflow("静音预填充帧数转换溢出".to_string())
            })?;
            prefill_bytes = frames_usize
                .checked_mul(self.hw.layout.frame_bytes)
                .ok_or_else(|| {
                    AlsaMmapError::ArithmeticOverflow("静音预填充字节溢出".to_string())
                })?;
            self.total_silence_prefilled_frames = self
                .total_silence_prefilled_frames
                .saturating_add(u64::from(prefill_frames));
            steps.push(RecoveryStep::PrefillMmapSilence {
                frames: prefill_frames,
                bytes: prefill_bytes,
                periods,
            });
        }

        let to_state = if self.policy.auto_start_after_prefill {
            if self.hw.direction == PcmDirection::Playback
                && u64::from(prefill_frames) >= self.sw.start_threshold_frames
            {
                PcmState::Running
            } else {
                steps.push(RecoveryStep::CallSndPcmStart);
                PcmState::Running
            }
        } else {
            PcmState::Prepared
        };

        Ok((steps, prefill_frames, prefill_bytes, to_state))
    }

    fn prune_window(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.policy.sliding_window_ms);
        self.xrun_timestamps_ms.retain(|&ts| ts >= cutoff);
    }

    fn push_log(&mut self, entry: String) {
        if self.event_log.len() >= 128 {
            self.event_log.remove(0);
        }
        self.event_log.push(entry);
    }

    pub fn state_fingerprint(&self) -> String {
        let mut hash = 14_695_981_039_346_656_037u64;
        hash = fnv1a_update(hash, self.hw.fingerprint.as_bytes());
        hash = fnv1a_u64(hash, self.state as u64);
        hash = fnv1a_u64(hash, self.total_xruns);
        hash = fnv1a_u64(hash, self.total_suspends);
        hash = fnv1a_u64(hash, u64::from(self.consecutive_xruns));
        hash = fnv1a_u64(hash, self.total_silence_prefilled_frames);
        format_fingerprint("alsa-mmap-v1", hash)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexStreamEndpoint {
    pub stream_id: String,
    pub card_index: u32,
    pub device_index: u32,
    pub subdevice_index: u32,
    pub clock_domain_id: String,
    pub hw: SolvedHwParams,
    pub sw: SolvedSwParams,
    pub state: PcmState,
    pub supports_hw_sync_start: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexLinkPolicy {
    pub require_same_card: bool,
    pub require_same_clock_domain: bool,
    pub require_matching_period_frames: bool,
    pub require_matching_buffer_frames: bool,
    pub require_matching_sample_rate: bool,
    pub max_phase_drift_frames: u32,
    pub allow_software_fallback_sync: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexInterlockReport {
    pub link_mode: DuplexLinkMode,
    pub master_stream_id: String,
    pub slave_stream_id: String,
    pub sample_rate_hz: u32,
    pub period_frames: u32,
    pub playback_prefill_frames: u32,
    pub capture_trigger_order: Vec<String>,
    pub round_trip_latency_frames: u32,
    pub round_trip_latency_us: u64,
    pub clock_domain_id: String,
    pub checks_passed: BTreeSet<String>,
    pub warnings: Vec<String>,
    pub fingerprint: String,
}

pub fn validate_duplex_pcm_link(
    playback: &DuplexStreamEndpoint,
    capture: &DuplexStreamEndpoint,
    policy: &DuplexLinkPolicy,
) -> Result<DuplexInterlockReport, AlsaMmapError> {
    if playback.stream_id.trim().is_empty() || capture.stream_id.trim().is_empty() {
        return Err(AlsaMmapError::DuplexInterlockRejected(
            "播放端与采集端流标识均不可为空".to_string(),
        ));
    }
    if playback.stream_id == capture.stream_id {
        return Err(AlsaMmapError::DuplexInterlockRejected(
            "播放端与采集端流标识重复，无法建立联锁".to_string(),
        ));
    }
    if playback.hw.direction != PcmDirection::Playback {
        return Err(AlsaMmapError::DuplexInterlockRejected(
            "播放端点方向必须为播放方向".to_string(),
        ));
    }
    if capture.hw.direction != PcmDirection::Capture {
        return Err(AlsaMmapError::DuplexInterlockRejected(
            "采集端点方向必须为采集方向".to_string(),
        ));
    }

    let valid_link_state = |s: PcmState| matches!(s, PcmState::Setup | PcmState::Prepared);
    if !valid_link_state(playback.state) || !valid_link_state(capture.state) {
        return Err(AlsaMmapError::DuplexInterlockRejected(
            "建立全双工联锁前播放端与采集端必须处于配置态或准备态".to_string(),
        ));
    }

    let mut checks_passed = BTreeSet::new();
    let mut warnings = Vec::new();
    checks_passed.insert("direction_and_state".to_string());

    if policy.require_matching_sample_rate
        && playback.hw.sample_rate_hz != capture.hw.sample_rate_hz
    {
        return Err(AlsaMmapError::DuplexInterlockRejected(format!(
            "播放采样率 {} Hz 与采集采样率 {} Hz 不一致",
            playback.hw.sample_rate_hz, capture.hw.sample_rate_hz
        )));
    }
    checks_passed.insert("sample_rate".to_string());

    if policy.require_matching_period_frames
        && playback.hw.period_frames != capture.hw.period_frames
    {
        return Err(AlsaMmapError::DuplexInterlockRejected(format!(
            "播放周期帧数 {} 与采集周期帧数 {} 不一致",
            playback.hw.period_frames, capture.hw.period_frames
        )));
    }
    checks_passed.insert("period_frames".to_string());

    if policy.require_matching_buffer_frames
        && playback.hw.buffer_frames != capture.hw.buffer_frames
    {
        return Err(AlsaMmapError::DuplexInterlockRejected(format!(
            "播放总缓冲帧数 {} 与采集总缓冲帧数 {} 不一致",
            playback.hw.buffer_frames, capture.hw.buffer_frames
        )));
    }
    checks_passed.insert("buffer_frames".to_string());

    let same_card = playback.card_index == capture.card_index;
    let same_clock = !playback.clock_domain_id.trim().is_empty()
        && playback.clock_domain_id == capture.clock_domain_id;
    let hw_sync_capable = playback.supports_hw_sync_start && capture.supports_hw_sync_start;

    let link_mode = if same_card && same_clock && hw_sync_capable {
        checks_passed.insert("hardware_pcm_link".to_string());
        DuplexLinkMode::HardwarePcmLink
    } else {
        if policy.require_same_card && !same_card {
            if !policy.allow_software_fallback_sync {
                return Err(AlsaMmapError::DuplexInterlockRejected(format!(
                    "播放声卡编号 {} 与采集声卡编号 {} 不一致，禁止跨卡硬件联锁",
                    playback.card_index, capture.card_index
                )));
            }
            warnings.push("播放与采集位于不同声卡，已降级为软件协同启动模式".to_string());
        }
        if policy.require_same_clock_domain && !same_clock {
            if !policy.allow_software_fallback_sync {
                return Err(AlsaMmapError::DuplexInterlockRejected(
                    "播放端与采集端不属于同一硬件时钟域，禁止联锁".to_string(),
                ));
            }
            warnings.push("两端时钟域不同，需启用软件异步重采样以防漂移".to_string());
        }
        if !hw_sync_capable {
            if !policy.allow_software_fallback_sync {
                return Err(AlsaMmapError::DuplexInterlockRejected(
                    "硬件驱动不支持同步触发启动且未允许软件回退".to_string(),
                ));
            }
            warnings.push("驱动不支持硬件同步触发，已切换为软件协同启动".to_string());
        }
        checks_passed.insert("software_fallback_sync".to_string());
        DuplexLinkMode::SoftwareCoordinatedStart
    };

    let playback_prefill_frames = playback
        .hw
        .period_frames
        .max(u32::try_from(playback.sw.start_threshold_frames).saturate_to_u32())
        .min(playback.hw.buffer_frames);

    let capture_trigger_order = match link_mode {
        DuplexLinkMode::HardwarePcmLink => vec![
            format!("准备播放流 {}", playback.stream_id),
            format!("准备采集流 {}", capture.stream_id),
            format!(
                "播放流 {} 预填充 {} 帧静音",
                playback.stream_id, playback_prefill_frames
            ),
            format!(
                "建立硬件联锁 {} -> {}",
                capture.stream_id, playback.stream_id
            ),
            format!("触发主控采集流 {} 同步启动双工", capture.stream_id),
        ],
        DuplexLinkMode::SoftwareCoordinatedStart => vec![
            format!("准备播放流 {}", playback.stream_id),
            format!("准备采集流 {}", capture.stream_id),
            format!(
                "播放流 {} 预填充 {} 帧静音",
                playback.stream_id, playback_prefill_frames
            ),
            format!("软件启动采集流 {}", capture.stream_id),
            format!("软件启动播放流 {}", playback.stream_id),
        ],
    };

    let round_trip_latency_frames = playback
        .hw
        .buffer_frames
        .checked_add(capture.hw.period_frames)
        .ok_or_else(|| AlsaMmapError::ArithmeticOverflow("全双工往返延迟帧数溢出".to_string()))?;
    let round_trip_latency_us = frames_to_us(
        u64::from(round_trip_latency_frames),
        playback.hw.sample_rate_hz,
    )?;

    let mut hash = 14_695_981_039_346_656_037u64;
    hash = fnv1a_u64(hash, link_mode as u64);
    hash = fnv1a_update(hash, playback.stream_id.as_bytes());
    hash = fnv1a_update(hash, capture.stream_id.as_bytes());
    hash = fnv1a_u64(hash, u64::from(playback.hw.sample_rate_hz));
    hash = fnv1a_u64(hash, u64::from(round_trip_latency_frames));

    Ok(DuplexInterlockReport {
        link_mode,
        master_stream_id: capture.stream_id.clone(),
        slave_stream_id: playback.stream_id.clone(),
        sample_rate_hz: playback.hw.sample_rate_hz,
        period_frames: playback.hw.period_frames,
        playback_prefill_frames,
        capture_trigger_order,
        round_trip_latency_frames,
        round_trip_latency_us,
        clock_domain_id: playback.clock_domain_id.clone(),
        checks_passed,
        warnings,
        fingerprint: format_fingerprint("alsa-link-v1", hash),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexDriftReport {
    pub signed_drift_frames: i64,
    pub abs_drift_frames: u64,
    pub within_tolerance: bool,
    pub resync_required: bool,
}

pub fn check_duplex_phase_drift(
    playback_ptrs: &MmapRingPointers,
    capture_ptrs: &MmapRingPointers,
    policy: &DuplexLinkPolicy,
) -> Result<DuplexDriftReport, AlsaMmapError> {
    if playback_ptrs.boundary == 0 || playback_ptrs.boundary != capture_ptrs.boundary {
        return Err(AlsaMmapError::DuplexDriftInvalid(
            "播放与采集指针边界值不一致或为零，无法计算相位漂移".to_string(),
        ));
    }
    let boundary = playback_ptrs.boundary;
    if playback_ptrs.hw_ptr >= boundary || capture_ptrs.hw_ptr >= boundary {
        return Err(AlsaMmapError::DuplexDriftInvalid(
            "硬件指针超出边界值范围".to_string(),
        ));
    }
    let forward = circular_forward_distance(capture_ptrs.hw_ptr, playback_ptrs.hw_ptr, boundary);
    let half = boundary / 2;
    let signed_drift_frames = if forward <= half {
        i64::try_from(forward)
            .map_err(|_| AlsaMmapError::ArithmeticOverflow("正向相位漂移值溢出".to_string()))?
    } else {
        let backward = boundary - forward;
        let backward_i64 = i64::try_from(backward)
            .map_err(|_| AlsaMmapError::ArithmeticOverflow("负向相位漂移值溢出".to_string()))?;
        -backward_i64
    };
    let abs_drift_frames = signed_drift_frames.unsigned_abs();
    let within_tolerance = abs_drift_frames <= u64::from(policy.max_phase_drift_frames);

    Ok(DuplexDriftReport {
        signed_drift_frames,
        abs_drift_frames,
        within_tolerance,
        resync_required: !within_tolerance,
    })
}

#[cfg(test)]
mod tests;
