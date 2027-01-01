use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ID3_HEADER_MAGIC: [u8; 3] = *b"ID3";
const ID3_FOOTER_MAGIC: [u8; 3] = *b"3DI";
const HEADER_LEN: usize = 10;
const FOOTER_LEN: usize = 10;
const MAX_SYNCHSAFE_U32: u32 = 0x0FFF_FFFF;

const FLAG_UNSYNCH: u8 = 0x80;
const FLAG_EXT_HEADER: u8 = 0x40;
const FLAG_EXPERIMENTAL: u8 = 0x20;
const FLAG_FOOTER: u8 = 0x10;
const FLAG_KNOWN_MASK: u8 = FLAG_UNSYNCH | FLAG_EXT_HEADER | FLAG_EXPERIMENTAL | FLAG_FOOTER;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id3v2Version {
    V2_2,
    V2_3,
    V2_4,
}

impl Id3v2Version {
    pub fn from_major_byte(major: u8) -> Result<Self, Id3v2SpecError> {
        match major {
            2 => Ok(Self::V2_2),
            3 => Ok(Self::V2_3),
            4 => Ok(Self::V2_4),
            other => Err(Id3v2SpecError::UnsupportedVersion { major: other }),
        }
    }

    pub fn major_byte(self) -> u8 {
        match self {
            Self::V2_2 => 2,
            Self::V2_3 => 3,
            Self::V2_4 => 4,
        }
    }

    pub fn frame_id_len(self) -> usize {
        match self {
            Self::V2_2 => 3,
            Self::V2_3 | Self::V2_4 => 4,
        }
    }

    pub fn frame_header_len(self) -> usize {
        match self {
            Self::V2_2 => 6,
            Self::V2_3 | Self::V2_4 => 10,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::V2_2 => "ID3v2.2 标签",
            Self::V2_3 => "ID3v2.3 标签",
            Self::V2_4 => "ID3v2.4 标签",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id3v2TextEncoding {
    Iso8859_1,
    Utf16WithBom,
    Utf16Be,
    Utf8,
}

impl Id3v2TextEncoding {
    pub fn from_byte(value: u8) -> Result<Self, Id3v2SpecError> {
        match value {
            0 => Ok(Self::Iso8859_1),
            1 => Ok(Self::Utf16WithBom),
            2 => Ok(Self::Utf16Be),
            3 => Ok(Self::Utf8),
            other => Err(Id3v2SpecError::InvalidTextEncoding { value: other }),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Iso8859_1 => 0,
            Self::Utf16WithBom => 1,
            Self::Utf16Be => 2,
            Self::Utf8 => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Iso8859_1 => "ISO-8859-1 文本编码",
            Self::Utf16WithBom => "UTF-16（含字节序标记）",
            Self::Utf16Be => "UTF-16 大端编码",
            Self::Utf8 => "UTF-8 文本编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id3v2FrameCategory {
    TextInfo,
    UrlLink,
    UniqueFileId,
    Comment,
    UnsyncedLyrics,
    AttachedPicture,
    Chapter,
    TableOfContents,
    PrivateData,
    Unknown,
}

impl Id3v2FrameCategory {
    pub fn classify(frame_id: &str) -> Self {
        match frame_id {
            "UFID" | "UFI" => Self::UniqueFileId,
            "COMM" | "COM" => Self::Comment,
            "USLT" | "ULT" => Self::UnsyncedLyrics,
            "APIC" | "PIC" => Self::AttachedPicture,
            "CHAP" => Self::Chapter,
            "CTOC" => Self::TableOfContents,
            "PRIV" => Self::PrivateData,
            id if id.starts_with('T') => Self::TextInfo,
            id if id.starts_with('W') => Self::UrlLink,
            _ => Self::Unknown,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TextInfo => "文本信息帧",
            Self::UrlLink => "链接信息帧",
            Self::UniqueFileId => "唯一文件标识帧",
            Self::Comment => "注释帧",
            Self::UnsyncedLyrics => "非同步歌词帧",
            Self::AttachedPicture => "内嵌封面图片帧",
            Self::Chapter => "章节帧",
            Self::TableOfContents => "目录索引帧",
            Self::PrivateData => "私有数据帧",
            Self::Unknown => "未知类型帧",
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
    InvalidFooterMagic,
    UnsupportedVersion {
        major: u8,
    },
    InvalidSynchsafeByte {
        index: usize,
        byte: u8,
    },
    SynchsafeOverflow {
        value: u32,
    },
    InvalidTextEncoding {
        value: u8,
    },
    InvalidExtendedHeader {
        reason: &'static str,
    },
    InvalidFrameId {
        raw: String,
    },
    FrameOutOfBounds {
        frame_id: String,
        offset: usize,
        payload_size: usize,
        limit: usize,
    },
    InvalidUnsynchronisation {
        offset: usize,
    },
    FooterMismatch {
        reason: &'static str,
    },
    UnexpectedFlagForVersion {
        version_major: u8,
        flag_name: &'static str,
    },
}

impl Id3v2SpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InputTooShort { expected, actual } => {
                format!("输入数据长度不足：需要至少 {expected} 字节，实际仅 {actual} 字节")
            }
            Self::InvalidHeaderMagic => "ID3v2 标签头魔数无效，期望为 ID3".to_string(),
            Self::InvalidFooterMagic => "ID3v2 标签尾魔数无效，期望为 3DI".to_string(),
            Self::UnsupportedVersion { major } => {
                format!("不支持的 ID3v2 主版本号：2.{major}")
            }
            Self::InvalidSynchsafeByte { index, byte } => {
                format!(
                    "同步安全整数字节无效：位置 {index} 的字节值为 0x{byte:02X}（最高位必须为 0）"
                )
            }
            Self::SynchsafeOverflow { value } => {
                format!("同步安全整数超出 28 位上限：值为 {value}，最大允许 {MAX_SYNCHSAFE_U32}")
            }
            Self::InvalidTextEncoding { value } => {
                format!("无效的文本编码字节：0x{value:02X}")
            }
            Self::InvalidExtendedHeader { reason } => {
                format!("扩展头解析失败：{reason}")
            }
            Self::InvalidFrameId { raw } => {
                format!("帧标识无效：{raw}（仅允许大写 ASCII 字母或数字）")
            }
            Self::FrameOutOfBounds {
                frame_id,
                offset,
                payload_size,
                limit,
            } => {
                format!(
                    "帧 {frame_id} 数据越界：偏移 {offset}，载荷 {payload_size} 字节，超出边界 {limit}"
                )
            }
            Self::InvalidUnsynchronisation { offset } => {
                format!("非同步化字节流在偏移 {offset} 处存在非法序列")
            }
            Self::FooterMismatch { reason } => {
                format!("标签尾与标签头不一致：{reason}")
            }
            Self::UnexpectedFlagForVersion {
                version_major,
                flag_name,
            } => {
                format!("ID3v2.{version_major} 不支持标志位：{flag_name}")
            }
        }
    }
}

impl fmt::Display for Id3v2SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for Id3v2SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2TagFlags {
    pub unsynchronisation: bool,
    pub extended_header: bool,
    pub experimental: bool,
    pub footer_present: bool,
    pub unknown_bits: u8,
}

impl Id3v2TagFlags {
    pub fn from_byte(raw: u8) -> Self {
        Self {
            unsynchronisation: (raw & FLAG_UNSYNCH) != 0,
            extended_header: (raw & FLAG_EXT_HEADER) != 0,
            experimental: (raw & FLAG_EXPERIMENTAL) != 0,
            footer_present: (raw & FLAG_FOOTER) != 0,
            unknown_bits: raw & !FLAG_KNOWN_MASK,
        }
    }

    pub fn to_byte(self) -> u8 {
        let mut raw = self.unknown_bits & !FLAG_KNOWN_MASK;
        if self.unsynchronisation {
            raw |= FLAG_UNSYNCH;
        }
        if self.extended_header {
            raw |= FLAG_EXT_HEADER;
        }
        if self.experimental {
            raw |= FLAG_EXPERIMENTAL;
        }
        if self.footer_present {
            raw |= FLAG_FOOTER;
        }
        raw
    }

    pub fn has_unknown_bits(self) -> bool {
        self.unknown_bits != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2TagHeader {
    pub version: Id3v2Version,
    pub revision: u8,
    pub flags: Id3v2TagFlags,
    pub tag_size: u32,
}

impl Id3v2TagHeader {
    pub fn total_tag_bytes(self) -> usize {
        let footer = if self.flags.footer_present {
            FOOTER_LEN
        } else {
            0
        };
        HEADER_LEN + (self.tag_size as usize) + footer
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2ExtendedHeader {
    pub header_size: usize,
    pub is_update: bool,
    pub crc32: Option<u32>,
    pub restrictions_byte: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2Footer {
    pub version: Id3v2Version,
    pub revision: u8,
    pub flags: Id3v2TagFlags,
    pub tag_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v2FrameFlags {
    pub raw: u16,
    pub tag_alter_preservation: bool,
    pub file_alter_preservation: bool,
    pub read_only: bool,
    pub grouping_identity: bool,
    pub compression: bool,
    pub encryption: bool,
    pub unsynchronisation: bool,
    pub data_length_indicator: bool,
}

impl Id3v2FrameFlags {
    pub fn from_bytes(version: Id3v2Version, b0: u8, b1: u8) -> Self {
        let raw = u16::from_be_bytes([b0, b1]);
        match version {
            Id3v2Version::V2_2 => Self {
                raw: 0,
                tag_alter_preservation: false,
                file_alter_preservation: false,
                read_only: false,
                grouping_identity: false,
                compression: false,
                encryption: false,
                unsynchronisation: false,
                data_length_indicator: false,
            },
            Id3v2Version::V2_3 => Self {
                raw,
                tag_alter_preservation: (b0 & 0x80) != 0,
                file_alter_preservation: (b0 & 0x40) != 0,
                read_only: (b0 & 0x20) != 0,
                compression: (b1 & 0x80) != 0,
                encryption: (b1 & 0x40) != 0,
                grouping_identity: (b1 & 0x20) != 0,
                unsynchronisation: false,
                data_length_indicator: false,
            },
            Id3v2Version::V2_4 => Self {
                raw,
                tag_alter_preservation: (b0 & 0x40) != 0,
                file_alter_preservation: (b0 & 0x20) != 0,
                read_only: (b0 & 0x10) != 0,
                grouping_identity: (b1 & 0x40) != 0,
                compression: (b1 & 0x08) != 0,
                encryption: (b1 & 0x04) != 0,
                unsynchronisation: (b1 & 0x02) != 0,
                data_length_indicator: (b1 & 0x01) != 0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v2FrameHeader {
    pub frame_id: String,
    pub category: Id3v2FrameCategory,
    pub payload_size: u32,
    pub header_size: usize,
    pub flags: Id3v2FrameFlags,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v2FrameRecord {
    pub header: Id3v2FrameHeader,
    pub offset: usize,
    pub payload_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v2ParsedTag {
    pub header: Id3v2TagHeader,
    pub extended_header: Option<Id3v2ExtendedHeader>,
    pub frames: Vec<Id3v2FrameRecord>,
    pub padding_bytes: usize,
    pub footer: Option<Id3v2Footer>,
    pub category_counts: BTreeMap<String, usize>,
    pub seen_frame_ids: BTreeSet<String>,
    pub digest_fnv1a64: u64,
}

pub fn is_valid_synchsafe(bytes: [u8; 4]) -> bool {
    bytes.iter().all(|b| (b & 0x80) == 0)
}

pub fn decode_synchsafe_u32(bytes: [u8; 4]) -> Result<u32, Id3v2SpecError> {
    for (index, &byte) in bytes.iter().enumerate() {
        if (byte & 0x80) != 0 {
            return Err(Id3v2SpecError::InvalidSynchsafeByte { index, byte });
        }
    }
    Ok(((bytes[0] as u32) << 21)
        | ((bytes[1] as u32) << 14)
        | ((bytes[2] as u32) << 7)
        | (bytes[3] as u32))
}

pub fn encode_synchsafe_u32(value: u32) -> Result<[u8; 4], Id3v2SpecError> {
    if value > MAX_SYNCHSAFE_U32 {
        return Err(Id3v2SpecError::SynchsafeOverflow { value });
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn decode_u24_be(bytes: [u8; 3]) -> u32 {
    ((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | (bytes[2] as u32)
}

pub fn decode_u32_be(bytes: [u8; 4]) -> u32 {
    u32::from_be_bytes(bytes)
}

pub fn parse_tag_header(bytes: &[u8]) -> Result<Id3v2TagHeader, Id3v2SpecError> {
    if bytes.len() < HEADER_LEN {
        return Err(Id3v2SpecError::InputTooShort {
            expected: HEADER_LEN,
            actual: bytes.len(),
        });
    }
    if bytes[0..3] != ID3_HEADER_MAGIC {
        return Err(Id3v2SpecError::InvalidHeaderMagic);
    }
    let version = Id3v2Version::from_major_byte(bytes[3])?;
    let revision = bytes[4];
    let flags = Id3v2TagFlags::from_byte(bytes[5]);
    if flags.footer_present && version != Id3v2Version::V2_4 {
        return Err(Id3v2SpecError::UnexpectedFlagForVersion {
            version_major: version.major_byte(),
            flag_name: "标签尾标志",
        });
    }
    let tag_size = decode_synchsafe_u32([bytes[6], bytes[7], bytes[8], bytes[9]])?;
    Ok(Id3v2TagHeader {
        version,
        revision,
        flags,
        tag_size,
    })
}

pub fn encode_tag_header(header: &Id3v2TagHeader) -> Result<[u8; 10], Id3v2SpecError> {
    if header.flags.footer_present && header.version != Id3v2Version::V2_4 {
        return Err(Id3v2SpecError::UnexpectedFlagForVersion {
            version_major: header.version.major_byte(),
            flag_name: "标签尾标志",
        });
    }
    let size_bytes = encode_synchsafe_u32(header.tag_size)?;
    Ok([
        ID3_HEADER_MAGIC[0],
        ID3_HEADER_MAGIC[1],
        ID3_HEADER_MAGIC[2],
        header.version.major_byte(),
        header.revision,
        header.flags.to_byte(),
        size_bytes[0],
        size_bytes[1],
        size_bytes[2],
        size_bytes[3],
    ])
}

pub fn parse_footer(bytes: &[u8]) -> Result<Id3v2Footer, Id3v2SpecError> {
    if bytes.len() < FOOTER_LEN {
        return Err(Id3v2SpecError::InputTooShort {
            expected: FOOTER_LEN,
            actual: bytes.len(),
        });
    }
    if bytes[0..3] != ID3_FOOTER_MAGIC {
        return Err(Id3v2SpecError::InvalidFooterMagic);
    }
    let version = Id3v2Version::from_major_byte(bytes[3])?;
    let revision = bytes[4];
    let flags = Id3v2TagFlags::from_byte(bytes[5]);
    let tag_size = decode_synchsafe_u32([bytes[6], bytes[7], bytes[8], bytes[9]])?;
    Ok(Id3v2Footer {
        version,
        revision,
        flags,
        tag_size,
    })
}

pub fn validate_footer_matches_header(
    header: &Id3v2TagHeader,
    footer: &Id3v2Footer,
) -> Result<(), Id3v2SpecError> {
    if header.version != footer.version {
        return Err(Id3v2SpecError::FooterMismatch {
            reason: "主版本号不一致",
        });
    }
    if header.revision != footer.revision {
        return Err(Id3v2SpecError::FooterMismatch {
            reason: "修订版本号不一致",
        });
    }
    if header.flags != footer.flags {
        return Err(Id3v2SpecError::FooterMismatch {
            reason: "标志位不一致",
        });
    }
    if header.tag_size != footer.tag_size {
        return Err(Id3v2SpecError::FooterMismatch {
            reason: "标签体大小不一致",
        });
    }
    Ok(())
}

pub fn parse_extended_header(
    version: Id3v2Version,
    payload: &[u8],
) -> Result<Id3v2ExtendedHeader, Id3v2SpecError> {
    match version {
        Id3v2Version::V2_2 => Err(Id3v2SpecError::InvalidExtendedHeader {
            reason: "ID3v2.2 不支持扩展头",
        }),
        Id3v2Version::V2_3 => {
            if payload.len() < 10 {
                return Err(Id3v2SpecError::InvalidExtendedHeader {
                    reason: "ID3v2.3 扩展头长度不足 10 字节",
                });
            }
            let declared_size =
                decode_u32_be([payload[0], payload[1], payload[2], payload[3]]) as usize;
            let total_size = declared_size.saturating_add(4);
            if total_size < 10 || total_size > payload.len() {
                return Err(Id3v2SpecError::InvalidExtendedHeader {
                    reason: "ID3v2.3 扩展头声明长度超出范围",
                });
            }
            let has_crc = (payload[4] & 0x80) != 0;
            let crc32 = if has_crc {
                if total_size < 14 {
                    return Err(Id3v2SpecError::InvalidExtendedHeader {
                        reason: "ID3v2.3 扩展头 CRC 标志已置位但缺少 4 字节校验值",
                    });
                }
                Some(decode_u32_be([
                    payload[10],
                    payload[11],
                    payload[12],
                    payload[13],
                ]))
            } else {
                None
            };
            Ok(Id3v2ExtendedHeader {
                header_size: total_size,
                is_update: false,
                crc32,
                restrictions_byte: None,
            })
        }
        Id3v2Version::V2_4 => {
            if payload.len() < 6 {
                return Err(Id3v2SpecError::InvalidExtendedHeader {
                    reason: "ID3v2.4 扩展头长度不足 6 字节",
                });
            }
            let header_size =
                decode_synchsafe_u32([payload[0], payload[1], payload[2], payload[3]])? as usize;
            if header_size < 6 || header_size > payload.len() {
                return Err(Id3v2SpecError::InvalidExtendedHeader {
                    reason: "ID3v2.4 扩展头声明长度超出范围",
                });
            }
            let flag_bytes_len = payload[4] as usize;
            if flag_bytes_len != 1 {
                return Err(Id3v2SpecError::InvalidExtendedHeader {
                    reason: "ID3v2.4 扩展头标志字节长度必须为 1",
                });
            }
            let ext_flags = payload[5];
            let is_update = (ext_flags & 0x40) != 0;
            let has_crc = (ext_flags & 0x20) != 0;
            let has_restrictions = (ext_flags & 0x10) != 0;
            let mut cursor = 6;
            if is_update {
                if cursor >= header_size || payload[cursor] != 0 {
                    return Err(Id3v2SpecError::InvalidExtendedHeader {
                        reason: "更新标志附加数据长度必须为 0",
                    });
                }
                cursor += 1;
            }
            let crc32 = if has_crc {
                if cursor + 6 > header_size || payload[cursor] != 5 {
                    return Err(Id3v2SpecError::InvalidExtendedHeader {
                        reason: "CRC 标志附加数据长度必须为 5 字节同步安全整数",
                    });
                }
                let raw_crc = &payload[cursor + 1..cursor + 6];
                if raw_crc.iter().any(|b| (b & 0x80) != 0) {
                    return Err(Id3v2SpecError::InvalidExtendedHeader {
                        reason: "CRC 同步安全字节最高位必须为 0",
                    });
                }
                let value = ((raw_crc[0] as u32) << 28)
                    | ((raw_crc[1] as u32) << 21)
                    | ((raw_crc[2] as u32) << 14)
                    | ((raw_crc[3] as u32) << 7)
                    | (raw_crc[4] as u32);
                cursor += 6;
                Some(value)
            } else {
                None
            };
            let restrictions_byte = if has_restrictions {
                if cursor + 2 > header_size || payload[cursor] != 1 {
                    return Err(Id3v2SpecError::InvalidExtendedHeader {
                        reason: "限制标志附加数据长度必须为 1",
                    });
                }
                Some(payload[cursor + 1])
            } else {
                None
            };
            Ok(Id3v2ExtendedHeader {
                header_size,
                is_update,
                crc32,
                restrictions_byte,
            })
        }
    }
}

pub fn apply_unsynchronisation(input: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len());
    for i in 0..input.len() {
        let byte = input[i];
        output.push(byte);
        if byte == 0xFF
            && let Some(&next) = input.get(i + 1)
            && (next == 0x00 || next >= 0xE0)
        {
            output.push(0x00);
        }
    }
    output
}

pub fn remove_unsynchronisation(input: &[u8]) -> Result<Vec<u8>, Id3v2SpecError> {
    let mut output = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let byte = input[i];
        output.push(byte);
        if byte == 0xFF
            && let Some(&next) = input.get(i + 1)
        {
            if next == 0x00 {
                i += 2;
                continue;
            }
            if next >= 0xE0 {
                return Err(Id3v2SpecError::InvalidUnsynchronisation { offset: i });
            }
        }
        i += 1;
    }
    Ok(output)
}

pub fn validate_frame_id(version: Id3v2Version, id_bytes: &[u8]) -> Result<String, Id3v2SpecError> {
    let expected = version.frame_id_len();
    if id_bytes.len() != expected {
        return Err(Id3v2SpecError::InvalidFrameId {
            raw: format!("长度 {}", id_bytes.len()),
        });
    }
    let valid = id_bytes
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    if !valid {
        let raw = String::from_utf8_lossy(id_bytes).into_owned();
        return Err(Id3v2SpecError::InvalidFrameId { raw });
    }
    let text = std::str::from_utf8(id_bytes)
        .map_err(|_| Id3v2SpecError::InvalidFrameId {
            raw: "非 UTF-8 字节".to_string(),
        })?
        .to_string();
    Ok(text)
}

pub fn parse_frame_header(
    version: Id3v2Version,
    bytes: &[u8],
) -> Result<Id3v2FrameHeader, Id3v2SpecError> {
    let header_size = version.frame_header_len();
    if bytes.len() < header_size {
        return Err(Id3v2SpecError::InputTooShort {
            expected: header_size,
            actual: bytes.len(),
        });
    }
    match version {
        Id3v2Version::V2_2 => {
            let frame_id = validate_frame_id(version, &bytes[0..3])?;
            let payload_size = decode_u24_be([bytes[3], bytes[4], bytes[5]]);
            Ok(Id3v2FrameHeader {
                category: Id3v2FrameCategory::classify(&frame_id),
                frame_id,
                payload_size,
                header_size,
                flags: Id3v2FrameFlags::from_bytes(version, 0, 0),
            })
        }
        Id3v2Version::V2_3 => {
            let frame_id = validate_frame_id(version, &bytes[0..4])?;
            let payload_size = decode_u32_be([bytes[4], bytes[5], bytes[6], bytes[7]]);
            let flags = Id3v2FrameFlags::from_bytes(version, bytes[8], bytes[9]);
            Ok(Id3v2FrameHeader {
                category: Id3v2FrameCategory::classify(&frame_id),
                frame_id,
                payload_size,
                header_size,
                flags,
            })
        }
        Id3v2Version::V2_4 => {
            let frame_id = validate_frame_id(version, &bytes[0..4])?;
            let payload_size = decode_synchsafe_u32([bytes[4], bytes[5], bytes[6], bytes[7]])?;
            let flags = Id3v2FrameFlags::from_bytes(version, bytes[8], bytes[9]);
            Ok(Id3v2FrameHeader {
                category: Id3v2FrameCategory::classify(&frame_id),
                frame_id,
                payload_size,
                header_size,
                flags,
            })
        }
    }
}

pub fn parse_id3v2_tag(bytes: &[u8]) -> Result<Id3v2ParsedTag, Id3v2SpecError> {
    let header = parse_tag_header(bytes)?;
    let expected_total = header.total_tag_bytes();
    if bytes.len() < expected_total {
        return Err(Id3v2SpecError::InputTooShort {
            expected: expected_total,
            actual: bytes.len(),
        });
    }
    let body_start = HEADER_LEN;
    let body_end = body_start + (header.tag_size as usize);
    let body = &bytes[body_start..body_end];

    let mut cursor = 0;
    let extended_header = if header.flags.extended_header {
        let ext = parse_extended_header(header.version, &body[cursor..])?;
        cursor += ext.header_size;
        Some(ext)
    } else {
        None
    };

    let mut frames = Vec::new();
    let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen_frame_ids: BTreeSet<String> = BTreeSet::new();
    let mut padding_bytes = 0;

    let frame_hdr_len = header.version.frame_header_len();
    while cursor < body.len() {
        if body[cursor] == 0 {
            padding_bytes = body.len() - cursor;
            break;
        }
        if body.len() - cursor < frame_hdr_len {
            return Err(Id3v2SpecError::InputTooShort {
                expected: frame_hdr_len,
                actual: body.len() - cursor,
            });
        }
        let frame_header = parse_frame_header(header.version, &body[cursor..])?;
        let payload_offset = cursor + frame_header.header_size;
        let payload_len = frame_header.payload_size as usize;
        let frame_end = payload_offset.checked_add(payload_len).ok_or_else(|| {
            Id3v2SpecError::FrameOutOfBounds {
                frame_id: frame_header.frame_id.clone(),
                offset: payload_offset,
                payload_size: payload_len,
                limit: body.len(),
            }
        })?;
        if frame_end > body.len() {
            return Err(Id3v2SpecError::FrameOutOfBounds {
                frame_id: frame_header.frame_id,
                offset: payload_offset,
                payload_size: payload_len,
                limit: body.len(),
            });
        }
        let label = frame_header.category.label_zh().to_string();
        *category_counts.entry(label).or_insert(0) += 1;
        seen_frame_ids.insert(frame_header.frame_id.clone());
        frames.push(Id3v2FrameRecord {
            header: frame_header,
            offset: body_start + payload_offset,
            payload_len,
        });
        cursor = frame_end;
    }

    let footer = if header.flags.footer_present {
        let parsed = parse_footer(&bytes[body_end..body_end + FOOTER_LEN])?;
        validate_footer_matches_header(&header, &parsed)?;
        Some(parsed)
    } else {
        None
    };

    let digest_fnv1a64 = compute_tag_digest(&header, &frames, padding_bytes, footer.as_ref());

    Ok(Id3v2ParsedTag {
        header,
        extended_header,
        frames,
        padding_bytes,
        footer,
        category_counts,
        seen_frame_ids,
        digest_fnv1a64,
    })
}

fn fnv1a_update(mut hash: u64, data: &[u8]) -> u64 {
    for &byte in data {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_tag_digest(
    header: &Id3v2TagHeader,
    frames: &[Id3v2FrameRecord],
    padding_bytes: usize,
    footer: Option<&Id3v2Footer>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(
        hash,
        &[
            header.version.major_byte(),
            header.revision,
            header.flags.to_byte(),
        ],
    );
    hash = fnv1a_update(hash, &header.tag_size.to_be_bytes());
    for frame in frames {
        hash = fnv1a_update(hash, frame.header.frame_id.as_bytes());
        hash = fnv1a_update(hash, &frame.header.payload_size.to_be_bytes());
        hash = fnv1a_update(hash, &frame.header.flags.raw.to_be_bytes());
    }
    hash = fnv1a_update(hash, &(padding_bytes as u64).to_be_bytes());
    let has_footer = [u8::from(footer.is_some())];
    hash = fnv1a_update(hash, &has_footer);
    hash
}

#[cfg(test)]
mod tests;
