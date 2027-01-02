use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DSF_DSD_CHUNK_SIZE: u64 = 28;
const DSF_FMT_CHUNK_SIZE: u64 = 52;
const DSF_DATA_HEADER_SIZE: u64 = 12;
const DSF_MIN_TOTAL_HEADER_SIZE: u64 =
    DSF_DSD_CHUNK_SIZE + DSF_FMT_CHUNK_SIZE + DSF_DATA_HEADER_SIZE;
const DSF_FORMAT_VERSION: u32 = 1;
const DSF_FORMAT_ID_RAW: u32 = 0;
const DSF_STANDARD_BLOCK_BYTES: u32 = 4096;
const DFF_FORM_HEADER_SIZE: u64 = 12;
const DFF_CHUNK_HEADER_SIZE: u64 = 12;
const DFF_MIN_MAJOR_VERSION: u32 = 0x0100_0000;
const DSD_BASE_44K1: u32 = 44_100;
const DSD_BASE_48K: u32 = 48_000;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const MAX_REASONABLE_CHANNELS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdContainerKind {
    Dsf,
    Dff,
}

impl DsdContainerKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dsf => "DSF",
            Self::Dff => "DFF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdBaseFamily {
    Family44k1,
    Family48k,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdRateTier {
    Dsd64,
    Dsd128,
    Dsd256,
    Dsd512,
    Dsd1024,
}

impl DsdRateTier {
    pub fn multiplier(self) -> u32 {
        match self {
            Self::Dsd64 => 64,
            Self::Dsd128 => 128,
            Self::Dsd256 => 256,
            Self::Dsd512 => 512,
            Self::Dsd1024 => 1024,
        }
    }

    pub fn from_sample_rate(sample_rate_hz: u32) -> Option<(Self, DsdBaseFamily)> {
        let tiers = [
            Self::Dsd64,
            Self::Dsd128,
            Self::Dsd256,
            Self::Dsd512,
            Self::Dsd1024,
        ];
        for tier in tiers {
            if tier.multiplier().checked_mul(DSD_BASE_44K1) == Some(sample_rate_hz) {
                return Some((tier, DsdBaseFamily::Family44k1));
            }
            if tier.multiplier().checked_mul(DSD_BASE_48K) == Some(sample_rate_hz) {
                return Some((tier, DsdBaseFamily::Family48k));
            }
        }
        None
    }

    pub fn expected_hz(self, family: DsdBaseFamily) -> u32 {
        let base = match family {
            DsdBaseFamily::Family44k1 => DSD_BASE_44K1,
            DsdBaseFamily::Family48k => DSD_BASE_48K,
        };
        self.multiplier().saturating_mul(base)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdBitOrder {
    LsbFirst,
    MsbFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdInterleaveMode {
    BlockPerChannel { block_bytes: u32 },
    ByteInterleaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdChannelRole {
    FrontCenter,
    FrontLeft,
    FrontRight,
    BackLeft,
    BackRight,
    LowFrequencyEffects,
    SurroundLeft,
    SurroundRight,
    MonoLeft,
    MonoRight,
}

impl DsdChannelRole {
    pub fn from_dff_tag(tag: [u8; 4]) -> Option<Self> {
        match &tag {
            b"C   " => Some(Self::FrontCenter),
            b"SLFT" => Some(Self::FrontLeft),
            b"SRGT" => Some(Self::FrontRight),
            b"LS  " => Some(Self::SurroundLeft),
            b"RS  " => Some(Self::SurroundRight),
            b"LFE " => Some(Self::LowFrequencyEffects),
            b"MLFT" => Some(Self::MonoLeft),
            b"MRGT" => Some(Self::MonoRight),
            _ => None,
        }
    }

    pub fn dff_tag(self) -> &'static [u8; 4] {
        match self {
            Self::FrontCenter => b"C   ",
            Self::FrontLeft => b"SLFT",
            Self::FrontRight => b"SRGT",
            Self::BackLeft => b"LS  ",
            Self::BackRight => b"RS  ",
            Self::LowFrequencyEffects => b"LFE ",
            Self::SurroundLeft => b"LS  ",
            Self::SurroundRight => b"RS  ",
            Self::MonoLeft => b"MLFT",
            Self::MonoRight => b"MRGT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdCompressionKind {
    UncompressedDsd,
    DstCompressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdErrorKind {
    TruncatedHeader,
    InvalidMagic,
    InvalidChunkSize,
    InvalidFormatVersion,
    InvalidFormatId,
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidChannelType,
    InvalidChannelCount,
    DuplicateChannelRole,
    UnknownChannelTag,
    InvalidBlockSize,
    InvalidReservedField,
    InvalidMetadataPointer,
    InvalidInterleaveAlignment,
    DuplicateChunk,
    MissingRequiredChunk,
    UnsupportedCompression,
    ArithmeticOverflow,
    SizeMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsdValidationError {
    pub kind: DsdErrorKind,
    pub byte_offset: u64,
    pub message: String,
}

impl DsdValidationError {
    pub fn new(kind: DsdErrorKind, byte_offset: u64, message: impl Into<String>) -> Self {
        Self {
            kind,
            byte_offset,
            message: message.into(),
        }
    }
}

impl fmt::Display for DsdValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "偏移 {}：{}", self.byte_offset, self.message)
    }
}

impl std::error::Error for DsdValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsdChunkSpan {
    pub tag: String,
    pub offset: u64,
    pub total_size: u64,
    pub payload_offset: u64,
    pub payload_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsdInterleavePlan {
    pub container: DsdContainerKind,
    pub channel_count: usize,
    pub sample_rate_hz: u32,
    pub rate_tier: DsdRateTier,
    pub base_family: DsdBaseFamily,
    pub interleave_mode: DsdInterleaveMode,
    pub bit_order: DsdBitOrder,
    pub sample_count_per_channel: u64,
    pub payload_bytes: u64,
    pub active_bytes_per_channel: u64,
    pub padding_bytes_per_channel: u64,
    pub block_count: u64,
    pub frame_block_bytes: u64,
    pub duration_nanos: u128,
    pub stream_bitrate_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfHeaderSpec {
    pub total_file_size: u64,
    pub metadata_pointer: u64,
    pub format_version: u32,
    pub format_id: u32,
    pub channel_type: u32,
    pub channel_count: u32,
    pub channels: Vec<DsdChannelRole>,
    pub sample_rate_hz: u32,
    pub rate_tier: DsdRateTier,
    pub base_family: DsdBaseFamily,
    pub bits_per_sample: u32,
    pub bit_order: DsdBitOrder,
    pub sample_count_per_channel: u64,
    pub block_size_per_channel: u32,
    pub data_chunk_size: u64,
    pub data_payload_bytes: u64,
    pub chunks: Vec<DsdChunkSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DffHeaderSpec {
    pub form_size: u64,
    pub format_version: u32,
    pub sample_rate_hz: u32,
    pub rate_tier: DsdRateTier,
    pub base_family: DsdBaseFamily,
    pub channel_count: u16,
    pub channels: Vec<DsdChannelRole>,
    pub compression: DsdCompressionKind,
    pub data_payload_bytes: u64,
    pub chunks: Vec<DsdChunkSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsdHeaderSummary {
    pub container: DsdContainerKind,
    pub sample_rate_hz: u32,
    pub rate_tier: DsdRateTier,
    pub base_family: DsdBaseFamily,
    pub channel_count: usize,
    pub channels: Vec<DsdChannelRole>,
    pub compression: DsdCompressionKind,
    pub interleave_mode: DsdInterleaveMode,
    pub bit_order: DsdBitOrder,
    pub data_payload_bytes: u64,
    pub chunks: Vec<DsdChunkSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsdChunkAuditReport {
    pub container: DsdContainerKind,
    pub seen_tags: BTreeSet<String>,
    pub bytes_by_tag: BTreeMap<String, u64>,
    pub total_indexed_bytes: u64,
    pub chunk_count: usize,
}

pub fn dsf_channel_layout(channel_type: u32) -> Option<Vec<DsdChannelRole>> {
    match channel_type {
        1 => Some(vec![DsdChannelRole::FrontCenter]),
        2 => Some(vec![DsdChannelRole::FrontLeft, DsdChannelRole::FrontRight]),
        3 => Some(vec![
            DsdChannelRole::FrontLeft,
            DsdChannelRole::FrontRight,
            DsdChannelRole::FrontCenter,
        ]),
        4 => Some(vec![
            DsdChannelRole::FrontLeft,
            DsdChannelRole::FrontRight,
            DsdChannelRole::BackLeft,
            DsdChannelRole::BackRight,
        ]),
        5 => Some(vec![
            DsdChannelRole::FrontLeft,
            DsdChannelRole::FrontRight,
            DsdChannelRole::FrontCenter,
            DsdChannelRole::LowFrequencyEffects,
        ]),
        6 => Some(vec![
            DsdChannelRole::FrontLeft,
            DsdChannelRole::FrontRight,
            DsdChannelRole::FrontCenter,
            DsdChannelRole::BackLeft,
            DsdChannelRole::BackRight,
        ]),
        7 => Some(vec![
            DsdChannelRole::FrontLeft,
            DsdChannelRole::FrontRight,
            DsdChannelRole::FrontCenter,
            DsdChannelRole::LowFrequencyEffects,
            DsdChannelRole::BackLeft,
            DsdChannelRole::BackRight,
        ]),
        _ => None,
    }
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, DsdValidationError> {
    let slice = bytes.get(offset..offset + 2).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            offset as u64,
            "头块长度不足，无法读取 16 位大端整数",
        )
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DsdValidationError> {
    let slice = bytes.get(offset..offset + 4).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            offset as u64,
            "头块长度不足，无法读取 32 位小端整数",
        )
    })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, DsdValidationError> {
    let slice = bytes.get(offset..offset + 4).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            offset as u64,
            "头块长度不足，无法读取 32 位大端整数",
        )
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, DsdValidationError> {
    let slice = bytes.get(offset..offset + 8).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            offset as u64,
            "头块长度不足，无法读取 64 位小端整数",
        )
    })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Result<u64, DsdValidationError> {
    let slice = bytes.get(offset..offset + 8).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            offset as u64,
            "头块长度不足，无法读取 64 位大端整数",
        )
    })?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_tag(bytes: &[u8], offset: usize) -> Result<[u8; 4], DsdValidationError> {
    let slice = bytes.get(offset..offset + 4).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            offset as u64,
            "头块长度不足，无法读取 4 字节块标识",
        )
    })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

fn tag_to_string(tag: [u8; 4]) -> String {
    String::from_utf8_lossy(&tag).into_owned()
}

pub fn parse_dsf_header(bytes: &[u8]) -> Result<DsfHeaderSpec, DsdValidationError> {
    if (bytes.len() as u64) < DSF_MIN_TOTAL_HEADER_SIZE {
        return Err(DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            0,
            format!(
                "DSF 头块总长度至少需要 {} 字节，当前仅 {} 字节",
                DSF_MIN_TOTAL_HEADER_SIZE,
                bytes.len()
            ),
        ));
    }

    let dsd_tag = read_tag(bytes, 0)?;
    if &dsd_tag != b"DSD " {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMagic,
            0,
            "DSF 起始块标识必须为 'DSD '",
        ));
    }

    let dsd_chunk_size = read_u64_le(bytes, 4)?;
    if dsd_chunk_size != DSF_DSD_CHUNK_SIZE {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChunkSize,
            4,
            format!(
                "DSF DSD 块长度必须为 {} 字节，当前为 {} 字节",
                DSF_DSD_CHUNK_SIZE, dsd_chunk_size
            ),
        ));
    }

    let total_file_size = read_u64_le(bytes, 12)?;
    if total_file_size < DSF_MIN_TOTAL_HEADER_SIZE {
        return Err(DsdValidationError::new(
            DsdErrorKind::SizeMismatch,
            12,
            format!(
                "DSF 文件总长度字段 {} 小于最小头块长度 {}",
                total_file_size, DSF_MIN_TOTAL_HEADER_SIZE
            ),
        ));
    }

    let metadata_pointer = read_u64_le(bytes, 20)?;
    if metadata_pointer != 0
        && (metadata_pointer < DSF_MIN_TOTAL_HEADER_SIZE || metadata_pointer >= total_file_size)
    {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMetadataPointer,
            20,
            format!(
                "DSF 元数据指针 {} 越界（须为 0 或位于 [{}, {})）",
                metadata_pointer, DSF_MIN_TOTAL_HEADER_SIZE, total_file_size
            ),
        ));
    }

    let fmt_tag = read_tag(bytes, 28)?;
    if &fmt_tag != b"fmt " {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMagic,
            28,
            "DSF 格式块标识必须为 'fmt '",
        ));
    }

    let fmt_chunk_size = read_u64_le(bytes, 32)?;
    if fmt_chunk_size != DSF_FMT_CHUNK_SIZE {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChunkSize,
            32,
            format!(
                "DSF fmt 块长度必须为 {} 字节，当前为 {} 字节",
                DSF_FMT_CHUNK_SIZE, fmt_chunk_size
            ),
        ));
    }

    let format_version = read_u32_le(bytes, 40)?;
    if format_version != DSF_FORMAT_VERSION {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidFormatVersion,
            40,
            format!("DSF 格式版本必须为 1，当前为 {}", format_version),
        ));
    }

    let format_id = read_u32_le(bytes, 44)?;
    if format_id != DSF_FORMAT_ID_RAW {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidFormatId,
            44,
            format!("DSF 格式编号必须为 0（DSD Raw），当前为 {}", format_id),
        ));
    }

    let channel_type = read_u32_le(bytes, 48)?;
    let channels = dsf_channel_layout(channel_type).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::InvalidChannelType,
            48,
            format!("DSF 声道类型 {} 不受支持（有效范围 1..=7）", channel_type),
        )
    })?;

    let channel_count = read_u32_le(bytes, 52)?;
    if channel_count as usize != channels.len() {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChannelCount,
            52,
            format!(
                "DSF 声道数 {} 与声道类型 {} 要求的 {} 声道不匹配",
                channel_count,
                channel_type,
                channels.len()
            ),
        ));
    }

    let sample_rate_hz = read_u32_le(bytes, 56)?;
    let (rate_tier, base_family) =
        DsdRateTier::from_sample_rate(sample_rate_hz).ok_or_else(|| {
            DsdValidationError::new(
                DsdErrorKind::InvalidSampleRate,
                56,
                format!("DSF 采样率 {} Hz 不是标准 DSD 倍频采样率", sample_rate_hz),
            )
        })?;

    let bits_per_sample = read_u32_le(bytes, 60)?;
    let bit_order = match bits_per_sample {
        1 => DsdBitOrder::LsbFirst,
        8 => DsdBitOrder::MsbFirst,
        other => {
            return Err(DsdValidationError::new(
                DsdErrorKind::InvalidBitDepth,
                60,
                format!("DSF 每采样位数仅支持 1 或 8，当前为 {}", other),
            ));
        }
    };

    let sample_count_per_channel = read_u64_le(bytes, 64)?;
    let block_size_per_channel = read_u32_le(bytes, 72)?;
    if block_size_per_channel != DSF_STANDARD_BLOCK_BYTES {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidBlockSize,
            72,
            format!(
                "DSF 单声道交错块大小必须为 {} 字节，当前为 {} 字节",
                DSF_STANDARD_BLOCK_BYTES, block_size_per_channel
            ),
        ));
    }

    let reserved = read_u32_le(bytes, 76)?;
    if reserved != 0 {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidReservedField,
            76,
            format!("DSF 保留字段必须为 0，当前为 {}", reserved),
        ));
    }

    let data_tag = read_tag(bytes, 80)?;
    if &data_tag != b"data" {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMagic,
            80,
            "DSF 数据块标识必须为 'data'",
        ));
    }

    let data_chunk_size = read_u64_le(bytes, 84)?;
    if data_chunk_size < DSF_DATA_HEADER_SIZE {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChunkSize,
            84,
            format!(
                "DSF data 块长度至少为 {} 字节，当前为 {} 字节",
                DSF_DATA_HEADER_SIZE, data_chunk_size
            ),
        ));
    }

    let data_payload_bytes = data_chunk_size - DSF_DATA_HEADER_SIZE;
    let min_expected_total = (DSF_DSD_CHUNK_SIZE + DSF_FMT_CHUNK_SIZE)
        .checked_add(data_chunk_size)
        .ok_or_else(|| {
            DsdValidationError::new(DsdErrorKind::ArithmeticOverflow, 84, "DSF 块总长度计算溢出")
        })?;
    if total_file_size < min_expected_total {
        return Err(DsdValidationError::new(
            DsdErrorKind::SizeMismatch,
            12,
            format!(
                "DSF 文件总长度 {} 小于头块与数据块之和 {}",
                total_file_size, min_expected_total
            ),
        ));
    }

    if metadata_pointer != 0 && metadata_pointer < min_expected_total {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMetadataPointer,
            20,
            format!(
                "DSF 元数据指针 {} 落入数据块区域（数据块结束于 {}）",
                metadata_pointer, min_expected_total
            ),
        ));
    }

    let _ = validate_dsf_interleave(
        channel_count,
        block_size_per_channel,
        sample_count_per_channel,
        data_payload_bytes,
    )?;

    let chunks = vec![
        DsdChunkSpan {
            tag: "DSD ".to_string(),
            offset: 0,
            total_size: DSF_DSD_CHUNK_SIZE,
            payload_offset: 12,
            payload_size: DSF_DSD_CHUNK_SIZE - 12,
        },
        DsdChunkSpan {
            tag: "fmt ".to_string(),
            offset: DSF_DSD_CHUNK_SIZE,
            total_size: DSF_FMT_CHUNK_SIZE,
            payload_offset: DSF_DSD_CHUNK_SIZE + 12,
            payload_size: DSF_FMT_CHUNK_SIZE - 12,
        },
        DsdChunkSpan {
            tag: "data".to_string(),
            offset: DSF_DSD_CHUNK_SIZE + DSF_FMT_CHUNK_SIZE,
            total_size: data_chunk_size,
            payload_offset: DSF_MIN_TOTAL_HEADER_SIZE,
            payload_size: data_payload_bytes,
        },
    ];

    Ok(DsfHeaderSpec {
        total_file_size,
        metadata_pointer,
        format_version,
        format_id,
        channel_type,
        channel_count,
        channels,
        sample_rate_hz,
        rate_tier,
        base_family,
        bits_per_sample,
        bit_order,
        sample_count_per_channel,
        block_size_per_channel,
        data_chunk_size,
        data_payload_bytes,
        chunks,
    })
}

pub fn validate_dsf_interleave(
    channel_count: u32,
    block_size_per_channel: u32,
    sample_count_per_channel: u64,
    data_payload_bytes: u64,
) -> Result<(u64, u64, u64), DsdValidationError> {
    if channel_count == 0 || channel_count as usize > MAX_REASONABLE_CHANNELS {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChannelCount,
            52,
            format!("DSF 声道数 {} 超出有效范围", channel_count),
        ));
    }
    if block_size_per_channel != DSF_STANDARD_BLOCK_BYTES {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidBlockSize,
            72,
            format!(
                "DSF 单声道交错块大小必须为 {} 字节",
                DSF_STANDARD_BLOCK_BYTES
            ),
        ));
    }

    let block_bytes = u64::from(block_size_per_channel);
    let frame_block_bytes = u64::from(channel_count)
        .checked_mul(block_bytes)
        .ok_or_else(|| {
            DsdValidationError::new(
                DsdErrorKind::ArithmeticOverflow,
                72,
                "DSF 交错帧块字节数计算溢出",
            )
        })?;

    if data_payload_bytes % frame_block_bytes != 0 {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidInterleaveAlignment,
            84,
            format!(
                "DSF 数据载荷 {} 字节未按帧交错块 {} 字节对齐",
                data_payload_bytes, frame_block_bytes
            ),
        ));
    }

    let active_bytes_per_channel = sample_count_per_channel.div_ceil(8);
    let required_blocks = active_bytes_per_channel.div_ceil(block_bytes);
    let required_payload = required_blocks
        .checked_mul(frame_block_bytes)
        .ok_or_else(|| {
            DsdValidationError::new(
                DsdErrorKind::ArithmeticOverflow,
                64,
                "DSF 所需数据载荷大小计算溢出",
            )
        })?;

    if data_payload_bytes != required_payload {
        return Err(DsdValidationError::new(
            DsdErrorKind::SizeMismatch,
            84,
            format!(
                "DSF 数据载荷 {} 字节与采样数推导的块对齐载荷 {} 字节不一致",
                data_payload_bytes, required_payload
            ),
        ));
    }

    let padded_bytes_per_channel = required_blocks.checked_mul(block_bytes).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::ArithmeticOverflow,
            64,
            "DSF 单声道填充字节数计算溢出",
        )
    })?;
    let padding_bytes_per_channel = padded_bytes_per_channel - active_bytes_per_channel;

    Ok((
        required_blocks,
        frame_block_bytes,
        padding_bytes_per_channel,
    ))
}

pub fn parse_dff_header(bytes: &[u8]) -> Result<DffHeaderSpec, DsdValidationError> {
    if (bytes.len() as u64) < DFF_FORM_HEADER_SIZE {
        return Err(DsdValidationError::new(
            DsdErrorKind::TruncatedHeader,
            0,
            format!(
                "DFF 根容器至少需要 {} 字节，当前仅 {} 字节",
                DFF_FORM_HEADER_SIZE,
                bytes.len()
            ),
        ));
    }

    let frm8_tag = read_tag(bytes, 0)?;
    if &frm8_tag != b"FRM8" {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMagic,
            0,
            "DFF 根块标识必须为 'FRM8'",
        ));
    }

    let form_size = read_u64_be(bytes, 4)?;
    if form_size < 4 {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChunkSize,
            4,
            format!("DFF FRM8 块长度至少为 4 字节，当前为 {} 字节", form_size),
        ));
    }

    let form_type = read_tag(bytes, 12)?;
    if &form_type != b"DSD " {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidMagic,
            12,
            "DFF FRM8 表单类型必须为 'DSD '",
        ));
    }

    let form_end = 12u64.checked_add(form_size).ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::ArithmeticOverflow,
            4,
            "DFF FRM8 结束偏移计算溢出",
        )
    })?;
    let parse_limit = (bytes.len() as u64).min(form_end);

    let mut offset: u64 = 16;
    let mut seen_top = BTreeSet::new();
    let mut format_version: Option<u32> = None;
    let mut sample_rate_info: Option<(u32, DsdRateTier, DsdBaseFamily)> = None;
    let mut channel_info: Option<(u16, Vec<DsdChannelRole>)> = None;
    let mut compression_info: Option<DsdCompressionKind> = None;
    let mut data_payload_bytes: Option<u64> = None;
    let mut chunks = Vec::new();

    while offset < parse_limit {
        if parse_limit - offset < DFF_CHUNK_HEADER_SIZE {
            return Err(DsdValidationError::new(
                DsdErrorKind::TruncatedHeader,
                offset,
                "DFF 子块头不完整，不足 12 字节",
            ));
        }

        let tag = read_tag(bytes, offset as usize)?;
        let tag_str = tag_to_string(tag);
        let chunk_size = read_u64_be(bytes, (offset + 4) as usize)?;
        let payload_offset = offset + DFF_CHUNK_HEADER_SIZE;
        let payload_end = payload_offset.checked_add(chunk_size).ok_or_else(|| {
            DsdValidationError::new(
                DsdErrorKind::ArithmeticOverflow,
                offset + 4,
                format!("DFF 子块 '{}' 长度计算溢出", tag_str),
            )
        })?;
        let padded_end = if chunk_size % 2 == 1 {
            payload_end.checked_add(1).ok_or_else(|| {
                DsdValidationError::new(
                    DsdErrorKind::ArithmeticOverflow,
                    offset + 4,
                    format!("DFF 子块 '{}' 偶对齐长度计算溢出", tag_str),
                )
            })?
        } else {
            payload_end
        };

        let is_data_chunk = &tag == b"DSD " || &tag == b"DST ";
        if !is_data_chunk && payload_end > parse_limit {
            return Err(DsdValidationError::new(
                DsdErrorKind::TruncatedHeader,
                offset,
                format!(
                    "DFF 子块 '{}' 声明载荷 {} 字节超出可用范围",
                    tag_str, chunk_size
                ),
            ));
        }

        if matches!(&tag, b"FVER" | b"PROP" | b"DSD " | b"DST ")
            && !seen_top.insert(tag_str.clone())
        {
            return Err(DsdValidationError::new(
                DsdErrorKind::DuplicateChunk,
                offset,
                format!("DFF 存在重复的顶层子块 '{}'", tag_str),
            ));
        }

        chunks.push(DsdChunkSpan {
            tag: tag_str.clone(),
            offset,
            total_size: DFF_CHUNK_HEADER_SIZE.saturating_add(chunk_size),
            payload_offset,
            payload_size: chunk_size,
        });

        match &tag {
            b"FVER" => {
                if chunk_size != 4 {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChunkSize,
                        offset + 4,
                        format!("DFF FVER 块长度必须为 4 字节，当前为 {} 字节", chunk_size),
                    ));
                }
                let ver = read_u32_be(bytes, payload_offset as usize)?;
                if ver < DFF_MIN_MAJOR_VERSION {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidFormatVersion,
                        payload_offset,
                        format!("DFF 版本号 0x{:08X} 低于最低支持版本 1.0", ver),
                    ));
                }
                format_version = Some(ver);
            }
            b"PROP" => {
                if chunk_size < 4 {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChunkSize,
                        offset + 4,
                        "DFF PROP 块长度至少需要 4 字节以容纳属性类型",
                    ));
                }
                let prop_type = read_tag(bytes, payload_offset as usize)?;
                if &prop_type != b"SND " {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidMagic,
                        payload_offset,
                        "DFF PROP 块属性类型必须为 'SND '",
                    ));
                }
                let prop_slice = bytes
                    .get((payload_offset + 4) as usize..payload_end as usize)
                    .ok_or_else(|| {
                        DsdValidationError::new(
                            DsdErrorKind::TruncatedHeader,
                            payload_offset,
                            "DFF PROP 块数据被截断",
                        )
                    })?;
                let (fs, chnl, cmpr) = parse_dff_prop_subchunks(prop_slice, payload_offset + 4)?;
                sample_rate_info = Some(fs);
                channel_info = Some(chnl);
                compression_info = Some(cmpr);
            }
            b"DSD " => {
                data_payload_bytes = Some(chunk_size);
                compression_info.get_or_insert(DsdCompressionKind::UncompressedDsd);
                if payload_end > parse_limit {
                    break;
                }
            }
            b"DST " => {
                data_payload_bytes = Some(chunk_size);
                if payload_end > parse_limit {
                    break;
                }
            }
            _ => {}
        }

        if padded_end >= parse_limit {
            break;
        }
        offset = padded_end;
    }

    let ver = format_version.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            0,
            "DFF 缺少必需的 FVER 版本块",
        )
    })?;
    let (sample_rate_hz, rate_tier, base_family) = sample_rate_info.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            0,
            "DFF 缺少必需的 FS 采样率子块",
        )
    })?;
    let (channel_count, channels) = channel_info.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            0,
            "DFF 缺少必需的 CHNL 声道子块",
        )
    })?;
    let compression = compression_info.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::UnsupportedCompression,
            0,
            "DFF 缺少必需的 CMPR 压缩类型子块",
        )
    })?;
    let payload_bytes = data_payload_bytes.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            0,
            "DFF 缺少必需的音频数据块（'DSD ' 或 'DST '）",
        )
    })?;

    if compression == DsdCompressionKind::UncompressedDsd
        && payload_bytes % u64::from(channel_count) != 0
    {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidInterleaveAlignment,
            0,
            format!(
                "DFF 未压缩数据载荷 {} 字节未按 {} 声道字节交错对齐",
                payload_bytes, channel_count
            ),
        ));
    }

    Ok(DffHeaderSpec {
        form_size,
        format_version: ver,
        sample_rate_hz,
        rate_tier,
        base_family,
        channel_count,
        channels,
        compression,
        data_payload_bytes: payload_bytes,
        chunks,
    })
}

fn parse_dff_prop_subchunks(
    prop_bytes: &[u8],
    base_offset: u64,
) -> Result<
    (
        (u32, DsdRateTier, DsdBaseFamily),
        (u16, Vec<DsdChannelRole>),
        DsdCompressionKind,
    ),
    DsdValidationError,
> {
    let mut offset: usize = 0;
    let mut seen_props = BTreeSet::new();
    let mut fs_info: Option<(u32, DsdRateTier, DsdBaseFamily)> = None;
    let mut chnl_info: Option<(u16, Vec<DsdChannelRole>)> = None;
    let mut cmpr_info: Option<DsdCompressionKind> = None;

    while offset < prop_bytes.len() {
        if prop_bytes.len() - offset < DFF_CHUNK_HEADER_SIZE as usize {
            return Err(DsdValidationError::new(
                DsdErrorKind::TruncatedHeader,
                base_offset + offset as u64,
                "DFF PROP 属性子块头不足 12 字节",
            ));
        }

        let tag = read_tag(prop_bytes, offset)?;
        let tag_str = tag_to_string(tag);
        let size = read_u64_be(prop_bytes, offset + 4)? as usize;
        let payload_start = offset + DFF_CHUNK_HEADER_SIZE as usize;
        let payload_end = payload_start.checked_add(size).ok_or_else(|| {
            DsdValidationError::new(
                DsdErrorKind::ArithmeticOverflow,
                base_offset + offset as u64,
                format!("DFF PROP 子块 '{}' 长度溢出", tag_str),
            )
        })?;
        if payload_end > prop_bytes.len() {
            return Err(DsdValidationError::new(
                DsdErrorKind::TruncatedHeader,
                base_offset + offset as u64,
                format!("DFF PROP 子块 '{}' 数据越界", tag_str),
            ));
        }

        if matches!(&tag, b"FS  " | b"CHNL" | b"CMPR") && !seen_props.insert(tag_str.clone()) {
            return Err(DsdValidationError::new(
                DsdErrorKind::DuplicateChunk,
                base_offset + offset as u64,
                format!("DFF PROP 中存在重复子块 '{}'", tag_str),
            ));
        }

        match &tag {
            b"FS  " => {
                if size != 4 {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChunkSize,
                        base_offset + offset as u64 + 4,
                        format!("DFF FS 采样率块长度必须为 4 字节，当前为 {} 字节", size),
                    ));
                }
                let hz = read_u32_be(prop_bytes, payload_start)?;
                let (tier, family) = DsdRateTier::from_sample_rate(hz).ok_or_else(|| {
                    DsdValidationError::new(
                        DsdErrorKind::InvalidSampleRate,
                        base_offset + payload_start as u64,
                        format!("DFF 采样率 {} Hz 不是标准 DSD 倍频采样率", hz),
                    )
                })?;
                fs_info = Some((hz, tier, family));
            }
            b"CHNL" => {
                if size < 2 {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChunkSize,
                        base_offset + offset as u64 + 4,
                        "DFF CHNL 块长度至少需要 2 字节",
                    ));
                }
                let count = read_u16_be(prop_bytes, payload_start)?;
                if count == 0 || count as usize > MAX_REASONABLE_CHANNELS {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChannelCount,
                        base_offset + payload_start as u64,
                        format!("DFF 声道数 {} 超出有效范围", count),
                    ));
                }
                let expected_size = 2 + (count as usize) * 4;
                if size < expected_size {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChunkSize,
                        base_offset + offset as u64 + 4,
                        format!(
                            "DFF CHNL 块长度 {} 不足以容纳 {} 个声道标识（至少需 {} 字节）",
                            size, count, expected_size
                        ),
                    ));
                }
                let mut roles = Vec::with_capacity(count as usize);
                let mut seen_roles = BTreeSet::new();
                for idx in 0..count as usize {
                    let tag_pos = payload_start + 2 + idx * 4;
                    let ch_tag = read_tag(prop_bytes, tag_pos)?;
                    let role = DsdChannelRole::from_dff_tag(ch_tag).ok_or_else(|| {
                        DsdValidationError::new(
                            DsdErrorKind::UnknownChannelTag,
                            base_offset + tag_pos as u64,
                            format!("DFF 声道标识 '{}' 不受识别", tag_to_string(ch_tag)),
                        )
                    })?;
                    if !seen_roles.insert(role) {
                        return Err(DsdValidationError::new(
                            DsdErrorKind::DuplicateChannelRole,
                            base_offset + tag_pos as u64,
                            format!("DFF 存在重复声道角色 '{}'", tag_to_string(ch_tag)),
                        ));
                    }
                    roles.push(role);
                }
                chnl_info = Some((count, roles));
            }
            b"CMPR" => {
                if size < 4 {
                    return Err(DsdValidationError::new(
                        DsdErrorKind::InvalidChunkSize,
                        base_offset + offset as u64 + 4,
                        "DFF CMPR 块长度至少需要 4 字节",
                    ));
                }
                let cmpr_tag = read_tag(prop_bytes, payload_start)?;
                let kind = match &cmpr_tag {
                    b"DSD " => DsdCompressionKind::UncompressedDsd,
                    b"DST " => DsdCompressionKind::DstCompressed,
                    other => {
                        return Err(DsdValidationError::new(
                            DsdErrorKind::UnsupportedCompression,
                            base_offset + payload_start as u64,
                            format!("DFF 压缩标识 '{}' 不受支持", tag_to_string(*other)),
                        ));
                    }
                };
                cmpr_info = Some(kind);
            }
            _ => {}
        }

        let padded_next = if size % 2 == 1 {
            payload_end.saturating_add(1)
        } else {
            payload_end
        };
        offset = padded_next;
    }

    let fs = fs_info.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            base_offset,
            "DFF PROP 缺少 FS 采样率子块",
        )
    })?;
    let chnl = chnl_info.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            base_offset,
            "DFF PROP 缺少 CHNL 声道子块",
        )
    })?;
    let cmpr = cmpr_info.ok_or_else(|| {
        DsdValidationError::new(
            DsdErrorKind::MissingRequiredChunk,
            base_offset,
            "DFF PROP 缺少 CMPR 压缩类型子块",
        )
    })?;

    Ok((fs, chnl, cmpr))
}

pub fn inspect_dsd_header_bytes(bytes: &[u8]) -> Result<DsdHeaderSummary, DsdValidationError> {
    let magic = read_tag(bytes, 0)?;
    match &magic {
        b"DSD " => {
            let parsed = parse_dsf_header(bytes)?;
            Ok(DsdHeaderSummary {
                container: DsdContainerKind::Dsf,
                sample_rate_hz: parsed.sample_rate_hz,
                rate_tier: parsed.rate_tier,
                base_family: parsed.base_family,
                channel_count: parsed.channel_count as usize,
                channels: parsed.channels,
                compression: DsdCompressionKind::UncompressedDsd,
                interleave_mode: DsdInterleaveMode::BlockPerChannel {
                    block_bytes: parsed.block_size_per_channel,
                },
                bit_order: parsed.bit_order,
                data_payload_bytes: parsed.data_payload_bytes,
                chunks: parsed.chunks,
            })
        }
        b"FRM8" => {
            let parsed = parse_dff_header(bytes)?;
            Ok(DsdHeaderSummary {
                container: DsdContainerKind::Dff,
                sample_rate_hz: parsed.sample_rate_hz,
                rate_tier: parsed.rate_tier,
                base_family: parsed.base_family,
                channel_count: parsed.channel_count as usize,
                channels: parsed.channels,
                compression: parsed.compression,
                interleave_mode: DsdInterleaveMode::ByteInterleaved,
                bit_order: DsdBitOrder::MsbFirst,
                data_payload_bytes: parsed.data_payload_bytes,
                chunks: parsed.chunks,
            })
        }
        _ => Err(DsdValidationError::new(
            DsdErrorKind::InvalidMagic,
            0,
            format!("无法识别的 DSD 容器标识 '{}'", tag_to_string(magic)),
        )),
    }
}

pub fn calculate_dsd_interleave_plan(
    header: &DsdHeaderSummary,
    explicit_sample_count: Option<u64>,
) -> Result<DsdInterleavePlan, DsdValidationError> {
    if header.channel_count == 0 {
        return Err(DsdValidationError::new(
            DsdErrorKind::InvalidChannelCount,
            0,
            "声道数不能为 0",
        ));
    }

    let (
        sample_count_per_channel,
        active_bytes_per_channel,
        padding_bytes_per_channel,
        block_count,
        frame_block_bytes,
    ) = match header.interleave_mode {
        DsdInterleaveMode::BlockPerChannel { block_bytes } => {
            let sample_count = explicit_sample_count
                .unwrap_or_else(|| (header.data_payload_bytes / header.channel_count as u64) * 8);
            let (blocks, frame_bytes, padding_bytes) = validate_dsf_interleave(
                header.channel_count as u32,
                block_bytes,
                sample_count,
                header.data_payload_bytes,
            )?;
            (
                sample_count,
                sample_count.div_ceil(8),
                padding_bytes,
                blocks,
                frame_bytes,
            )
        }
        DsdInterleaveMode::ByteInterleaved => {
            let ch = header.channel_count as u64;
            if header.compression == DsdCompressionKind::UncompressedDsd
                && header.data_payload_bytes % ch != 0
            {
                return Err(DsdValidationError::new(
                    DsdErrorKind::InvalidInterleaveAlignment,
                    0,
                    format!(
                        "字节交错载荷 {} 无法被声道数 {} 整除",
                        header.data_payload_bytes, ch
                    ),
                ));
            }
            let bytes_per_ch = header.data_payload_bytes / ch;
            let sample_count = explicit_sample_count.unwrap_or(bytes_per_ch.saturating_mul(8));
            (sample_count, bytes_per_ch, 0, bytes_per_ch, ch)
        }
    };

    let duration_nanos = u128::from(sample_count_per_channel)
        .checked_mul(NANOS_PER_SECOND)
        .ok_or_else(|| {
            DsdValidationError::new(
                DsdErrorKind::ArithmeticOverflow,
                0,
                "DSD 时长纳秒数计算溢出",
            )
        })?
        / u128::from(header.sample_rate_hz);

    let stream_bitrate_bps = u64::from(header.sample_rate_hz)
        .checked_mul(header.channel_count as u64)
        .ok_or_else(|| {
            DsdValidationError::new(DsdErrorKind::ArithmeticOverflow, 0, "DSD 码率计算溢出")
        })?;

    Ok(DsdInterleavePlan {
        container: header.container,
        channel_count: header.channel_count,
        sample_rate_hz: header.sample_rate_hz,
        rate_tier: header.rate_tier,
        base_family: header.base_family,
        interleave_mode: header.interleave_mode,
        bit_order: header.bit_order,
        sample_count_per_channel,
        payload_bytes: header.data_payload_bytes,
        active_bytes_per_channel,
        padding_bytes_per_channel,
        block_count,
        frame_block_bytes,
        duration_nanos,
        stream_bitrate_bps,
    })
}

pub fn build_chunk_audit_report(header: &DsdHeaderSummary) -> DsdChunkAuditReport {
    let mut seen_tags = BTreeSet::new();
    let mut bytes_by_tag: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_indexed_bytes = 0u64;

    for chunk in &header.chunks {
        seen_tags.insert(chunk.tag.clone());
        let entry = bytes_by_tag.entry(chunk.tag.clone()).or_insert(0);
        *entry = entry.saturating_add(chunk.total_size);
        total_indexed_bytes = total_indexed_bytes.saturating_add(chunk.total_size);
    }

    DsdChunkAuditReport {
        container: header.container,
        seen_tags,
        bytes_by_tag,
        total_indexed_bytes,
        chunk_count: header.chunks.len(),
    }
}

#[cfg(test)]
mod tests;
