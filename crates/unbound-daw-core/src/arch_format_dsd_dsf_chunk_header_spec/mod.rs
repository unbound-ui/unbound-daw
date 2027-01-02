use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DSD_CHUNK_MAGIC: [u8; 4] = *b"DSD ";
const FMT_CHUNK_MAGIC: [u8; 4] = *b"fmt ";
const DATA_CHUNK_MAGIC: [u8; 4] = *b"data";
const DSD_CHUNK_SIZE: u64 = 28;
const FMT_CHUNK_SIZE: u64 = 52;
const DATA_HEADER_SIZE: u64 = 12;
const MIN_HEADER_SIZE: usize = 92;
const SUPPORTED_FORMAT_VERSION: u32 = 1;
const SUPPORTED_FORMAT_ID_DSD_RAW: u32 = 0;
const REQUIRED_BLOCK_SIZE_PER_CHANNEL: u32 = 4096;
const DSD64_RATE_HZ: u32 = 2_822_400;
const DSD128_RATE_HZ: u32 = 5_644_800;
const DSD256_RATE_HZ: u32 = 11_289_600;
const DSD512_RATE_HZ: u32 = 22_579_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DsfChunkId {
    Dsd,
    Fmt,
    Data,
}

impl DsfChunkId {
    pub fn as_bytes(self) -> [u8; 4] {
        match self {
            Self::Dsd => DSD_CHUNK_MAGIC,
            Self::Fmt => FMT_CHUNK_MAGIC,
            Self::Data => DATA_CHUNK_MAGIC,
        }
    }

    pub fn from_bytes(bytes: [u8; 4]) -> Option<Self> {
        if bytes == DSD_CHUNK_MAGIC {
            Some(Self::Dsd)
        } else if bytes == FMT_CHUNK_MAGIC {
            Some(Self::Fmt)
        } else if bytes == DATA_CHUNK_MAGIC {
            Some(Self::Data)
        } else {
            None
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Dsd => "DSD ",
            Self::Fmt => "fmt ",
            Self::Data => "data",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsfChannelType {
    Mono,
    Stereo,
    ThreeChannel,
    Quad,
    FourChannel,
    FiveChannel,
    FivePointOne,
}

impl DsfChannelType {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Mono),
            2 => Some(Self::Stereo),
            3 => Some(Self::ThreeChannel),
            4 => Some(Self::Quad),
            5 => Some(Self::FourChannel),
            6 => Some(Self::FiveChannel),
            7 => Some(Self::FivePointOne),
            _ => None,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::ThreeChannel => 3,
            Self::Quad => 4,
            Self::FourChannel => 5,
            Self::FiveChannel => 6,
            Self::FivePointOne => 7,
        }
    }

    pub fn expected_channels(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::ThreeChannel => 3,
            Self::Quad => 4,
            Self::FourChannel => 4,
            Self::FiveChannel => 5,
            Self::FivePointOne => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::ThreeChannel => "三声道",
            Self::Quad => "四方声道",
            Self::FourChannel => "四声道",
            Self::FiveChannel => "五声道",
            Self::FivePointOne => "五点一声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsfBitOrder {
    LsbFirst,
    MsbFirst,
}

impl DsfBitOrder {
    pub fn from_bits_per_sample(bits: u32) -> Option<Self> {
        match bits {
            1 => Some(Self::LsbFirst),
            8 => Some(Self::MsbFirst),
            _ => None,
        }
    }

    pub fn bits_per_sample(self) -> u32 {
        match self {
            Self::LsbFirst => 1,
            Self::MsbFirst => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LsbFirst => "低位优先",
            Self::MsbFirst => "高位优先",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsfSampleRate {
    Dsd64,
    Dsd128,
    Dsd256,
    Dsd512,
}

impl DsfSampleRate {
    pub fn from_hz(hz: u32) -> Option<Self> {
        match hz {
            DSD64_RATE_HZ => Some(Self::Dsd64),
            DSD128_RATE_HZ => Some(Self::Dsd128),
            DSD256_RATE_HZ => Some(Self::Dsd256),
            DSD512_RATE_HZ => Some(Self::Dsd512),
            _ => None,
        }
    }

    pub fn hz(self) -> u32 {
        match self {
            Self::Dsd64 => DSD64_RATE_HZ,
            Self::Dsd128 => DSD128_RATE_HZ,
            Self::Dsd256 => DSD256_RATE_HZ,
            Self::Dsd512 => DSD512_RATE_HZ,
        }
    }

    pub fn multiplier(self) -> u32 {
        match self {
            Self::Dsd64 => 64,
            Self::Dsd128 => 128,
            Self::Dsd256 => 256,
            Self::Dsd512 => 512,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfChunkLayout {
    pub offset: u64,
    pub total_size: u64,
    pub payload_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfChunkHeaderSpec {
    pub total_file_size: u64,
    pub metadata_offset: u64,
    pub format_version: u32,
    pub format_id: u32,
    pub channel_type: DsfChannelType,
    pub channel_count: u32,
    pub sample_rate: DsfSampleRate,
    pub bit_order: DsfBitOrder,
    pub sample_count_per_channel: u64,
    pub block_size_per_channel: u32,
    pub data_chunk_size: u64,
    pub sample_data_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfHeaderSummary {
    pub duration_micros: u64,
    pub blocks_per_channel: u64,
    pub expected_data_bytes: u64,
    pub padding_bytes_per_channel: u64,
    pub has_metadata: bool,
    pub declared_metadata_span: u64,
    pub chunk_layout: BTreeMap<String, DsfChunkLayout>,
    pub validation_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DsfHeaderError {
    BufferTooShort {
        actual: usize,
        expected: usize,
    },
    InvalidChunkMagic {
        chunk: &'static str,
        found: [u8; 4],
    },
    InvalidChunkSize {
        chunk: &'static str,
        found: u64,
        expected: u64,
    },
    UnsupportedFormatVersion {
        found: u32,
    },
    UnsupportedFormatId {
        found: u32,
    },
    InvalidChannelType {
        found: u32,
    },
    ChannelCountMismatch {
        channel_type: DsfChannelType,
        found: u32,
    },
    UnsupportedSampleRate {
        found: u32,
    },
    InvalidBitsPerSample {
        found: u32,
    },
    InvalidBlockSize {
        found: u32,
    },
    NonZeroReservedField {
        found: u32,
    },
    DataChunkTooSmall {
        found: u64,
    },
    DataChunkAlignmentMismatch {
        data_bytes: u64,
        stride: u64,
    },
    SampleCountExceedsDataChunk {
        required_bytes: u64,
        available_bytes: u64,
    },
    TotalFileSizeTooSmall {
        declared: u64,
        minimum: u64,
    },
    TotalFileSizeMismatch {
        declared: u64,
        actual: u64,
    },
    InvalidMetadataOffset {
        offset: u64,
        data_end: u64,
        total_file_size: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for DsfHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { actual, expected } => {
                write!(
                    f,
                    "头文件缓冲区长度不足：实际 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::InvalidChunkMagic { chunk, found } => {
                write!(f, "块标识无效：期望 {chunk}，实际字节 {found:?}")
            }
            Self::InvalidChunkSize {
                chunk,
                found,
                expected,
            } => {
                write!(
                    f,
                    "块尺寸无效：{chunk} 期望 {expected} 字节，实际 {found} 字节"
                )
            }
            Self::UnsupportedFormatVersion { found } => {
                write!(f, "不支持的格式版本：{found}，仅支持版本 1")
            }
            Self::UnsupportedFormatId { found } => {
                write!(f, "不支持的格式编号：{found}，仅支持原始比特流 0")
            }
            Self::InvalidChannelType { found } => {
                write!(f, "无效的声道类型编号：{found}，合法范围为 1 至 7")
            }
            Self::ChannelCountMismatch {
                channel_type,
                found,
            } => {
                write!(
                    f,
                    "声道数量与声道类型不匹配：{}期望 {} 声道，实际为 {found} 声道",
                    channel_type.label_zh(),
                    channel_type.expected_channels()
                )
            }
            Self::UnsupportedSampleRate { found } => {
                write!(f, "不支持的采样率：{found} 赫兹")
            }
            Self::InvalidBitsPerSample { found } => {
                write!(f, "无效的采样位宽：{found}，仅支持 1 或 8")
            }
            Self::InvalidBlockSize { found } => {
                write!(f, "无效的每声道块尺寸：{found}，规范要求为 4096 字节")
            }
            Self::NonZeroReservedField { found } => {
                write!(f, "保留字段必须为零，实际值为 {found}")
            }
            Self::DataChunkTooSmall { found } => {
                write!(f, "数据块尺寸过小：{found} 字节，至少需要 12 字节")
            }
            Self::DataChunkAlignmentMismatch { data_bytes, stride } => {
                write!(
                    f,
                    "音频数据字节数未按块对齐：{data_bytes} 字节不是步长 {stride} 的整数倍"
                )
            }
            Self::SampleCountExceedsDataChunk {
                required_bytes,
                available_bytes,
            } => {
                write!(
                    f,
                    "采样数量超出数据块容量：需要 {required_bytes} 字节，可用 {available_bytes} 字节"
                )
            }
            Self::TotalFileSizeTooSmall { declared, minimum } => {
                write!(
                    f,
                    "声明的文件总大小过小：{declared} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::TotalFileSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "声明的文件总大小与实际不一致：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMetadataOffset {
                offset,
                data_end,
                total_file_size,
            } => {
                write!(
                    f,
                    "元数据偏移量无效：偏移 {offset} 必须位于数据块末尾 {data_end} 与文件总大小 {total_file_size} 之间"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "尺寸计算发生整数溢出：{context}")
            }
        }
    }
}

impl Error for DsfHeaderError {}

pub fn is_supported_dsf_rate(hz: u32) -> bool {
    DsfSampleRate::from_hz(hz).is_some()
}

pub fn compute_expected_data_bytes(
    sample_count_per_channel: u64,
    channel_count: u32,
    block_size_per_channel: u32,
) -> Result<u64, DsfHeaderError> {
    if block_size_per_channel == 0 {
        return Err(DsfHeaderError::InvalidBlockSize {
            found: block_size_per_channel,
        });
    }
    let block_size = u64::from(block_size_per_channel);
    let channels = u64::from(channel_count);
    let bytes_per_channel = sample_count_per_channel.div_ceil(8);
    let blocks_per_channel = bytes_per_channel.div_ceil(block_size);
    let per_channel_aligned =
        blocks_per_channel
            .checked_mul(block_size)
            .ok_or(DsfHeaderError::ArithmeticOverflow {
                context: "每声道对齐字节数",
            })?;
    per_channel_aligned
        .checked_mul(channels)
        .ok_or(DsfHeaderError::ArithmeticOverflow {
            context: "全声道音频数据字节数",
        })
}

pub fn validate_dsf_spec(spec: &DsfChunkHeaderSpec) -> Result<(), DsfHeaderError> {
    if spec.format_version != SUPPORTED_FORMAT_VERSION {
        return Err(DsfHeaderError::UnsupportedFormatVersion {
            found: spec.format_version,
        });
    }
    if spec.format_id != SUPPORTED_FORMAT_ID_DSD_RAW {
        return Err(DsfHeaderError::UnsupportedFormatId {
            found: spec.format_id,
        });
    }
    if spec.channel_count != spec.channel_type.expected_channels() {
        return Err(DsfHeaderError::ChannelCountMismatch {
            channel_type: spec.channel_type,
            found: spec.channel_count,
        });
    }
    if spec.block_size_per_channel != REQUIRED_BLOCK_SIZE_PER_CHANNEL {
        return Err(DsfHeaderError::InvalidBlockSize {
            found: spec.block_size_per_channel,
        });
    }
    if spec.data_chunk_size < DATA_HEADER_SIZE {
        return Err(DsfHeaderError::DataChunkTooSmall {
            found: spec.data_chunk_size,
        });
    }
    let computed_sample_bytes = spec.data_chunk_size - DATA_HEADER_SIZE;
    if spec.sample_data_bytes != computed_sample_bytes {
        return Err(DsfHeaderError::InvalidChunkSize {
            chunk: "data",
            found: spec.data_chunk_size,
            expected: spec.sample_data_bytes.checked_add(DATA_HEADER_SIZE).ok_or(
                DsfHeaderError::ArithmeticOverflow {
                    context: "数据块总尺寸",
                },
            )?,
        });
    }
    let stride = u64::from(spec.channel_count)
        .checked_mul(u64::from(spec.block_size_per_channel))
        .ok_or(DsfHeaderError::ArithmeticOverflow {
            context: "声道块步长",
        })?;
    if stride == 0 {
        return Err(DsfHeaderError::InvalidBlockSize {
            found: spec.block_size_per_channel,
        });
    }
    if spec.sample_data_bytes % stride != 0 {
        return Err(DsfHeaderError::DataChunkAlignmentMismatch {
            data_bytes: spec.sample_data_bytes,
            stride,
        });
    }
    let required_bytes = compute_expected_data_bytes(
        spec.sample_count_per_channel,
        spec.channel_count,
        spec.block_size_per_channel,
    )?;
    if required_bytes > spec.sample_data_bytes {
        return Err(DsfHeaderError::SampleCountExceedsDataChunk {
            required_bytes,
            available_bytes: spec.sample_data_bytes,
        });
    }
    let data_end = DSD_CHUNK_SIZE
        .checked_add(FMT_CHUNK_SIZE)
        .and_then(|v| v.checked_add(spec.data_chunk_size))
        .ok_or(DsfHeaderError::ArithmeticOverflow {
            context: "数据块结束偏移",
        })?;
    if spec.total_file_size < data_end {
        return Err(DsfHeaderError::TotalFileSizeTooSmall {
            declared: spec.total_file_size,
            minimum: data_end,
        });
    }
    if spec.metadata_offset != 0
        && (spec.metadata_offset < data_end || spec.metadata_offset > spec.total_file_size)
    {
        return Err(DsfHeaderError::InvalidMetadataOffset {
            offset: spec.metadata_offset,
            data_end,
            total_file_size: spec.total_file_size,
        });
    }
    Ok(())
}

pub fn parse_dsf_header(bytes: &[u8]) -> Result<DsfChunkHeaderSpec, DsfHeaderError> {
    if bytes.len() < MIN_HEADER_SIZE {
        return Err(DsfHeaderError::BufferTooShort {
            actual: bytes.len(),
            expected: MIN_HEADER_SIZE,
        });
    }

    let dsd_magic = read_magic(bytes, 0)?;
    if dsd_magic != DSD_CHUNK_MAGIC {
        return Err(DsfHeaderError::InvalidChunkMagic {
            chunk: "DSD ",
            found: dsd_magic,
        });
    }
    let dsd_size = read_u64_le(bytes, 4)?;
    if dsd_size != DSD_CHUNK_SIZE {
        return Err(DsfHeaderError::InvalidChunkSize {
            chunk: "DSD ",
            found: dsd_size,
            expected: DSD_CHUNK_SIZE,
        });
    }
    let total_file_size = read_u64_le(bytes, 12)?;
    let metadata_offset = read_u64_le(bytes, 20)?;

    let fmt_magic = read_magic(bytes, 28)?;
    if fmt_magic != FMT_CHUNK_MAGIC {
        return Err(DsfHeaderError::InvalidChunkMagic {
            chunk: "fmt ",
            found: fmt_magic,
        });
    }
    let fmt_size = read_u64_le(bytes, 32)?;
    if fmt_size != FMT_CHUNK_SIZE {
        return Err(DsfHeaderError::InvalidChunkSize {
            chunk: "fmt ",
            found: fmt_size,
            expected: FMT_CHUNK_SIZE,
        });
    }
    let format_version = read_u32_le(bytes, 40)?;
    if format_version != SUPPORTED_FORMAT_VERSION {
        return Err(DsfHeaderError::UnsupportedFormatVersion {
            found: format_version,
        });
    }
    let format_id = read_u32_le(bytes, 44)?;
    if format_id != SUPPORTED_FORMAT_ID_DSD_RAW {
        return Err(DsfHeaderError::UnsupportedFormatId { found: format_id });
    }
    let channel_type_code = read_u32_le(bytes, 48)?;
    let channel_type =
        DsfChannelType::from_code(channel_type_code).ok_or(DsfHeaderError::InvalidChannelType {
            found: channel_type_code,
        })?;
    let channel_count = read_u32_le(bytes, 52)?;
    let sample_rate_hz = read_u32_le(bytes, 56)?;
    let sample_rate =
        DsfSampleRate::from_hz(sample_rate_hz).ok_or(DsfHeaderError::UnsupportedSampleRate {
            found: sample_rate_hz,
        })?;
    let bits_per_sample = read_u32_le(bytes, 60)?;
    let bit_order = DsfBitOrder::from_bits_per_sample(bits_per_sample).ok_or(
        DsfHeaderError::InvalidBitsPerSample {
            found: bits_per_sample,
        },
    )?;
    let sample_count_per_channel = read_u64_le(bytes, 64)?;
    let block_size_per_channel = read_u32_le(bytes, 72)?;
    let reserved = read_u32_le(bytes, 76)?;
    if reserved != 0 {
        return Err(DsfHeaderError::NonZeroReservedField { found: reserved });
    }

    let data_magic = read_magic(bytes, 80)?;
    if data_magic != DATA_CHUNK_MAGIC {
        return Err(DsfHeaderError::InvalidChunkMagic {
            chunk: "data",
            found: data_magic,
        });
    }
    let data_chunk_size = read_u64_le(bytes, 84)?;
    if data_chunk_size < DATA_HEADER_SIZE {
        return Err(DsfHeaderError::DataChunkTooSmall {
            found: data_chunk_size,
        });
    }
    let sample_data_bytes = data_chunk_size - DATA_HEADER_SIZE;

    let spec = DsfChunkHeaderSpec {
        total_file_size,
        metadata_offset,
        format_version,
        format_id,
        channel_type,
        channel_count,
        sample_rate,
        bit_order,
        sample_count_per_channel,
        block_size_per_channel,
        data_chunk_size,
        sample_data_bytes,
    };
    validate_dsf_spec(&spec)?;
    Ok(spec)
}

pub fn parse_dsf_header_with_actual_size(
    bytes: &[u8],
    actual_file_size: u64,
) -> Result<DsfChunkHeaderSpec, DsfHeaderError> {
    let spec = parse_dsf_header(bytes)?;
    if spec.total_file_size != actual_file_size {
        return Err(DsfHeaderError::TotalFileSizeMismatch {
            declared: spec.total_file_size,
            actual: actual_file_size,
        });
    }
    Ok(spec)
}

pub fn encode_dsf_header(spec: &DsfChunkHeaderSpec) -> Result<[u8; 92], DsfHeaderError> {
    validate_dsf_spec(spec)?;
    let mut out = [0u8; MIN_HEADER_SIZE];
    out[0..4].copy_from_slice(&DSD_CHUNK_MAGIC);
    out[4..12].copy_from_slice(&DSD_CHUNK_SIZE.to_le_bytes());
    out[12..20].copy_from_slice(&spec.total_file_size.to_le_bytes());
    out[20..28].copy_from_slice(&spec.metadata_offset.to_le_bytes());

    out[28..32].copy_from_slice(&FMT_CHUNK_MAGIC);
    out[32..40].copy_from_slice(&FMT_CHUNK_SIZE.to_le_bytes());
    out[40..44].copy_from_slice(&spec.format_version.to_le_bytes());
    out[44..48].copy_from_slice(&spec.format_id.to_le_bytes());
    out[48..52].copy_from_slice(&spec.channel_type.code().to_le_bytes());
    out[52..56].copy_from_slice(&spec.channel_count.to_le_bytes());
    out[56..60].copy_from_slice(&spec.sample_rate.hz().to_le_bytes());
    out[60..64].copy_from_slice(&spec.bit_order.bits_per_sample().to_le_bytes());
    out[64..72].copy_from_slice(&spec.sample_count_per_channel.to_le_bytes());
    out[72..76].copy_from_slice(&spec.block_size_per_channel.to_le_bytes());
    out[76..80].copy_from_slice(&0u32.to_le_bytes());

    out[80..84].copy_from_slice(&DATA_CHUNK_MAGIC);
    out[84..92].copy_from_slice(&spec.data_chunk_size.to_le_bytes());
    Ok(out)
}

pub fn build_dsf_summary(spec: &DsfChunkHeaderSpec) -> Result<DsfHeaderSummary, DsfHeaderError> {
    validate_dsf_spec(spec)?;
    let channels = u64::from(spec.channel_count);
    let block_size = u64::from(spec.block_size_per_channel);
    let stride = channels
        .checked_mul(block_size)
        .ok_or(DsfHeaderError::ArithmeticOverflow {
            context: "摘要声道块步长",
        })?;
    let blocks_per_channel = spec.sample_data_bytes / stride;
    let expected_data_bytes = compute_expected_data_bytes(
        spec.sample_count_per_channel,
        spec.channel_count,
        spec.block_size_per_channel,
    )?;
    let used_bytes_per_channel = spec.sample_count_per_channel.div_ceil(8);
    let allocated_bytes_per_channel =
        blocks_per_channel
            .checked_mul(block_size)
            .ok_or(DsfHeaderError::ArithmeticOverflow {
                context: "每声道分配字节数",
            })?;
    let padding_bytes_per_channel = allocated_bytes_per_channel
        .checked_sub(used_bytes_per_channel)
        .ok_or(DsfHeaderError::ArithmeticOverflow {
            context: "每声道填充字节数",
        })?;

    let rate = u128::from(spec.sample_rate.hz());
    let micros = u128::from(spec.sample_count_per_channel)
        .checked_mul(1_000_000u128)
        .map(|v| v / rate)
        .ok_or(DsfHeaderError::ArithmeticOverflow {
            context: "微秒时长计算",
        })?;
    let duration_micros =
        u64::try_from(micros).map_err(|_| DsfHeaderError::ArithmeticOverflow {
            context: "微秒时长转换",
        })?;

    let has_metadata = spec.metadata_offset != 0;
    let declared_metadata_span = if has_metadata {
        spec.total_file_size - spec.metadata_offset
    } else {
        0
    };

    let mut chunk_layout = BTreeMap::new();
    chunk_layout.insert(
        DsfChunkId::Dsd.key().to_string(),
        DsfChunkLayout {
            offset: 0,
            total_size: DSD_CHUNK_SIZE,
            payload_size: 16,
        },
    );
    chunk_layout.insert(
        DsfChunkId::Fmt.key().to_string(),
        DsfChunkLayout {
            offset: DSD_CHUNK_SIZE,
            total_size: FMT_CHUNK_SIZE,
            payload_size: 40,
        },
    );
    chunk_layout.insert(
        DsfChunkId::Data.key().to_string(),
        DsfChunkLayout {
            offset: DSD_CHUNK_SIZE + FMT_CHUNK_SIZE,
            total_size: spec.data_chunk_size,
            payload_size: spec.sample_data_bytes,
        },
    );

    let mut validation_tags = BTreeSet::new();
    validation_tags.insert("块尺寸已校验".to_string());
    validation_tags.insert("块对齐已校验".to_string());
    if has_metadata {
        validation_tags.insert("含元数据指针".to_string());
    } else {
        validation_tags.insert("无元数据指针".to_string());
    }
    if padding_bytes_per_channel > 0 {
        validation_tags.insert("含尾块填充".to_string());
    }

    Ok(DsfHeaderSummary {
        duration_micros,
        blocks_per_channel,
        expected_data_bytes,
        padding_bytes_per_channel,
        has_metadata,
        declared_metadata_span,
        chunk_layout,
        validation_tags,
    })
}

fn read_magic(bytes: &[u8], offset: usize) -> Result<[u8; 4], DsfHeaderError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(DsfHeaderError::BufferTooShort {
            actual: bytes.len(),
            expected: offset + 4,
        })?;
    let mut out = [0u8; 4];
    out.copy_from_slice(slice);
    Ok(out)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DsfHeaderError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(DsfHeaderError::BufferTooShort {
            actual: bytes.len(),
            expected: offset + 4,
        })?;
    let mut buf = [0u8; 4];
    buf.copy_from_slice(slice);
    Ok(u32::from_le_bytes(buf))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, DsfHeaderError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(DsfHeaderError::BufferTooShort {
            actual: bytes.len(),
            expected: offset + 8,
        })?;
    let mut buf = [0u8; 8];
    buf.copy_from_slice(slice);
    Ok(u64::from_le_bytes(buf))
}

#[cfg(test)]
mod tests;
