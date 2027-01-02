use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MANIFEST_HEADER: &str = "LC3_LATENCY_MANIFEST_V1";
const MIN_CODEC_FRAME_OCTETS: u16 = 20;
const MAX_CODEC_FRAME_OCTETS: u16 = 400;
const MIN_ISO_INTERVAL_US: u32 = 5_000;
const MAX_ISO_INTERVAL_US: u32 = 4_000_000;
const ISO_INTERVAL_STEP_US: u32 = 1_250;
const LE_T_IFS_US: u32 = 150;
const LE_CIS_MIC_BYTES: u32 = 4;
const LE_CIS_HEADER_BYTES: u32 = 2;
const LE_CRC_BYTES: u32 = 3;
const LE_MAX_CIS_PER_CIG: usize = 31;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lc3LatencyError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFrameDuration {
        duration_us: u32,
    },
    InvalidFrameOctets {
        octets: u16,
        min: u16,
        max: u16,
    },
    InvalidChannelCount {
        channels: u8,
    },
    InvalidFrameBlocksPerSdu {
        blocks: u8,
    },
    InvalidIsoInterval {
        interval_us: u32,
        reason: &'static str,
    },
    InvalidSduInterval {
        sdu_interval_us: u32,
        reason: &'static str,
    },
    InvalidRetransmissionConfig {
        reason: &'static str,
    },
    InvalidFramingAlignment {
        sdu_interval_us: u32,
        iso_interval_us: u32,
    },
    MaxSduTooSmall {
        required_bytes: u16,
        configured_bytes: u16,
    },
    IsoEventExceedsInterval {
        event_duration_us: u32,
        iso_interval_us: u32,
    },
    TooManyStreamsInCig {
        count: usize,
        limit: usize,
    },
    DuplicateStreamId {
        stream_id: String,
    },
    CigSlotOverlap {
        left_id: String,
        right_id: String,
    },
    EmptyCigSchedule,
    InvalidPresentationDelay {
        delay_us: u32,
        min_us: u32,
        max_us: u32,
    },
    TransportLatencyInsufficient {
        configured_us: u32,
        minimum_us: u32,
    },
    InvalidClockDrift {
        ppm: i32,
    },
    InvalidBufferDepth {
        reason: &'static str,
    },
    InvalidHostConfig {
        reason: &'static str,
    },
    PresetNotFound {
        preset_id: String,
    },
    LatencyBudgetExceeded {
        total_us: u32,
        target_us: u32,
    },
    ManifestFormatInvalid {
        reason: String,
    },
    ManifestChecksumMismatch {
        recorded: u64,
        computed: u64,
    },
    SimulationInvalid {
        reason: &'static str,
    },
}

impl fmt::Display for Lc3LatencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "不支持的 LC3 采样率：{} Hz", sample_rate_hz)
            }
            Self::InvalidFrameDuration { duration_us } => {
                write!(f, "不支持的 LC3 帧长：{} 微秒", duration_us)
            }
            Self::InvalidFrameOctets { octets, min, max } => {
                write!(
                    f,
                    "LC3 单帧字节数越界：{}（允许范围 {}..={}）",
                    octets, min, max
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的音频声道数：{}（仅支持 1..=8）", channels)
            }
            Self::InvalidFrameBlocksPerSdu { blocks } => {
                write!(f, "无效的每 SDU 帧块数：{}（仅支持 1..=8）", blocks)
            }
            Self::InvalidIsoInterval {
                interval_us,
                reason,
            } => {
                write!(f, "ISO 间隔 {} 微秒无效：{}", interval_us, reason)
            }
            Self::InvalidSduInterval {
                sdu_interval_us,
                reason,
            } => {
                write!(f, "SDU 间隔 {} 微秒无效：{}", sdu_interval_us, reason)
            }
            Self::InvalidRetransmissionConfig { reason } => {
                write!(f, "重传与突发参数无效：{}", reason)
            }
            Self::InvalidFramingAlignment {
                sdu_interval_us,
                iso_interval_us,
            } => {
                write!(
                    f,
                    "无帧对齐模式下 ISO 间隔 {} 微秒必须是 SDU 间隔 {} 微秒的整数倍",
                    iso_interval_us, sdu_interval_us
                )
            }
            Self::MaxSduTooSmall {
                required_bytes,
                configured_bytes,
            } => {
                write!(
                    f,
                    "Max SDU 字节数不足：至少需要 {} 字节，当前配置 {} 字节",
                    required_bytes, configured_bytes
                )
            }
            Self::IsoEventExceedsInterval {
                event_duration_us,
                iso_interval_us,
            } => {
                write!(
                    f,
                    "ISO 事件总耗时 {} 微秒超过间隔 {} 微秒",
                    event_duration_us, iso_interval_us
                )
            }
            Self::TooManyStreamsInCig { count, limit } => {
                write!(f, "CIG 流数量 {} 超过规范上限 {}", count, limit)
            }
            Self::DuplicateStreamId { stream_id } => {
                write!(f, "存在重复的 ISO 流标识：{}", stream_id)
            }
            Self::CigSlotOverlap { left_id, right_id } => {
                write!(f, "CIG 时隙发生重叠：{} 与 {}", left_id, right_id)
            }
            Self::EmptyCigSchedule => write!(f, "CIG 调度表不能为空"),
            Self::InvalidPresentationDelay {
                delay_us,
                min_us,
                max_us,
            } => {
                write!(
                    f,
                    "呈现延迟 {} 微秒超出允许范围 {}..={} 微秒",
                    delay_us, min_us, max_us
                )
            }
            Self::TransportLatencyInsufficient {
                configured_us,
                minimum_us,
            } => {
                write!(
                    f,
                    "最大传输延迟 {} 微秒低于理论下限 {} 微秒",
                    configured_us, minimum_us
                )
            }
            Self::InvalidClockDrift { ppm } => {
                write!(f, "时钟频偏 {} ppm 超出允许范围 -500..=500", ppm)
            }
            Self::InvalidBufferDepth { reason } => {
                write!(f, "抖动缓冲配置无效：{}", reason)
            }
            Self::InvalidHostConfig { reason } => {
                write!(f, "宿主音频管线配置无效：{}", reason)
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到指定的 BAP QoS 预设：{}", preset_id)
            }
            Self::LatencyBudgetExceeded {
                total_us,
                target_us,
            } => {
                write!(
                    f,
                    "端到端监听延迟 {} 微秒超过目标上限 {} 微秒",
                    total_us, target_us
                )
            }
            Self::ManifestFormatInvalid { reason } => {
                write!(f, "清单格式非法：{}", reason)
            }
            Self::ManifestChecksumMismatch { recorded, computed } => {
                write!(
                    f,
                    "清单校验和不匹配：记录值 {:#018x}，计算值 {:#018x}",
                    recorded, computed
                )
            }
            Self::SimulationInvalid { reason } => {
                write!(f, "链路仿真参数无效：{}", reason)
            }
        }
    }
}

impl Error for Lc3LatencyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lc3SampleRate {
    Hz8000,
    Hz16000,
    Hz24000,
    Hz32000,
    Hz44100,
    Hz48000,
}

impl Lc3SampleRate {
    pub fn from_hz(sample_rate_hz: u32) -> Result<Self, Lc3LatencyError> {
        match sample_rate_hz {
            8_000 => Ok(Self::Hz8000),
            16_000 => Ok(Self::Hz16000),
            24_000 => Ok(Self::Hz24000),
            32_000 => Ok(Self::Hz32000),
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            _ => Err(Lc3LatencyError::InvalidSampleRate { sample_rate_hz }),
        }
    }

    pub fn hz(self) -> u32 {
        match self {
            Self::Hz8000 => 8_000,
            Self::Hz16000 => 16_000,
            Self::Hz24000 => 24_000,
            Self::Hz32000 => 32_000,
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
        }
    }

    pub fn clock_multiplier_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 48_000,
            other => other.hz(),
        }
    }

    pub fn is_scaled_44k1(self) -> bool {
        self == Self::Hz44100
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hz8000 => "8kHz",
            Self::Hz16000 => "16kHz",
            Self::Hz24000 => "24kHz",
            Self::Hz32000 => "32kHz",
            Self::Hz44100 => "44.1kHz",
            Self::Hz48000 => "48kHz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lc3FrameDuration {
    Us7500,
    Us10000,
}

impl Lc3FrameDuration {
    pub fn from_us(duration_us: u32) -> Result<Self, Lc3LatencyError> {
        match duration_us {
            7_500 => Ok(Self::Us7500),
            10_000 => Ok(Self::Us10000),
            _ => Err(Lc3LatencyError::InvalidFrameDuration { duration_us }),
        }
    }

    pub fn nominal_us(self) -> u32 {
        match self {
            Self::Us7500 => 7_500,
            Self::Us10000 => 10_000,
        }
    }

    pub fn samples_per_frame(self, rate: Lc3SampleRate) -> u32 {
        let base_hz = rate.clock_multiplier_hz();
        match self {
            Self::Us7500 => (base_hz * 3) / 400,
            Self::Us10000 => base_hz / 100,
        }
    }

    pub fn actual_duration_us(self, rate: Lc3SampleRate) -> u32 {
        if rate.is_scaled_44k1() {
            let samples = u64::from(self.samples_per_frame(rate));
            (((samples * 1_000_000) + 22_050) / 44_100) as u32
        } else {
            self.nominal_us()
        }
    }

    pub fn algorithmic_delay_samples(self, rate: Lc3SampleRate) -> u32 {
        let base_hz = rate.clock_multiplier_hz();
        match self {
            Self::Us7500 => (base_hz * 4) / 1_000,
            Self::Us10000 => (base_hz * 25) / 10_000,
        }
    }

    pub fn algorithmic_delay_us(self, rate: Lc3SampleRate) -> u32 {
        let delay_samples = u64::from(self.algorithmic_delay_samples(rate));
        let hz = u64::from(rate.hz());
        (((delay_samples * 1_000_000) + (hz / 2)) / hz) as u32
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Us7500 => "7.5ms",
            Self::Us10000 => "10ms",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lc3ChannelLayout {
    Mono,
    StereoSplitCis,
    StereoInterleaved,
    QuadSpatial,
}

impl Lc3ChannelLayout {
    pub fn total_channels(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::StereoSplitCis | Self::StereoInterleaved => 2,
            Self::QuadSpatial => 4,
        }
    }

    pub fn channels_per_sdu(self) -> u8 {
        match self {
            Self::Mono | Self::StereoSplitCis => 1,
            Self::StereoInterleaved => 2,
            Self::QuadSpatial => 4,
        }
    }

    pub fn required_cis_count(self) -> u8 {
        match self {
            Self::Mono | Self::StereoInterleaved | Self::QuadSpatial => 1,
            Self::StereoSplitCis => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::StereoSplitCis => "立体声双CIS",
            Self::StereoInterleaved => "立体声交织单CIS",
            Self::QuadSpatial => "四声道空间音频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lc3CodecProfile {
    pub sample_rate: Lc3SampleRate,
    pub frame_duration: Lc3FrameDuration,
    pub octets_per_frame: u16,
    pub frame_blocks_per_sdu: u8,
    pub channel_layout: Lc3ChannelLayout,
}

impl Lc3CodecProfile {
    pub fn validate(&self) -> Result<(), Lc3LatencyError> {
        if self.octets_per_frame < MIN_CODEC_FRAME_OCTETS
            || self.octets_per_frame > MAX_CODEC_FRAME_OCTETS
        {
            return Err(Lc3LatencyError::InvalidFrameOctets {
                octets: self.octets_per_frame,
                min: MIN_CODEC_FRAME_OCTETS,
                max: MAX_CODEC_FRAME_OCTETS,
            });
        }
        if self.frame_blocks_per_sdu == 0 || self.frame_blocks_per_sdu > 8 {
            return Err(Lc3LatencyError::InvalidFrameBlocksPerSdu {
                blocks: self.frame_blocks_per_sdu,
            });
        }
        let ch = self.channel_layout.total_channels();
        if ch == 0 || ch > 8 {
            return Err(Lc3LatencyError::InvalidChannelCount { channels: ch });
        }
        Ok(())
    }

    pub fn sdu_payload_bytes(&self) -> u16 {
        let per_sdu_channels = u16::from(self.channel_layout.channels_per_sdu());
        let blocks = u16::from(self.frame_blocks_per_sdu);
        self.octets_per_frame
            .saturating_mul(per_sdu_channels)
            .saturating_mul(blocks)
    }

    pub fn sdu_interval_us(&self) -> u32 {
        self.frame_duration
            .actual_duration_us(self.sample_rate)
            .saturating_mul(u32::from(self.frame_blocks_per_sdu))
    }

    pub fn bitrate_bps_per_channel(&self) -> u32 {
        let bits = u64::from(self.octets_per_frame) * 8;
        let dur_us = u64::from(self.frame_duration.actual_duration_us(self.sample_rate));
        if dur_us == 0 {
            return 0;
        }
        (((bits * 1_000_000) + (dur_us / 2)) / dur_us) as u32
    }

    pub fn total_bitrate_bps(&self) -> u32 {
        self.bitrate_bps_per_channel()
            .saturating_mul(u32::from(self.channel_layout.total_channels()))
    }

    pub fn compression_ratio_vs_pcm24(&self) -> f64 {
        let pcm_bps = f64::from(self.sample_rate.hz()) * 24.0;
        let lc3_bps = f64::from(self.bitrate_bps_per_channel());
        if lc3_bps <= 0.0 {
            0.0
        } else {
            pcm_bps / lc3_bps
        }
    }

    pub fn algorithmic_delay_us(&self) -> u32 {
        self.frame_duration.algorithmic_delay_us(self.sample_rate)
    }

    pub fn framing_accumulation_us(&self) -> u32 {
        let blocks = u32::from(self.frame_blocks_per_sdu);
        self.frame_duration
            .actual_duration_us(self.sample_rate)
            .saturating_mul(blocks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BapQosPreset {
    pub preset_id: String,
    pub description_zh: String,
    pub profile: Lc3CodecProfile,
    pub iso_interval_us: u32,
    pub framing: IsoFramingMode,
    pub retransmission_number: u8,
    pub max_transport_latency_ms: u16,
    pub presentation_delay_us: u32,
}

pub fn builtin_bap_presets() -> BTreeMap<String, BapQosPreset> {
    let mut map = BTreeMap::new();
    let entries = [
        (
            "48_1_1",
            "48kHz 7.5ms 80kbps 低延迟",
            Lc3SampleRate::Hz48000,
            Lc3FrameDuration::Us7500,
            75u16,
            7_500u32,
            2u8,
            15u16,
            40_000u32,
        ),
        (
            "48_2_1",
            "48kHz 10ms 80kbps 标准监听",
            Lc3SampleRate::Hz48000,
            Lc3FrameDuration::Us10000,
            100u16,
            10_000u32,
            2u8,
            20u16,
            40_000u32,
        ),
        (
            "48_3_1",
            "48kHz 7.5ms 96kbps 高质量低延迟",
            Lc3SampleRate::Hz48000,
            Lc3FrameDuration::Us7500,
            90u16,
            7_500u32,
            2u8,
            15u16,
            20_000u32,
        ),
        (
            "48_4_1",
            "48kHz 10ms 96kbps 高质量",
            Lc3SampleRate::Hz48000,
            Lc3FrameDuration::Us10000,
            120u16,
            10_000u32,
            2u8,
            20u16,
            40_000u32,
        ),
        (
            "48_5_1",
            "48kHz 7.5ms 124.8kbps 专业返听",
            Lc3SampleRate::Hz48000,
            Lc3FrameDuration::Us7500,
            117u16,
            7_500u32,
            1u8,
            8u16,
            10_000u32,
        ),
        (
            "48_6_1",
            "48kHz 10ms 124kbps 母带监听",
            Lc3SampleRate::Hz48000,
            Lc3FrameDuration::Us10000,
            155u16,
            10_000u32,
            2u8,
            20u16,
            20_000u32,
        ),
        (
            "441_1_1",
            "44.1kHz 7.5ms 80kbps 兼容档",
            Lc3SampleRate::Hz44100,
            Lc3FrameDuration::Us7500,
            75u16,
            7_500u32,
            2u8,
            15u16,
            40_000u32,
        ),
        (
            "441_2_1",
            "44.1kHz 10ms 80kbps 兼容档",
            Lc3SampleRate::Hz44100,
            Lc3FrameDuration::Us10000,
            100u16,
            10_000u32,
            2u8,
            20u16,
            40_000u32,
        ),
        (
            "32_2_1",
            "32kHz 10ms 64kbps 对讲返听",
            Lc3SampleRate::Hz32000,
            Lc3FrameDuration::Us10000,
            80u16,
            10_000u32,
            2u8,
            20u16,
            40_000u32,
        ),
        (
            "24_1_1",
            "24kHz 7.5ms 48kbps 语音回传",
            Lc3SampleRate::Hz24000,
            Lc3FrameDuration::Us7500,
            45u16,
            7_500u32,
            2u8,
            15u16,
            20_000u32,
        ),
    ];
    for (id, desc, sr, fd, oct, iso_us, rtn, mtl_ms, pd_us) in entries {
        map.insert(
            id.to_string(),
            BapQosPreset {
                preset_id: id.to_string(),
                description_zh: desc.to_string(),
                profile: Lc3CodecProfile {
                    sample_rate: sr,
                    frame_duration: fd,
                    octets_per_frame: oct,
                    frame_blocks_per_sdu: 1,
                    channel_layout: Lc3ChannelLayout::StereoSplitCis,
                },
                iso_interval_us: iso_us,
                framing: IsoFramingMode::Unframed,
                retransmission_number: rtn,
                max_transport_latency_ms: mtl_ms,
                presentation_delay_us: pd_us,
            },
        );
    }
    map
}

pub fn lookup_bap_preset(preset_id: &str) -> Result<BapQosPreset, Lc3LatencyError> {
    let presets = builtin_bap_presets();
    match presets.get(preset_id) {
        Some(preset) => Ok(preset.clone()),
        None => Err(Lc3LatencyError::PresetNotFound {
            preset_id: preset_id.to_string(),
        }),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsoFramingMode {
    Unframed,
    Framed,
}

impl IsoFramingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unframed => "无帧对齐",
            Self::Framed => "有帧对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlePhyMode {
    Le1M,
    Le2M,
    LeCodedS2,
    LeCodedS8,
}

impl BlePhyMode {
    pub fn preamble_bytes(self) -> u32 {
        match self {
            Self::Le1M => 1,
            Self::Le2M => 2,
            Self::LeCodedS2 | Self::LeCodedS8 => 10,
        }
    }

    pub fn airtime_us_for_payload(self, payload_bytes: u32, encrypted: bool) -> u32 {
        let mic = if encrypted { LE_CIS_MIC_BYTES } else { 0 };
        let body_bytes = LE_CIS_HEADER_BYTES + payload_bytes + mic + LE_CRC_BYTES;
        match self {
            Self::Le1M => (self.preamble_bytes() + 4 + body_bytes) * 8,
            Self::Le2M => (self.preamble_bytes() + 4 + body_bytes) * 4,
            Self::LeCodedS2 => 80 + 256 + 16 + 24 + (body_bytes * 8 + 3) * 2,
            Self::LeCodedS8 => 80 + 256 + 16 + 24 + (body_bytes * 8 + 3) * 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Le1M => "LE 1M PHY",
            Self::Le2M => "LE 2M PHY",
            Self::LeCodedS2 => "LE Coded S=2",
            Self::LeCodedS8 => "LE Coded S=8",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsoDirection {
    HostToSink,
    SinkToHost,
    Bidirectional,
}

impl IsoDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::HostToSink => "下行监听",
            Self::SinkToHost => "上行回传",
            Self::Bidirectional => "双向同步",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsoTimingConfig {
    pub framing: IsoFramingMode,
    pub phy: BlePhyMode,
    pub direction: IsoDirection,
    pub iso_interval_us: u32,
    pub max_sdu_bytes: u16,
    pub burst_number: u8,
    pub flush_timeout: u8,
    pub retransmission_number: u8,
    pub subevent_count: u8,
    pub max_transport_latency_us: u32,
    pub encrypted: bool,
}

impl IsoTimingConfig {
    pub fn validate(&self, codec: &Lc3CodecProfile) -> Result<(), Lc3LatencyError> {
        codec.validate()?;
        if self.iso_interval_us < MIN_ISO_INTERVAL_US || self.iso_interval_us > MAX_ISO_INTERVAL_US
        {
            return Err(Lc3LatencyError::InvalidIsoInterval {
                interval_us: self.iso_interval_us,
                reason: "超出规范范围 5000..=4000000 微秒",
            });
        }
        if self.iso_interval_us % ISO_INTERVAL_STEP_US != 0 {
            return Err(Lc3LatencyError::InvalidIsoInterval {
                interval_us: self.iso_interval_us,
                reason: "必须是 1250 微秒的整数倍",
            });
        }
        let sdu_interval_us = codec.sdu_interval_us();
        if sdu_interval_us == 0 {
            return Err(Lc3LatencyError::InvalidSduInterval {
                sdu_interval_us,
                reason: "SDU 间隔不能为零",
            });
        }
        if self.framing == IsoFramingMode::Unframed && self.iso_interval_us % sdu_interval_us != 0 {
            return Err(Lc3LatencyError::InvalidFramingAlignment {
                sdu_interval_us,
                iso_interval_us: self.iso_interval_us,
            });
        }
        if self.burst_number == 0 || self.burst_number > 15 {
            return Err(Lc3LatencyError::InvalidRetransmissionConfig {
                reason: "BN 必须在 1..=15 范围内",
            });
        }
        if self.flush_timeout == 0 || self.flush_timeout > 31 {
            return Err(Lc3LatencyError::InvalidRetransmissionConfig {
                reason: "FT 必须在 1..=31 范围内",
            });
        }
        if self.retransmission_number > 15 {
            return Err(Lc3LatencyError::InvalidRetransmissionConfig {
                reason: "RTN 不能超过 15",
            });
        }
        let min_nse = self
            .burst_number
            .saturating_mul(self.retransmission_number + 1);
        if self.subevent_count < self.burst_number || self.subevent_count > 31 {
            return Err(Lc3LatencyError::InvalidRetransmissionConfig {
                reason: "NSE 必须满足 BN <= NSE <= 31",
            });
        }
        if self.subevent_count < min_nse
            && self.retransmission_number > 0
            && self.flush_timeout == 1
        {
            return Err(Lc3LatencyError::InvalidRetransmissionConfig {
                reason: "FT=1 时 NSE 必须至少覆盖 BN*(RTN+1)",
            });
        }
        let required_sdu = codec.sdu_payload_bytes();
        if self.max_sdu_bytes < required_sdu {
            return Err(Lc3LatencyError::MaxSduTooSmall {
                required_bytes: required_sdu,
                configured_bytes: self.max_sdu_bytes,
            });
        }
        let event_us = self.cis_event_duration_us();
        if event_us > self.iso_interval_us {
            return Err(Lc3LatencyError::IsoEventExceedsInterval {
                event_duration_us: event_us,
                iso_interval_us: self.iso_interval_us,
            });
        }
        let min_mtl = self.minimum_transport_latency_us(codec);
        if self.max_transport_latency_us < min_mtl {
            return Err(Lc3LatencyError::TransportLatencyInsufficient {
                configured_us: self.max_transport_latency_us,
                minimum_us: min_mtl,
            });
        }
        Ok(())
    }

    pub fn subevent_airtime_us(&self) -> u32 {
        let tx_us = self
            .phy
            .airtime_us_for_payload(u32::from(self.max_sdu_bytes), self.encrypted);
        let ack_us = match self.direction {
            IsoDirection::HostToSink => self.phy.airtime_us_for_payload(0, false),
            IsoDirection::SinkToHost => self.phy.airtime_us_for_payload(0, false),
            IsoDirection::Bidirectional => tx_us,
        };
        tx_us + LE_T_IFS_US + ack_us + LE_T_IFS_US
    }

    pub fn cis_event_duration_us(&self) -> u32 {
        self.subevent_airtime_us()
            .saturating_mul(u32::from(self.subevent_count))
    }

    pub fn radio_utilization_bps(&self) -> u32 {
        if self.iso_interval_us == 0 {
            return 10_000;
        }
        let util =
            (u64::from(self.cis_event_duration_us()) * 10_000) / u64::from(self.iso_interval_us);
        util.min(10_000) as u32
    }

    pub fn minimum_transport_latency_us(&self, codec: &Lc3CodecProfile) -> u32 {
        let iso = self.iso_interval_us;
        let sdu = codec.sdu_interval_us();
        let ft = u32::from(self.flush_timeout);
        match self.framing {
            IsoFramingMode::Unframed => iso
                .saturating_mul(ft)
                .saturating_add(self.cis_event_duration_us()),
            IsoFramingMode::Framed => iso
                .saturating_mul(ft + 1)
                .saturating_add(sdu)
                .saturating_add(self.cis_event_duration_us()),
        }
    }

    pub fn effective_link_latency_us(&self, codec: &Lc3CodecProfile) -> u32 {
        let min_mtl = self.minimum_transport_latency_us(codec);
        let base_latency = match self.framing {
            IsoFramingMode::Unframed => self.iso_interval_us.max(min_mtl),
            IsoFramingMode::Framed => self
                .iso_interval_us
                .saturating_add(codec.sdu_interval_us())
                .max(min_mtl),
        };
        base_latency.min(self.max_transport_latency_us.max(base_latency))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CigStreamEntry {
    pub stream_id: String,
    pub offset_us: u32,
    pub duration_us: u32,
    pub direction: IsoDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CigSchedulePlan {
    pub iso_interval_us: u32,
    pub entries: Vec<CigStreamEntry>,
    pub total_airtime_us: u32,
    pub remaining_headroom_us: u32,
    pub utilization_bps: u32,
}

pub fn build_cig_schedule(
    iso_interval_us: u32,
    streams: &[(String, IsoTimingConfig)],
) -> Result<CigSchedulePlan, Lc3LatencyError> {
    if streams.is_empty() {
        return Err(Lc3LatencyError::EmptyCigSchedule);
    }
    if streams.len() > LE_MAX_CIS_PER_CIG {
        return Err(Lc3LatencyError::TooManyStreamsInCig {
            count: streams.len(),
            limit: LE_MAX_CIS_PER_CIG,
        });
    }
    if iso_interval_us < MIN_ISO_INTERVAL_US || iso_interval_us > MAX_ISO_INTERVAL_US {
        return Err(Lc3LatencyError::InvalidIsoInterval {
            interval_us: iso_interval_us,
            reason: "CIG ISO 间隔超出范围",
        });
    }
    let mut seen = BTreeSet::new();
    let mut entries = Vec::with_capacity(streams.len());
    let mut cursor_us: u32 = 0;
    for (id, cfg) in streams {
        if !seen.insert(id.clone()) {
            return Err(Lc3LatencyError::DuplicateStreamId {
                stream_id: id.clone(),
            });
        }
        let dur = cfg.cis_event_duration_us();
        let end = cursor_us.saturating_add(dur);
        if end > iso_interval_us {
            return Err(Lc3LatencyError::IsoEventExceedsInterval {
                event_duration_us: end,
                iso_interval_us,
            });
        }
        entries.push(CigStreamEntry {
            stream_id: id.clone(),
            offset_us: cursor_us,
            duration_us: dur,
            direction: cfg.direction,
        });
        cursor_us = end.saturating_add(LE_T_IFS_US);
    }
    let total_airtime_us = entries
        .last()
        .map(|e| e.offset_us.saturating_add(e.duration_us))
        .unwrap_or(0);
    let remaining_headroom_us = iso_interval_us.saturating_sub(total_airtime_us);
    let utilization_bps =
        ((u64::from(total_airtime_us) * 10_000) / u64::from(iso_interval_us)).min(10_000) as u32;
    Ok(CigSchedulePlan {
        iso_interval_us,
        entries,
        total_airtime_us,
        remaining_headroom_us,
        utilization_bps,
    })
}

pub fn verify_cig_no_overlap(plan: &CigSchedulePlan) -> Result<(), Lc3LatencyError> {
    let mut sorted: Vec<&CigStreamEntry> = plan.entries.iter().collect();
    sorted.sort_by_key(|e| (e.offset_us, &e.stream_id));
    for pair in sorted.windows(2) {
        let left = pair[0];
        let right = pair[1];
        let left_end = left.offset_us.saturating_add(left.duration_us);
        if left_end > right.offset_us {
            return Err(Lc3LatencyError::CigSlotOverlap {
                left_id: left.stream_id.clone(),
                right_id: right.stream_id.clone(),
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyStage {
    DawInputCapture,
    DawDspGraph,
    DawOutputBuffer,
    Lc3EncodeCpu,
    Lc3AlgorithmicDelay,
    SduFramingPack,
    BleIsoTransport,
    PresentationDelay,
    Lc3DecodeCpu,
    SinkDacOutput,
}

impl LatencyStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DawInputCapture => "输入采集与ADC",
            Self::DawDspGraph => "DAW混音DSP与PDC",
            Self::DawOutputBuffer => "宿主输出缓冲",
            Self::Lc3EncodeCpu => "LC3编码计算",
            Self::Lc3AlgorithmicDelay => "LC3算法重叠延迟",
            Self::SduFramingPack => "SDU成帧打包",
            Self::BleIsoTransport => "BLE ISO空口传输",
            Self::PresentationDelay => "双耳同步呈现延迟",
            Self::Lc3DecodeCpu => "LC3解码计算",
            Self::SinkDacOutput => "接收端DAC输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitoringTargetTier {
    UltraLowLiveMonitor,
    InteractiveTracking,
    CasualCueMonitor,
    GeneralPlayback,
}

impl MonitoringTargetTier {
    pub fn max_one_way_us(self) -> u32 {
        match self {
            Self::UltraLowLiveMonitor => 20_000,
            Self::InteractiveTracking => 35_000,
            Self::CasualCueMonitor => 60_000,
            Self::GeneralPlayback => 120_000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UltraLowLiveMonitor => "超低延迟现场返听",
            Self::InteractiveTracking => "交互式录音监听",
            Self::CasualCueMonitor => "常规Cue提示监听",
            Self::GeneralPlayback => "普通回放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostPipelineBudget {
    pub input_capture_us: u32,
    pub dsp_graph_us: u32,
    pub output_buffer_frames: u32,
    pub encode_cpu_us: u32,
    pub decode_cpu_us: u32,
    pub sink_dac_output_us: u32,
    pub presentation_delay_us: u32,
}

impl HostPipelineBudget {
    pub fn validate(&self, codec: &Lc3CodecProfile) -> Result<(), Lc3LatencyError> {
        if self.output_buffer_frames == 0 || self.output_buffer_frames > 4_096 {
            return Err(Lc3LatencyError::InvalidHostConfig {
                reason: "宿主输出缓冲帧数必须在 1..=4096 范围内",
            });
        }
        if self.dsp_graph_us > 100_000 {
            return Err(Lc3LatencyError::InvalidHostConfig {
                reason: "DSP 管线延迟预算超过 100ms 上限",
            });
        }
        if self.presentation_delay_us > 100_000 {
            return Err(Lc3LatencyError::InvalidPresentationDelay {
                delay_us: self.presentation_delay_us,
                min_us: 0,
                max_us: 100_000,
            });
        }
        if self.encode_cpu_us >= codec.frame_duration.actual_duration_us(codec.sample_rate) {
            return Err(Lc3LatencyError::InvalidHostConfig {
                reason: "LC3 编码耗时不得超过单帧时长",
            });
        }
        if self.decode_cpu_us >= codec.frame_duration.actual_duration_us(codec.sample_rate) {
            return Err(Lc3LatencyError::InvalidHostConfig {
                reason: "LC3 解码耗时不得超过单帧时长",
            });
        }
        Ok(())
    }

    pub fn output_buffer_us(&self, sample_rate: Lc3SampleRate) -> u32 {
        let frames = u64::from(self.output_buffer_frames);
        let hz = u64::from(sample_rate.hz());
        (((frames * 1_000_000) + (hz / 2)) / hz) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyBudgetReport {
    pub stages_us: BTreeMap<LatencyStage, u32>,
    pub total_one_way_us: u32,
    pub estimated_round_trip_us: u32,
    pub target_tier: MonitoringTargetTier,
    pub target_limit_us: u32,
    pub margin_us: i64,
    pub meets_target: bool,
    pub bottleneck_stage: LatencyStage,
    pub bottleneck_us: u32,
    pub recommendations_zh: Vec<String>,
}

pub fn evaluate_latency_budget(
    codec: &Lc3CodecProfile,
    iso: &IsoTimingConfig,
    host: &HostPipelineBudget,
    target_tier: MonitoringTargetTier,
) -> Result<LatencyBudgetReport, Lc3LatencyError> {
    iso.validate(codec)?;
    host.validate(codec)?;

    let mut stages = BTreeMap::new();
    let output_buf_us = host.output_buffer_us(codec.sample_rate);
    let algo_us = codec.algorithmic_delay_us();
    let framing_pack_us = match iso.framing {
        IsoFramingMode::Unframed => 0,
        IsoFramingMode::Framed => 1_250,
    };
    let transport_us = iso.effective_link_latency_us(codec);

    stages.insert(LatencyStage::DawInputCapture, host.input_capture_us);
    stages.insert(LatencyStage::DawDspGraph, host.dsp_graph_us);
    stages.insert(LatencyStage::DawOutputBuffer, output_buf_us);
    stages.insert(LatencyStage::Lc3EncodeCpu, host.encode_cpu_us);
    stages.insert(LatencyStage::Lc3AlgorithmicDelay, algo_us);
    stages.insert(LatencyStage::SduFramingPack, framing_pack_us);
    stages.insert(LatencyStage::BleIsoTransport, transport_us);
    stages.insert(LatencyStage::PresentationDelay, host.presentation_delay_us);
    stages.insert(LatencyStage::Lc3DecodeCpu, host.decode_cpu_us);
    stages.insert(LatencyStage::SinkDacOutput, host.sink_dac_output_us);

    let mut total_one_way_us: u32 = 0;
    let mut bottleneck_stage = LatencyStage::BleIsoTransport;
    let mut bottleneck_us: u32 = 0;
    for (&stage, &us) in &stages {
        total_one_way_us = total_one_way_us.saturating_add(us);
        if us >= bottleneck_us {
            bottleneck_us = us;
            bottleneck_stage = stage;
        }
    }

    let estimated_round_trip_us = total_one_way_us
        .saturating_add(transport_us)
        .saturating_add(algo_us);
    let target_limit_us = target_tier.max_one_way_us();
    let margin_us = i64::from(target_limit_us) - i64::from(total_one_way_us);
    let meets_target = margin_us >= 0;

    let mut recommendations = Vec::new();
    if !meets_target {
        if codec.frame_duration == Lc3FrameDuration::Us10000 {
            recommendations.push("可将 LC3 帧长从 10ms 切换为 7.5ms 以降低 ISO 间隔".to_string());
        }
        if iso.framing == IsoFramingMode::Framed {
            recommendations.push("建议改为无帧对齐模式以消除额外 1 个 SDU 周期缓冲".to_string());
        }
        if iso.phy != BlePhyMode::Le2M {
            recommendations.push("建议启用 LE 2M PHY 以缩短空口占用并留出重传余量".to_string());
        }
        if host.presentation_delay_us > 10_000 {
            recommendations.push("双耳呈现延迟偏高，可下调至 5000..=10000 微秒范围".to_string());
        }
        if host.output_buffer_frames > 128 {
            recommendations.push("宿主输出缓冲偏大，建议下调至 64 或 128 帧".to_string());
        }
    }

    Ok(LatencyBudgetReport {
        stages_us: stages,
        total_one_way_us,
        estimated_round_trip_us,
        target_tier,
        target_limit_us,
        margin_us,
        meets_target,
        bottleneck_stage,
        bottleneck_us,
        recommendations_zh: recommendations,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlcStrategy {
    Mute,
    LastFrameHold,
    PitchExtrapolate,
    ComfortNoiseFade,
}

impl PlcStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mute => "静音",
            Self::LastFrameHold => "末帧保持",
            Self::PitchExtrapolate => "基音外推",
            Self::ComfortNoiseFade => "舒适噪声渐弱",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockDriftSpec {
    pub central_ppm: i32,
    pub peripheral_ppm: i32,
    pub jitter_buffer_frames: u16,
    pub sample_rate: Lc3SampleRate,
    pub frame_duration: Lc3FrameDuration,
}

impl ClockDriftSpec {
    pub fn validate(&self) -> Result<(), Lc3LatencyError> {
        if self.central_ppm < -500 || self.central_ppm > 500 {
            return Err(Lc3LatencyError::InvalidClockDrift {
                ppm: self.central_ppm,
            });
        }
        if self.peripheral_ppm < -500 || self.peripheral_ppm > 500 {
            return Err(Lc3LatencyError::InvalidClockDrift {
                ppm: self.peripheral_ppm,
            });
        }
        if self.jitter_buffer_frames == 0 || self.jitter_buffer_frames > 64 {
            return Err(Lc3LatencyError::InvalidBufferDepth {
                reason: "抖动缓冲深度必须在 1..=64 帧之间",
            });
        }
        Ok(())
    }

    pub fn relative_drift_ppm(&self) -> i32 {
        self.central_ppm.saturating_sub(self.peripheral_ppm)
    }

    pub fn samples_slipped_per_minute(&self) -> f64 {
        let abs_ppm = f64::from(self.relative_drift_ppm().abs());
        let sr = f64::from(self.sample_rate.hz());
        (abs_ppm / 1_000_000.0) * sr * 60.0
    }

    pub fn seconds_until_one_frame_slip(&self) -> Option<f64> {
        let abs_ppm = self.relative_drift_ppm().abs();
        if abs_ppm == 0 {
            return None;
        }
        let frame_samples = f64::from(self.frame_duration.samples_per_frame(self.sample_rate));
        let samples_per_sec = (f64::from(abs_ppm) / 1_000_000.0) * f64::from(self.sample_rate.hz());
        Some(frame_samples / samples_per_sec)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSimulationResult {
    pub total_events: usize,
    pub delivered_frames: usize,
    pub retransmitted_recoveries: usize,
    pub concealed_frames: usize,
    pub muted_frames: usize,
    pub peak_jitter_fill: u16,
    pub underrun_events: usize,
    pub overrun_events: usize,
    pub continuity_score_bps: u32,
}

pub fn simulate_iso_link_health(
    iso: &IsoTimingConfig,
    drift: &ClockDriftSpec,
    plc: PlcStrategy,
    initial_fill: u16,
    packet_lost_flags: &[bool],
) -> Result<LinkSimulationResult, Lc3LatencyError> {
    drift.validate()?;
    if packet_lost_flags.is_empty() {
        return Err(Lc3LatencyError::SimulationInvalid {
            reason: "事件序列不能为空",
        });
    }
    if initial_fill > drift.jitter_buffer_frames {
        return Err(Lc3LatencyError::InvalidBufferDepth {
            reason: "初始填充深度超过抖动缓冲容量",
        });
    }

    let max_retx = usize::from(iso.retransmission_number);
    let mut delivered = 0usize;
    let mut retx_recovered = 0usize;
    let mut concealed = 0usize;
    let mut muted = 0usize;
    let mut consecutive_lost = 0usize;
    let mut fill = initial_fill;
    let mut peak_fill = fill;
    let mut underruns = 0usize;
    let mut overruns = 0usize;

    for (idx, &lost) in packet_lost_flags.iter().enumerate() {
        if lost {
            consecutive_lost += 1;
            if max_retx > 0 && idx % (max_retx + 1) != 0 && consecutive_lost == 1 {
                retx_recovered += 1;
                delivered += 1;
                consecutive_lost = 0;
                if fill < drift.jitter_buffer_frames {
                    fill += 1;
                } else {
                    overruns += 1;
                }
            } else {
                match plc {
                    PlcStrategy::Mute => {
                        muted += 1;
                    }
                    PlcStrategy::LastFrameHold
                    | PlcStrategy::PitchExtrapolate
                    | PlcStrategy::ComfortNoiseFade => {
                        if consecutive_lost <= 4 {
                            concealed += 1;
                        } else {
                            muted += 1;
                        }
                    }
                }
                if fill > 0 {
                    fill -= 1;
                } else {
                    underruns += 1;
                }
            }
        } else {
            consecutive_lost = 0;
            delivered += 1;
            if fill < drift.jitter_buffer_frames {
                fill += 1;
            }
        }
        if fill > peak_fill {
            peak_fill = fill;
        }
        if fill > 0 {
            fill -= 1;
        }
    }

    let total = packet_lost_flags.len();
    let effective_ok = delivered + concealed;
    let continuity_score_bps = ((effective_ok as u64 * 10_000) / total as u64).min(10_000) as u32;

    Ok(LinkSimulationResult {
        total_events: total,
        delivered_frames: delivered,
        retransmitted_recoveries: retx_recovered,
        concealed_frames: concealed,
        muted_frames: muted,
        peak_jitter_fill: peak_fill,
        underrun_events: underruns,
        overrun_events: overruns,
        continuity_score_bps,
    })
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lc3SessionSpec {
    pub session_name: String,
    pub codec: Lc3CodecProfile,
    pub iso: IsoTimingConfig,
    pub host: HostPipelineBudget,
    pub target_tier: MonitoringTargetTier,
    pub plc: PlcStrategy,
}

impl Lc3SessionSpec {
    pub fn encode_manifest(&self) -> Result<String, Lc3LatencyError> {
        self.iso.validate(&self.codec)?;
        self.host.validate(&self.codec)?;
        let safe_name = self.session_name.replace(['\n', '\r', '='], "_");
        let sr_hz = self.codec.sample_rate.hz();
        let fd_us = self.codec.frame_duration.nominal_us();
        let oct = self.codec.octets_per_frame;
        let blocks = self.codec.frame_blocks_per_sdu;
        let layout_code = match self.codec.channel_layout {
            Lc3ChannelLayout::Mono => "mono",
            Lc3ChannelLayout::StereoSplitCis => "stereo_split",
            Lc3ChannelLayout::StereoInterleaved => "stereo_interleaved",
            Lc3ChannelLayout::QuadSpatial => "quad",
        };
        let framing_code = match self.iso.framing {
            IsoFramingMode::Unframed => "unframed",
            IsoFramingMode::Framed => "framed",
        };
        let phy_code = match self.iso.phy {
            BlePhyMode::Le1M => "1m",
            BlePhyMode::Le2M => "2m",
            BlePhyMode::LeCodedS2 => "s2",
            BlePhyMode::LeCodedS8 => "s8",
        };
        let dir_code = match self.iso.direction {
            IsoDirection::HostToSink => "tx",
            IsoDirection::SinkToHost => "rx",
            IsoDirection::Bidirectional => "bi",
        };
        let tier_code = match self.target_tier {
            MonitoringTargetTier::UltraLowLiveMonitor => "ultra_low",
            MonitoringTargetTier::InteractiveTracking => "tracking",
            MonitoringTargetTier::CasualCueMonitor => "cue",
            MonitoringTargetTier::GeneralPlayback => "playback",
        };
        let plc_code = match self.plc {
            PlcStrategy::Mute => "mute",
            PlcStrategy::LastFrameHold => "hold",
            PlcStrategy::PitchExtrapolate => "pitch",
            PlcStrategy::ComfortNoiseFade => "cng",
        };

        let body = format!(
            "name={}\nsample_rate_hz={}\nframe_duration_us={}\noctets_per_frame={}\nframe_blocks={}\nlayout={}\nframing={}\nphy={}\ndirection={}\niso_interval_us={}\nmax_sdu_bytes={}\nbn={}\nft={}\nrtn={}\nnse={}\nmtl_us={}\nencrypted={}\ninput_capture_us={}\ndsp_graph_us={}\noutput_buffer_frames={}\nencode_cpu_us={}\ndecode_cpu_us={}\nsink_dac_us={}\npresentation_delay_us={}\ntarget_tier={}\nplc={}",
            safe_name,
            sr_hz,
            fd_us,
            oct,
            blocks,
            layout_code,
            framing_code,
            phy_code,
            dir_code,
            self.iso.iso_interval_us,
            self.iso.max_sdu_bytes,
            self.iso.burst_number,
            self.iso.flush_timeout,
            self.iso.retransmission_number,
            self.iso.subevent_count,
            self.iso.max_transport_latency_us,
            if self.iso.encrypted { 1 } else { 0 },
            self.host.input_capture_us,
            self.host.dsp_graph_us,
            self.host.output_buffer_frames,
            self.host.encode_cpu_us,
            self.host.decode_cpu_us,
            self.host.sink_dac_output_us,
            self.host.presentation_delay_us,
            tier_code,
            plc_code
        );
        let checksum = compute_fnv1a64(body.as_bytes());
        Ok(format!(
            "{}\n{}\nchecksum={:#018x}\n",
            MANIFEST_HEADER, body, checksum
        ))
    }

    pub fn decode_manifest(input: &str) -> Result<Self, Lc3LatencyError> {
        let mut lines = input.lines();
        let header = lines
            .next()
            .ok_or_else(|| Lc3LatencyError::ManifestFormatInvalid {
                reason: "缺少清单头".to_string(),
            })?;
        if header.trim() != MANIFEST_HEADER {
            return Err(Lc3LatencyError::ManifestFormatInvalid {
                reason: format!("未知清单头：{}", header.trim()),
            });
        }

        let mut kv = BTreeMap::new();
        let mut body_lines = Vec::new();
        let mut recorded_checksum: Option<u64> = None;

        for line in lines {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("键值对语法错误：{}", trimmed),
                });
            };
            if k == "checksum" {
                let hex = v.strip_prefix("0x").unwrap_or(v);
                let parsed = u64::from_str_radix(hex, 16).map_err(|_| {
                    Lc3LatencyError::ManifestFormatInvalid {
                        reason: format!("校验和解析失败：{}", v),
                    }
                })?;
                recorded_checksum = Some(parsed);
            } else {
                body_lines.push(trimmed);
                kv.insert(k.to_string(), v.to_string());
            }
        }

        let body = body_lines.join("\n");
        let computed = compute_fnv1a64(body.as_bytes());
        let recorded = recorded_checksum.ok_or_else(|| Lc3LatencyError::ManifestFormatInvalid {
            reason: "缺少 checksum 字段".to_string(),
        })?;
        if recorded != computed {
            return Err(Lc3LatencyError::ManifestChecksumMismatch { recorded, computed });
        }

        let get_str = |key: &str| -> Result<&str, Lc3LatencyError> {
            kv.get(key)
                .map(String::as_str)
                .ok_or_else(|| Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("缺少字段：{}", key),
                })
        };
        let get_u32 = |key: &str| -> Result<u32, Lc3LatencyError> {
            get_str(key)?
                .parse::<u32>()
                .map_err(|_| Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("字段 {} 不是有效整数", key),
                })
        };
        let get_u16 = |key: &str| -> Result<u16, Lc3LatencyError> {
            get_str(key)?
                .parse::<u16>()
                .map_err(|_| Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("字段 {} 不是有效 16 位整数", key),
                })
        };
        let get_u8 = |key: &str| -> Result<u8, Lc3LatencyError> {
            get_str(key)?
                .parse::<u8>()
                .map_err(|_| Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("字段 {} 不是有效 8 位整数", key),
                })
        };

        let sample_rate = Lc3SampleRate::from_hz(get_u32("sample_rate_hz")?)?;
        let frame_duration = Lc3FrameDuration::from_us(get_u32("frame_duration_us")?)?;
        let channel_layout = match get_str("layout")? {
            "mono" => Lc3ChannelLayout::Mono,
            "stereo_split" => Lc3ChannelLayout::StereoSplitCis,
            "stereo_interleaved" => Lc3ChannelLayout::StereoInterleaved,
            "quad" => Lc3ChannelLayout::QuadSpatial,
            other => {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("未知声道布局：{}", other),
                });
            }
        };
        let framing = match get_str("framing")? {
            "unframed" => IsoFramingMode::Unframed,
            "framed" => IsoFramingMode::Framed,
            other => {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("未知帧对齐模式：{}", other),
                });
            }
        };
        let phy = match get_str("phy")? {
            "1m" => BlePhyMode::Le1M,
            "2m" => BlePhyMode::Le2M,
            "s2" => BlePhyMode::LeCodedS2,
            "s8" => BlePhyMode::LeCodedS8,
            other => {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("未知 PHY 模式：{}", other),
                });
            }
        };
        let direction = match get_str("direction")? {
            "tx" => IsoDirection::HostToSink,
            "rx" => IsoDirection::SinkToHost,
            "bi" => IsoDirection::Bidirectional,
            other => {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("未知方向模式：{}", other),
                });
            }
        };
        let target_tier = match get_str("target_tier")? {
            "ultra_low" => MonitoringTargetTier::UltraLowLiveMonitor,
            "tracking" => MonitoringTargetTier::InteractiveTracking,
            "cue" => MonitoringTargetTier::CasualCueMonitor,
            "playback" => MonitoringTargetTier::GeneralPlayback,
            other => {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("未知目标档位：{}", other),
                });
            }
        };
        let plc = match get_str("plc")? {
            "mute" => PlcStrategy::Mute,
            "hold" => PlcStrategy::LastFrameHold,
            "pitch" => PlcStrategy::PitchExtrapolate,
            "cng" => PlcStrategy::ComfortNoiseFade,
            other => {
                return Err(Lc3LatencyError::ManifestFormatInvalid {
                    reason: format!("未知丢包隐藏策略：{}", other),
                });
            }
        };

        let spec = Self {
            session_name: get_str("name")?.to_string(),
            codec: Lc3CodecProfile {
                sample_rate,
                frame_duration,
                octets_per_frame: get_u16("octets_per_frame")?,
                frame_blocks_per_sdu: get_u8("frame_blocks")?,
                channel_layout,
            },
            iso: IsoTimingConfig {
                framing,
                phy,
                direction,
                iso_interval_us: get_u32("iso_interval_us")?,
                max_sdu_bytes: get_u16("max_sdu_bytes")?,
                burst_number: get_u8("bn")?,
                flush_timeout: get_u8("ft")?,
                retransmission_number: get_u8("rtn")?,
                subevent_count: get_u8("nse")?,
                max_transport_latency_us: get_u32("mtl_us")?,
                encrypted: get_u8("encrypted")? != 0,
            },
            host: HostPipelineBudget {
                input_capture_us: get_u32("input_capture_us")?,
                dsp_graph_us: get_u32("dsp_graph_us")?,
                output_buffer_frames: get_u32("output_buffer_frames")?,
                encode_cpu_us: get_u32("encode_cpu_us")?,
                decode_cpu_us: get_u32("decode_cpu_us")?,
                sink_dac_output_us: get_u32("sink_dac_us")?,
                presentation_delay_us: get_u32("presentation_delay_us")?,
            },
            target_tier,
            plc,
        };
        spec.iso.validate(&spec.codec)?;
        spec.host.validate(&spec.codec)?;
        Ok(spec)
    }

    pub fn format_summary_zh(&self) -> Result<String, Lc3LatencyError> {
        let report = evaluate_latency_budget(&self.codec, &self.iso, &self.host, self.target_tier)?;
        let status = if report.meets_target {
            "达标"
        } else {
            "超标"
        };
        Ok(format!(
            "会话={} | 采样率={} | 帧长={} | 单通道码率={}bps | 布局={} | 帧对齐={} | PHY={} | 空口占用={}bps | 单向总延迟={}us | 往返延迟={}us | 档位={}({}) | 瓶颈={}({}us)",
            self.session_name,
            self.codec.sample_rate.label(),
            self.codec.frame_duration.label(),
            self.codec.bitrate_bps_per_channel(),
            self.codec.channel_layout.label(),
            self.iso.framing.label(),
            self.iso.phy.label(),
            self.iso.radio_utilization_bps(),
            report.total_one_way_us,
            report.estimated_round_trip_us,
            self.target_tier.label_zh(),
            status,
            report.bottleneck_stage.label_zh(),
            report.bottleneck_us
        ))
    }
}
