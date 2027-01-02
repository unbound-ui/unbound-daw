use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DSF_MAGIC_DSD: [u8; 4] = *b"DSD ";
const DSF_MAGIC_FMT: [u8; 4] = *b"fmt ";
const DSF_MAGIC_DATA: [u8; 4] = *b"data";
const ID3_MAGIC: [u8; 3] = *b"ID3";

const DSF_HEADER_CHUNK_SIZE: u64 = 28;
const DSF_FMT_CHUNK_SIZE: u64 = 52;
const DSF_DATA_HEADER_SIZE: u64 = 12;
const DSF_MIN_TOTAL_HEADER_SIZE: usize = 92;
const ID3_HEADER_SIZE: u64 = 10;

const DSF_FORMAT_VERSION_1: u32 = 1;
const DSF_FORMAT_ID_DSD_RAW: u32 = 0;
const DSF_BLOCK_SIZE_BYTES: u32 = 4096;
const DSF_BLOCK_SIZE_U64: u64 = 4096;
const DSF_RESERVED_ZERO: u32 = 0;
const DSF_MAX_SYNCHSAFE_U32: u32 = 0x0FFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsfChannelType {
    Mono,
    Stereo,
    ThreeChannels,
    Quad,
    FourChannels,
    FiveChannels,
    FivePointOne,
}

impl DsfChannelType {
    pub fn code(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::ThreeChannels => 3,
            Self::Quad => 4,
            Self::FourChannels => 5,
            Self::FiveChannels => 6,
            Self::FivePointOne => 7,
        }
    }

    pub fn expected_channels(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::ThreeChannels => 3,
            Self::Quad => 4,
            Self::FourChannels => 4,
            Self::FiveChannels => 5,
            Self::FivePointOne => 6,
        }
    }

    pub fn from_code(code: u32) -> Result<Self, DsfSpecError> {
        match code {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            3 => Ok(Self::ThreeChannels),
            4 => Ok(Self::Quad),
            5 => Ok(Self::FourChannels),
            6 => Ok(Self::FiveChannels),
            7 => Ok(Self::FivePointOne),
            other => Err(DsfSpecError::InvalidChannelType { value: other }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::ThreeChannels => "三声道",
            Self::Quad => "四方声道",
            Self::FourChannels => "四声道",
            Self::FiveChannels => "五声道",
            Self::FivePointOne => "5.1环绕声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsfBitOrder {
    LsbFirst,
    MsbFirst,
}

impl DsfBitOrder {
    pub fn bits_per_sample_field(self) -> u32 {
        match self {
            Self::LsbFirst => 1,
            Self::MsbFirst => 8,
        }
    }

    pub fn from_bits_per_sample(value: u32) -> Result<Self, DsfSpecError> {
        match value {
            1 => Ok(Self::LsbFirst),
            8 => Ok(Self::MsbFirst),
            other => Err(DsfSpecError::InvalidBitsPerSample { value: other }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LsbFirst => "LSB低位优先",
            Self::MsbFirst => "MSB高位优先",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsfSampleRate {
    Dsd64,
    Dsd128,
    Dsd256,
    Dsd512,
    Dsd1024,
}

impl DsfSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Dsd64 => 2_822_400,
            Self::Dsd128 => 5_644_800,
            Self::Dsd256 => 11_289_600,
            Self::Dsd512 => 22_579_200,
            Self::Dsd1024 => 45_158_400,
        }
    }

    pub fn from_hz(hz: u32) -> Result<Self, DsfSpecError> {
        match hz {
            2_822_400 => Ok(Self::Dsd64),
            5_644_800 => Ok(Self::Dsd128),
            11_289_600 => Ok(Self::Dsd256),
            22_579_200 => Ok(Self::Dsd512),
            45_158_400 => Ok(Self::Dsd1024),
            other => Err(DsfSpecError::UnsupportedSamplingFrequency { value: other }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dsd64 => "DSD64",
            Self::Dsd128 => "DSD128",
            Self::Dsd256 => "DSD256",
            Self::Dsd512 => "DSD512",
            Self::Dsd1024 => "DSD1024",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfHeaderChunk {
    pub chunk_size: u64,
    pub total_file_size: u64,
    pub metadata_pointer: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfFmtChunk {
    pub chunk_size: u64,
    pub format_version: u32,
    pub format_id: u32,
    pub channel_type: u32,
    pub channel_num: u32,
    pub sampling_frequency: u32,
    pub bits_per_sample: u32,
    pub sample_count: u64,
    pub block_size_per_channel: u32,
    pub reserved: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfDataChunkInfo {
    pub chunk_size: u64,
    pub payload_offset: u64,
    pub payload_len: u64,
    pub num_blocks_per_channel: u64,
    pub stride_bytes: u64,
    pub valid_sample_bytes_per_channel: u64,
    pub trailing_padding_bytes_per_channel: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfId3v2Header {
    pub major_version: u8,
    pub minor_version: u8,
    pub flags: u8,
    pub tag_body_size: u32,
    pub total_tag_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfValidatedSpec {
    pub header: DsfHeaderChunk,
    pub fmt: DsfFmtChunk,
    pub channel_type: DsfChannelType,
    pub sample_rate: DsfSampleRate,
    pub bit_order: DsfBitOrder,
    pub data_info: DsfDataChunkInfo,
    pub id3v2_header: Option<DsfId3v2Header>,
    pub channel_first_block_offsets: BTreeMap<u32, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfBlockSlicePlan {
    pub block_index: u64,
    pub channel_ranges: BTreeMap<u32, (u64, u64)>,
    pub valid_bytes_per_channel: u64,
    pub padding_bytes_per_channel: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DsfSpecError {
    BufferTooShort {
        actual: usize,
        required: usize,
    },
    InvalidDsdMagic,
    InvalidFmtMagic,
    InvalidDataMagic,
    InvalidDsdChunkSize {
        actual: u64,
    },
    InvalidFmtChunkSize {
        actual: u64,
    },
    InvalidDataChunkSize {
        actual: u64,
    },
    TotalFileSizeMismatch {
        declared: u64,
        actual: u64,
    },
    UnsupportedFormatVersion {
        value: u32,
    },
    UnsupportedFormatId {
        value: u32,
    },
    InvalidChannelType {
        value: u32,
    },
    ChannelCountMismatch {
        channel_type: u32,
        expected: u32,
        actual: u32,
    },
    UnsupportedSamplingFrequency {
        value: u32,
    },
    InvalidBitsPerSample {
        value: u32,
    },
    InvalidBlockSize {
        actual: u32,
    },
    NonZeroReservedField {
        actual: u32,
    },
    PayloadNotBlockAligned {
        payload_len: u64,
        stride_bytes: u64,
    },
    PayloadTooSmallForSamples {
        payload_len: u64,
        required_min: u64,
    },
    DataChunkExceedsFile {
        data_end: u64,
        total_file_size: u64,
    },
    MetadataPointerOutOfBounds {
        pointer: u64,
        total_file_size: u64,
    },
    MetadataPointerOverlapsData {
        pointer: u64,
        data_end: u64,
    },
    MetadataPointerGapAfterData {
        pointer: u64,
        data_end: u64,
    },
    TrailingBytesWithoutPointer {
        data_end: u64,
        total_file_size: u64,
    },
    Id3HeaderTruncated {
        available: u64,
    },
    InvalidId3Magic,
    UnsupportedId3Version {
        major: u8,
        minor: u8,
    },
    InvalidSynchsafeByte {
        index: usize,
        value: u8,
    },
    SynchsafeValueOutOfRange {
        value: u32,
    },
    Id3TagExceedsFile {
        tag_end: u64,
        total_file_size: u64,
    },
    Id3TrailingBytes {
        tag_end: u64,
        total_file_size: u64,
    },
    BlockLengthMismatch {
        actual: usize,
        expected: usize,
    },
    BlockIndexOutOfRange {
        block_index: u64,
        total_blocks: u64,
    },
    ChannelIndexOutOfRange {
        channel_index: u32,
        channel_num: u32,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl DsfSpecError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::BufferTooShort { .. } => "DSF_BUFFER_TOO_SHORT",
            Self::InvalidDsdMagic => "DSF_INVALID_DSD_MAGIC",
            Self::InvalidFmtMagic => "DSF_INVALID_FMT_MAGIC",
            Self::InvalidDataMagic => "DSF_INVALID_DATA_MAGIC",
            Self::InvalidDsdChunkSize { .. } => "DSF_INVALID_DSD_CHUNK_SIZE",
            Self::InvalidFmtChunkSize { .. } => "DSF_INVALID_FMT_CHUNK_SIZE",
            Self::InvalidDataChunkSize { .. } => "DSF_INVALID_DATA_CHUNK_SIZE",
            Self::TotalFileSizeMismatch { .. } => "DSF_TOTAL_FILE_SIZE_MISMATCH",
            Self::UnsupportedFormatVersion { .. } => "DSF_UNSUPPORTED_FORMAT_VERSION",
            Self::UnsupportedFormatId { .. } => "DSF_UNSUPPORTED_FORMAT_ID",
            Self::InvalidChannelType { .. } => "DSF_INVALID_CHANNEL_TYPE",
            Self::ChannelCountMismatch { .. } => "DSF_CHANNEL_COUNT_MISMATCH",
            Self::UnsupportedSamplingFrequency { .. } => "DSF_UNSUPPORTED_SAMPLE_RATE",
            Self::InvalidBitsPerSample { .. } => "DSF_INVALID_BITS_PER_SAMPLE",
            Self::InvalidBlockSize { .. } => "DSF_INVALID_BLOCK_SIZE",
            Self::NonZeroReservedField { .. } => "DSF_NON_ZERO_RESERVED",
            Self::PayloadNotBlockAligned { .. } => "DSF_PAYLOAD_NOT_ALIGNED",
            Self::PayloadTooSmallForSamples { .. } => "DSF_PAYLOAD_TOO_SMALL",
            Self::DataChunkExceedsFile { .. } => "DSF_DATA_EXCEEDS_FILE",
            Self::MetadataPointerOutOfBounds { .. } => "DSF_METADATA_PTR_OOB",
            Self::MetadataPointerOverlapsData { .. } => "DSF_METADATA_PTR_OVERLAP",
            Self::MetadataPointerGapAfterData { .. } => "DSF_METADATA_PTR_GAP",
            Self::TrailingBytesWithoutPointer { .. } => "DSF_TRAILING_BYTES_NO_PTR",
            Self::Id3HeaderTruncated { .. } => "DSF_ID3_HEADER_TRUNCATED",
            Self::InvalidId3Magic => "DSF_INVALID_ID3_MAGIC",
            Self::UnsupportedId3Version { .. } => "DSF_UNSUPPORTED_ID3_VERSION",
            Self::InvalidSynchsafeByte { .. } => "DSF_INVALID_SYNCHSAFE_BYTE",
            Self::SynchsafeValueOutOfRange { .. } => "DSF_SYNCHSAFE_OUT_OF_RANGE",
            Self::Id3TagExceedsFile { .. } => "DSF_ID3_EXCEEDS_FILE",
            Self::Id3TrailingBytes { .. } => "DSF_ID3_TRAILING_BYTES",
            Self::BlockLengthMismatch { .. } => "DSF_BLOCK_LEN_MISMATCH",
            Self::BlockIndexOutOfRange { .. } => "DSF_BLOCK_INDEX_OOB",
            Self::ChannelIndexOutOfRange { .. } => "DSF_CHANNEL_INDEX_OOB",
            Self::ArithmeticOverflow { .. } => "DSF_ARITHMETIC_OVERFLOW",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::BufferTooShort { actual, required } => {
                format!("缓冲区长度不足：实际 {actual} 字节，至少需要 {required} 字节")
            }
            Self::InvalidDsdMagic => "DSD 块头标识无效，必须为 ASCII 'DSD '".to_string(),
            Self::InvalidFmtMagic => "格式块头标识无效，必须为 ASCII 'fmt '".to_string(),
            Self::InvalidDataMagic => "数据块头标识无效，必须为 ASCII 'data'".to_string(),
            Self::InvalidDsdChunkSize { actual } => {
                format!("DSD 块长度无效：实际 {actual} 字节，必须为 28 字节")
            }
            Self::InvalidFmtChunkSize { actual } => {
                format!("格式块长度无效：实际 {actual} 字节，必须为 52 字节")
            }
            Self::InvalidDataChunkSize { actual } => {
                format!("数据块长度无效：实际 {actual} 字节，不得小于 12 字节")
            }
            Self::TotalFileSizeMismatch { declared, actual } => {
                format!("文件总长度不匹配：头部声明 {declared} 字节，实际 {actual} 字节")
            }
            Self::UnsupportedFormatVersion { value } => {
                format!("不支持的 DSF 格式版本号：{value}，仅支持版本 1")
            }
            Self::UnsupportedFormatId { value } => {
                format!("不支持的 DSF 格式标识：{value}，仅支持 0（原始 DSD）")
            }
            Self::InvalidChannelType { value } => {
                format!("无效的声道类型编码：{value}，允许范围为 1 至 7")
            }
            Self::ChannelCountMismatch {
                channel_type,
                expected,
                actual,
            } => {
                format!(
                    "声道数量与声道类型不匹配：类型 {channel_type} 要求 {expected} 声道，实际 {actual} 声道"
                )
            }
            Self::UnsupportedSamplingFrequency { value } => {
                format!("不支持的 DSD 采样率：{value} Hz")
            }
            Self::InvalidBitsPerSample { value } => {
                format!("无效的采样位序字段：{value}，仅允许 1（LSB低位优先）或 8（MSB高位优先）")
            }
            Self::InvalidBlockSize { actual } => {
                format!("每声道块交织长度无效：实际 {actual} 字节，Sony DSF 规范要求固定 4096 字节")
            }
            Self::NonZeroReservedField { actual } => {
                format!("格式块保留字段必须为 0，实际值为 {actual}")
            }
            Self::PayloadNotBlockAligned {
                payload_len,
                stride_bytes,
            } => {
                format!("音频载荷长度 {payload_len} 字节未按交织步长 {stride_bytes} 字节对齐")
            }
            Self::PayloadTooSmallForSamples {
                payload_len,
                required_min,
            } => {
                format!(
                    "音频载荷长度不足：实际 {payload_len} 字节，采样总数至少需要 {required_min} 字节"
                )
            }
            Self::DataChunkExceedsFile {
                data_end,
                total_file_size,
            } => {
                format!("数据块结束偏移 {data_end} 超过文件总长度 {total_file_size}")
            }
            Self::MetadataPointerOutOfBounds {
                pointer,
                total_file_size,
            } => {
                format!("ID3v2 尾部指针越界：指针偏移 {pointer}，文件总长度 {total_file_size}")
            }
            Self::MetadataPointerOverlapsData { pointer, data_end } => {
                format!(
                    "ID3v2 尾部指针与数据块重叠：指针偏移 {pointer} 小于数据块结束偏移 {data_end}"
                )
            }
            Self::MetadataPointerGapAfterData { pointer, data_end } => {
                format!(
                    "ID3v2 尾部指针未紧邻数据块末尾：指针偏移 {pointer}，数据块结束偏移 {data_end}"
                )
            }
            Self::TrailingBytesWithoutPointer {
                data_end,
                total_file_size,
            } => {
                format!(
                    "未设置 ID3v2 尾部指针但存在尾部多余字节：数据块结束偏移 {data_end}，文件总长度 {total_file_size}"
                )
            }
            Self::Id3HeaderTruncated { available } => {
                format!("ID3v2 头部被截断：剩余 {available} 字节，至少需要 10 字节")
            }
            Self::InvalidId3Magic => "ID3v2 头部标识无效，必须为 ASCII 'ID3'".to_string(),
            Self::UnsupportedId3Version { major, minor } => {
                format!(
                    "不支持的 ID3v2 版本：{major}.{minor}，仅支持主版本 2 至 4 且次版本不为 255"
                )
            }
            Self::InvalidSynchsafeByte { index, value } => {
                format!(
                    "ID3v2 同步安全整数字节无效：索引 {index} 值为 {value:#04x}，最高位必须为 0"
                )
            }
            Self::SynchsafeValueOutOfRange { value } => {
                format!("数值超出 ID3v2 28 位同步安全整数上限：{value}")
            }
            Self::Id3TagExceedsFile {
                tag_end,
                total_file_size,
            } => {
                format!("ID3v2 标签结束偏移 {tag_end} 超过文件总长度 {total_file_size}")
            }
            Self::Id3TrailingBytes {
                tag_end,
                total_file_size,
            } => {
                format!(
                    "ID3v2 标签末尾后存在多余字节：标签结束偏移 {tag_end}，文件总长度 {total_file_size}"
                )
            }
            Self::BlockLengthMismatch { actual, expected } => {
                format!("块数据长度不匹配：实际 {actual} 字节，要求 {expected} 字节")
            }
            Self::BlockIndexOutOfRange {
                block_index,
                total_blocks,
            } => {
                format!("块索引越界：请求索引 {block_index}，总块数 {total_blocks}")
            }
            Self::ChannelIndexOutOfRange {
                channel_index,
                channel_num,
            } => {
                format!("声道索引越界：请求声道 {channel_index}，总声道数 {channel_num}")
            }
            Self::ArithmeticOverflow { context } => {
                format!("计算发生整数溢出：{context}")
            }
        }
    }
}

impl fmt::Display for DsfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}

impl std::error::Error for DsfSpecError {}

pub fn canonical_block_size_bytes() -> u32 {
    DSF_BLOCK_SIZE_BYTES
}

pub fn collect_supported_sample_rates() -> BTreeSet<u32> {
    let mut rates = BTreeSet::new();
    rates.insert(DsfSampleRate::Dsd64.hz());
    rates.insert(DsfSampleRate::Dsd128.hz());
    rates.insert(DsfSampleRate::Dsd256.hz());
    rates.insert(DsfSampleRate::Dsd512.hz());
    rates.insert(DsfSampleRate::Dsd1024.hz());
    rates
}

pub fn reverse_bit_order_byte(byte: u8) -> u8 {
    byte.reverse_bits()
}

pub fn normalize_block_to_msb(
    block: &[u8],
    source_order: DsfBitOrder,
) -> Result<Vec<u8>, DsfSpecError> {
    if block.len() != DSF_BLOCK_SIZE_BYTES as usize {
        return Err(DsfSpecError::BlockLengthMismatch {
            actual: block.len(),
            expected: DSF_BLOCK_SIZE_BYTES as usize,
        });
    }
    match source_order {
        DsfBitOrder::MsbFirst => Ok(block.to_vec()),
        DsfBitOrder::LsbFirst => Ok(block.iter().map(|b| b.reverse_bits()).collect()),
    }
}

pub fn normalize_block_to_lsb(
    block: &[u8],
    source_order: DsfBitOrder,
) -> Result<Vec<u8>, DsfSpecError> {
    if block.len() != DSF_BLOCK_SIZE_BYTES as usize {
        return Err(DsfSpecError::BlockLengthMismatch {
            actual: block.len(),
            expected: DSF_BLOCK_SIZE_BYTES as usize,
        });
    }
    match source_order {
        DsfBitOrder::LsbFirst => Ok(block.to_vec()),
        DsfBitOrder::MsbFirst => Ok(block.iter().map(|b| b.reverse_bits()).collect()),
    }
}

pub fn decode_synchsafe_u32(raw: [u8; 4]) -> Result<u32, DsfSpecError> {
    let mut acc: u32 = 0;
    for (index, byte) in raw.into_iter().enumerate() {
        if byte & 0x80 != 0 {
            return Err(DsfSpecError::InvalidSynchsafeByte { index, value: byte });
        }
        acc = (acc << 7) | u32::from(byte);
    }
    Ok(acc)
}

pub fn encode_synchsafe_u32(value: u32) -> Result<[u8; 4], DsfSpecError> {
    if value > DSF_MAX_SYNCHSAFE_U32 {
        return Err(DsfSpecError::SynchsafeValueOutOfRange { value });
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn validate_dsf_header(
    header: &DsfHeaderChunk,
    actual_file_size: u64,
) -> Result<(), DsfSpecError> {
    if header.chunk_size != DSF_HEADER_CHUNK_SIZE {
        return Err(DsfSpecError::InvalidDsdChunkSize {
            actual: header.chunk_size,
        });
    }
    if header.total_file_size != actual_file_size {
        return Err(DsfSpecError::TotalFileSizeMismatch {
            declared: header.total_file_size,
            actual: actual_file_size,
        });
    }
    Ok(())
}

pub fn validate_dsf_fmt(
    fmt: &DsfFmtChunk,
) -> Result<(DsfChannelType, DsfSampleRate, DsfBitOrder), DsfSpecError> {
    if fmt.chunk_size != DSF_FMT_CHUNK_SIZE {
        return Err(DsfSpecError::InvalidFmtChunkSize {
            actual: fmt.chunk_size,
        });
    }
    if fmt.format_version != DSF_FORMAT_VERSION_1 {
        return Err(DsfSpecError::UnsupportedFormatVersion {
            value: fmt.format_version,
        });
    }
    if fmt.format_id != DSF_FORMAT_ID_DSD_RAW {
        return Err(DsfSpecError::UnsupportedFormatId {
            value: fmt.format_id,
        });
    }
    let channel_type = DsfChannelType::from_code(fmt.channel_type)?;
    let expected_channels = channel_type.expected_channels();
    if fmt.channel_num != expected_channels {
        return Err(DsfSpecError::ChannelCountMismatch {
            channel_type: fmt.channel_type,
            expected: expected_channels,
            actual: fmt.channel_num,
        });
    }
    let sample_rate = DsfSampleRate::from_hz(fmt.sampling_frequency)?;
    let bit_order = DsfBitOrder::from_bits_per_sample(fmt.bits_per_sample)?;
    if fmt.block_size_per_channel != DSF_BLOCK_SIZE_BYTES {
        return Err(DsfSpecError::InvalidBlockSize {
            actual: fmt.block_size_per_channel,
        });
    }
    if fmt.reserved != DSF_RESERVED_ZERO {
        return Err(DsfSpecError::NonZeroReservedField {
            actual: fmt.reserved,
        });
    }
    Ok((channel_type, sample_rate, bit_order))
}

pub fn validate_dsf_data_layout(
    fmt: &DsfFmtChunk,
    data_chunk_size: u64,
    data_chunk_offset: u64,
    total_file_size: u64,
) -> Result<DsfDataChunkInfo, DsfSpecError> {
    if data_chunk_size < DSF_DATA_HEADER_SIZE {
        return Err(DsfSpecError::InvalidDataChunkSize {
            actual: data_chunk_size,
        });
    }
    let data_end =
        data_chunk_offset
            .checked_add(data_chunk_size)
            .ok_or(DsfSpecError::ArithmeticOverflow {
                context: "计算数据块结束偏移",
            })?;
    if data_end > total_file_size {
        return Err(DsfSpecError::DataChunkExceedsFile {
            data_end,
            total_file_size,
        });
    }
    let payload_offset = data_chunk_offset.checked_add(DSF_DATA_HEADER_SIZE).ok_or(
        DsfSpecError::ArithmeticOverflow {
            context: "计算数据载荷起始偏移",
        },
    )?;
    let payload_len = data_chunk_size - DSF_DATA_HEADER_SIZE;
    let stride_bytes = u64::from(fmt.channel_num)
        .checked_mul(DSF_BLOCK_SIZE_U64)
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算交织步长",
        })?;
    if stride_bytes == 0 || payload_len % stride_bytes != 0 {
        return Err(DsfSpecError::PayloadNotBlockAligned {
            payload_len,
            stride_bytes,
        });
    }
    let valid_sample_bytes_per_channel =
        fmt.sample_count
            .checked_add(7)
            .ok_or(DsfSpecError::ArithmeticOverflow {
                context: "计算每声道有效采样字节数",
            })?
            / 8;
    let blocks_for_samples = valid_sample_bytes_per_channel
        .checked_add(DSF_BLOCK_SIZE_U64 - 1)
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算采样所需块数",
        })?
        / DSF_BLOCK_SIZE_U64;
    let required_min =
        blocks_for_samples
            .checked_mul(stride_bytes)
            .ok_or(DsfSpecError::ArithmeticOverflow {
                context: "计算最小载荷长度",
            })?;
    if payload_len < required_min {
        return Err(DsfSpecError::PayloadTooSmallForSamples {
            payload_len,
            required_min,
        });
    }
    let num_blocks_per_channel = payload_len / stride_bytes;
    let allocated_bytes_per_channel = num_blocks_per_channel
        .checked_mul(DSF_BLOCK_SIZE_U64)
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算每声道分配字节数",
        })?;
    let trailing_padding_bytes_per_channel = allocated_bytes_per_channel
        .checked_sub(valid_sample_bytes_per_channel)
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算每声道尾部填充字节数",
        })?;
    Ok(DsfDataChunkInfo {
        chunk_size: data_chunk_size,
        payload_offset,
        payload_len,
        num_blocks_per_channel,
        stride_bytes,
        valid_sample_bytes_per_channel,
        trailing_padding_bytes_per_channel,
    })
}

pub fn validate_id3v2_footer(
    bytes: &[u8],
    metadata_pointer: u64,
    data_end: u64,
    total_file_size: u64,
) -> Result<Option<DsfId3v2Header>, DsfSpecError> {
    if metadata_pointer == 0 {
        if data_end != total_file_size {
            return Err(DsfSpecError::TrailingBytesWithoutPointer {
                data_end,
                total_file_size,
            });
        }
        return Ok(None);
    }
    if metadata_pointer >= total_file_size {
        return Err(DsfSpecError::MetadataPointerOutOfBounds {
            pointer: metadata_pointer,
            total_file_size,
        });
    }
    if metadata_pointer < data_end {
        return Err(DsfSpecError::MetadataPointerOverlapsData {
            pointer: metadata_pointer,
            data_end,
        });
    }
    if metadata_pointer > data_end {
        return Err(DsfSpecError::MetadataPointerGapAfterData {
            pointer: metadata_pointer,
            data_end,
        });
    }
    let available = total_file_size - metadata_pointer;
    if available < ID3_HEADER_SIZE {
        return Err(DsfSpecError::Id3HeaderTruncated { available });
    }
    let start = metadata_pointer as usize;
    let id3_slice = bytes.get(start..start + ID3_HEADER_SIZE as usize).ok_or(
        DsfSpecError::Id3HeaderTruncated {
            available: bytes.len().saturating_sub(start) as u64,
        },
    )?;
    if id3_slice[0..3] != ID3_MAGIC {
        return Err(DsfSpecError::InvalidId3Magic);
    }
    let major_version = id3_slice[3];
    let minor_version = id3_slice[4];
    if !(2..=4).contains(&major_version) || minor_version == 0xFF {
        return Err(DsfSpecError::UnsupportedId3Version {
            major: major_version,
            minor: minor_version,
        });
    }
    let flags = id3_slice[5];
    let tag_body_size =
        decode_synchsafe_u32([id3_slice[6], id3_slice[7], id3_slice[8], id3_slice[9]])?;
    let total_tag_size = ID3_HEADER_SIZE
        .checked_add(u64::from(tag_body_size))
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算 ID3v2 标签总长度",
        })?;
    let tag_end =
        metadata_pointer
            .checked_add(total_tag_size)
            .ok_or(DsfSpecError::ArithmeticOverflow {
                context: "计算 ID3v2 标签结束偏移",
            })?;
    if tag_end > total_file_size {
        return Err(DsfSpecError::Id3TagExceedsFile {
            tag_end,
            total_file_size,
        });
    }
    if tag_end < total_file_size {
        return Err(DsfSpecError::Id3TrailingBytes {
            tag_end,
            total_file_size,
        });
    }
    Ok(Some(DsfId3v2Header {
        major_version,
        minor_version,
        flags,
        tag_body_size,
        total_tag_size,
    }))
}

pub fn compute_interleaved_block_offset(
    data_payload_offset: u64,
    block_index: u64,
    channel_index: u32,
    channel_num: u32,
) -> Result<u64, DsfSpecError> {
    if channel_index >= channel_num {
        return Err(DsfSpecError::ChannelIndexOutOfRange {
            channel_index,
            channel_num,
        });
    }
    let stride_bytes = u64::from(channel_num)
        .checked_mul(DSF_BLOCK_SIZE_U64)
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算声道交织步长",
        })?;
    let block_offset =
        block_index
            .checked_mul(stride_bytes)
            .ok_or(DsfSpecError::ArithmeticOverflow {
                context: "计算块起始偏移",
            })?;
    let channel_offset = u64::from(channel_index)
        .checked_mul(DSF_BLOCK_SIZE_U64)
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算声道块内偏移",
        })?;
    data_payload_offset
        .checked_add(block_offset)
        .and_then(|v| v.checked_add(channel_offset))
        .ok_or(DsfSpecError::ArithmeticOverflow {
            context: "计算目标块绝对偏移",
        })
}

pub fn parse_dsf_bytes(bytes: &[u8]) -> Result<DsfValidatedSpec, DsfSpecError> {
    if bytes.len() < DSF_MIN_TOTAL_HEADER_SIZE {
        return Err(DsfSpecError::BufferTooShort {
            actual: bytes.len(),
            required: DSF_MIN_TOTAL_HEADER_SIZE,
        });
    }
    if bytes[0..4] != DSF_MAGIC_DSD {
        return Err(DsfSpecError::InvalidDsdMagic);
    }
    let header = DsfHeaderChunk {
        chunk_size: read_u64_le(bytes, 4)?,
        total_file_size: read_u64_le(bytes, 12)?,
        metadata_pointer: read_u64_le(bytes, 20)?,
    };
    let actual_file_size = bytes.len() as u64;
    validate_dsf_header(&header, actual_file_size)?;

    if bytes[28..32] != DSF_MAGIC_FMT {
        return Err(DsfSpecError::InvalidFmtMagic);
    }
    let fmt = DsfFmtChunk {
        chunk_size: read_u64_le(bytes, 32)?,
        format_version: read_u32_le(bytes, 40)?,
        format_id: read_u32_le(bytes, 44)?,
        channel_type: read_u32_le(bytes, 48)?,
        channel_num: read_u32_le(bytes, 52)?,
        sampling_frequency: read_u32_le(bytes, 56)?,
        bits_per_sample: read_u32_le(bytes, 60)?,
        sample_count: read_u64_le(bytes, 64)?,
        block_size_per_channel: read_u32_le(bytes, 72)?,
        reserved: read_u32_le(bytes, 76)?,
    };
    let (channel_type, sample_rate, bit_order) = validate_dsf_fmt(&fmt)?;

    if bytes[80..84] != DSF_MAGIC_DATA {
        return Err(DsfSpecError::InvalidDataMagic);
    }
    let data_chunk_size = read_u64_le(bytes, 84)?;
    let data_chunk_offset = DSF_HEADER_CHUNK_SIZE + DSF_FMT_CHUNK_SIZE;
    let data_info =
        validate_dsf_data_layout(&fmt, data_chunk_size, data_chunk_offset, actual_file_size)?;
    let data_end = data_chunk_offset + data_info.chunk_size;
    let id3v2_header =
        validate_id3v2_footer(bytes, header.metadata_pointer, data_end, actual_file_size)?;

    let mut channel_first_block_offsets = BTreeMap::new();
    for ch in 0..fmt.channel_num {
        let offset =
            compute_interleaved_block_offset(data_info.payload_offset, 0, ch, fmt.channel_num)?;
        channel_first_block_offsets.insert(ch, offset);
    }

    Ok(DsfValidatedSpec {
        header,
        fmt,
        channel_type,
        sample_rate,
        bit_order,
        data_info,
        id3v2_header,
        channel_first_block_offsets,
    })
}

pub fn extract_channel_block<'a>(
    bytes: &'a [u8],
    spec: &DsfValidatedSpec,
    block_index: u64,
    channel_index: u32,
) -> Result<&'a [u8], DsfSpecError> {
    if block_index >= spec.data_info.num_blocks_per_channel {
        return Err(DsfSpecError::BlockIndexOutOfRange {
            block_index,
            total_blocks: spec.data_info.num_blocks_per_channel,
        });
    }
    let offset = compute_interleaved_block_offset(
        spec.data_info.payload_offset,
        block_index,
        channel_index,
        spec.fmt.channel_num,
    )?;
    let start = offset as usize;
    let end = start + DSF_BLOCK_SIZE_BYTES as usize;
    bytes.get(start..end).ok_or(DsfSpecError::BufferTooShort {
        actual: bytes.len(),
        required: end,
    })
}

pub fn plan_block_slice(
    spec: &DsfValidatedSpec,
    block_index: u64,
) -> Result<DsfBlockSlicePlan, DsfSpecError> {
    if block_index >= spec.data_info.num_blocks_per_channel {
        return Err(DsfSpecError::BlockIndexOutOfRange {
            block_index,
            total_blocks: spec.data_info.num_blocks_per_channel,
        });
    }
    let mut channel_ranges = BTreeMap::new();
    for ch in 0..spec.fmt.channel_num {
        let start = compute_interleaved_block_offset(
            spec.data_info.payload_offset,
            block_index,
            ch,
            spec.fmt.channel_num,
        )?;
        let end = start + DSF_BLOCK_SIZE_U64;
        channel_ranges.insert(ch, (start, end));
    }
    let block_start_byte =
        block_index
            .checked_mul(DSF_BLOCK_SIZE_U64)
            .ok_or(DsfSpecError::ArithmeticOverflow {
                context: "计算块逻辑字节起始位置",
            })?;
    let remaining_valid = spec
        .data_info
        .valid_sample_bytes_per_channel
        .saturating_sub(block_start_byte);
    let valid_bytes_per_channel = remaining_valid.min(DSF_BLOCK_SIZE_U64);
    let padding_bytes_per_channel = DSF_BLOCK_SIZE_U64 - valid_bytes_per_channel;
    Ok(DsfBlockSlicePlan {
        block_index,
        channel_ranges,
        valid_bytes_per_channel,
        padding_bytes_per_channel,
    })
}

pub fn build_dsf_validation_summary(spec: &DsfValidatedSpec) -> BTreeMap<String, String> {
    let mut summary = BTreeMap::new();
    summary.insert(
        "channel_type".to_string(),
        spec.channel_type.label_zh().to_string(),
    );
    summary.insert("channel_num".to_string(), spec.fmt.channel_num.to_string());
    summary.insert(
        "sample_rate".to_string(),
        spec.sample_rate.label().to_string(),
    );
    summary.insert(
        "bit_order".to_string(),
        spec.bit_order.label_zh().to_string(),
    );
    summary.insert(
        "block_size_per_channel".to_string(),
        spec.fmt.block_size_per_channel.to_string(),
    );
    summary.insert(
        "num_blocks_per_channel".to_string(),
        spec.data_info.num_blocks_per_channel.to_string(),
    );
    summary.insert(
        "has_id3v2".to_string(),
        if spec.id3v2_header.is_some() {
            "true".to_string()
        } else {
            "false".to_string()
        },
    );
    summary
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DsfSpecError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(DsfSpecError::BufferTooShort {
            actual: bytes.len(),
            required: offset + 4,
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, DsfSpecError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(DsfSpecError::BufferTooShort {
            actual: bytes.len(),
            required: offset + 8,
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;
