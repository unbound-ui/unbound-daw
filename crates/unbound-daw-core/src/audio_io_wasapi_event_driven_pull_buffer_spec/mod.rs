use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const HNS_PER_SECOND: u128 = 10_000_000;
const DMA_ALIGNMENT_BYTES: u64 = 128;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_CHANNELS: u16 = 32;
const MIN_PERIOD_FLOOR_HNS: u64 = 1_000;
const MAX_PERIOD_CEIL_HNS: u64 = 2_000_000;
const MAX_NEGOTIATION_RETRIES: u32 = 6;
const MAX_HOT_SWAP_RETRIES: u32 = 5;
const FALLBACK_SAMPLE_RATES: [u32; 5] = [48_000, 44_100, 96_000, 88_200, 192_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiHresult {
    Ok,
    BufferSizeNotAligned,
    DeviceInvalidated,
    InvalidDevicePeriod,
    UnsupportedFormat,
    DeviceInUse,
    BufferTooLarge,
    NotInitialized,
    ServiceNotRunning,
    AccessDenied,
    Unknown(u32),
}

impl WasapiHresult {
    pub fn code(self) -> u32 {
        match self {
            Self::Ok => 0x0000_0000,
            Self::BufferSizeNotAligned => 0x8889_0019,
            Self::DeviceInvalidated => 0x8889_0004,
            Self::InvalidDevicePeriod => 0x8889_0020,
            Self::UnsupportedFormat => 0x8889_0008,
            Self::DeviceInUse => 0x8889_000A,
            Self::BufferTooLarge => 0x8889_0006,
            Self::NotInitialized => 0x8889_0001,
            Self::ServiceNotRunning => 0x8889_0010,
            Self::AccessDenied => 0x8007_0005,
            Self::Unknown(raw) => raw,
        }
    }

    pub fn from_code(raw: u32) -> Self {
        match raw {
            0x0000_0000 => Self::Ok,
            0x8889_0019 => Self::BufferSizeNotAligned,
            0x8889_0004 => Self::DeviceInvalidated,
            0x8889_0020 => Self::InvalidDevicePeriod,
            0x8889_0008 => Self::UnsupportedFormat,
            0x8889_000A => Self::DeviceInUse,
            0x8889_0006 => Self::BufferTooLarge,
            0x8889_0001 => Self::NotInitialized,
            0x8889_0010 => Self::ServiceNotRunning,
            0x8007_0005 => Self::AccessDenied,
            other => Self::Unknown(other),
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Self::Ok => "操作成功",
            Self::BufferSizeNotAligned => "缓冲区大小未按硬件 DMA 边界对齐",
            Self::DeviceInvalidated => "音频端点设备已失效或被拔出",
            Self::InvalidDevicePeriod => "设备周期超出硬件允许范围",
            Self::UnsupportedFormat => "设备不支持请求的独占音频格式",
            Self::DeviceInUse => "音频端点设备正被其他独占应用占用",
            Self::BufferTooLarge => "请求的缓冲区帧数超出设备上限",
            Self::NotInitialized => "音频客户端尚未初始化",
            Self::ServiceNotRunning => "Windows 音频服务未运行",
            Self::AccessDenied => "访问音频设备或线程优先级权限被拒绝",
            Self::Unknown(_) => "未知的 WASAPI 错误代码",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WasapiError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBitDepth {
        format: AudioSampleFormat,
        valid_bits: u16,
        container_bits: u16,
    },
    InvalidBufferFrames {
        frames: u32,
        reason: String,
    },
    InvalidPeriod {
        period_hns: u64,
        min_hns: u64,
        max_hns: u64,
    },
    AlignmentFailed {
        requested_frames: u32,
        retries: u32,
        last_hresult: WasapiHresult,
    },
    UnsupportedFormat {
        preferred: WaveFormatSpec,
        rejected_count: usize,
    },
    MmcssRegistrationFailed {
        task_class: MmcssTaskClass,
        reason: String,
    },
    InvalidStateTransition {
        from: HotSwapState,
        event: String,
        reason: String,
    },
    NoAvailableEndpoint {
        blacklisted_count: usize,
    },
    HotSwapExhausted {
        attempts: u32,
        last_error: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for WasapiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 无效，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
                )
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数 {ch} 无效，必须在 1 至 {MAX_CHANNELS} 之间")
            }
            Self::InvalidBitDepth {
                format,
                valid_bits,
                container_bits,
            } => {
                write!(
                    f,
                    "格式 {format:?} 的位深配置无效：有效位深 {valid_bits}，容器位深 {container_bits}"
                )
            }
            Self::InvalidBufferFrames { frames, reason } => {
                write!(f, "缓冲帧数 {frames} 无效：{reason}")
            }
            Self::InvalidPeriod {
                period_hns,
                min_hns,
                max_hns,
            } => {
                write!(
                    f,
                    "设备周期 {period_hns} hns 无效，允许范围为 {min_hns} 至 {max_hns} hns"
                )
            }
            Self::AlignmentFailed {
                requested_frames,
                retries,
                last_hresult,
            } => {
                write!(
                    f,
                    "独占缓冲对齐重协商失败（请求 {requested_frames} 帧，重试 {retries} 次，错误：{}）",
                    last_hresult.describe()
                )
            }
            Self::UnsupportedFormat {
                preferred,
                rejected_count,
            } => {
                write!(
                    f,
                    "未找到兼容的独占音频格式（首选 {} Hz / {} 声道 / {:?}，已拒绝 {rejected_count} 个候选格式）",
                    preferred.sample_rate_hz, preferred.channels, preferred.format
                )
            }
            Self::MmcssRegistrationFailed { task_class, reason } => {
                write!(f, "MMCSS 线程类 {task_class:?} 注册失败：{reason}")
            }
            Self::InvalidStateTransition {
                from,
                event,
                reason,
            } => {
                write!(
                    f,
                    "热切换状态机非法迁移：当前状态 {from:?}，事件 {event}，原因：{reason}"
                )
            }
            Self::NoAvailableEndpoint { blacklisted_count } => {
                write!(
                    f,
                    "没有可用的健康音频端点（当前已隔离 {blacklisted_count} 个失效端点）"
                )
            }
            Self::HotSwapExhausted {
                attempts,
                last_error,
            } => {
                write!(
                    f,
                    "设备热切换重试耗尽（已尝试 {attempts} 次，最后错误：{last_error}）"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生算术溢出：{context}")
            }
        }
    }
}

impl std::error::Error for WasapiError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioSampleFormat {
    Float32,
    Pcm24In32,
    Pcm32Int,
    Pcm24Packed,
    Pcm16,
}

impl AudioSampleFormat {
    pub fn container_bits(self) -> u16 {
        match self {
            Self::Float32 => 32,
            Self::Pcm24In32 => 32,
            Self::Pcm32Int => 32,
            Self::Pcm24Packed => 24,
            Self::Pcm16 => 16,
        }
    }

    pub fn default_valid_bits(self) -> u16 {
        match self {
            Self::Float32 => 32,
            Self::Pcm24In32 => 24,
            Self::Pcm32Int => 32,
            Self::Pcm24Packed => 24,
            Self::Pcm16 => 16,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Float32 => "IEEE Float32",
            Self::Pcm24In32 => "PCM 24-in-32",
            Self::Pcm32Int => "PCM 32-bit",
            Self::Pcm24Packed => "PCM 24-bit",
            Self::Pcm16 => "PCM 16-bit",
        }
    }

    pub fn fallback_order() -> [Self; 5] {
        [
            Self::Float32,
            Self::Pcm24In32,
            Self::Pcm32Int,
            Self::Pcm24Packed,
            Self::Pcm16,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaveFormatSpec {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: AudioSampleFormat,
    pub valid_bits_per_sample: u16,
    pub container_bits_per_sample: u16,
    pub channel_mask: u32,
}

impl WaveFormatSpec {
    pub fn new(sample_rate_hz: u32, channels: u16, format: AudioSampleFormat) -> Self {
        let channel_mask = default_channel_mask(channels);
        Self {
            sample_rate_hz,
            channels,
            format,
            valid_bits_per_sample: format.default_valid_bits(),
            container_bits_per_sample: format.container_bits(),
            channel_mask,
        }
    }

    pub fn validate(self) -> Result<(), WasapiError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(WasapiError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(WasapiError::InvalidChannelCount(self.channels));
        }
        let expected_container = self.format.container_bits();
        let valid_ok = match self.format {
            AudioSampleFormat::Pcm24In32 => {
                self.container_bits_per_sample == 32
                    && self.valid_bits_per_sample > 0
                    && self.valid_bits_per_sample <= 24
            }
            AudioSampleFormat::Float32
            | AudioSampleFormat::Pcm32Int
            | AudioSampleFormat::Pcm24Packed
            | AudioSampleFormat::Pcm16 => {
                self.container_bits_per_sample == expected_container
                    && self.valid_bits_per_sample == expected_container
            }
        };
        if !valid_ok {
            return Err(WasapiError::InvalidBitDepth {
                format: self.format,
                valid_bits: self.valid_bits_per_sample,
                container_bits: self.container_bits_per_sample,
            });
        }
        Ok(())
    }

    pub fn block_align_bytes(self) -> Result<u16, WasapiError> {
        self.validate()?;
        let bytes_per_sample = self.container_bits_per_sample / 8;
        self.channels
            .checked_mul(bytes_per_sample)
            .ok_or(WasapiError::ArithmeticOverflow {
                context: "计算块对齐字节数",
            })
    }

    pub fn bytes_per_second(self) -> Result<u32, WasapiError> {
        let block_align = u32::from(self.block_align_bytes()?);
        self.sample_rate_hz
            .checked_mul(block_align)
            .ok_or(WasapiError::ArithmeticOverflow {
                context: "计算每秒字节数",
            })
    }

    pub fn key(self) -> String {
        format!(
            "{}Hz/{}ch/{}/{}-in-{}",
            self.sample_rate_hz,
            self.channels,
            self.format.display_name(),
            self.valid_bits_per_sample,
            self.container_bits_per_sample
        )
    }
}

fn default_channel_mask(channels: u16) -> u32 {
    match channels {
        1 => 0x04,
        2 => 0x03,
        4 => 0x33,
        6 => 0x3F,
        8 => 0x63F,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatProbeKind {
    ExactMatch,
    FormatFallback,
    SampleRateFallback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatProbeReport {
    pub selected: WaveFormatSpec,
    pub match_kind: FormatProbeKind,
    pub probed_candidates: Vec<String>,
    pub rejected_reasons: BTreeMap<String, String>,
    pub message: String,
}

pub fn probe_exclusive_format(
    preferred: WaveFormatSpec,
    supported: &[WaveFormatSpec],
    allow_sample_rate_fallback: bool,
) -> Result<FormatProbeReport, WasapiError> {
    preferred.validate()?;
    let mut probed_candidates = Vec::new();
    let mut rejected_reasons = BTreeMap::new();
    let mut valid_supported = BTreeSet::new();

    for candidate in supported {
        if let Err(err) = candidate.validate() {
            rejected_reasons.insert(candidate.key(), err.to_string());
        } else {
            valid_supported.insert(*candidate);
        }
    }

    probed_candidates.push(preferred.key());
    if valid_supported.contains(&preferred) {
        return Ok(FormatProbeReport {
            selected: preferred,
            match_kind: FormatProbeKind::ExactMatch,
            probed_candidates,
            rejected_reasons,
            message: format!("已精确匹配首选独占格式：{}", preferred.key()),
        });
    }
    rejected_reasons.insert(
        preferred.key(),
        "设备未在独占模式支持列表中声明该首选格式".to_string(),
    );

    for fmt_kind in AudioSampleFormat::fallback_order() {
        let candidate = WaveFormatSpec::new(preferred.sample_rate_hz, preferred.channels, fmt_kind);
        if candidate == preferred {
            continue;
        }
        probed_candidates.push(candidate.key());
        if valid_supported.contains(&candidate) {
            return Ok(FormatProbeReport {
                selected: candidate,
                match_kind: FormatProbeKind::FormatFallback,
                probed_candidates,
                rejected_reasons,
                message: format!(
                    "首选格式 {} 不受支持，已按同采样率回退至 {}",
                    preferred.key(),
                    candidate.key()
                ),
            });
        }
        rejected_reasons
            .entry(candidate.key())
            .or_insert_with(|| "设备不支持该采样格式回退候选".to_string());
    }

    if allow_sample_rate_fallback {
        for rate in FALLBACK_SAMPLE_RATES {
            if rate == preferred.sample_rate_hz {
                continue;
            }
            for fmt_kind in AudioSampleFormat::fallback_order() {
                let candidate = WaveFormatSpec::new(rate, preferred.channels, fmt_kind);
                probed_candidates.push(candidate.key());
                if valid_supported.contains(&candidate) {
                    return Ok(FormatProbeReport {
                        selected: candidate,
                        match_kind: FormatProbeKind::SampleRateFallback,
                        probed_candidates,
                        rejected_reasons,
                        message: format!(
                            "首选采样率 {} Hz 无兼容格式，已回退至 {}",
                            preferred.sample_rate_hz,
                            candidate.key()
                        ),
                    });
                }
                rejected_reasons
                    .entry(candidate.key())
                    .or_insert_with(|| "设备不支持该采样率与格式组合".to_string());
            }
        }
    }

    Err(WasapiError::UnsupportedFormat {
        preferred,
        rejected_count: rejected_reasons.len(),
    })
}

pub fn frames_to_hns(frames: u32, sample_rate_hz: u32) -> Result<u64, WasapiError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(WasapiError::InvalidSampleRate(sample_rate_hz));
    }
    if frames == 0 {
        return Err(WasapiError::InvalidBufferFrames {
            frames,
            reason: "帧数必须大于零".to_string(),
        });
    }
    let numerator =
        u128::from(frames)
            .checked_mul(HNS_PER_SECOND)
            .ok_or(WasapiError::ArithmeticOverflow {
                context: "帧数换算为参考时间",
            })?;
    let rate = u128::from(sample_rate_hz);
    let rounded = numerator
        .checked_add(rate / 2)
        .ok_or(WasapiError::ArithmeticOverflow {
            context: "参考时间四舍五入",
        })?
        / rate;
    u64::try_from(rounded).map_err(|_| WasapiError::ArithmeticOverflow {
        context: "参考时间超出 u64 范围",
    })
}

pub fn hns_to_frames(period_hns: u64, sample_rate_hz: u32) -> Result<u32, WasapiError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(WasapiError::InvalidSampleRate(sample_rate_hz));
    }
    if period_hns == 0 {
        return Err(WasapiError::InvalidPeriod {
            period_hns,
            min_hns: MIN_PERIOD_FLOOR_HNS,
            max_hns: MAX_PERIOD_CEIL_HNS,
        });
    }
    let numerator = u128::from(period_hns)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(WasapiError::ArithmeticOverflow {
            context: "参考时间换算为帧数",
        })?;
    let rounded =
        numerator
            .checked_add(HNS_PER_SECOND / 2)
            .ok_or(WasapiError::ArithmeticOverflow {
                context: "帧数四舍五入",
            })?
            / HNS_PER_SECOND;
    let frames = u32::try_from(rounded).map_err(|_| WasapiError::ArithmeticOverflow {
        context: "帧数超出 u32 范围",
    })?;
    if frames == 0 {
        return Err(WasapiError::InvalidBufferFrames {
            frames: 0,
            reason: "由周期换算出的帧数为零".to_string(),
        });
    }
    Ok(frames)
}

pub fn align_frames_to_dma(raw_frames: u32, block_align_bytes: u16) -> Result<u32, WasapiError> {
    if raw_frames == 0 {
        return Err(WasapiError::InvalidBufferFrames {
            frames: 0,
            reason: "原始缓冲帧数必须大于零".to_string(),
        });
    }
    if block_align_bytes == 0 {
        return Err(WasapiError::InvalidBufferFrames {
            frames: raw_frames,
            reason: "块对齐字节数必须大于零".to_string(),
        });
    }
    let raw_bytes = u64::from(raw_frames)
        .checked_mul(u64::from(block_align_bytes))
        .ok_or(WasapiError::ArithmeticOverflow {
            context: "计算原始缓冲区字节数",
        })?;
    let remainder = raw_bytes % DMA_ALIGNMENT_BYTES;
    let aligned_bytes = if remainder == 0 {
        raw_bytes
    } else {
        raw_bytes
            .checked_add(DMA_ALIGNMENT_BYTES - remainder)
            .ok_or(WasapiError::ArithmeticOverflow {
                context: "DMA 128 字节边界向上对齐",
            })?
    };
    let align_u64 = u64::from(block_align_bytes);
    let aligned_frames = (aligned_bytes + align_u64 - 1) / align_u64;
    u32::try_from(aligned_frames).map_err(|_| WasapiError::ArithmeticOverflow {
        context: "对齐后的帧数超出 u32 范围",
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BufferNegotiationConfig {
    pub requested_frames: u32,
    pub format: WaveFormatSpec,
    pub min_device_period_hns: u64,
    pub default_device_period_hns: u64,
    pub max_retries: u32,
}

impl BufferNegotiationConfig {
    pub fn validate(&self) -> Result<(), WasapiError> {
        self.format.validate()?;
        if self.requested_frames == 0 {
            return Err(WasapiError::InvalidBufferFrames {
                frames: 0,
                reason: "请求的缓冲帧数必须大于零".to_string(),
            });
        }
        if self.min_device_period_hns < MIN_PERIOD_FLOOR_HNS
            || self.min_device_period_hns > MAX_PERIOD_CEIL_HNS
        {
            return Err(WasapiError::InvalidPeriod {
                period_hns: self.min_device_period_hns,
                min_hns: MIN_PERIOD_FLOOR_HNS,
                max_hns: MAX_PERIOD_CEIL_HNS,
            });
        }
        if self.default_device_period_hns < self.min_device_period_hns
            || self.default_device_period_hns > MAX_PERIOD_CEIL_HNS
        {
            return Err(WasapiError::InvalidPeriod {
                period_hns: self.default_device_period_hns,
                min_hns: self.min_device_period_hns,
                max_hns: MAX_PERIOD_CEIL_HNS,
            });
        }
        if self.max_retries == 0 || self.max_retries > MAX_NEGOTIATION_RETRIES {
            return Err(WasapiError::InvalidBufferFrames {
                frames: self.requested_frames,
                reason: format!("重协商最大重试次数必须在 1 至 {MAX_NEGOTIATION_RETRIES} 之间"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BufferNegotiationStep {
    pub attempt: u32,
    pub requested_period_hns: u64,
    pub proposed_frames: u32,
    pub hresult: WasapiHresult,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BufferNegotiationOutcome {
    pub aligned_frames: u32,
    pub aligned_period_hns: u64,
    pub buffer_size_bytes: u64,
    pub dma_aligned: bool,
    pub renegotiated: bool,
    pub steps: Vec<BufferNegotiationStep>,
}

pub fn negotiate_exclusive_buffer(
    config: &BufferNegotiationConfig,
    simulate_initial_unaligned: bool,
) -> Result<BufferNegotiationOutcome, WasapiError> {
    config.validate()?;
    let block_align = config.format.block_align_bytes()?;
    let mut period_hns = frames_to_hns(config.requested_frames, config.format.sample_rate_hz)?;
    if period_hns < config.min_device_period_hns {
        period_hns = config.min_device_period_hns;
    }

    let mut steps = Vec::new();
    let mut last_hresult = WasapiHresult::Ok;

    for attempt in 1..=config.max_retries {
        let proposed_frames = hns_to_frames(period_hns, config.format.sample_rate_hz)?;
        let raw_bytes = u64::from(proposed_frames)
            .checked_mul(u64::from(block_align))
            .ok_or(WasapiError::ArithmeticOverflow {
                context: "计算协商缓冲字节数",
            })?;
        let is_dma_aligned = raw_bytes % DMA_ALIGNMENT_BYTES == 0;
        let must_reject = (attempt == 1 && simulate_initial_unaligned) || !is_dma_aligned;

        if must_reject {
            last_hresult = WasapiHresult::BufferSizeNotAligned;
            let aligned_frames = align_frames_to_dma(proposed_frames, block_align)?;
            let next_period = frames_to_hns(aligned_frames, config.format.sample_rate_hz)?;
            steps.push(BufferNegotiationStep {
                attempt,
                requested_period_hns: period_hns,
                proposed_frames,
                hresult: last_hresult,
                note: format!(
                    "触发 AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED，自动重算周期至 {next_period} hns（对应 {aligned_frames} 帧）"
                ),
            });
            period_hns = next_period.max(config.min_device_period_hns);
            continue;
        }

        steps.push(BufferNegotiationStep {
            attempt,
            requested_period_hns: period_hns,
            proposed_frames,
            hresult: WasapiHresult::Ok,
            note: if attempt == 1 {
                "首次独占事件驱动周期协商即通过 DMA 128 字节对齐".to_string()
            } else {
                format!("第 {attempt} 次重协商成功通过硬件对齐校验")
            },
        });

        return Ok(BufferNegotiationOutcome {
            aligned_frames: proposed_frames,
            aligned_period_hns: period_hns,
            buffer_size_bytes: raw_bytes,
            dma_aligned: true,
            renegotiated: attempt > 1,
            steps,
        });
    }

    Err(WasapiError::AlignmentFailed {
        requested_frames: config.requested_frames,
        retries: config.max_retries,
        last_hresult,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssTaskClass {
    ProAudio,
    Audio,
    Playback,
    Distribution,
}

impl MmcssTaskClass {
    pub fn windows_name(self) -> &'static str {
        match self {
            Self::ProAudio => "Pro Audio",
            Self::Audio => "Audio",
            Self::Playback => "Playback",
            Self::Distribution => "Distribution",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvrtPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl AvrtPriority {
    pub fn numeric_level(self) -> i32 {
        match self {
            Self::Low => -1,
            Self::Normal => 0,
            Self::High => 1,
            Self::Critical => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssDegradationReason {
    TaskClassUnavailable,
    PriorityElevationDenied,
    ServiceUnavailable,
    DeadlineMissExceeded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MmcssDegradationWarning {
    pub reason: MmcssDegradationReason,
    pub message: String,
    pub recommended_action: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MmcssRegistrationConfig {
    pub preferred_class: MmcssTaskClass,
    pub preferred_priority: AvrtPriority,
    pub fallback_classes: Vec<MmcssTaskClass>,
    pub allow_unregistered_fallback: bool,
    pub max_deadline_misses: u32,
}

impl Default for MmcssRegistrationConfig {
    fn default() -> Self {
        Self {
            preferred_class: MmcssTaskClass::ProAudio,
            preferred_priority: AvrtPriority::Critical,
            fallback_classes: vec![MmcssTaskClass::Audio, MmcssTaskClass::Playback],
            allow_unregistered_fallback: true,
            max_deadline_misses: 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MmcssRegistrationState {
    pub registered: bool,
    pub active_class: Option<MmcssTaskClass>,
    pub active_priority: AvrtPriority,
    pub degraded: bool,
    pub task_handle_token: Option<u64>,
    pub warnings: Vec<MmcssDegradationWarning>,
    pub deadline_miss_count: u32,
}

pub fn register_mmcss_thread(
    config: &MmcssRegistrationConfig,
    available_classes: &BTreeSet<MmcssTaskClass>,
    host_allows_critical_priority: bool,
    service_running: bool,
    next_token: u64,
) -> Result<MmcssRegistrationState, WasapiError> {
    if !service_running {
        if config.allow_unregistered_fallback {
            let warning = MmcssDegradationWarning {
                reason: MmcssDegradationReason::ServiceUnavailable,
                message: "MMCSS 服务未运行，已降级为普通线程调度模式".to_string(),
                recommended_action: "请检查 Windows Multimedia Class Scheduler 服务状态"
                    .to_string(),
            };
            return Ok(MmcssRegistrationState {
                registered: false,
                active_class: None,
                active_priority: AvrtPriority::Normal,
                degraded: true,
                task_handle_token: None,
                warnings: vec![warning],
                deadline_miss_count: 0,
            });
        }
        return Err(WasapiError::MmcssRegistrationFailed {
            task_class: config.preferred_class,
            reason: "MMCSS 服务未运行且禁止未注册降级".to_string(),
        });
    }

    let mut warnings = Vec::new();
    let mut selected_class = None;

    if available_classes.contains(&config.preferred_class) {
        selected_class = Some(config.preferred_class);
    } else {
        warnings.push(MmcssDegradationWarning {
            reason: MmcssDegradationReason::TaskClassUnavailable,
            message: format!(
                "首选 MMCSS 任务类 {} 不可用，正在尝试回退任务类",
                config.preferred_class.windows_name()
            ),
            recommended_action: "请确认系统注册表包含 Pro Audio 多媒体任务配置".to_string(),
        });
        for candidate in &config.fallback_classes {
            if available_classes.contains(candidate) {
                selected_class = Some(*candidate);
                break;
            }
        }
    }

    let Some(active_class) = selected_class else {
        if config.allow_unregistered_fallback {
            warnings.push(MmcssDegradationWarning {
                reason: MmcssDegradationReason::TaskClassUnavailable,
                message: "所有候选 MMCSS 任务类均不可用，已降级为未注册普通优先级".to_string(),
                recommended_action: "增大独占缓冲周期以降低音频爆音风险".to_string(),
            });
            return Ok(MmcssRegistrationState {
                registered: false,
                active_class: None,
                active_priority: AvrtPriority::Normal,
                degraded: true,
                task_handle_token: None,
                warnings,
                deadline_miss_count: 0,
            });
        }
        return Err(WasapiError::MmcssRegistrationFailed {
            task_class: config.preferred_class,
            reason: "首选及回退 MMCSS 任务类均不可用".to_string(),
        });
    };

    let active_priority =
        if config.preferred_priority == AvrtPriority::Critical && !host_allows_critical_priority {
            warnings.push(MmcssDegradationWarning {
                reason: MmcssDegradationReason::PriorityElevationDenied,
                message: format!(
                    "任务类 {} 的 Critical 优先级提权被拒绝，已降级为 High",
                    active_class.windows_name()
                ),
                recommended_action: "检查进程权限策略或减少同机高负载实时线程".to_string(),
            });
            AvrtPriority::High
        } else {
            config.preferred_priority
        };

    let degraded = !warnings.is_empty();
    Ok(MmcssRegistrationState {
        registered: true,
        active_class: Some(active_class),
        active_priority,
        degraded,
        task_handle_token: Some(next_token),
        warnings,
        deadline_miss_count: 0,
    })
}

pub fn record_mmcss_deadline_miss(
    state: &mut MmcssRegistrationState,
    max_allowed_misses: u32,
) -> Option<MmcssDegradationWarning> {
    state.deadline_miss_count = state.deadline_miss_count.saturating_add(1);
    if state.deadline_miss_count > max_allowed_misses {
        state.degraded = true;
        let warning = MmcssDegradationWarning {
            reason: MmcssDegradationReason::DeadlineMissExceeded,
            message: format!(
                "音频拉取线程连续超时次数（{}）已超过阈值（{max_allowed_misses}）",
                state.deadline_miss_count
            ),
            recommended_action: "建议适当上调独占缓冲周期或排查 CPU 抢占".to_string(),
        };
        state.warnings.push(warning.clone());
        return Some(warning);
    }
    None
}

pub fn revert_mmcss_thread(state: &mut MmcssRegistrationState) -> bool {
    let was_registered = state.registered;
    state.registered = false;
    state.active_class = None;
    state.active_priority = AvrtPriority::Normal;
    state.task_handle_token = None;
    was_registered
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceEndpointInfo {
    pub id: String,
    pub display_name: String,
    pub is_default: bool,
    pub min_period_hns: u64,
    pub default_period_hns: u64,
    pub supported_formats: Vec<WaveFormatSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HotSwapState {
    Idle,
    Initializing,
    Streaming,
    Invalidated,
    Draining,
    Switching,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotSwapTransitionRecord {
    pub sequence: u64,
    pub from: HotSwapState,
    pub to: HotSwapState,
    pub hresult: WasapiHresult,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WasapiHotSwapMachine {
    state: HotSwapState,
    preferred_format: WaveFormatSpec,
    requested_frames: u32,
    active_endpoint_id: Option<String>,
    active_buffer: Option<BufferNegotiationOutcome>,
    active_format: Option<FormatProbeReport>,
    mmcss_state: Option<MmcssRegistrationState>,
    endpoints: BTreeMap<String, DeviceEndpointInfo>,
    blacklisted_endpoints: BTreeSet<String>,
    retry_count: u32,
    max_retries: u32,
    handoff_frames_preserved: u32,
    switch_count: u32,
    next_sequence: u64,
    history: Vec<HotSwapTransitionRecord>,
}

impl WasapiHotSwapMachine {
    pub fn new(
        preferred_format: WaveFormatSpec,
        requested_frames: u32,
        endpoints: Vec<DeviceEndpointInfo>,
    ) -> Result<Self, WasapiError> {
        preferred_format.validate()?;
        if requested_frames == 0 {
            return Err(WasapiError::InvalidBufferFrames {
                frames: 0,
                reason: "请求的拉取缓冲帧数必须大于零".to_string(),
            });
        }
        let mut endpoint_map = BTreeMap::new();
        for endpoint in endpoints {
            endpoint_map.insert(endpoint.id.clone(), endpoint);
        }
        Ok(Self {
            state: HotSwapState::Idle,
            preferred_format,
            requested_frames,
            active_endpoint_id: None,
            active_buffer: None,
            active_format: None,
            mmcss_state: None,
            endpoints: endpoint_map,
            blacklisted_endpoints: BTreeSet::new(),
            retry_count: 0,
            max_retries: MAX_HOT_SWAP_RETRIES,
            handoff_frames_preserved: 0,
            switch_count: 0,
            next_sequence: 1,
            history: Vec::new(),
        })
    }

    pub fn state(&self) -> HotSwapState {
        self.state
    }

    pub fn active_endpoint_id(&self) -> Option<&str> {
        self.active_endpoint_id.as_deref()
    }

    pub fn active_buffer(&self) -> Option<&BufferNegotiationOutcome> {
        self.active_buffer.as_ref()
    }

    pub fn active_format(&self) -> Option<&FormatProbeReport> {
        self.active_format.as_ref()
    }

    pub fn mmcss_state(&self) -> Option<&MmcssRegistrationState> {
        self.mmcss_state.as_ref()
    }

    pub fn blacklisted_endpoints(&self) -> &BTreeSet<String> {
        &self.blacklisted_endpoints
    }

    pub fn handoff_frames_preserved(&self) -> u32 {
        self.handoff_frames_preserved
    }

    pub fn switch_count(&self) -> u32 {
        self.switch_count
    }

    pub fn history(&self) -> &[HotSwapTransitionRecord] {
        &self.history
    }

    pub fn start_streaming(
        &mut self,
        mmcss_config: &MmcssRegistrationConfig,
        available_classes: &BTreeSet<MmcssTaskClass>,
        host_allows_critical: bool,
        simulate_initial_unaligned: bool,
    ) -> Result<(), WasapiError> {
        if self.state != HotSwapState::Idle && self.state != HotSwapState::Failed {
            return Err(WasapiError::InvalidStateTransition {
                from: self.state,
                event: "开始推流".to_string(),
                reason: "仅允许从 Idle 或 Failed 状态启动独占流".to_string(),
            });
        }
        let endpoint = self.select_best_endpoint()?;
        self.transition(
            HotSwapState::Initializing,
            WasapiHresult::Ok,
            format!("开始初始化端点 {}", endpoint.display_name),
        );

        let probe_report =
            probe_exclusive_format(self.preferred_format, &endpoint.supported_formats, true)?;
        let neg_config = BufferNegotiationConfig {
            requested_frames: self.requested_frames,
            format: probe_report.selected,
            min_device_period_hns: endpoint.min_period_hns,
            default_device_period_hns: endpoint.default_period_hns,
            max_retries: 4,
        };
        let negotiated = negotiate_exclusive_buffer(&neg_config, simulate_initial_unaligned)?;
        let mmcss = register_mmcss_thread(
            mmcss_config,
            available_classes,
            host_allows_critical,
            true,
            self.next_sequence,
        )?;

        self.active_endpoint_id = Some(endpoint.id.clone());
        self.active_format = Some(probe_report);
        self.active_buffer = Some(negotiated);
        self.mmcss_state = Some(mmcss);
        self.retry_count = 0;

        self.transition(
            HotSwapState::Streaming,
            WasapiHresult::Ok,
            format!(
                "独占事件驱动拉取流已在端点 {} 上启动",
                endpoint.display_name
            ),
        );
        Ok(())
    }

    pub fn handle_device_invalidated(
        &mut self,
        preserved_frames: u32,
        mmcss_config: &MmcssRegistrationConfig,
        available_classes: &BTreeSet<MmcssTaskClass>,
        host_allows_critical: bool,
    ) -> Result<String, WasapiError> {
        if self.state != HotSwapState::Streaming {
            return Err(WasapiError::InvalidStateTransition {
                from: self.state,
                event: "设备失效".to_string(),
                reason: "仅在 Streaming 状态下处理设备失效热切换".to_string(),
            });
        }

        if let Some(old_id) = self.active_endpoint_id.take() {
            self.blacklisted_endpoints.insert(old_id.clone());
            self.transition(
                HotSwapState::Invalidated,
                WasapiHresult::DeviceInvalidated,
                format!("检测到当前端点 {old_id} 触发 AUDCLNT_E_DEVICE_INVALIDATED"),
            );
        } else {
            self.transition(
                HotSwapState::Invalidated,
                WasapiHresult::DeviceInvalidated,
                "检测到音频端点触发 AUDCLNT_E_DEVICE_INVALIDATED".to_string(),
            );
        }

        self.handoff_frames_preserved = preserved_frames;
        self.transition(
            HotSwapState::Draining,
            WasapiHresult::Ok,
            format!("已保留 {preserved_frames} 帧缓冲快照，准备排空旧流"),
        );

        if self.retry_count >= self.max_retries {
            let reason = "热切换次数已达上限".to_string();
            self.transition(
                HotSwapState::Failed,
                WasapiHresult::DeviceInvalidated,
                reason.clone(),
            );
            return Err(WasapiError::HotSwapExhausted {
                attempts: self.retry_count,
                last_error: reason,
            });
        }

        self.retry_count = self.retry_count.saturating_add(1);
        let target = match self.select_best_endpoint() {
            Ok(endpoint) => endpoint,
            Err(err) => {
                self.transition(
                    HotSwapState::Failed,
                    WasapiHresult::DeviceInvalidated,
                    err.to_string(),
                );
                return Err(err);
            }
        };

        self.transition(
            HotSwapState::Switching,
            WasapiHresult::Ok,
            format!("正在无缝热切换至健康端点 {}", target.display_name),
        );

        let probe_report =
            match probe_exclusive_format(self.preferred_format, &target.supported_formats, true) {
                Ok(report) => report,
                Err(err) => {
                    self.transition(
                        HotSwapState::Failed,
                        WasapiHresult::UnsupportedFormat,
                        err.to_string(),
                    );
                    return Err(err);
                }
            };

        let neg_config = BufferNegotiationConfig {
            requested_frames: self.requested_frames,
            format: probe_report.selected,
            min_device_period_hns: target.min_period_hns,
            default_device_period_hns: target.default_period_hns,
            max_retries: 4,
        };
        let negotiated = match negotiate_exclusive_buffer(&neg_config, false) {
            Ok(outcome) => outcome,
            Err(err) => {
                self.transition(
                    HotSwapState::Failed,
                    WasapiHresult::BufferSizeNotAligned,
                    err.to_string(),
                );
                return Err(err);
            }
        };

        let mmcss = register_mmcss_thread(
            mmcss_config,
            available_classes,
            host_allows_critical,
            true,
            self.next_sequence,
        )?;

        let new_id = target.id.clone();
        self.active_endpoint_id = Some(new_id.clone());
        self.active_format = Some(probe_report);
        self.active_buffer = Some(negotiated);
        self.mmcss_state = Some(mmcss);
        self.switch_count = self.switch_count.saturating_add(1);

        self.transition(
            HotSwapState::Streaming,
            WasapiHresult::Ok,
            format!(
                "已无缝切换至端点 {}（保留 {preserved_frames} 帧，累计切换 {} 次）",
                target.display_name, self.switch_count
            ),
        );

        Ok(new_id)
    }

    pub fn restore_endpoint(&mut self, endpoint_id: &str) -> bool {
        self.blacklisted_endpoints.remove(endpoint_id)
    }

    pub fn reset(&mut self) {
        if let Some(mmcss) = &mut self.mmcss_state {
            revert_mmcss_thread(mmcss);
        }
        self.active_endpoint_id = None;
        self.active_buffer = None;
        self.active_format = None;
        self.mmcss_state = None;
        self.retry_count = 0;
        self.handoff_frames_preserved = 0;
        self.transition(
            HotSwapState::Idle,
            WasapiHresult::Ok,
            "热切换状态机已重置为空闲状态".to_string(),
        );
    }

    fn select_best_endpoint(&self) -> Result<DeviceEndpointInfo, WasapiError> {
        let mut fallback = None;
        for endpoint in self.endpoints.values() {
            if self.blacklisted_endpoints.contains(&endpoint.id) {
                continue;
            }
            if endpoint.is_default {
                return Ok(endpoint.clone());
            }
            if fallback.is_none() {
                fallback = Some(endpoint.clone());
            }
        }
        fallback.ok_or(WasapiError::NoAvailableEndpoint {
            blacklisted_count: self.blacklisted_endpoints.len(),
        })
    }

    fn transition(&mut self, to: HotSwapState, hresult: WasapiHresult, summary: String) {
        let from = self.state;
        self.state = to;
        let record = HotSwapTransitionRecord {
            sequence: self.next_sequence,
            from,
            to,
            hresult,
            summary,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.history.push(record);
    }
}

#[cfg(test)]
mod tests;
