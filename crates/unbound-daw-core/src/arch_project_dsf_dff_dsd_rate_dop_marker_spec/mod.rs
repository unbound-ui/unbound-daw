use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DSD64_RATE_HZ: u32 = 2_822_400;
const DSD128_RATE_HZ: u32 = 5_644_800;
const DSD256_RATE_HZ: u32 = 11_289_600;
const DSF_STANDARD_BLOCK_SIZE: u32 = 4096;
const DSF_DSD_CHUNK_SIZE: u64 = 28;
const DSF_FMT_CHUNK_SIZE: u64 = 52;
const DSF_HEADER_MIN_LEN: usize = 92;
const DSF_DATA_HEADER_SIZE: u64 = 12;
const DOP_MARKER_EVEN: u8 = 0x05;
const DOP_MARKER_ODD: u8 = 0xFA;
const DOP_BITS_PER_DSD_FRAME: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DsdSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidMagic {
        field: &'static str,
    },
    InvalidChunkSize {
        field: &'static str,
        expected: u64,
        actual: u64,
    },
    UnsupportedFormatVersion {
        version: u32,
    },
    UnsupportedFormatId {
        format_id: u32,
    },
    UnsupportedSampleRate {
        rate_hz: u32,
    },
    UnsupportedBitDepth {
        bits_per_sample: u32,
    },
    InvalidChannelCount {
        channel_count: u32,
    },
    ChannelTypeMismatch {
        channel_type_code: u32,
        channel_count: u32,
    },
    InvalidBlockSize {
        block_size: u32,
    },
    MisalignedDataLength {
        data_bytes: usize,
        unit_bytes: usize,
    },
    InvalidDopMarker {
        byte: u8,
    },
    DopMarkerSequenceBroken {
        expected: u8,
        actual: u8,
        frame_index: usize,
    },
    ChannelIndexOutOfRange {
        channel_index: usize,
        channel_count: usize,
    },
    BlockIndexOutOfRange {
        block_index: usize,
        block_count: usize,
    },
    ChannelLengthMismatch {
        channel_index: usize,
        expected: usize,
        actual: usize,
    },
    UnsupportedCompression {
        code: [u8; 4],
    },
    MissingDffChunk {
        chunk_id: &'static str,
    },
    DuplicateStreamId {
        stream_id: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for DsdSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMagic { field } => {
                write!(f, "无效的区块标识：{field}")
            }
            Self::InvalidChunkSize {
                field,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "区块 {field} 大小无效：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::UnsupportedFormatVersion { version } => {
                write!(f, "不支持的格式版本：{version}")
            }
            Self::UnsupportedFormatId { format_id } => {
                write!(f, "不支持的格式编号：{format_id}")
            }
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(f, "不支持的 DSD 采样率：{rate_hz} Hz")
            }
            Self::UnsupportedBitDepth { bits_per_sample } => {
                write!(f, "不支持的采样位深：{bits_per_sample} 位")
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "无效的声道数量：{channel_count}")
            }
            Self::ChannelTypeMismatch {
                channel_type_code,
                channel_count,
            } => {
                write!(
                    f,
                    "声道类型编码 {channel_type_code} 与声道数量 {channel_count} 不一致"
                )
            }
            Self::InvalidBlockSize { block_size } => {
                write!(f, "无效的每声道块大小：{block_size} 字节")
            }
            Self::MisalignedDataLength {
                data_bytes,
                unit_bytes,
            } => {
                write!(
                    f,
                    "音频数据长度 {data_bytes} 字节未按单元 {unit_bytes} 字节对齐"
                )
            }
            Self::InvalidDopMarker { byte } => {
                write!(f, "无效的 DoP 封装标志字节：0x{byte:02X}")
            }
            Self::DopMarkerSequenceBroken {
                expected,
                actual,
                frame_index,
            } => {
                write!(
                    f,
                    "第 {frame_index} 帧 DoP 标志交替序列中断：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::ChannelIndexOutOfRange {
                channel_index,
                channel_count,
            } => {
                write!(
                    f,
                    "声道索引 {channel_index} 超出范围（共 {channel_count} 声道）"
                )
            }
            Self::BlockIndexOutOfRange {
                block_index,
                block_count,
            } => {
                write!(f, "块索引 {block_index} 超出范围（共 {block_count} 块）")
            }
            Self::ChannelLengthMismatch {
                channel_index,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "第 {channel_index} 声道数据长度不一致：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::UnsupportedCompression { code } => {
                write!(
                    f,
                    "不支持的 DFF 压缩编码：[{:02X}, {:02X}, {:02X}, {:02X}]",
                    code[0], code[1], code[2], code[3]
                )
            }
            Self::MissingDffChunk { chunk_id } => {
                write!(f, "缺少必需的 DFF 区块：{chunk_id}")
            }
            Self::DuplicateStreamId { stream_id } => {
                write!(f, "重复的 DSD 流标识：{stream_id}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for DsdSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DsdContainerFormat {
    Dsf,
    Dff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DsdRate {
    Dsd64,
    Dsd128,
    Dsd256,
}

impl DsdRate {
    pub fn sample_rate_hz(self) -> u32 {
        match self {
            Self::Dsd64 => DSD64_RATE_HZ,
            Self::Dsd128 => DSD128_RATE_HZ,
            Self::Dsd256 => DSD256_RATE_HZ,
        }
    }

    pub fn multiplier(self) -> u16 {
        match self {
            Self::Dsd64 => 64,
            Self::Dsd128 => 128,
            Self::Dsd256 => 256,
        }
    }

    pub fn dop_pcm_carrier_hz(self) -> u32 {
        self.sample_rate_hz() / DOP_BITS_PER_DSD_FRAME
    }

    pub fn bytes_per_second_per_channel(self) -> u64 {
        u64::from(self.sample_rate_hz()) / 8
    }

    pub fn from_sample_rate_hz(rate_hz: u32) -> Result<Self, DsdSpecError> {
        match rate_hz {
            DSD64_RATE_HZ => Ok(Self::Dsd64),
            DSD128_RATE_HZ => Ok(Self::Dsd128),
            DSD256_RATE_HZ => Ok(Self::Dsd256),
            _ => Err(DsdSpecError::UnsupportedSampleRate { rate_hz }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dsd64 => "DSD64",
            Self::Dsd128 => "DSD128",
            Self::Dsd256 => "DSD256",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsdBitOrder {
    LsbFirst,
    MsbFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsdChannelType {
    Mono,
    Stereo,
    ThreeChannel,
    Quad,
    FourChannel,
    FiveChannel,
    FivePointOne,
}

impl DsdChannelType {
    pub fn from_code(code: u32) -> Result<Self, DsdSpecError> {
        match code {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            3 => Ok(Self::ThreeChannel),
            4 => Ok(Self::Quad),
            5 => Ok(Self::FourChannel),
            6 => Ok(Self::FiveChannel),
            7 => Ok(Self::FivePointOne),
            _ => Err(DsdSpecError::InvalidChannelCount {
                channel_count: code,
            }),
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

    pub fn expected_channel_count(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::ThreeChannel => 3,
            Self::Quad | Self::FourChannel => 4,
            Self::FiveChannel => 5,
            Self::FivePointOne => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DopMarker {
    Even05,
    OddFa,
}

impl DopMarker {
    pub fn byte(self) -> u8 {
        match self {
            Self::Even05 => DOP_MARKER_EVEN,
            Self::OddFa => DOP_MARKER_ODD,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Even05 => Self::OddFa,
            Self::OddFa => Self::Even05,
        }
    }

    pub fn from_byte(byte: u8) -> Result<Self, DsdSpecError> {
        match byte {
            DOP_MARKER_EVEN => Ok(Self::Even05),
            DOP_MARKER_ODD => Ok(Self::OddFa),
            _ => Err(DsdSpecError::InvalidDopMarker { byte }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DopFrame {
    pub marker: DopMarker,
    pub msb_data: u8,
    pub lsb_data: u8,
}

impl DopFrame {
    pub fn new(marker: DopMarker, msb_data: u8, lsb_data: u8) -> Self {
        Self {
            marker,
            msb_data,
            lsb_data,
        }
    }

    pub fn to_u24_word(self) -> u32 {
        (u32::from(self.marker.byte()) << 16)
            | (u32::from(self.msb_data) << 8)
            | u32::from(self.lsb_data)
    }

    pub fn from_u24_word(word: u32) -> Result<Self, DsdSpecError> {
        let marker_byte = ((word >> 16) & 0xFF) as u8;
        let marker = DopMarker::from_byte(marker_byte)?;
        let msb_data = ((word >> 8) & 0xFF) as u8;
        let lsb_data = (word & 0xFF) as u8;
        Ok(Self {
            marker,
            msb_data,
            lsb_data,
        })
    }

    pub fn to_be_bytes(self) -> [u8; 3] {
        [self.marker.byte(), self.msb_data, self.lsb_data]
    }

    pub fn from_be_bytes(bytes: [u8; 3]) -> Result<Self, DsdSpecError> {
        let marker = DopMarker::from_byte(bytes[0])?;
        Ok(Self {
            marker,
            msb_data: bytes[1],
            lsb_data: bytes[2],
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DsfHeader {
    pub file_size: u64,
    pub metadata_offset: u64,
    pub format_version: u32,
    pub format_id: u32,
    pub channel_type: DsdChannelType,
    pub channel_count: u32,
    pub rate: DsdRate,
    pub bit_order: DsdBitOrder,
    pub sample_count_per_channel: u64,
    pub block_size_per_channel: u32,
    pub data_bytes: u64,
}

impl DsfHeader {
    pub fn duration_ms(&self) -> u64 {
        let hz = u64::from(self.rate.sample_rate_hz());
        self.sample_count_per_channel
            .saturating_mul(1000)
            .checked_div(hz)
            .unwrap_or(0)
    }

    pub fn block_count(&self) -> Result<u64, DsdSpecError> {
        compute_frame_count(
            self.data_bytes,
            self.channel_count,
            self.block_size_per_channel,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DffCompression {
    Dsd,
    Dst,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DffHeader {
    pub form_size: u64,
    pub format_version: u32,
    pub rate: DsdRate,
    pub channel_count: u16,
    pub compression: DffCompression,
    pub data_bytes: u64,
}

impl DffHeader {
    pub fn bit_order(&self) -> DsdBitOrder {
        DsdBitOrder::MsbFirst
    }

    pub fn total_bitrate_bps(&self) -> Result<u64, DsdSpecError> {
        u64::from(self.rate.sample_rate_hz())
            .checked_mul(u64::from(self.channel_count))
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算 DFF 总比特率",
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DsdStreamEntry {
    pub stream_id: String,
    pub container: DsdContainerFormat,
    pub rate: DsdRate,
    pub channel_count: u32,
    pub bit_order: DsdBitOrder,
    pub data_bytes: u64,
}

impl DsdStreamEntry {
    pub fn estimated_duration_ms(&self) -> Result<u64, DsdSpecError> {
        let bytes_per_sec = self
            .rate
            .bytes_per_second_per_channel()
            .checked_mul(u64::from(self.channel_count))
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算每秒总字节数",
            })?;
        if bytes_per_sec == 0 {
            return Err(DsdSpecError::InvalidChannelCount {
                channel_count: self.channel_count,
            });
        }
        let scaled = self
            .data_bytes
            .checked_mul(1000)
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算流时长毫秒",
            })?;
        Ok(scaled / bytes_per_sec)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DsdSessionLedger {
    streams: BTreeMap<String, DsdStreamEntry>,
    rates_hz: BTreeSet<u32>,
}

impl DsdSessionLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, entry: DsdStreamEntry) -> Result<(), DsdSpecError> {
        if self.streams.contains_key(&entry.stream_id) {
            return Err(DsdSpecError::DuplicateStreamId {
                stream_id: entry.stream_id,
            });
        }
        self.rates_hz.insert(entry.rate.sample_rate_hz());
        self.streams.insert(entry.stream_id.clone(), entry);
        Ok(())
    }

    pub fn get(&self, stream_id: &str) -> Option<&DsdStreamEntry> {
        self.streams.get(stream_id)
    }

    pub fn len(&self) -> usize {
        self.streams.len()
    }

    pub fn is_empty(&self) -> bool {
        self.streams.is_empty()
    }

    pub fn distinct_rates_hz(&self) -> &BTreeSet<u32> {
        &self.rates_hz
    }

    pub fn total_data_bytes(&self) -> Result<u64, DsdSpecError> {
        let mut total = 0_u64;
        for entry in self.streams.values() {
            total =
                total
                    .checked_add(entry.data_bytes)
                    .ok_or(DsdSpecError::ArithmeticOverflow {
                        context: "汇总流数据字节数",
                    })?;
        }
        Ok(total)
    }

    pub fn has_uniform_rate(&self) -> bool {
        self.rates_hz.len() <= 1
    }
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, DsdSpecError> {
    let end = offset
        .checked_add(2)
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "读取 u16 BE 偏移",
        })?;
    let slice = bytes.get(offset..end).ok_or(DsdSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DsdSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "读取 u32 LE 偏移",
        })?;
    let slice = bytes.get(offset..end).ok_or(DsdSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, DsdSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "读取 u32 BE 偏移",
        })?;
    let slice = bytes.get(offset..end).ok_or(DsdSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, DsdSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "读取 u64 LE 偏移",
        })?;
    let slice = bytes.get(offset..end).ok_or(DsdSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Result<u64, DsdSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "读取 u64 BE 偏移",
        })?;
    let slice = bytes.get(offset..end).ok_or(DsdSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_tag4(bytes: &[u8], offset: usize) -> Result<[u8; 4], DsdSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "读取 4 字节标识偏移",
        })?;
    let slice = bytes.get(offset..end).ok_or(DsdSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

pub fn supported_sample_rates_hz() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    set.insert(DSD64_RATE_HZ);
    set.insert(DSD128_RATE_HZ);
    set.insert(DSD256_RATE_HZ);
    set
}

pub fn parse_dsf_header(bytes: &[u8]) -> Result<DsfHeader, DsdSpecError> {
    if bytes.len() < DSF_HEADER_MIN_LEN {
        return Err(DsdSpecError::BufferTooShort {
            expected: DSF_HEADER_MIN_LEN,
            actual: bytes.len(),
        });
    }
    if read_tag4(bytes, 0)? != *b"DSD " {
        return Err(DsdSpecError::InvalidMagic { field: "DSD " });
    }
    let dsd_chunk_size = read_u64_le(bytes, 4)?;
    if dsd_chunk_size != DSF_DSD_CHUNK_SIZE {
        return Err(DsdSpecError::InvalidChunkSize {
            field: "DSD ",
            expected: DSF_DSD_CHUNK_SIZE,
            actual: dsd_chunk_size,
        });
    }
    let file_size = read_u64_le(bytes, 12)?;
    let metadata_offset = read_u64_le(bytes, 20)?;

    if read_tag4(bytes, 28)? != *b"fmt " {
        return Err(DsdSpecError::InvalidMagic { field: "fmt " });
    }
    let fmt_chunk_size = read_u64_le(bytes, 32)?;
    if fmt_chunk_size != DSF_FMT_CHUNK_SIZE {
        return Err(DsdSpecError::InvalidChunkSize {
            field: "fmt ",
            expected: DSF_FMT_CHUNK_SIZE,
            actual: fmt_chunk_size,
        });
    }
    let format_version = read_u32_le(bytes, 40)?;
    if format_version != 1 {
        return Err(DsdSpecError::UnsupportedFormatVersion {
            version: format_version,
        });
    }
    let format_id = read_u32_le(bytes, 44)?;
    if format_id != 0 {
        return Err(DsdSpecError::UnsupportedFormatId { format_id });
    }
    let channel_type_code = read_u32_le(bytes, 48)?;
    let channel_type = DsdChannelType::from_code(channel_type_code)?;
    let channel_count = read_u32_le(bytes, 52)?;
    if channel_count == 0 || channel_count > 6 {
        return Err(DsdSpecError::InvalidChannelCount { channel_count });
    }
    if channel_type.expected_channel_count() != channel_count {
        return Err(DsdSpecError::ChannelTypeMismatch {
            channel_type_code,
            channel_count,
        });
    }
    let sampling_frequency = read_u32_le(bytes, 56)?;
    let rate = DsdRate::from_sample_rate_hz(sampling_frequency)?;
    let bits_per_sample = read_u32_le(bytes, 60)?;
    let bit_order = match bits_per_sample {
        1 => DsdBitOrder::LsbFirst,
        8 => DsdBitOrder::MsbFirst,
        _ => return Err(DsdSpecError::UnsupportedBitDepth { bits_per_sample }),
    };
    let sample_count_per_channel = read_u64_le(bytes, 64)?;
    let block_size_per_channel = read_u32_le(bytes, 72)?;
    if block_size_per_channel != DSF_STANDARD_BLOCK_SIZE {
        return Err(DsdSpecError::InvalidBlockSize {
            block_size: block_size_per_channel,
        });
    }

    if read_tag4(bytes, 80)? != *b"data" {
        return Err(DsdSpecError::InvalidMagic { field: "data" });
    }
    let data_chunk_size = read_u64_le(bytes, 84)?;
    if data_chunk_size < DSF_DATA_HEADER_SIZE {
        return Err(DsdSpecError::InvalidChunkSize {
            field: "data",
            expected: DSF_DATA_HEADER_SIZE,
            actual: data_chunk_size,
        });
    }
    let data_bytes = data_chunk_size - DSF_DATA_HEADER_SIZE;
    let _ = compute_frame_count(data_bytes, channel_count, block_size_per_channel)?;

    Ok(DsfHeader {
        file_size,
        metadata_offset,
        format_version,
        format_id,
        channel_type,
        channel_count,
        rate,
        bit_order,
        sample_count_per_channel,
        block_size_per_channel,
        data_bytes,
    })
}

pub fn parse_dff_header(bytes: &[u8]) -> Result<DffHeader, DsdSpecError> {
    if bytes.len() < 16 {
        return Err(DsdSpecError::BufferTooShort {
            expected: 16,
            actual: bytes.len(),
        });
    }
    if read_tag4(bytes, 0)? != *b"FRM8" {
        return Err(DsdSpecError::InvalidMagic { field: "FRM8" });
    }
    let form_size = read_u64_be(bytes, 4)?;
    if read_tag4(bytes, 12)? != *b"DSD " {
        return Err(DsdSpecError::InvalidMagic { field: "FRM8.DSD " });
    }

    let mut offset = 16_usize;
    let mut format_version: Option<u32> = None;
    let mut rate: Option<DsdRate> = None;
    let mut channel_count: Option<u16> = None;
    let mut compression: Option<DffCompression> = None;
    let mut data_bytes: Option<u64> = None;

    while offset.saturating_add(12) <= bytes.len() {
        let tag = read_tag4(bytes, offset)?;
        let chunk_size = read_u64_be(bytes, offset + 4)?;
        let body_start = offset + 12;
        if tag == *b"DSD " {
            data_bytes = Some(chunk_size);
            break;
        }
        let body_len =
            usize::try_from(chunk_size).map_err(|_| DsdSpecError::ArithmeticOverflow {
                context: "DFF 区块大小转换",
            })?;
        let body_end =
            body_start
                .checked_add(body_len)
                .ok_or(DsdSpecError::ArithmeticOverflow {
                    context: "DFF 区块结束偏移",
                })?;
        if body_end > bytes.len() {
            return Err(DsdSpecError::BufferTooShort {
                expected: body_end,
                actual: bytes.len(),
            });
        }
        if tag == *b"FVER" {
            if chunk_size < 4 {
                return Err(DsdSpecError::InvalidChunkSize {
                    field: "FVER",
                    expected: 4,
                    actual: chunk_size,
                });
            }
            format_version = Some(read_u32_be(bytes, body_start)?);
        } else if tag == *b"PROP" {
            if body_len < 4 || read_tag4(bytes, body_start)? != *b"SND " {
                return Err(DsdSpecError::InvalidMagic { field: "PROP.SND " });
            }
            let mut prop_offset = body_start + 4;
            while prop_offset.saturating_add(12) <= body_end {
                let sub_tag = read_tag4(bytes, prop_offset)?;
                let sub_size = read_u64_be(bytes, prop_offset + 4)?;
                let sub_start = prop_offset + 12;
                let sub_len =
                    usize::try_from(sub_size).map_err(|_| DsdSpecError::ArithmeticOverflow {
                        context: "DFF 子区块大小转换",
                    })?;
                let sub_end =
                    sub_start
                        .checked_add(sub_len)
                        .ok_or(DsdSpecError::ArithmeticOverflow {
                            context: "DFF 子区块结束偏移",
                        })?;
                if sub_end > body_end {
                    return Err(DsdSpecError::BufferTooShort {
                        expected: sub_end,
                        actual: body_end,
                    });
                }
                if sub_tag == *b"FS  " {
                    if sub_size < 4 {
                        return Err(DsdSpecError::InvalidChunkSize {
                            field: "FS  ",
                            expected: 4,
                            actual: sub_size,
                        });
                    }
                    let hz = read_u32_be(bytes, sub_start)?;
                    rate = Some(DsdRate::from_sample_rate_hz(hz)?);
                } else if sub_tag == *b"CHNL" {
                    if sub_size < 2 {
                        return Err(DsdSpecError::InvalidChunkSize {
                            field: "CHNL",
                            expected: 2,
                            actual: sub_size,
                        });
                    }
                    let count = read_u16_be(bytes, sub_start)?;
                    if count == 0 {
                        return Err(DsdSpecError::InvalidChannelCount { channel_count: 0 });
                    }
                    channel_count = Some(count);
                } else if sub_tag == *b"CMPR" {
                    if sub_size < 4 {
                        return Err(DsdSpecError::InvalidChunkSize {
                            field: "CMPR",
                            expected: 4,
                            actual: sub_size,
                        });
                    }
                    let code = read_tag4(bytes, sub_start)?;
                    compression = match &code {
                        b"DSD " => Some(DffCompression::Dsd),
                        b"DST " => Some(DffCompression::Dst),
                        _ => return Err(DsdSpecError::UnsupportedCompression { code }),
                    };
                }
                let pad = if sub_len % 2 == 1 { 1 } else { 0 };
                prop_offset = sub_end.saturating_add(pad);
            }
        }
        let pad = if body_len % 2 == 1 { 1 } else { 0 };
        offset = body_end.saturating_add(pad);
    }

    let format_version =
        format_version.ok_or(DsdSpecError::MissingDffChunk { chunk_id: "FVER" })?;
    let rate = rate.ok_or(DsdSpecError::MissingDffChunk { chunk_id: "FS  " })?;
    let channel_count = channel_count.ok_or(DsdSpecError::MissingDffChunk { chunk_id: "CHNL" })?;
    let compression = compression.ok_or(DsdSpecError::MissingDffChunk { chunk_id: "CMPR" })?;
    let data_bytes = data_bytes.ok_or(DsdSpecError::MissingDffChunk { chunk_id: "DSD " })?;

    Ok(DffHeader {
        form_size,
        format_version,
        rate,
        channel_count,
        compression,
        data_bytes,
    })
}

pub fn compute_frame_count(
    data_bytes: u64,
    channel_count: u32,
    block_size: u32,
) -> Result<u64, DsdSpecError> {
    if channel_count == 0 {
        return Err(DsdSpecError::InvalidChannelCount { channel_count });
    }
    if block_size == 0 {
        return Err(DsdSpecError::InvalidBlockSize { block_size });
    }
    let unit = u64::from(channel_count)
        .checked_mul(u64::from(block_size))
        .ok_or(DsdSpecError::ArithmeticOverflow {
            context: "计算交织帧字节大小",
        })?;
    if data_bytes % unit != 0 {
        return Err(DsdSpecError::MisalignedDataLength {
            data_bytes: usize::try_from(data_bytes).unwrap_or(usize::MAX),
            unit_bytes: usize::try_from(unit).unwrap_or(usize::MAX),
        });
    }
    Ok(data_bytes / unit)
}

pub fn deinterleave_blocks(
    data: &[u8],
    channel_count: usize,
    block_size: usize,
) -> Result<Vec<Vec<u8>>, DsdSpecError> {
    if channel_count == 0 {
        return Err(DsdSpecError::InvalidChannelCount { channel_count: 0 });
    }
    if block_size == 0 {
        return Err(DsdSpecError::InvalidBlockSize { block_size: 0 });
    }
    let frame_bytes =
        channel_count
            .checked_mul(block_size)
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算解交织帧字节数",
            })?;
    if data.len() % frame_bytes != 0 {
        return Err(DsdSpecError::MisalignedDataLength {
            data_bytes: data.len(),
            unit_bytes: frame_bytes,
        });
    }
    let frame_count = data.len() / frame_bytes;
    let per_channel_len =
        frame_count
            .checked_mul(block_size)
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算单声道字节数",
            })?;
    let mut channels = vec![Vec::with_capacity(per_channel_len); channel_count];
    for frame in data.chunks_exact(frame_bytes) {
        for (ch_idx, ch_buf) in channels.iter_mut().enumerate() {
            let start = ch_idx * block_size;
            let end = start + block_size;
            ch_buf.extend_from_slice(&frame[start..end]);
        }
    }
    Ok(channels)
}

pub fn interleave_blocks(channels: &[Vec<u8>], block_size: usize) -> Result<Vec<u8>, DsdSpecError> {
    if channels.is_empty() {
        return Err(DsdSpecError::InvalidChannelCount { channel_count: 0 });
    }
    if block_size == 0 {
        return Err(DsdSpecError::InvalidBlockSize { block_size: 0 });
    }
    let expected_len = channels[0].len();
    if expected_len % block_size != 0 {
        return Err(DsdSpecError::MisalignedDataLength {
            data_bytes: expected_len,
            unit_bytes: block_size,
        });
    }
    for (idx, buf) in channels.iter().enumerate() {
        if buf.len() != expected_len {
            return Err(DsdSpecError::ChannelLengthMismatch {
                channel_index: idx,
                expected: expected_len,
                actual: buf.len(),
            });
        }
    }
    let block_count = expected_len / block_size;
    let total_bytes =
        expected_len
            .checked_mul(channels.len())
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算交织总字节数",
            })?;
    let mut out = Vec::with_capacity(total_bytes);
    for blk in 0..block_count {
        let start = blk * block_size;
        let end = start + block_size;
        for buf in channels {
            out.extend_from_slice(&buf[start..end]);
        }
    }
    Ok(out)
}

pub fn channel_block_slice(
    data: &[u8],
    channel_count: usize,
    block_size: usize,
    block_index: usize,
    channel_index: usize,
) -> Result<&[u8], DsdSpecError> {
    if channel_count == 0 {
        return Err(DsdSpecError::InvalidChannelCount { channel_count: 0 });
    }
    if block_size == 0 {
        return Err(DsdSpecError::InvalidBlockSize { block_size: 0 });
    }
    let frame_bytes =
        channel_count
            .checked_mul(block_size)
            .ok_or(DsdSpecError::ArithmeticOverflow {
                context: "计算块切片帧大小",
            })?;
    if data.len() % frame_bytes != 0 {
        return Err(DsdSpecError::MisalignedDataLength {
            data_bytes: data.len(),
            unit_bytes: frame_bytes,
        });
    }
    let block_count = data.len() / frame_bytes;
    if block_index >= block_count {
        return Err(DsdSpecError::BlockIndexOutOfRange {
            block_index,
            block_count,
        });
    }
    if channel_index >= channel_count {
        return Err(DsdSpecError::ChannelIndexOutOfRange {
            channel_index,
            channel_count,
        });
    }
    let start = block_index * frame_bytes + channel_index * block_size;
    let end = start + block_size;
    Ok(&data[start..end])
}

pub fn pack_dsd_to_dop_words(
    dsd_bytes: &[u8],
    initial_marker: DopMarker,
) -> Result<Vec<u32>, DsdSpecError> {
    if dsd_bytes.len() % 2 != 0 {
        return Err(DsdSpecError::MisalignedDataLength {
            data_bytes: dsd_bytes.len(),
            unit_bytes: 2,
        });
    }
    let mut marker = initial_marker;
    let mut words = Vec::with_capacity(dsd_bytes.len() / 2);
    for pair in dsd_bytes.chunks_exact(2) {
        let frame = DopFrame::new(marker, pair[0], pair[1]);
        words.push(frame.to_u24_word());
        marker = marker.next();
    }
    Ok(words)
}

pub fn unpack_dop_words_to_dsd(
    words: &[u32],
    initial_marker: DopMarker,
) -> Result<Vec<u8>, DsdSpecError> {
    let mut expected = initial_marker;
    let mut out = Vec::with_capacity(words.len() * 2);
    for (idx, &word) in words.iter().enumerate() {
        let frame = DopFrame::from_u24_word(word)?;
        if frame.marker != expected {
            return Err(DsdSpecError::DopMarkerSequenceBroken {
                expected: expected.byte(),
                actual: frame.marker.byte(),
                frame_index: idx,
            });
        }
        out.push(frame.msb_data);
        out.push(frame.lsb_data);
        expected = expected.next();
    }
    Ok(out)
}

pub fn validate_dop_channel_map(
    channel_words: &BTreeMap<u32, Vec<u32>>,
    initial_marker: DopMarker,
) -> Result<BTreeMap<u32, Vec<u8>>, DsdSpecError> {
    if channel_words.is_empty() {
        return Err(DsdSpecError::InvalidChannelCount { channel_count: 0 });
    }
    let mut decoded = BTreeMap::new();
    let mut expected_len: Option<usize> = None;
    for (&ch_id, words) in channel_words {
        match expected_len {
            None => expected_len = Some(words.len()),
            Some(exp) if exp != words.len() => {
                return Err(DsdSpecError::ChannelLengthMismatch {
                    channel_index: usize::try_from(ch_id).unwrap_or(usize::MAX),
                    expected: exp,
                    actual: words.len(),
                });
            }
            Some(_) => {}
        }
        let dsd = unpack_dop_words_to_dsd(words, initial_marker)?;
        decoded.insert(ch_id, dsd);
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests;
