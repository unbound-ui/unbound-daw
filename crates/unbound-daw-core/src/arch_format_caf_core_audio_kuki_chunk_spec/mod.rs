use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CAF_MAGIC: [u8; 4] = *b"caff";
const CAF_VERSION_V1: u16 = 1;
const CAF_FILE_HEADER_LEN: usize = 8;
const CAF_CHUNK_HEADER_LEN: usize = 12;
const CAF_DESC_PAYLOAD_LEN: usize = 32;
const CAF_PAKT_HEADER_LEN: usize = 24;
const CAF_DATA_EDIT_COUNT_LEN: usize = 4;
const MAX_VLQ_BYTES: usize = 10;
const MAX_KUKI_BYTES: usize = 16 * 1024 * 1024;
const ALAC_COOKIE_LEN_RAW: usize = 24;
const ALAC_COOKIE_LEN_ATOM: usize = 36;
const OPUS_HEAD_MIN_LEN: usize = 19;

pub fn caf_file_magic() -> [u8; 4] {
    CAF_MAGIC
}

pub fn caf_supported_version() -> u16 {
    CAF_VERSION_V1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CafChunkType {
    Desc,
    Kuki,
    Pakt,
    Data,
    Free,
    Info,
    Chan,
    Uuid,
    Unknown([u8; 4]),
}

impl CafChunkType {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Self {
        match &fourcc {
            b"desc" => Self::Desc,
            b"kuki" => Self::Kuki,
            b"pakt" => Self::Pakt,
            b"data" => Self::Data,
            b"free" => Self::Free,
            b"info" => Self::Info,
            b"chan" => Self::Chan,
            b"uuid" => Self::Uuid,
            _ => Self::Unknown(fourcc),
        }
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::Desc => *b"desc",
            Self::Kuki => *b"kuki",
            Self::Pakt => *b"pakt",
            Self::Data => *b"data",
            Self::Free => *b"free",
            Self::Info => *b"info",
            Self::Chan => *b"chan",
            Self::Uuid => *b"uuid",
            Self::Unknown(raw) => raw,
        }
    }

    pub fn label(self) -> String {
        let bytes = self.to_fourcc();
        let mut out = String::with_capacity(4);
        for b in bytes {
            if b.is_ascii_graphic() || b == b' ' {
                out.push(b as char);
            } else {
                out.push('?');
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CafCodecKind {
    LinearPcm,
    Aac,
    Alac,
    Flac,
    Opus,
    Other([u8; 4]),
}

impl CafCodecKind {
    pub fn from_format_id(id: [u8; 4]) -> Self {
        match &id {
            b"lpcm" => Self::LinearPcm,
            b"aac " | b"aach" | b"aacp" => Self::Aac,
            b"alac" => Self::Alac,
            b"flac" => Self::Flac,
            b"opus" => Self::Opus,
            _ => Self::Other(id),
        }
    }

    pub fn requires_magic_cookie(self) -> bool {
        matches!(self, Self::Aac | Self::Alac | Self::Flac | Self::Opus)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CafParseError {
    BufferTooShort {
        context: &'static str,
        required: usize,
        actual: usize,
    },
    InvalidMagic {
        found: [u8; 4],
    },
    UnsupportedVersion {
        version: u16,
    },
    InvalidFlags {
        flags: u16,
    },
    NegativeChunkSize {
        chunk: [u8; 4],
        size: i64,
    },
    UnboundedChunkNotAllowed {
        chunk: [u8; 4],
    },
    UnboundedDataNotLast {
        offset: u64,
    },
    ChunkOffsetOverflow {
        offset: u64,
        size: u64,
    },
    ChunkOutOfBounds {
        chunk: [u8; 4],
        end_offset: u64,
        file_len: u64,
    },
    FirstChunkNotDesc {
        found: [u8; 4],
    },
    DuplicateSingletonChunk {
        chunk: [u8; 4],
    },
    MissingRequiredChunk {
        chunk: [u8; 4],
    },
    InvalidDescSize {
        size: u64,
    },
    InvalidSampleRate {
        rate_bits: u64,
    },
    ZeroChannels,
    ZeroBitsPerChannelForPcm,
    InvalidKukiSize {
        size: usize,
    },
    InvalidKukiMagic {
        codec: [u8; 4],
        reason: &'static str,
    },
    InvalidPaktHeaderSize {
        size: u64,
    },
    NegativePaktField {
        field: &'static str,
        value: i64,
    },
    VlqTruncated,
    VlqOverflow,
    PaktTrailingBytes {
        remaining: usize,
    },
    PaktFrameAccountingMismatch {
        total_frames: u64,
        required_min_frames: u64,
    },
    PaktDataSizeOverflow {
        packet_index: u64,
    },
    PaktExceedsDataPayload {
        pakt_total_bytes: u64,
        data_audio_bytes: u64,
    },
    InvalidDataChunkSize {
        size: u64,
    },
    MissingPacketTableForVariableCodec,
    MissingMagicCookieForCodec {
        codec: [u8; 4],
    },
    FrameOutOfRange {
        frame: u64,
        valid_frames: u64,
    },
    MissingPacketTableForSeek,
}

impl fmt::Display for CafParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                context,
                required,
                actual,
            } => write!(
                f,
                "缓冲区长度不足（{}）：至少需要 {} 字节，实际仅 {} 字节",
                context, required, actual
            ),
            Self::InvalidMagic { found } => write!(
                f,
                "无效的 CAF 文件魔数：期望 caff，实际 {:02X}{:02X}{:02X}{:02X}",
                found[0], found[1], found[2], found[3]
            ),
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 CAF 文件版本：{}（仅支持版本 1）", version)
            }
            Self::InvalidFlags { flags } => {
                write!(f, "非法的 CAF 文件头标志位：{}（v1 规范要求为 0）", flags)
            }
            Self::NegativeChunkSize { chunk, size } => write!(
                f,
                "块 {:?} 的 64 位长度字段为非法负数：{}",
                CafChunkType::from_fourcc(*chunk).label(),
                size
            ),
            Self::UnboundedChunkNotAllowed { chunk } => write!(
                f,
                "块 {:?} 不允许使用 -1 不定长标记（仅末位 data 块允许）",
                CafChunkType::from_fourcc(*chunk).label()
            ),
            Self::UnboundedDataNotLast { offset } => {
                write!(f, "不定长 data 块（偏移 {}）后不允许再出现其他块", offset)
            }
            Self::ChunkOffsetOverflow { offset, size } => {
                write!(f, "64 位块偏移计算溢出：起始偏移 {}，长度 {}", offset, size)
            }
            Self::ChunkOutOfBounds {
                chunk,
                end_offset,
                file_len,
            } => write!(
                f,
                "块 {:?} 越界：结束偏移 {} 超过文件总长度 {}",
                CafChunkType::from_fourcc(*chunk).label(),
                end_offset,
                file_len
            ),
            Self::FirstChunkNotDesc { found } => write!(
                f,
                "CAF 规范要求首个块必须为 desc，实际为 {:?}",
                CafChunkType::from_fourcc(*found).label()
            ),
            Self::DuplicateSingletonChunk { chunk } => write!(
                f,
                "唯一性块 {:?} 重复出现",
                CafChunkType::from_fourcc(*chunk).label()
            ),
            Self::MissingRequiredChunk { chunk } => write!(
                f,
                "缺少必需块 {:?}",
                CafChunkType::from_fourcc(*chunk).label()
            ),
            Self::InvalidDescSize { size } => {
                write!(f, "desc 块载荷长度无效：期望 32 字节，实际 {} 字节", size)
            }
            Self::InvalidSampleRate { rate_bits } => {
                write!(
                    f,
                    "desc 块采样率无效（IEEE-754 位模式 0x{:016X}）",
                    rate_bits
                )
            }
            Self::ZeroChannels => write!(f, "desc 块声道数必须大于 0"),
            Self::ZeroBitsPerChannelForPcm => write!(f, "LPCM 格式的每声道位深必须大于 0"),
            Self::InvalidKukiSize { size } => {
                write!(f, "kuki 魔法 Cookie 长度超出允许范围：{} 字节", size)
            }
            Self::InvalidKukiMagic { codec, reason } => write!(
                f,
                "编码 {:?} 的 kuki 魔法 Cookie 校验失败：{}",
                CafCodecKind::from_format_id(*codec),
                reason
            ),
            Self::InvalidPaktHeaderSize { size } => {
                write!(f, "pakt 块载荷过短：至少需要 24 字节头，实际 {} 字节", size)
            }
            Self::NegativePaktField { field, value } => {
                write!(f, "pakt 块字段 {} 不能为负数：{}", field, value)
            }
            Self::VlqTruncated => write!(f, "pakt 包表可变长整数截断，缺少终止字节"),
            Self::VlqOverflow => write!(f, "pakt 包表可变长整数超出 64 位无符号整数范围"),
            Self::PaktTrailingBytes { remaining } => {
                write!(f, "pakt 包表尾部存在未解析冗余字节：{} 字节", remaining)
            }
            Self::PaktFrameAccountingMismatch {
                total_frames,
                required_min_frames,
            } => write!(
                f,
                "pakt 帧数账目不一致：包表总帧数 {} 小于有效帧+前导帧+尾帧之和 {}",
                total_frames, required_min_frames
            ),
            Self::PaktDataSizeOverflow { packet_index } => {
                write!(f, "pakt 包表第 {} 包累计字节偏移或帧偏移溢出", packet_index)
            }
            Self::PaktExceedsDataPayload {
                pakt_total_bytes,
                data_audio_bytes,
            } => write!(
                f,
                "pakt 包表总字节数 {} 超过 data 块可用音频字节数 {}",
                pakt_total_bytes, data_audio_bytes
            ),
            Self::InvalidDataChunkSize { size } => {
                write!(
                    f,
                    "data 块载荷过短：至少需要 4 字节 editCount，实际 {} 字节",
                    size
                )
            }
            Self::MissingPacketTableForVariableCodec => {
                write!(f, "可变包长或可变帧数格式缺少必需的 pakt 包表块")
            }
            Self::MissingMagicCookieForCodec { codec } => write!(
                f,
                "压缩编码 {:?} 缺少必需的 kuki 魔法 Cookie 块",
                CafCodecKind::from_format_id(*codec)
            ),
            Self::FrameOutOfRange {
                frame,
                valid_frames,
            } => write!(f, "目标帧索引 {} 超出有效帧范围 0..{}", frame, valid_frames),
            Self::MissingPacketTableForSeek => write!(f, "容器缺少 pakt 包表，无法按包执行定位"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_type: [u8; 4],
    pub version: u16,
    pub flags: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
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
    pub fn codec_kind(&self) -> CafCodecKind {
        CafCodecKind::from_format_id(self.format_id)
    }

    pub fn is_variable_bytes_per_packet(&self) -> bool {
        self.bytes_per_packet == 0
    }

    pub fn is_variable_frames_per_packet(&self) -> bool {
        self.frames_per_packet == 0
    }

    pub fn requires_packet_table(&self) -> bool {
        self.is_variable_bytes_per_packet() || self.is_variable_frames_per_packet()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafMagicCookie {
    pub codec_kind: CafCodecKind,
    pub format_id: [u8; 4],
    pub raw_bytes: Vec<u8>,
    pub signature_tag: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketTableHeader {
    pub number_packets: i64,
    pub number_valid_frames: i64,
    pub priming_frames: i32,
    pub remainder_frames: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketEntry {
    pub packet_index: u64,
    pub byte_offset: u64,
    pub byte_size: u64,
    pub frame_offset: u64,
    pub frame_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafPacketTable {
    pub header: CafPacketTableHeader,
    pub entries: Vec<CafPacketEntry>,
    pub total_packet_bytes: u64,
    pub total_frames: u64,
}

impl CafPacketTable {
    pub fn locate_packet_by_frame(&self, target_frame: u64) -> Option<CafPacketEntry> {
        if self.entries.is_empty() {
            return None;
        }
        let mut low = 0usize;
        let mut high = self.entries.len();
        while low < high {
            let mid = low + (high - low) / 2;
            let entry = self.entries[mid];
            let entry_end = entry.frame_offset.saturating_add(entry.frame_count);
            if target_frame < entry.frame_offset {
                high = mid;
            } else if target_frame >= entry_end {
                low = mid + 1;
            } else {
                return Some(entry);
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafDataChunk {
    pub edit_count: u32,
    pub chunk_header_offset: u64,
    pub audio_data_offset: u64,
    pub audio_data_len: u64,
    pub is_unbounded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkRecord {
    pub chunk_type: CafChunkType,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub declared_size: i64,
    pub effective_size: u64,
    pub is_unbounded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafSeekResult {
    pub packet_index: u64,
    pub absolute_file_offset: u64,
    pub relative_audio_offset: u64,
    pub packet_size_bytes: u64,
    pub frame_offset_in_packet: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafContainerSpec {
    pub header: CafFileHeader,
    pub desc: CafAudioDescription,
    pub kuki: Option<CafMagicCookie>,
    pub pakt: Option<CafPacketTable>,
    pub data: CafDataChunk,
    pub chunks: Vec<CafChunkRecord>,
    pub chunk_index: BTreeMap<String, Vec<usize>>,
    pub present_tags: BTreeSet<String>,
}

impl CafContainerSpec {
    pub fn resolve_frame_offset(&self, frame: u64) -> Result<CafSeekResult, CafParseError> {
        let pakt = self
            .pakt
            .as_ref()
            .ok_or(CafParseError::MissingPacketTableForSeek)?;
        let valid_frames = u64::try_from(pakt.header.number_valid_frames).map_err(|_| {
            CafParseError::NegativePaktField {
                field: "mNumberValidFrames",
                value: pakt.header.number_valid_frames,
            }
        })?;
        if frame >= valid_frames {
            return Err(CafParseError::FrameOutOfRange {
                frame,
                valid_frames,
            });
        }
        let priming = u64::try_from(pakt.header.priming_frames).map_err(|_| {
            CafParseError::NegativePaktField {
                field: "mPrimingFrames",
                value: i64::from(pakt.header.priming_frames),
            }
        })?;
        let physical_frame = frame
            .checked_add(priming)
            .ok_or(CafParseError::PaktDataSizeOverflow { packet_index: 0 })?;
        let entry =
            pakt.locate_packet_by_frame(physical_frame)
                .ok_or(CafParseError::FrameOutOfRange {
                    frame,
                    valid_frames,
                })?;
        let absolute_file_offset = self
            .data
            .audio_data_offset
            .checked_add(entry.byte_offset)
            .ok_or(CafParseError::ChunkOffsetOverflow {
                offset: self.data.audio_data_offset,
                size: entry.byte_offset,
            })?;
        Ok(CafSeekResult {
            packet_index: entry.packet_index,
            absolute_file_offset,
            relative_audio_offset: entry.byte_offset,
            packet_size_bytes: entry.byte_size,
            frame_offset_in_packet: physical_frame - entry.frame_offset,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafValidationReport {
    pub chunk_count: usize,
    pub total_bytes: u64,
    pub has_kuki: bool,
    pub has_pakt: bool,
    pub data_is_unbounded: bool,
    pub chunk_tags: BTreeSet<String>,
    pub packet_count: Option<u64>,
}

fn read_u16_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u16, CafParseError> {
    let end = offset.checked_add(2).ok_or(CafParseError::BufferTooShort {
        context,
        required: usize::MAX,
        actual: bytes.len(),
    })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(CafParseError::BufferTooShort {
            context,
            required: end,
            actual: bytes.len(),
        })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u32, CafParseError> {
    let end = offset.checked_add(4).ok_or(CafParseError::BufferTooShort {
        context,
        required: usize::MAX,
        actual: bytes.len(),
    })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(CafParseError::BufferTooShort {
            context,
            required: end,
            actual: bytes.len(),
        })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i32, CafParseError> {
    let bits = read_u32_be(bytes, offset, context)?;
    Ok(i32::from_be_bytes(bits.to_be_bytes()))
}

fn read_u64_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u64, CafParseError> {
    let end = offset.checked_add(8).ok_or(CafParseError::BufferTooShort {
        context,
        required: usize::MAX,
        actual: bytes.len(),
    })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(CafParseError::BufferTooShort {
            context,
            required: end,
            actual: bytes.len(),
        })?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i64_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i64, CafParseError> {
    let bits = read_u64_be(bytes, offset, context)?;
    Ok(i64::from_be_bytes(bits.to_be_bytes()))
}

fn read_fourcc(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<[u8; 4], CafParseError> {
    let end = offset.checked_add(4).ok_or(CafParseError::BufferTooShort {
        context,
        required: usize::MAX,
        actual: bytes.len(),
    })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(CafParseError::BufferTooShort {
            context,
            required: end,
            actual: bytes.len(),
        })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

pub fn decode_vlq_u64(bytes: &[u8], cursor: &mut usize) -> Result<u64, CafParseError> {
    let mut value = 0u64;
    let mut consumed = 0usize;
    loop {
        let Some(&byte) = bytes.get(*cursor) else {
            return Err(CafParseError::VlqTruncated);
        };
        *cursor += 1;
        consumed += 1;
        if consumed > MAX_VLQ_BYTES {
            return Err(CafParseError::VlqOverflow);
        }
        if value > (u64::MAX >> 7) {
            return Err(CafParseError::VlqOverflow);
        }
        let next = value.checked_shl(7).ok_or(CafParseError::VlqOverflow)? | u64::from(byte & 0x7F);
        value = next;
        if (byte & 0x80) == 0 {
            return Ok(value);
        }
    }
}

pub fn encode_vlq_u64(mut value: u64, out: &mut Vec<u8>) {
    let mut buf = [0u8; MAX_VLQ_BYTES];
    let mut idx = MAX_VLQ_BYTES - 1;
    buf[idx] = (value & 0x7F) as u8;
    value >>= 7;
    while value > 0 {
        idx -= 1;
        buf[idx] = ((value & 0x7F) as u8) | 0x80;
        value >>= 7;
    }
    out.extend_from_slice(&buf[idx..]);
}

pub fn build_caf_header(version: u16, flags: u16, out: &mut Vec<u8>) {
    out.extend_from_slice(&CAF_MAGIC);
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&flags.to_be_bytes());
}

pub fn build_caf_chunk(fourcc: [u8; 4], payload: &[u8], out: &mut Vec<u8>) {
    let size = match i64::try_from(payload.len()) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    };
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(payload);
}

pub fn build_caf_unbounded_data_chunk(edit_count: u32, payload: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(-1i64).to_be_bytes());
    out.extend_from_slice(&edit_count.to_be_bytes());
    out.extend_from_slice(payload);
}

pub fn encode_caf_desc(desc: &CafAudioDescription) -> Vec<u8> {
    let mut out = Vec::with_capacity(CAF_DESC_PAYLOAD_LEN);
    out.extend_from_slice(&desc.sample_rate.to_be_bytes());
    out.extend_from_slice(&desc.format_id);
    out.extend_from_slice(&desc.format_flags.to_be_bytes());
    out.extend_from_slice(&desc.bytes_per_packet.to_be_bytes());
    out.extend_from_slice(&desc.frames_per_packet.to_be_bytes());
    out.extend_from_slice(&desc.channels_per_frame.to_be_bytes());
    out.extend_from_slice(&desc.bits_per_channel.to_be_bytes());
    out
}

pub fn encode_caf_pakt(
    header: &CafPacketTableHeader,
    desc: &CafAudioDescription,
    entries: &[(u64, u64)],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(CAF_PAKT_HEADER_LEN + entries.len() * 4);
    out.extend_from_slice(&header.number_packets.to_be_bytes());
    out.extend_from_slice(&header.number_valid_frames.to_be_bytes());
    out.extend_from_slice(&header.priming_frames.to_be_bytes());
    out.extend_from_slice(&header.remainder_frames.to_be_bytes());
    for &(pkt_bytes, pkt_frames) in entries {
        if desc.is_variable_bytes_per_packet() {
            encode_vlq_u64(pkt_bytes, &mut out);
        }
        if desc.is_variable_frames_per_packet() {
            encode_vlq_u64(pkt_frames, &mut out);
        }
    }
    out
}

pub fn encode_caf_data(edit_count: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(CAF_DATA_EDIT_COUNT_LEN + payload.len());
    out.extend_from_slice(&edit_count.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn parse_file_header(bytes: &[u8]) -> Result<CafFileHeader, CafParseError> {
    if bytes.len() < CAF_FILE_HEADER_LEN {
        return Err(CafParseError::BufferTooShort {
            context: "CAF 文件头",
            required: CAF_FILE_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let file_type = read_fourcc(bytes, 0, "CAF 魔数")?;
    if file_type != CAF_MAGIC {
        return Err(CafParseError::InvalidMagic { found: file_type });
    }
    let version = read_u16_be(bytes, 4, "CAF 版本号")?;
    if version != CAF_VERSION_V1 {
        return Err(CafParseError::UnsupportedVersion { version });
    }
    let flags = read_u16_be(bytes, 6, "CAF 文件头标志位")?;
    if flags != 0 {
        return Err(CafParseError::InvalidFlags { flags });
    }
    Ok(CafFileHeader {
        file_type,
        version,
        flags,
    })
}

fn parse_desc_chunk(payload: &[u8]) -> Result<CafAudioDescription, CafParseError> {
    if payload.len() != CAF_DESC_PAYLOAD_LEN {
        return Err(CafParseError::InvalidDescSize {
            size: payload.len() as u64,
        });
    }
    let rate_bits = read_u64_be(payload, 0, "desc 采样率")?;
    let sample_rate = f64::from_bits(rate_bits);
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(CafParseError::InvalidSampleRate { rate_bits });
    }
    let format_id = read_fourcc(payload, 8, "desc 格式标识")?;
    let format_flags = read_u32_be(payload, 12, "desc 格式标志")?;
    let bytes_per_packet = read_u32_be(payload, 16, "desc 每包字节数")?;
    let frames_per_packet = read_u32_be(payload, 20, "desc 每包帧数")?;
    let channels_per_frame = read_u32_be(payload, 24, "desc 声道数")?;
    let bits_per_channel = read_u32_be(payload, 28, "desc 每声道位深")?;
    if channels_per_frame == 0 {
        return Err(CafParseError::ZeroChannels);
    }
    if CafCodecKind::from_format_id(format_id) == CafCodecKind::LinearPcm && bits_per_channel == 0 {
        return Err(CafParseError::ZeroBitsPerChannelForPcm);
    }
    Ok(CafAudioDescription {
        sample_rate,
        format_id,
        format_flags,
        bytes_per_packet,
        frames_per_packet,
        channels_per_frame,
        bits_per_channel,
    })
}

fn validate_kuki_magic(
    desc: &CafAudioDescription,
    payload: &[u8],
) -> Result<CafMagicCookie, CafParseError> {
    if payload.len() > MAX_KUKI_BYTES {
        return Err(CafParseError::InvalidKukiSize {
            size: payload.len(),
        });
    }
    let codec_kind = desc.codec_kind();
    let signature_tag = match codec_kind {
        CafCodecKind::Aac => {
            if payload.len() < 2 {
                return Err(CafParseError::InvalidKukiMagic {
                    codec: desc.format_id,
                    reason: "AAC 配置长度不足 2 字节",
                });
            }
            if payload[0] == 0x03 {
                "ESDS".to_string()
            } else {
                "ASC".to_string()
            }
        }
        CafCodecKind::Alac => {
            if payload.len() == ALAC_COOKIE_LEN_RAW {
                "ALAC_RAW24".to_string()
            } else if payload.len() == ALAC_COOKIE_LEN_ATOM && payload.get(4..8) == Some(b"frma") {
                "ALAC_FRMA36".to_string()
            } else {
                return Err(CafParseError::InvalidKukiMagic {
                    codec: desc.format_id,
                    reason: "ALAC Cookie 必须为 24 字节原始配置或 36 字节 frma 原子",
                });
            }
        }
        CafCodecKind::Flac => {
            if payload.len() < 4 || &payload[0..4] != b"fLaC" {
                return Err(CafParseError::InvalidKukiMagic {
                    codec: desc.format_id,
                    reason: "FLAC Cookie 缺少 fLaC 魔数前缀",
                });
            }
            "fLaC".to_string()
        }
        CafCodecKind::Opus => {
            if payload.len() < OPUS_HEAD_MIN_LEN || &payload[0..8] != b"OpusHead" {
                return Err(CafParseError::InvalidKukiMagic {
                    codec: desc.format_id,
                    reason: "Opus Cookie 缺少 OpusHead 8 字节魔数或长度不足 19 字节",
                });
            }
            "OpusHead".to_string()
        }
        CafCodecKind::LinearPcm => "LPCM".to_string(),
        CafCodecKind::Other(_) => {
            if payload.is_empty() {
                return Err(CafParseError::InvalidKukiMagic {
                    codec: desc.format_id,
                    reason: "未知编码 kuki 块内容为空",
                });
            }
            "OPAQUE".to_string()
        }
    };
    Ok(CafMagicCookie {
        codec_kind,
        format_id: desc.format_id,
        raw_bytes: payload.to_vec(),
        signature_tag,
    })
}

fn parse_pakt_chunk(
    desc: &CafAudioDescription,
    payload: &[u8],
) -> Result<CafPacketTable, CafParseError> {
    if payload.len() < CAF_PAKT_HEADER_LEN {
        return Err(CafParseError::InvalidPaktHeaderSize {
            size: payload.len() as u64,
        });
    }
    let number_packets = read_i64_be(payload, 0, "pakt mNumberPackets")?;
    let number_valid_frames = read_i64_be(payload, 8, "pakt mNumberValidFrames")?;
    let priming_frames = read_i32_be(payload, 16, "pakt mPrimingFrames")?;
    let remainder_frames = read_i32_be(payload, 20, "pakt mRemainderFrames")?;
    if number_packets < 0 {
        return Err(CafParseError::NegativePaktField {
            field: "mNumberPackets",
            value: number_packets,
        });
    }
    if number_valid_frames < 0 {
        return Err(CafParseError::NegativePaktField {
            field: "mNumberValidFrames",
            value: number_valid_frames,
        });
    }
    if priming_frames < 0 {
        return Err(CafParseError::NegativePaktField {
            field: "mPrimingFrames",
            value: i64::from(priming_frames),
        });
    }
    if remainder_frames < 0 {
        return Err(CafParseError::NegativePaktField {
            field: "mRemainderFrames",
            value: i64::from(remainder_frames),
        });
    }

    let packet_count_u64 = number_packets as u64;
    let var_bytes = desc.is_variable_bytes_per_packet();
    let var_frames = desc.is_variable_frames_per_packet();
    let mut cursor = CAF_PAKT_HEADER_LEN;
    let mut entries = Vec::new();
    let mut total_packet_bytes = 0u64;
    let mut total_frames = 0u64;

    for packet_index in 0..packet_count_u64 {
        let byte_size = if var_bytes {
            decode_vlq_u64(payload, &mut cursor)?
        } else {
            u64::from(desc.bytes_per_packet)
        };
        let frame_count = if var_frames {
            decode_vlq_u64(payload, &mut cursor)?
        } else {
            u64::from(desc.frames_per_packet)
        };
        entries.push(CafPacketEntry {
            packet_index,
            byte_offset: total_packet_bytes,
            byte_size,
            frame_offset: total_frames,
            frame_count,
        });
        total_packet_bytes = total_packet_bytes
            .checked_add(byte_size)
            .ok_or(CafParseError::PaktDataSizeOverflow { packet_index })?;
        total_frames = total_frames
            .checked_add(frame_count)
            .ok_or(CafParseError::PaktDataSizeOverflow { packet_index })?;
    }

    if cursor < payload.len() {
        return Err(CafParseError::PaktTrailingBytes {
            remaining: payload.len() - cursor,
        });
    }

    let required_min_frames = (number_valid_frames as u64)
        .checked_add(priming_frames as u64)
        .and_then(|v| v.checked_add(remainder_frames as u64))
        .ok_or(CafParseError::PaktDataSizeOverflow {
            packet_index: packet_count_u64,
        })?;
    if total_frames < required_min_frames {
        return Err(CafParseError::PaktFrameAccountingMismatch {
            total_frames,
            required_min_frames,
        });
    }

    Ok(CafPacketTable {
        header: CafPacketTableHeader {
            number_packets,
            number_valid_frames,
            priming_frames,
            remainder_frames,
        },
        entries,
        total_packet_bytes,
        total_frames,
    })
}

pub fn parse_caf_container(bytes: &[u8]) -> Result<CafContainerSpec, CafParseError> {
    let header = parse_file_header(bytes)?;
    let file_len = bytes.len() as u64;
    let mut offset = CAF_FILE_HEADER_LEN as u64;
    let mut chunks = Vec::new();
    let mut chunk_index: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut present_tags: BTreeSet<String> = BTreeSet::new();

    let mut desc_opt: Option<CafAudioDescription> = None;
    let mut kuki_opt: Option<CafMagicCookie> = None;
    let mut pakt_opt: Option<CafPacketTable> = None;
    let mut data_opt: Option<CafDataChunk> = None;
    let mut seen_unbounded_data = false;

    while offset < file_len {
        if seen_unbounded_data {
            return Err(CafParseError::UnboundedDataNotLast { offset });
        }
        let header_end = offset.checked_add(CAF_CHUNK_HEADER_LEN as u64).ok_or(
            CafParseError::ChunkOffsetOverflow {
                offset,
                size: CAF_CHUNK_HEADER_LEN as u64,
            },
        )?;
        if header_end > file_len {
            return Err(CafParseError::BufferTooShort {
                context: "CAF 块头",
                required: header_end as usize,
                actual: bytes.len(),
            });
        }

        let header_offset_usize = offset as usize;
        let fourcc = read_fourcc(bytes, header_offset_usize, "CAF 块类型")?;
        let chunk_type = CafChunkType::from_fourcc(fourcc);
        let declared_size = read_i64_be(bytes, header_offset_usize + 4, "CAF 块 64 位长度")?;

        if chunks.is_empty() && chunk_type != CafChunkType::Desc {
            return Err(CafParseError::FirstChunkNotDesc { found: fourcc });
        }

        let payload_offset = header_end;
        let (effective_size, is_unbounded) = if declared_size == -1 {
            if chunk_type != CafChunkType::Data {
                return Err(CafParseError::UnboundedChunkNotAllowed { chunk: fourcc });
            }
            seen_unbounded_data = true;
            (file_len - payload_offset, true)
        } else if declared_size < 0 {
            return Err(CafParseError::NegativeChunkSize {
                chunk: fourcc,
                size: declared_size,
            });
        } else {
            (declared_size as u64, false)
        };

        let chunk_end = payload_offset.checked_add(effective_size).ok_or(
            CafParseError::ChunkOffsetOverflow {
                offset: payload_offset,
                size: effective_size,
            },
        )?;
        if chunk_end > file_len {
            return Err(CafParseError::ChunkOutOfBounds {
                chunk: fourcc,
                end_offset: chunk_end,
                file_len,
            });
        }

        let payload = &bytes[payload_offset as usize..chunk_end as usize];
        match chunk_type {
            CafChunkType::Desc => {
                if desc_opt.is_some() {
                    return Err(CafParseError::DuplicateSingletonChunk { chunk: fourcc });
                }
                desc_opt = Some(parse_desc_chunk(payload)?);
            }
            CafChunkType::Kuki => {
                if kuki_opt.is_some() {
                    return Err(CafParseError::DuplicateSingletonChunk { chunk: fourcc });
                }
                let desc = desc_opt
                    .as_ref()
                    .ok_or(CafParseError::MissingRequiredChunk { chunk: *b"desc" })?;
                kuki_opt = Some(validate_kuki_magic(desc, payload)?);
            }
            CafChunkType::Pakt => {
                if pakt_opt.is_some() {
                    return Err(CafParseError::DuplicateSingletonChunk { chunk: fourcc });
                }
                let desc = desc_opt
                    .as_ref()
                    .ok_or(CafParseError::MissingRequiredChunk { chunk: *b"desc" })?;
                pakt_opt = Some(parse_pakt_chunk(desc, payload)?);
            }
            CafChunkType::Data => {
                if data_opt.is_some() {
                    return Err(CafParseError::DuplicateSingletonChunk { chunk: fourcc });
                }
                if payload.len() < CAF_DATA_EDIT_COUNT_LEN {
                    return Err(CafParseError::InvalidDataChunkSize {
                        size: payload.len() as u64,
                    });
                }
                let edit_count = read_u32_be(payload, 0, "data mEditCount")?;
                let audio_data_offset = payload_offset
                    .checked_add(CAF_DATA_EDIT_COUNT_LEN as u64)
                    .ok_or(CafParseError::ChunkOffsetOverflow {
                        offset: payload_offset,
                        size: CAF_DATA_EDIT_COUNT_LEN as u64,
                    })?;
                let audio_data_len = effective_size - CAF_DATA_EDIT_COUNT_LEN as u64;
                data_opt = Some(CafDataChunk {
                    edit_count,
                    chunk_header_offset: offset,
                    audio_data_offset,
                    audio_data_len,
                    is_unbounded,
                });
            }
            CafChunkType::Free
            | CafChunkType::Info
            | CafChunkType::Chan
            | CafChunkType::Uuid
            | CafChunkType::Unknown(_) => {}
        }

        let tag = chunk_type.label();
        let idx = chunks.len();
        chunk_index.entry(tag.clone()).or_default().push(idx);
        present_tags.insert(tag);
        chunks.push(CafChunkRecord {
            chunk_type,
            header_offset: offset,
            payload_offset,
            declared_size,
            effective_size,
            is_unbounded,
        });
        offset = chunk_end;
    }

    let desc = desc_opt.ok_or(CafParseError::MissingRequiredChunk { chunk: *b"desc" })?;
    let data = data_opt.ok_or(CafParseError::MissingRequiredChunk { chunk: *b"data" })?;

    if desc.requires_packet_table() && pakt_opt.is_none() {
        return Err(CafParseError::MissingPacketTableForVariableCodec);
    }
    if desc.codec_kind().requires_magic_cookie() && kuki_opt.is_none() {
        return Err(CafParseError::MissingMagicCookieForCodec {
            codec: desc.format_id,
        });
    }
    if let Some(ref pakt) = pakt_opt
        && pakt.total_packet_bytes > data.audio_data_len
    {
        return Err(CafParseError::PaktExceedsDataPayload {
            pakt_total_bytes: pakt.total_packet_bytes,
            data_audio_bytes: data.audio_data_len,
        });
    }

    Ok(CafContainerSpec {
        header,
        desc,
        kuki: kuki_opt,
        pakt: pakt_opt,
        data,
        chunks,
        chunk_index,
        present_tags,
    })
}

pub fn validate_caf_magic_and_chunks(bytes: &[u8]) -> Result<CafValidationReport, CafParseError> {
    let spec = parse_caf_container(bytes)?;
    let packet_count = spec.pakt.as_ref().map(|p| p.header.number_packets as u64);
    Ok(CafValidationReport {
        chunk_count: spec.chunks.len(),
        total_bytes: bytes.len() as u64,
        has_kuki: spec.kuki.is_some(),
        has_pakt: spec.pakt.is_some(),
        data_is_unbounded: spec.data.is_unbounded,
        chunk_tags: spec.present_tags,
        packet_count,
    })
}

#[cfg(test)]
mod tests;
