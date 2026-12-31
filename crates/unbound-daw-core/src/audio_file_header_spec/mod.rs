use std::fmt;

pub const FOURCC_RIFF: [u8; 4] = *b"RIFF";
pub const FOURCC_RF64: [u8; 4] = *b"RF64";
pub const FOURCC_WAVE: [u8; 4] = *b"WAVE";
pub const FOURCC_DS64: [u8; 4] = *b"ds64";
pub const FOURCC_FMT: [u8; 4] = *b"fmt ";
pub const FOURCC_DATA: [u8; 4] = *b"data";
pub const FOURCC_BEXT: [u8; 4] = *b"bext";
pub const FOURCC_FACT: [u8; 4] = *b"fact";
pub const FOURCC_JUNK: [u8; 4] = *b"JUNK";

pub const WAVE_HEADER_PREFIX_BYTES: usize = 12;
pub const CHUNK_HEADER_BYTES: usize = 8;
pub const FMT_PCM_MIN_BYTES: usize = 16;
pub const FMT_EXTENSIBLE_MIN_BYTES: usize = 40;
pub const FMT_EXTENSIBLE_EXTRA_BYTES: u16 = 22;
pub const DS64_MIN_BYTES: usize = 28;
pub const DS64_TABLE_ENTRY_BYTES: usize = 12;
pub const BEXT_MIN_BYTES: usize = 602;
pub const BEXT_V2_MIN_LOUDNESS_OFFSET: usize = 412;

pub const RIFF_SIZE_PLACEHOLDER: u32 = u32::MAX;
pub const RF64_DEFAULT_SAFETY_MARGIN_BYTES: u64 = 16 * 1024 * 1024;
pub const RIFF_CONTAINER_HEADER_OVERHEAD_BYTES: u64 = 4;
pub const RIFF_STANDARD_PCM_HEADER_BYTES: u64 = 44;

pub const SPEAKER_FRONT_LEFT: u32 = 0x0000_0001;
pub const SPEAKER_FRONT_RIGHT: u32 = 0x0000_0002;
pub const SPEAKER_FRONT_CENTER: u32 = 0x0000_0004;
pub const SPEAKER_LOW_FREQUENCY: u32 = 0x0000_0008;
pub const SPEAKER_BACK_LEFT: u32 = 0x0000_0010;
pub const SPEAKER_BACK_RIGHT: u32 = 0x0000_0020;
pub const SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x0000_0040;
pub const SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x0000_0080;
pub const SPEAKER_BACK_CENTER: u32 = 0x0000_0100;
pub const SPEAKER_SIDE_LEFT: u32 = 0x0000_0200;
pub const SPEAKER_SIDE_RIGHT: u32 = 0x0000_0400;
pub const SPEAKER_TOP_CENTER: u32 = 0x0000_0800;
pub const SPEAKER_TOP_FRONT_LEFT: u32 = 0x0000_1000;
pub const SPEAKER_TOP_FRONT_CENTER: u32 = 0x0000_2000;
pub const SPEAKER_TOP_FRONT_RIGHT: u32 = 0x0000_4000;
pub const SPEAKER_TOP_BACK_LEFT: u32 = 0x0000_8000;
pub const SPEAKER_TOP_BACK_CENTER: u32 = 0x0001_0000;
pub const SPEAKER_TOP_BACK_RIGHT: u32 = 0x0002_0000;
pub const ALL_STANDARD_SPEAKER_BITS: u32 = 0x0003_FFFF;

pub const CHANNEL_MASK_MONO: u32 = SPEAKER_FRONT_CENTER;
pub const CHANNEL_MASK_STEREO: u32 = SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT;
pub const CHANNEL_MASK_5_1: u32 = SPEAKER_FRONT_LEFT
    | SPEAKER_FRONT_RIGHT
    | SPEAKER_FRONT_CENTER
    | SPEAKER_LOW_FREQUENCY
    | SPEAKER_BACK_LEFT
    | SPEAKER_BACK_RIGHT;
pub const CHANNEL_MASK_7_1: u32 = CHANNEL_MASK_5_1 | SPEAKER_SIDE_LEFT | SPEAKER_SIDE_RIGHT;

pub const KSDATAFORMAT_SUBTYPE_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

pub const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    RiffWave,
    Rf64Wave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveFormatTag {
    Pcm,
    IeeeFloat,
    ALaw,
    MuLaw,
    Extensible,
    Unknown(u16),
}

impl WaveFormatTag {
    pub const fn from_raw(raw: u16) -> Self {
        match raw {
            0x0001 => Self::Pcm,
            0x0003 => Self::IeeeFloat,
            0x0006 => Self::ALaw,
            0x0007 => Self::MuLaw,
            0xFFFE => Self::Extensible,
            other => Self::Unknown(other),
        }
    }

    pub const fn to_raw(self) -> u16 {
        match self {
            Self::Pcm => 0x0001,
            Self::IeeeFloat => 0x0003,
            Self::ALaw => 0x0006,
            Self::MuLaw => 0x0007,
            Self::Extensible => 0xFFFE,
            Self::Unknown(raw) => raw,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormatKind {
    IntegerPcm,
    IeeeFloat,
    ALaw,
    MuLaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSpan {
    pub fourcc: [u8; 4],
    pub header_offset: usize,
    pub payload_offset: usize,
    pub payload_size: u64,
    pub padded_end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveFormatChunk {
    pub format_tag: WaveFormatTag,
    pub effective_format: SampleFormatKind,
    pub channels: u16,
    pub sample_rate: u32,
    pub byte_rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub valid_bits_per_sample: u16,
    pub channel_mask: u32,
    pub sub_format: Option<[u8; 16]>,
    pub extension_size: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataSizeEntry {
    pub chunk_id: [u8; 4],
    pub chunk_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table_entries: Vec<DataSizeEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroadcastTimestamp {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub time_reference_samples: u64,
}

impl BroadcastTimestamp {
    pub fn to_seconds(self, sample_rate: u32) -> Result<f64, HeaderSpecError> {
        if sample_rate == 0 {
            return Err(HeaderSpecError::InvalidSampleRate { value: sample_rate });
        }
        Ok(self.time_reference_samples as f64 / f64::from(sample_rate))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfLoudnessMetadata {
    pub loudness_value_c_lufs: i16,
    pub loudness_range_c_lu: i16,
    pub max_true_peak_c_dbtp: i16,
    pub max_momentary_c_lufs: i16,
    pub max_short_term_c_lufs: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfExtension {
    pub version: u16,
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub timestamp: Option<BroadcastTimestamp>,
    pub time_reference_samples: u64,
    pub umid: [u8; 64],
    pub loudness: Option<BwfLoudnessMetadata>,
    pub coding_history: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavHeaderSpec {
    pub container: ContainerKind,
    pub declared_container_size: u64,
    pub format: WaveFormatChunk,
    pub ds64: Option<Ds64Chunk>,
    pub bwf: Option<BwfExtension>,
    pub fact_sample_length: Option<u32>,
    pub data_offset: usize,
    pub data_size: u64,
    pub chunks: Vec<ChunkSpan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainerPlanInput {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub frame_count: u64,
    pub estimated_metadata_bytes: u64,
    pub safety_margin_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rf64SwitchDecision {
    pub container: ContainerKind,
    pub pcm_data_bytes: u64,
    pub total_riff_payload_bytes: u64,
    pub estimated_file_bytes: u64,
    pub riff_limit_bytes: u64,
    pub effective_switch_limit_bytes: u64,
    pub remaining_headroom_bytes: u64,
    pub exceeds_hard_riff_limit: bool,
    pub requires_rf64_by_margin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidRiffMagic {
        found: [u8; 4],
    },
    InvalidWaveFormType {
        found: [u8; 4],
    },
    InvalidChunkAlignment {
        offset: usize,
    },
    ChunkTruncated {
        fourcc: [u8; 4],
        offset: usize,
        declared: u64,
        available: usize,
    },
    ContainerSizeOverflow,
    ContainerSizeExceedsBuffer {
        declared: u64,
        available: usize,
    },
    DuplicateChunk {
        fourcc: [u8; 4],
    },
    MissingRequiredChunk {
        fourcc: [u8; 4],
    },
    Rf64Ds64NotFirst {
        found: [u8; 4],
    },
    UnexpectedDs64InRiff,
    FormatChunkAfterData,
    InvalidFormatChunkSize {
        size: u64,
    },
    UnsupportedFormatTag {
        tag: u16,
    },
    UnsupportedSubFormatGuid {
        guid: [u8; 16],
    },
    InvalidExtensibleSize {
        cb_size: u16,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidBitDepth {
        format: SampleFormatKind,
        bits_per_sample: u16,
    },
    InvalidValidBitsPerSample {
        valid_bits: u16,
        bits_per_sample: u16,
    },
    InvalidBlockAlign {
        declared: u16,
        expected: u16,
    },
    InvalidByteRate {
        declared: u32,
        expected: u32,
    },
    ChannelMaskReservedBits {
        mask: u32,
    },
    ChannelMaskCountMismatch {
        mask: u32,
        mask_bits: u32,
        channels: u16,
    },
    InvalidDs64Size {
        size: u64,
    },
    InvalidDs64TableLength {
        table_length: u32,
        available: usize,
    },
    InvalidDataSizeMismatch {
        chunk_size: u32,
        ds64_data_size: u64,
    },
    InvalidBextSize {
        size: u64,
    },
    InvalidBroadcastDate {
        raw: String,
    },
    InvalidBroadcastTime {
        raw: String,
    },
    InvalidBwfLoudnessField {
        field: &'static str,
        value: i16,
    },
    InvalidFactSize {
        size: u64,
    },
    SafetyMarginExceedsLimit {
        margin: u64,
        limit: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

fn format_fourcc(fourcc: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in fourcc {
        if byte.is_ascii_graphic() || byte == b' ' {
            out.push(char::from(byte));
        } else {
            out.push('?');
        }
    }
    out
}

impl fmt::Display for HeaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "音频文件头缓冲区长度不足：至少需要 {expected} 字节，实际仅 {actual} 字节"
                )
            }
            Self::InvalidRiffMagic { found } => {
                write!(
                    f,
                    "无效的容器标识：期望 RIFF 或 RF64，实际为 {}",
                    format_fourcc(*found)
                )
            }
            Self::InvalidWaveFormType { found } => {
                write!(
                    f,
                    "无效的波形类型标识：期望 WAVE，实际为 {}",
                    format_fourcc(*found)
                )
            }
            Self::InvalidChunkAlignment { offset } => {
                write!(f, "分块偏移未按双字节对齐：偏移量 {offset}")
            }
            Self::ChunkTruncated {
                fourcc,
                offset,
                declared,
                available,
            } => {
                write!(
                    f,
                    "分块 {} 数据截断：偏移 {offset} 处声明 {declared} 字节，但仅剩余 {available} 字节",
                    format_fourcc(*fourcc)
                )
            }
            Self::ContainerSizeOverflow => {
                write!(f, "容器声明尺寸计算溢出")
            }
            Self::ContainerSizeExceedsBuffer {
                declared,
                available,
            } => {
                write!(
                    f,
                    "容器声明总尺寸 {declared} 字节超出缓冲区可用长度 {available} 字节"
                )
            }
            Self::DuplicateChunk { fourcc } => {
                write!(f, "检测到重复的关键分块：{}", format_fourcc(*fourcc))
            }
            Self::MissingRequiredChunk { fourcc } => {
                write!(f, "缺失必需的音频分块：{}", format_fourcc(*fourcc))
            }
            Self::Rf64Ds64NotFirst { found } => {
                write!(
                    f,
                    "RF64 文件的首个分块必须为 ds64，实际发现 {}",
                    format_fourcc(*found)
                )
            }
            Self::UnexpectedDs64InRiff => {
                write!(f, "标准 RIFF 文件不应包含 ds64 分块")
            }
            Self::FormatChunkAfterData => {
                write!(f, "fmt 分块必须出现在 data 分块之前")
            }
            Self::InvalidFormatChunkSize { size } => {
                write!(f, "fmt 分块长度非法：实际 {size} 字节")
            }
            Self::UnsupportedFormatTag { tag } => {
                write!(f, "不支持的音频格式编码标签：0x{tag:04X}")
            }
            Self::UnsupportedSubFormatGuid { guid } => {
                write!(
                    f,
                    "不支持的可扩展子格式标识：{:02X}{:02X}{:02X}{:02X}",
                    guid[0], guid[1], guid[2], guid[3]
                )
            }
            Self::InvalidExtensibleSize { cb_size } => {
                write!(
                    f,
                    "可扩展格式扩展长度非法：期望至少 22 字节，实际 {cb_size} 字节"
                )
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "声道数非法：不能为 {value}")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率非法：不能为 {value} Hz")
            }
            Self::InvalidBitDepth {
                format,
                bits_per_sample,
            } => {
                let name = match format {
                    SampleFormatKind::IntegerPcm => "整数 PCM",
                    SampleFormatKind::IeeeFloat => "IEEE 浮点",
                    SampleFormatKind::ALaw => "A 律压缩",
                    SampleFormatKind::MuLaw => "μ 律压缩",
                };
                write!(f, "{name} 格式不支持 {bits_per_sample} 位采样位深")
            }
            Self::InvalidValidBitsPerSample {
                valid_bits,
                bits_per_sample,
            } => {
                write!(
                    f,
                    "有效采样位深非法：{valid_bits} 位不在 1..={bits_per_sample} 范围内"
                )
            }
            Self::InvalidBlockAlign { declared, expected } => {
                write!(
                    f,
                    "块对齐字节数不一致：声明 {declared} 字节，期望 {expected} 字节"
                )
            }
            Self::InvalidByteRate { declared, expected } => {
                write!(
                    f,
                    "字节率不一致：声明 {declared} 字节/秒，期望 {expected} 字节/秒"
                )
            }
            Self::ChannelMaskReservedBits { mask } => {
                write!(f, "声道掩码包含未定义的保留位：0x{mask:08X}")
            }
            Self::ChannelMaskCountMismatch {
                mask,
                mask_bits,
                channels,
            } => {
                write!(
                    f,
                    "声道掩码 0x{mask:08X} 置位数量 ({mask_bits}) 与声道数 ({channels}) 不一致"
                )
            }
            Self::InvalidDs64Size { size } => {
                write!(f, "ds64 分块长度非法：至少需要 28 字节，实际 {size} 字节")
            }
            Self::InvalidDs64TableLength {
                table_length,
                available,
            } => {
                write!(
                    f,
                    "ds64 分块尺寸表长度越界：声明 {table_length} 项，但仅剩余 {available} 字节"
                )
            }
            Self::InvalidDataSizeMismatch {
                chunk_size,
                ds64_data_size,
            } => {
                write!(
                    f,
                    "data 分块长度与 ds64 记录不一致：分块头 {chunk_size} 字节，ds64 记录 {ds64_data_size} 字节"
                )
            }
            Self::InvalidBextSize { size } => {
                write!(
                    f,
                    "bext 广播扩展分块长度非法：至少需要 602 字节，实际 {size} 字节"
                )
            }
            Self::InvalidBroadcastDate { raw } => {
                write!(f, "广播时间戳日期格式非法：{raw}")
            }
            Self::InvalidBroadcastTime { raw } => {
                write!(f, "广播时间戳时间格式非法：{raw}")
            }
            Self::InvalidBwfLoudnessField { field, value } => {
                write!(f, "BWF 响度元数据字段 {field} 超出合法范围：{value}")
            }
            Self::InvalidFactSize { size } => {
                write!(f, "fact 分块长度非法：至少需要 4 字节，实际 {size} 字节")
            }
            Self::SafetyMarginExceedsLimit { margin, limit } => {
                write!(f, "安全余量 {margin} 字节大于等于 RIFF 上限 {limit} 字节")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算过程发生数值溢出：{context}")
            }
        }
    }
}

impl std::error::Error for HeaderSpecError {}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, HeaderSpecError> {
    let end = offset
        .checked_add(2)
        .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(HeaderSpecError::BufferTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_i16_le(bytes: &[u8], offset: usize) -> Result<i16, HeaderSpecError> {
    Ok(read_u16_le(bytes, offset)? as i16)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, HeaderSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(HeaderSpecError::BufferTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, HeaderSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(HeaderSpecError::BufferTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], HeaderSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(HeaderSpecError::BufferTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

fn decode_ascii_trimmed(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim_end().to_owned()
}

pub fn validate_channel_mask(channels: u16, mask: u32) -> Result<(), HeaderSpecError> {
    if channels == 0 {
        return Err(HeaderSpecError::InvalidChannelCount { value: channels });
    }
    if (mask & !ALL_STANDARD_SPEAKER_BITS) != 0 {
        return Err(HeaderSpecError::ChannelMaskReservedBits { mask });
    }
    if mask != 0 {
        let mask_bits = mask.count_ones();
        if mask_bits != u32::from(channels) {
            return Err(HeaderSpecError::ChannelMaskCountMismatch {
                mask,
                mask_bits,
                channels,
            });
        }
    }
    Ok(())
}

pub fn recommended_channel_mask(channels: u16) -> Option<u32> {
    match channels {
        1 => Some(CHANNEL_MASK_MONO),
        2 => Some(CHANNEL_MASK_STEREO),
        6 => Some(CHANNEL_MASK_5_1),
        8 => Some(CHANNEL_MASK_7_1),
        _ => None,
    }
}

pub fn parse_fmt_chunk(payload: &[u8]) -> Result<WaveFormatChunk, HeaderSpecError> {
    if payload.len() < FMT_PCM_MIN_BYTES {
        return Err(HeaderSpecError::InvalidFormatChunkSize {
            size: payload.len() as u64,
        });
    }
    let raw_tag = read_u16_le(payload, 0)?;
    let format_tag = WaveFormatTag::from_raw(raw_tag);
    let channels = read_u16_le(payload, 2)?;
    let sample_rate = read_u32_le(payload, 4)?;
    let byte_rate = read_u32_le(payload, 8)?;
    let block_align = read_u16_le(payload, 12)?;
    let bits_per_sample = read_u16_le(payload, 14)?;

    if channels == 0 {
        return Err(HeaderSpecError::InvalidChannelCount { value: channels });
    }
    if sample_rate == 0 {
        return Err(HeaderSpecError::InvalidSampleRate { value: sample_rate });
    }

    let mut extension_size = 0_u16;
    let mut valid_bits_per_sample = bits_per_sample;
    let mut channel_mask = 0_u32;
    let mut sub_format = None;

    let effective_format = match format_tag {
        WaveFormatTag::Pcm => SampleFormatKind::IntegerPcm,
        WaveFormatTag::IeeeFloat => SampleFormatKind::IeeeFloat,
        WaveFormatTag::ALaw => SampleFormatKind::ALaw,
        WaveFormatTag::MuLaw => SampleFormatKind::MuLaw,
        WaveFormatTag::Extensible => {
            if payload.len() < FMT_EXTENSIBLE_MIN_BYTES {
                return Err(HeaderSpecError::InvalidFormatChunkSize {
                    size: payload.len() as u64,
                });
            }
            extension_size = read_u16_le(payload, 16)?;
            if extension_size < FMT_EXTENSIBLE_EXTRA_BYTES {
                return Err(HeaderSpecError::InvalidExtensibleSize {
                    cb_size: extension_size,
                });
            }
            valid_bits_per_sample = read_u16_le(payload, 18)?;
            channel_mask = read_u32_le(payload, 20)?;
            let mut guid = [0_u8; 16];
            guid.copy_from_slice(&payload[24..40]);
            sub_format = Some(guid);
            if guid == KSDATAFORMAT_SUBTYPE_PCM {
                SampleFormatKind::IntegerPcm
            } else if guid == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
                SampleFormatKind::IeeeFloat
            } else {
                return Err(HeaderSpecError::UnsupportedSubFormatGuid { guid });
            }
        }
        WaveFormatTag::Unknown(tag) => {
            return Err(HeaderSpecError::UnsupportedFormatTag { tag });
        }
    };

    if payload.len() >= 18 && format_tag != WaveFormatTag::Extensible {
        extension_size = read_u16_le(payload, 16)?;
    }

    let bit_depth_valid = match effective_format {
        SampleFormatKind::IntegerPcm => matches!(bits_per_sample, 8 | 16 | 24 | 32),
        SampleFormatKind::IeeeFloat => matches!(bits_per_sample, 32 | 64),
        SampleFormatKind::ALaw | SampleFormatKind::MuLaw => bits_per_sample == 8,
    };
    if !bit_depth_valid {
        return Err(HeaderSpecError::InvalidBitDepth {
            format: effective_format,
            bits_per_sample,
        });
    }

    if valid_bits_per_sample == 0 || valid_bits_per_sample > bits_per_sample {
        return Err(HeaderSpecError::InvalidValidBitsPerSample {
            valid_bits: valid_bits_per_sample,
            bits_per_sample,
        });
    }

    let bytes_per_sample = bits_per_sample / 8;
    let expected_block_align =
        channels
            .checked_mul(bytes_per_sample)
            .ok_or(HeaderSpecError::ArithmeticOverflow {
                context: "块对齐计算",
            })?;
    if block_align != expected_block_align {
        return Err(HeaderSpecError::InvalidBlockAlign {
            declared: block_align,
            expected: expected_block_align,
        });
    }

    let expected_byte_rate = sample_rate.checked_mul(u32::from(block_align)).ok_or(
        HeaderSpecError::ArithmeticOverflow {
            context: "字节率计算",
        },
    )?;
    if byte_rate != expected_byte_rate {
        return Err(HeaderSpecError::InvalidByteRate {
            declared: byte_rate,
            expected: expected_byte_rate,
        });
    }

    if format_tag == WaveFormatTag::Extensible {
        validate_channel_mask(channels, channel_mask)?;
    }

    Ok(WaveFormatChunk {
        format_tag,
        effective_format,
        channels,
        sample_rate,
        byte_rate,
        block_align,
        bits_per_sample,
        valid_bits_per_sample,
        channel_mask,
        sub_format,
        extension_size,
    })
}

pub fn parse_ds64_chunk(payload: &[u8]) -> Result<Ds64Chunk, HeaderSpecError> {
    if payload.len() < DS64_MIN_BYTES {
        return Err(HeaderSpecError::InvalidDs64Size {
            size: payload.len() as u64,
        });
    }
    let riff_size = read_u64_le(payload, 0)?;
    let data_size = read_u64_le(payload, 8)?;
    let sample_count = read_u64_le(payload, 16)?;
    let table_length = read_u32_le(payload, 24)?;

    let remaining = payload.len() - DS64_MIN_BYTES;
    let required_table_bytes = usize::try_from(table_length)
        .ok()
        .and_then(|count| count.checked_mul(DS64_TABLE_ENTRY_BYTES))
        .ok_or(HeaderSpecError::InvalidDs64TableLength {
            table_length,
            available: remaining,
        })?;
    if required_table_bytes > remaining {
        return Err(HeaderSpecError::InvalidDs64TableLength {
            table_length,
            available: remaining,
        });
    }

    let mut table_entries = Vec::with_capacity(table_length as usize);
    let mut offset = DS64_MIN_BYTES;
    for _ in 0..table_length {
        let chunk_id = read_fourcc(payload, offset)?;
        let chunk_size = read_u64_le(payload, offset + 4)?;
        table_entries.push(DataSizeEntry {
            chunk_id,
            chunk_size,
        });
        offset += DS64_TABLE_ENTRY_BYTES;
    }

    Ok(Ds64Chunk {
        riff_size,
        data_size,
        sample_count,
        table_entries,
    })
}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn parse_ascii_digits(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut value = 0_u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(value)
}

fn parse_broadcast_date(raw: &str) -> Result<(u16, u8, u8), HeaderSpecError> {
    let bytes = raw.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(HeaderSpecError::InvalidBroadcastDate {
            raw: raw.to_owned(),
        });
    }
    let year =
        parse_ascii_digits(&bytes[0..4]).ok_or_else(|| HeaderSpecError::InvalidBroadcastDate {
            raw: raw.to_owned(),
        })? as u16;
    let month =
        parse_ascii_digits(&bytes[5..7]).ok_or_else(|| HeaderSpecError::InvalidBroadcastDate {
            raw: raw.to_owned(),
        })? as u8;
    let day =
        parse_ascii_digits(&bytes[8..10]).ok_or_else(|| HeaderSpecError::InvalidBroadcastDate {
            raw: raw.to_owned(),
        })? as u8;

    if !(1900..=9999).contains(&year) || !(1..=12).contains(&month) {
        return Err(HeaderSpecError::InvalidBroadcastDate {
            raw: raw.to_owned(),
        });
    }
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => {
            return Err(HeaderSpecError::InvalidBroadcastDate {
                raw: raw.to_owned(),
            });
        }
    };
    if day == 0 || day > max_day {
        return Err(HeaderSpecError::InvalidBroadcastDate {
            raw: raw.to_owned(),
        });
    }
    Ok((year, month, day))
}

fn parse_broadcast_time(raw: &str) -> Result<(u8, u8, u8), HeaderSpecError> {
    let bytes = raw.as_bytes();
    if bytes.len() != 8 || bytes[2] != b':' || bytes[5] != b':' {
        return Err(HeaderSpecError::InvalidBroadcastTime {
            raw: raw.to_owned(),
        });
    }
    let hour =
        parse_ascii_digits(&bytes[0..2]).ok_or_else(|| HeaderSpecError::InvalidBroadcastTime {
            raw: raw.to_owned(),
        })? as u8;
    let minute =
        parse_ascii_digits(&bytes[3..5]).ok_or_else(|| HeaderSpecError::InvalidBroadcastTime {
            raw: raw.to_owned(),
        })? as u8;
    let second =
        parse_ascii_digits(&bytes[6..8]).ok_or_else(|| HeaderSpecError::InvalidBroadcastTime {
            raw: raw.to_owned(),
        })? as u8;
    if hour > 23 || minute > 59 || second > 59 {
        return Err(HeaderSpecError::InvalidBroadcastTime {
            raw: raw.to_owned(),
        });
    }
    Ok((hour, minute, second))
}

fn validate_loudness_value(
    field: &'static str,
    value: i16,
    min: i16,
    max: i16,
) -> Result<(), HeaderSpecError> {
    if value == 0x7FFF || value == 0 {
        return Ok(());
    }
    if value < min || value > max {
        return Err(HeaderSpecError::InvalidBwfLoudnessField { field, value });
    }
    Ok(())
}

pub fn parse_bext_chunk(payload: &[u8]) -> Result<BwfExtension, HeaderSpecError> {
    if payload.len() < BEXT_MIN_BYTES {
        return Err(HeaderSpecError::InvalidBextSize {
            size: payload.len() as u64,
        });
    }
    let description = decode_ascii_trimmed(&payload[0..256]);
    let originator = decode_ascii_trimmed(&payload[256..288]);
    let originator_reference = decode_ascii_trimmed(&payload[288..320]);
    let origination_date = decode_ascii_trimmed(&payload[320..330]);
    let origination_time = decode_ascii_trimmed(&payload[330..338]);

    let time_ref_low = u64::from(read_u32_le(payload, 338)?);
    let time_ref_high = u64::from(read_u32_le(payload, 342)?);
    let time_reference_samples = (time_ref_high << 32) | time_ref_low;

    let version = read_u16_le(payload, 346)?;
    let mut umid = [0_u8; 64];
    umid.copy_from_slice(&payload[348..412]);

    let timestamp = if origination_date.is_empty() && origination_time.is_empty() {
        None
    } else {
        let (year, month, day) = parse_broadcast_date(&origination_date)?;
        let (hour, minute, second) = parse_broadcast_time(&origination_time)?;
        Some(BroadcastTimestamp {
            year,
            month,
            day,
            hour,
            minute,
            second,
            time_reference_samples,
        })
    };

    let loudness = if version >= 2 {
        let loudness_value_c_lufs = read_i16_le(payload, BEXT_V2_MIN_LOUDNESS_OFFSET)?;
        let loudness_range_c_lu = read_i16_le(payload, BEXT_V2_MIN_LOUDNESS_OFFSET + 2)?;
        let max_true_peak_c_dbtp = read_i16_le(payload, BEXT_V2_MIN_LOUDNESS_OFFSET + 4)?;
        let max_momentary_c_lufs = read_i16_le(payload, BEXT_V2_MIN_LOUDNESS_OFFSET + 6)?;
        let max_short_term_c_lufs = read_i16_le(payload, BEXT_V2_MIN_LOUDNESS_OFFSET + 8)?;

        validate_loudness_value("响度值", loudness_value_c_lufs, -9999, 0)?;
        validate_loudness_value("响度范围", loudness_range_c_lu, 0, 9999)?;
        validate_loudness_value("最大真峰值", max_true_peak_c_dbtp, -9999, 2000)?;
        validate_loudness_value("最大瞬时响度", max_momentary_c_lufs, -9999, 0)?;
        validate_loudness_value("最大短期响度", max_short_term_c_lufs, -9999, 0)?;

        Some(BwfLoudnessMetadata {
            loudness_value_c_lufs,
            loudness_range_c_lu,
            max_true_peak_c_dbtp,
            max_momentary_c_lufs,
            max_short_term_c_lufs,
        })
    } else {
        None
    };

    let coding_history = decode_ascii_trimmed(&payload[BEXT_MIN_BYTES..]);

    Ok(BwfExtension {
        version,
        description,
        originator,
        originator_reference,
        origination_date,
        origination_time,
        timestamp,
        time_reference_samples,
        umid,
        loudness,
        coding_history,
    })
}

pub fn parse_header_bytes(bytes: &[u8]) -> Result<WavHeaderSpec, HeaderSpecError> {
    parse_header_internal(bytes, false)
}

pub fn parse_header_prefix(bytes: &[u8]) -> Result<WavHeaderSpec, HeaderSpecError> {
    parse_header_internal(bytes, true)
}

fn parse_header_internal(
    bytes: &[u8],
    allow_truncated_data: bool,
) -> Result<WavHeaderSpec, HeaderSpecError> {
    if bytes.len() < WAVE_HEADER_PREFIX_BYTES {
        return Err(HeaderSpecError::BufferTooShort {
            expected: WAVE_HEADER_PREFIX_BYTES,
            actual: bytes.len(),
        });
    }

    let magic = read_fourcc(bytes, 0)?;
    let container = match magic {
        FOURCC_RIFF => ContainerKind::RiffWave,
        FOURCC_RF64 => ContainerKind::Rf64Wave,
        other => return Err(HeaderSpecError::InvalidRiffMagic { found: other }),
    };

    let header_riff_size = read_u32_le(bytes, 4)?;
    let form_type = read_fourcc(bytes, 8)?;
    if form_type != FOURCC_WAVE {
        return Err(HeaderSpecError::InvalidWaveFormType { found: form_type });
    }

    if !allow_truncated_data && container == ContainerKind::RiffWave {
        let declared_total = u64::from(header_riff_size)
            .checked_add(CHUNK_HEADER_BYTES as u64)
            .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
        if declared_total > bytes.len() as u64 {
            return Err(HeaderSpecError::ContainerSizeExceedsBuffer {
                declared: declared_total,
                available: bytes.len(),
            });
        }
    }

    let mut offset = WAVE_HEADER_PREFIX_BYTES;
    let mut chunks = Vec::new();
    let mut ds64: Option<Ds64Chunk> = None;
    let mut format: Option<WaveFormatChunk> = None;
    let mut bwf: Option<BwfExtension> = None;
    let mut fact_sample_length: Option<u32> = None;
    let mut data_span: Option<(usize, u64, u32)> = None;
    let mut chunk_index = 0_usize;

    let scan_limit = if !allow_truncated_data && container == ContainerKind::RiffWave {
        let total = usize::try_from(u64::from(header_riff_size) + CHUNK_HEADER_BYTES as u64)
            .map_err(|_| HeaderSpecError::ContainerSizeOverflow)?;
        total.min(bytes.len())
    } else {
        bytes.len()
    };

    while offset < scan_limit {
        if !offset.is_multiple_of(2) {
            return Err(HeaderSpecError::InvalidChunkAlignment { offset });
        }
        if scan_limit - offset < CHUNK_HEADER_BYTES {
            return Err(HeaderSpecError::BufferTooShort {
                expected: offset + CHUNK_HEADER_BYTES,
                actual: scan_limit,
            });
        }

        let fourcc = read_fourcc(bytes, offset)?;
        let raw_chunk_size = read_u32_le(bytes, offset + 4)?;
        let payload_offset = offset + CHUNK_HEADER_BYTES;

        if chunk_index == 0 && container == ContainerKind::Rf64Wave && fourcc != FOURCC_DS64 {
            return Err(HeaderSpecError::Rf64Ds64NotFirst { found: fourcc });
        }

        let resolved_size = if fourcc == FOURCC_DATA && raw_chunk_size == RIFF_SIZE_PLACEHOLDER {
            match &ds64 {
                Some(ds) => ds.data_size,
                None => u64::from(raw_chunk_size),
            }
        } else if let Some(ds) = &ds64 {
            ds.table_entries
                .iter()
                .find(|entry| entry.chunk_id == fourcc && raw_chunk_size == RIFF_SIZE_PLACEHOLDER)
                .map_or(u64::from(raw_chunk_size), |entry| entry.chunk_size)
        } else {
            u64::from(raw_chunk_size)
        };

        let available = scan_limit - payload_offset;
        if fourcc == FOURCC_DATA && allow_truncated_data {
            let padded_size = resolved_size
                .checked_add(resolved_size & 1)
                .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
            let next_offset = usize::try_from(padded_size)
                .ok()
                .and_then(|pad| payload_offset.checked_add(pad))
                .unwrap_or(scan_limit);
            let padded_end = next_offset.min(scan_limit);
            chunks.push(ChunkSpan {
                fourcc,
                header_offset: offset,
                payload_offset,
                payload_size: resolved_size,
                padded_end,
            });
            if data_span.is_some() {
                return Err(HeaderSpecError::DuplicateChunk { fourcc });
            }
            data_span = Some((payload_offset, resolved_size, raw_chunk_size));
            offset = next_offset;
            chunk_index += 1;
            continue;
        }

        let payload_size_usize =
            usize::try_from(resolved_size).map_err(|_| HeaderSpecError::ChunkTruncated {
                fourcc,
                offset,
                declared: resolved_size,
                available,
            })?;
        if payload_size_usize > available {
            return Err(HeaderSpecError::ChunkTruncated {
                fourcc,
                offset,
                declared: resolved_size,
                available,
            });
        }

        let payload = &bytes[payload_offset..payload_offset + payload_size_usize];
        let pad = payload_size_usize & 1;
        let padded_end = payload_offset
            .checked_add(payload_size_usize)
            .and_then(|end| end.checked_add(pad))
            .ok_or(HeaderSpecError::ContainerSizeOverflow)?;
        if padded_end > scan_limit {
            return Err(HeaderSpecError::ChunkTruncated {
                fourcc,
                offset,
                declared: resolved_size.saturating_add(pad as u64),
                available,
            });
        }

        match fourcc {
            FOURCC_DS64 => {
                if container == ContainerKind::RiffWave {
                    return Err(HeaderSpecError::UnexpectedDs64InRiff);
                }
                if ds64.is_some() {
                    return Err(HeaderSpecError::DuplicateChunk { fourcc });
                }
                ds64 = Some(parse_ds64_chunk(payload)?);
            }
            FOURCC_FMT => {
                if format.is_some() {
                    return Err(HeaderSpecError::DuplicateChunk { fourcc });
                }
                if data_span.is_some() {
                    return Err(HeaderSpecError::FormatChunkAfterData);
                }
                format = Some(parse_fmt_chunk(payload)?);
            }
            FOURCC_BEXT => {
                if bwf.is_some() {
                    return Err(HeaderSpecError::DuplicateChunk { fourcc });
                }
                bwf = Some(parse_bext_chunk(payload)?);
            }
            FOURCC_FACT => {
                if payload.len() < 4 {
                    return Err(HeaderSpecError::InvalidFactSize {
                        size: payload.len() as u64,
                    });
                }
                fact_sample_length = Some(read_u32_le(payload, 0)?);
            }
            FOURCC_DATA => {
                if data_span.is_some() {
                    return Err(HeaderSpecError::DuplicateChunk { fourcc });
                }
                data_span = Some((payload_offset, resolved_size, raw_chunk_size));
            }
            _ => {}
        }

        chunks.push(ChunkSpan {
            fourcc,
            header_offset: offset,
            payload_offset,
            payload_size: resolved_size,
            padded_end,
        });

        offset = padded_end;
        chunk_index += 1;
    }

    let format = format.ok_or(HeaderSpecError::MissingRequiredChunk { fourcc: FOURCC_FMT })?;
    let (data_offset, data_size, raw_data_size) =
        data_span.ok_or(HeaderSpecError::MissingRequiredChunk {
            fourcc: FOURCC_DATA,
        })?;

    if container == ContainerKind::Rf64Wave {
        let ds = ds64.as_ref().ok_or(HeaderSpecError::MissingRequiredChunk {
            fourcc: FOURCC_DS64,
        })?;
        if raw_data_size != RIFF_SIZE_PLACEHOLDER && u64::from(raw_data_size) != ds.data_size {
            return Err(HeaderSpecError::InvalidDataSizeMismatch {
                chunk_size: raw_data_size,
                ds64_data_size: ds.data_size,
            });
        }
    }

    let declared_container_size = match (&ds64, header_riff_size) {
        (Some(ds), RIFF_SIZE_PLACEHOLDER) => ds.riff_size,
        (Some(ds), _) if container == ContainerKind::Rf64Wave => ds.riff_size,
        _ => u64::from(header_riff_size),
    };

    Ok(WavHeaderSpec {
        container,
        declared_container_size,
        format,
        ds64,
        bwf,
        fact_sample_length,
        data_offset,
        data_size,
        chunks,
    })
}

pub fn plan_container_format(
    input: ContainerPlanInput,
) -> Result<Rf64SwitchDecision, HeaderSpecError> {
    if input.channels == 0 {
        return Err(HeaderSpecError::InvalidChannelCount {
            value: input.channels,
        });
    }
    if input.sample_rate == 0 {
        return Err(HeaderSpecError::InvalidSampleRate {
            value: input.sample_rate,
        });
    }
    if !matches!(input.bits_per_sample, 8 | 16 | 24 | 32 | 64) {
        let format = if input.bits_per_sample == 64 {
            SampleFormatKind::IeeeFloat
        } else {
            SampleFormatKind::IntegerPcm
        };
        return Err(HeaderSpecError::InvalidBitDepth {
            format,
            bits_per_sample: input.bits_per_sample,
        });
    }

    let riff_limit_bytes = u64::from(RIFF_SIZE_PLACEHOLDER);
    if input.safety_margin_bytes >= riff_limit_bytes {
        return Err(HeaderSpecError::SafetyMarginExceedsLimit {
            margin: input.safety_margin_bytes,
            limit: riff_limit_bytes,
        });
    }

    let bytes_per_sample = u64::from(input.bits_per_sample / 8);
    let bytes_per_frame = u64::from(input.channels)
        .checked_mul(bytes_per_sample)
        .ok_or(HeaderSpecError::ArithmeticOverflow {
            context: "单帧字节数",
        })?;
    let pcm_data_bytes = input.frame_count.checked_mul(bytes_per_frame).ok_or(
        HeaderSpecError::ArithmeticOverflow {
            context: "音频负载总字节数",
        },
    )?;
    let padded_data_bytes = pcm_data_bytes.checked_add(pcm_data_bytes & 1).ok_or(
        HeaderSpecError::ArithmeticOverflow {
            context: "音频负载对齐字节数",
        },
    )?;
    let base_overhead = RIFF_STANDARD_PCM_HEADER_BYTES - CHUNK_HEADER_BYTES as u64;
    let total_riff_payload_bytes = base_overhead
        .checked_add(padded_data_bytes)
        .and_then(|v| v.checked_add(input.estimated_metadata_bytes))
        .ok_or(HeaderSpecError::ArithmeticOverflow {
            context: "RIFF 负载总字节数",
        })?;
    let estimated_file_bytes = total_riff_payload_bytes
        .checked_add(CHUNK_HEADER_BYTES as u64)
        .ok_or(HeaderSpecError::ArithmeticOverflow {
            context: "文件总字节数",
        })?;

    let effective_switch_limit_bytes = riff_limit_bytes - input.safety_margin_bytes;
    let exceeds_hard_riff_limit = total_riff_payload_bytes > riff_limit_bytes;
    let requires_rf64_by_margin = total_riff_payload_bytes > effective_switch_limit_bytes;
    let container = if exceeds_hard_riff_limit || requires_rf64_by_margin {
        ContainerKind::Rf64Wave
    } else {
        ContainerKind::RiffWave
    };
    let remaining_headroom_bytes = riff_limit_bytes.saturating_sub(total_riff_payload_bytes);

    Ok(Rf64SwitchDecision {
        container,
        pcm_data_bytes,
        total_riff_payload_bytes,
        estimated_file_bytes,
        riff_limit_bytes,
        effective_switch_limit_bytes,
        remaining_headroom_bytes,
        exceeds_hard_riff_limit,
        requires_rf64_by_margin,
    })
}

pub fn compute_rf64_threshold_frames(
    channels: u16,
    bits_per_sample: u16,
    estimated_metadata_bytes: u64,
    safety_margin_bytes: u64,
) -> Result<u64, HeaderSpecError> {
    if channels == 0 {
        return Err(HeaderSpecError::InvalidChannelCount { value: channels });
    }
    if !matches!(bits_per_sample, 8 | 16 | 24 | 32 | 64) {
        let format = if bits_per_sample == 64 {
            SampleFormatKind::IeeeFloat
        } else {
            SampleFormatKind::IntegerPcm
        };
        return Err(HeaderSpecError::InvalidBitDepth {
            format,
            bits_per_sample,
        });
    }
    let riff_limit_bytes = u64::from(RIFF_SIZE_PLACEHOLDER);
    if safety_margin_bytes >= riff_limit_bytes {
        return Err(HeaderSpecError::SafetyMarginExceedsLimit {
            margin: safety_margin_bytes,
            limit: riff_limit_bytes,
        });
    }
    let effective_limit = riff_limit_bytes - safety_margin_bytes;
    let fixed_overhead = (RIFF_STANDARD_PCM_HEADER_BYTES - CHUNK_HEADER_BYTES as u64)
        .checked_add(estimated_metadata_bytes)
        .ok_or(HeaderSpecError::ArithmeticOverflow {
            context: "阈值固定开销",
        })?;
    let available_pcm_bytes = effective_limit.saturating_sub(fixed_overhead);
    let bytes_per_frame = u64::from(channels)
        .checked_mul(u64::from(bits_per_sample / 8))
        .ok_or(HeaderSpecError::ArithmeticOverflow {
            context: "单帧字节数",
        })?;
    Ok(available_pcm_bytes / bytes_per_frame)
}

#[cfg(test)]
mod tests;
