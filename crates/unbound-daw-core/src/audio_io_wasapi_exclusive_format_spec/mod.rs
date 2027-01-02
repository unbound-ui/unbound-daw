use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const WAVE_FORMAT_EXTENSIBLE_CB_SIZE: u16 = 22;
const WAVE_FORMAT_EXTENSIBLE_BYTE_LEN: usize = 40;
const REFERENCE_TIME_UNITS_PER_SECOND: u64 = 10_000_000;
const VALID_SPEAKER_MASK_BITS: u32 = 0x0003_FFFF;
const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_EXCLUSIVE_CHANNELS: u16 = 64;

const KSDATAFORMAT_SUBTYPE_PCM_LE: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_LE: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubFormatGuid {
    Pcm,
    IeeeFloat,
    Custom([u8; 16]),
}

impl SubFormatGuid {
    pub fn to_le_bytes(self) -> [u8; 16] {
        match self {
            Self::Pcm => KSDATAFORMAT_SUBTYPE_PCM_LE,
            Self::IeeeFloat => KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_LE,
            Self::Custom(bytes) => bytes,
        }
    }

    pub fn from_le_bytes(bytes: [u8; 16]) -> Self {
        if bytes == KSDATAFORMAT_SUBTYPE_PCM_LE {
            Self::Pcm
        } else if bytes == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_LE {
            Self::IeeeFloat
        } else {
            Self::Custom(bytes)
        }
    }

    pub fn is_standard(self) -> bool {
        matches!(self, Self::Pcm | Self::IeeeFloat)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitContainerProfile {
    Pcm16In16,
    Pcm24In24,
    Pcm24In32,
    Pcm32In32,
    IeeeFloat32,
}

impl BitContainerProfile {
    pub fn sub_format(self) -> SubFormatGuid {
        match self {
            Self::Pcm16In16 | Self::Pcm24In24 | Self::Pcm24In32 | Self::Pcm32In32 => {
                SubFormatGuid::Pcm
            }
            Self::IeeeFloat32 => SubFormatGuid::IeeeFloat,
        }
    }

    pub fn container_bits(self) -> u16 {
        match self {
            Self::Pcm16In16 => 16,
            Self::Pcm24In24 => 24,
            Self::Pcm24In32 | Self::Pcm32In32 | Self::IeeeFloat32 => 32,
        }
    }

    pub fn valid_bits(self) -> u16 {
        match self {
            Self::Pcm16In16 => 16,
            Self::Pcm24In24 | Self::Pcm24In32 => 24,
            Self::Pcm32In32 | Self::IeeeFloat32 => 32,
        }
    }

    pub fn padding_bits(self) -> u16 {
        self.container_bits() - self.valid_bits()
    }

    pub fn bytes_per_sample(self) -> u16 {
        self.container_bits() / 8
    }

    pub fn is_packed_24bit(self) -> bool {
        matches!(self, Self::Pcm24In24)
    }

    pub fn from_descriptor(
        sub_format: SubFormatGuid,
        container_bits: u16,
        valid_bits: u16,
    ) -> Option<Self> {
        match (sub_format, container_bits, valid_bits) {
            (SubFormatGuid::Pcm, 16, 16) => Some(Self::Pcm16In16),
            (SubFormatGuid::Pcm, 24, 24) => Some(Self::Pcm24In24),
            (SubFormatGuid::Pcm, 32, 24) => Some(Self::Pcm24In32),
            (SubFormatGuid::Pcm, 32, 32) => Some(Self::Pcm32In32),
            (SubFormatGuid::IeeeFloat, 32, 32) => Some(Self::IeeeFloat32),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerBit {
    FrontLeft,
    FrontRight,
    FrontCenter,
    LowFrequency,
    BackLeft,
    BackRight,
    FrontLeftOfCenter,
    FrontRightOfCenter,
    BackCenter,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontCenter,
    TopFrontRight,
    TopBackLeft,
    TopBackCenter,
    TopBackRight,
}

impl SpeakerBit {
    pub fn mask_value(self) -> u32 {
        match self {
            Self::FrontLeft => 0x0000_0001,
            Self::FrontRight => 0x0000_0002,
            Self::FrontCenter => 0x0000_0004,
            Self::LowFrequency => 0x0000_0008,
            Self::BackLeft => 0x0000_0010,
            Self::BackRight => 0x0000_0020,
            Self::FrontLeftOfCenter => 0x0000_0040,
            Self::FrontRightOfCenter => 0x0000_0080,
            Self::BackCenter => 0x0000_0100,
            Self::SideLeft => 0x0000_0200,
            Self::SideRight => 0x0000_0400,
            Self::TopCenter => 0x0000_0800,
            Self::TopFrontLeft => 0x0000_1000,
            Self::TopFrontCenter => 0x0000_2000,
            Self::TopFrontRight => 0x0000_4000,
            Self::TopBackLeft => 0x0000_8000,
            Self::TopBackCenter => 0x0001_0000,
            Self::TopBackRight => 0x0002_0000,
        }
    }

    pub fn all_ordered() -> [Self; 18] {
        [
            Self::FrontLeft,
            Self::FrontRight,
            Self::FrontCenter,
            Self::LowFrequency,
            Self::BackLeft,
            Self::BackRight,
            Self::FrontLeftOfCenter,
            Self::FrontRightOfCenter,
            Self::BackCenter,
            Self::SideLeft,
            Self::SideRight,
            Self::TopCenter,
            Self::TopFrontLeft,
            Self::TopFrontCenter,
            Self::TopFrontRight,
            Self::TopBackLeft,
            Self::TopBackCenter,
            Self::TopBackRight,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayoutPreset {
    Mono,
    Stereo,
    Quad,
    Surround51Back,
    Surround51Side,
    Surround71Surround,
    DirectOut,
}

impl SpeakerLayoutPreset {
    pub fn channel_mask(self) -> u32 {
        match self {
            Self::Mono => SpeakerBit::FrontCenter.mask_value(),
            Self::Stereo => {
                SpeakerBit::FrontLeft.mask_value() | SpeakerBit::FrontRight.mask_value()
            }
            Self::Quad => {
                SpeakerBit::FrontLeft.mask_value()
                    | SpeakerBit::FrontRight.mask_value()
                    | SpeakerBit::BackLeft.mask_value()
                    | SpeakerBit::BackRight.mask_value()
            }
            Self::Surround51Back => {
                SpeakerBit::FrontLeft.mask_value()
                    | SpeakerBit::FrontRight.mask_value()
                    | SpeakerBit::FrontCenter.mask_value()
                    | SpeakerBit::LowFrequency.mask_value()
                    | SpeakerBit::BackLeft.mask_value()
                    | SpeakerBit::BackRight.mask_value()
            }
            Self::Surround51Side => {
                SpeakerBit::FrontLeft.mask_value()
                    | SpeakerBit::FrontRight.mask_value()
                    | SpeakerBit::FrontCenter.mask_value()
                    | SpeakerBit::LowFrequency.mask_value()
                    | SpeakerBit::SideLeft.mask_value()
                    | SpeakerBit::SideRight.mask_value()
            }
            Self::Surround71Surround => {
                SpeakerBit::FrontLeft.mask_value()
                    | SpeakerBit::FrontRight.mask_value()
                    | SpeakerBit::FrontCenter.mask_value()
                    | SpeakerBit::LowFrequency.mask_value()
                    | SpeakerBit::BackLeft.mask_value()
                    | SpeakerBit::BackRight.mask_value()
                    | SpeakerBit::SideLeft.mask_value()
                    | SpeakerBit::SideRight.mask_value()
            }
            Self::DirectOut => 0,
        }
    }

    pub fn channel_count(self) -> Option<u16> {
        match self {
            Self::Mono => Some(1),
            Self::Stereo => Some(2),
            Self::Quad => Some(4),
            Self::Surround51Back | Self::Surround51Side => Some(6),
            Self::Surround71Surround => Some(8),
            Self::DirectOut => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeriodAlignMode {
    AlignUp,
    AlignNearest,
    StrictExact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiExclusivePolicy {
    pub allow_packed_24bit: bool,
    pub allow_zero_channel_mask_direct_out: bool,
    pub allow_custom_subformat_guid: bool,
    pub require_standard_sample_rate: bool,
    pub allowed_sample_rates: BTreeSet<u32>,
    pub max_channels: u16,
    pub dma_alignment_bytes: u32,
}

impl Default for WasapiExclusivePolicy {
    fn default() -> Self {
        let mut rates = BTreeSet::new();
        for rate in [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000] {
            rates.insert(rate);
        }
        Self {
            allow_packed_24bit: false,
            allow_zero_channel_mask_direct_out: true,
            allow_custom_subformat_guid: false,
            require_standard_sample_rate: true,
            allowed_sample_rates: rates,
            max_channels: MAX_EXCLUSIVE_CHANNELS,
            dma_alignment_bytes: 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevicePeriodConstraints {
    pub default_period_hns: u64,
    pub min_period_hns: u64,
    pub max_period_hns: u64,
    pub dma_alignment_bytes: u32,
}

impl Default for DevicePeriodConstraints {
    fn default() -> Self {
        Self {
            default_period_hns: 100_000,
            min_period_hns: 30_000,
            max_period_hns: 2_000_000,
            dma_alignment_bytes: 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveFormatExtensible {
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
    pub valid_bits_per_sample: u16,
    pub channel_mask: u32,
    pub sub_format: SubFormatGuid,
}

impl WaveFormatExtensible {
    pub fn from_profile(
        sample_rate: u32,
        channels: u16,
        channel_mask: u32,
        profile: BitContainerProfile,
    ) -> Result<Self, WasapiExclusiveFormatError> {
        if channels == 0 || channels > MAX_EXCLUSIVE_CHANNELS {
            return Err(WasapiExclusiveFormatError::InvalidChannelCount {
                channels,
                max_channels: MAX_EXCLUSIVE_CHANNELS,
            });
        }
        if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&sample_rate) {
            return Err(WasapiExclusiveFormatError::SampleRateOutOfRange {
                sample_rate,
                min_hz: MIN_SUPPORTED_SAMPLE_RATE_HZ,
                max_hz: MAX_SUPPORTED_SAMPLE_RATE_HZ,
            });
        }
        let bytes_per_sample = profile.bytes_per_sample();
        let block_align = match channels.checked_mul(bytes_per_sample) {
            Some(v) => v,
            None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
        };
        let avg_bytes_per_sec = match sample_rate.checked_mul(u32::from(block_align)) {
            Some(v) => v,
            None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
        };
        Ok(Self {
            format_tag: WAVE_FORMAT_EXTENSIBLE_TAG,
            channels,
            sample_rate,
            avg_bytes_per_sec,
            block_align,
            bits_per_sample: profile.container_bits(),
            cb_size: WAVE_FORMAT_EXTENSIBLE_CB_SIZE,
            valid_bits_per_sample: profile.valid_bits(),
            channel_mask,
            sub_format: profile.sub_format(),
        })
    }

    pub fn encode_le_bytes(&self) -> [u8; 40] {
        let mut out = [0u8; WAVE_FORMAT_EXTENSIBLE_BYTE_LEN];
        out[0..2].copy_from_slice(&self.format_tag.to_le_bytes());
        out[2..4].copy_from_slice(&self.channels.to_le_bytes());
        out[4..8].copy_from_slice(&self.sample_rate.to_le_bytes());
        out[8..12].copy_from_slice(&self.avg_bytes_per_sec.to_le_bytes());
        out[12..14].copy_from_slice(&self.block_align.to_le_bytes());
        out[14..16].copy_from_slice(&self.bits_per_sample.to_le_bytes());
        out[16..18].copy_from_slice(&self.cb_size.to_le_bytes());
        out[18..20].copy_from_slice(&self.valid_bits_per_sample.to_le_bytes());
        out[20..24].copy_from_slice(&self.channel_mask.to_le_bytes());
        out[24..40].copy_from_slice(&self.sub_format.to_le_bytes());
        out
    }

    pub fn decode_le_bytes(bytes: &[u8]) -> Result<Self, WasapiExclusiveFormatError> {
        if bytes.len() != WAVE_FORMAT_EXTENSIBLE_BYTE_LEN {
            return Err(WasapiExclusiveFormatError::InvalidWireLength {
                actual: bytes.len(),
                required: WAVE_FORMAT_EXTENSIBLE_BYTE_LEN,
            });
        }
        let format_tag = u16::from_le_bytes([bytes[0], bytes[1]]);
        let channels = u16::from_le_bytes([bytes[2], bytes[3]]);
        let sample_rate = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let avg_bytes_per_sec = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let block_align = u16::from_le_bytes([bytes[12], bytes[13]]);
        let bits_per_sample = u16::from_le_bytes([bytes[14], bytes[15]]);
        let cb_size = u16::from_le_bytes([bytes[16], bytes[17]]);
        let valid_bits_per_sample = u16::from_le_bytes([bytes[18], bytes[19]]);
        let channel_mask = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let mut guid = [0u8; 16];
        guid.copy_from_slice(&bytes[24..40]);
        Ok(Self {
            format_tag,
            channels,
            sample_rate,
            avg_bytes_per_sec,
            block_align,
            bits_per_sample,
            cb_size,
            valid_bits_per_sample,
            channel_mask,
            sub_format: SubFormatGuid::from_le_bytes(guid),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMaskAnalysis {
    pub channel_mask: u32,
    pub is_direct_out: bool,
    pub ordered_speakers: Vec<SpeakerBit>,
    pub speaker_set: BTreeSet<SpeakerBit>,
    pub index_to_speaker: BTreeMap<u16, SpeakerBit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedExclusiveFormat {
    pub format: WaveFormatExtensible,
    pub profile: Option<BitContainerProfile>,
    pub padding_bits: u16,
    pub channel_analysis: ChannelMaskAnalysis,
    pub frame_quantum_for_dma: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignedPeriodPlan {
    pub requested_period_hns: u64,
    pub aligned_period_hns: u64,
    pub buffer_duration_hns: u64,
    pub aligned_frames: u64,
    pub buffer_bytes: u64,
    pub frame_quantum: u64,
    pub dma_alignment_bytes: u32,
    pub was_adjusted: bool,
    pub single_buffer_latency_us: u64,
    pub round_trip_latency_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExclusiveFormatCandidate {
    pub sample_rate: u32,
    pub channels: u16,
    pub channel_mask: u32,
    pub profile: BitContainerProfile,
    pub requested_period_hns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedCandidateEntry {
    pub candidate_index: usize,
    pub format: ValidatedExclusiveFormat,
    pub period_plan: AlignedPeriodPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedCandidateEntry {
    pub candidate_index: usize,
    pub error: WasapiExclusiveFormatError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExclusiveFormatMatrixReport {
    pub accepted: Vec<AcceptedCandidateEntry>,
    pub rejected: Vec<RejectedCandidateEntry>,
    pub supported_sample_rates: BTreeSet<u32>,
    pub error_counts_by_code: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiExclusiveFormatError {
    InvalidWireLength {
        actual: usize,
        required: usize,
    },
    InvalidFormatTag {
        actual: u16,
        required: u16,
    },
    InvalidExtensionSize {
        actual: u16,
        required: u16,
    },
    InvalidChannelCount {
        channels: u16,
        max_channels: u16,
    },
    SampleRateOutOfRange {
        sample_rate: u32,
        min_hz: u32,
        max_hz: u32,
    },
    SampleRateNotInPolicy {
        sample_rate: u32,
    },
    InvalidContainerBitDepth {
        bits_per_sample: u16,
    },
    InvalidValidBitDepth {
        valid_bits: u16,
        container_bits: u16,
    },
    Packed24BitDisallowed,
    UnsupportedIeeeFloatBitDepth {
        container_bits: u16,
        valid_bits: u16,
    },
    CustomSubFormatDisallowed,
    BlockAlignMismatch {
        actual: u16,
        required: u16,
    },
    AvgBytesPerSecMismatch {
        actual: u32,
        required: u32,
    },
    ReservedSpeakerBitsSet {
        reserved_bits: u32,
    },
    ZeroChannelMaskDisallowed,
    ChannelMaskBitCountMismatch {
        mask_bits: u32,
        channels: u16,
    },
    InvalidDmaAlignment {
        alignment_bytes: u32,
    },
    InvalidDevicePeriodConstraints {
        min_period_hns: u64,
        default_period_hns: u64,
        max_period_hns: u64,
    },
    EventPeriodAsymmetric {
        buffer_duration_hns: u64,
        periodicity_hns: u64,
    },
    PeriodOutOfDeviceRange {
        period_hns: u64,
        min_period_hns: u64,
        max_period_hns: u64,
    },
    PeriodNotDmaAligned {
        buffer_bytes: u64,
        dma_alignment_bytes: u32,
    },
    ArithmeticOverflow,
}

impl WasapiExclusiveFormatError {
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::InvalidWireLength { .. } => "WIRE_LENGTH",
            Self::InvalidFormatTag { .. } => "FORMAT_TAG",
            Self::InvalidExtensionSize { .. } => "CB_SIZE",
            Self::InvalidChannelCount { .. } => "CHANNEL_COUNT",
            Self::SampleRateOutOfRange { .. } => "SAMPLE_RATE_RANGE",
            Self::SampleRateNotInPolicy { .. } => "SAMPLE_RATE_POLICY",
            Self::InvalidContainerBitDepth { .. } => "CONTAINER_BITS",
            Self::InvalidValidBitDepth { .. } => "VALID_BITS",
            Self::Packed24BitDisallowed => "PACKED_24BIT",
            Self::UnsupportedIeeeFloatBitDepth { .. } => "IEEE_FLOAT_BITS",
            Self::CustomSubFormatDisallowed => "CUSTOM_SUBFORMAT",
            Self::BlockAlignMismatch { .. } => "BLOCK_ALIGN",
            Self::AvgBytesPerSecMismatch { .. } => "AVG_BYTES_PER_SEC",
            Self::ReservedSpeakerBitsSet { .. } => "RESERVED_SPEAKER_BITS",
            Self::ZeroChannelMaskDisallowed => "ZERO_CHANNEL_MASK",
            Self::ChannelMaskBitCountMismatch { .. } => "CHANNEL_MASK_COUNT",
            Self::InvalidDmaAlignment { .. } => "DMA_ALIGNMENT",
            Self::InvalidDevicePeriodConstraints { .. } => "DEVICE_PERIOD_CONSTRAINTS",
            Self::EventPeriodAsymmetric { .. } => "EVENT_PERIOD_ASYMMETRIC",
            Self::PeriodOutOfDeviceRange { .. } => "PERIOD_OUT_OF_RANGE",
            Self::PeriodNotDmaAligned { .. } => "PERIOD_NOT_DMA_ALIGNED",
            Self::ArithmeticOverflow => "ARITHMETIC_OVERFLOW",
        }
    }
}

impl fmt::Display for WasapiExclusiveFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWireLength { actual, required } => {
                write!(
                    f,
                    "扩展波形格式字节长度无效：实际为 {} 字节，要求为 {} 字节",
                    actual, required
                )
            }
            Self::InvalidFormatTag { actual, required } => {
                write!(
                    f,
                    "格式标识无效：实际为 0x{:04X}，独占扩展格式要求为 0x{:04X}",
                    actual, required
                )
            }
            Self::InvalidExtensionSize { actual, required } => {
                write!(
                    f,
                    "扩展头长度无效：实际为 {} 字节，要求为 {} 字节",
                    actual, required
                )
            }
            Self::InvalidChannelCount {
                channels,
                max_channels,
            } => {
                write!(
                    f,
                    "声道数超出允许范围：当前为 {}，允许范围为 1 至 {}",
                    channels, max_channels
                )
            }
            Self::SampleRateOutOfRange {
                sample_rate,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "采样率 {} 赫兹超出允许范围（{} 至 {} 赫兹）",
                    sample_rate, min_hz, max_hz
                )
            }
            Self::SampleRateNotInPolicy { sample_rate } => {
                write!(
                    f,
                    "采样率 {} 赫兹不在当前策略允许的标准采样率集合中",
                    sample_rate
                )
            }
            Self::InvalidContainerBitDepth { bits_per_sample } => {
                write!(
                    f,
                    "容器位深 {} 无效：必须为非零的 8 的整数倍且不超过 64 位",
                    bits_per_sample
                )
            }
            Self::InvalidValidBitDepth {
                valid_bits,
                container_bits,
            } => {
                write!(
                    f,
                    "有效位深 {} 无效：必须在 8 至容器位深 {} 之间",
                    valid_bits, container_bits
                )
            }
            Self::Packed24BitDisallowed => {
                write!(
                    f,
                    "当前策略禁止使用 24 位紧凑容器，请改用 32 位容器封装 24 位有效采样"
                )
            }
            Self::UnsupportedIeeeFloatBitDepth {
                container_bits,
                valid_bits,
            } => {
                write!(
                    f,
                    "浮点子格式位深不受支持：容器位深为 {}，有效位深为 {}，仅支持 32 位容器与 32 位有效位深",
                    container_bits, valid_bits
                )
            }
            Self::CustomSubFormatDisallowed => {
                write!(f, "当前策略禁止使用非标准自定义子格式标识")
            }
            Self::BlockAlignMismatch { actual, required } => {
                write!(
                    f,
                    "帧字节对齐值不匹配：实际为 {} 字节，按声道与容器位深计算应为 {} 字节",
                    actual, required
                )
            }
            Self::AvgBytesPerSecMismatch { actual, required } => {
                write!(
                    f,
                    "每秒平均字节率不匹配：实际为 {}，按采样率与帧字节对齐计算应为 {}",
                    actual, required
                )
            }
            Self::ReservedSpeakerBitsSet { reserved_bits } => {
                write!(f, "声道掩码包含未定义的保留位：0x{:08X}", reserved_bits)
            }
            Self::ZeroChannelMaskDisallowed => {
                write!(f, "当前策略禁止声道掩码为零的直出未映射模式")
            }
            Self::ChannelMaskBitCountMismatch {
                mask_bits,
                channels,
            } => {
                write!(
                    f,
                    "声道掩码置位数量与声道数不一致：掩码置位 {} 个，声明声道数为 {}",
                    mask_bits, channels
                )
            }
            Self::InvalidDmaAlignment { alignment_bytes } => {
                write!(
                    f,
                    "硬件内存对齐字节数 {} 无效：必须为正的 2 的幂次",
                    alignment_bytes
                )
            }
            Self::InvalidDevicePeriodConstraints {
                min_period_hns,
                default_period_hns,
                max_period_hns,
            } => {
                write!(
                    f,
                    "设备周期约束无效：最小周期 {}、默认周期 {}、最大周期 {} 不满足递增且非零要求",
                    min_period_hns, default_period_hns, max_period_hns
                )
            }
            Self::EventPeriodAsymmetric {
                buffer_duration_hns,
                periodicity_hns,
            } => {
                write!(
                    f,
                    "独占事件驱动模式要求缓冲时长与周期严格相等：缓冲时长为 {}，周期为 {}",
                    buffer_duration_hns, periodicity_hns
                )
            }
            Self::PeriodOutOfDeviceRange {
                period_hns,
                min_period_hns,
                max_period_hns,
            } => {
                write!(
                    f,
                    "事件周期 {} 超出设备允许范围（{} 至 {}，单位百纳秒）",
                    period_hns, min_period_hns, max_period_hns
                )
            }
            Self::PeriodNotDmaAligned {
                buffer_bytes,
                dma_alignment_bytes,
            } => {
                write!(
                    f,
                    "严格对齐模式下缓冲字节数 {} 未按硬件对齐粒度 {} 字节整除",
                    buffer_bytes, dma_alignment_bytes
                )
            }
            Self::ArithmeticOverflow => {
                write!(f, "格式或周期计算过程中发生整数溢出")
            }
        }
    }
}

impl std::error::Error for WasapiExclusiveFormatError {}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn compute_dma_frame_quantum(
    block_align: u16,
    dma_alignment_bytes: u32,
) -> Result<u64, WasapiExclusiveFormatError> {
    if block_align == 0 {
        return Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            actual: 0,
            required: 1,
        });
    }
    if dma_alignment_bytes == 0 || !dma_alignment_bytes.is_power_of_two() {
        return Err(WasapiExclusiveFormatError::InvalidDmaAlignment {
            alignment_bytes: dma_alignment_bytes,
        });
    }
    let align_u64 = u64::from(dma_alignment_bytes);
    let block_u64 = u64::from(block_align);
    let divisor = gcd_u64(align_u64, block_u64);
    Ok(align_u64 / divisor)
}

pub fn frames_from_hns_rounded(
    sample_rate: u32,
    period_hns: u64,
) -> Result<u64, WasapiExclusiveFormatError> {
    let numerator = match u128::from(period_hns).checked_mul(u128::from(sample_rate)) {
        Some(v) => v,
        None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    };
    let half = u128::from(REFERENCE_TIME_UNITS_PER_SECOND / 2);
    let rounded = (numerator + half) / u128::from(REFERENCE_TIME_UNITS_PER_SECOND);
    match u64::try_from(rounded) {
        Ok(v) => Ok(v),
        Err(_) => Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    }
}

pub fn hns_from_frames_rounded(
    sample_rate: u32,
    frames: u64,
) -> Result<u64, WasapiExclusiveFormatError> {
    if sample_rate == 0 {
        return Err(WasapiExclusiveFormatError::SampleRateOutOfRange {
            sample_rate,
            min_hz: MIN_SUPPORTED_SAMPLE_RATE_HZ,
            max_hz: MAX_SUPPORTED_SAMPLE_RATE_HZ,
        });
    }
    let numerator =
        match u128::from(frames).checked_mul(u128::from(REFERENCE_TIME_UNITS_PER_SECOND)) {
            Some(v) => v,
            None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
        };
    let denom = u128::from(sample_rate);
    let rounded = (numerator + denom / 2) / denom;
    match u64::try_from(rounded) {
        Ok(v) => Ok(v),
        Err(_) => Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    }
}

pub fn analyze_channel_mask(
    channels: u16,
    channel_mask: u32,
    allow_zero_direct_out: bool,
) -> Result<ChannelMaskAnalysis, WasapiExclusiveFormatError> {
    if channels == 0 || channels > MAX_EXCLUSIVE_CHANNELS {
        return Err(WasapiExclusiveFormatError::InvalidChannelCount {
            channels,
            max_channels: MAX_EXCLUSIVE_CHANNELS,
        });
    }
    let reserved_bits = channel_mask & !VALID_SPEAKER_MASK_BITS;
    if reserved_bits != 0 {
        return Err(WasapiExclusiveFormatError::ReservedSpeakerBitsSet { reserved_bits });
    }
    if channel_mask == 0 {
        if !allow_zero_direct_out {
            return Err(WasapiExclusiveFormatError::ZeroChannelMaskDisallowed);
        }
        return Ok(ChannelMaskAnalysis {
            channel_mask: 0,
            is_direct_out: true,
            ordered_speakers: Vec::new(),
            speaker_set: BTreeSet::new(),
            index_to_speaker: BTreeMap::new(),
        });
    }
    let bit_count = channel_mask.count_ones();
    if bit_count != u32::from(channels) {
        return Err(WasapiExclusiveFormatError::ChannelMaskBitCountMismatch {
            mask_bits: bit_count,
            channels,
        });
    }
    let mut ordered_speakers = Vec::new();
    let mut speaker_set = BTreeSet::new();
    let mut index_to_speaker = BTreeMap::new();
    let mut ch_idx: u16 = 0;
    for speaker in SpeakerBit::all_ordered() {
        if (channel_mask & speaker.mask_value()) != 0 {
            ordered_speakers.push(speaker);
            speaker_set.insert(speaker);
            index_to_speaker.insert(ch_idx, speaker);
            ch_idx += 1;
        }
    }
    Ok(ChannelMaskAnalysis {
        channel_mask,
        is_direct_out: false,
        ordered_speakers,
        speaker_set,
        index_to_speaker,
    })
}

pub fn validate_wave_format_extensible(
    format: &WaveFormatExtensible,
    policy: &WasapiExclusivePolicy,
) -> Result<ValidatedExclusiveFormat, WasapiExclusiveFormatError> {
    if format.format_tag != WAVE_FORMAT_EXTENSIBLE_TAG {
        return Err(WasapiExclusiveFormatError::InvalidFormatTag {
            actual: format.format_tag,
            required: WAVE_FORMAT_EXTENSIBLE_TAG,
        });
    }
    if format.cb_size != WAVE_FORMAT_EXTENSIBLE_CB_SIZE {
        return Err(WasapiExclusiveFormatError::InvalidExtensionSize {
            actual: format.cb_size,
            required: WAVE_FORMAT_EXTENSIBLE_CB_SIZE,
        });
    }
    if format.channels == 0 || format.channels > policy.max_channels {
        return Err(WasapiExclusiveFormatError::InvalidChannelCount {
            channels: format.channels,
            max_channels: policy.max_channels,
        });
    }
    if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&format.sample_rate)
    {
        return Err(WasapiExclusiveFormatError::SampleRateOutOfRange {
            sample_rate: format.sample_rate,
            min_hz: MIN_SUPPORTED_SAMPLE_RATE_HZ,
            max_hz: MAX_SUPPORTED_SAMPLE_RATE_HZ,
        });
    }
    if policy.require_standard_sample_rate
        && !policy.allowed_sample_rates.contains(&format.sample_rate)
    {
        return Err(WasapiExclusiveFormatError::SampleRateNotInPolicy {
            sample_rate: format.sample_rate,
        });
    }
    if format.bits_per_sample == 0
        || format.bits_per_sample > 64
        || !format.bits_per_sample.is_multiple_of(8)
    {
        return Err(WasapiExclusiveFormatError::InvalidContainerBitDepth {
            bits_per_sample: format.bits_per_sample,
        });
    }
    if format.valid_bits_per_sample < 8 || format.valid_bits_per_sample > format.bits_per_sample {
        return Err(WasapiExclusiveFormatError::InvalidValidBitDepth {
            valid_bits: format.valid_bits_per_sample,
            container_bits: format.bits_per_sample,
        });
    }
    match format.sub_format {
        SubFormatGuid::Pcm => {
            if format.bits_per_sample == 24 && !policy.allow_packed_24bit {
                return Err(WasapiExclusiveFormatError::Packed24BitDisallowed);
            }
        }
        SubFormatGuid::IeeeFloat => {
            if format.bits_per_sample != 32 || format.valid_bits_per_sample != 32 {
                return Err(WasapiExclusiveFormatError::UnsupportedIeeeFloatBitDepth {
                    container_bits: format.bits_per_sample,
                    valid_bits: format.valid_bits_per_sample,
                });
            }
        }
        SubFormatGuid::Custom(_) => {
            if !policy.allow_custom_subformat_guid {
                return Err(WasapiExclusiveFormatError::CustomSubFormatDisallowed);
            }
        }
    }

    let bytes_per_sample = format.bits_per_sample / 8;
    let required_block_align = match format.channels.checked_mul(bytes_per_sample) {
        Some(v) => v,
        None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    };
    if format.block_align != required_block_align {
        return Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            actual: format.block_align,
            required: required_block_align,
        });
    }
    let required_avg_bytes = match format
        .sample_rate
        .checked_mul(u32::from(required_block_align))
    {
        Some(v) => v,
        None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    };
    if format.avg_bytes_per_sec != required_avg_bytes {
        return Err(WasapiExclusiveFormatError::AvgBytesPerSecMismatch {
            actual: format.avg_bytes_per_sec,
            required: required_avg_bytes,
        });
    }

    let channel_analysis = analyze_channel_mask(
        format.channels,
        format.channel_mask,
        policy.allow_zero_channel_mask_direct_out,
    )?;
    let frame_quantum_for_dma =
        compute_dma_frame_quantum(format.block_align, policy.dma_alignment_bytes)?;
    let profile = BitContainerProfile::from_descriptor(
        format.sub_format,
        format.bits_per_sample,
        format.valid_bits_per_sample,
    );

    Ok(ValidatedExclusiveFormat {
        format: *format,
        profile,
        padding_bits: format.bits_per_sample - format.valid_bits_per_sample,
        channel_analysis,
        frame_quantum_for_dma,
    })
}

pub fn align_event_period_plan(
    format: &WaveFormatExtensible,
    requested_buffer_duration_hns: u64,
    requested_periodicity_hns: u64,
    constraints: &DevicePeriodConstraints,
    mode: PeriodAlignMode,
) -> Result<AlignedPeriodPlan, WasapiExclusiveFormatError> {
    if constraints.min_period_hns == 0
        || constraints.default_period_hns < constraints.min_period_hns
        || constraints.max_period_hns < constraints.default_period_hns
    {
        return Err(WasapiExclusiveFormatError::InvalidDevicePeriodConstraints {
            min_period_hns: constraints.min_period_hns,
            default_period_hns: constraints.default_period_hns,
            max_period_hns: constraints.max_period_hns,
        });
    }
    if requested_buffer_duration_hns != requested_periodicity_hns {
        return Err(WasapiExclusiveFormatError::EventPeriodAsymmetric {
            buffer_duration_hns: requested_buffer_duration_hns,
            periodicity_hns: requested_periodicity_hns,
        });
    }
    if requested_periodicity_hns < constraints.min_period_hns
        || requested_periodicity_hns > constraints.max_period_hns
    {
        return Err(WasapiExclusiveFormatError::PeriodOutOfDeviceRange {
            period_hns: requested_periodicity_hns,
            min_period_hns: constraints.min_period_hns,
            max_period_hns: constraints.max_period_hns,
        });
    }

    let frame_quantum =
        compute_dma_frame_quantum(format.block_align, constraints.dma_alignment_bytes)?;
    let raw_frames = frames_from_hns_rounded(format.sample_rate, requested_periodicity_hns)?;
    let min_frames =
        frames_from_hns_rounded(format.sample_rate, constraints.min_period_hns)?.max(1);

    let aligned_frames = match mode {
        PeriodAlignMode::StrictExact => {
            let bytes = match raw_frames.checked_mul(u64::from(format.block_align)) {
                Some(v) => v,
                None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
            };
            let align_u64 = u64::from(constraints.dma_alignment_bytes);
            if raw_frames == 0 || !bytes.is_multiple_of(align_u64) {
                return Err(WasapiExclusiveFormatError::PeriodNotDmaAligned {
                    buffer_bytes: bytes,
                    dma_alignment_bytes: constraints.dma_alignment_bytes,
                });
            }
            raw_frames
        }
        PeriodAlignMode::AlignUp => {
            let base = raw_frames.max(min_frames);
            let rem = base % frame_quantum;
            if rem == 0 {
                base
            } else {
                match base.checked_add(frame_quantum - rem) {
                    Some(v) => v,
                    None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
                }
            }
        }
        PeriodAlignMode::AlignNearest => {
            let base = raw_frames.max(min_frames);
            let rem = base % frame_quantum;
            if rem == 0 {
                base
            } else {
                let down = base - rem;
                let up = match base.checked_add(frame_quantum - rem) {
                    Some(v) => v,
                    None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
                };
                if down >= min_frames && rem * 2 < frame_quantum {
                    down
                } else {
                    up
                }
            }
        }
    };

    let aligned_period_hns = hns_from_frames_rounded(format.sample_rate, aligned_frames)?;
    if aligned_period_hns < constraints.min_period_hns
        || aligned_period_hns > constraints.max_period_hns
    {
        return Err(WasapiExclusiveFormatError::PeriodOutOfDeviceRange {
            period_hns: aligned_period_hns,
            min_period_hns: constraints.min_period_hns,
            max_period_hns: constraints.max_period_hns,
        });
    }

    let buffer_bytes = match aligned_frames.checked_mul(u64::from(format.block_align)) {
        Some(v) => v,
        None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    };
    let single_buffer_latency_us = aligned_period_hns / 10;
    let round_trip_latency_us = match single_buffer_latency_us.checked_mul(2) {
        Some(v) => v,
        None => return Err(WasapiExclusiveFormatError::ArithmeticOverflow),
    };

    Ok(AlignedPeriodPlan {
        requested_period_hns: requested_periodicity_hns,
        aligned_period_hns,
        buffer_duration_hns: aligned_period_hns,
        aligned_frames,
        buffer_bytes,
        frame_quantum,
        dma_alignment_bytes: constraints.dma_alignment_bytes,
        was_adjusted: aligned_frames != raw_frames
            || aligned_period_hns != requested_periodicity_hns,
        single_buffer_latency_us,
        round_trip_latency_us,
    })
}

pub fn build_exclusive_fallback_chain(
    preferred: BitContainerProfile,
    allow_packed_24bit: bool,
) -> Vec<BitContainerProfile> {
    let full_order = [
        BitContainerProfile::IeeeFloat32,
        BitContainerProfile::Pcm32In32,
        BitContainerProfile::Pcm24In32,
        BitContainerProfile::Pcm24In24,
        BitContainerProfile::Pcm16In16,
    ];
    let mut chain = Vec::new();
    if !preferred.is_packed_24bit() || allow_packed_24bit {
        chain.push(preferred);
    }
    for candidate in full_order {
        if candidate == preferred {
            continue;
        }
        if candidate.is_packed_24bit() && !allow_packed_24bit {
            continue;
        }
        chain.push(candidate);
    }
    chain
}

pub fn validate_exclusive_device_matrix(
    candidates: &[ExclusiveFormatCandidate],
    policy: &WasapiExclusivePolicy,
    constraints: &DevicePeriodConstraints,
    align_mode: PeriodAlignMode,
) -> ExclusiveFormatMatrixReport {
    let mut accepted = Vec::new();
    let mut rejected = Vec::new();
    let mut supported_sample_rates = BTreeSet::new();
    let mut error_counts_by_code = BTreeMap::new();

    for (idx, candidate) in candidates.iter().enumerate() {
        let format_res = WaveFormatExtensible::from_profile(
            candidate.sample_rate,
            candidate.channels,
            candidate.channel_mask,
            candidate.profile,
        )
        .and_then(|fmt| validate_wave_format_extensible(&fmt, policy));

        match format_res {
            Ok(validated) => {
                match align_event_period_plan(
                    &validated.format,
                    candidate.requested_period_hns,
                    candidate.requested_period_hns,
                    constraints,
                    align_mode,
                ) {
                    Ok(period_plan) => {
                        supported_sample_rates.insert(validated.format.sample_rate);
                        accepted.push(AcceptedCandidateEntry {
                            candidate_index: idx,
                            format: validated,
                            period_plan,
                        });
                    }
                    Err(err) => {
                        let key = err.error_code().to_string();
                        let count = match error_counts_by_code.get(&key) {
                            Some(v) => *v + 1,
                            None => 1,
                        };
                        error_counts_by_code.insert(key, count);
                        rejected.push(RejectedCandidateEntry {
                            candidate_index: idx,
                            error: err,
                        });
                    }
                }
            }
            Err(err) => {
                let key = err.error_code().to_string();
                let count = match error_counts_by_code.get(&key) {
                    Some(v) => *v + 1,
                    None => 1,
                };
                error_counts_by_code.insert(key, count);
                rejected.push(RejectedCandidateEntry {
                    candidate_index: idx,
                    error: err,
                });
            }
        }
    }

    ExclusiveFormatMatrixReport {
        accepted,
        rejected,
        supported_sample_rates,
        error_counts_by_code,
    }
}

#[cfg(test)]
mod tests;
