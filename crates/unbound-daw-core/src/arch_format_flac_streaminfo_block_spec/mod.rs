use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FLAC_MAGIC: [u8; 4] = *b"fLaC";
const HEADER_LEN: usize = 4;
const STREAMINFO_LEN: usize = 34;
const STREAMINFO_LEN_U32: u32 = 34;
const MIN_BLOCK_SIZE: u16 = 16;
const MAX_BLOCK_SIZE: u16 = 65535;
const MIN_SAMPLE_RATE: u32 = 1;
const MAX_SAMPLE_RATE: u32 = 655350;
const MIN_CHANNELS: u8 = 1;
const MAX_CHANNELS: u8 = 8;
const MIN_BITS_PER_SAMPLE: u8 = 4;
const MAX_BITS_PER_SAMPLE: u8 = 32;
const MAX_TOTAL_SAMPLES: u64 = (1_u64 << 36) - 1;
const MAX_U24: u32 = 0x00FF_FFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacSpecError {
    InvalidMagicHeader,
    InputTooShort {
        required: usize,
        actual: usize,
    },
    FirstBlockNotStreaminfo {
        block_type: u8,
    },
    ForbiddenBlockType,
    InvalidStreaminfoLength {
        actual: u32,
    },
    BlockSizeBelowMinimum {
        min_block_size: u16,
        max_block_size: u16,
    },
    BlockSizeOrderInvalid {
        min_block_size: u16,
        max_block_size: u16,
    },
    FrameSizeOrderInvalid {
        min_frame_size: u32,
        max_frame_size: u32,
    },
    FrameSizeOverflow {
        min_frame_size: u32,
        max_frame_size: u32,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidChannels {
        channels: u8,
    },
    InvalidBitsPerSample {
        bits_per_sample: u8,
    },
    TotalSamplesOverflow {
        total_samples: u64,
    },
    DuplicateStreaminfoBlock,
    MetadataBlockTruncated {
        block_type: u8,
        required: usize,
        actual: usize,
    },
}

impl fmt::Display for FlacSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagicHeader => write!(f, "FLAC 魔数无效，必须为 fLaC"),
            Self::InputTooShort { required, actual } => {
                write!(
                    f,
                    "输入字节长度不足：至少需要 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::FirstBlockNotStreaminfo { block_type } => {
                write!(
                    f,
                    "首个元数据块必须为 STREAMINFO，实际类型编号为 {block_type}"
                )
            }
            Self::ForbiddenBlockType => write!(f, "检测到非法元数据块类型编号 127"),
            Self::InvalidStreaminfoLength { actual } => {
                write!(f, "STREAMINFO 载荷长度必须为 34 字节，实际为 {actual} 字节")
            }
            Self::BlockSizeBelowMinimum {
                min_block_size,
                max_block_size,
            } => {
                write!(
                    f,
                    "块大小低于规范下限 16：最小块大小={min_block_size}，最大块大小={max_block_size}"
                )
            }
            Self::BlockSizeOrderInvalid {
                min_block_size,
                max_block_size,
            } => {
                write!(
                    f,
                    "最小块大小大于最大块大小：最小={min_block_size}，最大={max_block_size}"
                )
            }
            Self::FrameSizeOrderInvalid {
                min_frame_size,
                max_frame_size,
            } => {
                write!(
                    f,
                    "最小帧字节数大于最大帧字节数：最小={min_frame_size}，最大={max_frame_size}"
                )
            }
            Self::FrameSizeOverflow {
                min_frame_size,
                max_frame_size,
            } => {
                write!(
                    f,
                    "帧字节数超出 24 位无符号上限：最小={min_frame_size}，最大={max_frame_size}"
                )
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "采样率超出有效范围 1..=655350 Hz：实际为 {sample_rate} Hz"
                )
            }
            Self::InvalidChannels { channels } => {
                write!(f, "声道数超出有效范围 1..=8：实际为 {channels}")
            }
            Self::InvalidBitsPerSample { bits_per_sample } => {
                write!(f, "位深超出有效范围 4..=32 位：实际为 {bits_per_sample} 位")
            }
            Self::TotalSamplesOverflow { total_samples } => {
                write!(f, "总采样点数超出 36 位上限：实际为 {total_samples}")
            }
            Self::DuplicateStreaminfoBlock => write!(f, "元数据流中出现重复的 STREAMINFO 块"),
            Self::MetadataBlockTruncated {
                block_type,
                required,
                actual,
            } => {
                write!(
                    f,
                    "元数据块类型 {block_type} 载荷被截断：需要 {required} 字节，实际剩余 {actual} 字节"
                )
            }
        }
    }
}

impl Error for FlacSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetadataBlockKind {
    Streaminfo,
    Padding,
    Application,
    Seektable,
    VorbisComment,
    Cuesheet,
    Picture,
    Reserved(u8),
}

impl MetadataBlockKind {
    pub fn from_raw(raw_type: u8) -> Result<Self, FlacSpecError> {
        match raw_type {
            0 => Ok(Self::Streaminfo),
            1 => Ok(Self::Padding),
            2 => Ok(Self::Application),
            3 => Ok(Self::Seektable),
            4 => Ok(Self::VorbisComment),
            5 => Ok(Self::Cuesheet),
            6 => Ok(Self::Picture),
            7..=126 => Ok(Self::Reserved(raw_type)),
            _ => Err(FlacSpecError::ForbiddenBlockType),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataBlockHeader {
    pub is_last: bool,
    pub kind: MetadataBlockKind,
    pub raw_type: u8,
    pub payload_len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreaminfoBlock {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_signature: [u8; 16],
}

impl StreaminfoBlock {
    pub fn is_fixed_block_size(&self) -> bool {
        self.min_block_size == self.max_block_size
    }

    pub fn has_md5_signature(&self) -> bool {
        self.md5_signature.iter().any(|byte| *byte != 0)
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        if self.total_samples == 0 || self.sample_rate == 0 {
            None
        } else {
            Some(self.total_samples as f64 / self.sample_rate as f64)
        }
    }

    pub fn bytes_per_sample_container(&self) -> usize {
        usize::from(self.bits_per_sample).div_ceil(8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacStreaminfoLimits {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub min_channels: u8,
    pub max_channels: u8,
    pub min_bits_per_sample: u8,
    pub max_bits_per_sample: u8,
    pub max_total_samples: u64,
    pub streaminfo_payload_len: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacContainerSummary {
    pub first_header: MetadataBlockHeader,
    pub streaminfo: StreaminfoBlock,
    pub block_counts: BTreeMap<u8, usize>,
    pub seen_types: BTreeSet<u8>,
}

pub fn flac_streaminfo_limits() -> FlacStreaminfoLimits {
    FlacStreaminfoLimits {
        min_block_size: MIN_BLOCK_SIZE,
        max_block_size: MAX_BLOCK_SIZE,
        min_sample_rate: MIN_SAMPLE_RATE,
        max_sample_rate: MAX_SAMPLE_RATE,
        min_channels: MIN_CHANNELS,
        max_channels: MAX_CHANNELS,
        min_bits_per_sample: MIN_BITS_PER_SAMPLE,
        max_bits_per_sample: MAX_BITS_PER_SAMPLE,
        max_total_samples: MAX_TOTAL_SAMPLES,
        streaminfo_payload_len: STREAMINFO_LEN_U32,
    }
}

pub fn parse_flac_magic(bytes: &[u8]) -> Result<(), FlacSpecError> {
    if bytes.len() < FLAC_MAGIC.len() {
        return Err(FlacSpecError::InputTooShort {
            required: FLAC_MAGIC.len(),
            actual: bytes.len(),
        });
    }
    if bytes[0..4] != FLAC_MAGIC {
        return Err(FlacSpecError::InvalidMagicHeader);
    }
    Ok(())
}

pub fn parse_metadata_block_header(bytes: &[u8]) -> Result<MetadataBlockHeader, FlacSpecError> {
    if bytes.len() < HEADER_LEN {
        return Err(FlacSpecError::InputTooShort {
            required: HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let is_last = (bytes[0] & 0x80) != 0;
    let raw_type = bytes[0] & 0x7F;
    let kind = MetadataBlockKind::from_raw(raw_type)?;
    let payload_len =
        (u32::from(bytes[1]) << 16) | (u32::from(bytes[2]) << 8) | u32::from(bytes[3]);
    Ok(MetadataBlockHeader {
        is_last,
        kind,
        raw_type,
        payload_len,
    })
}

pub fn validate_streaminfo(info: &StreaminfoBlock) -> Result<(), FlacSpecError> {
    if info.min_block_size < MIN_BLOCK_SIZE || info.max_block_size < MIN_BLOCK_SIZE {
        return Err(FlacSpecError::BlockSizeBelowMinimum {
            min_block_size: info.min_block_size,
            max_block_size: info.max_block_size,
        });
    }
    if info.min_block_size > info.max_block_size {
        return Err(FlacSpecError::BlockSizeOrderInvalid {
            min_block_size: info.min_block_size,
            max_block_size: info.max_block_size,
        });
    }
    if info.min_frame_size > MAX_U24 || info.max_frame_size > MAX_U24 {
        return Err(FlacSpecError::FrameSizeOverflow {
            min_frame_size: info.min_frame_size,
            max_frame_size: info.max_frame_size,
        });
    }
    if info.min_frame_size != 0
        && info.max_frame_size != 0
        && info.min_frame_size > info.max_frame_size
    {
        return Err(FlacSpecError::FrameSizeOrderInvalid {
            min_frame_size: info.min_frame_size,
            max_frame_size: info.max_frame_size,
        });
    }
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&info.sample_rate) {
        return Err(FlacSpecError::InvalidSampleRate {
            sample_rate: info.sample_rate,
        });
    }
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&info.channels) {
        return Err(FlacSpecError::InvalidChannels {
            channels: info.channels,
        });
    }
    if !(MIN_BITS_PER_SAMPLE..=MAX_BITS_PER_SAMPLE).contains(&info.bits_per_sample) {
        return Err(FlacSpecError::InvalidBitsPerSample {
            bits_per_sample: info.bits_per_sample,
        });
    }
    if info.total_samples > MAX_TOTAL_SAMPLES {
        return Err(FlacSpecError::TotalSamplesOverflow {
            total_samples: info.total_samples,
        });
    }
    Ok(())
}

pub fn parse_streaminfo_payload(payload: &[u8]) -> Result<StreaminfoBlock, FlacSpecError> {
    if payload.len() != STREAMINFO_LEN {
        let actual = match u32::try_from(payload.len()) {
            Ok(len) => len,
            Err(_) => u32::MAX,
        };
        return Err(FlacSpecError::InvalidStreaminfoLength { actual });
    }
    let min_block_size = u16::from_be_bytes([payload[0], payload[1]]);
    let max_block_size = u16::from_be_bytes([payload[2], payload[3]]);
    let min_frame_size =
        (u32::from(payload[4]) << 16) | (u32::from(payload[5]) << 8) | u32::from(payload[6]);
    let max_frame_size =
        (u32::from(payload[7]) << 16) | (u32::from(payload[8]) << 8) | u32::from(payload[9]);
    let sample_rate = (u32::from(payload[10]) << 12)
        | (u32::from(payload[11]) << 4)
        | (u32::from(payload[12]) >> 4);
    let channels = ((payload[12] >> 1) & 0x07) + 1;
    let bits_per_sample = (((payload[12] & 0x01) << 4) | (payload[13] >> 4)) + 1;
    let total_samples = (u64::from(payload[13] & 0x0F) << 32)
        | (u64::from(payload[14]) << 24)
        | (u64::from(payload[15]) << 16)
        | (u64::from(payload[16]) << 8)
        | u64::from(payload[17]);

    let mut md5_signature = [0_u8; 16];
    md5_signature.copy_from_slice(&payload[18..34]);

    let info = StreaminfoBlock {
        min_block_size,
        max_block_size,
        min_frame_size,
        max_frame_size,
        sample_rate,
        channels,
        bits_per_sample,
        total_samples,
        md5_signature,
    };
    validate_streaminfo(&info)?;
    Ok(info)
}

pub fn encode_streaminfo_payload(info: &StreaminfoBlock) -> Result<[u8; 34], FlacSpecError> {
    validate_streaminfo(info)?;
    let mut out = [0_u8; 34];
    let min_block = info.min_block_size.to_be_bytes();
    let max_block = info.max_block_size.to_be_bytes();
    out[0] = min_block[0];
    out[1] = min_block[1];
    out[2] = max_block[0];
    out[3] = max_block[1];

    out[4] = ((info.min_frame_size >> 16) & 0xFF) as u8;
    out[5] = ((info.min_frame_size >> 8) & 0xFF) as u8;
    out[6] = (info.min_frame_size & 0xFF) as u8;

    out[7] = ((info.max_frame_size >> 16) & 0xFF) as u8;
    out[8] = ((info.max_frame_size >> 8) & 0xFF) as u8;
    out[9] = (info.max_frame_size & 0xFF) as u8;

    let ch_m1 = info.channels - 1;
    let bps_m1 = info.bits_per_sample - 1;
    out[10] = ((info.sample_rate >> 12) & 0xFF) as u8;
    out[11] = ((info.sample_rate >> 4) & 0xFF) as u8;
    out[12] =
        (((info.sample_rate & 0x0F) as u8) << 4) | ((ch_m1 & 0x07) << 1) | ((bps_m1 >> 4) & 0x01);
    out[13] = ((bps_m1 & 0x0F) << 4) | (((info.total_samples >> 32) & 0x0F) as u8);
    out[14] = ((info.total_samples >> 24) & 0xFF) as u8;
    out[15] = ((info.total_samples >> 16) & 0xFF) as u8;
    out[16] = ((info.total_samples >> 8) & 0xFF) as u8;
    out[17] = (info.total_samples & 0xFF) as u8;

    out[18..34].copy_from_slice(&info.md5_signature);
    Ok(out)
}

pub fn parse_flac_streaminfo_prefix(
    bytes: &[u8],
) -> Result<(MetadataBlockHeader, StreaminfoBlock), FlacSpecError> {
    parse_flac_magic(bytes)?;
    let min_prefix = FLAC_MAGIC.len() + HEADER_LEN;
    if bytes.len() < min_prefix {
        return Err(FlacSpecError::InputTooShort {
            required: min_prefix,
            actual: bytes.len(),
        });
    }
    let header = parse_metadata_block_header(&bytes[4..8])?;
    if header.kind != MetadataBlockKind::Streaminfo {
        return Err(FlacSpecError::FirstBlockNotStreaminfo {
            block_type: header.raw_type,
        });
    }
    if header.payload_len != STREAMINFO_LEN_U32 {
        return Err(FlacSpecError::InvalidStreaminfoLength {
            actual: header.payload_len,
        });
    }
    let total_required = FLAC_MAGIC.len() + HEADER_LEN + STREAMINFO_LEN;
    if bytes.len() < total_required {
        return Err(FlacSpecError::InputTooShort {
            required: total_required,
            actual: bytes.len(),
        });
    }
    let streaminfo = parse_streaminfo_payload(&bytes[8..42])?;
    Ok((header, streaminfo))
}

pub fn parse_flac_metadata_summary(bytes: &[u8]) -> Result<FlacContainerSummary, FlacSpecError> {
    let (first_header, streaminfo) = parse_flac_streaminfo_prefix(bytes)?;
    let mut block_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut seen_types: BTreeSet<u8> = BTreeSet::new();
    block_counts.insert(first_header.raw_type, 1);
    seen_types.insert(first_header.raw_type);

    let mut offset = FLAC_MAGIC.len() + HEADER_LEN + STREAMINFO_LEN;
    let mut reached_last = first_header.is_last;

    while !reached_last {
        if bytes.len() < offset + HEADER_LEN {
            return Err(FlacSpecError::InputTooShort {
                required: offset + HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let header = parse_metadata_block_header(&bytes[offset..offset + HEADER_LEN])?;
        if header.kind == MetadataBlockKind::Streaminfo {
            return Err(FlacSpecError::DuplicateStreaminfoBlock);
        }
        offset += HEADER_LEN;
        let payload_len = match usize::try_from(header.payload_len) {
            Ok(len) => len,
            Err(_) => usize::MAX,
        };
        let remaining = bytes.len().saturating_sub(offset);
        if remaining < payload_len {
            return Err(FlacSpecError::MetadataBlockTruncated {
                block_type: header.raw_type,
                required: payload_len,
                actual: remaining,
            });
        }
        offset += payload_len;
        *block_counts.entry(header.raw_type).or_insert(0) += 1;
        seen_types.insert(header.raw_type);
        reached_last = header.is_last;
    }

    Ok(FlacContainerSummary {
        first_header,
        streaminfo,
        block_counts,
        seen_types,
    })
}

#[cfg(test)]
mod tests;
