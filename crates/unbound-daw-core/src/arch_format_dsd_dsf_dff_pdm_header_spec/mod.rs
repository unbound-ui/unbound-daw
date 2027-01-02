use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DSF_MAGIC: &[u8; 4] = b"DSD ";
const DSF_FMT_MAGIC: &[u8; 4] = b"fmt ";
const DSF_DATA_MAGIC: &[u8; 4] = b"data";
const DFF_FRM8_MAGIC: &[u8; 4] = b"FRM8";
const DFF_FORM_DSD: &[u8; 4] = b"DSD ";
const DFF_FVER_MAGIC: &[u8; 4] = b"FVER";
const DFF_PROP_MAGIC: &[u8; 4] = b"PROP";
const DFF_SND_MAGIC: &[u8; 4] = b"SND ";
const DFF_FS_MAGIC: &[u8; 4] = b"FS  ";
const DFF_CHNL_MAGIC: &[u8; 4] = b"CHNL";
const DFF_CMPR_MAGIC: &[u8; 4] = b"CMPR";
const DFF_CMPR_DSD: &[u8; 4] = b"DSD ";
const DFF_ID3_MAGIC: &[u8; 4] = b"ID3 ";
const ID3_MAGIC: &[u8; 3] = b"ID3";

const DSF_HEADER_CHUNK_SIZE: u64 = 28;
const DSF_FMT_CHUNK_SIZE: u64 = 52;
const DSF_DATA_HEADER_SIZE: u64 = 12;
const DSF_MIN_TOTAL_HEADER_SIZE: usize = 92;
const DSF_DEFAULT_BLOCK_SIZE: u32 = 4096;
const DSF_SUPPORTED_VERSION: u32 = 1;
const DSF_SUPPORTED_FORMAT_ID: u32 = 0;

const DFF_FRM8_HEADER_SIZE: usize = 16;
const DFF_CHUNK_HEADER_SIZE: usize = 12;
const ID3_HEADER_SIZE: usize = 10;

const BASE_RATE_44100: u32 = 44_100;
const BASE_RATE_48000: u32 = 48_000;
const MAX_SYNCSAFE_U32: u32 = 0x0FFF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdContainerFormat {
    Dsf,
    Dff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdBaseRateFamily {
    Family44100,
    Family48000,
}

impl DsdBaseRateFamily {
    pub fn base_hz(self) -> u32 {
        match self {
            Self::Family44100 => BASE_RATE_44100,
            Self::Family48000 => BASE_RATE_48000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdRateTier {
    Dsd64,
    Dsd128,
    Dsd256,
}

impl DsdRateTier {
    pub fn multiplier(self) -> u32 {
        match self {
            Self::Dsd64 => 64,
            Self::Dsd128 => 128,
            Self::Dsd256 => 256,
        }
    }

    pub fn rate_hz(self, base_family: DsdBaseRateFamily) -> u32 {
        base_family.base_hz().saturating_mul(self.multiplier())
    }

    pub fn from_sample_rate(sample_rate_hz: u32) -> Option<(Self, DsdBaseRateFamily)> {
        match sample_rate_hz {
            2_822_400 => Some((Self::Dsd64, DsdBaseRateFamily::Family44100)),
            5_644_800 => Some((Self::Dsd128, DsdBaseRateFamily::Family44100)),
            11_289_600 => Some((Self::Dsd256, DsdBaseRateFamily::Family44100)),
            3_072_000 => Some((Self::Dsd64, DsdBaseRateFamily::Family48000)),
            6_144_000 => Some((Self::Dsd128, DsdBaseRateFamily::Family48000)),
            12_288_000 => Some((Self::Dsd256, DsdBaseRateFamily::Family48000)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdBitOrder {
    LsbFirst,
    MsbFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdChannelLayout {
    Mono,
    Stereo,
    ThreeChannel,
    Quad,
    Surround4,
    FiveChannel,
    Surround51,
}

impl DsdChannelLayout {
    pub fn from_dsf_type(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Mono),
            2 => Some(Self::Stereo),
            3 => Some(Self::ThreeChannel),
            4 => Some(Self::Quad),
            5 => Some(Self::Surround4),
            6 => Some(Self::FiveChannel),
            7 => Some(Self::Surround51),
            _ => None,
        }
    }

    pub fn channel_count(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::ThreeChannel => 3,
            Self::Quad | Self::Surround4 => 4,
            Self::FiveChannel => 5,
            Self::Surround51 => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsdInterleaveMode {
    BlockPerChannel { block_size_bytes: u32 },
    ByteInterleaved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DsdValidationError {
    BufferTooShort {
        required: usize,
        actual: usize,
    },
    InvalidMagic {
        required: &'static str,
    },
    InvalidChunkSize {
        chunk: &'static str,
        declared: u64,
        min_required: u64,
    },
    SizeOverflow,
    FileSizeMismatch {
        declared: u64,
        actual: u64,
    },
    UnsupportedFormatVersion {
        version: u32,
    },
    UnsupportedFormatId {
        format_id: u32,
    },
    UnsupportedBitsPerSample {
        bits: u32,
    },
    UnsupportedSampleRate {
        rate_hz: u32,
    },
    InvalidChannelLayout {
        channel_type: u32,
        channel_count: u32,
    },
    InvalidChannelCount {
        channel_count: u32,
    },
    InvalidBlockSize {
        block_size: u32,
    },
    DataSizeMisaligned {
        data_bytes: u64,
        alignment: u64,
    },
    SampleCountOutOfRange {
        declared_samples: u64,
        max_capacity_samples: u64,
    },
    InvalidMetadataOffset {
        offset: u64,
        data_end: u64,
        file_size: u64,
    },
    InvalidId3v2Header,
    InvalidId3v2Version {
        major: u8,
        revision: u8,
    },
    InvalidId3v2SyncsafeSize,
    Id3v2TailSizeMismatch {
        declared_total: u64,
        remaining: u64,
    },
    UnsupportedDffFormType,
    MissingDffChunk {
        chunk: &'static str,
    },
    DuplicateDffChunk {
        chunk: &'static str,
    },
    InvalidDffCompression,
    ExtraTrailingBytes {
        bytes: u64,
    },
}

impl fmt::Display for DsdValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { required, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：至少需要 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMagic { required } => {
                write!(f, "文件头标识无效：期望 {required}")
            }
            Self::InvalidChunkSize {
                chunk,
                declared,
                min_required,
            } => {
                write!(
                    f,
                    "块 {chunk} 大小无效：声明 {declared} 字节，期望至少 {min_required} 字节"
                )
            }
            Self::SizeOverflow => write!(f, "计算块偏移或数据长度时发生整数溢出"),
            Self::FileSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "文件总长度不匹配：头部声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::UnsupportedFormatVersion { version } => {
                write!(f, "不支持的格式版本：{version}")
            }
            Self::UnsupportedFormatId { format_id } => {
                write!(f, "不支持的 DSD 格式标识：{format_id}")
            }
            Self::UnsupportedBitsPerSample { bits } => {
                write!(f, "不支持的位宽：{bits} 位，仅支持 1 位或 8 位打包标记")
            }
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(
                    f,
                    "不支持的 DSD 采样率：{rate_hz} Hz，仅支持 DSD64/128/256 倍频"
                )
            }
            Self::InvalidChannelLayout {
                channel_type,
                channel_count,
            } => {
                write!(
                    f,
                    "声道布局与声道数不一致：类型 {channel_type}，声道数 {channel_count}"
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "无效的声道数量：{channel_count}")
            }
            Self::InvalidBlockSize { block_size } => {
                write!(
                    f,
                    "无效的声道交错块大小：{block_size} 字节，DSF 标准要求为 4096 字节"
                )
            }
            Self::DataSizeMisaligned {
                data_bytes,
                alignment,
            } => {
                write!(
                    f,
                    "音频数据长度 {data_bytes} 字节未按交错对齐粒度 {alignment} 字节对齐"
                )
            }
            Self::SampleCountOutOfRange {
                declared_samples,
                max_capacity_samples,
            } => {
                write!(
                    f,
                    "每声道采样数 {declared_samples} 超出数据块容量上限 {max_capacity_samples}"
                )
            }
            Self::InvalidMetadataOffset {
                offset,
                data_end,
                file_size,
            } => {
                write!(
                    f,
                    "ID3v2 元数据偏移 {offset} 无效：必须位于 [{data_end}, {file_size}) 范围内"
                )
            }
            Self::InvalidId3v2Header => write!(f, "ID3v2 尾部标签头标识无效，期望 ID3"),
            Self::InvalidId3v2Version { major, revision } => {
                write!(f, "不支持的 ID3v2 版本：v2.{major}.{revision}")
            }
            Self::InvalidId3v2SyncsafeSize => {
                write!(f, "ID3v2 syncsafe 长度字段包含非法高位标志")
            }
            Self::Id3v2TailSizeMismatch {
                declared_total,
                remaining,
            } => {
                write!(
                    f,
                    "ID3v2 尾部标签声明总长 {declared_total} 字节超过剩余可用字节 {remaining}"
                )
            }
            Self::UnsupportedDffFormType => write!(f, "DFF 表单类型无效：期望 DSD "),
            Self::MissingDffChunk { chunk } => write!(f, "DFF 缺少必需块：{chunk}"),
            Self::DuplicateDffChunk { chunk } => write!(f, "DFF 存在重复块：{chunk}"),
            Self::InvalidDffCompression => {
                write!(f, "不支持的 DFF 压缩编码，仅支持未压缩 DSD ")
            }
            Self::ExtraTrailingBytes { bytes } => {
                write!(f, "数据区末尾存在未声明的冗余字节：{bytes} 字节")
            }
        }
    }
}

impl Error for DsdValidationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id3v2TailInfo {
    pub offset: u64,
    pub major_version: u8,
    pub revision: u8,
    pub flags: u8,
    pub tag_payload_size: u32,
    pub total_size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DsfHeaderSpec {
    pub total_file_size: u64,
    pub metadata_offset: u64,
    pub format_version: u32,
    pub format_id: u32,
    pub channel_layout: DsdChannelLayout,
    pub channel_count: u32,
    pub sample_rate_hz: u32,
    pub rate_tier: DsdRateTier,
    pub base_family: DsdBaseRateFamily,
    pub bits_per_sample: u32,
    pub bit_order: DsdBitOrder,
    pub sample_count_per_channel: u64,
    pub block_size_per_channel: u32,
    pub data_offset: u64,
    pub data_payload_size: u64,
    pub interleave_mode: DsdInterleaveMode,
    pub duration_micros: u64,
    pub id3v2_tail: Option<Id3v2TailInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DffHeaderSpec {
    pub total_file_size: u64,
    pub format_version: u32,
    pub sample_rate_hz: u32,
    pub rate_tier: DsdRateTier,
    pub base_family: DsdBaseRateFamily,
    pub channel_count: u32,
    pub bit_order: DsdBitOrder,
    pub data_offset: u64,
    pub data_payload_size: u64,
    pub sample_count_per_channel: u64,
    pub interleave_mode: DsdInterleaveMode,
    pub duration_micros: u64,
    pub id3v2_tail: Option<Id3v2TailInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsdHeaderReport {
    Dsf(DsfHeaderSpec),
    Dff(DffHeaderSpec),
}

impl DsdHeaderReport {
    pub fn format(self) -> DsdContainerFormat {
        match self {
            Self::Dsf(_) => DsdContainerFormat::Dsf,
            Self::Dff(_) => DsdContainerFormat::Dff,
        }
    }

    pub fn rate_tier(self) -> DsdRateTier {
        match self {
            Self::Dsf(spec) => spec.rate_tier,
            Self::Dff(spec) => spec.rate_tier,
        }
    }

    pub fn sample_rate_hz(self) -> u32 {
        match self {
            Self::Dsf(spec) => spec.sample_rate_hz,
            Self::Dff(spec) => spec.sample_rate_hz,
        }
    }

    pub fn channel_count(self) -> u32 {
        match self {
            Self::Dsf(spec) => spec.channel_count,
            Self::Dff(spec) => spec.channel_count,
        }
    }

    pub fn bit_order(self) -> DsdBitOrder {
        match self {
            Self::Dsf(spec) => spec.bit_order,
            Self::Dff(spec) => spec.bit_order,
        }
    }

    pub fn data_payload_size(self) -> u64 {
        match self {
            Self::Dsf(spec) => spec.data_payload_size,
            Self::Dff(spec) => spec.data_payload_size,
        }
    }

    pub fn duration_micros(self) -> u64 {
        match self {
            Self::Dsf(spec) => spec.duration_micros,
            Self::Dff(spec) => spec.duration_micros,
        }
    }

    pub fn id3v2_tail(self) -> Option<Id3v2TailInfo> {
        match self {
            Self::Dsf(spec) => spec.id3v2_tail,
            Self::Dff(spec) => spec.id3v2_tail,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DsdChannelBlockPlan {
    pub format: DsdContainerFormat,
    pub channel_count: u32,
    pub block_size_per_channel: u32,
    pub frame_stride_bytes: u64,
    pub frame_count: u64,
    pub bytes_per_channel: u64,
    pub samples_per_channel_capacity: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DsdRateSummary {
    pub total_files: usize,
    pub files_with_id3v2: usize,
    pub tier_counts: BTreeMap<DsdRateTier, usize>,
    pub containers_seen: BTreeSet<DsdContainerFormat>,
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, DsdValidationError> {
    let end = offset
        .checked_add(2)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })?;
    let mut arr = [0u8; 2];
    arr.copy_from_slice(slice);
    Ok(u16::from_be_bytes(arr))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DsdValidationError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })?;
    let mut arr = [0u8; 4];
    arr.copy_from_slice(slice);
    Ok(u32::from_le_bytes(arr))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, DsdValidationError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })?;
    let mut arr = [0u8; 4];
    arr.copy_from_slice(slice);
    Ok(u32::from_be_bytes(arr))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, DsdValidationError> {
    let end = offset
        .checked_add(8)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })?;
    let mut arr = [0u8; 8];
    arr.copy_from_slice(slice);
    Ok(u64::from_le_bytes(arr))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Result<u64, DsdValidationError> {
    let end = offset
        .checked_add(8)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })?;
    let mut arr = [0u8; 8];
    arr.copy_from_slice(slice);
    Ok(u64::from_be_bytes(arr))
}

fn read_magic(bytes: &[u8], offset: usize) -> Result<&[u8], DsdValidationError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsdValidationError::SizeOverflow)?;
    bytes
        .get(offset..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })
}

fn compute_duration_micros(sample_count_per_channel: u64, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let numerator = u128::from(sample_count_per_channel).saturating_mul(1_000_000u128);
    let result = numerator / u128::from(sample_rate_hz);
    match u64::try_from(result) {
        Ok(value) => value,
        Err(_) => u64::MAX,
    }
}

pub fn decode_syncsafe_u32(bytes: [u8; 4]) -> Result<u32, DsdValidationError> {
    if bytes.iter().any(|b| (b & 0x80) != 0) {
        return Err(DsdValidationError::InvalidId3v2SyncsafeSize);
    }
    let v = (u32::from(bytes[0]) << 21)
        | (u32::from(bytes[1]) << 14)
        | (u32::from(bytes[2]) << 7)
        | u32::from(bytes[3]);
    Ok(v)
}

pub fn encode_syncsafe_u32(value: u32) -> Result<[u8; 4], DsdValidationError> {
    if value > MAX_SYNCSAFE_U32 {
        return Err(DsdValidationError::InvalidId3v2SyncsafeSize);
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn validate_id3v2_tail(bytes: &[u8], offset: u64) -> Result<Id3v2TailInfo, DsdValidationError> {
    let start = usize::try_from(offset).map_err(|_| DsdValidationError::SizeOverflow)?;
    let end = start
        .checked_add(ID3_HEADER_SIZE)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let header = bytes
        .get(start..end)
        .ok_or(DsdValidationError::BufferTooShort {
            required: end,
            actual: bytes.len(),
        })?;
    if &header[0..3] != ID3_MAGIC {
        return Err(DsdValidationError::InvalidId3v2Header);
    }
    let major_version = header[3];
    let revision = header[4];
    if !matches!(major_version, 2..=4) || revision == 0xFF {
        return Err(DsdValidationError::InvalidId3v2Version {
            major: major_version,
            revision,
        });
    }
    let flags = header[5];
    let syncsafe = [header[6], header[7], header[8], header[9]];
    let tag_payload_size = decode_syncsafe_u32(syncsafe)?;
    let footer_bytes = if major_version == 4 && (flags & 0x10) != 0 {
        10u64
    } else {
        0u64
    };
    let total_size = (ID3_HEADER_SIZE as u64)
        .checked_add(u64::from(tag_payload_size))
        .and_then(|v| v.checked_add(footer_bytes))
        .ok_or(DsdValidationError::SizeOverflow)?;
    let remaining = (bytes.len() as u64)
        .checked_sub(offset)
        .ok_or(DsdValidationError::SizeOverflow)?;
    if total_size > remaining {
        return Err(DsdValidationError::Id3v2TailSizeMismatch {
            declared_total: total_size,
            remaining,
        });
    }
    Ok(Id3v2TailInfo {
        offset,
        major_version,
        revision,
        flags,
        tag_payload_size,
        total_size,
    })
}

pub fn plan_channel_blocks(
    format: DsdContainerFormat,
    channel_count: u32,
    data_payload_size: u64,
    block_size_per_channel: u32,
) -> Result<DsdChannelBlockPlan, DsdValidationError> {
    if channel_count == 0 {
        return Err(DsdValidationError::InvalidChannelCount { channel_count });
    }
    let effective_block = match format {
        DsdContainerFormat::Dsf => {
            if block_size_per_channel != DSF_DEFAULT_BLOCK_SIZE {
                return Err(DsdValidationError::InvalidBlockSize {
                    block_size: block_size_per_channel,
                });
            }
            block_size_per_channel
        }
        DsdContainerFormat::Dff => {
            if block_size_per_channel != 1 {
                return Err(DsdValidationError::InvalidBlockSize {
                    block_size: block_size_per_channel,
                });
            }
            1
        }
    };
    let frame_stride_bytes = u64::from(channel_count)
        .checked_mul(u64::from(effective_block))
        .ok_or(DsdValidationError::SizeOverflow)?;
    if frame_stride_bytes == 0 || data_payload_size % frame_stride_bytes != 0 {
        return Err(DsdValidationError::DataSizeMisaligned {
            data_bytes: data_payload_size,
            alignment: frame_stride_bytes,
        });
    }
    let frame_count = data_payload_size / frame_stride_bytes;
    let bytes_per_channel = frame_count
        .checked_mul(u64::from(effective_block))
        .ok_or(DsdValidationError::SizeOverflow)?;
    let samples_per_channel_capacity = bytes_per_channel
        .checked_mul(8)
        .ok_or(DsdValidationError::SizeOverflow)?;
    Ok(DsdChannelBlockPlan {
        format,
        channel_count,
        block_size_per_channel: effective_block,
        frame_stride_bytes,
        frame_count,
        bytes_per_channel,
        samples_per_channel_capacity,
    })
}

pub fn parse_dsf_header(bytes: &[u8]) -> Result<DsfHeaderSpec, DsdValidationError> {
    if bytes.len() < DSF_MIN_TOTAL_HEADER_SIZE {
        return Err(DsdValidationError::BufferTooShort {
            required: DSF_MIN_TOTAL_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    if read_magic(bytes, 0)? != DSF_MAGIC {
        return Err(DsdValidationError::InvalidMagic { required: "DSD " });
    }
    let dsd_chunk_size = read_u64_le(bytes, 4)?;
    if dsd_chunk_size != DSF_HEADER_CHUNK_SIZE {
        return Err(DsdValidationError::InvalidChunkSize {
            chunk: "DSD ",
            declared: dsd_chunk_size,
            min_required: DSF_HEADER_CHUNK_SIZE,
        });
    }
    let total_file_size = read_u64_le(bytes, 12)?;
    let actual_len = bytes.len() as u64;
    if total_file_size != actual_len {
        return Err(DsdValidationError::FileSizeMismatch {
            declared: total_file_size,
            actual: actual_len,
        });
    }
    let metadata_offset = read_u64_le(bytes, 20)?;

    if read_magic(bytes, 28)? != DSF_FMT_MAGIC {
        return Err(DsdValidationError::InvalidMagic { required: "fmt " });
    }
    let fmt_chunk_size = read_u64_le(bytes, 32)?;
    if fmt_chunk_size != DSF_FMT_CHUNK_SIZE {
        return Err(DsdValidationError::InvalidChunkSize {
            chunk: "fmt ",
            declared: fmt_chunk_size,
            min_required: DSF_FMT_CHUNK_SIZE,
        });
    }
    let format_version = read_u32_le(bytes, 40)?;
    if format_version != DSF_SUPPORTED_VERSION {
        return Err(DsdValidationError::UnsupportedFormatVersion {
            version: format_version,
        });
    }
    let format_id = read_u32_le(bytes, 44)?;
    if format_id != DSF_SUPPORTED_FORMAT_ID {
        return Err(DsdValidationError::UnsupportedFormatId { format_id });
    }
    let channel_type = read_u32_le(bytes, 48)?;
    let channel_count = read_u32_le(bytes, 52)?;
    let channel_layout = DsdChannelLayout::from_dsf_type(channel_type).ok_or(
        DsdValidationError::InvalidChannelLayout {
            channel_type,
            channel_count,
        },
    )?;
    if channel_layout.channel_count() != channel_count {
        return Err(DsdValidationError::InvalidChannelLayout {
            channel_type,
            channel_count,
        });
    }
    let sample_rate_hz = read_u32_le(bytes, 56)?;
    let (rate_tier, base_family) = DsdRateTier::from_sample_rate(sample_rate_hz).ok_or(
        DsdValidationError::UnsupportedSampleRate {
            rate_hz: sample_rate_hz,
        },
    )?;
    let bits_per_sample = read_u32_le(bytes, 60)?;
    let bit_order = match bits_per_sample {
        1 => DsdBitOrder::LsbFirst,
        8 => DsdBitOrder::MsbFirst,
        _ => {
            return Err(DsdValidationError::UnsupportedBitsPerSample {
                bits: bits_per_sample,
            });
        }
    };
    let sample_count_per_channel = read_u64_le(bytes, 64)?;
    let block_size_per_channel = read_u32_le(bytes, 72)?;
    if block_size_per_channel != DSF_DEFAULT_BLOCK_SIZE {
        return Err(DsdValidationError::InvalidBlockSize {
            block_size: block_size_per_channel,
        });
    }

    if read_magic(bytes, 80)? != DSF_DATA_MAGIC {
        return Err(DsdValidationError::InvalidMagic { required: "data" });
    }
    let data_chunk_size = read_u64_le(bytes, 84)?;
    if data_chunk_size < DSF_DATA_HEADER_SIZE {
        return Err(DsdValidationError::InvalidChunkSize {
            chunk: "data",
            declared: data_chunk_size,
            min_required: DSF_DATA_HEADER_SIZE,
        });
    }
    let data_payload_size = data_chunk_size
        .checked_sub(DSF_DATA_HEADER_SIZE)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let data_offset = DSF_MIN_TOTAL_HEADER_SIZE as u64;
    let data_end = data_offset
        .checked_add(data_payload_size)
        .ok_or(DsdValidationError::SizeOverflow)?;
    if data_end > total_file_size {
        return Err(DsdValidationError::FileSizeMismatch {
            declared: data_end,
            actual: total_file_size,
        });
    }

    let plan = plan_channel_blocks(
        DsdContainerFormat::Dsf,
        channel_count,
        data_payload_size,
        block_size_per_channel,
    )?;
    if sample_count_per_channel > plan.samples_per_channel_capacity {
        return Err(DsdValidationError::SampleCountOutOfRange {
            declared_samples: sample_count_per_channel,
            max_capacity_samples: plan.samples_per_channel_capacity,
        });
    }

    let id3v2_tail = if metadata_offset == 0 {
        if data_end < total_file_size {
            return Err(DsdValidationError::ExtraTrailingBytes {
                bytes: total_file_size - data_end,
            });
        }
        None
    } else {
        if metadata_offset < data_end || metadata_offset >= total_file_size {
            return Err(DsdValidationError::InvalidMetadataOffset {
                offset: metadata_offset,
                data_end,
                file_size: total_file_size,
            });
        }
        let info = validate_id3v2_tail(bytes, metadata_offset)?;
        let tail_end = metadata_offset
            .checked_add(info.total_size)
            .ok_or(DsdValidationError::SizeOverflow)?;
        if tail_end < total_file_size {
            return Err(DsdValidationError::ExtraTrailingBytes {
                bytes: total_file_size - tail_end,
            });
        }
        Some(info)
    };

    let duration_micros = compute_duration_micros(sample_count_per_channel, sample_rate_hz);
    Ok(DsfHeaderSpec {
        total_file_size,
        metadata_offset,
        format_version,
        format_id,
        channel_layout,
        channel_count,
        sample_rate_hz,
        rate_tier,
        base_family,
        bits_per_sample,
        bit_order,
        sample_count_per_channel,
        block_size_per_channel,
        data_offset,
        data_payload_size,
        interleave_mode: DsdInterleaveMode::BlockPerChannel {
            block_size_bytes: block_size_per_channel,
        },
        duration_micros,
        id3v2_tail,
    })
}

pub fn parse_dff_header(bytes: &[u8]) -> Result<DffHeaderSpec, DsdValidationError> {
    if bytes.len() < DFF_FRM8_HEADER_SIZE {
        return Err(DsdValidationError::BufferTooShort {
            required: DFF_FRM8_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    if read_magic(bytes, 0)? != DFF_FRM8_MAGIC {
        return Err(DsdValidationError::InvalidMagic { required: "FRM8" });
    }
    let frm8_payload_size = read_u64_be(bytes, 4)?;
    if frm8_payload_size < 4 {
        return Err(DsdValidationError::InvalidChunkSize {
            chunk: "FRM8",
            declared: frm8_payload_size,
            min_required: 4,
        });
    }
    let total_file_size = 12u64
        .checked_add(frm8_payload_size)
        .ok_or(DsdValidationError::SizeOverflow)?;
    let actual_len = bytes.len() as u64;
    if total_file_size != actual_len {
        return Err(DsdValidationError::FileSizeMismatch {
            declared: total_file_size,
            actual: actual_len,
        });
    }
    if read_magic(bytes, 12)? != DFF_FORM_DSD {
        return Err(DsdValidationError::UnsupportedDffFormType);
    }

    let mut cursor = DFF_FRM8_HEADER_SIZE;
    let end_limit = bytes.len();
    let mut format_version: Option<u32> = None;
    let mut sample_rate_hz: Option<u32> = None;
    let mut channel_count: Option<u32> = None;
    let mut has_cmpr_dsd = false;
    let mut data_span: Option<(u64, u64)> = None;
    let mut id3v2_tail: Option<Id3v2TailInfo> = None;

    while cursor < end_limit {
        let header_end = cursor
            .checked_add(DFF_CHUNK_HEADER_SIZE)
            .ok_or(DsdValidationError::SizeOverflow)?;
        if header_end > end_limit {
            return Err(DsdValidationError::BufferTooShort {
                required: header_end,
                actual: end_limit,
            });
        }
        let chunk_id = read_magic(bytes, cursor)?;
        let chunk_size = read_u64_be(bytes, cursor + 4)?;
        let payload_start = header_end;
        let payload_size_usize =
            usize::try_from(chunk_size).map_err(|_| DsdValidationError::SizeOverflow)?;
        let payload_end = payload_start
            .checked_add(payload_size_usize)
            .ok_or(DsdValidationError::SizeOverflow)?;
        if payload_end > end_limit {
            return Err(DsdValidationError::InvalidChunkSize {
                chunk: "DFF",
                declared: chunk_size,
                min_required: 0,
            });
        }

        if chunk_id == DFF_FVER_MAGIC {
            if format_version.is_some() {
                return Err(DsdValidationError::DuplicateDffChunk { chunk: "FVER" });
            }
            if chunk_size < 4 {
                return Err(DsdValidationError::InvalidChunkSize {
                    chunk: "FVER",
                    declared: chunk_size,
                    min_required: 4,
                });
            }
            format_version = Some(read_u32_be(bytes, payload_start)?);
        } else if chunk_id == DFF_PROP_MAGIC {
            if chunk_size < 4 {
                return Err(DsdValidationError::InvalidChunkSize {
                    chunk: "PROP",
                    declared: chunk_size,
                    min_required: 4,
                });
            }
            if read_magic(bytes, payload_start)? != DFF_SND_MAGIC {
                return Err(DsdValidationError::InvalidMagic { required: "SND " });
            }
            let mut sub = payload_start
                .checked_add(4)
                .ok_or(DsdValidationError::SizeOverflow)?;
            while sub < payload_end {
                let sub_hdr_end = sub
                    .checked_add(DFF_CHUNK_HEADER_SIZE)
                    .ok_or(DsdValidationError::SizeOverflow)?;
                if sub_hdr_end > payload_end {
                    return Err(DsdValidationError::BufferTooShort {
                        required: sub_hdr_end,
                        actual: payload_end,
                    });
                }
                let sub_id = read_magic(bytes, sub)?;
                let sub_size = read_u64_be(bytes, sub + 4)?;
                let sub_size_usize =
                    usize::try_from(sub_size).map_err(|_| DsdValidationError::SizeOverflow)?;
                let sub_end = sub_hdr_end
                    .checked_add(sub_size_usize)
                    .ok_or(DsdValidationError::SizeOverflow)?;
                if sub_end > payload_end {
                    return Err(DsdValidationError::InvalidChunkSize {
                        chunk: "PROP",
                        declared: sub_size,
                        min_required: 0,
                    });
                }
                if sub_id == DFF_FS_MAGIC {
                    if sub_size < 4 {
                        return Err(DsdValidationError::InvalidChunkSize {
                            chunk: "FS  ",
                            declared: sub_size,
                            min_required: 4,
                        });
                    }
                    sample_rate_hz = Some(read_u32_be(bytes, sub_hdr_end)?);
                } else if sub_id == DFF_CHNL_MAGIC {
                    if sub_size < 2 {
                        return Err(DsdValidationError::InvalidChunkSize {
                            chunk: "CHNL",
                            declared: sub_size,
                            min_required: 2,
                        });
                    }
                    let count = u32::from(read_u16_be(bytes, sub_hdr_end)?);
                    channel_count = Some(count);
                } else if sub_id == DFF_CMPR_MAGIC {
                    if sub_size < 4 {
                        return Err(DsdValidationError::InvalidChunkSize {
                            chunk: "CMPR",
                            declared: sub_size,
                            min_required: 4,
                        });
                    }
                    if read_magic(bytes, sub_hdr_end)? != DFF_CMPR_DSD {
                        return Err(DsdValidationError::InvalidDffCompression);
                    }
                    has_cmpr_dsd = true;
                }
                let padded_sub_end = if sub_size % 2 == 1 && sub_end < payload_end {
                    sub_end + 1
                } else {
                    sub_end
                };
                sub = padded_sub_end;
            }
        } else if chunk_id == DFF_FORM_DSD {
            if data_span.is_some() {
                return Err(DsdValidationError::DuplicateDffChunk { chunk: "DSD " });
            }
            data_span = Some((payload_start as u64, chunk_size));
        } else if chunk_id == DFF_ID3_MAGIC {
            if id3v2_tail.is_some() {
                return Err(DsdValidationError::DuplicateDffChunk { chunk: "ID3 " });
            }
            let info = validate_id3v2_tail(bytes, payload_start as u64)?;
            if info.total_size != chunk_size {
                return Err(DsdValidationError::Id3v2TailSizeMismatch {
                    declared_total: info.total_size,
                    remaining: chunk_size,
                });
            }
            id3v2_tail = Some(info);
        }

        let padded_end = if chunk_size % 2 == 1 && payload_end < end_limit {
            payload_end + 1
        } else {
            payload_end
        };
        cursor = padded_end;
    }

    let format_version =
        format_version.ok_or(DsdValidationError::MissingDffChunk { chunk: "FVER" })?;
    let sample_rate_hz =
        sample_rate_hz.ok_or(DsdValidationError::MissingDffChunk { chunk: "FS  " })?;
    let channel_count =
        channel_count.ok_or(DsdValidationError::MissingDffChunk { chunk: "CHNL" })?;
    if !has_cmpr_dsd {
        return Err(DsdValidationError::MissingDffChunk { chunk: "CMPR" });
    }
    let (data_offset, data_payload_size) =
        data_span.ok_or(DsdValidationError::MissingDffChunk { chunk: "DSD " })?;

    let (rate_tier, base_family) = DsdRateTier::from_sample_rate(sample_rate_hz).ok_or(
        DsdValidationError::UnsupportedSampleRate {
            rate_hz: sample_rate_hz,
        },
    )?;
    let plan = plan_channel_blocks(DsdContainerFormat::Dff, channel_count, data_payload_size, 1)?;
    let sample_count_per_channel = plan.samples_per_channel_capacity;
    let duration_micros = compute_duration_micros(sample_count_per_channel, sample_rate_hz);

    Ok(DffHeaderSpec {
        total_file_size,
        format_version,
        sample_rate_hz,
        rate_tier,
        base_family,
        channel_count,
        bit_order: DsdBitOrder::MsbFirst,
        data_offset,
        data_payload_size,
        sample_count_per_channel,
        interleave_mode: DsdInterleaveMode::ByteInterleaved,
        duration_micros,
        id3v2_tail,
    })
}

pub fn parse_dsd_header(bytes: &[u8]) -> Result<DsdHeaderReport, DsdValidationError> {
    let magic = read_magic(bytes, 0)?;
    if magic == DSF_MAGIC {
        Ok(DsdHeaderReport::Dsf(parse_dsf_header(bytes)?))
    } else if magic == DFF_FRM8_MAGIC {
        Ok(DsdHeaderReport::Dff(parse_dff_header(bytes)?))
    } else {
        Err(DsdValidationError::InvalidMagic {
            required: "DSD  或 FRM8",
        })
    }
}

pub fn summarize_reports(reports: &[DsdHeaderReport]) -> DsdRateSummary {
    let mut tier_counts: BTreeMap<DsdRateTier, usize> = BTreeMap::new();
    let mut containers_seen: BTreeSet<DsdContainerFormat> = BTreeSet::new();
    let mut files_with_id3v2 = 0usize;

    for report in reports {
        *tier_counts.entry(report.rate_tier()).or_insert(0) += 1;
        containers_seen.insert(report.format());
        if report.id3v2_tail().is_some() {
            files_with_id3v2 += 1;
        }
    }

    DsdRateSummary {
        total_files: reports.len(),
        files_with_id3v2,
        tier_counts,
        containers_seen,
    }
}

#[cfg(test)]
mod tests;
