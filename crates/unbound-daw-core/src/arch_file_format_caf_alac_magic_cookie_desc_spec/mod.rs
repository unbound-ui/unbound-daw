use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CAF_FILE_MAGIC: [u8; 4] = *b"caff";
const CAF_SUPPORTED_VERSION: u16 = 1;
const CAF_FILE_HEADER_LEN: usize = 8;
const CAF_CHUNK_HEADER_LEN: usize = 12;
const CAF_DESC_CHUNK_LEN: usize = 32;
const ALAC_FORMAT_ID: [u8; 4] = *b"alac";
const ALAC_COOKIE_CONFIG_LEN: usize = 24;
const ALAC_COOKIE_ATOM_HEADER_LEN: usize = 12;
const ALAC_COOKIE_WRAPPED_LEN: usize = 36;
const ALAC_CHANNEL_LAYOUT_INFO_LEN: usize = 24;
const ALAC_COOKIE_WITH_LAYOUT_LEN: usize = 48;
const ALAC_DEFAULT_FRAME_LENGTH: u32 = 4096;
const ALAC_MAX_FRAME_LENGTH: u32 = 16384;
const ALAC_DEFAULT_PB: u8 = 40;
const ALAC_DEFAULT_MB: u8 = 10;
const ALAC_DEFAULT_KB: u8 = 14;
const ALAC_DEFAULT_MAX_RUN: u16 = 255;
const ALAC_MIN_CHANNELS: u8 = 1;
const ALAC_MAX_CHANNELS: u8 = 8;

const CHUNK_DESC: [u8; 4] = *b"desc";
const CHUNK_KUKI: [u8; 4] = *b"kuki";
const CHUNK_CHAN: [u8; 4] = *b"chan";
const CHUNK_DATA: [u8; 4] = *b"data";

const TAG_MONO: u32 = (100u32 << 16) | 1u32;
const TAG_STEREO: u32 = (101u32 << 16) | 2u32;
const TAG_MPEG_3_0_B: u32 = (113u32 << 16) | 3u32;
const TAG_MPEG_4_0_B: u32 = (116u32 << 16) | 4u32;
const TAG_MPEG_5_0_D: u32 = (120u32 << 16) | 5u32;
const TAG_MPEG_5_1_D: u32 = (124u32 << 16) | 6u32;
const TAG_MPEG_6_1_B: u32 = (142u32 << 16) | 7u32;
const TAG_MPEG_7_1_B: u32 = (128u32 << 16) | 8u32;
const TAG_USE_CHANNEL_DESCRIPTIONS: u32 = 0;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CafAlacError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidCafMagic([u8; 4]),
    UnsupportedCafVersion(u16),
    InvalidChunkSize {
        chunk_type: [u8; 4],
        size: i64,
    },
    InvalidUnknownSizeChunk([u8; 4]),
    ChunkOutOfBounds {
        chunk_type: [u8; 4],
        offset: usize,
        size: usize,
        total: usize,
    },
    MissingRequiredChunk([u8; 4]),
    UnsupportedFormatId([u8; 4]),
    InvalidSampleRate(String),
    InvalidFrameLength(u32),
    InvalidCompatibleVersion(u8),
    UnsupportedBitDepth(u8),
    InvalidFormatFlags(u32),
    InvalidChannelCount(u8),
    InvalidBytesPerPacket(u32),
    InvalidCookieLength(usize),
    InvalidAtomHeader([u8; 4]),
    InvalidChannelLayoutTag(u32),
    ChannelLayoutCountMismatch {
        tag_channels: u8,
        expected: u8,
    },
    ChannelBitmapMismatch,
    InvalidChannelDescriptionCount(u32),
    DuplicateChannelPosition(SpeakerPosition),
    UnsupportedSpeakerMapping(SpeakerPosition),
    CrossChunkMismatch(String),
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for CafAlacError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidCafMagic(magic) => {
                write!(f, "无效的 CAF 文件魔数：{magic:?}")
            }
            Self::UnsupportedCafVersion(ver) => {
                write!(f, "不支持的 CAF 文件版本：{ver}")
            }
            Self::InvalidChunkSize { chunk_type, size } => {
                write!(f, "块 {chunk_type:?} 的长度字段非法：{size}")
            }
            Self::InvalidUnknownSizeChunk(chunk_type) => {
                write!(
                    f,
                    "仅末尾 data 块允许使用未定长标记 -1，当前块为 {chunk_type:?}"
                )
            }
            Self::ChunkOutOfBounds {
                chunk_type,
                offset,
                size,
                total,
            } => {
                write!(
                    f,
                    "块 {chunk_type:?} 越界：偏移 {offset}，长度 {size}，总长度 {total}"
                )
            }
            Self::MissingRequiredChunk(chunk_type) => {
                write!(f, "缺少必需的 CAF 块：{chunk_type:?}")
            }
            Self::UnsupportedFormatId(id) => {
                write!(f, "不支持的编码格式标识：{id:?}，仅支持 alac")
            }
            Self::InvalidSampleRate(detail) => {
                write!(f, "采样率非法：{detail}")
            }
            Self::InvalidFrameLength(len) => {
                write!(
                    f,
                    "ALAC 帧采样数非法：{len}，必须在 1 到 {ALAC_MAX_FRAME_LENGTH} 之间"
                )
            }
            Self::InvalidCompatibleVersion(ver) => {
                write!(f, "ALAC 兼容版本号非法：{ver}，当前规范仅支持 0")
            }
            Self::UnsupportedBitDepth(depth) => {
                write!(f, "不支持的 ALAC 位深：{depth}，仅支持 16/20/24/32")
            }
            Self::InvalidFormatFlags(flags) => {
                write!(f, "非法的 CAF ALAC 格式标志位：{flags}")
            }
            Self::InvalidChannelCount(ch) => {
                write!(
                    f,
                    "声道数非法：{ch}，必须在 {ALAC_MIN_CHANNELS} 到 {ALAC_MAX_CHANNELS} 之间"
                )
            }
            Self::InvalidBytesPerPacket(bpp) => {
                write!(f, "ALAC 压缩包每包字节数必须为 0，实际为 {bpp}")
            }
            Self::InvalidCookieLength(len) => {
                write!(
                    f,
                    "ALAC Magic Cookie 长度非法：{len}，仅支持 24、36 或 48 字节"
                )
            }
            Self::InvalidAtomHeader(id) => {
                write!(f, "ALAC Magic Cookie 封装头标识非法：{id:?}")
            }
            Self::InvalidChannelLayoutTag(tag) => {
                write!(f, "未知或不支持的声道布局标签：0x{tag:08X}")
            }
            Self::ChannelLayoutCountMismatch {
                tag_channels,
                expected,
            } => {
                write!(
                    f,
                    "声道布局标签包含 {tag_channels} 个声道，与期望的 {expected} 个声道不一致"
                )
            }
            Self::ChannelBitmapMismatch => {
                write!(f, "当前标准布局标签要求位图字段为 0")
            }
            Self::InvalidChannelDescriptionCount(count) => {
                write!(f, "声道描述项数量非法：{count}")
            }
            Self::DuplicateChannelPosition(pos) => {
                write!(f, "声道位置重复：{pos:?}")
            }
            Self::UnsupportedSpeakerMapping(pos) => {
                write!(f, "不支持映射的扬声器位置：{pos:?}")
            }
            Self::CrossChunkMismatch(reason) => {
                write!(f, "CAF 跨块一致性校验失败：{reason}")
            }
            Self::ArithmeticOverflow(op) => {
                write!(f, "数值计算溢出：{op}")
            }
        }
    }
}

impl Error for CafAlacError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlacBitDepth {
    Bit16,
    Bit20,
    Bit24,
    Bit32,
}

impl AlacBitDepth {
    pub fn from_bits(bits: u8) -> Result<Self, CafAlacError> {
        match bits {
            16 => Ok(Self::Bit16),
            20 => Ok(Self::Bit20),
            24 => Ok(Self::Bit24),
            32 => Ok(Self::Bit32),
            other => Err(CafAlacError::UnsupportedBitDepth(other)),
        }
    }

    pub fn from_format_flags(flags: u32) -> Result<Self, CafAlacError> {
        match flags {
            1 => Ok(Self::Bit16),
            2 => Ok(Self::Bit20),
            3 => Ok(Self::Bit24),
            4 => Ok(Self::Bit32),
            other => Err(CafAlacError::InvalidFormatFlags(other)),
        }
    }

    pub fn bits(self) -> u8 {
        match self {
            Self::Bit16 => 16,
            Self::Bit20 => 20,
            Self::Bit24 => 24,
            Self::Bit32 => 32,
        }
    }

    pub fn format_flags(self) -> u32 {
        match self {
            Self::Bit16 => 1,
            Self::Bit20 => 2,
            Self::Bit24 => 3,
            Self::Bit32 => 4,
        }
    }

    pub fn pcm_container_bytes(self) -> usize {
        match self {
            Self::Bit16 => 2,
            Self::Bit20 | Self::Bit24 => 3,
            Self::Bit32 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerPosition {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftCenter,
    RightCenter,
    CenterSurround,
}

impl SpeakerPosition {
    pub fn to_caf_label(self) -> u32 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Center => 3,
            Self::Lfe => 4,
            Self::LeftSurround => 5,
            Self::RightSurround => 6,
            Self::LeftCenter => 7,
            Self::RightCenter => 8,
            Self::CenterSurround => 9,
        }
    }

    pub fn from_caf_label(label: u32) -> Result<Self, CafAlacError> {
        match label {
            1 => Ok(Self::Left),
            2 => Ok(Self::Right),
            3 => Ok(Self::Center),
            4 => Ok(Self::Lfe),
            5 => Ok(Self::LeftSurround),
            6 => Ok(Self::RightSurround),
            7 => Ok(Self::LeftCenter),
            8 => Ok(Self::RightCenter),
            9 => Ok(Self::CenterSurround),
            _ => Err(CafAlacError::InvalidChannelLayoutTag(label)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlacChannelLayoutTag {
    Mono,
    Stereo,
    Mpeg30B,
    Mpeg40B,
    Mpeg50D,
    Mpeg51D,
    Mpeg61B,
    Mpeg71B,
}

impl AlacChannelLayoutTag {
    pub fn from_tag_code(tag: u32) -> Result<Self, CafAlacError> {
        match tag {
            TAG_MONO => Ok(Self::Mono),
            TAG_STEREO => Ok(Self::Stereo),
            TAG_MPEG_3_0_B => Ok(Self::Mpeg30B),
            TAG_MPEG_4_0_B => Ok(Self::Mpeg40B),
            TAG_MPEG_5_0_D => Ok(Self::Mpeg50D),
            TAG_MPEG_5_1_D => Ok(Self::Mpeg51D),
            TAG_MPEG_6_1_B => Ok(Self::Mpeg61B),
            TAG_MPEG_7_1_B => Ok(Self::Mpeg71B),
            other => Err(CafAlacError::InvalidChannelLayoutTag(other)),
        }
    }

    pub fn default_for_channels(channels: u8) -> Result<Self, CafAlacError> {
        match channels {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            3 => Ok(Self::Mpeg30B),
            4 => Ok(Self::Mpeg40B),
            5 => Ok(Self::Mpeg50D),
            6 => Ok(Self::Mpeg51D),
            7 => Ok(Self::Mpeg61B),
            8 => Ok(Self::Mpeg71B),
            other => Err(CafAlacError::InvalidChannelCount(other)),
        }
    }

    pub fn tag_code(self) -> u32 {
        match self {
            Self::Mono => TAG_MONO,
            Self::Stereo => TAG_STEREO,
            Self::Mpeg30B => TAG_MPEG_3_0_B,
            Self::Mpeg40B => TAG_MPEG_4_0_B,
            Self::Mpeg50D => TAG_MPEG_5_0_D,
            Self::Mpeg51D => TAG_MPEG_5_1_D,
            Self::Mpeg61B => TAG_MPEG_6_1_B,
            Self::Mpeg71B => TAG_MPEG_7_1_B,
        }
    }

    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Mpeg30B => 3,
            Self::Mpeg40B => 4,
            Self::Mpeg50D => 5,
            Self::Mpeg51D => 6,
            Self::Mpeg61B => 7,
            Self::Mpeg71B => 8,
        }
    }

    pub fn alac_order(self) -> &'static [SpeakerPosition] {
        match self {
            Self::Mono => &[SpeakerPosition::Center],
            Self::Stereo => &[SpeakerPosition::Left, SpeakerPosition::Right],
            Self::Mpeg30B => &[
                SpeakerPosition::Center,
                SpeakerPosition::Left,
                SpeakerPosition::Right,
            ],
            Self::Mpeg40B => &[
                SpeakerPosition::Center,
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::CenterSurround,
            ],
            Self::Mpeg50D => &[
                SpeakerPosition::Center,
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
            ],
            Self::Mpeg51D => &[
                SpeakerPosition::Center,
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
                SpeakerPosition::Lfe,
            ],
            Self::Mpeg61B => &[
                SpeakerPosition::Center,
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
                SpeakerPosition::CenterSurround,
                SpeakerPosition::Lfe,
            ],
            Self::Mpeg71B => &[
                SpeakerPosition::Center,
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::LeftCenter,
                SpeakerPosition::RightCenter,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
                SpeakerPosition::Lfe,
            ],
        }
    }

    pub fn daw_canonical_order(self) -> &'static [SpeakerPosition] {
        match self {
            Self::Mono => &[SpeakerPosition::Center],
            Self::Stereo => &[SpeakerPosition::Left, SpeakerPosition::Right],
            Self::Mpeg30B => &[
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::Center,
            ],
            Self::Mpeg40B => &[
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::Center,
                SpeakerPosition::CenterSurround,
            ],
            Self::Mpeg50D => &[
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::Center,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
            ],
            Self::Mpeg51D => &[
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::Center,
                SpeakerPosition::Lfe,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
            ],
            Self::Mpeg61B => &[
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::Center,
                SpeakerPosition::Lfe,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
                SpeakerPosition::CenterSurround,
            ],
            Self::Mpeg71B => &[
                SpeakerPosition::Left,
                SpeakerPosition::Right,
                SpeakerPosition::Center,
                SpeakerPosition::Lfe,
                SpeakerPosition::LeftSurround,
                SpeakerPosition::RightSurround,
                SpeakerPosition::LeftCenter,
                SpeakerPosition::RightCenter,
            ],
        }
    }

    pub fn layout_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道 1.0",
            Self::Stereo => "立体声 2.0",
            Self::Mpeg30B => "三声道 3.0",
            Self::Mpeg40B => "四声道 4.0",
            Self::Mpeg50D => "环绕声 5.0",
            Self::Mpeg51D => "环绕声 5.1",
            Self::Mpeg61B => "环绕声 6.1",
            Self::Mpeg71B => "环绕声 7.1",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelReorderMap {
    pub tag: AlacChannelLayoutTag,
    pub alac_to_daw: Vec<usize>,
    pub daw_to_alac: Vec<usize>,
}

impl ChannelReorderMap {
    pub fn build(tag: AlacChannelLayoutTag) -> Result<Self, CafAlacError> {
        let alac_order = tag.alac_order();
        let daw_order = tag.daw_canonical_order();
        let mut alac_pos_index: BTreeMap<SpeakerPosition, usize> = BTreeMap::new();
        for (idx, pos) in alac_order.iter().enumerate() {
            if alac_pos_index.insert(*pos, idx).is_some() {
                return Err(CafAlacError::DuplicateChannelPosition(*pos));
            }
        }
        let mut daw_pos_index: BTreeMap<SpeakerPosition, usize> = BTreeMap::new();
        for (idx, pos) in daw_order.iter().enumerate() {
            if daw_pos_index.insert(*pos, idx).is_some() {
                return Err(CafAlacError::DuplicateChannelPosition(*pos));
            }
        }
        let mut alac_to_daw = Vec::with_capacity(alac_order.len());
        for pos in alac_order {
            let dst = daw_pos_index
                .get(pos)
                .copied()
                .ok_or(CafAlacError::UnsupportedSpeakerMapping(*pos))?;
            alac_to_daw.push(dst);
        }
        let mut daw_to_alac = Vec::with_capacity(daw_order.len());
        for pos in daw_order {
            let src = alac_pos_index
                .get(pos)
                .copied()
                .ok_or(CafAlacError::UnsupportedSpeakerMapping(*pos))?;
            daw_to_alac.push(src);
        }
        Ok(Self {
            tag,
            alac_to_daw,
            daw_to_alac,
        })
    }

    pub fn reorder_alac_to_daw<T: Copy>(&self, input: &[T]) -> Result<Vec<T>, CafAlacError> {
        if input.len() != self.alac_to_daw.len() {
            return Err(CafAlacError::ChannelLayoutCountMismatch {
                tag_channels: self.tag.channel_count(),
                expected: u8::try_from(input.len())
                    .map_err(|_| CafAlacError::ArithmeticOverflow("声道索引转换"))?,
            });
        }
        let mut out = Vec::with_capacity(input.len());
        for &src_idx in &self.daw_to_alac {
            out.push(input[src_idx]);
        }
        Ok(out)
    }

    pub fn reorder_daw_to_alac<T: Copy>(&self, input: &[T]) -> Result<Vec<T>, CafAlacError> {
        if input.len() != self.daw_to_alac.len() {
            return Err(CafAlacError::ChannelLayoutCountMismatch {
                tag_channels: self.tag.channel_count(),
                expected: u8::try_from(input.len())
                    .map_err(|_| CafAlacError::ArithmeticOverflow("声道索引转换"))?,
            });
        }
        let mut out = Vec::with_capacity(input.len());
        for &src_idx in &self.alac_to_daw {
            out.push(input[src_idx]);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafChannelDescription {
    pub channel_label: u32,
    pub channel_flags: u32,
    pub coordinates: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafChannelLayout {
    pub layout_tag: u32,
    pub channel_bitmap: u32,
    pub descriptions: Vec<CafChannelDescription>,
}

impl CafChannelLayout {
    pub fn from_alac_tag(tag: AlacChannelLayoutTag) -> Self {
        Self {
            layout_tag: tag.tag_code(),
            channel_bitmap: 0,
            descriptions: Vec::new(),
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CafAlacError> {
        if bytes.len() < 12 {
            return Err(CafAlacError::BufferTooShort {
                expected: 12,
                actual: bytes.len(),
            });
        }
        let layout_tag = read_u32_be(bytes, 0)?;
        let channel_bitmap = read_u32_be(bytes, 4)?;
        let desc_count = read_u32_be(bytes, 8)?;
        if desc_count > 64 {
            return Err(CafAlacError::InvalidChannelDescriptionCount(desc_count));
        }
        let desc_count_usize = usize::try_from(desc_count)
            .map_err(|_| CafAlacError::ArithmeticOverflow("声道描述计数转换"))?;
        let expected_len = desc_count_usize
            .checked_mul(20)
            .and_then(|v| v.checked_add(12))
            .ok_or(CafAlacError::ArithmeticOverflow("声道描述块长度计算"))?;
        if bytes.len() < expected_len {
            return Err(CafAlacError::BufferTooShort {
                expected: expected_len,
                actual: bytes.len(),
            });
        }
        let mut descriptions = Vec::with_capacity(desc_count_usize);
        let mut offset = 12usize;
        for _ in 0..desc_count_usize {
            let channel_label = read_u32_be(bytes, offset)?;
            let channel_flags = read_u32_be(bytes, offset + 4)?;
            let c0 = read_u32_be(bytes, offset + 8)?;
            let c1 = read_u32_be(bytes, offset + 12)?;
            let c2 = read_u32_be(bytes, offset + 16)?;
            descriptions.push(CafChannelDescription {
                channel_label,
                channel_flags,
                coordinates: [c0, c1, c2],
            });
            offset += 20;
        }
        if layout_tag != TAG_USE_CHANNEL_DESCRIPTIONS && channel_bitmap != 0 {
            return Err(CafAlacError::ChannelBitmapMismatch);
        }
        Ok(Self {
            layout_tag,
            channel_bitmap,
            descriptions,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, CafAlacError> {
        let count = u32::try_from(self.descriptions.len())
            .map_err(|_| CafAlacError::ArithmeticOverflow("声道描述数量溢出"))?;
        let total_len = self
            .descriptions
            .len()
            .checked_mul(20)
            .and_then(|v| v.checked_add(12))
            .ok_or(CafAlacError::ArithmeticOverflow("声道布局编码长度"))?;
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(&self.layout_tag.to_be_bytes());
        out.extend_from_slice(&self.channel_bitmap.to_be_bytes());
        out.extend_from_slice(&count.to_be_bytes());
        for desc in &self.descriptions {
            out.extend_from_slice(&desc.channel_label.to_be_bytes());
            out.extend_from_slice(&desc.channel_flags.to_be_bytes());
            out.extend_from_slice(&desc.coordinates[0].to_be_bytes());
            out.extend_from_slice(&desc.coordinates[1].to_be_bytes());
            out.extend_from_slice(&desc.coordinates[2].to_be_bytes());
        }
        Ok(out)
    }

    pub fn resolve_alac_tag(&self) -> Result<AlacChannelLayoutTag, CafAlacError> {
        if self.layout_tag != TAG_USE_CHANNEL_DESCRIPTIONS {
            return AlacChannelLayoutTag::from_tag_code(self.layout_tag);
        }
        let mut seen = BTreeSet::new();
        let mut positions = Vec::with_capacity(self.descriptions.len());
        for desc in &self.descriptions {
            let pos = SpeakerPosition::from_caf_label(desc.channel_label)?;
            if !seen.insert(pos) {
                return Err(CafAlacError::DuplicateChannelPosition(pos));
            }
            positions.push(pos);
        }
        let ch = u8::try_from(positions.len())
            .map_err(|_| CafAlacError::ArithmeticOverflow("描述声道数转换"))?;
        let candidate = AlacChannelLayoutTag::default_for_channels(ch)?;
        if candidate.alac_order() == positions.as_slice() {
            Ok(candidate)
        } else {
            Err(CafAlacError::InvalidChannelLayoutTag(self.layout_tag))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafAudioDescription {
    pub sample_rate: f64,
    pub format_id: [u8; 4],
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

impl CafAudioDescription {
    pub fn new_alac(
        sample_rate: u32,
        bit_depth: AlacBitDepth,
        channels: u8,
        frames_per_packet: u32,
    ) -> Result<Self, CafAlacError> {
        if sample_rate == 0 {
            return Err(CafAlacError::InvalidSampleRate(
                "采样率必须大于 0".to_string(),
            ));
        }
        if !(ALAC_MIN_CHANNELS..=ALAC_MAX_CHANNELS).contains(&channels) {
            return Err(CafAlacError::InvalidChannelCount(channels));
        }
        if frames_per_packet == 0 || frames_per_packet > ALAC_MAX_FRAME_LENGTH {
            return Err(CafAlacError::InvalidFrameLength(frames_per_packet));
        }
        Ok(Self {
            sample_rate: f64::from(sample_rate),
            format_id: ALAC_FORMAT_ID,
            format_flags: bit_depth.format_flags(),
            bytes_per_packet: 0,
            frames_per_packet,
            channels_per_frame: u32::from(channels),
            bits_per_channel: 0,
        })
    }

    pub fn validate(&self) -> Result<(), CafAlacError> {
        if self.format_id != ALAC_FORMAT_ID {
            return Err(CafAlacError::UnsupportedFormatId(self.format_id));
        }
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Err(CafAlacError::InvalidSampleRate(
                "采样率必须为正的有限数值".to_string(),
            ));
        }
        if self.format_flags != 0 {
            let _ = AlacBitDepth::from_format_flags(self.format_flags)?;
        }
        if self.bytes_per_packet != 0 {
            return Err(CafAlacError::InvalidBytesPerPacket(self.bytes_per_packet));
        }
        if self.frames_per_packet == 0 || self.frames_per_packet > ALAC_MAX_FRAME_LENGTH {
            return Err(CafAlacError::InvalidFrameLength(self.frames_per_packet));
        }
        let ch = u8::try_from(self.channels_per_frame)
            .map_err(|_| CafAlacError::InvalidChannelCount(u8::MAX))?;
        if !(ALAC_MIN_CHANNELS..=ALAC_MAX_CHANNELS).contains(&ch) {
            return Err(CafAlacError::InvalidChannelCount(ch));
        }
        Ok(())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CafAlacError> {
        if bytes.len() < CAF_DESC_CHUNK_LEN {
            return Err(CafAlacError::BufferTooShort {
                expected: CAF_DESC_CHUNK_LEN,
                actual: bytes.len(),
            });
        }
        let sr_bits = read_u64_be(bytes, 0)?;
        let sample_rate = f64::from_bits(sr_bits);
        let format_id = [bytes[8], bytes[9], bytes[10], bytes[11]];
        let format_flags = read_u32_be(bytes, 12)?;
        let bytes_per_packet = read_u32_be(bytes, 16)?;
        let frames_per_packet = read_u32_be(bytes, 20)?;
        let channels_per_frame = read_u32_be(bytes, 24)?;
        let bits_per_channel = read_u32_be(bytes, 28)?;
        let desc = Self {
            sample_rate,
            format_id,
            format_flags,
            bytes_per_packet,
            frames_per_packet,
            channels_per_frame,
            bits_per_channel,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn encode(&self) -> Result<[u8; CAF_DESC_CHUNK_LEN], CafAlacError> {
        self.validate()?;
        let mut out = [0u8; CAF_DESC_CHUNK_LEN];
        out[0..8].copy_from_slice(&self.sample_rate.to_bits().to_be_bytes());
        out[8..12].copy_from_slice(&self.format_id);
        out[12..16].copy_from_slice(&self.format_flags.to_be_bytes());
        out[16..20].copy_from_slice(&self.bytes_per_packet.to_be_bytes());
        out[20..24].copy_from_slice(&self.frames_per_packet.to_be_bytes());
        out[24..28].copy_from_slice(&self.channels_per_frame.to_be_bytes());
        out[28..32].copy_from_slice(&self.bits_per_channel.to_be_bytes());
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlacCookieEncoding {
    Raw24,
    WrappedAtom36,
    RawWithLayout48,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacMagicCookie {
    pub frame_length: u32,
    pub compatible_version: u8,
    pub bit_depth: AlacBitDepth,
    pub pb: u8,
    pub mb: u8,
    pub kb: u8,
    pub num_channels: u8,
    pub max_run: u16,
    pub max_frame_bytes: u32,
    pub avg_bit_rate: u32,
    pub sample_rate: u32,
    pub embedded_layout_tag: Option<AlacChannelLayoutTag>,
}

impl AlacMagicCookie {
    pub fn new_default(
        sample_rate: u32,
        bit_depth: AlacBitDepth,
        num_channels: u8,
    ) -> Result<Self, CafAlacError> {
        let cookie = Self {
            frame_length: ALAC_DEFAULT_FRAME_LENGTH,
            compatible_version: 0,
            bit_depth,
            pb: ALAC_DEFAULT_PB,
            mb: ALAC_DEFAULT_MB,
            kb: ALAC_DEFAULT_KB,
            num_channels,
            max_run: ALAC_DEFAULT_MAX_RUN,
            max_frame_bytes: 0,
            avg_bit_rate: 0,
            sample_rate,
            embedded_layout_tag: if num_channels > 2 {
                Some(AlacChannelLayoutTag::default_for_channels(num_channels)?)
            } else {
                None
            },
        };
        cookie.validate()?;
        Ok(cookie)
    }

    pub fn validate(&self) -> Result<(), CafAlacError> {
        if self.frame_length == 0 || self.frame_length > ALAC_MAX_FRAME_LENGTH {
            return Err(CafAlacError::InvalidFrameLength(self.frame_length));
        }
        if self.compatible_version != 0 {
            return Err(CafAlacError::InvalidCompatibleVersion(
                self.compatible_version,
            ));
        }
        if !(ALAC_MIN_CHANNELS..=ALAC_MAX_CHANNELS).contains(&self.num_channels) {
            return Err(CafAlacError::InvalidChannelCount(self.num_channels));
        }
        if self.sample_rate == 0 {
            return Err(CafAlacError::InvalidSampleRate(
                "Cookie 采样率必须大于 0".to_string(),
            ));
        }
        if let Some(tag) = self.embedded_layout_tag {
            if tag.channel_count() != self.num_channels {
                return Err(CafAlacError::ChannelLayoutCountMismatch {
                    tag_channels: tag.channel_count(),
                    expected: self.num_channels,
                });
            }
        }
        Ok(())
    }

    pub fn decode(bytes: &[u8]) -> Result<(Self, AlacCookieEncoding), CafAlacError> {
        match bytes.len() {
            ALAC_COOKIE_CONFIG_LEN => {
                let mut cookie = decode_specific_config(&bytes[0..ALAC_COOKIE_CONFIG_LEN])?;
                cookie.embedded_layout_tag = None;
                cookie.validate()?;
                Ok((cookie, AlacCookieEncoding::Raw24))
            }
            ALAC_COOKIE_WRAPPED_LEN => {
                let atom_size = read_u32_be(bytes, 0)?;
                let atom_id = [bytes[4], bytes[5], bytes[6], bytes[7]];
                if atom_size != ALAC_COOKIE_WRAPPED_LEN as u32 || atom_id != ALAC_FORMAT_ID {
                    return Err(CafAlacError::InvalidAtomHeader(atom_id));
                }
                let mut cookie = decode_specific_config(
                    &bytes[ALAC_COOKIE_ATOM_HEADER_LEN..ALAC_COOKIE_WRAPPED_LEN],
                )?;
                cookie.embedded_layout_tag = None;
                cookie.validate()?;
                Ok((cookie, AlacCookieEncoding::WrappedAtom36))
            }
            ALAC_COOKIE_WITH_LAYOUT_LEN => {
                let mut cookie = decode_specific_config(&bytes[0..ALAC_COOKIE_CONFIG_LEN])?;
                let info_size = read_u32_be(bytes, ALAC_COOKIE_CONFIG_LEN)?;
                let info_id = [
                    bytes[ALAC_COOKIE_CONFIG_LEN + 4],
                    bytes[ALAC_COOKIE_CONFIG_LEN + 5],
                    bytes[ALAC_COOKIE_CONFIG_LEN + 6],
                    bytes[ALAC_COOKIE_CONFIG_LEN + 7],
                ];
                if info_size != ALAC_CHANNEL_LAYOUT_INFO_LEN as u32 || info_id != CHUNK_CHAN {
                    return Err(CafAlacError::InvalidAtomHeader(info_id));
                }
                let tag_code = read_u32_be(bytes, ALAC_COOKIE_CONFIG_LEN + 12)?;
                let tag = AlacChannelLayoutTag::from_tag_code(tag_code)?;
                cookie.embedded_layout_tag = Some(tag);
                cookie.validate()?;
                Ok((cookie, AlacCookieEncoding::RawWithLayout48))
            }
            other => Err(CafAlacError::InvalidCookieLength(other)),
        }
    }

    pub fn encode(&self, encoding: AlacCookieEncoding) -> Result<Vec<u8>, CafAlacError> {
        self.validate()?;
        let cfg = encode_specific_config(self);
        match encoding {
            AlacCookieEncoding::Raw24 => Ok(cfg.to_vec()),
            AlacCookieEncoding::WrappedAtom36 => {
                let mut out = Vec::with_capacity(ALAC_COOKIE_WRAPPED_LEN);
                out.extend_from_slice(&(ALAC_COOKIE_WRAPPED_LEN as u32).to_be_bytes());
                out.extend_from_slice(&ALAC_FORMAT_ID);
                out.extend_from_slice(&0u32.to_be_bytes());
                out.extend_from_slice(&cfg);
                Ok(out)
            }
            AlacCookieEncoding::RawWithLayout48 => {
                let tag = match self.embedded_layout_tag {
                    Some(t) => t,
                    None => AlacChannelLayoutTag::default_for_channels(self.num_channels)?,
                };
                let mut out = Vec::with_capacity(ALAC_COOKIE_WITH_LAYOUT_LEN);
                out.extend_from_slice(&cfg);
                out.extend_from_slice(&(ALAC_CHANNEL_LAYOUT_INFO_LEN as u32).to_be_bytes());
                out.extend_from_slice(&CHUNK_CHAN);
                out.extend_from_slice(&0u32.to_be_bytes());
                out.extend_from_slice(&tag.tag_code().to_be_bytes());
                out.extend_from_slice(&0u32.to_be_bytes());
                out.extend_from_slice(&0u32.to_be_bytes());
                Ok(out)
            }
        }
    }

    pub fn frame_duration_micros(&self) -> Result<u64, CafAlacError> {
        let num = u64::from(self.frame_length)
            .checked_mul(1_000_000u64)
            .ok_or(CafAlacError::ArithmeticOverflow("帧时长微秒计算"))?;
        Ok(num / u64::from(self.sample_rate))
    }

    pub fn nominal_frame_pcm_bytes(&self) -> Result<usize, CafAlacError> {
        let frames = usize::try_from(self.frame_length)
            .map_err(|_| CafAlacError::ArithmeticOverflow("帧长度转换"))?;
        frames
            .checked_mul(usize::from(self.num_channels))
            .and_then(|v| v.checked_mul(self.bit_depth.pcm_container_bytes()))
            .ok_or(CafAlacError::ArithmeticOverflow("单帧 PCM 字节计算"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafChunkEntry {
    pub chunk_type: [u8; 4],
    pub header_offset: usize,
    pub payload_offset: usize,
    pub payload_size: usize,
    pub is_unknown_size: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafChunkIndex {
    pub file_version: u16,
    pub file_flags: u16,
    pub entries: Vec<CafChunkEntry>,
    pub counts_by_type: BTreeMap<[u8; 4], usize>,
}

pub fn extract_caf_chunk_index(data: &[u8]) -> Result<CafChunkIndex, CafAlacError> {
    if data.len() < CAF_FILE_HEADER_LEN {
        return Err(CafAlacError::BufferTooShort {
            expected: CAF_FILE_HEADER_LEN,
            actual: data.len(),
        });
    }
    let magic = [data[0], data[1], data[2], data[3]];
    if magic != CAF_FILE_MAGIC {
        return Err(CafAlacError::InvalidCafMagic(magic));
    }
    let file_version = read_u16_be(data, 4)?;
    if file_version != CAF_SUPPORTED_VERSION {
        return Err(CafAlacError::UnsupportedCafVersion(file_version));
    }
    let file_flags = read_u16_be(data, 6)?;
    let mut entries = Vec::new();
    let mut counts_by_type: BTreeMap<[u8; 4], usize> = BTreeMap::new();
    let mut offset = CAF_FILE_HEADER_LEN;
    while offset < data.len() {
        if data.len() - offset < CAF_CHUNK_HEADER_LEN {
            return Err(CafAlacError::BufferTooShort {
                expected: offset + CAF_CHUNK_HEADER_LEN,
                actual: data.len(),
            });
        }
        let chunk_type = [
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ];
        let raw_size = read_i64_be(data, offset + 4)?;
        let payload_offset = offset + CAF_CHUNK_HEADER_LEN;
        let (payload_size, is_unknown_size) = if raw_size == -1 {
            if chunk_type != CHUNK_DATA {
                return Err(CafAlacError::InvalidUnknownSizeChunk(chunk_type));
            }
            (data.len() - payload_offset, true)
        } else if raw_size < 0 {
            return Err(CafAlacError::InvalidChunkSize {
                chunk_type,
                size: raw_size,
            });
        } else {
            let sz = usize::try_from(raw_size)
                .map_err(|_| CafAlacError::ArithmeticOverflow("块长度转换"))?;
            let end = payload_offset
                .checked_add(sz)
                .ok_or(CafAlacError::ArithmeticOverflow("块结束偏移计算"))?;
            if end > data.len() {
                return Err(CafAlacError::ChunkOutOfBounds {
                    chunk_type,
                    offset: payload_offset,
                    size: sz,
                    total: data.len(),
                });
            }
            (sz, false)
        };
        *counts_by_type.entry(chunk_type).or_insert(0) += 1;
        entries.push(CafChunkEntry {
            chunk_type,
            header_offset: offset,
            payload_offset,
            payload_size,
            is_unknown_size,
        });
        offset = payload_offset + payload_size;
    }
    Ok(CafChunkIndex {
        file_version,
        file_flags,
        entries,
        counts_by_type,
    })
}

pub fn extract_caf_chunk_payload<'a>(
    data: &'a [u8],
    index: &CafChunkIndex,
    chunk_type: [u8; 4],
) -> Option<&'a [u8]> {
    let entry = index.entries.iter().find(|e| e.chunk_type == chunk_type)?;
    data.get(entry.payload_offset..entry.payload_offset + entry.payload_size)
}

pub fn build_caf_container(chunks: &[([u8; 4], &[u8])]) -> Result<Vec<u8>, CafAlacError> {
    let mut total = CAF_FILE_HEADER_LEN;
    for (_, payload) in chunks {
        total = total
            .checked_add(CAF_CHUNK_HEADER_LEN)
            .and_then(|v| v.checked_add(payload.len()))
            .ok_or(CafAlacError::ArithmeticOverflow("CAF 容器总长度计算"))?;
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&CAF_FILE_MAGIC);
    out.extend_from_slice(&CAF_SUPPORTED_VERSION.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    for (chunk_type, payload) in chunks {
        let sz = i64::try_from(payload.len())
            .map_err(|_| CafAlacError::ArithmeticOverflow("块长度写入转换"))?;
        out.extend_from_slice(chunk_type);
        out.extend_from_slice(&sz.to_be_bytes());
        out.extend_from_slice(payload);
    }
    Ok(out)
}

pub fn upsert_caf_kuki_chunk(caf_bytes: &[u8], new_kuki: &[u8]) -> Result<Vec<u8>, CafAlacError> {
    let index = extract_caf_chunk_index(caf_bytes)?;
    let _ = AlacMagicCookie::decode(new_kuki)?;
    let mut out = Vec::with_capacity(caf_bytes.len() + new_kuki.len() + CAF_CHUNK_HEADER_LEN);
    out.extend_from_slice(&caf_bytes[0..CAF_FILE_HEADER_LEN]);
    let mut replaced = false;
    let new_kuki_size = i64::try_from(new_kuki.len())
        .map_err(|_| CafAlacError::ArithmeticOverflow("新 kuki 长度转换"))?;
    for entry in &index.entries {
        if entry.chunk_type == CHUNK_KUKI {
            if !replaced {
                out.extend_from_slice(&CHUNK_KUKI);
                out.extend_from_slice(&new_kuki_size.to_be_bytes());
                out.extend_from_slice(new_kuki);
                replaced = true;
            }
            continue;
        }
        if entry.chunk_type == CHUNK_DATA && !replaced {
            out.extend_from_slice(&CHUNK_KUKI);
            out.extend_from_slice(&new_kuki_size.to_be_bytes());
            out.extend_from_slice(new_kuki);
            replaced = true;
        }
        let end = entry.payload_offset + entry.payload_size;
        out.extend_from_slice(&caf_bytes[entry.header_offset..end]);
    }
    if !replaced {
        out.extend_from_slice(&CHUNK_KUKI);
        out.extend_from_slice(&new_kuki_size.to_be_bytes());
        out.extend_from_slice(new_kuki);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafAlacInspectionReport {
    pub description: CafAudioDescription,
    pub cookie: AlacMagicCookie,
    pub cookie_encoding: AlacCookieEncoding,
    pub resolved_layout: AlacChannelLayoutTag,
    pub frame_duration_micros: u64,
    pub nominal_frame_pcm_bytes: usize,
    pub nominal_pcm_bps: u64,
    pub chunk_counts: BTreeMap<[u8; 4], usize>,
    pub fingerprint_fnv1a64: u64,
}

pub fn validate_caf_alac_consistency(
    desc: &CafAudioDescription,
    cookie: &AlacMagicCookie,
    chan: Option<&CafChannelLayout>,
) -> Result<AlacChannelLayoutTag, CafAlacError> {
    desc.validate()?;
    cookie.validate()?;
    let desc_sr = desc.sample_rate.round();
    if (desc.sample_rate - f64::from(cookie.sample_rate)).abs() > 0.001
        || desc_sr != f64::from(cookie.sample_rate)
    {
        return Err(CafAlacError::CrossChunkMismatch(format!(
            "desc 采样率 {} 与 kuki 采样率 {} 不一致",
            desc.sample_rate, cookie.sample_rate
        )));
    }
    if desc.frames_per_packet != cookie.frame_length {
        return Err(CafAlacError::CrossChunkMismatch(format!(
            "desc 每包帧数 {} 与 kuki 帧采样数 {} 不一致",
            desc.frames_per_packet, cookie.frame_length
        )));
    }
    if desc.channels_per_frame != u32::from(cookie.num_channels) {
        return Err(CafAlacError::CrossChunkMismatch(format!(
            "desc 声道数 {} 与 kuki 声道数 {} 不一致",
            desc.channels_per_frame, cookie.num_channels
        )));
    }
    if desc.format_flags != 0 && desc.format_flags != cookie.bit_depth.format_flags() {
        return Err(CafAlacError::CrossChunkMismatch(format!(
            "desc 格式标志位 {} 与 kuki 位深 {} 位对应标志 {} 不一致",
            desc.format_flags,
            cookie.bit_depth.bits(),
            cookie.bit_depth.format_flags()
        )));
    }
    let resolved = if let Some(layout) = chan {
        let tag = layout.resolve_alac_tag()?;
        if tag.channel_count() != cookie.num_channels {
            return Err(CafAlacError::ChannelLayoutCountMismatch {
                tag_channels: tag.channel_count(),
                expected: cookie.num_channels,
            });
        }
        if let Some(embedded) = cookie.embedded_layout_tag {
            if embedded != tag {
                return Err(CafAlacError::CrossChunkMismatch(format!(
                    "kuki 内嵌声道布局 0x{:08X} 与 chan 块布局 0x{:08X} 不一致",
                    embedded.tag_code(),
                    tag.tag_code()
                )));
            }
        }
        tag
    } else if let Some(embedded) = cookie.embedded_layout_tag {
        embedded
    } else {
        AlacChannelLayoutTag::default_for_channels(cookie.num_channels)?
    };
    Ok(resolved)
}

pub fn inspect_caf_alac(caf_bytes: &[u8]) -> Result<CafAlacInspectionReport, CafAlacError> {
    let index = extract_caf_chunk_index(caf_bytes)?;
    let desc_bytes = extract_caf_chunk_payload(caf_bytes, &index, CHUNK_DESC)
        .ok_or(CafAlacError::MissingRequiredChunk(CHUNK_DESC))?;
    let kuki_bytes = extract_caf_chunk_payload(caf_bytes, &index, CHUNK_KUKI)
        .ok_or(CafAlacError::MissingRequiredChunk(CHUNK_KUKI))?;
    let desc = CafAudioDescription::decode(desc_bytes)?;
    let (cookie, cookie_encoding) = AlacMagicCookie::decode(kuki_bytes)?;
    let chan = match extract_caf_chunk_payload(caf_bytes, &index, CHUNK_CHAN) {
        Some(raw) => Some(CafChannelLayout::decode(raw)?),
        None => None,
    };
    let resolved_layout = validate_caf_alac_consistency(&desc, &cookie, chan.as_ref())?;
    let frame_duration_micros = cookie.frame_duration_micros()?;
    let nominal_frame_pcm_bytes = cookie.nominal_frame_pcm_bytes()?;
    let nominal_pcm_bps = u64::from(cookie.sample_rate)
        .checked_mul(u64::from(cookie.num_channels))
        .and_then(|v| v.checked_mul(u64::from(cookie.bit_depth.bits())))
        .ok_or(CafAlacError::ArithmeticOverflow("标称 PCM 比特率计算"))?;
    let fingerprint_fnv1a64 = compute_report_fingerprint(&desc, &cookie, resolved_layout);
    Ok(CafAlacInspectionReport {
        description: desc,
        cookie,
        cookie_encoding,
        resolved_layout,
        frame_duration_micros,
        nominal_frame_pcm_bytes,
        nominal_pcm_bps,
        chunk_counts: index.counts_by_type,
        fingerprint_fnv1a64,
    })
}

fn decode_specific_config(bytes: &[u8]) -> Result<AlacMagicCookie, CafAlacError> {
    if bytes.len() < ALAC_COOKIE_CONFIG_LEN {
        return Err(CafAlacError::BufferTooShort {
            expected: ALAC_COOKIE_CONFIG_LEN,
            actual: bytes.len(),
        });
    }
    let frame_length = read_u32_be(bytes, 0)?;
    let compatible_version = bytes[4];
    let bit_depth = AlacBitDepth::from_bits(bytes[5])?;
    let pb = bytes[6];
    let mb = bytes[7];
    let kb = bytes[8];
    let num_channels = bytes[9];
    let max_run = read_u16_be(bytes, 10)?;
    let max_frame_bytes = read_u32_be(bytes, 12)?;
    let avg_bit_rate = read_u32_be(bytes, 16)?;
    let sample_rate = read_u32_be(bytes, 20)?;
    Ok(AlacMagicCookie {
        frame_length,
        compatible_version,
        bit_depth,
        pb,
        mb,
        kb,
        num_channels,
        max_run,
        max_frame_bytes,
        avg_bit_rate,
        sample_rate,
        embedded_layout_tag: None,
    })
}

fn encode_specific_config(cookie: &AlacMagicCookie) -> [u8; ALAC_COOKIE_CONFIG_LEN] {
    let mut out = [0u8; ALAC_COOKIE_CONFIG_LEN];
    out[0..4].copy_from_slice(&cookie.frame_length.to_be_bytes());
    out[4] = cookie.compatible_version;
    out[5] = cookie.bit_depth.bits();
    out[6] = cookie.pb;
    out[7] = cookie.mb;
    out[8] = cookie.kb;
    out[9] = cookie.num_channels;
    out[10..12].copy_from_slice(&cookie.max_run.to_be_bytes());
    out[12..16].copy_from_slice(&cookie.max_frame_bytes.to_be_bytes());
    out[16..20].copy_from_slice(&cookie.avg_bit_rate.to_be_bytes());
    out[20..24].copy_from_slice(&cookie.sample_rate.to_be_bytes());
    out
}

fn compute_report_fingerprint(
    desc: &CafAudioDescription,
    cookie: &AlacMagicCookie,
    layout: AlacChannelLayoutTag,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &desc.format_id);
    hash = fnv1a_update(hash, &desc.format_flags.to_be_bytes());
    hash = fnv1a_update(hash, &cookie.frame_length.to_be_bytes());
    hash = fnv1a_update(hash, &[cookie.bit_depth.bits(), cookie.num_channels]);
    hash = fnv1a_update(hash, &cookie.sample_rate.to_be_bytes());
    hash = fnv1a_update(hash, &layout.tag_code().to_be_bytes());
    hash
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, CafAlacError> {
    let end = offset
        .checked_add(2)
        .ok_or(CafAlacError::ArithmeticOverflow("读取 u16 偏移"))?;
    let slice = bytes.get(offset..end).ok_or(CafAlacError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, CafAlacError> {
    let end = offset
        .checked_add(4)
        .ok_or(CafAlacError::ArithmeticOverflow("读取 u32 偏移"))?;
    let slice = bytes.get(offset..end).ok_or(CafAlacError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Result<u64, CafAlacError> {
    let end = offset
        .checked_add(8)
        .ok_or(CafAlacError::ArithmeticOverflow("读取 u64 偏移"))?;
    let slice = bytes.get(offset..end).ok_or(CafAlacError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i64_be(bytes: &[u8], offset: usize) -> Result<i64, CafAlacError> {
    let bits = read_u64_be(bytes, offset)?;
    Ok(i64::from_be_bytes(bits.to_be_bytes()))
}

#[cfg(test)]
mod tests;
