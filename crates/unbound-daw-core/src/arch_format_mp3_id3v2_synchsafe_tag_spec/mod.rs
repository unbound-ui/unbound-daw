use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SYNCHSAFE_VALUE: u32 = 0x0FFF_FFFF;
const HEADER_LEN: usize = 10;
const FOOTER_LEN: usize = 10;
const V24_MIN_EXT_HEADER_SIZE: u32 = 6;
const V23_EXT_HEADER_SIZE_NO_CRC: u32 = 6;
const V23_EXT_HEADER_SIZE_WITH_CRC: u32 = 10;
const HEADER_FLAG_UNSYNC: u8 = 0x80;
const HEADER_FLAG_EXT_HEADER: u8 = 0x40;
const HEADER_FLAG_EXPERIMENTAL: u8 = 0x20;
const HEADER_FLAG_FOOTER: u8 = 0x10;
const V23_EXT_FLAG_CRC: u16 = 0x8000;
const V24_EXT_FLAG_UPDATE: u8 = 0x40;
const V24_EXT_FLAG_CRC: u8 = 0x20;
const V24_EXT_FLAG_RESTRICTIONS: u8 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id3v2Version {
    V23,
    V24,
}

impl Id3v2Version {
    pub fn from_major(major: u8) -> Result<Self, Id3v2SpecError> {
        match major {
            3 => Ok(Self::V23),
            4 => Ok(Self::V24),
            other => Err(Id3v2SpecError::UnsupportedMajorVersion { major: other }),
        }
    }

    pub fn major(self) -> u8 {
        match self {
            Self::V23 => 3,
            Self::V24 => 4,
        }
    }

    pub fn uses_synchsafe_frame_size(self) -> bool {
        matches!(self, Self::V24)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::V23 => "ID3v2.3",
            Self::V24 => "ID3v2.4",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Id3v2SpecError {
    InputTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidHeaderMagic,
    UnsupportedMajorVersion {
        major: u8,
    },
    InvalidRevision {
        revision: u8,
    },
    InvalidSynchsafeByte {
        index: usize,
        value: u8,
    },
    SynchsafeOverflow {
        value: u32,
    },
    ReservedHeaderFlagBits {
        bits: u8,
    },
    FooterNotSupportedInV23,
    InvalidExtendedHeaderSize {
        version: Id3v2Version,
        size: u32,
    },
    ExtendedHeaderExceedsTag {
        ext_size: u32,
        tag_size: u32,
    },
    InvalidExtendedFlagBytesLength {
        version: Id3v2Version,
        actual: usize,
    },
    ReservedExtendedFlagBits {
        version: Id3v2Version,
        bits: u16,
    },
    InvalidFrameId {
        id: [u8; 4],
    },
    FrameExceedsRemaining {
        frame_id: [u8; 4],
        frame_size: u32,
        remaining: usize,
    },
    UnsupportedTextEncoding {
        version: Id3v2Version,
        encoding: u8,
    },
    EmptyTextFramePayload,
    MissingUtf16Bom,
    OddUtf16ByteLength {
        len: usize,
    },
    InvalidUtf8Payload,
    TooManyTextFrames {
        count: usize,
        max: usize,
    },
}

impl fmt::Display for Id3v2SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooShort { expected, actual } => {
                write!(
                    f,
                    "输入数据长度不足：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidHeaderMagic => write!(f, "标签头魔数无效，期望 ASCII 字符串 ID3"),
            Self::UnsupportedMajorVersion { major } => {
                write!(f, "不支持的 ID3v2 主版本号：{major}，仅支持 3 或 4")
            }
            Self::InvalidRevision { revision } => {
                write!(f, "标签头修订号无效：{revision}，不能为 255")
            }
            Self::InvalidSynchsafeByte { index, value } => {
                write!(
                    f,
                    "Synchsafe 整数第 {index} 字节最高位必须为 0，实际值为 0x{value:02X}"
                )
            }
            Self::SynchsafeOverflow { value } => {
                write!(
                    f,
                    "Synchsafe 28 位整数溢出：{value} 超出上限 {MAX_SYNCHSAFE_VALUE}"
                )
            }
            Self::ReservedHeaderFlagBits { bits } => {
                write!(f, "标签头存在未定义保留标志位：0x{bits:02X}")
            }
            Self::FooterNotSupportedInV23 => {
                write!(f, "ID3v2.3 不支持页脚标志位")
            }
            Self::InvalidExtendedHeaderSize { version, size } => {
                write!(f, "{} 扩展头长度非法：{size}", version.label())
            }
            Self::ExtendedHeaderExceedsTag { ext_size, tag_size } => {
                write!(f, "扩展头长度 {ext_size} 超出标签主体长度 {tag_size}")
            }
            Self::InvalidExtendedFlagBytesLength { version, actual } => {
                write!(f, "{} 扩展头标志字节长度非法：{actual}", version.label())
            }
            Self::ReservedExtendedFlagBits { version, bits } => {
                write!(f, "{} 扩展头存在保留标志位：0x{bits:04X}", version.label())
            }
            Self::InvalidFrameId { id } => {
                write!(
                    f,
                    "帧标识无效：[0x{:02X}, 0x{:02X}, 0x{:02X}, 0x{:02X}]，仅允许大写 ASCII 字母或数字",
                    id[0], id[1], id[2], id[3]
                )
            }
            Self::FrameExceedsRemaining {
                frame_id,
                frame_size,
                remaining,
            } => {
                let id_text = format_frame_id(*frame_id);
                write!(
                    f,
                    "帧 {id_text} 声明长度 {frame_size} 超出剩余字节数 {remaining}"
                )
            }
            Self::UnsupportedTextEncoding { version, encoding } => {
                write!(
                    f,
                    "{} 不支持文本帧编码字节：0x{encoding:02X}",
                    version.label()
                )
            }
            Self::EmptyTextFramePayload => write!(f, "文本帧载荷为空，缺少编码字节"),
            Self::MissingUtf16Bom => write!(f, "UTF-16 文本帧缺少合法字节序标记 BOM"),
            Self::OddUtf16ByteLength { len } => {
                write!(f, "UTF-16 文本内容字节长度为奇数：{len}")
            }
            Self::InvalidUtf8Payload => write!(f, "UTF-8 文本帧内容不是合法 UTF-8 编码"),
            Self::TooManyTextFrames { count, max } => {
                write!(f, "文本帧数量 {count} 超出允许上限 {max}")
            }
        }
    }
}

impl std::error::Error for Id3v2SpecError {}

pub fn max_synchsafe_value() -> u32 {
    MAX_SYNCHSAFE_VALUE
}

pub fn encode_synchsafe(value: u32) -> Result<[u8; 4], Id3v2SpecError> {
    if value > MAX_SYNCHSAFE_VALUE {
        return Err(Id3v2SpecError::SynchsafeOverflow { value });
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn decode_synchsafe(bytes: [u8; 4]) -> Result<u32, Id3v2SpecError> {
    let mut value = 0_u32;
    for (index, byte) in bytes.iter().copied().enumerate() {
        if (byte & 0x80) != 0 {
            return Err(Id3v2SpecError::InvalidSynchsafeByte { index, value: byte });
        }
        value = (value << 7) | u32::from(byte);
    }
    Ok(value)
}

pub fn encode_frame_size(version: Id3v2Version, size: u32) -> Result<[u8; 4], Id3v2SpecError> {
    match version {
        Id3v2Version::V23 => Ok(size.to_be_bytes()),
        Id3v2Version::V24 => encode_synchsafe(size),
    }
}

pub fn decode_frame_size(version: Id3v2Version, bytes: [u8; 4]) -> Result<u32, Id3v2SpecError> {
    match version {
        Id3v2Version::V23 => Ok(u32::from_be_bytes(bytes)),
        Id3v2Version::V24 => decode_synchsafe(bytes),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2HeaderFlags {
    pub unsynchronisation: bool,
    pub extended_header: bool,
    pub experimental: bool,
    pub footer_present: bool,
}

impl Id3v2HeaderFlags {
    pub fn parse(version: Id3v2Version, raw: u8) -> Result<Self, Id3v2SpecError> {
        let allowed_mask = match version {
            Id3v2Version::V23 => {
                HEADER_FLAG_UNSYNC | HEADER_FLAG_EXT_HEADER | HEADER_FLAG_EXPERIMENTAL
            }
            Id3v2Version::V24 => {
                HEADER_FLAG_UNSYNC
                    | HEADER_FLAG_EXT_HEADER
                    | HEADER_FLAG_EXPERIMENTAL
                    | HEADER_FLAG_FOOTER
            }
        };
        if version == Id3v2Version::V23 && (raw & HEADER_FLAG_FOOTER) != 0 {
            return Err(Id3v2SpecError::FooterNotSupportedInV23);
        }
        let reserved = raw & !allowed_mask;
        if reserved != 0 {
            return Err(Id3v2SpecError::ReservedHeaderFlagBits { bits: reserved });
        }
        Ok(Self {
            unsynchronisation: (raw & HEADER_FLAG_UNSYNC) != 0,
            extended_header: (raw & HEADER_FLAG_EXT_HEADER) != 0,
            experimental: (raw & HEADER_FLAG_EXPERIMENTAL) != 0,
            footer_present: (raw & HEADER_FLAG_FOOTER) != 0,
        })
    }

    pub fn to_raw_byte(self, version: Id3v2Version) -> Result<u8, Id3v2SpecError> {
        if version == Id3v2Version::V23 && self.footer_present {
            return Err(Id3v2SpecError::FooterNotSupportedInV23);
        }
        let mut raw = 0_u8;
        if self.unsynchronisation {
            raw |= HEADER_FLAG_UNSYNC;
        }
        if self.extended_header {
            raw |= HEADER_FLAG_EXT_HEADER;
        }
        if self.experimental {
            raw |= HEADER_FLAG_EXPERIMENTAL;
        }
        if self.footer_present {
            raw |= HEADER_FLAG_FOOTER;
        }
        Ok(raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2Header {
    pub version: Id3v2Version,
    pub revision: u8,
    pub flags: Id3v2HeaderFlags,
    pub tag_size: u32,
}

impl Id3v2Header {
    pub fn parse(bytes: &[u8]) -> Result<Self, Id3v2SpecError> {
        if bytes.len() < HEADER_LEN {
            return Err(Id3v2SpecError::InputTooShort {
                expected: HEADER_LEN,
                actual: bytes.len(),
            });
        }
        if bytes[0] != b'I' || bytes[1] != b'D' || bytes[2] != b'3' {
            return Err(Id3v2SpecError::InvalidHeaderMagic);
        }
        let version = Id3v2Version::from_major(bytes[3])?;
        let revision = bytes[4];
        if revision == u8::MAX {
            return Err(Id3v2SpecError::InvalidRevision { revision });
        }
        let flags = Id3v2HeaderFlags::parse(version, bytes[5])?;
        let size_bytes = [bytes[6], bytes[7], bytes[8], bytes[9]];
        let tag_size = decode_synchsafe(size_bytes)?;
        Ok(Self {
            version,
            revision,
            flags,
            tag_size,
        })
    }

    pub fn encode(self) -> Result<[u8; 10], Id3v2SpecError> {
        if self.revision == u8::MAX {
            return Err(Id3v2SpecError::InvalidRevision {
                revision: self.revision,
            });
        }
        let flag_byte = self.flags.to_raw_byte(self.version)?;
        let size_bytes = encode_synchsafe(self.tag_size)?;
        Ok([
            b'I',
            b'D',
            b'3',
            self.version.major(),
            self.revision,
            flag_byte,
            size_bytes[0],
            size_bytes[1],
            size_bytes[2],
            size_bytes[3],
        ])
    }

    pub fn total_bytes_with_affixes(self) -> u64 {
        let footer = if self.flags.footer_present {
            FOOTER_LEN as u64
        } else {
            0
        };
        HEADER_LEN as u64 + u64::from(self.tag_size) + footer
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2ExtendedHeader {
    pub total_size: u32,
    pub is_update: bool,
    pub has_crc: bool,
    pub has_restrictions: bool,
    pub padding_size: Option<u32>,
}

pub fn parse_extended_header(
    version: Id3v2Version,
    tag_size: u32,
    payload: &[u8],
) -> Result<Id3v2ExtendedHeader, Id3v2SpecError> {
    match version {
        Id3v2Version::V23 => parse_v23_extended_header(tag_size, payload),
        Id3v2Version::V24 => parse_v24_extended_header(tag_size, payload),
    }
}

fn parse_v23_extended_header(
    tag_size: u32,
    payload: &[u8],
) -> Result<Id3v2ExtendedHeader, Id3v2SpecError> {
    if payload.len() < 10 {
        return Err(Id3v2SpecError::InputTooShort {
            expected: 10,
            actual: payload.len(),
        });
    }
    let ext_size = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
    if ext_size != V23_EXT_HEADER_SIZE_NO_CRC && ext_size != V23_EXT_HEADER_SIZE_WITH_CRC {
        return Err(Id3v2SpecError::InvalidExtendedHeaderSize {
            version: Id3v2Version::V23,
            size: ext_size,
        });
    }
    let total_size = ext_size
        .checked_add(4)
        .ok_or(Id3v2SpecError::InvalidExtendedHeaderSize {
            version: Id3v2Version::V23,
            size: ext_size,
        })?;
    if total_size > tag_size {
        return Err(Id3v2SpecError::ExtendedHeaderExceedsTag {
            ext_size: total_size,
            tag_size,
        });
    }
    let raw_flags = u16::from_be_bytes([payload[4], payload[5]]);
    let reserved = raw_flags & !V23_EXT_FLAG_CRC;
    if reserved != 0 {
        return Err(Id3v2SpecError::ReservedExtendedFlagBits {
            version: Id3v2Version::V23,
            bits: reserved,
        });
    }
    let has_crc = (raw_flags & V23_EXT_FLAG_CRC) != 0;
    let expected_ext_size = if has_crc {
        V23_EXT_HEADER_SIZE_WITH_CRC
    } else {
        V23_EXT_HEADER_SIZE_NO_CRC
    };
    if ext_size != expected_ext_size {
        return Err(Id3v2SpecError::InvalidExtendedHeaderSize {
            version: Id3v2Version::V23,
            size: ext_size,
        });
    }
    let padding_size = u32::from_be_bytes([payload[6], payload[7], payload[8], payload[9]]);
    Ok(Id3v2ExtendedHeader {
        total_size,
        is_update: false,
        has_crc,
        has_restrictions: false,
        padding_size: Some(padding_size),
    })
}

fn parse_v24_extended_header(
    tag_size: u32,
    payload: &[u8],
) -> Result<Id3v2ExtendedHeader, Id3v2SpecError> {
    if payload.len() < V24_MIN_EXT_HEADER_SIZE as usize {
        return Err(Id3v2SpecError::InputTooShort {
            expected: V24_MIN_EXT_HEADER_SIZE as usize,
            actual: payload.len(),
        });
    }
    let total_size = decode_synchsafe([payload[0], payload[1], payload[2], payload[3]])?;
    if total_size < V24_MIN_EXT_HEADER_SIZE {
        return Err(Id3v2SpecError::InvalidExtendedHeaderSize {
            version: Id3v2Version::V24,
            size: total_size,
        });
    }
    if total_size > tag_size {
        return Err(Id3v2SpecError::ExtendedHeaderExceedsTag {
            ext_size: total_size,
            tag_size,
        });
    }
    let flag_bytes_len = usize::from(payload[4]);
    if flag_bytes_len != 1 {
        return Err(Id3v2SpecError::InvalidExtendedFlagBytesLength {
            version: Id3v2Version::V24,
            actual: flag_bytes_len,
        });
    }
    let raw_flags = payload[5];
    let allowed = V24_EXT_FLAG_UPDATE | V24_EXT_FLAG_CRC | V24_EXT_FLAG_RESTRICTIONS;
    let reserved = raw_flags & !allowed;
    if reserved != 0 {
        return Err(Id3v2SpecError::ReservedExtendedFlagBits {
            version: Id3v2Version::V24,
            bits: u16::from(reserved),
        });
    }
    Ok(Id3v2ExtendedHeader {
        total_size,
        is_update: (raw_flags & V24_EXT_FLAG_UPDATE) != 0,
        has_crc: (raw_flags & V24_EXT_FLAG_CRC) != 0,
        has_restrictions: (raw_flags & V24_EXT_FLAG_RESTRICTIONS) != 0,
        padding_size: None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextEncoding {
    Iso88591,
    Utf16WithBom,
    Utf16Be,
    Utf8,
}

impl TextEncoding {
    pub fn from_byte(version: Id3v2Version, raw: u8) -> Result<Self, Id3v2SpecError> {
        match (version, raw) {
            (_, 0x00) => Ok(Self::Iso88591),
            (_, 0x01) => Ok(Self::Utf16WithBom),
            (Id3v2Version::V24, 0x02) => Ok(Self::Utf16Be),
            (Id3v2Version::V24, 0x03) => Ok(Self::Utf8),
            _ => Err(Id3v2SpecError::UnsupportedTextEncoding {
                version,
                encoding: raw,
            }),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Iso88591 => 0x00,
            Self::Utf16WithBom => 0x01,
            Self::Utf16Be => 0x02,
            Self::Utf8 => 0x03,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Iso88591 => "ISO-8859-1",
            Self::Utf16WithBom => "UTF-16-BOM",
            Self::Utf16Be => "UTF-16BE",
            Self::Utf8 => "UTF-8",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedTextFrame {
    pub encoding: TextEncoding,
    pub text_byte_len: usize,
    pub segment_count: usize,
}

pub fn validate_text_frame_payload(
    version: Id3v2Version,
    payload: &[u8],
) -> Result<ValidatedTextFrame, Id3v2SpecError> {
    let Some((&enc_byte, body)) = payload.split_first() else {
        return Err(Id3v2SpecError::EmptyTextFramePayload);
    };
    let encoding = TextEncoding::from_byte(version, enc_byte)?;
    let segment_count = match encoding {
        TextEncoding::Iso88591 => count_single_byte_segments(body),
        TextEncoding::Utf8 => {
            if core::str::from_utf8(body).is_err() {
                return Err(Id3v2SpecError::InvalidUtf8Payload);
            }
            count_single_byte_segments(body)
        }
        TextEncoding::Utf16WithBom => {
            if body.len() < 2 {
                return Err(Id3v2SpecError::MissingUtf16Bom);
            }
            let has_le_bom = body[0] == 0xFF && body[1] == 0xFE;
            let has_be_bom = body[0] == 0xFE && body[1] == 0xFF;
            if !has_le_bom && !has_be_bom {
                return Err(Id3v2SpecError::MissingUtf16Bom);
            }
            let content = &body[2..];
            if content.len() % 2 != 0 {
                return Err(Id3v2SpecError::OddUtf16ByteLength { len: content.len() });
            }
            count_double_byte_segments(content)
        }
        TextEncoding::Utf16Be => {
            if body.len() % 2 != 0 {
                return Err(Id3v2SpecError::OddUtf16ByteLength { len: body.len() });
            }
            count_double_byte_segments(body)
        }
    };
    Ok(ValidatedTextFrame {
        encoding,
        text_byte_len: body.len(),
        segment_count,
    })
}

fn count_single_byte_segments(body: &[u8]) -> usize {
    if body.is_empty() {
        return 0;
    }
    let trimmed = if body.last() == Some(&0) {
        &body[..body.len() - 1]
    } else {
        body
    };
    if trimmed.is_empty() {
        return 0;
    }
    trimmed.split(|&b| b == 0).count()
}

fn count_double_byte_segments(body: &[u8]) -> usize {
    if body.is_empty() {
        return 0;
    }
    let trimmed = if body.len() >= 2 && body[body.len() - 2] == 0 && body[body.len() - 1] == 0 {
        &body[..body.len() - 2]
    } else {
        body
    };
    if trimmed.is_empty() {
        return 0;
    }
    let mut segments = 1_usize;
    let mut index = 0_usize;
    while index + 1 < trimmed.len() {
        if trimmed[index] == 0 && trimmed[index + 1] == 0 {
            segments += 1;
        }
        index += 2;
    }
    segments
}

pub fn validate_frame_id(id: [u8; 4]) -> Result<(), Id3v2SpecError> {
    let valid = id
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    if !valid {
        return Err(Id3v2SpecError::InvalidFrameId { id });
    }
    Ok(())
}

pub fn format_frame_id(id: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in id {
        out.push(char::from(byte));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2FrameHeader {
    pub id: [u8; 4],
    pub size: u32,
    pub flags: u16,
}

impl Id3v2FrameHeader {
    pub fn parse(version: Id3v2Version, bytes: &[u8]) -> Result<Self, Id3v2SpecError> {
        if bytes.len() < HEADER_LEN {
            return Err(Id3v2SpecError::InputTooShort {
                expected: HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        validate_frame_id(id)?;
        let size = decode_frame_size(version, [bytes[4], bytes[5], bytes[6], bytes[7]])?;
        let flags = u16::from_be_bytes([bytes[8], bytes[9]]);
        Ok(Self { id, size, flags })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFrameSummary {
    pub frame_count: usize,
    pub unique_ids: BTreeSet<String>,
    pub encoding_counts: BTreeMap<TextEncoding, usize>,
    pub padding_bytes: usize,
}

pub fn collect_text_frame_summary(
    version: Id3v2Version,
    body: &[u8],
    max_frames: usize,
) -> Result<TextFrameSummary, Id3v2SpecError> {
    let mut offset = 0_usize;
    let mut frame_count = 0_usize;
    let mut unique_ids = BTreeSet::new();
    let mut encoding_counts = BTreeMap::new();
    while offset < body.len() {
        if body[offset] == 0 {
            let padding_bytes = body.len() - offset;
            return Ok(TextFrameSummary {
                frame_count,
                unique_ids,
                encoding_counts,
                padding_bytes,
            });
        }
        if body.len() - offset < HEADER_LEN {
            return Err(Id3v2SpecError::InputTooShort {
                expected: HEADER_LEN,
                actual: body.len() - offset,
            });
        }
        let frame_header = Id3v2FrameHeader::parse(version, &body[offset..offset + HEADER_LEN])?;
        offset += HEADER_LEN;
        let remaining = body.len() - offset;
        let frame_len = frame_header.size as usize;
        if frame_len > remaining {
            return Err(Id3v2SpecError::FrameExceedsRemaining {
                frame_id: frame_header.id,
                frame_size: frame_header.size,
                remaining,
            });
        }
        let payload = &body[offset..offset + frame_len];
        offset += frame_len;
        if frame_header.id[0] == b'T' {
            frame_count += 1;
            if frame_count > max_frames {
                return Err(Id3v2SpecError::TooManyTextFrames {
                    count: frame_count,
                    max: max_frames,
                });
            }
            let validated = validate_text_frame_payload(version, payload)?;
            unique_ids.insert(format_frame_id(frame_header.id));
            let entry = encoding_counts.entry(validated.encoding).or_insert(0);
            *entry += 1;
        }
    }
    Ok(TextFrameSummary {
        frame_count,
        unique_ids,
        encoding_counts,
        padding_bytes: 0,
    })
}

#[cfg(test)]
mod tests;
