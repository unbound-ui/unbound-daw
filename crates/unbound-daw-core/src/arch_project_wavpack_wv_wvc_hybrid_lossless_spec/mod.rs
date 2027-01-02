use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const WAVPACK_MAGIC: [u8; 4] = *b"wvpk";
const WAVPACK_HEADER_SIZE: usize = 32;
const WAVPACK_MIN_CK_SIZE: u32 = 24;
const UNKNOWN_TOTAL_SAMPLES: u32 = 0xFFFF_FFFF;

const FLAG_BYTES_PER_SAMPLE_MASK: u32 = 0x0000_0003;
const FLAG_MONO: u32 = 0x0000_0004;
const FLAG_HYBRID: u32 = 0x0000_0008;
const FLAG_JOINT_STEREO: u32 = 0x0000_0010;
const FLAG_CROSS_DECORR: u32 = 0x0000_0020;
const FLAG_HYBRID_SHAPE: u32 = 0x0000_0040;
const FLAG_FLOAT_DATA: u32 = 0x0000_0080;
const FLAG_INT32_DATA: u32 = 0x0000_0100;
const FLAG_HYBRID_BITRATE: u32 = 0x0000_0200;
const FLAG_HYBRID_BALANCE: u32 = 0x0000_0400;
const FLAG_INITIAL_BLOCK: u32 = 0x0000_0800;
const FLAG_FINAL_BLOCK: u32 = 0x0000_1000;
const FLAG_LEFT_SHIFT_MASK: u32 = 0x0003_E000;
const FLAG_LEFT_SHIFT_SHIFT: u32 = 13;
const FLAG_MAGNITUDE_MASK: u32 = 0x007C_0000;
const FLAG_MAGNITUDE_SHIFT: u32 = 18;
const FLAG_SRATE_MASK: u32 = 0x0780_0000;
const FLAG_SRATE_SHIFT: u32 = 23;
const FLAG_FALSE_STEREO: u32 = 0x0800_0000;
const FLAG_DSD_AUDIO: u32 = 0x1000_0000;
const FLAG_HAS_CHECKSUM: u32 = 0x4000_0000;
const FLAG_RESERVED_BIT: u32 = 0x8000_0000;

const SUBBLOCK_ID_MASK: u8 = 0x3F;
const SUBBLOCK_ODD_SIZE: u8 = 0x40;
const SUBBLOCK_LARGE_SIZE: u8 = 0x80;

const COMPAT_FLAG_MASK: u32 = FLAG_BYTES_PER_SAMPLE_MASK
    | FLAG_MONO
    | FLAG_HYBRID
    | FLAG_FLOAT_DATA
    | FLAG_INT32_DATA
    | FLAG_SRATE_MASK
    | FLAG_DSD_AUDIO;

const SAMPLE_RATE_TABLE: [u32; 15] = [
    6000, 8000, 9600, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000,
    192000,
];

const MD5_SHIFT_TABLE: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_K_TABLE: [u32; 64] = [
    0xD76A_A478,
    0xE8C7_B756,
    0x2420_70DB,
    0xC1BD_CEEE,
    0xF57C_0FAF,
    0x4787_C62A,
    0xA830_4613,
    0xFD46_9501,
    0x6980_98D8,
    0x8B44_F7AF,
    0xFFFF_5BB1,
    0x895C_D7BE,
    0x6B90_1122,
    0xFD98_7193,
    0xA679_438E,
    0x49B4_0821,
    0xF61E_2562,
    0xC040_B340,
    0x265E_5A51,
    0xE9B6_C7AA,
    0xD62F_105D,
    0x0244_1453,
    0xD8A1_E681,
    0xE7D3_FBC8,
    0x21E1_CDE6,
    0xC337_07D6,
    0xF4D5_0D87,
    0x455A_14ED,
    0xA9E3_E905,
    0xFCEF_A3F8,
    0x676F_02D9,
    0x8D2A_4C8A,
    0xFFFA_3942,
    0x8771_F681,
    0x6D9D_6122,
    0xFDE5_380C,
    0xA4BE_EA44,
    0x4BDE_CFA9,
    0xF6BB_4B60,
    0xBEBF_BC70,
    0x289B_7EC6,
    0xEAA1_27FA,
    0xD4EF_3085,
    0x0488_1D05,
    0xD9D4_D039,
    0xE6DB_99E5,
    0x1FA2_7CF8,
    0xC4AC_5665,
    0xF429_2244,
    0x432A_FF97,
    0xAB94_23A7,
    0xFC93_A039,
    0x655B_59C3,
    0x8F0C_CC92,
    0xFFEF_F47D,
    0x8584_5DD1,
    0x6FA8_7E4F,
    0xFE2C_E6E0,
    0xA301_4314,
    0x4E08_11A1,
    0xF753_7E82,
    0xBD3A_F235,
    0x2AD7_D2BB,
    0xEB86_D391,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavPackSpecError {
    BufferTooShort {
        needed: usize,
        actual: usize,
    },
    InvalidMagic {
        found: [u8; 4],
    },
    InvalidChunkSize {
        ck_size: u32,
    },
    UnsupportedVersion {
        version: u16,
    },
    ReservedFlagSet {
        flags: u32,
    },
    BlockLengthOverflow {
        offset: usize,
        block_size: usize,
        total_len: usize,
    },
    SubBlockTruncated {
        offset: usize,
        needed: usize,
        actual: usize,
    },
    InvalidOddSizeSubBlock {
        offset: usize,
    },
    InvalidMd5Length {
        actual: usize,
    },
    ConflictingMd5Digests {
        first: [u8; 16],
        second: [u8; 16],
    },
    InvalidCustomSampleRateLength {
        actual: usize,
    },
    EmptyStream {
        stream_name: String,
    },
    NonHybridBlock {
        stream_name: String,
        block_index: u32,
    },
    SequenceDiscontinuity {
        stream_name: String,
        previous_end: u64,
        actual_start: u32,
    },
    MissingInitialFlag {
        stream_name: String,
    },
    MissingFinalFlag {
        stream_name: String,
    },
    Md5Mismatch {
        recorded: [u8; 16],
        computed: [u8; 16],
    },
}

impl fmt::Display for WavPackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { needed, actual } => {
                write!(
                    f,
                    "WavPack 缓冲区长度不足：需要 {needed} 字节，实际仅 {actual} 字节"
                )
            }
            Self::InvalidMagic { found } => {
                write!(
                    f,
                    "WavPack 块头魔数无效：读取到 {:02X} {:02X} {:02X} {:02X}，应为 wvpk",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::InvalidChunkSize { ck_size } => {
                write!(
                    f,
                    "WavPack 块载荷长度非法：ck_size={ck_size}，最小值应为 24"
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(
                    f,
                    "不支持的 WavPack 格式版本：0x{version:04X}（允许范围 0x0402..=0x0410）"
                )
            }
            Self::ReservedFlagSet { flags } => {
                write!(f, "WavPack 块头保留标志位被非法置位：flags=0x{flags:08X}")
            }
            Self::BlockLengthOverflow {
                offset,
                block_size,
                total_len,
            } => {
                write!(
                    f,
                    "WavPack 块边界越界：偏移 {offset}，块总长 {block_size}，输入总长 {total_len}"
                )
            }
            Self::SubBlockTruncated {
                offset,
                needed,
                actual,
            } => {
                write!(
                    f,
                    "WavPack 元数据子块截断：偏移 {offset}，需要 {needed} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidOddSizeSubBlock { offset } => {
                write!(
                    f,
                    "WavPack 子块奇数字节标志非法：偏移 {offset} 处声明载荷为 0 字节"
                )
            }
            Self::InvalidMd5Length { actual } => {
                write!(
                    f,
                    "WavPack MD5 子块长度非法：应为 16 字节，实际 {actual} 字节"
                )
            }
            Self::ConflictingMd5Digests { first, second } => {
                write!(
                    f,
                    "WavPack 流中存在冲突的 MD5 摘要：{} 与 {}",
                    format_md5_hex(first),
                    format_md5_hex(second)
                )
            }
            Self::InvalidCustomSampleRateLength { actual } => {
                write!(
                    f,
                    "WavPack 自定义采样率子块长度非法：应为 3 字节，实际 {actual} 字节"
                )
            }
            Self::EmptyStream { stream_name } => {
                write!(f, "WavPack 流为空：{stream_name}")
            }
            Self::NonHybridBlock {
                stream_name,
                block_index,
            } => {
                write!(
                    f,
                    "WavPack 流 {stream_name} 在块索引 {block_index} 处未设置混合模式标志位"
                )
            }
            Self::SequenceDiscontinuity {
                stream_name,
                previous_end,
                actual_start,
            } => {
                write!(
                    f,
                    "WavPack 流 {stream_name} 采样索引不连续：前块结束于 {previous_end}，当前块起始于 {actual_start}"
                )
            }
            Self::MissingInitialFlag { stream_name } => {
                write!(f, "WavPack 流 {stream_name} 首块缺少初始块标志位")
            }
            Self::MissingFinalFlag { stream_name } => {
                write!(f, "WavPack 流 {stream_name} 末块缺少结束块标志位")
            }
            Self::Md5Mismatch { recorded, computed } => {
                write!(
                    f,
                    "WavPack MD5 完整性校验失败：记录值 {}，实算值 {}",
                    format_md5_hex(recorded),
                    format_md5_hex(computed)
                )
            }
        }
    }
}

impl std::error::Error for WavPackSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WavPackFlags(u32);

impl WavPackFlags {
    pub fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn bytes_per_sample(self) -> u8 {
        ((self.0 & FLAG_BYTES_PER_SAMPLE_MASK) as u8).saturating_add(1)
    }

    pub fn bits_per_sample(self) -> u8 {
        self.bytes_per_sample().saturating_mul(8)
    }

    pub fn is_mono(self) -> bool {
        (self.0 & FLAG_MONO) != 0
    }

    pub fn is_hybrid(self) -> bool {
        (self.0 & FLAG_HYBRID) != 0
    }

    pub fn is_joint_stereo(self) -> bool {
        (self.0 & FLAG_JOINT_STEREO) != 0
    }

    pub fn is_cross_decorrelation(self) -> bool {
        (self.0 & FLAG_CROSS_DECORR) != 0
    }

    pub fn is_hybrid_noise_shaping(self) -> bool {
        (self.0 & FLAG_HYBRID_SHAPE) != 0
    }

    pub fn is_float(self) -> bool {
        (self.0 & FLAG_FLOAT_DATA) != 0
    }

    pub fn is_int32_extended(self) -> bool {
        (self.0 & FLAG_INT32_DATA) != 0
    }

    pub fn is_hybrid_bitrate_control(self) -> bool {
        (self.0 & FLAG_HYBRID_BITRATE) != 0
    }

    pub fn is_hybrid_noise_balanced(self) -> bool {
        (self.0 & FLAG_HYBRID_BALANCE) != 0
    }

    pub fn is_initial_block(self) -> bool {
        (self.0 & FLAG_INITIAL_BLOCK) != 0
    }

    pub fn is_final_block(self) -> bool {
        (self.0 & FLAG_FINAL_BLOCK) != 0
    }

    pub fn left_shift(self) -> u8 {
        ((self.0 & FLAG_LEFT_SHIFT_MASK) >> FLAG_LEFT_SHIFT_SHIFT) as u8
    }

    pub fn max_magnitude(self) -> u8 {
        ((self.0 & FLAG_MAGNITUDE_MASK) >> FLAG_MAGNITUDE_SHIFT) as u8
    }

    pub fn sample_rate_index(self) -> u8 {
        ((self.0 & FLAG_SRATE_MASK) >> FLAG_SRATE_SHIFT) as u8
    }

    pub fn standard_sample_rate(self) -> Option<u32> {
        let idx = usize::from(self.sample_rate_index());
        SAMPLE_RATE_TABLE.get(idx).copied()
    }

    pub fn is_false_stereo(self) -> bool {
        (self.0 & FLAG_FALSE_STEREO) != 0
    }

    pub fn is_dsd(self) -> bool {
        (self.0 & FLAG_DSD_AUDIO) != 0
    }

    pub fn has_block_checksum(self) -> bool {
        (self.0 & FLAG_HAS_CHECKSUM) != 0
    }

    pub fn has_reserved_bit(self) -> bool {
        (self.0 & FLAG_RESERVED_BIT) != 0
    }

    pub fn compatibility_bits(self) -> u32 {
        self.0 & COMPAT_FLAG_MASK
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavPackBlockHeader {
    pub ck_id: [u8; 4],
    pub ck_size: u32,
    pub version: u16,
    pub track_no: u8,
    pub index_no: u8,
    pub total_samples: u32,
    pub block_index: u32,
    pub block_samples: u32,
    pub flags: WavPackFlags,
    pub crc: u32,
}

impl WavPackBlockHeader {
    pub fn total_block_size(&self) -> Result<usize, WavPackSpecError> {
        let raw = u64::from(self.ck_size).saturating_add(8);
        usize::try_from(raw).map_err(|_| WavPackSpecError::InvalidChunkSize {
            ck_size: self.ck_size,
        })
    }

    pub fn payload_size(&self) -> usize {
        self.ck_size.saturating_sub(WAVPACK_MIN_CK_SIZE) as usize
    }

    pub fn is_total_samples_unknown(&self) -> bool {
        self.total_samples == UNKNOWN_TOTAL_SAMPLES
    }

    pub fn encode(&self) -> [u8; WAVPACK_HEADER_SIZE] {
        let mut out = [0u8; WAVPACK_HEADER_SIZE];
        out[0..4].copy_from_slice(&self.ck_id);
        out[4..8].copy_from_slice(&self.ck_size.to_le_bytes());
        out[8..10].copy_from_slice(&self.version.to_le_bytes());
        out[10] = self.track_no;
        out[11] = self.index_no;
        out[12..16].copy_from_slice(&self.total_samples.to_le_bytes());
        out[16..20].copy_from_slice(&self.block_index.to_le_bytes());
        out[20..24].copy_from_slice(&self.block_samples.to_le_bytes());
        out[24..28].copy_from_slice(&self.flags.bits().to_le_bytes());
        out[28..32].copy_from_slice(&self.crc.to_le_bytes());
        out
    }
}

pub fn parse_block_header(bytes: &[u8]) -> Result<WavPackBlockHeader, WavPackSpecError> {
    if bytes.len() < WAVPACK_HEADER_SIZE {
        return Err(WavPackSpecError::BufferTooShort {
            needed: WAVPACK_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    let ck_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if ck_id != WAVPACK_MAGIC {
        return Err(WavPackSpecError::InvalidMagic { found: ck_id });
    }
    let ck_size = read_u32_le(bytes, 4)?;
    if ck_size < WAVPACK_MIN_CK_SIZE {
        return Err(WavPackSpecError::InvalidChunkSize { ck_size });
    }
    let version = read_u16_le(bytes, 8)?;
    if !(0x0402..=0x0410).contains(&version) {
        return Err(WavPackSpecError::UnsupportedVersion { version });
    }
    let track_no = bytes[10];
    let index_no = bytes[11];
    let total_samples = read_u32_le(bytes, 12)?;
    let block_index = read_u32_le(bytes, 16)?;
    let block_samples = read_u32_le(bytes, 20)?;
    let flag_bits = read_u32_le(bytes, 24)?;
    let flags = WavPackFlags::from_bits(flag_bits);
    if flags.has_reserved_bit() {
        return Err(WavPackSpecError::ReservedFlagSet { flags: flag_bits });
    }
    let crc = read_u32_le(bytes, 28)?;
    Ok(WavPackBlockHeader {
        ck_id,
        ck_size,
        version,
        track_no,
        index_no,
        total_samples,
        block_index,
        block_samples,
        flags,
        crc,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WavPackSubBlockId {
    Dummy,
    EncoderInfo,
    DecorrTerms,
    DecorrWeights,
    DecorrSamples,
    EntropyVars,
    HybridProfile,
    ShapingWeights,
    FloatInfo,
    Int32Info,
    WvBitstream,
    WvcBitstream,
    WvxBitstream,
    ChannelInfo,
    DsdBlock,
    RiffHeader,
    RiffTrailer,
    AltHeader,
    AltTrailer,
    ConfigBlock,
    Md5Checksum,
    SampleRate,
    AltExtension,
    AltMd5Checksum,
    NewConfigBlock,
    ChannelIdentities,
    BlockChecksum,
    Unknown(u8),
}

impl WavPackSubBlockId {
    pub fn from_raw(raw: u8) -> Self {
        match raw & SUBBLOCK_ID_MASK {
            0x00 => Self::Dummy,
            0x01 => Self::EncoderInfo,
            0x02 => Self::DecorrTerms,
            0x03 => Self::DecorrWeights,
            0x04 => Self::DecorrSamples,
            0x05 => Self::EntropyVars,
            0x06 => Self::HybridProfile,
            0x07 => Self::ShapingWeights,
            0x08 => Self::FloatInfo,
            0x09 => Self::Int32Info,
            0x0A => Self::WvBitstream,
            0x0B => Self::WvcBitstream,
            0x0C => Self::WvxBitstream,
            0x0D => Self::ChannelInfo,
            0x0E => Self::DsdBlock,
            0x21 => Self::RiffHeader,
            0x22 => Self::RiffTrailer,
            0x23 => Self::AltHeader,
            0x24 => Self::AltTrailer,
            0x25 => Self::ConfigBlock,
            0x26 => Self::Md5Checksum,
            0x27 => Self::SampleRate,
            0x28 => Self::AltExtension,
            0x29 => Self::AltMd5Checksum,
            0x2A => Self::NewConfigBlock,
            0x2B => Self::ChannelIdentities,
            0x2F => Self::BlockChecksum,
            other => Self::Unknown(other),
        }
    }

    pub fn raw(self) -> u8 {
        match self {
            Self::Dummy => 0x00,
            Self::EncoderInfo => 0x01,
            Self::DecorrTerms => 0x02,
            Self::DecorrWeights => 0x03,
            Self::DecorrSamples => 0x04,
            Self::EntropyVars => 0x05,
            Self::HybridProfile => 0x06,
            Self::ShapingWeights => 0x07,
            Self::FloatInfo => 0x08,
            Self::Int32Info => 0x09,
            Self::WvBitstream => 0x0A,
            Self::WvcBitstream => 0x0B,
            Self::WvxBitstream => 0x0C,
            Self::ChannelInfo => 0x0D,
            Self::DsdBlock => 0x0E,
            Self::RiffHeader => 0x21,
            Self::RiffTrailer => 0x22,
            Self::AltHeader => 0x23,
            Self::AltTrailer => 0x24,
            Self::ConfigBlock => 0x25,
            Self::Md5Checksum => 0x26,
            Self::SampleRate => 0x27,
            Self::AltExtension => 0x28,
            Self::AltMd5Checksum => 0x29,
            Self::NewConfigBlock => 0x2A,
            Self::ChannelIdentities => 0x2B,
            Self::BlockChecksum => 0x2F,
            Self::Unknown(v) => v & SUBBLOCK_ID_MASK,
        }
    }

    pub fn is_optional(self) -> bool {
        (self.raw() & 0x20) != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavPackSubBlock {
    pub id: WavPackSubBlockId,
    pub odd_size: bool,
    pub large_size: bool,
    pub data: Vec<u8>,
}

impl WavPackSubBlock {
    pub fn encode(&self) -> Vec<u8> {
        let mut header_id = self.id.raw() & SUBBLOCK_ID_MASK;
        let odd = (self.data.len() % 2) == 1;
        if odd {
            header_id |= SUBBLOCK_ODD_SIZE;
        }
        let word_count = self.data.len().div_ceil(2);
        let use_large = self.large_size || word_count > usize::from(u8::MAX);
        if use_large {
            header_id |= SUBBLOCK_LARGE_SIZE;
        }
        let mut out = Vec::with_capacity(self.data.len().saturating_add(8));
        out.push(header_id);
        if use_large {
            out.push((word_count & 0xFF) as u8);
            out.push(((word_count >> 8) & 0xFF) as u8);
            out.push(((word_count >> 16) & 0xFF) as u8);
        } else {
            out.push((word_count & 0xFF) as u8);
        }
        out.extend_from_slice(&self.data);
        if odd {
            out.push(0);
        }
        out
    }
}

pub fn parse_sub_blocks(payload: &[u8]) -> Result<Vec<WavPackSubBlock>, WavPackSpecError> {
    let mut blocks = Vec::new();
    let mut cursor = 0usize;
    while cursor < payload.len() {
        let raw_id = payload[cursor];
        let odd_size = (raw_id & SUBBLOCK_ODD_SIZE) != 0;
        let large_size = (raw_id & SUBBLOCK_LARGE_SIZE) != 0;
        let header_len = if large_size { 4usize } else { 2usize };
        let remaining = payload.len().saturating_sub(cursor);
        if remaining < header_len {
            return Err(WavPackSpecError::SubBlockTruncated {
                offset: cursor,
                needed: header_len,
                actual: remaining,
            });
        }
        let word_count = if large_size {
            usize::from(payload[cursor + 1])
                | (usize::from(payload[cursor + 2]) << 8)
                | (usize::from(payload[cursor + 3]) << 16)
        } else {
            usize::from(payload[cursor + 1])
        };
        let padded_bytes = word_count.saturating_mul(2);
        if odd_size && padded_bytes == 0 {
            return Err(WavPackSpecError::InvalidOddSizeSubBlock { offset: cursor });
        }
        let total_sub_len = header_len.saturating_add(padded_bytes);
        if remaining < total_sub_len {
            return Err(WavPackSpecError::SubBlockTruncated {
                offset: cursor,
                needed: total_sub_len,
                actual: remaining,
            });
        }
        let data_len = if odd_size {
            padded_bytes.saturating_sub(1)
        } else {
            padded_bytes
        };
        let data_start = cursor.saturating_add(header_len);
        let data_end = data_start.saturating_add(data_len);
        blocks.push(WavPackSubBlock {
            id: WavPackSubBlockId::from_raw(raw_id),
            odd_size,
            large_size,
            data: payload[data_start..data_end].to_vec(),
        });
        cursor = cursor.saturating_add(total_sub_len);
    }
    Ok(blocks)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavPackBlock {
    pub header: WavPackBlockHeader,
    pub sub_blocks: Vec<WavPackSubBlock>,
}

impl WavPackBlock {
    pub fn has_sub_block(&self, target: WavPackSubBlockId) -> bool {
        self.sub_blocks.iter().any(|sb| sb.id == target)
    }

    pub fn custom_sample_rate(&self) -> Result<Option<u32>, WavPackSpecError> {
        for sb in &self.sub_blocks {
            if sb.id == WavPackSubBlockId::SampleRate {
                if sb.data.len() != 3 {
                    return Err(WavPackSpecError::InvalidCustomSampleRateLength {
                        actual: sb.data.len(),
                    });
                }
                let rate = u32::from(sb.data[0])
                    | (u32::from(sb.data[1]) << 8)
                    | (u32::from(sb.data[2]) << 16);
                return Ok(Some(rate));
            }
        }
        Ok(None)
    }

    pub fn effective_sample_rate(&self) -> Result<Option<u32>, WavPackSpecError> {
        if self.header.flags.sample_rate_index() == 15 {
            self.custom_sample_rate()
        } else {
            Ok(self.header.flags.standard_sample_rate())
        }
    }

    pub fn md5_digest(&self) -> Result<Option<[u8; 16]>, WavPackSpecError> {
        let mut found: Option<[u8; 16]> = None;
        for sb in &self.sub_blocks {
            if sb.id == WavPackSubBlockId::Md5Checksum {
                if sb.data.len() != 16 {
                    return Err(WavPackSpecError::InvalidMd5Length {
                        actual: sb.data.len(),
                    });
                }
                let mut digest = [0u8; 16];
                digest.copy_from_slice(&sb.data);
                if let Some(prev) = found {
                    if prev != digest {
                        return Err(WavPackSpecError::ConflictingMd5Digests {
                            first: prev,
                            second: digest,
                        });
                    }
                } else {
                    found = Some(digest);
                }
            }
        }
        Ok(found)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut payload = Vec::new();
        for sb in &self.sub_blocks {
            payload.extend_from_slice(&sb.encode());
        }
        let mut header = self.header.clone();
        header.ck_size = WAVPACK_MIN_CK_SIZE.saturating_add(payload.len() as u32);
        let mut out = Vec::with_capacity(WAVPACK_HEADER_SIZE.saturating_add(payload.len()));
        out.extend_from_slice(&header.encode());
        out.extend_from_slice(&payload);
        out
    }
}

pub fn parse_stream(bytes: &[u8]) -> Result<Vec<WavPackBlock>, WavPackSpecError> {
    let mut blocks = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let slice = &bytes[offset..];
        let header = parse_block_header(slice)?;
        let total_size = header.total_block_size()?;
        if slice.len() < total_size {
            return Err(WavPackSpecError::BlockLengthOverflow {
                offset,
                block_size: total_size,
                total_len: bytes.len(),
            });
        }
        let payload = &slice[WAVPACK_HEADER_SIZE..total_size];
        let sub_blocks = parse_sub_blocks(payload)?;
        blocks.push(WavPackBlock { header, sub_blocks });
        offset = offset.saturating_add(total_size);
    }
    Ok(blocks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairStatus {
    MatchedLossless,
    LossyOnlyNoCorrection,
    MismatchDetected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PairMismatchKind {
    VersionMismatch,
    TotalSamplesMismatch,
    BlockSamplesMismatch,
    CompatibilityFlagsMismatch,
    CrcMismatch,
    MissingWvBitstream,
    MissingWvcBitstream,
    MissingCorrectionBlock,
    ExtraCorrectionBlock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairMismatchRecord {
    pub block_index: u32,
    pub kind: PairMismatchKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Md5IntegrityStatus {
    Verified {
        digest: [u8; 16],
    },
    Missing,
    Mismatch {
        recorded: [u8; 16],
        computed: [u8; 16],
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridPairAuditReport {
    pub status: PairStatus,
    pub wv_block_count: usize,
    pub wvc_block_count: usize,
    pub paired_block_count: usize,
    pub missing_wvc_indices: BTreeSet<u32>,
    pub extra_wvc_indices: BTreeSet<u32>,
    pub mismatches: Vec<PairMismatchRecord>,
    pub recorded_md5: Option<[u8; 16]>,
    pub md5_status: Md5IntegrityStatus,
}

pub fn validate_sequence_continuity(
    stream_name: &str,
    blocks: &[WavPackBlock],
) -> Result<(), WavPackSpecError> {
    if blocks.is_empty() {
        return Err(WavPackSpecError::EmptyStream {
            stream_name: stream_name.to_owned(),
        });
    }
    if let Some(first) = blocks.first()
        && !first.header.flags.is_initial_block()
    {
        return Err(WavPackSpecError::MissingInitialFlag {
            stream_name: stream_name.to_owned(),
        });
    }
    if let Some(last) = blocks.last()
        && !last.header.flags.is_final_block()
    {
        return Err(WavPackSpecError::MissingFinalFlag {
            stream_name: stream_name.to_owned(),
        });
    }
    let mut prev_end: Option<u64> = None;
    for block in blocks {
        if !block.header.flags.is_hybrid() {
            return Err(WavPackSpecError::NonHybridBlock {
                stream_name: stream_name.to_owned(),
                block_index: block.header.block_index,
            });
        }
        if let Some(end) = prev_end
            && u64::from(block.header.block_index) != end
        {
            return Err(WavPackSpecError::SequenceDiscontinuity {
                stream_name: stream_name.to_owned(),
                previous_end: end,
                actual_start: block.header.block_index,
            });
        }
        prev_end =
            Some(u64::from(block.header.block_index) + u64::from(block.header.block_samples));
    }
    Ok(())
}

pub fn extract_stream_md5(blocks: &[WavPackBlock]) -> Result<Option<[u8; 16]>, WavPackSpecError> {
    let mut stream_md5: Option<[u8; 16]> = None;
    for block in blocks {
        if let Some(digest) = block.md5_digest()? {
            if let Some(prev) = stream_md5 {
                if prev != digest {
                    return Err(WavPackSpecError::ConflictingMd5Digests {
                        first: prev,
                        second: digest,
                    });
                }
            } else {
                stream_md5 = Some(digest);
            }
        }
    }
    Ok(stream_md5)
}

pub fn audit_hybrid_pair(
    wv_blocks: &[WavPackBlock],
    wvc_blocks: Option<&[WavPackBlock]>,
    pcm_payload: Option<&[u8]>,
) -> Result<HybridPairAuditReport, WavPackSpecError> {
    validate_sequence_continuity(".wv", wv_blocks)?;
    let recorded_md5 = extract_stream_md5(wv_blocks)?;
    let md5_status = match (recorded_md5, pcm_payload) {
        (None, _) => Md5IntegrityStatus::Missing,
        (Some(digest), None) => Md5IntegrityStatus::Verified { digest },
        (Some(recorded), Some(pcm)) => {
            let computed = compute_md5(pcm);
            if computed == recorded {
                Md5IntegrityStatus::Verified { digest: recorded }
            } else {
                Md5IntegrityStatus::Mismatch { recorded, computed }
            }
        }
    };

    let Some(corr_blocks) = wvc_blocks else {
        let mut missing_wvc_indices = BTreeSet::new();
        for b in wv_blocks {
            missing_wvc_indices.insert(b.header.block_index);
        }
        let status = match md5_status {
            Md5IntegrityStatus::Mismatch { .. } => PairStatus::MismatchDetected,
            _ => PairStatus::LossyOnlyNoCorrection,
        };
        return Ok(HybridPairAuditReport {
            status,
            wv_block_count: wv_blocks.len(),
            wvc_block_count: 0,
            paired_block_count: 0,
            missing_wvc_indices,
            extra_wvc_indices: BTreeSet::new(),
            mismatches: Vec::new(),
            recorded_md5,
            md5_status,
        });
    };

    validate_sequence_continuity(".wvc", corr_blocks)?;

    let mut wv_map: BTreeMap<u32, &WavPackBlock> = BTreeMap::new();
    for block in wv_blocks {
        wv_map.insert(block.header.block_index, block);
    }
    let mut wvc_map: BTreeMap<u32, &WavPackBlock> = BTreeMap::new();
    for block in corr_blocks {
        wvc_map.insert(block.header.block_index, block);
    }

    let mut missing_wvc_indices = BTreeSet::new();
    let mut extra_wvc_indices = BTreeSet::new();
    let mut mismatches = Vec::new();
    let mut paired_block_count = 0usize;

    for (idx, wv) in &wv_map {
        let Some(wvc) = wvc_map.get(idx) else {
            missing_wvc_indices.insert(*idx);
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::MissingCorrectionBlock,
                message: format!("块索引 {idx} 缺少对应的 .wvc 修正块"),
            });
            continue;
        };
        paired_block_count = paired_block_count.saturating_add(1);
        if wv.header.version != wvc.header.version {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::VersionMismatch,
                message: format!(
                    "块索引 {idx} 版本不一致：.wv=0x{:04X}，.wvc=0x{:04X}",
                    wv.header.version, wvc.header.version
                ),
            });
        }
        let samples_mismatch = !wv.header.is_total_samples_unknown()
            && !wvc.header.is_total_samples_unknown()
            && wv.header.total_samples != wvc.header.total_samples;
        if samples_mismatch {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::TotalSamplesMismatch,
                message: format!(
                    "块索引 {idx} 总采样数不一致：.wv={}，.wvc={}",
                    wv.header.total_samples, wvc.header.total_samples
                ),
            });
        }
        if wv.header.block_samples != wvc.header.block_samples {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::BlockSamplesMismatch,
                message: format!(
                    "块索引 {idx} 块内采样数不一致：.wv={}，.wvc={}",
                    wv.header.block_samples, wvc.header.block_samples
                ),
            });
        }
        if wv.header.flags.compatibility_bits() != wvc.header.flags.compatibility_bits() {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::CompatibilityFlagsMismatch,
                message: format!(
                    "块索引 {idx} 兼容标志位不一致：.wv=0x{:08X}，.wvc=0x{:08X}",
                    wv.header.flags.compatibility_bits(),
                    wvc.header.flags.compatibility_bits()
                ),
            });
        }
        if wv.header.crc != wvc.header.crc {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::CrcMismatch,
                message: format!(
                    "块索引 {idx} CRC-32 不一致：.wv=0x{:08X}，.wvc=0x{:08X}",
                    wv.header.crc, wvc.header.crc
                ),
            });
        }
        if !wv.has_sub_block(WavPackSubBlockId::WvBitstream) {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::MissingWvBitstream,
                message: format!("块索引 {idx} 的 .wv 块缺少 WvBitstream 子块"),
            });
        }
        if !wvc.has_sub_block(WavPackSubBlockId::WvcBitstream) {
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::MissingWvcBitstream,
                message: format!("块索引 {idx} 的 .wvc 块缺少 WvcBitstream 子块"),
            });
        }
    }

    for idx in wvc_map.keys() {
        if !wv_map.contains_key(idx) {
            extra_wvc_indices.insert(*idx);
            mismatches.push(PairMismatchRecord {
                block_index: *idx,
                kind: PairMismatchKind::ExtraCorrectionBlock,
                message: format!("块索引 {idx} 存在多余的 .wvc 修正块"),
            });
        }
    }

    let md5_failed = matches!(md5_status, Md5IntegrityStatus::Mismatch { .. });
    let status = if mismatches.is_empty() && !md5_failed {
        PairStatus::MatchedLossless
    } else {
        PairStatus::MismatchDetected
    };

    Ok(HybridPairAuditReport {
        status,
        wv_block_count: wv_blocks.len(),
        wvc_block_count: corr_blocks.len(),
        paired_block_count,
        missing_wvc_indices,
        extra_wvc_indices,
        mismatches,
        recorded_md5,
        md5_status,
    })
}

pub fn verify_md5_digest(recorded: [u8; 16], pcm_payload: &[u8]) -> Result<(), WavPackSpecError> {
    let computed = compute_md5(pcm_payload);
    if computed == recorded {
        Ok(())
    } else {
        Err(WavPackSpecError::Md5Mismatch { recorded, computed })
    }
}

pub fn compute_md5(input: &[u8]) -> [u8; 16] {
    let mut state: [u32; 4] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len().saturating_add(72));
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (slot, word) in m.iter_mut().zip(chunk.chunks_exact(4)) {
            *slot = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        }
        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        for i in 0..64usize {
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
                .wrapping_add(MD5_K_TABLE[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(MD5_SHIFT_TABLE[i]));
            a = temp;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&state[0].to_le_bytes());
    digest[4..8].copy_from_slice(&state[1].to_le_bytes());
    digest[8..12].copy_from_slice(&state[2].to_le_bytes());
    digest[12..16].copy_from_slice(&state[3].to_le_bytes());
    digest
}

pub fn format_md5_hex(digest: &[u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, WavPackSpecError> {
    let end = offset.saturating_add(2);
    if bytes.len() < end {
        return Err(WavPackSpecError::BufferTooShort {
            needed: end,
            actual: bytes.len(),
        });
    }
    Ok(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, WavPackSpecError> {
    let end = offset.saturating_add(4);
    if bytes.len() < end {
        return Err(WavPackSpecError::BufferTooShort {
            needed: end,
            actual: bytes.len(),
        });
    }
    Ok(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

#[cfg(test)]
mod tests;
