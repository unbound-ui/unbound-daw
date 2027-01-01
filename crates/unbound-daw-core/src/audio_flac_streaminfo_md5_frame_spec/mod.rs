use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const FLAC_STREAM_MARKER: [u8; 4] = *b"fLaC";
const STREAMINFO_PAYLOAD_LEN: usize = 34;
const METADATA_HEADER_LEN: usize = 4;
const MIN_BLOCK_SIZE_LIMIT: u16 = 16;
const MAX_SAMPLE_RATE_HZ: u32 = 655_350;
const MAX_CHANNELS: u8 = 8;
const MIN_BITS_PER_SAMPLE: u8 = 4;
const MAX_BITS_PER_SAMPLE: u8 = 32;
const MAX_24BIT_VALUE: u32 = 0x00FF_FFFF;
const MAX_36BIT_VALUE: u64 = 0x000F_FFFF_FFFF;
const MAX_UTF8_CODED_VALUE: u64 = 0x000F_FFFF_FFFF;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

const MD5_SHIFT_AMOUNTS: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_TABLE_K: [u32; 64] = [
    0xd76a_a478,
    0xe8c7_b756,
    0x2420_70db,
    0xc1bd_ceee,
    0xf57c_0faf,
    0x4787_c62a,
    0xa830_4613,
    0xfd46_9501,
    0x6980_98d8,
    0x8b44_f7af,
    0xffff_5bb1,
    0x895c_d7be,
    0x6b90_1122,
    0xfd98_7193,
    0xa679_438e,
    0x49b4_0821,
    0xf61e_2562,
    0xc040_b340,
    0x265e_5a51,
    0xe9b6_c7aa,
    0xd62f_105d,
    0x0244_1453,
    0xd8a1_e681,
    0xe7d3_fbc8,
    0x21e1_cde6,
    0xc337_07d6,
    0xf4d5_0d87,
    0x455a_14ed,
    0xa9e3_e905,
    0xfcef_a3f8,
    0x676f_02d9,
    0x8d2a_4c8a,
    0xfffa_3942,
    0x8771_f681,
    0x6d9d_6122,
    0xfde5_380c,
    0xa4be_ea44,
    0x4bde_cfa9,
    0xf6bb_4b60,
    0xbebf_bc70,
    0x289b_7ec6,
    0xeaa1_27fa,
    0xd4ef_3085,
    0x0488_1d05,
    0xd9d4_d039,
    0xe6db_99e5,
    0x1fa2_7cf8,
    0xc4ac_5665,
    0xf429_2244,
    0x432a_ff97,
    0xab94_23a7,
    0xfc93_a039,
    0x655b_59c3,
    0x8f0c_cc92,
    0xffef_f47d,
    0x8584_5dd1,
    0x6fa8_7e4f,
    0xfe2c_e6e0,
    0xa301_4314,
    0x4e08_11a1,
    0xf753_7e82,
    0xbd3a_f235,
    0x2ad7_d2bb,
    0xeb86_d391,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacStreaminfoError {
    InvalidStreamMarker,
    UnexpectedLength { expected: usize, actual: usize },
    ReservedMetadataBlockType { raw_type: u8 },
    InvalidMetadataLength { length: u32 },
    InvalidBlockSizeRange { min: u16, max: u16 },
    InvalidFrameSizeRange { min: u32, max: u32 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidChannelCount { channels: u8 },
    InvalidBitsPerSample { bits_per_sample: u8 },
    TotalSamplesOverflow { total_samples: u64 },
    InvalidMd5Hex { detail: String },
    Md5Mismatch { expected: String, actual: String },
    InvalidFrameSync { sync_bits: u16 },
    ReservedFrameBitSet,
    InvalidFrameBlockSizeCode { code: u8 },
    InvalidFrameSampleRateCode { code: u8 },
    InvalidFrameChannelAssignment { code: u8 },
    InvalidFrameSampleSizeCode { code: u8 },
    InvalidUtf8CodedNumber,
    Utf8CodedNumberOverflow { value: u64 },
    FrameHeaderCrc8Mismatch { expected: u8, actual: u8 },
    FrameFooterCrc16Mismatch { expected: u16, actual: u16 },
    FrameStreaminfoMismatch { detail: String },
}

impl FlacStreaminfoError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidStreamMarker => "FLAC 流起始标识无效，必须为 fLaC".to_string(),
            Self::UnexpectedLength { expected, actual } => {
                format!("数据长度不符合要求：期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::ReservedMetadataBlockType { raw_type } => {
                format!("元数据块类型为保留或非法值：{raw_type}")
            }
            Self::InvalidMetadataLength { length } => {
                format!("元数据块长度超出 24 位无符号上限：{length}")
            }
            Self::InvalidBlockSizeRange { min, max } => {
                format!("块大小范围非法：最小值 {min}，最大值 {max}")
            }
            Self::InvalidFrameSizeRange { min, max } => {
                format!("帧大小范围非法：最小值 {min}，最大值 {max}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率超出有效范围（1 至 655350 Hz）：{sample_rate_hz}")
            }
            Self::InvalidChannelCount { channels } => {
                format!("声道数超出有效范围（1 至 8）：{channels}")
            }
            Self::InvalidBitsPerSample { bits_per_sample } => {
                format!("采样位深超出有效范围（4 至 32 位）：{bits_per_sample}")
            }
            Self::TotalSamplesOverflow { total_samples } => {
                format!("总采样数超出 36 位无符号上限：{total_samples}")
            }
            Self::InvalidMd5Hex { detail } => {
                format!("MD5 十六进制字符串无效：{detail}")
            }
            Self::Md5Mismatch { expected, actual } => {
                format!("MD5 校验值不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidFrameSync { sync_bits } => {
                format!("帧同步码无效：实际值为 0x{sync_bits:04x}，期望 0x3ffe")
            }
            Self::ReservedFrameBitSet => "帧头保留位必须为 0".to_string(),
            Self::InvalidFrameBlockSizeCode { code } => {
                format!("帧头块大小编码无效：{code}")
            }
            Self::InvalidFrameSampleRateCode { code } => {
                format!("帧头采样率编码无效：{code}")
            }
            Self::InvalidFrameChannelAssignment { code } => {
                format!("帧头声道分配编码无效：{code}")
            }
            Self::InvalidFrameSampleSizeCode { code } => {
                format!("帧头位深编码无效：{code}")
            }
            Self::InvalidUtf8CodedNumber => "帧号或采样号 UTF-8 编码格式非法".to_string(),
            Self::Utf8CodedNumberOverflow { value } => {
                format!("UTF-8 编码数值超出 36 位无符号上限：{value}")
            }
            Self::FrameHeaderCrc8Mismatch { expected, actual } => {
                format!("帧头 CRC-8 校验失败：期望 0x{expected:02x}，实际 0x{actual:02x}")
            }
            Self::FrameFooterCrc16Mismatch { expected, actual } => {
                format!("帧尾 CRC-16 校验失败：期望 0x{expected:04x}，实际 0x{actual:04x}")
            }
            Self::FrameStreaminfoMismatch { detail } => {
                format!("帧参数与 STREAMINFO 元数据不一致：{detail}")
            }
        }
    }
}

impl fmt::Display for FlacStreaminfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for FlacStreaminfoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetadataBlockType {
    Streaminfo,
    Padding,
    Application,
    SeekTable,
    VorbisComment,
    CueSheet,
    Picture,
}

impl MetadataBlockType {
    pub fn from_raw(raw_type: u8) -> Result<Self, FlacStreaminfoError> {
        match raw_type {
            0 => Ok(Self::Streaminfo),
            1 => Ok(Self::Padding),
            2 => Ok(Self::Application),
            3 => Ok(Self::SeekTable),
            4 => Ok(Self::VorbisComment),
            5 => Ok(Self::CueSheet),
            6 => Ok(Self::Picture),
            _ => Err(FlacStreaminfoError::ReservedMetadataBlockType { raw_type }),
        }
    }

    pub fn to_raw(self) -> u8 {
        match self {
            Self::Streaminfo => 0,
            Self::Padding => 1,
            Self::Application => 2,
            Self::SeekTable => 3,
            Self::VorbisComment => 4,
            Self::CueSheet => 5,
            Self::Picture => 6,
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Streaminfo => "流信息",
            Self::Padding => "填充块",
            Self::Application => "应用扩展",
            Self::SeekTable => "定位表",
            Self::VorbisComment => "Vorbis 标签",
            Self::CueSheet => "分轨索引",
            Self::Picture => "内嵌封面",
        }
    }
}

impl fmt::Display for MetadataBlockType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataBlockHeader {
    pub is_last: bool,
    pub block_type: MetadataBlockType,
    pub length: u32,
}

impl MetadataBlockHeader {
    pub fn encode(self) -> Result<[u8; METADATA_HEADER_LEN], FlacStreaminfoError> {
        if self.length > MAX_24BIT_VALUE {
            return Err(FlacStreaminfoError::InvalidMetadataLength {
                length: self.length,
            });
        }
        let first_byte =
            (if self.is_last { 0x80 } else { 0x00 }) | (self.block_type.to_raw() & 0x7F);
        let b1 = ((self.length >> 16) & 0xFF) as u8;
        let b2 = ((self.length >> 8) & 0xFF) as u8;
        let b3 = (self.length & 0xFF) as u8;
        Ok([first_byte, b1, b2, b3])
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacStreaminfoError> {
        if bytes.len() < METADATA_HEADER_LEN {
            return Err(FlacStreaminfoError::UnexpectedLength {
                expected: METADATA_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let is_last = (bytes[0] & 0x80) != 0;
        let raw_type = bytes[0] & 0x7F;
        let block_type = MetadataBlockType::from_raw(raw_type)?;
        let length = (u32::from(bytes[1]) << 16) | (u32::from(bytes[2]) << 8) | u32::from(bytes[3]);
        Ok(Self {
            is_last,
            block_type,
            length,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreaminfoBlock {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_signature: [u8; 16],
}

impl StreaminfoBlock {
    pub fn validate(&self) -> Result<(), FlacStreaminfoError> {
        if self.min_block_size < MIN_BLOCK_SIZE_LIMIT
            || self.max_block_size < MIN_BLOCK_SIZE_LIMIT
            || self.min_block_size > self.max_block_size
        {
            return Err(FlacStreaminfoError::InvalidBlockSizeRange {
                min: self.min_block_size,
                max: self.max_block_size,
            });
        }
        if self.min_frame_size > MAX_24BIT_VALUE || self.max_frame_size > MAX_24BIT_VALUE {
            return Err(FlacStreaminfoError::InvalidFrameSizeRange {
                min: self.min_frame_size,
                max: self.max_frame_size,
            });
        }
        if self.min_frame_size != 0
            && self.max_frame_size != 0
            && self.min_frame_size > self.max_frame_size
        {
            return Err(FlacStreaminfoError::InvalidFrameSizeRange {
                min: self.min_frame_size,
                max: self.max_frame_size,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(FlacStreaminfoError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(FlacStreaminfoError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.bits_per_sample < MIN_BITS_PER_SAMPLE || self.bits_per_sample > MAX_BITS_PER_SAMPLE
        {
            return Err(FlacStreaminfoError::InvalidBitsPerSample {
                bits_per_sample: self.bits_per_sample,
            });
        }
        if self.total_samples > MAX_36BIT_VALUE {
            return Err(FlacStreaminfoError::TotalSamplesOverflow {
                total_samples: self.total_samples,
            });
        }
        Ok(())
    }

    pub fn is_md5_unset(&self) -> bool {
        self.md5_signature == [0u8; 16]
    }

    pub fn md5_hex(&self) -> String {
        format_md5_hex(&self.md5_signature)
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        if self.total_samples == 0 || self.sample_rate_hz == 0 {
            return None;
        }
        Some(self.total_samples as f64 / f64::from(self.sample_rate_hz))
    }

    pub fn encode(&self) -> Result<[u8; STREAMINFO_PAYLOAD_LEN], FlacStreaminfoError> {
        self.validate()?;
        let mut out = [0u8; STREAMINFO_PAYLOAD_LEN];
        out[0..2].copy_from_slice(&self.min_block_size.to_be_bytes());
        out[2..4].copy_from_slice(&self.max_block_size.to_be_bytes());
        out[4] = ((self.min_frame_size >> 16) & 0xFF) as u8;
        out[5] = ((self.min_frame_size >> 8) & 0xFF) as u8;
        out[6] = (self.min_frame_size & 0xFF) as u8;
        out[7] = ((self.max_frame_size >> 16) & 0xFF) as u8;
        out[8] = ((self.max_frame_size >> 8) & 0xFF) as u8;
        out[9] = (self.max_frame_size & 0xFF) as u8;

        let sr = self.sample_rate_hz;
        let ch_bits = u8::saturating_sub(self.channels, 1) & 0x07;
        let bps_bits = u8::saturating_sub(self.bits_per_sample, 1) & 0x1F;
        let ts = self.total_samples;

        out[10] = ((sr >> 12) & 0xFF) as u8;
        out[11] = ((sr >> 4) & 0xFF) as u8;
        out[12] = (((sr & 0x0F) << 4) as u8) | (ch_bits << 1) | ((bps_bits >> 4) & 0x01);
        out[13] = ((bps_bits & 0x0F) << 4) | (((ts >> 32) & 0x0F) as u8);
        out[14] = ((ts >> 24) & 0xFF) as u8;
        out[15] = ((ts >> 16) & 0xFF) as u8;
        out[16] = ((ts >> 8) & 0xFF) as u8;
        out[17] = (ts & 0xFF) as u8;
        out[18..34].copy_from_slice(&self.md5_signature);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacStreaminfoError> {
        if bytes.len() != STREAMINFO_PAYLOAD_LEN {
            return Err(FlacStreaminfoError::UnexpectedLength {
                expected: STREAMINFO_PAYLOAD_LEN,
                actual: bytes.len(),
            });
        }
        let min_block_size = u16::from_be_bytes([bytes[0], bytes[1]]);
        let max_block_size = u16::from_be_bytes([bytes[2], bytes[3]]);
        let min_frame_size =
            (u32::from(bytes[4]) << 16) | (u32::from(bytes[5]) << 8) | u32::from(bytes[6]);
        let max_frame_size =
            (u32::from(bytes[7]) << 16) | (u32::from(bytes[8]) << 8) | u32::from(bytes[9]);

        let sample_rate_hz = (u32::from(bytes[10]) << 12)
            | (u32::from(bytes[11]) << 4)
            | (u32::from(bytes[12]) >> 4);
        let channels = ((bytes[12] >> 1) & 0x07) + 1;
        let bits_per_sample = (((bytes[12] & 0x01) << 4) | (bytes[13] >> 4)) + 1;
        let total_samples = (u64::from(bytes[13] & 0x0F) << 32)
            | (u64::from(bytes[14]) << 24)
            | (u64::from(bytes[15]) << 16)
            | (u64::from(bytes[16]) << 8)
            | u64::from(bytes[17]);

        let mut md5_signature = [0u8; 16];
        md5_signature.copy_from_slice(&bytes[18..34]);

        let block = Self {
            min_block_size,
            max_block_size,
            min_frame_size,
            max_frame_size,
            sample_rate_hz,
            channels,
            bits_per_sample,
            total_samples,
            md5_signature,
        };
        block.validate()?;
        Ok(block)
    }

    pub fn verify_pcm_md5(&self, pcm_le_bytes: &[u8]) -> Result<bool, FlacStreaminfoError> {
        if self.is_md5_unset() {
            return Ok(false);
        }
        let actual = compute_md5(pcm_le_bytes);
        if constant_time_eq_16(&self.md5_signature, &actual) {
            Ok(true)
        } else {
            Err(FlacStreaminfoError::Md5Mismatch {
                expected: self.md5_hex(),
                actual: format_md5_hex(&actual),
            })
        }
    }
}

pub fn check_stream_marker(bytes: &[u8]) -> Result<(), FlacStreaminfoError> {
    if bytes.len() < FLAC_STREAM_MARKER.len() {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: FLAC_STREAM_MARKER.len(),
            actual: bytes.len(),
        });
    }
    if bytes[..4] != FLAC_STREAM_MARKER {
        return Err(FlacStreaminfoError::InvalidStreamMarker);
    }
    Ok(())
}

pub fn encode_streaminfo_prefix(
    streaminfo: &StreaminfoBlock,
    is_last: bool,
) -> Result<[u8; 42], FlacStreaminfoError> {
    let header = MetadataBlockHeader {
        is_last,
        block_type: MetadataBlockType::Streaminfo,
        length: STREAMINFO_PAYLOAD_LEN as u32,
    }
    .encode()?;
    let payload = streaminfo.encode()?;
    let mut out = [0u8; 42];
    out[0..4].copy_from_slice(&FLAC_STREAM_MARKER);
    out[4..8].copy_from_slice(&header);
    out[8..42].copy_from_slice(&payload);
    Ok(out)
}

pub fn parse_streaminfo_prefix(
    bytes: &[u8],
) -> Result<(MetadataBlockHeader, StreaminfoBlock), FlacStreaminfoError> {
    check_stream_marker(bytes)?;
    if bytes.len() < 42 {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: 42,
            actual: bytes.len(),
        });
    }
    let header = MetadataBlockHeader::decode(&bytes[4..8])?;
    if header.block_type != MetadataBlockType::Streaminfo {
        return Err(FlacStreaminfoError::ReservedMetadataBlockType {
            raw_type: header.block_type.to_raw(),
        });
    }
    if header.length != STREAMINFO_PAYLOAD_LEN as u32 {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: STREAMINFO_PAYLOAD_LEN,
            actual: header.length as usize,
        });
    }
    let streaminfo = StreaminfoBlock::decode(&bytes[8..42])?;
    Ok((header, streaminfo))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockingStrategy {
    FixedBlockSize,
    VariableBlockSize,
}

impl BlockingStrategy {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::FixedBlockSize => "固定块大小",
            Self::VariableBlockSize => "可变块大小",
        }
    }
}

impl fmt::Display for BlockingStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelAssignment {
    Independent { channels: u8 },
    LeftSideStereo,
    RightSideStereo,
    MidSideStereo,
}

impl ChannelAssignment {
    pub fn from_code(code: u8) -> Result<Self, FlacStreaminfoError> {
        match code {
            0..=7 => Ok(Self::Independent { channels: code + 1 }),
            8 => Ok(Self::LeftSideStereo),
            9 => Ok(Self::RightSideStereo),
            10 => Ok(Self::MidSideStereo),
            _ => Err(FlacStreaminfoError::InvalidFrameChannelAssignment { code }),
        }
    }

    pub fn channel_count(self) -> u8 {
        match self {
            Self::Independent { channels } => channels,
            Self::LeftSideStereo | Self::RightSideStereo | Self::MidSideStereo => 2,
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Independent { channels } => match channels {
                1 => "单声道",
                2 => "独立双声道",
                _ => "多声道独立编码",
            },
            Self::LeftSideStereo => "左-侧立体声",
            Self::RightSideStereo => "右-侧立体声",
            Self::MidSideStereo => "中-侧立体声",
        }
    }
}

impl fmt::Display for ChannelAssignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacFrameHeader {
    pub blocking_strategy: BlockingStrategy,
    pub block_size: u16,
    pub sample_rate_hz: Option<u32>,
    pub channel_assignment: ChannelAssignment,
    pub bits_per_sample: Option<u8>,
    pub coded_number: u64,
    pub header_len: usize,
    pub crc8: u8,
}

pub fn decode_utf8_coded_number(bytes: &[u8]) -> Result<(u64, usize), FlacStreaminfoError> {
    if bytes.is_empty() {
        return Err(FlacStreaminfoError::InvalidUtf8CodedNumber);
    }
    let first = bytes[0];
    let len = if (first & 0x80) == 0 {
        1
    } else if (first & 0xE0) == 0xC0 {
        2
    } else if (first & 0xF0) == 0xE0 {
        3
    } else if (first & 0xF8) == 0xF0 {
        4
    } else if (first & 0xFC) == 0xF8 {
        5
    } else if (first & 0xFE) == 0xFC {
        6
    } else if first == 0xFE {
        7
    } else {
        return Err(FlacStreaminfoError::InvalidUtf8CodedNumber);
    };

    if bytes.len() < len {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: len,
            actual: bytes.len(),
        });
    }

    let mut value = if len == 1 {
        u64::from(first)
    } else if len == 7 {
        0u64
    } else {
        let mask = 0xFFu8 >> (len + 1);
        u64::from(first & mask)
    };

    for &cont in &bytes[1..len] {
        if (cont & 0xC0) != 0x80 {
            return Err(FlacStreaminfoError::InvalidUtf8CodedNumber);
        }
        value = (value << 6) | u64::from(cont & 0x3F);
    }

    if value > MAX_UTF8_CODED_VALUE {
        return Err(FlacStreaminfoError::Utf8CodedNumberOverflow { value });
    }
    Ok((value, len))
}

pub fn encode_utf8_coded_number(value: u64) -> Result<Vec<u8>, FlacStreaminfoError> {
    if value > MAX_UTF8_CODED_VALUE {
        return Err(FlacStreaminfoError::Utf8CodedNumberOverflow { value });
    }
    if value < 0x80 {
        return Ok(vec![value as u8]);
    }
    let total_len = if value < 0x800 {
        2
    } else if value < 0x1_0000 {
        3
    } else if value < 0x20_0000 {
        4
    } else if value < 0x400_0000 {
        5
    } else if value < 0x8000_0000 {
        6
    } else {
        7
    };
    let mut out = vec![0u8; total_len];
    let mut rem = value;
    for idx in (1..total_len).rev() {
        out[idx] = 0x80 | ((rem & 0x3F) as u8);
        rem >>= 6;
    }
    if total_len == 7 {
        out[0] = 0xFE;
    } else {
        let prefix = (0xFFu8 << (8 - total_len)) & 0xFF;
        out[0] = prefix | (rem as u8);
    }
    Ok(out)
}

pub fn parse_frame_header(bytes: &[u8]) -> Result<FlacFrameHeader, FlacStreaminfoError> {
    if bytes.len() < 6 {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: 6,
            actual: bytes.len(),
        });
    }
    let sync_and_flags = u16::from_be_bytes([bytes[0], bytes[1]]);
    let sync_bits = sync_and_flags >> 2;
    if sync_bits != 0x3FFE {
        return Err(FlacStreaminfoError::InvalidFrameSync { sync_bits });
    }
    if (bytes[1] & 0x02) != 0 {
        return Err(FlacStreaminfoError::ReservedFrameBitSet);
    }
    let blocking_strategy = if (bytes[1] & 0x01) == 0 {
        BlockingStrategy::FixedBlockSize
    } else {
        BlockingStrategy::VariableBlockSize
    };

    let bs_code = (bytes[2] >> 4) & 0x0F;
    let sr_code = bytes[2] & 0x0F;
    let ch_code = (bytes[3] >> 4) & 0x0F;
    let ss_code = (bytes[3] >> 1) & 0x07;
    if (bytes[3] & 0x01) != 0 {
        return Err(FlacStreaminfoError::ReservedFrameBitSet);
    }

    let channel_assignment = ChannelAssignment::from_code(ch_code)?;
    let bits_per_sample = match ss_code {
        0 => None,
        1 => Some(8),
        2 => Some(12),
        4 => Some(16),
        5 => Some(20),
        6 => Some(24),
        7 => Some(32),
        _ => return Err(FlacStreaminfoError::InvalidFrameSampleSizeCode { code: ss_code }),
    };

    let (coded_number, num_len) = decode_utf8_coded_number(&bytes[4..])?;
    let mut cursor = 4 + num_len;

    let block_size = match bs_code {
        0 => return Err(FlacStreaminfoError::InvalidFrameBlockSizeCode { code: bs_code }),
        1 => 192,
        2..=5 => 576u16 << (bs_code - 2),
        6 => {
            if bytes.len() <= cursor {
                return Err(FlacStreaminfoError::UnexpectedLength {
                    expected: cursor + 1,
                    actual: bytes.len(),
                });
            }
            let val = u16::from(bytes[cursor]) + 1;
            cursor += 1;
            val
        }
        7 => {
            if bytes.len() < cursor + 2 {
                return Err(FlacStreaminfoError::UnexpectedLength {
                    expected: cursor + 2,
                    actual: bytes.len(),
                });
            }
            let raw = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]);
            cursor += 2;
            raw.checked_add(1)
                .ok_or(FlacStreaminfoError::InvalidFrameBlockSizeCode { code: bs_code })?
        }
        8..=15 => 256u16 << (bs_code - 8),
        _ => return Err(FlacStreaminfoError::InvalidFrameBlockSizeCode { code: bs_code }),
    };

    let sample_rate_hz = match sr_code {
        0 => None,
        1 => Some(88_200),
        2 => Some(176_400),
        3 => Some(192_000),
        4 => Some(8_000),
        5 => Some(16_000),
        6 => Some(22_050),
        7 => Some(24_000),
        8 => Some(32_000),
        9 => Some(44_100),
        10 => Some(48_000),
        11 => Some(96_000),
        12 => {
            if bytes.len() <= cursor {
                return Err(FlacStreaminfoError::UnexpectedLength {
                    expected: cursor + 1,
                    actual: bytes.len(),
                });
            }
            let val = u32::from(bytes[cursor]) * 1_000;
            cursor += 1;
            Some(val)
        }
        13 => {
            if bytes.len() < cursor + 2 {
                return Err(FlacStreaminfoError::UnexpectedLength {
                    expected: cursor + 2,
                    actual: bytes.len(),
                });
            }
            let val = u32::from(u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]));
            cursor += 2;
            Some(val)
        }
        14 => {
            if bytes.len() < cursor + 2 {
                return Err(FlacStreaminfoError::UnexpectedLength {
                    expected: cursor + 2,
                    actual: bytes.len(),
                });
            }
            let val = u32::from(u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]])) * 10;
            cursor += 2;
            Some(val)
        }
        _ => return Err(FlacStreaminfoError::InvalidFrameSampleRateCode { code: sr_code }),
    };

    if bytes.len() <= cursor {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: cursor + 1,
            actual: bytes.len(),
        });
    }
    let crc8_actual = compute_crc8(&bytes[..cursor]);
    let crc8_expected = bytes[cursor];
    if crc8_actual != crc8_expected {
        return Err(FlacStreaminfoError::FrameHeaderCrc8Mismatch {
            expected: crc8_expected,
            actual: crc8_actual,
        });
    }

    Ok(FlacFrameHeader {
        blocking_strategy,
        block_size,
        sample_rate_hz,
        channel_assignment,
        bits_per_sample,
        coded_number,
        header_len: cursor + 1,
        crc8: crc8_expected,
    })
}

pub fn verify_frame_crc16(frame_bytes: &[u8]) -> Result<u16, FlacStreaminfoError> {
    if frame_bytes.len() < 2 {
        return Err(FlacStreaminfoError::UnexpectedLength {
            expected: 2,
            actual: frame_bytes.len(),
        });
    }
    let split = frame_bytes.len() - 2;
    let expected = u16::from_be_bytes([frame_bytes[split], frame_bytes[split + 1]]);
    let actual = compute_crc16(&frame_bytes[..split]);
    if actual != expected {
        return Err(FlacStreaminfoError::FrameFooterCrc16Mismatch { expected, actual });
    }
    Ok(actual)
}

pub fn compute_crc8(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn compute_crc16(bytes: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn compute_md5(data: &[u8]) -> [u8; 16] {
    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut chunk_start = 0usize;
    while chunk_start < padded.len() {
        let chunk = &padded[chunk_start..chunk_start + 64];
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let offset = i * 4;
            *word = u32::from_le_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, g) = if i < 16 {
                ((b & c) | ((!b) & d), i)
            } else if i < 32 {
                ((d & b) | ((!d) & c), (5 * i + 1) % 16)
            } else if i < 48 {
                (b ^ c ^ d, (3 * i + 5) % 16)
            } else {
                (c ^ (b | (!d)), (7 * i) % 16)
            };

            let temp = d;
            d = c;
            c = b;
            let sum = a
                .wrapping_add(f)
                .wrapping_add(MD5_TABLE_K[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(MD5_SHIFT_AMOUNTS[i]));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
        chunk_start += 64;
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    digest
}

pub fn format_md5_hex(digest: &[u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for &byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn parse_md5_hex(hex: &str) -> Result<[u8; 16], FlacStreaminfoError> {
    let trimmed = hex.trim();
    if trimmed.len() != 32 {
        return Err(FlacStreaminfoError::InvalidMd5Hex {
            detail: format!("长度必须为 32 个十六进制字符，实际为 {}", trimmed.len()),
        });
    }
    let bytes = trimmed.as_bytes();
    let mut out = [0u8; 16];
    for (idx, slot) in out.iter_mut().enumerate() {
        let hi = decode_hex_nibble(bytes[idx * 2])?;
        let lo = decode_hex_nibble(bytes[idx * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Ok(out)
}

fn decode_hex_nibble(b: u8) -> Result<u8, FlacStreaminfoError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(FlacStreaminfoError::InvalidMd5Hex {
            detail: format!("包含非法字符字节值 {b}"),
        }),
    }
}

pub fn constant_time_eq_16(lhs: &[u8; 16], rhs: &[u8; 16]) -> bool {
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= lhs[i] ^ rhs[i];
    }
    diff == 0
}

pub fn pack_i32_pcm_le(
    samples: &[i32],
    bits_per_sample: u8,
) -> Result<Vec<u8>, FlacStreaminfoError> {
    if bits_per_sample < MIN_BITS_PER_SAMPLE || bits_per_sample > MAX_BITS_PER_SAMPLE {
        return Err(FlacStreaminfoError::InvalidBitsPerSample { bits_per_sample });
    }
    let bytes_per_sample = usize::from(bits_per_sample.div_ceil(8));
    let mut out = Vec::with_capacity(samples.len() * bytes_per_sample);
    for &sample in samples {
        let le = sample.to_le_bytes();
        out.extend_from_slice(&le[..bytes_per_sample]);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacStreamAudit {
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_unset: bool,
    pub frame_count: usize,
    pub block_size_histogram: BTreeMap<u16, usize>,
    pub fingerprint_fnv1a64: u64,
}

pub fn audit_streaminfo_and_frames(
    streaminfo: &StreaminfoBlock,
    frames: &[FlacFrameHeader],
) -> Result<FlacStreamAudit, FlacStreaminfoError> {
    streaminfo.validate()?;
    let mut block_size_histogram = BTreeMap::new();
    let mut hash = FNV1A_OFFSET_BASIS;

    let encoded_si = streaminfo.encode()?;
    for &byte in &encoded_si {
        hash = fnv1a_step(hash, byte);
    }

    for frame in frames {
        if frame.block_size < streaminfo.min_block_size
            || frame.block_size > streaminfo.max_block_size
        {
            return Err(FlacStreaminfoError::FrameStreaminfoMismatch {
                detail: format!(
                    "帧块大小 {} 超出范围 {}..={}",
                    frame.block_size, streaminfo.min_block_size, streaminfo.max_block_size
                ),
            });
        }
        if let Some(sr) = frame.sample_rate_hz
            && sr != streaminfo.sample_rate_hz
        {
            return Err(FlacStreaminfoError::FrameStreaminfoMismatch {
                detail: format!(
                    "帧采样率 {sr} 与流信息 {} 不一致",
                    streaminfo.sample_rate_hz
                ),
            });
        }
        if frame.channel_assignment.channel_count() != streaminfo.channels {
            return Err(FlacStreaminfoError::FrameStreaminfoMismatch {
                detail: format!(
                    "帧声道数 {} 与流信息 {} 不一致",
                    frame.channel_assignment.channel_count(),
                    streaminfo.channels
                ),
            });
        }
        if let Some(bps) = frame.bits_per_sample
            && bps != streaminfo.bits_per_sample
        {
            return Err(FlacStreaminfoError::FrameStreaminfoMismatch {
                detail: format!(
                    "帧位深 {bps} 与流信息 {} 不一致",
                    streaminfo.bits_per_sample
                ),
            });
        }

        let entry = block_size_histogram.entry(frame.block_size).or_insert(0);
        *entry += 1;

        for &byte in &frame.block_size.to_be_bytes() {
            hash = fnv1a_step(hash, byte);
        }
        for &byte in &frame.coded_number.to_be_bytes() {
            hash = fnv1a_step(hash, byte);
        }
        hash = fnv1a_step(hash, frame.crc8);
    }

    Ok(FlacStreamAudit {
        sample_rate_hz: streaminfo.sample_rate_hz,
        channels: streaminfo.channels,
        bits_per_sample: streaminfo.bits_per_sample,
        total_samples: streaminfo.total_samples,
        md5_unset: streaminfo.is_md5_unset(),
        frame_count: frames.len(),
        block_size_histogram,
        fingerprint_fnv1a64: hash,
    })
}

fn fnv1a_step(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV1A_PRIME)
}

#[cfg(test)]
mod tests;
