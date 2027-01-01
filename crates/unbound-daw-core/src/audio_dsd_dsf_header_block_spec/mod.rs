use std::error::Error;
use std::fmt;

const DSD_CHUNK_MAGIC: [u8; 4] = *b"DSD ";
const FMT_CHUNK_MAGIC: [u8; 4] = *b"fmt ";
const DATA_CHUNK_MAGIC: [u8; 4] = *b"data";
const ID3_HEADER_MAGIC: [u8; 3] = *b"ID3";

const DSD_CHUNK_SIZE: u64 = 28;
const FMT_CHUNK_SIZE: u64 = 52;
const DATA_HEADER_SIZE: u64 = 12;
const TOTAL_HEADER_SIZE: usize = 92;
const TOTAL_HEADER_SIZE_U64: u64 = 92;

const FORMAT_VERSION_V1: u32 = 1;
const FORMAT_ID_DSD_RAW: u32 = 0;
const BLOCK_SIZE_PER_CHANNEL_BYTES: u32 = 4096;
const BITS_PER_BYTE: u64 = 8;
const ID3V2_MIN_HEADER_BYTES: u64 = 10;

const ROLES_MONO: [DsfChannelRole; 1] = [DsfChannelRole::Center];
const ROLES_STEREO: [DsfChannelRole; 2] = [DsfChannelRole::FrontLeft, DsfChannelRole::FrontRight];
const ROLES_THREE: [DsfChannelRole; 3] = [
    DsfChannelRole::FrontLeft,
    DsfChannelRole::FrontRight,
    DsfChannelRole::Center,
];
const ROLES_QUAD: [DsfChannelRole; 4] = [
    DsfChannelRole::FrontLeft,
    DsfChannelRole::FrontRight,
    DsfChannelRole::BackLeft,
    DsfChannelRole::BackRight,
];
const ROLES_FOUR: [DsfChannelRole; 4] = [
    DsfChannelRole::FrontLeft,
    DsfChannelRole::FrontRight,
    DsfChannelRole::Center,
    DsfChannelRole::LowFrequency,
];
const ROLES_FIVE: [DsfChannelRole; 5] = [
    DsfChannelRole::FrontLeft,
    DsfChannelRole::FrontRight,
    DsfChannelRole::Center,
    DsfChannelRole::BackLeft,
    DsfChannelRole::BackRight,
];
const ROLES_FIVE_POINT_ONE: [DsfChannelRole; 6] = [
    DsfChannelRole::FrontLeft,
    DsfChannelRole::FrontRight,
    DsfChannelRole::Center,
    DsfChannelRole::LowFrequency,
    DsfChannelRole::BackLeft,
    DsfChannelRole::BackRight,
];

pub fn dsd_chunk_size() -> u64 {
    DSD_CHUNK_SIZE
}

pub fn fmt_chunk_size() -> u64 {
    FMT_CHUNK_SIZE
}

pub fn data_header_size() -> u64 {
    DATA_HEADER_SIZE
}

pub fn total_header_size() -> usize {
    TOTAL_HEADER_SIZE
}

pub fn block_size_per_channel() -> u32 {
    BLOCK_SIZE_PER_CHANNEL_BYTES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DsfSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidChunkMagic {
        expected: [u8; 4],
        actual: [u8; 4],
    },
    InvalidChunkSize {
        chunk: &'static str,
        expected: u64,
        actual: u64,
    },
    DataChunkSizeTooSmall {
        actual: u64,
    },
    TotalFileSizeTooSmall {
        total_file_size: u64,
        minimum_required: u64,
    },
    UnsupportedFormatVersion {
        version: u32,
    },
    UnsupportedFormatId {
        format_id: u32,
    },
    InvalidChannelType {
        channel_type: u32,
    },
    ChannelCountMismatch {
        channel_type: u32,
        expected: u32,
        actual: u32,
    },
    UnsupportedSampleRate {
        hz: u32,
    },
    InvalidBitOrderCode {
        bits_per_sample: u32,
    },
    InvalidBlockSize {
        actual: u32,
    },
    NonZeroReservedField {
        value: u32,
    },
    UnalignedAudioDataSize {
        audio_data_bytes: u64,
        frame_bytes: u64,
    },
    AudioDataTooShortForSamples {
        actual_blocks: u64,
        required_blocks: u64,
    },
    InvalidMetadataOffset {
        metadata_offset: u64,
        data_end_offset: u64,
        total_file_size: u64,
    },
    MetadataRegionTooShort {
        byte_len: u64,
    },
    NoMetadataDeclared,
    InvalidId3v2Header,
    Id3v2TagExceedsMetadataRegion {
        declared_tag_size: u64,
        available_bytes: u64,
    },
    BlockIndexOutOfRange {
        block_index: u64,
        total_blocks: u64,
    },
    ChannelIndexOutOfRange {
        channel_index: u32,
        channel_count: u32,
    },
    SampleIndexOutOfRange {
        sample_index: u64,
        sample_count: u64,
    },
    BitIndexOutOfRange {
        bit_index: u8,
    },
    ArithmeticOverflow,
}

impl fmt::Display for DsfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：需要至少 {expected} 字节，实际仅 {actual} 字节"
                )
            }
            Self::InvalidChunkMagic { expected, actual } => {
                write!(
                    f,
                    "块标识不匹配：期望 {:02X?}，实际 {:02X?}",
                    expected, actual
                )
            }
            Self::InvalidChunkSize {
                chunk,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "{chunk} 块大小非法：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::DataChunkSizeTooSmall { actual } => {
                write!(f, "数据块大小非法：至少需要 12 字节，实际为 {actual} 字节")
            }
            Self::TotalFileSizeTooSmall {
                total_file_size,
                minimum_required,
            } => {
                write!(
                    f,
                    "文件总长度过小：声明为 {total_file_size} 字节，至少需要 {minimum_required} 字节"
                )
            }
            Self::UnsupportedFormatVersion { version } => {
                write!(f, "不支持的格式版本号：{version}，仅支持版本 1")
            }
            Self::UnsupportedFormatId { format_id } => {
                write!(f, "不支持的格式标识：{format_id}，仅支持原始位流格式 0")
            }
            Self::InvalidChannelType { channel_type } => {
                write!(f, "非法的声道布局编码：{channel_type}，合法范围为 1 至 7")
            }
            Self::ChannelCountMismatch {
                channel_type,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "声道数与声道布局不匹配：布局编码 {channel_type} 需要 {expected} 声道，实际为 {actual} 声道"
                )
            }
            Self::UnsupportedSampleRate { hz } => {
                write!(f, "不支持的采样率：{hz} 赫兹")
            }
            Self::InvalidBitOrderCode { bits_per_sample } => {
                write!(
                    f,
                    "非法的位序标记值：{bits_per_sample}，仅支持 1（低位优先）或 8（高位优先）"
                )
            }
            Self::InvalidBlockSize { actual } => {
                write!(f, "每声道块大小非法：期望 4096 字节，实际为 {actual} 字节")
            }
            Self::NonZeroReservedField { value } => {
                write!(f, "保留字段必须为零，实际值为 {value}")
            }
            Self::UnalignedAudioDataSize {
                audio_data_bytes,
                frame_bytes,
            } => {
                write!(
                    f,
                    "音频载荷字节数 {audio_data_bytes} 未按交错块帧大小 {frame_bytes} 字节对齐"
                )
            }
            Self::AudioDataTooShortForSamples {
                actual_blocks,
                required_blocks,
            } => {
                write!(
                    f,
                    "音频块数不足以容纳声明采样数：实际 {actual_blocks} 块，至少需要 {required_blocks} 块"
                )
            }
            Self::InvalidMetadataOffset {
                metadata_offset,
                data_end_offset,
                total_file_size,
            } => {
                write!(
                    f,
                    "元数据偏移非法：偏移 {metadata_offset} 必须位于音频数据末尾 {data_end_offset} 与文件总长度 {total_file_size} 之间"
                )
            }
            Self::MetadataRegionTooShort { byte_len } => {
                write!(
                    f,
                    "元数据区域长度不足：至少需要 10 字节，实际仅 {byte_len} 字节"
                )
            }
            Self::NoMetadataDeclared => {
                write!(f, "文件头未声明元数据偏移，无法校验元数据头")
            }
            Self::InvalidId3v2Header => {
                write!(
                    f,
                    "元数据标签头格式非法，不符合标签头魔数或同步安全整数规则"
                )
            }
            Self::Id3v2TagExceedsMetadataRegion {
                declared_tag_size,
                available_bytes,
            } => {
                write!(
                    f,
                    "元数据标签声明长度 {declared_tag_size} 字节超出可用区域长度 {available_bytes} 字节"
                )
            }
            Self::BlockIndexOutOfRange {
                block_index,
                total_blocks,
            } => {
                write!(
                    f,
                    "块索引越界：请求索引 {block_index}，总块数为 {total_blocks}"
                )
            }
            Self::ChannelIndexOutOfRange {
                channel_index,
                channel_count,
            } => {
                write!(
                    f,
                    "声道索引越界：请求索引 {channel_index}，总声道数为 {channel_count}"
                )
            }
            Self::SampleIndexOutOfRange {
                sample_index,
                sample_count,
            } => {
                write!(
                    f,
                    "采样索引越界：请求索引 {sample_index}，总采样数为 {sample_count}"
                )
            }
            Self::BitIndexOutOfRange { bit_index } => {
                write!(
                    f,
                    "字节内位索引越界：请求索引 {bit_index}，合法范围为 0 至 7"
                )
            }
            Self::ArithmeticOverflow => {
                write!(f, "块头或偏移计算发生整数溢出")
            }
        }
    }
}

impl Error for DsfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DsdSampleRate {
    Dsd64,
    Dsd128,
    Dsd256,
    Dsd512,
}

impl DsdSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, DsfSpecError> {
        match hz {
            2_822_400 => Ok(Self::Dsd64),
            5_644_800 => Ok(Self::Dsd128),
            11_289_600 => Ok(Self::Dsd256),
            22_579_200 => Ok(Self::Dsd512),
            other => Err(DsfSpecError::UnsupportedSampleRate { hz: other }),
        }
    }

    pub fn hz(self) -> u32 {
        match self {
            Self::Dsd64 => 2_822_400,
            Self::Dsd128 => 5_644_800,
            Self::Dsd256 => 11_289_600,
            Self::Dsd512 => 22_579_200,
        }
    }

    pub fn base_44100_multiplier(self) -> u32 {
        match self {
            Self::Dsd64 => 64,
            Self::Dsd128 => 128,
            Self::Dsd256 => 256,
            Self::Dsd512 => 512,
        }
    }

    pub fn bytes_per_second_per_channel(self) -> u32 {
        self.hz() / 8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DsfChannelRole {
    Center,
    FrontLeft,
    FrontRight,
    BackLeft,
    BackRight,
    LowFrequency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DsfChannelLayout {
    Mono,
    Stereo,
    ThreeChannels,
    Quad,
    FourChannels,
    FiveChannels,
    FivePointOne,
}

impl DsfChannelLayout {
    pub fn from_channel_type_code(code: u32) -> Result<Self, DsfSpecError> {
        match code {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            3 => Ok(Self::ThreeChannels),
            4 => Ok(Self::Quad),
            5 => Ok(Self::FourChannels),
            6 => Ok(Self::FiveChannels),
            7 => Ok(Self::FivePointOne),
            other => Err(DsfSpecError::InvalidChannelType {
                channel_type: other,
            }),
        }
    }

    pub fn channel_type_code(self) -> u32 {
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

    pub fn channel_count(self) -> u32 {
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

    pub fn channel_roles(self) -> &'static [DsfChannelRole] {
        match self {
            Self::Mono => &ROLES_MONO,
            Self::Stereo => &ROLES_STEREO,
            Self::ThreeChannels => &ROLES_THREE,
            Self::Quad => &ROLES_QUAD,
            Self::FourChannels => &ROLES_FOUR,
            Self::FiveChannels => &ROLES_FIVE,
            Self::FivePointOne => &ROLES_FIVE_POINT_ONE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DsfBitOrder {
    LsbFirst,
    MsbFirst,
}

impl DsfBitOrder {
    pub fn from_bits_per_sample_code(code: u32) -> Result<Self, DsfSpecError> {
        match code {
            1 => Ok(Self::LsbFirst),
            8 => Ok(Self::MsbFirst),
            other => Err(DsfSpecError::InvalidBitOrderCode {
                bits_per_sample: other,
            }),
        }
    }

    pub fn bits_per_sample_code(self) -> u32 {
        match self {
            Self::LsbFirst => 1,
            Self::MsbFirst => 8,
        }
    }

    pub fn physical_bit_shift(self, logical_bit_in_byte: u8) -> Result<u8, DsfSpecError> {
        if logical_bit_in_byte >= 8 {
            return Err(DsfSpecError::BitIndexOutOfRange {
                bit_index: logical_bit_in_byte,
            });
        }
        Ok(match self {
            Self::LsbFirst => logical_bit_in_byte,
            Self::MsbFirst => 7 - logical_bit_in_byte,
        })
    }

    pub fn extract_sample_bit(
        self,
        byte_value: u8,
        logical_bit_in_byte: u8,
    ) -> Result<bool, DsfSpecError> {
        let shift = self.physical_bit_shift(logical_bit_in_byte)?;
        Ok(((byte_value >> shift) & 1) != 0)
    }

    pub fn convert_byte_to_order(byte_value: u8, from: Self, to: Self) -> u8 {
        if from == to {
            byte_value
        } else {
            byte_value.reverse_bits()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfDsdChunk {
    pub total_file_size: u64,
    pub metadata_offset: u64,
}

impl DsfDsdChunk {
    pub fn encode_le(self) -> Result<[u8; 28], DsfSpecError> {
        if self.total_file_size < TOTAL_HEADER_SIZE_U64 {
            return Err(DsfSpecError::TotalFileSizeTooSmall {
                total_file_size: self.total_file_size,
                minimum_required: TOTAL_HEADER_SIZE_U64,
            });
        }
        let mut out = [0u8; 28];
        out[0..4].copy_from_slice(&DSD_CHUNK_MAGIC);
        out[4..12].copy_from_slice(&DSD_CHUNK_SIZE.to_le_bytes());
        out[12..20].copy_from_slice(&self.total_file_size.to_le_bytes());
        out[20..28].copy_from_slice(&self.metadata_offset.to_le_bytes());
        Ok(out)
    }

    pub fn decode_le(bytes: &[u8]) -> Result<Self, DsfSpecError> {
        if bytes.len() < 28 {
            return Err(DsfSpecError::BufferTooShort {
                expected: 28,
                actual: bytes.len(),
            });
        }
        let magic = read_array4(bytes, 0)?;
        if magic != DSD_CHUNK_MAGIC {
            return Err(DsfSpecError::InvalidChunkMagic {
                expected: DSD_CHUNK_MAGIC,
                actual: magic,
            });
        }
        let chunk_size = read_u64_le(bytes, 4)?;
        if chunk_size != DSD_CHUNK_SIZE {
            return Err(DsfSpecError::InvalidChunkSize {
                chunk: "DSD",
                expected: DSD_CHUNK_SIZE,
                actual: chunk_size,
            });
        }
        let total_file_size = read_u64_le(bytes, 12)?;
        if total_file_size < TOTAL_HEADER_SIZE_U64 {
            return Err(DsfSpecError::TotalFileSizeTooSmall {
                total_file_size,
                minimum_required: TOTAL_HEADER_SIZE_U64,
            });
        }
        let metadata_offset = read_u64_le(bytes, 20)?;
        Ok(Self {
            total_file_size,
            metadata_offset,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfFmtChunk {
    pub format_version: u32,
    pub format_id: u32,
    pub channel_layout: DsfChannelLayout,
    pub sample_rate: DsdSampleRate,
    pub bit_order: DsfBitOrder,
    pub sample_count_per_channel: u64,
    pub block_size_per_channel: u32,
}

impl DsfFmtChunk {
    pub fn new(
        channel_layout: DsfChannelLayout,
        sample_rate: DsdSampleRate,
        bit_order: DsfBitOrder,
        sample_count_per_channel: u64,
    ) -> Self {
        Self {
            format_version: FORMAT_VERSION_V1,
            format_id: FORMAT_ID_DSD_RAW,
            channel_layout,
            sample_rate,
            bit_order,
            sample_count_per_channel,
            block_size_per_channel: BLOCK_SIZE_PER_CHANNEL_BYTES,
        }
    }

    pub fn validate(&self) -> Result<(), DsfSpecError> {
        if self.format_version != FORMAT_VERSION_V1 {
            return Err(DsfSpecError::UnsupportedFormatVersion {
                version: self.format_version,
            });
        }
        if self.format_id != FORMAT_ID_DSD_RAW {
            return Err(DsfSpecError::UnsupportedFormatId {
                format_id: self.format_id,
            });
        }
        if self.block_size_per_channel != BLOCK_SIZE_PER_CHANNEL_BYTES {
            return Err(DsfSpecError::InvalidBlockSize {
                actual: self.block_size_per_channel,
            });
        }
        Ok(())
    }

    pub fn required_blocks_per_channel(&self) -> Result<u64, DsfSpecError> {
        self.validate()?;
        let bits_per_block = u64::from(self.block_size_per_channel)
            .checked_mul(BITS_PER_BYTE)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        if self.sample_count_per_channel == 0 {
            return Ok(0);
        }
        let adjusted = self
            .sample_count_per_channel
            .checked_add(bits_per_block - 1)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        Ok(adjusted / bits_per_block)
    }

    pub fn required_audio_data_bytes(&self) -> Result<u64, DsfSpecError> {
        let blocks = self.required_blocks_per_channel()?;
        let frame_bytes = u64::from(self.channel_layout.channel_count())
            .checked_mul(u64::from(self.block_size_per_channel))
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        blocks
            .checked_mul(frame_bytes)
            .ok_or(DsfSpecError::ArithmeticOverflow)
    }

    pub fn encode_le(self) -> Result<[u8; 52], DsfSpecError> {
        self.validate()?;
        let mut out = [0u8; 52];
        out[0..4].copy_from_slice(&FMT_CHUNK_MAGIC);
        out[4..12].copy_from_slice(&FMT_CHUNK_SIZE.to_le_bytes());
        out[12..16].copy_from_slice(&self.format_version.to_le_bytes());
        out[16..20].copy_from_slice(&self.format_id.to_le_bytes());
        out[20..24].copy_from_slice(&self.channel_layout.channel_type_code().to_le_bytes());
        out[24..28].copy_from_slice(&self.channel_layout.channel_count().to_le_bytes());
        out[28..32].copy_from_slice(&self.sample_rate.hz().to_le_bytes());
        out[32..36].copy_from_slice(&self.bit_order.bits_per_sample_code().to_le_bytes());
        out[36..44].copy_from_slice(&self.sample_count_per_channel.to_le_bytes());
        out[44..48].copy_from_slice(&self.block_size_per_channel.to_le_bytes());
        out[48..52].copy_from_slice(&0u32.to_le_bytes());
        Ok(out)
    }

    pub fn decode_le(bytes: &[u8]) -> Result<Self, DsfSpecError> {
        if bytes.len() < 52 {
            return Err(DsfSpecError::BufferTooShort {
                expected: 52,
                actual: bytes.len(),
            });
        }
        let magic = read_array4(bytes, 0)?;
        if magic != FMT_CHUNK_MAGIC {
            return Err(DsfSpecError::InvalidChunkMagic {
                expected: FMT_CHUNK_MAGIC,
                actual: magic,
            });
        }
        let chunk_size = read_u64_le(bytes, 4)?;
        if chunk_size != FMT_CHUNK_SIZE {
            return Err(DsfSpecError::InvalidChunkSize {
                chunk: "fmt",
                expected: FMT_CHUNK_SIZE,
                actual: chunk_size,
            });
        }
        let format_version = read_u32_le(bytes, 12)?;
        let format_id = read_u32_le(bytes, 16)?;
        let channel_type_code = read_u32_le(bytes, 20)?;
        let channel_layout = DsfChannelLayout::from_channel_type_code(channel_type_code)?;
        let channel_num = read_u32_le(bytes, 24)?;
        if channel_num != channel_layout.channel_count() {
            return Err(DsfSpecError::ChannelCountMismatch {
                channel_type: channel_type_code,
                expected: channel_layout.channel_count(),
                actual: channel_num,
            });
        }
        let sample_rate = DsdSampleRate::from_hz(read_u32_le(bytes, 28)?)?;
        let bit_order = DsfBitOrder::from_bits_per_sample_code(read_u32_le(bytes, 32)?)?;
        let sample_count_per_channel = read_u64_le(bytes, 36)?;
        let block_size_per_channel = read_u32_le(bytes, 44)?;
        let reserved = read_u32_le(bytes, 48)?;
        if reserved != 0 {
            return Err(DsfSpecError::NonZeroReservedField { value: reserved });
        }
        let parsed = Self {
            format_version,
            format_id,
            channel_layout,
            sample_rate,
            bit_order,
            sample_count_per_channel,
            block_size_per_channel,
        };
        parsed.validate()?;
        Ok(parsed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfDataChunkHeader {
    pub chunk_size: u64,
}

impl DsfDataChunkHeader {
    pub fn from_audio_data_bytes(audio_data_bytes: u64) -> Result<Self, DsfSpecError> {
        let chunk_size = audio_data_bytes
            .checked_add(DATA_HEADER_SIZE)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        Ok(Self { chunk_size })
    }

    pub fn audio_data_bytes(self) -> Result<u64, DsfSpecError> {
        if self.chunk_size < DATA_HEADER_SIZE {
            return Err(DsfSpecError::DataChunkSizeTooSmall {
                actual: self.chunk_size,
            });
        }
        Ok(self.chunk_size - DATA_HEADER_SIZE)
    }

    pub fn encode_le(self) -> Result<[u8; 12], DsfSpecError> {
        let _ = self.audio_data_bytes()?;
        let mut out = [0u8; 12];
        out[0..4].copy_from_slice(&DATA_CHUNK_MAGIC);
        out[4..12].copy_from_slice(&self.chunk_size.to_le_bytes());
        Ok(out)
    }

    pub fn decode_le(bytes: &[u8]) -> Result<Self, DsfSpecError> {
        if bytes.len() < 12 {
            return Err(DsfSpecError::BufferTooShort {
                expected: 12,
                actual: bytes.len(),
            });
        }
        let magic = read_array4(bytes, 0)?;
        if magic != DATA_CHUNK_MAGIC {
            return Err(DsfSpecError::InvalidChunkMagic {
                expected: DATA_CHUNK_MAGIC,
                actual: magic,
            });
        }
        let chunk_size = read_u64_le(bytes, 4)?;
        let parsed = Self { chunk_size };
        let _ = parsed.audio_data_bytes()?;
        Ok(parsed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfMetadataRegion {
    pub offset: u64,
    pub byte_len: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfId3v2HeaderInfo {
    pub version_major: u8,
    pub version_minor: u8,
    pub flags: u8,
    pub payload_size: u32,
    pub total_tag_size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfBlockLocation {
    pub block_index: u64,
    pub channel_index: u32,
    pub payload_offset: u64,
    pub file_offset: u64,
    pub byte_len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfSampleAddress {
    pub block_index: u64,
    pub channel_index: u32,
    pub byte_in_block: u32,
    pub file_byte_offset: u64,
    pub physical_bit_shift: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DsfFileHeader {
    pub dsd: DsfDsdChunk,
    pub fmt: DsfFmtChunk,
    pub data: DsfDataChunkHeader,
}

impl DsfFileHeader {
    pub fn build(fmt: DsfFmtChunk, metadata_byte_len: u64) -> Result<Self, DsfSpecError> {
        fmt.validate()?;
        let audio_data_bytes = fmt.required_audio_data_bytes()?;
        let data = DsfDataChunkHeader::from_audio_data_bytes(audio_data_bytes)?;
        let data_end_offset = TOTAL_HEADER_SIZE_U64
            .checked_add(audio_data_bytes)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let (metadata_offset, total_file_size) = if metadata_byte_len == 0 {
            (0, data_end_offset)
        } else {
            if metadata_byte_len < ID3V2_MIN_HEADER_BYTES {
                return Err(DsfSpecError::MetadataRegionTooShort {
                    byte_len: metadata_byte_len,
                });
            }
            let total = data_end_offset
                .checked_add(metadata_byte_len)
                .ok_or(DsfSpecError::ArithmeticOverflow)?;
            (data_end_offset, total)
        };
        let header = Self {
            dsd: DsfDsdChunk {
                total_file_size,
                metadata_offset,
            },
            fmt,
            data,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn validate(&self) -> Result<(), DsfSpecError> {
        self.fmt.validate()?;
        let audio_data_bytes = self.data.audio_data_bytes()?;
        let frame_bytes = self.interleaved_frame_bytes()?;
        if audio_data_bytes % frame_bytes != 0 {
            return Err(DsfSpecError::UnalignedAudioDataSize {
                audio_data_bytes,
                frame_bytes,
            });
        }
        let actual_blocks = audio_data_bytes / frame_bytes;
        let required_blocks = self.fmt.required_blocks_per_channel()?;
        if actual_blocks < required_blocks {
            return Err(DsfSpecError::AudioDataTooShortForSamples {
                actual_blocks,
                required_blocks,
            });
        }
        let data_end_offset = TOTAL_HEADER_SIZE_U64
            .checked_add(audio_data_bytes)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        if self.dsd.total_file_size < data_end_offset {
            return Err(DsfSpecError::TotalFileSizeTooSmall {
                total_file_size: self.dsd.total_file_size,
                minimum_required: data_end_offset,
            });
        }
        if self.dsd.metadata_offset != 0 {
            if self.dsd.metadata_offset < data_end_offset
                || self.dsd.metadata_offset >= self.dsd.total_file_size
            {
                return Err(DsfSpecError::InvalidMetadataOffset {
                    metadata_offset: self.dsd.metadata_offset,
                    data_end_offset,
                    total_file_size: self.dsd.total_file_size,
                });
            }
            let metadata_len = self.dsd.total_file_size - self.dsd.metadata_offset;
            if metadata_len < ID3V2_MIN_HEADER_BYTES {
                return Err(DsfSpecError::MetadataRegionTooShort {
                    byte_len: metadata_len,
                });
            }
        }
        Ok(())
    }

    pub fn encode_le(self) -> Result<[u8; TOTAL_HEADER_SIZE], DsfSpecError> {
        self.validate()?;
        let dsd_bytes = self.dsd.encode_le()?;
        let fmt_bytes = self.fmt.encode_le()?;
        let data_bytes = self.data.encode_le()?;
        let mut out = [0u8; TOTAL_HEADER_SIZE];
        out[0..28].copy_from_slice(&dsd_bytes);
        out[28..80].copy_from_slice(&fmt_bytes);
        out[80..92].copy_from_slice(&data_bytes);
        Ok(out)
    }

    pub fn decode_le(bytes: &[u8]) -> Result<Self, DsfSpecError> {
        if bytes.len() < TOTAL_HEADER_SIZE {
            return Err(DsfSpecError::BufferTooShort {
                expected: TOTAL_HEADER_SIZE,
                actual: bytes.len(),
            });
        }
        let dsd = DsfDsdChunk::decode_le(&bytes[0..28])?;
        let fmt = DsfFmtChunk::decode_le(&bytes[28..80])?;
        let data = DsfDataChunkHeader::decode_le(&bytes[80..92])?;
        let header = Self { dsd, fmt, data };
        header.validate()?;
        Ok(header)
    }

    pub fn interleaved_frame_bytes(&self) -> Result<u64, DsfSpecError> {
        u64::from(self.fmt.channel_layout.channel_count())
            .checked_mul(u64::from(self.fmt.block_size_per_channel))
            .ok_or(DsfSpecError::ArithmeticOverflow)
    }

    pub fn blocks_per_channel(&self) -> Result<u64, DsfSpecError> {
        let audio_data_bytes = self.data.audio_data_bytes()?;
        let frame_bytes = self.interleaved_frame_bytes()?;
        if audio_data_bytes % frame_bytes != 0 {
            return Err(DsfSpecError::UnalignedAudioDataSize {
                audio_data_bytes,
                frame_bytes,
            });
        }
        Ok(audio_data_bytes / frame_bytes)
    }

    pub fn trailing_padding_bits_per_channel(&self) -> Result<u64, DsfSpecError> {
        let blocks = self.blocks_per_channel()?;
        let bits_per_block = u64::from(self.fmt.block_size_per_channel)
            .checked_mul(BITS_PER_BYTE)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let capacity_samples = blocks
            .checked_mul(bits_per_block)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        capacity_samples
            .checked_sub(self.fmt.sample_count_per_channel)
            .ok_or(DsfSpecError::AudioDataTooShortForSamples {
                actual_blocks: blocks,
                required_blocks: self.fmt.required_blocks_per_channel()?,
            })
    }

    pub fn block_location(
        &self,
        block_index: u64,
        channel_index: u32,
    ) -> Result<DsfBlockLocation, DsfSpecError> {
        let total_blocks = self.blocks_per_channel()?;
        if block_index >= total_blocks {
            return Err(DsfSpecError::BlockIndexOutOfRange {
                block_index,
                total_blocks,
            });
        }
        let channel_count = self.fmt.channel_layout.channel_count();
        if channel_index >= channel_count {
            return Err(DsfSpecError::ChannelIndexOutOfRange {
                channel_index,
                channel_count,
            });
        }
        let frame_bytes = self.interleaved_frame_bytes()?;
        let frame_offset = block_index
            .checked_mul(frame_bytes)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let channel_offset = u64::from(channel_index)
            .checked_mul(u64::from(self.fmt.block_size_per_channel))
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let payload_offset = frame_offset
            .checked_add(channel_offset)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let file_offset = TOTAL_HEADER_SIZE_U64
            .checked_add(payload_offset)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        Ok(DsfBlockLocation {
            block_index,
            channel_index,
            payload_offset,
            file_offset,
            byte_len: self.fmt.block_size_per_channel,
        })
    }

    pub fn sample_address(
        &self,
        sample_index: u64,
        channel_index: u32,
    ) -> Result<DsfSampleAddress, DsfSpecError> {
        if sample_index >= self.fmt.sample_count_per_channel {
            return Err(DsfSpecError::SampleIndexOutOfRange {
                sample_index,
                sample_count: self.fmt.sample_count_per_channel,
            });
        }
        let bits_per_block = u64::from(self.fmt.block_size_per_channel)
            .checked_mul(BITS_PER_BYTE)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let block_index = sample_index / bits_per_block;
        let bit_in_block = sample_index % bits_per_block;
        let byte_in_block = u32::try_from(bit_in_block / BITS_PER_BYTE)
            .map_err(|_| DsfSpecError::ArithmeticOverflow)?;
        let logical_bit_in_byte = u8::try_from(bit_in_block % BITS_PER_BYTE)
            .map_err(|_| DsfSpecError::ArithmeticOverflow)?;
        let location = self.block_location(block_index, channel_index)?;
        let file_byte_offset = location
            .file_offset
            .checked_add(u64::from(byte_in_block))
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        let physical_bit_shift = self.fmt.bit_order.physical_bit_shift(logical_bit_in_byte)?;
        Ok(DsfSampleAddress {
            block_index,
            channel_index,
            byte_in_block,
            file_byte_offset,
            physical_bit_shift,
        })
    }

    pub fn metadata_region(&self) -> Result<Option<DsfMetadataRegion>, DsfSpecError> {
        self.validate()?;
        if self.dsd.metadata_offset == 0 {
            return Ok(None);
        }
        let byte_len = self
            .dsd
            .total_file_size
            .checked_sub(self.dsd.metadata_offset)
            .ok_or(DsfSpecError::ArithmeticOverflow)?;
        Ok(Some(DsfMetadataRegion {
            offset: self.dsd.metadata_offset,
            byte_len,
        }))
    }

    pub fn validate_id3v2_header(
        &self,
        metadata_prefix: &[u8],
    ) -> Result<DsfId3v2HeaderInfo, DsfSpecError> {
        let region = self
            .metadata_region()?
            .ok_or(DsfSpecError::NoMetadataDeclared)?;
        let info = parse_id3v2_header(metadata_prefix)?;
        if info.total_tag_size > region.byte_len {
            return Err(DsfSpecError::Id3v2TagExceedsMetadataRegion {
                declared_tag_size: info.total_tag_size,
                available_bytes: region.byte_len,
            });
        }
        Ok(info)
    }

    pub fn duration_seconds(&self) -> f64 {
        (self.fmt.sample_count_per_channel as f64) / f64::from(self.fmt.sample_rate.hz())
    }
}

pub fn parse_id3v2_header(bytes: &[u8]) -> Result<DsfId3v2HeaderInfo, DsfSpecError> {
    if bytes.len() < 10 {
        return Err(DsfSpecError::BufferTooShort {
            expected: 10,
            actual: bytes.len(),
        });
    }
    if bytes[0..3] != ID3_HEADER_MAGIC {
        return Err(DsfSpecError::InvalidId3v2Header);
    }
    let version_major = bytes[3];
    let version_minor = bytes[4];
    let flags = bytes[5];
    if version_major == 0xFF || version_minor == 0xFF {
        return Err(DsfSpecError::InvalidId3v2Header);
    }
    let size_bytes = [bytes[6], bytes[7], bytes[8], bytes[9]];
    for byte in size_bytes {
        if (byte & 0x80) != 0 {
            return Err(DsfSpecError::InvalidId3v2Header);
        }
    }
    let payload_size = (u32::from(size_bytes[0]) << 21)
        | (u32::from(size_bytes[1]) << 14)
        | (u32::from(size_bytes[2]) << 7)
        | u32::from(size_bytes[3]);
    let total_tag_size = ID3V2_MIN_HEADER_BYTES
        .checked_add(u64::from(payload_size))
        .ok_or(DsfSpecError::ArithmeticOverflow)?;
    Ok(DsfId3v2HeaderInfo {
        version_major,
        version_minor,
        flags,
        payload_size,
        total_tag_size,
    })
}

fn read_array4(bytes: &[u8], offset: usize) -> Result<[u8; 4], DsfSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(DsfSpecError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(DsfSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    let mut arr = [0u8; 4];
    arr.copy_from_slice(slice);
    Ok(arr)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DsfSpecError> {
    Ok(u32::from_le_bytes(read_array4(bytes, offset)?))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, DsfSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(DsfSpecError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(DsfSpecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    let mut arr = [0u8; 8];
    arr.copy_from_slice(slice);
    Ok(u64::from_le_bytes(arr))
}

#[cfg(test)]
mod tests;
