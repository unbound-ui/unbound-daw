use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const MIN_EXTENSIBLE_CB_SIZE: u16 = 22;
const WAVE_FORMAT_EXTENSIBLE_BYTES: usize = 40;
const KSDATAFORMAT_SUBTYPE_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
const SPEAKER_FRONT_LEFT: u32 = 0x0000_0001;
const SPEAKER_FRONT_RIGHT: u32 = 0x0000_0002;
const SPEAKER_FRONT_CENTER: u32 = 0x0000_0004;
const SPEAKER_LOW_FREQUENCY: u32 = 0x0000_0008;
const SPEAKER_BACK_LEFT: u32 = 0x0000_0010;
const SPEAKER_BACK_RIGHT: u32 = 0x0000_0020;
const SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x0000_0040;
const SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x0000_0080;
const SPEAKER_BACK_CENTER: u32 = 0x0000_0100;
const SPEAKER_SIDE_LEFT: u32 = 0x0000_0200;
const SPEAKER_SIDE_RIGHT: u32 = 0x0000_0400;
const SPEAKER_TOP_CENTER: u32 = 0x0000_0800;
const SPEAKER_TOP_FRONT_LEFT: u32 = 0x0000_1000;
const SPEAKER_TOP_FRONT_CENTER: u32 = 0x0000_2000;
const SPEAKER_TOP_FRONT_RIGHT: u32 = 0x0000_4000;
const SPEAKER_TOP_BACK_LEFT: u32 = 0x0000_8000;
const SPEAKER_TOP_BACK_CENTER: u32 = 0x0001_0000;
const SPEAKER_TOP_BACK_RIGHT: u32 = 0x0002_0000;
const KNOWN_SPEAKER_MASK: u32 = 0x0003_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WaveFormatSubType {
    Pcm,
    IeeeFloat,
    Custom([u8; 16]),
}

impl WaveFormatSubType {
    pub fn to_guid_bytes(self) -> [u8; 16] {
        match self {
            Self::Pcm => KSDATAFORMAT_SUBTYPE_PCM,
            Self::IeeeFloat => KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
            Self::Custom(bytes) => bytes,
        }
    }

    pub fn from_guid_bytes(bytes: [u8; 16]) -> Self {
        if bytes == KSDATAFORMAT_SUBTYPE_PCM {
            Self::Pcm
        } else if bytes == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
            Self::IeeeFloat
        } else {
            Self::Custom(bytes)
        }
    }

    pub fn is_supported_exclusive(self) -> bool {
        matches!(self, Self::Pcm | Self::IeeeFloat)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pcm => "整数 PCM",
            Self::IeeeFloat => "IEEE 浮点",
            Self::Custom(_) => "自定义子格式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    pub fn all() -> [Self; 18] {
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

    pub fn mask_bit(self) -> u32 {
        match self {
            Self::FrontLeft => SPEAKER_FRONT_LEFT,
            Self::FrontRight => SPEAKER_FRONT_RIGHT,
            Self::FrontCenter => SPEAKER_FRONT_CENTER,
            Self::LowFrequency => SPEAKER_LOW_FREQUENCY,
            Self::BackLeft => SPEAKER_BACK_LEFT,
            Self::BackRight => SPEAKER_BACK_RIGHT,
            Self::FrontLeftOfCenter => SPEAKER_FRONT_LEFT_OF_CENTER,
            Self::FrontRightOfCenter => SPEAKER_FRONT_RIGHT_OF_CENTER,
            Self::BackCenter => SPEAKER_BACK_CENTER,
            Self::SideLeft => SPEAKER_SIDE_LEFT,
            Self::SideRight => SPEAKER_SIDE_RIGHT,
            Self::TopCenter => SPEAKER_TOP_CENTER,
            Self::TopFrontLeft => SPEAKER_TOP_FRONT_LEFT,
            Self::TopFrontCenter => SPEAKER_TOP_FRONT_CENTER,
            Self::TopFrontRight => SPEAKER_TOP_FRONT_RIGHT,
            Self::TopBackLeft => SPEAKER_TOP_BACK_LEFT,
            Self::TopBackCenter => SPEAKER_TOP_BACK_CENTER,
            Self::TopBackRight => SPEAKER_TOP_BACK_RIGHT,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FrontLeft => "前左",
            Self::FrontRight => "前右",
            Self::FrontCenter => "前中",
            Self::LowFrequency => "低频效果",
            Self::BackLeft => "后左",
            Self::BackRight => "后右",
            Self::FrontLeftOfCenter => "前中偏左",
            Self::FrontRightOfCenter => "前中偏右",
            Self::BackCenter => "后中",
            Self::SideLeft => "侧左",
            Self::SideRight => "侧右",
            Self::TopCenter => "顶中",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontCenter => "顶前中",
            Self::TopFrontRight => "顶前右",
            Self::TopBackLeft => "顶后左",
            Self::TopBackCenter => "顶后中",
            Self::TopBackRight => "顶后右",
        }
    }
}

pub fn decode_channel_mask(mask: u32) -> Vec<SpeakerBit> {
    let mut speakers = Vec::new();
    for speaker in SpeakerBit::all() {
        if (mask & speaker.mask_bit()) != 0 {
            speakers.push(speaker);
        }
    }
    speakers
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayoutPreset {
    Mono,
    Stereo,
    Surround21,
    Quad,
    Surround51Back,
    Surround51Side,
    Surround71,
}

impl ChannelLayoutPreset {
    pub fn channel_mask(self) -> u32 {
        match self {
            Self::Mono => SPEAKER_FRONT_CENTER,
            Self::Stereo => SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
            Self::Surround21 => SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_LOW_FREQUENCY,
            Self::Quad => {
                SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_BACK_LEFT | SPEAKER_BACK_RIGHT
            }
            Self::Surround51Back => {
                SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_BACK_LEFT
                    | SPEAKER_BACK_RIGHT
            }
            Self::Surround51Side => {
                SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_SIDE_LEFT
                    | SPEAKER_SIDE_RIGHT
            }
            Self::Surround71 => {
                SPEAKER_FRONT_LEFT
                    | SPEAKER_FRONT_RIGHT
                    | SPEAKER_FRONT_CENTER
                    | SPEAKER_LOW_FREQUENCY
                    | SPEAKER_BACK_LEFT
                    | SPEAKER_BACK_RIGHT
                    | SPEAKER_SIDE_LEFT
                    | SPEAKER_SIDE_RIGHT
            }
        }
    }

    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround21 => 3,
            Self::Quad => 4,
            Self::Surround51Back | Self::Surround51Side => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn from_mask(mask: u32) -> Option<Self> {
        let presets = [
            Self::Mono,
            Self::Stereo,
            Self::Surround21,
            Self::Quad,
            Self::Surround51Back,
            Self::Surround51Side,
            Self::Surround71,
        ];
        for preset in presets {
            if preset.channel_mask() == mask {
                return Some(preset);
            }
        }
        None
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Surround21 => "2.1 声道",
            Self::Quad => "四声道",
            Self::Surround51Back => "5.1 后环绕",
            Self::Surround51Side => "5.1 侧环绕",
            Self::Surround71 => "7.1 环绕",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveFormatExtensibleSpec {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
    pub valid_bits_per_sample: u16,
    pub channel_mask: u32,
    pub sub_format: WaveFormatSubType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExclusiveModePolicy {
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub max_channels: u16,
    pub allow_partial_channel_mask: bool,
    pub allow_unknown_mask_bits: bool,
}

impl ExclusiveModePolicy {
    pub fn standard() -> Self {
        Self {
            min_sample_rate: 8_000,
            max_sample_rate: 384_000,
            max_channels: 32,
            allow_partial_channel_mask: false,
            allow_unknown_mask_bits: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerPackingKind {
    TightlyPacked,
    PaddedContainer,
}

impl ContainerPackingKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TightlyPacked => "紧凑封装",
            Self::PaddedContainer => "容器填充封装",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedExclusiveFormatReport {
    pub channels: u16,
    pub samples_per_sec: u32,
    pub block_align: u16,
    pub avg_bytes_per_sec: u32,
    pub container_bits: u16,
    pub valid_bits: u16,
    pub padding_bits: u16,
    pub packing: ContainerPackingKind,
    pub sub_format_label: &'static str,
    pub layout_preset: Option<ChannelLayoutPreset>,
    pub active_speakers: Vec<SpeakerBit>,
    pub speaker_counts: BTreeMap<&'static str, usize>,
    pub channel_bit_positions: BTreeSet<u32>,
    pub frame_duration_ns_100: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatCompatibilityVerdict {
    ExactMatch,
    CompatibleValidBitsFallback { target_valid_bits: u16 },
    Incompatible { reasons: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatAuditSummary {
    pub total_candidates: usize,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub accepted_sample_rates: BTreeSet<u32>,
    pub packing_counts: BTreeMap<&'static str, usize>,
    pub error_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiExclusiveFormatError {
    InvalidFormatTag {
        actual: u16,
    },
    InvalidCbSize {
        actual: u16,
    },
    InvalidChannels {
        actual: u16,
        max: u16,
    },
    InvalidSampleRate {
        actual: u32,
        min: u32,
        max: u32,
    },
    UnsupportedSubFormat,
    InvalidContainerBitDepth {
        actual: u16,
        sub_format: &'static str,
    },
    InvalidValidBitDepth {
        valid: u16,
        container: u16,
    },
    BlockAlignOverflow,
    BlockAlignMismatch {
        expected: u16,
        actual: u16,
    },
    AvgBytesPerSecOverflow,
    AvgBytesPerSecMismatch {
        expected: u32,
        actual: u32,
    },
    UnknownChannelMaskBits {
        mask: u32,
        unknown_bits: u32,
    },
    ChannelMaskCountMismatch {
        mask_bits: u32,
        channels: u16,
    },
    ByteCalculationOverflow,
    UnalignedBufferLength {
        byte_len: u64,
        block_align: u16,
    },
    NonZeroPaddingBits {
        index: usize,
        value: u32,
        mask: u32,
    },
    InvalidBufferLength {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for WasapiExclusiveFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormatTag { actual } => {
                write!(f, "格式标签必须为 0xFFFE，实际为 0x{actual:04X}")
            }
            Self::InvalidCbSize { actual } => {
                write!(f, "扩展头长度 cbSize 必须不少于 22 字节，实际为 {actual}")
            }
            Self::InvalidChannels { actual, max } => {
                write!(f, "声道数 {actual} 超出允许范围 1..={max}")
            }
            Self::InvalidSampleRate { actual, min, max } => {
                write!(f, "采样率 {actual} Hz 超出允许范围 {min}..={max} Hz")
            }
            Self::UnsupportedSubFormat => write!(f, "独占模式不支持该子格式 GUID"),
            Self::InvalidContainerBitDepth { actual, sub_format } => {
                write!(f, "{sub_format} 不支持容器位深 {actual} 位")
            }
            Self::InvalidValidBitDepth { valid, container } => {
                write!(
                    f,
                    "有效位深 {valid} 位非法，必须位于 1..={container} 范围内"
                )
            }
            Self::BlockAlignOverflow => write!(f, "块对齐字节数计算溢出"),
            Self::BlockAlignMismatch { expected, actual } => {
                write!(f, "块对齐不匹配：期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::AvgBytesPerSecOverflow => write!(f, "每秒平均字节数计算溢出"),
            Self::AvgBytesPerSecMismatch { expected, actual } => {
                write!(
                    f,
                    "每秒平均字节数不匹配：期望 {expected} 字节/秒，实际 {actual} 字节/秒"
                )
            }
            Self::UnknownChannelMaskBits { mask, unknown_bits } => {
                write!(
                    f,
                    "声道掩码 0x{mask:08X} 含有未知扬声器位置位 0x{unknown_bits:08X}"
                )
            }
            Self::ChannelMaskCountMismatch {
                mask_bits,
                channels,
            } => {
                write!(f, "声道掩码置位数 {mask_bits} 与声道数 {channels} 不一致")
            }
            Self::ByteCalculationOverflow => write!(f, "缓冲字节容量计算溢出"),
            Self::UnalignedBufferLength {
                byte_len,
                block_align,
            } => {
                write!(
                    f,
                    "缓冲区长度 {byte_len} 字节未按块对齐 {block_align} 字节整除"
                )
            }
            Self::NonZeroPaddingBits { index, value, mask } => {
                write!(
                    f,
                    "第 {index} 个采样值 0x{value:08X} 的低位填充区非零（掩码 0x{mask:08X}）"
                )
            }
            Self::InvalidBufferLength { expected, actual } => {
                write!(
                    f,
                    "格式字节长度无效：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
        }
    }
}

impl core::error::Error for WasapiExclusiveFormatError {}

pub fn expected_block_align(
    channels: u16,
    bits_per_sample: u16,
) -> Result<u16, WasapiExclusiveFormatError> {
    if bits_per_sample == 0 || !bits_per_sample.is_multiple_of(8) {
        return Err(WasapiExclusiveFormatError::InvalidContainerBitDepth {
            actual: bits_per_sample,
            sub_format: "通用 PCM/浮点",
        });
    }
    let bytes_per_sample = u32::from(bits_per_sample / 8);
    let align = u32::from(channels)
        .checked_mul(bytes_per_sample)
        .ok_or(WasapiExclusiveFormatError::BlockAlignOverflow)?;
    u16::try_from(align).map_err(|_| WasapiExclusiveFormatError::BlockAlignOverflow)
}

pub fn expected_avg_bytes_per_sec(
    samples_per_sec: u32,
    block_align: u16,
) -> Result<u32, WasapiExclusiveFormatError> {
    samples_per_sec
        .checked_mul(u32::from(block_align))
        .ok_or(WasapiExclusiveFormatError::AvgBytesPerSecOverflow)
}

pub fn frames_to_bytes(frames: u64, block_align: u16) -> Result<u64, WasapiExclusiveFormatError> {
    if block_align == 0 {
        return Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            expected: 1,
            actual: 0,
        });
    }
    frames
        .checked_mul(u64::from(block_align))
        .ok_or(WasapiExclusiveFormatError::ByteCalculationOverflow)
}

pub fn bytes_to_frames_exact(
    byte_len: u64,
    block_align: u16,
) -> Result<u64, WasapiExclusiveFormatError> {
    if block_align == 0 {
        return Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            expected: 1,
            actual: 0,
        });
    }
    let align = u64::from(block_align);
    if !byte_len.is_multiple_of(align) {
        return Err(WasapiExclusiveFormatError::UnalignedBufferLength {
            byte_len,
            block_align,
        });
    }
    Ok(byte_len / align)
}

pub fn validate_int_padding_samples(
    samples: &[u32],
    valid_bits: u16,
    container_bits: u16,
) -> Result<(), WasapiExclusiveFormatError> {
    if !matches!(container_bits, 8 | 16 | 24 | 32) {
        return Err(WasapiExclusiveFormatError::InvalidContainerBitDepth {
            actual: container_bits,
            sub_format: "整数 PCM",
        });
    }
    if valid_bits == 0 || valid_bits > container_bits {
        return Err(WasapiExclusiveFormatError::InvalidValidBitDepth {
            valid: valid_bits,
            container: container_bits,
        });
    }
    let padding_bits = container_bits - valid_bits;
    if padding_bits == 0 {
        return Ok(());
    }
    let mask = (1u32 << u32::from(padding_bits)) - 1;
    for (index, &value) in samples.iter().enumerate() {
        if (value & mask) != 0 {
            return Err(WasapiExclusiveFormatError::NonZeroPaddingBits { index, value, mask });
        }
    }
    Ok(())
}

pub fn validate_exclusive_format(
    spec: &WaveFormatExtensibleSpec,
    policy: &ExclusiveModePolicy,
) -> Result<ValidatedExclusiveFormatReport, WasapiExclusiveFormatError> {
    if spec.format_tag != WAVE_FORMAT_EXTENSIBLE_TAG {
        return Err(WasapiExclusiveFormatError::InvalidFormatTag {
            actual: spec.format_tag,
        });
    }
    if spec.cb_size < MIN_EXTENSIBLE_CB_SIZE {
        return Err(WasapiExclusiveFormatError::InvalidCbSize {
            actual: spec.cb_size,
        });
    }
    if spec.channels == 0 || spec.channels > policy.max_channels {
        return Err(WasapiExclusiveFormatError::InvalidChannels {
            actual: spec.channels,
            max: policy.max_channels,
        });
    }
    if spec.samples_per_sec < policy.min_sample_rate
        || spec.samples_per_sec > policy.max_sample_rate
    {
        return Err(WasapiExclusiveFormatError::InvalidSampleRate {
            actual: spec.samples_per_sec,
            min: policy.min_sample_rate,
            max: policy.max_sample_rate,
        });
    }
    if !spec.sub_format.is_supported_exclusive() {
        return Err(WasapiExclusiveFormatError::UnsupportedSubFormat);
    }

    match spec.sub_format {
        WaveFormatSubType::Pcm => {
            if !matches!(spec.bits_per_sample, 8 | 16 | 24 | 32) {
                return Err(WasapiExclusiveFormatError::InvalidContainerBitDepth {
                    actual: spec.bits_per_sample,
                    sub_format: spec.sub_format.label_zh(),
                });
            }
            if spec.valid_bits_per_sample == 0 || spec.valid_bits_per_sample > spec.bits_per_sample
            {
                return Err(WasapiExclusiveFormatError::InvalidValidBitDepth {
                    valid: spec.valid_bits_per_sample,
                    container: spec.bits_per_sample,
                });
            }
        }
        WaveFormatSubType::IeeeFloat => {
            if !matches!(spec.bits_per_sample, 32 | 64) {
                return Err(WasapiExclusiveFormatError::InvalidContainerBitDepth {
                    actual: spec.bits_per_sample,
                    sub_format: spec.sub_format.label_zh(),
                });
            }
            if spec.valid_bits_per_sample != spec.bits_per_sample {
                return Err(WasapiExclusiveFormatError::InvalidValidBitDepth {
                    valid: spec.valid_bits_per_sample,
                    container: spec.bits_per_sample,
                });
            }
        }
        WaveFormatSubType::Custom(_) => {
            return Err(WasapiExclusiveFormatError::UnsupportedSubFormat);
        }
    }

    let expected_align = expected_block_align(spec.channels, spec.bits_per_sample)?;
    if spec.block_align != expected_align {
        return Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            expected: expected_align,
            actual: spec.block_align,
        });
    }
    let expected_rate = expected_avg_bytes_per_sec(spec.samples_per_sec, spec.block_align)?;
    if spec.avg_bytes_per_sec != expected_rate {
        return Err(WasapiExclusiveFormatError::AvgBytesPerSecMismatch {
            expected: expected_rate,
            actual: spec.avg_bytes_per_sec,
        });
    }

    let unknown_bits = spec.channel_mask & !KNOWN_SPEAKER_MASK;
    if unknown_bits != 0 && !policy.allow_unknown_mask_bits {
        return Err(WasapiExclusiveFormatError::UnknownChannelMaskBits {
            mask: spec.channel_mask,
            unknown_bits,
        });
    }
    let mask_bits = spec.channel_mask.count_ones();
    let channels_u32 = u32::from(spec.channels);
    if !policy.allow_partial_channel_mask && mask_bits != channels_u32 {
        return Err(WasapiExclusiveFormatError::ChannelMaskCountMismatch {
            mask_bits,
            channels: spec.channels,
        });
    }
    if policy.allow_partial_channel_mask && spec.channel_mask != 0 && mask_bits != channels_u32 {
        return Err(WasapiExclusiveFormatError::ChannelMaskCountMismatch {
            mask_bits,
            channels: spec.channels,
        });
    }

    let padding_bits = spec.bits_per_sample - spec.valid_bits_per_sample;
    let packing = if padding_bits == 0 {
        ContainerPackingKind::TightlyPacked
    } else {
        ContainerPackingKind::PaddedContainer
    };

    let active_speakers = decode_channel_mask(spec.channel_mask);
    let mut speaker_counts = BTreeMap::new();
    let mut channel_bit_positions = BTreeSet::new();
    for &speaker in &active_speakers {
        let entry = speaker_counts.entry(speaker.label_zh()).or_insert(0);
        *entry += 1;
        channel_bit_positions.insert(speaker.mask_bit().trailing_zeros());
    }

    let frame_duration_ns_100 = 10_000_000u64 / u64::from(spec.samples_per_sec);

    Ok(ValidatedExclusiveFormatReport {
        channels: spec.channels,
        samples_per_sec: spec.samples_per_sec,
        block_align: spec.block_align,
        avg_bytes_per_sec: spec.avg_bytes_per_sec,
        container_bits: spec.bits_per_sample,
        valid_bits: spec.valid_bits_per_sample,
        padding_bits,
        packing,
        sub_format_label: spec.sub_format.label_zh(),
        layout_preset: ChannelLayoutPreset::from_mask(spec.channel_mask),
        active_speakers,
        speaker_counts,
        channel_bit_positions,
        frame_duration_ns_100,
    })
}

pub fn check_exclusive_mix_compatibility(
    requested: &WaveFormatExtensibleSpec,
    device_mix: &WaveFormatExtensibleSpec,
    policy: &ExclusiveModePolicy,
) -> Result<FormatCompatibilityVerdict, WasapiExclusiveFormatError> {
    let req_report = validate_exclusive_format(requested, policy)?;
    let mix_report = validate_exclusive_format(device_mix, policy)?;

    let mut reasons = Vec::new();
    if requested.sub_format != device_mix.sub_format {
        reasons.push(format!(
            "子格式不一致：请求为{}，设备为{}",
            req_report.sub_format_label, mix_report.sub_format_label
        ));
    }
    if requested.samples_per_sec != device_mix.samples_per_sec {
        reasons.push(format!(
            "采样率不一致：请求 {} Hz，设备 {} Hz",
            requested.samples_per_sec, device_mix.samples_per_sec
        ));
    }
    if requested.channels != device_mix.channels {
        reasons.push(format!(
            "声道数不一致：请求 {} 声道，设备 {} 声道",
            requested.channels, device_mix.channels
        ));
    }
    if requested.channel_mask != device_mix.channel_mask {
        reasons.push(format!(
            "声道掩码不一致：请求 0x{:08X}，设备 0x{:08X}",
            requested.channel_mask, device_mix.channel_mask
        ));
    }
    if requested.bits_per_sample != device_mix.bits_per_sample {
        reasons.push(format!(
            "容器位深不一致：请求 {} 位，设备 {} 位",
            requested.bits_per_sample, device_mix.bits_per_sample
        ));
    }

    if !reasons.is_empty() {
        return Ok(FormatCompatibilityVerdict::Incompatible { reasons });
    }
    if requested.valid_bits_per_sample == device_mix.valid_bits_per_sample {
        return Ok(FormatCompatibilityVerdict::ExactMatch);
    }
    if requested.valid_bits_per_sample < device_mix.valid_bits_per_sample {
        return Ok(FormatCompatibilityVerdict::CompatibleValidBitsFallback {
            target_valid_bits: device_mix.valid_bits_per_sample,
        });
    }
    Ok(FormatCompatibilityVerdict::CompatibleValidBitsFallback {
        target_valid_bits: requested.valid_bits_per_sample,
    })
}

pub fn audit_format_candidates(
    candidates: &[WaveFormatExtensibleSpec],
    policy: &ExclusiveModePolicy,
) -> FormatAuditSummary {
    let mut accepted_count = 0usize;
    let mut rejected_count = 0usize;
    let mut accepted_sample_rates = BTreeSet::new();
    let mut packing_counts = BTreeMap::new();
    let mut error_counts = BTreeMap::new();

    for spec in candidates {
        match validate_exclusive_format(spec, policy) {
            Ok(report) => {
                accepted_count += 1;
                accepted_sample_rates.insert(report.samples_per_sec);
                let count = packing_counts.entry(report.packing.label_zh()).or_insert(0);
                *count += 1;
            }
            Err(err) => {
                rejected_count += 1;
                let count = error_counts.entry(err.to_string()).or_insert(0);
                *count += 1;
            }
        }
    }

    FormatAuditSummary {
        total_candidates: candidates.len(),
        accepted_count,
        rejected_count,
        accepted_sample_rates,
        packing_counts,
        error_counts,
    }
}

pub fn encode_wave_format_extensible_le(
    spec: &WaveFormatExtensibleSpec,
) -> Result<[u8; WAVE_FORMAT_EXTENSIBLE_BYTES], WasapiExclusiveFormatError> {
    if spec.cb_size < MIN_EXTENSIBLE_CB_SIZE {
        return Err(WasapiExclusiveFormatError::InvalidCbSize {
            actual: spec.cb_size,
        });
    }
    let mut buf = [0u8; WAVE_FORMAT_EXTENSIBLE_BYTES];
    buf[0..2].copy_from_slice(&spec.format_tag.to_le_bytes());
    buf[2..4].copy_from_slice(&spec.channels.to_le_bytes());
    buf[4..8].copy_from_slice(&spec.samples_per_sec.to_le_bytes());
    buf[8..12].copy_from_slice(&spec.avg_bytes_per_sec.to_le_bytes());
    buf[12..14].copy_from_slice(&spec.block_align.to_le_bytes());
    buf[14..16].copy_from_slice(&spec.bits_per_sample.to_le_bytes());
    buf[16..18].copy_from_slice(&spec.cb_size.to_le_bytes());
    buf[18..20].copy_from_slice(&spec.valid_bits_per_sample.to_le_bytes());
    buf[20..24].copy_from_slice(&spec.channel_mask.to_le_bytes());
    buf[24..40].copy_from_slice(&spec.sub_format.to_guid_bytes());
    Ok(buf)
}

pub fn parse_wave_format_extensible_le(
    bytes: &[u8],
) -> Result<WaveFormatExtensibleSpec, WasapiExclusiveFormatError> {
    if bytes.len() < WAVE_FORMAT_EXTENSIBLE_BYTES {
        return Err(WasapiExclusiveFormatError::InvalidBufferLength {
            expected: WAVE_FORMAT_EXTENSIBLE_BYTES,
            actual: bytes.len(),
        });
    }
    let format_tag = u16::from_le_bytes([bytes[0], bytes[1]]);
    let channels = u16::from_le_bytes([bytes[2], bytes[3]]);
    let samples_per_sec = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let avg_bytes_per_sec = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let block_align = u16::from_le_bytes([bytes[12], bytes[13]]);
    let bits_per_sample = u16::from_le_bytes([bytes[14], bytes[15]]);
    let cb_size = u16::from_le_bytes([bytes[16], bytes[17]]);
    let valid_bits_per_sample = u16::from_le_bytes([bytes[18], bytes[19]]);
    let channel_mask = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    let mut guid = [0u8; 16];
    guid.copy_from_slice(&bytes[24..40]);

    Ok(WaveFormatExtensibleSpec {
        format_tag,
        channels,
        samples_per_sec,
        avg_bytes_per_sec,
        block_align,
        bits_per_sample,
        cb_size,
        valid_bits_per_sample,
        channel_mask,
        sub_format: WaveFormatSubType::from_guid_bytes(guid),
    })
}

#[cfg(test)]
mod tests;
