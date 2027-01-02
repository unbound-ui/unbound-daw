use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CAF_MAGIC: [u8; 4] = *b"caff";
const CAF_VERSION_V1: u16 = 1;
const CHUNK_DESC: [u8; 4] = *b"desc";
const CHUNK_CHAN: [u8; 4] = *b"chan";
const FORMAT_LPCM: [u8; 4] = *b"lpcm";
const DESC_PAYLOAD_LEN: usize = 32;
const CHAN_HEADER_LEN: usize = 12;
const CHAN_DESC_LEN: usize = 20;
const CHUNK_HEADER_LEN: usize = 12;
const LPCM_FLAG_IS_FLOAT: u32 = 1 << 0;
const LPCM_FLAG_IS_LITTLE_ENDIAN: u32 = 1 << 1;
const LPCM_FLAG_VALID_MASK: u32 = LPCM_FLAG_IS_FLOAT | LPCM_FLAG_IS_LITTLE_ENDIAN;
const TAG_USE_CHANNEL_DESCRIPTIONS: u32 = 0;
const TAG_USE_CHANNEL_BITMAP: u32 = 1 << 16;
const TAG_HIGH_DISCRETE_IN_ORDER: u32 = 0x0093;
const CHANNEL_LABEL_UNKNOWN: u32 = 0xFFFF_FFFF;
const CHANNEL_LABEL_UNUSED: u32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CafLayoutError {
    Truncated {
        stage: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidFileMagic {
        actual: [u8; 4],
    },
    UnsupportedFileVersion {
        version: u16,
    },
    NonZeroFileFlags {
        flags: u16,
    },
    UnexpectedChunkType {
        expected: [u8; 4],
        actual: [u8; 4],
    },
    InvalidChunkSize {
        chunk_type: [u8; 4],
        size: i64,
    },
    InvalidDescSize {
        actual: i64,
    },
    InvalidSampleRate,
    InvalidFormatId {
        format_id: [u8; 4],
    },
    ZeroChannelsPerFrame,
    InvalidLpcmFlags {
        flags: u32,
    },
    InvalidLpcmFramesPerPacket {
        frames_per_packet: u32,
    },
    InvalidLpcmBitsPerChannel {
        bits_per_channel: u32,
        is_float: bool,
    },
    InvalidLpcmBytesPerPacket {
        bytes_per_packet: u32,
        min_required: u32,
    },
    LpcmPacketAlignmentMismatch {
        bytes_per_packet: u32,
        channels_per_frame: u32,
    },
    ArithmeticOverflow,
    UnsupportedChannelLayoutTag {
        tag: u32,
    },
    EmptyChannelDescriptions,
    EmptyChannelBitmap,
    ZeroDiscreteChannelCount,
    UnexpectedChannelDescriptionCount {
        tag: u32,
        count: u32,
    },
    ChanPayloadLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteCoordinate {
        index: usize,
    },
    ChannelCountMismatch {
        desc_channels: u32,
        layout_channels: u32,
    },
    DuplicateChannelLabel {
        label: u32,
        count: usize,
    },
    TooManyChannelDescriptions {
        count: u32,
    },
}

impl fmt::Display for CafLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated {
                stage,
                expected,
                actual,
            } => write!(
                f,
                "数据长度不足（{stage}）：需要 {expected} 字节，实际仅有 {actual} 字节"
            ),
            Self::InvalidFileMagic { actual } => {
                write!(f, "无效的 CAF 文件魔数：{:02X?}", actual)
            }
            Self::UnsupportedFileVersion { version } => {
                write!(f, "不支持的 CAF 文件版本：{version}")
            }
            Self::NonZeroFileFlags { flags } => {
                write!(f, "CAF 文件头标志位必须为 0，实际为 {flags:#x}")
            }
            Self::UnexpectedChunkType { expected, actual } => write!(
                f,
                "块类型不匹配：预期 {}，实际 {}",
                format_fourcc(*expected),
                format_fourcc(*actual)
            ),
            Self::InvalidChunkSize { chunk_type, size } => {
                write!(f, "块 {} 的大小非法：{size}", format_fourcc(*chunk_type))
            }
            Self::InvalidDescSize { actual } => {
                write!(f, "desc 块负载大小必须为 32 字节，实际为 {actual} 字节")
            }
            Self::InvalidSampleRate => write!(f, "desc 块采样率必须为有限正数"),
            Self::InvalidFormatId { format_id } => {
                write!(f, "desc 块格式标识非法：{:02X?}", format_id)
            }
            Self::ZeroChannelsPerFrame => write!(f, "desc 块每帧声道数必须大于 0"),
            Self::InvalidLpcmFlags { flags } => {
                write!(f, "lpcm 格式标志位包含未定义保留位：{flags:#x}")
            }
            Self::InvalidLpcmFramesPerPacket { frames_per_packet } => {
                write!(f, "lpcm 每包帧数必须为 1，实际为 {frames_per_packet}")
            }
            Self::InvalidLpcmBitsPerChannel {
                bits_per_channel,
                is_float,
            } => {
                let kind = if *is_float { "浮点" } else { "整数" };
                write!(f, "lpcm {kind}每声道位深非法：{bits_per_channel}")
            }
            Self::InvalidLpcmBytesPerPacket {
                bytes_per_packet,
                min_required,
            } => write!(
                f,
                "lpcm 每包字节数不足：实际 {bytes_per_packet}，至少需要 {min_required}"
            ),
            Self::LpcmPacketAlignmentMismatch {
                bytes_per_packet,
                channels_per_frame,
            } => write!(
                f,
                "lpcm 每包字节数 {bytes_per_packet} 无法被声道数 {channels_per_frame} 整除"
            ),
            Self::ArithmeticOverflow => write!(f, "计算过程发生整数溢出"),
            Self::UnsupportedChannelLayoutTag { tag } => {
                write!(f, "不支持的声道布局标签：{tag:#010x}")
            }
            Self::EmptyChannelDescriptions => {
                write!(f, "声道布局使用描述列表模式，但描述数量为 0")
            }
            Self::EmptyChannelBitmap => {
                write!(f, "声道布局使用位图模式，但声道位图为 0")
            }
            Self::ZeroDiscreteChannelCount => {
                write!(f, "离散声道布局标签的声道数必须大于 0")
            }
            Self::UnexpectedChannelDescriptionCount { tag, count } => write!(
                f,
                "声道布局标签 {tag:#010x} 不应附带声道描述项，实际数量为 {count}"
            ),
            Self::ChanPayloadLengthMismatch { expected, actual } => write!(
                f,
                "chan 块负载长度不匹配：预期 {expected} 字节，实际 {actual} 字节"
            ),
            Self::NonFiniteCoordinate { index } => {
                write!(f, "第 {index} 个声道描述包含非有限坐标值")
            }
            Self::ChannelCountMismatch {
                desc_channels,
                layout_channels,
            } => write!(
                f,
                "声道数不一致：desc 声明 {desc_channels}，chan 布局解析为 {layout_channels}"
            ),
            Self::DuplicateChannelLabel { label, count } => {
                write!(f, "声道描述存在重复标签 {label}，出现 {count} 次")
            }
            Self::TooManyChannelDescriptions { count } => {
                write!(f, "声道描述数量超出安全上限：{count}")
            }
        }
    }
}

impl Error for CafLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_version: u16,
    pub file_flags: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkHeader {
    pub chunk_type: [u8; 4],
    pub chunk_size: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CafPacketFraming {
    ConstantBitRate,
    VariableBitRate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafDescChunk {
    pub sample_rate: f64,
    pub format_id: [u8; 4],
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

impl CafDescChunk {
    pub fn framing(&self) -> CafPacketFraming {
        if self.bytes_per_packet > 0 && self.frames_per_packet > 0 {
            CafPacketFraming::ConstantBitRate
        } else {
            CafPacketFraming::VariableBitRate
        }
    }

    pub fn is_lpcm(&self) -> bool {
        self.format_id == FORMAT_LPCM
    }

    pub fn is_lpcm_float(&self) -> bool {
        self.is_lpcm() && (self.format_flags & LPCM_FLAG_IS_FLOAT) != 0
    }

    pub fn is_lpcm_little_endian(&self) -> bool {
        self.is_lpcm() && (self.format_flags & LPCM_FLAG_IS_LITTLE_ENDIAN) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafChannelDescription {
    pub channel_label: u32,
    pub channel_flags: u32,
    pub coordinates: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafChanChunk {
    pub channel_layout_tag: u32,
    pub channel_bitmap: u32,
    pub descriptions: Vec<CafChannelDescription>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CafLayoutMode {
    ChannelDescriptions,
    ChannelBitmap,
    DiscreteInOrder,
    NamedTag(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafDescChanLayoutReport {
    pub format_code: String,
    pub framing: CafPacketFraming,
    pub channels_per_frame: u32,
    pub layout_mode: CafLayoutMode,
    pub layout_channel_count: u32,
    pub unique_labels: BTreeSet<u32>,
    pub label_counts: BTreeMap<u32, usize>,
}

fn format_fourcc(code: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in code {
        if byte.is_ascii_graphic() || byte == b' ' {
            out.push(char::from(byte));
        } else {
            out.push('?');
        }
    }
    out
}

fn read_u16_be(bytes: &[u8], offset: usize, stage: &'static str) -> Result<u16, CafLayoutError> {
    let end = offset
        .checked_add(2)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(CafLayoutError::Truncated {
        stage,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize, stage: &'static str) -> Result<u32, CafLayoutError> {
    let end = offset
        .checked_add(4)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(CafLayoutError::Truncated {
        stage,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i64_be(bytes: &[u8], offset: usize, stage: &'static str) -> Result<i64, CafLayoutError> {
    let end = offset
        .checked_add(8)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(CafLayoutError::Truncated {
        stage,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(i64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_f32_be(bytes: &[u8], offset: usize, stage: &'static str) -> Result<f32, CafLayoutError> {
    Ok(f32::from_bits(read_u32_be(bytes, offset, stage)?))
}

fn read_f64_be(bytes: &[u8], offset: usize, stage: &'static str) -> Result<f64, CafLayoutError> {
    let end = offset
        .checked_add(8)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(CafLayoutError::Truncated {
        stage,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(f64::from_bits(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ])))
}

fn read_fourcc(
    bytes: &[u8],
    offset: usize,
    stage: &'static str,
) -> Result<[u8; 4], CafLayoutError> {
    let end = offset
        .checked_add(4)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(CafLayoutError::Truncated {
        stage,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

fn known_layout_registry() -> BTreeMap<u32, (&'static str, u32)> {
    let mut table = BTreeMap::new();
    table.insert((100 << 16) | 1, ("Mono", 1));
    table.insert((101 << 16) | 2, ("Stereo", 2));
    table.insert((102 << 16) | 2, ("StereoHeadphones", 2));
    table.insert((103 << 16) | 2, ("MatrixStereo", 2));
    table.insert((104 << 16) | 2, ("MidSide", 2));
    table.insert((105 << 16) | 2, ("XY", 2));
    table.insert((106 << 16) | 2, ("Binaural", 2));
    table.insert((107 << 16) | 4, ("AmbisonicBFormat", 4));
    table.insert((108 << 16) | 4, ("Quadraphonic", 4));
    table.insert((109 << 16) | 5, ("Pentagonal", 5));
    table.insert((110 << 16) | 6, ("Hexagonal", 6));
    table.insert((111 << 16) | 8, ("Octagonal", 8));
    table.insert((112 << 16) | 8, ("Cube", 8));
    table.insert((113 << 16) | 3, ("MPEG_3_0_A", 3));
    table.insert((115 << 16) | 4, ("MPEG_4_0_A", 4));
    table.insert((117 << 16) | 5, ("MPEG_5_0_A", 5));
    table.insert((121 << 16) | 6, ("MPEG_5_1_A", 6));
    table.insert((125 << 16) | 7, ("MPEG_6_1_A", 7));
    table.insert((128 << 16) | 8, ("MPEG_7_1_A", 8));
    table.insert((131 << 16) | 3, ("ITU_2_1", 3));
    table.insert((132 << 16) | 4, ("ITU_2_2", 4));
    table
}

pub fn parse_file_header(bytes: &[u8]) -> Result<CafFileHeader, CafLayoutError> {
    if bytes.len() < 8 {
        return Err(CafLayoutError::Truncated {
            stage: "文件头",
            expected: 8,
            actual: bytes.len(),
        });
    }
    let magic = read_fourcc(bytes, 0, "文件头魔数")?;
    if magic != CAF_MAGIC {
        return Err(CafLayoutError::InvalidFileMagic { actual: magic });
    }
    let file_version = read_u16_be(bytes, 4, "文件版本")?;
    if file_version != CAF_VERSION_V1 {
        return Err(CafLayoutError::UnsupportedFileVersion {
            version: file_version,
        });
    }
    let file_flags = read_u16_be(bytes, 6, "文件标志")?;
    if file_flags != 0 {
        return Err(CafLayoutError::NonZeroFileFlags { flags: file_flags });
    }
    Ok(CafFileHeader {
        file_version,
        file_flags,
    })
}

pub fn parse_chunk_header(bytes: &[u8]) -> Result<CafChunkHeader, CafLayoutError> {
    if bytes.len() < CHUNK_HEADER_LEN {
        return Err(CafLayoutError::Truncated {
            stage: "块头",
            expected: CHUNK_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let chunk_type = read_fourcc(bytes, 0, "块类型")?;
    let chunk_size = read_i64_be(bytes, 4, "块大小")?;
    if chunk_size < 0 {
        return Err(CafLayoutError::InvalidChunkSize {
            chunk_type,
            size: chunk_size,
        });
    }
    Ok(CafChunkHeader {
        chunk_type,
        chunk_size,
    })
}

pub fn parse_desc_payload(payload: &[u8]) -> Result<CafDescChunk, CafLayoutError> {
    if payload.len() != DESC_PAYLOAD_LEN {
        return Err(CafLayoutError::InvalidDescSize {
            actual: payload.len() as i64,
        });
    }
    let sample_rate = read_f64_be(payload, 0, "desc采样率")?;
    let format_id = read_fourcc(payload, 8, "desc格式标识")?;
    let format_flags = read_u32_be(payload, 12, "desc格式标志")?;
    let bytes_per_packet = read_u32_be(payload, 16, "desc每包字节数")?;
    let frames_per_packet = read_u32_be(payload, 20, "desc每包帧数")?;
    let channels_per_frame = read_u32_be(payload, 24, "desc每帧声道数")?;
    let bits_per_channel = read_u32_be(payload, 28, "desc每声道位深")?;

    let desc = CafDescChunk {
        sample_rate,
        format_id,
        format_flags,
        bytes_per_packet,
        frames_per_packet,
        channels_per_frame,
        bits_per_channel,
    };
    validate_desc(&desc)?;
    Ok(desc)
}

pub fn parse_desc_chunk(chunk_bytes: &[u8]) -> Result<CafDescChunk, CafLayoutError> {
    let header = parse_chunk_header(chunk_bytes)?;
    if header.chunk_type != CHUNK_DESC {
        return Err(CafLayoutError::UnexpectedChunkType {
            expected: CHUNK_DESC,
            actual: header.chunk_type,
        });
    }
    if header.chunk_size != DESC_PAYLOAD_LEN as i64 {
        return Err(CafLayoutError::InvalidDescSize {
            actual: header.chunk_size,
        });
    }
    let end = CHUNK_HEADER_LEN
        .checked_add(DESC_PAYLOAD_LEN)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let payload = chunk_bytes
        .get(CHUNK_HEADER_LEN..end)
        .ok_or(CafLayoutError::Truncated {
            stage: "desc块负载",
            expected: end,
            actual: chunk_bytes.len(),
        })?;
    parse_desc_payload(payload)
}

pub fn validate_desc(desc: &CafDescChunk) -> Result<(), CafLayoutError> {
    if !desc.sample_rate.is_finite() || desc.sample_rate <= 0.0 {
        return Err(CafLayoutError::InvalidSampleRate);
    }
    if !desc
        .format_id
        .iter()
        .all(|b| b.is_ascii_graphic() || *b == b' ')
        || desc.format_id == *b"    "
    {
        return Err(CafLayoutError::InvalidFormatId {
            format_id: desc.format_id,
        });
    }
    if desc.channels_per_frame == 0 {
        return Err(CafLayoutError::ZeroChannelsPerFrame);
    }

    if desc.is_lpcm() {
        if (desc.format_flags & !LPCM_FLAG_VALID_MASK) != 0 {
            return Err(CafLayoutError::InvalidLpcmFlags {
                flags: desc.format_flags,
            });
        }
        if desc.frames_per_packet != 1 {
            return Err(CafLayoutError::InvalidLpcmFramesPerPacket {
                frames_per_packet: desc.frames_per_packet,
            });
        }
        let is_float = (desc.format_flags & LPCM_FLAG_IS_FLOAT) != 0;
        if is_float {
            if desc.bits_per_channel != 32 && desc.bits_per_channel != 64 {
                return Err(CafLayoutError::InvalidLpcmBitsPerChannel {
                    bits_per_channel: desc.bits_per_channel,
                    is_float: true,
                });
            }
        } else if desc.bits_per_channel == 0 || desc.bits_per_channel > 64 {
            return Err(CafLayoutError::InvalidLpcmBitsPerChannel {
                bits_per_channel: desc.bits_per_channel,
                is_float: false,
            });
        }
        let bytes_per_sample = desc.bits_per_channel.div_ceil(8);
        let min_required = desc
            .channels_per_frame
            .checked_mul(bytes_per_sample)
            .ok_or(CafLayoutError::ArithmeticOverflow)?;
        if desc.bytes_per_packet < min_required {
            return Err(CafLayoutError::InvalidLpcmBytesPerPacket {
                bytes_per_packet: desc.bytes_per_packet,
                min_required,
            });
        }
        if desc.bytes_per_packet % desc.channels_per_frame != 0 {
            return Err(CafLayoutError::LpcmPacketAlignmentMismatch {
                bytes_per_packet: desc.bytes_per_packet,
                channels_per_frame: desc.channels_per_frame,
            });
        }
    }

    Ok(())
}

pub fn parse_chan_payload(payload: &[u8]) -> Result<CafChanChunk, CafLayoutError> {
    if payload.len() < CHAN_HEADER_LEN {
        return Err(CafLayoutError::Truncated {
            stage: "chan块头",
            expected: CHAN_HEADER_LEN,
            actual: payload.len(),
        });
    }
    let channel_layout_tag = read_u32_be(payload, 0, "chan布局标签")?;
    let channel_bitmap = read_u32_be(payload, 4, "chan声道位图")?;
    let count = read_u32_be(payload, 8, "chan描述数量")?;
    if count > 4096 {
        return Err(CafLayoutError::TooManyChannelDescriptions { count });
    }
    let count_usize = usize::try_from(count).map_err(|_| CafLayoutError::ArithmeticOverflow)?;
    let desc_bytes = count_usize
        .checked_mul(CHAN_DESC_LEN)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let expected_len = CHAN_HEADER_LEN
        .checked_add(desc_bytes)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    if payload.len() != expected_len {
        return Err(CafLayoutError::ChanPayloadLengthMismatch {
            expected: expected_len,
            actual: payload.len(),
        });
    }

    let mut descriptions = Vec::with_capacity(count_usize);
    for idx in 0..count_usize {
        let base = CHAN_HEADER_LEN
            .checked_add(
                idx.checked_mul(CHAN_DESC_LEN)
                    .ok_or(CafLayoutError::ArithmeticOverflow)?,
            )
            .ok_or(CafLayoutError::ArithmeticOverflow)?;
        let channel_label = read_u32_be(payload, base, "chan声道标签")?;
        let channel_flags = read_u32_be(payload, base + 4, "chan声道标志")?;
        let x = read_f32_be(payload, base + 8, "chan坐标X")?;
        let y = read_f32_be(payload, base + 12, "chan坐标Y")?;
        let z = read_f32_be(payload, base + 16, "chan坐标Z")?;
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(CafLayoutError::NonFiniteCoordinate { index: idx });
        }
        descriptions.push(CafChannelDescription {
            channel_label,
            channel_flags,
            coordinates: [x, y, z],
        });
    }

    let chan = CafChanChunk {
        channel_layout_tag,
        channel_bitmap,
        descriptions,
    };
    let _ = resolve_chan_layout(&chan)?;
    Ok(chan)
}

pub fn parse_chan_chunk(chunk_bytes: &[u8]) -> Result<CafChanChunk, CafLayoutError> {
    let header = parse_chunk_header(chunk_bytes)?;
    if header.chunk_type != CHUNK_CHAN {
        return Err(CafLayoutError::UnexpectedChunkType {
            expected: CHUNK_CHAN,
            actual: header.chunk_type,
        });
    }
    let payload_len =
        usize::try_from(header.chunk_size).map_err(|_| CafLayoutError::InvalidChunkSize {
            chunk_type: header.chunk_type,
            size: header.chunk_size,
        })?;
    let end = CHUNK_HEADER_LEN
        .checked_add(payload_len)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let payload = chunk_bytes
        .get(CHUNK_HEADER_LEN..end)
        .ok_or(CafLayoutError::Truncated {
            stage: "chan块负载",
            expected: end,
            actual: chunk_bytes.len(),
        })?;
    parse_chan_payload(payload)
}

pub fn resolve_chan_layout(chan: &CafChanChunk) -> Result<(CafLayoutMode, u32), CafLayoutError> {
    let desc_count =
        u32::try_from(chan.descriptions.len()).map_err(|_| CafLayoutError::ArithmeticOverflow)?;

    if chan.channel_layout_tag == TAG_USE_CHANNEL_DESCRIPTIONS {
        if chan.descriptions.is_empty() {
            return Err(CafLayoutError::EmptyChannelDescriptions);
        }
        for (idx, item) in chan.descriptions.iter().enumerate() {
            if !item.coordinates.iter().all(|c| c.is_finite()) {
                return Err(CafLayoutError::NonFiniteCoordinate { index: idx });
            }
        }
        return Ok((CafLayoutMode::ChannelDescriptions, desc_count));
    }

    if chan.channel_layout_tag == TAG_USE_CHANNEL_BITMAP {
        if desc_count != 0 {
            return Err(CafLayoutError::UnexpectedChannelDescriptionCount {
                tag: chan.channel_layout_tag,
                count: desc_count,
            });
        }
        let bits = chan.channel_bitmap.count_ones();
        if bits == 0 {
            return Err(CafLayoutError::EmptyChannelBitmap);
        }
        return Ok((CafLayoutMode::ChannelBitmap, bits));
    }

    if desc_count != 0 {
        return Err(CafLayoutError::UnexpectedChannelDescriptionCount {
            tag: chan.channel_layout_tag,
            count: desc_count,
        });
    }

    let high = chan.channel_layout_tag >> 16;
    if high == TAG_HIGH_DISCRETE_IN_ORDER {
        let count = chan.channel_layout_tag & 0xFFFF;
        if count == 0 {
            return Err(CafLayoutError::ZeroDiscreteChannelCount);
        }
        return Ok((CafLayoutMode::DiscreteInOrder, count));
    }

    let registry = known_layout_registry();
    if let Some((name, count)) = registry.get(&chan.channel_layout_tag) {
        return Ok((CafLayoutMode::NamedTag(name), *count));
    }

    Err(CafLayoutError::UnsupportedChannelLayoutTag {
        tag: chan.channel_layout_tag,
    })
}

pub fn validate_desc_and_chan(
    desc: &CafDescChunk,
    chan: &CafChanChunk,
) -> Result<CafDescChanLayoutReport, CafLayoutError> {
    validate_desc(desc)?;
    let (layout_mode, layout_channel_count) = resolve_chan_layout(chan)?;
    if desc.channels_per_frame != layout_channel_count {
        return Err(CafLayoutError::ChannelCountMismatch {
            desc_channels: desc.channels_per_frame,
            layout_channels: layout_channel_count,
        });
    }

    let mut unique_labels = BTreeSet::new();
    let mut label_counts = BTreeMap::new();
    if layout_mode == CafLayoutMode::ChannelDescriptions {
        for item in &chan.descriptions {
            let label = item.channel_label;
            let entry = label_counts.entry(label).or_insert(0);
            *entry += 1;
            unique_labels.insert(label);
            if label != CHANNEL_LABEL_UNKNOWN && label != CHANNEL_LABEL_UNUSED && *entry > 1 {
                return Err(CafLayoutError::DuplicateChannelLabel {
                    label,
                    count: *entry,
                });
            }
        }
    }

    Ok(CafDescChanLayoutReport {
        format_code: format_fourcc(desc.format_id),
        framing: desc.framing(),
        channels_per_frame: desc.channels_per_frame,
        layout_mode,
        layout_channel_count,
        unique_labels,
        label_counts,
    })
}

pub fn encode_desc_chunk(desc: &CafDescChunk) -> Result<Vec<u8>, CafLayoutError> {
    validate_desc(desc)?;
    let mut out = Vec::with_capacity(CHUNK_HEADER_LEN + DESC_PAYLOAD_LEN);
    out.extend_from_slice(&CHUNK_DESC);
    out.extend_from_slice(&(DESC_PAYLOAD_LEN as i64).to_be_bytes());
    out.extend_from_slice(&desc.sample_rate.to_be_bytes());
    out.extend_from_slice(&desc.format_id);
    out.extend_from_slice(&desc.format_flags.to_be_bytes());
    out.extend_from_slice(&desc.bytes_per_packet.to_be_bytes());
    out.extend_from_slice(&desc.frames_per_packet.to_be_bytes());
    out.extend_from_slice(&desc.channels_per_frame.to_be_bytes());
    out.extend_from_slice(&desc.bits_per_channel.to_be_bytes());
    Ok(out)
}

pub fn encode_chan_chunk(chan: &CafChanChunk) -> Result<Vec<u8>, CafLayoutError> {
    let _ = resolve_chan_layout(chan)?;
    let desc_bytes = chan
        .descriptions
        .len()
        .checked_mul(CHAN_DESC_LEN)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let payload_len = CHAN_HEADER_LEN
        .checked_add(desc_bytes)
        .ok_or(CafLayoutError::ArithmeticOverflow)?;
    let desc_count =
        u32::try_from(chan.descriptions.len()).map_err(|_| CafLayoutError::ArithmeticOverflow)?;

    let mut out = Vec::with_capacity(CHUNK_HEADER_LEN + payload_len);
    out.extend_from_slice(&CHUNK_CHAN);
    out.extend_from_slice(&(payload_len as i64).to_be_bytes());
    out.extend_from_slice(&chan.channel_layout_tag.to_be_bytes());
    out.extend_from_slice(&chan.channel_bitmap.to_be_bytes());
    out.extend_from_slice(&desc_count.to_be_bytes());
    for item in &chan.descriptions {
        out.extend_from_slice(&item.channel_label.to_be_bytes());
        out.extend_from_slice(&item.channel_flags.to_be_bytes());
        for coord in item.coordinates {
            out.extend_from_slice(&coord.to_be_bytes());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
