use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const VORBIS_SIGNATURE: [u8; 6] = *b"vorbis";
const IDENT_MIN_LEN: usize = 30;
const COMMENT_MIN_LEN: usize = 16;
const SETUP_MIN_LEN: usize = 8;
const BLOCKSIZE_EXP_MIN: u8 = 6;
const BLOCKSIZE_EXP_MAX: u8 = 13;
const DEFAULT_MAX_TAGS: usize = 256;
const DEFAULT_MAX_KEY_LEN: usize = 128;
const DEFAULT_MAX_VALUE_LEN: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VorbisHeaderKind {
    Identification,
    Comment,
    Setup,
}

impl VorbisHeaderKind {
    pub fn packet_type(self) -> u8 {
        match self {
            Self::Identification => 0x01,
            Self::Comment => 0x03,
            Self::Setup => 0x05,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Identification => "识别头",
            Self::Comment => "注释头",
            Self::Setup => "设置头",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggVorbisSpecError {
    HeaderPacketTooShort {
        packet_kind: VorbisHeaderKind,
        actual_len: usize,
        min_len: usize,
    },
    InvalidPacketType {
        expected_type: u8,
        actual_type: u8,
    },
    InvalidVorbisSignature {
        packet_kind: VorbisHeaderKind,
    },
    UnsupportedVorbisVersion {
        version: u32,
    },
    InvalidAudioChannels {
        channels: u8,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidBlocksizeCombination {
        blocksize_0_exp: u8,
        blocksize_1_exp: u8,
    },
    MissingFramingFlag {
        packet_kind: VorbisHeaderKind,
    },
    InvalidBitrateBounds {
        min_bps: i32,
        nominal_bps: i32,
        max_bps: i32,
    },
    InvalidHeaderOrder {
        expected: VorbisHeaderKind,
        actual: VorbisHeaderKind,
    },
    DuplicateHeaderPacket {
        packet_kind: VorbisHeaderKind,
    },
    IncompleteHeaderSequence {
        received_count: usize,
    },
    CommentFieldTruncated {
        field_name: &'static str,
        expected_len: usize,
        remaining_len: usize,
    },
    InvalidUtf8 {
        field_name: &'static str,
    },
    TrailingBytesInCommentHeader {
        remaining_len: usize,
    },
    MissingTagSeparator {
        index: usize,
    },
    EmptyTagKey {
        index: usize,
    },
    InvalidTagKeyChar {
        key: String,
        ch: char,
    },
    ForbiddenControlCharInValue {
        key: String,
    },
    TagCountLimitExceeded {
        actual: usize,
        limit: usize,
    },
    TagKeyTooLong {
        key: String,
        len: usize,
        limit: usize,
    },
    TagValueTooLong {
        key: String,
        len: usize,
        limit: usize,
    },
    DuplicateUniqueTag {
        key: String,
    },
    EmptyGranuleTimeline,
    GranuleStreamSerialMismatch {
        expected_serial: u32,
        actual_serial: u32,
    },
    InvalidGranulePageSequence {
        expected_seq: u32,
        actual_seq: u32,
    },
    NonZeroHeaderGranule {
        packet_kind: VorbisHeaderKind,
        granule_position: i64,
    },
    GranuleNotMonotonic {
        previous: i64,
        current: i64,
        page_sequence: u32,
    },
    UnexpectedNegativeGranule {
        granule_position: i64,
        page_sequence: u32,
    },
    InvalidBosFlag {
        expected_bos: bool,
        actual_bos: bool,
        page_sequence: u32,
    },
    PageAfterEos {
        page_sequence: u32,
    },
    MissingEosFlag,
}

impl fmt::Display for OggVorbisSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderPacketTooShort {
                packet_kind,
                actual_len,
                min_len,
            } => write!(
                f,
                "{}数据包长度不足：实际 {actual_len} 字节，至少需要 {min_len} 字节",
                packet_kind.label()
            ),
            Self::InvalidPacketType {
                expected_type,
                actual_type,
            } => write!(
                f,
                "头包类型字节无效：预期 0x{expected_type:02x}，实际 0x{actual_type:02x}"
            ),
            Self::InvalidVorbisSignature { packet_kind } => {
                write!(f, "{}缺少合法的 vorbis 签名标识", packet_kind.label())
            }
            Self::UnsupportedVorbisVersion { version } => {
                write!(f, "不支持的 Vorbis 版本号：{version}")
            }
            Self::InvalidAudioChannels { channels } => {
                write!(f, "音频声道数无效：{channels}，必须大于 0")
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "音频采样率无效：{sample_rate}，必须大于 0")
            }
            Self::InvalidBlocksizeCombination {
                blocksize_0_exp,
                blocksize_1_exp,
            } => write!(
                f,
                "块大小指数组合无效：exp0={blocksize_0_exp}，exp1={blocksize_1_exp}"
            ),
            Self::MissingFramingFlag { packet_kind } => {
                write!(f, "{}缺少帧结束标记位", packet_kind.label())
            }
            Self::InvalidBitrateBounds {
                min_bps,
                nominal_bps,
                max_bps,
            } => write!(
                f,
                "比特率范围约束无效：最小 {min_bps}，标称 {nominal_bps}，最大 {max_bps}"
            ),
            Self::InvalidHeaderOrder { expected, actual } => write!(
                f,
                "三包顺序错误：预期{}，实际{}",
                expected.label(),
                actual.label()
            ),
            Self::DuplicateHeaderPacket { packet_kind } => {
                write!(f, "检测到重复的{}数据包", packet_kind.label())
            }
            Self::IncompleteHeaderSequence { received_count } => {
                write!(
                    f,
                    "头包序列不完整：仅收到 {received_count} 个，必须包含 3 个"
                )
            }
            Self::CommentFieldTruncated {
                field_name,
                expected_len,
                remaining_len,
            } => write!(
                f,
                "注释头字段“{field_name}”被截断：需要 {expected_len} 字节，仅剩 {remaining_len} 字节"
            ),
            Self::InvalidUtf8 { field_name } => {
                write!(f, "注释头字段“{field_name}”包含非法 UTF-8 编码")
            }
            Self::TrailingBytesInCommentHeader { remaining_len } => {
                write!(f, "注释头帧结束标记后存在 {remaining_len} 字节多余数据")
            }
            Self::MissingTagSeparator { index } => {
                write!(f, "第 {index} 条标签缺少键值分隔符 '='")
            }
            Self::EmptyTagKey { index } => {
                write!(f, "第 {index} 条标签的键名为空")
            }
            Self::InvalidTagKeyChar { key, ch } => {
                write!(f, "标签键名“{key}”包含非法字符 {ch:?}")
            }
            Self::ForbiddenControlCharInValue { key } => {
                write!(f, "标签“{key}”的值包含禁止的控制字符")
            }
            Self::TagCountLimitExceeded { actual, limit } => {
                write!(f, "标签数量超出限制：实际 {actual} 条，上限 {limit} 条")
            }
            Self::TagKeyTooLong { key, len, limit } => {
                write!(f, "标签键名“{key}”长度 {len} 超出上限 {limit}")
            }
            Self::TagValueTooLong { key, len, limit } => {
                write!(f, "标签“{key}”的值长度 {len} 超出上限 {limit}")
            }
            Self::DuplicateUniqueTag { key } => {
                write!(f, "唯一标签“{key}”出现重复定义")
            }
            Self::EmptyGranuleTimeline => write!(f, "Granule 时间线页列表为空"),
            Self::GranuleStreamSerialMismatch {
                expected_serial,
                actual_serial,
            } => write!(
                f,
                "逻辑流序列号不一致：预期 {expected_serial}，实际 {actual_serial}"
            ),
            Self::InvalidGranulePageSequence {
                expected_seq,
                actual_seq,
            } => write!(f, "页序号不连续：预期 {expected_seq}，实际 {actual_seq}"),
            Self::NonZeroHeaderGranule {
                packet_kind,
                granule_position,
            } => write!(
                f,
                "{}所在页的 Granule 位置必须为 0，实际为 {granule_position}",
                packet_kind.label()
            ),
            Self::GranuleNotMonotonic {
                previous,
                current,
                page_sequence,
            } => write!(
                f,
                "页 {page_sequence} 的 Granule 位置回退：前值 {previous}，当前值 {current}"
            ),
            Self::UnexpectedNegativeGranule {
                granule_position,
                page_sequence,
            } => write!(
                f,
                "页 {page_sequence} 出现非法的负 Granule 位置：{granule_position}"
            ),
            Self::InvalidBosFlag {
                expected_bos,
                actual_bos,
                page_sequence,
            } => write!(
                f,
                "页 {page_sequence} 的 BOS 标记错误：预期 {expected_bos}，实际 {actual_bos}"
            ),
            Self::PageAfterEos { page_sequence } => {
                write!(f, "EOS 结束页之后仍出现页 {page_sequence}")
            }
            Self::MissingEosFlag => write!(f, "逻辑流时间线缺少 EOS 结束标记"),
        }
    }
}

impl std::error::Error for OggVorbisSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisIdentHeader {
    pub version: u32,
    pub audio_channels: u8,
    pub audio_sample_rate: u32,
    pub bitrate_maximum: i32,
    pub bitrate_nominal: i32,
    pub bitrate_minimum: i32,
    pub blocksize_0: u16,
    pub blocksize_1: u16,
    pub framing_flag: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisCommentEntry {
    pub raw_key: String,
    pub normalized_key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisCommentHeader {
    pub vendor: String,
    pub raw_entries: Vec<VorbisCommentEntry>,
    pub tags: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisTagPolicy {
    pub max_tags: usize,
    pub max_key_len: usize,
    pub max_value_len: usize,
    pub unique_keys: BTreeSet<String>,
    pub allow_control_chars_in_value: bool,
}

impl VorbisTagPolicy {
    pub fn default_strict() -> Self {
        let mut unique_keys = BTreeSet::new();
        unique_keys.insert("TITLE".to_string());
        unique_keys.insert("ALBUM".to_string());
        unique_keys.insert("TRACKNUMBER".to_string());
        unique_keys.insert("DISCNUMBER".to_string());
        unique_keys.insert("ISRC".to_string());
        Self {
            max_tags: DEFAULT_MAX_TAGS,
            max_key_len: DEFAULT_MAX_KEY_LEN,
            max_value_len: DEFAULT_MAX_VALUE_LEN,
            unique_keys,
            allow_control_chars_in_value: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisSetupHeader {
    pub payload_len: usize,
    pub framing_bit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisHeaderTriplet {
    pub ident: VorbisIdentHeader,
    pub comment: VorbisCommentHeader,
    pub setup: VorbisSetupHeader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggGranulePage {
    pub stream_serial: u32,
    pub page_sequence: u32,
    pub granule_position: i64,
    pub is_bos: bool,
    pub is_eos: bool,
    pub header_packet: Option<VorbisHeaderKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GranuleTimelineReport {
    pub stream_serial: u32,
    pub page_count: usize,
    pub first_audio_granule: Option<i64>,
    pub final_granule: i64,
    pub saw_eos: bool,
    pub total_duration_seconds: Option<f64>,
}

fn read_u32_le(
    bytes: &[u8],
    offset: &mut usize,
    field_name: &'static str,
) -> Result<u32, OggVorbisSpecError> {
    let remaining_len = bytes.len().saturating_sub(*offset);
    if remaining_len < 4 {
        return Err(OggVorbisSpecError::CommentFieldTruncated {
            field_name,
            expected_len: 4,
            remaining_len,
        });
    }
    let slice = [
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
    ];
    *offset += 4;
    Ok(u32::from_le_bytes(slice))
}

fn read_i32_le(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn verify_prefix(
    packet: &[u8],
    expected: VorbisHeaderKind,
    min_len: usize,
) -> Result<(), OggVorbisSpecError> {
    if packet.len() < min_len {
        return Err(OggVorbisSpecError::HeaderPacketTooShort {
            packet_kind: expected,
            actual_len: packet.len(),
            min_len,
        });
    }
    let actual_type = packet[0];
    let expected_type = expected.packet_type();
    if actual_type != expected_type {
        return Err(OggVorbisSpecError::InvalidPacketType {
            expected_type,
            actual_type,
        });
    }
    if packet[1..7] != VORBIS_SIGNATURE {
        return Err(OggVorbisSpecError::InvalidVorbisSignature {
            packet_kind: expected,
        });
    }
    Ok(())
}

pub fn parse_ident_header(packet: &[u8]) -> Result<VorbisIdentHeader, OggVorbisSpecError> {
    verify_prefix(packet, VorbisHeaderKind::Identification, IDENT_MIN_LEN)?;

    let version = u32::from_le_bytes([packet[7], packet[8], packet[9], packet[10]]);
    if version != 0 {
        return Err(OggVorbisSpecError::UnsupportedVorbisVersion { version });
    }

    let audio_channels = packet[11];
    if audio_channels == 0 {
        return Err(OggVorbisSpecError::InvalidAudioChannels {
            channels: audio_channels,
        });
    }

    let audio_sample_rate = u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]);
    if audio_sample_rate == 0 {
        return Err(OggVorbisSpecError::InvalidSampleRate {
            sample_rate: audio_sample_rate,
        });
    }

    let bitrate_maximum = read_i32_le(packet, 16);
    let bitrate_nominal = read_i32_le(packet, 20);
    let bitrate_minimum = read_i32_le(packet, 24);

    if bitrate_minimum > 0 && bitrate_maximum > 0 && bitrate_minimum > bitrate_maximum {
        return Err(OggVorbisSpecError::InvalidBitrateBounds {
            min_bps: bitrate_minimum,
            nominal_bps: bitrate_nominal,
            max_bps: bitrate_maximum,
        });
    }
    if bitrate_nominal > 0 && bitrate_minimum > 0 && bitrate_nominal < bitrate_minimum {
        return Err(OggVorbisSpecError::InvalidBitrateBounds {
            min_bps: bitrate_minimum,
            nominal_bps: bitrate_nominal,
            max_bps: bitrate_maximum,
        });
    }
    if bitrate_nominal > 0 && bitrate_maximum > 0 && bitrate_nominal > bitrate_maximum {
        return Err(OggVorbisSpecError::InvalidBitrateBounds {
            min_bps: bitrate_minimum,
            nominal_bps: bitrate_nominal,
            max_bps: bitrate_maximum,
        });
    }

    let blocksize_byte = packet[28];
    let blocksize_0_exp = blocksize_byte & 0x0F;
    let blocksize_1_exp = (blocksize_byte >> 4) & 0x0F;
    let exp_in_range = |exp: u8| (BLOCKSIZE_EXP_MIN..=BLOCKSIZE_EXP_MAX).contains(&exp);
    if !exp_in_range(blocksize_0_exp)
        || !exp_in_range(blocksize_1_exp)
        || blocksize_0_exp > blocksize_1_exp
    {
        return Err(OggVorbisSpecError::InvalidBlocksizeCombination {
            blocksize_0_exp,
            blocksize_1_exp,
        });
    }

    let framing_flag = (packet[29] & 0x01) == 0x01;
    if !framing_flag {
        return Err(OggVorbisSpecError::MissingFramingFlag {
            packet_kind: VorbisHeaderKind::Identification,
        });
    }

    Ok(VorbisIdentHeader {
        version,
        audio_channels,
        audio_sample_rate,
        bitrate_maximum,
        bitrate_nominal,
        bitrate_minimum,
        blocksize_0: 1u16 << blocksize_0_exp,
        blocksize_1: 1u16 << blocksize_1_exp,
        framing_flag,
    })
}

pub fn validate_tag_key(raw_key: &str, max_key_len: usize) -> Result<String, OggVorbisSpecError> {
    if raw_key.len() > max_key_len {
        return Err(OggVorbisSpecError::TagKeyTooLong {
            key: raw_key.to_string(),
            len: raw_key.len(),
            limit: max_key_len,
        });
    }
    for ch in raw_key.chars() {
        let code = ch as u32;
        if !(0x20..=0x7D).contains(&code) || ch == '=' {
            return Err(OggVorbisSpecError::InvalidTagKeyChar {
                key: raw_key.to_string(),
                ch,
            });
        }
    }
    Ok(raw_key.to_ascii_uppercase())
}

fn validate_tag_value(
    key: &str,
    value: &str,
    policy: &VorbisTagPolicy,
) -> Result<(), OggVorbisSpecError> {
    if value.len() > policy.max_value_len {
        return Err(OggVorbisSpecError::TagValueTooLong {
            key: key.to_string(),
            len: value.len(),
            limit: policy.max_value_len,
        });
    }
    if !policy.allow_control_chars_in_value && value.chars().any(|ch| ch.is_control()) {
        return Err(OggVorbisSpecError::ForbiddenControlCharInValue {
            key: key.to_string(),
        });
    }
    Ok(())
}

pub fn parse_comment_header(
    packet: &[u8],
    policy: &VorbisTagPolicy,
) -> Result<VorbisCommentHeader, OggVorbisSpecError> {
    verify_prefix(packet, VorbisHeaderKind::Comment, COMMENT_MIN_LEN)?;

    let mut offset = 7usize;
    let vendor_len = read_u32_le(packet, &mut offset, "vendor_length")? as usize;
    let remaining_vendor = packet.len().saturating_sub(offset);
    if remaining_vendor < vendor_len {
        return Err(OggVorbisSpecError::CommentFieldTruncated {
            field_name: "vendor_string",
            expected_len: vendor_len,
            remaining_len: remaining_vendor,
        });
    }
    let vendor_bytes = &packet[offset..offset + vendor_len];
    let vendor = core::str::from_utf8(vendor_bytes)
        .map_err(|_| OggVorbisSpecError::InvalidUtf8 {
            field_name: "vendor_string",
        })?
        .to_string();
    offset += vendor_len;

    let comment_count = read_u32_le(packet, &mut offset, "user_comment_list_length")? as usize;
    if comment_count > policy.max_tags {
        return Err(OggVorbisSpecError::TagCountLimitExceeded {
            actual: comment_count,
            limit: policy.max_tags,
        });
    }

    let mut raw_entries = Vec::with_capacity(comment_count);
    let mut tags: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for index in 0..comment_count {
        let entry_len = read_u32_le(packet, &mut offset, "user_comment_length")? as usize;
        let remaining_entry = packet.len().saturating_sub(offset);
        if remaining_entry < entry_len {
            return Err(OggVorbisSpecError::CommentFieldTruncated {
                field_name: "user_comment",
                expected_len: entry_len,
                remaining_len: remaining_entry,
            });
        }
        let entry_bytes = &packet[offset..offset + entry_len];
        let entry_str =
            core::str::from_utf8(entry_bytes).map_err(|_| OggVorbisSpecError::InvalidUtf8 {
                field_name: "user_comment",
            })?;
        offset += entry_len;

        let Some((raw_key, value)) = entry_str.split_once('=') else {
            return Err(OggVorbisSpecError::MissingTagSeparator { index });
        };
        if raw_key.is_empty() {
            return Err(OggVorbisSpecError::EmptyTagKey { index });
        }
        let normalized_key = validate_tag_key(raw_key, policy.max_key_len)?;
        validate_tag_value(&normalized_key, value, policy)?;

        let bucket = tags.entry(normalized_key.clone()).or_default();
        if policy.unique_keys.contains(&normalized_key) && !bucket.is_empty() {
            return Err(OggVorbisSpecError::DuplicateUniqueTag {
                key: normalized_key,
            });
        }
        bucket.push(value.to_string());

        raw_entries.push(VorbisCommentEntry {
            raw_key: raw_key.to_string(),
            normalized_key,
            value: value.to_string(),
        });
    }

    let remaining_after_entries = packet.len().saturating_sub(offset);
    if remaining_after_entries == 0 {
        return Err(OggVorbisSpecError::CommentFieldTruncated {
            field_name: "framing_bit",
            expected_len: 1,
            remaining_len: 0,
        });
    }
    let framing_byte = packet[offset];
    offset += 1;
    if (framing_byte & 0x01) != 0x01 {
        return Err(OggVorbisSpecError::MissingFramingFlag {
            packet_kind: VorbisHeaderKind::Comment,
        });
    }
    let trailing = packet.len().saturating_sub(offset);
    if trailing > 0 {
        return Err(OggVorbisSpecError::TrailingBytesInCommentHeader {
            remaining_len: trailing,
        });
    }

    Ok(VorbisCommentHeader {
        vendor,
        raw_entries,
        tags,
    })
}

pub fn encode_comment_header(
    vendor: &str,
    entries: &[(&str, &str)],
    policy: &VorbisTagPolicy,
) -> Result<Vec<u8>, OggVorbisSpecError> {
    if entries.len() > policy.max_tags {
        return Err(OggVorbisSpecError::TagCountLimitExceeded {
            actual: entries.len(),
            limit: policy.max_tags,
        });
    }

    let mut seen_unique = BTreeSet::new();
    let mut validated_pairs = Vec::with_capacity(entries.len());
    for (index, (raw_key, value)) in entries.iter().enumerate() {
        if raw_key.is_empty() {
            return Err(OggVorbisSpecError::EmptyTagKey { index });
        }
        let normalized_key = validate_tag_key(raw_key, policy.max_key_len)?;
        validate_tag_value(&normalized_key, value, policy)?;
        if policy.unique_keys.contains(&normalized_key) && !seen_unique.insert(normalized_key) {
            return Err(OggVorbisSpecError::DuplicateUniqueTag {
                key: raw_key.to_ascii_uppercase(),
            });
        }
        validated_pairs.push((*raw_key, *value));
    }

    let mut out = Vec::new();
    out.push(VorbisHeaderKind::Comment.packet_type());
    out.extend_from_slice(&VORBIS_SIGNATURE);
    out.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    out.extend_from_slice(vendor.as_bytes());
    out.extend_from_slice(&(validated_pairs.len() as u32).to_le_bytes());
    for (raw_key, value) in validated_pairs {
        let combined_len = raw_key.len() + 1 + value.len();
        out.extend_from_slice(&(combined_len as u32).to_le_bytes());
        out.extend_from_slice(raw_key.as_bytes());
        out.push(b'=');
        out.extend_from_slice(value.as_bytes());
    }
    out.push(0x01);
    Ok(out)
}

pub fn parse_setup_header(packet: &[u8]) -> Result<VorbisSetupHeader, OggVorbisSpecError> {
    verify_prefix(packet, VorbisHeaderKind::Setup, SETUP_MIN_LEN)?;
    let last_byte = packet[packet.len() - 1];
    let framing_bit = (last_byte & 0x01) == 0x01;
    if !framing_bit {
        return Err(OggVorbisSpecError::MissingFramingFlag {
            packet_kind: VorbisHeaderKind::Setup,
        });
    }
    Ok(VorbisSetupHeader {
        payload_len: packet.len() - 7,
        framing_bit,
    })
}

fn classify_header_packet(packet: &[u8]) -> Option<VorbisHeaderKind> {
    match packet.first().copied() {
        Some(0x01) => Some(VorbisHeaderKind::Identification),
        Some(0x03) => Some(VorbisHeaderKind::Comment),
        Some(0x05) => Some(VorbisHeaderKind::Setup),
        _ => None,
    }
}

pub fn validate_header_triplet(
    packets: &[&[u8]],
    policy: &VorbisTagPolicy,
) -> Result<VorbisHeaderTriplet, OggVorbisSpecError> {
    if packets.len() < 3 {
        return Err(OggVorbisSpecError::IncompleteHeaderSequence {
            received_count: packets.len(),
        });
    }

    let expected_order = [
        VorbisHeaderKind::Identification,
        VorbisHeaderKind::Comment,
        VorbisHeaderKind::Setup,
    ];
    let mut seen = BTreeSet::new();

    for (idx, expected) in expected_order.iter().copied().enumerate() {
        if let Some(actual) = classify_header_packet(packets[idx]) {
            if seen.contains(&actual) {
                return Err(OggVorbisSpecError::DuplicateHeaderPacket {
                    packet_kind: actual,
                });
            }
            if actual != expected {
                return Err(OggVorbisSpecError::InvalidHeaderOrder { expected, actual });
            }
            seen.insert(actual);
        } else {
            let actual_type = packets[idx].first().copied().unwrap_or(0);
            return Err(OggVorbisSpecError::InvalidPacketType {
                expected_type: expected.packet_type(),
                actual_type,
            });
        }
    }

    let ident = parse_ident_header(packets[0])?;
    let comment = parse_comment_header(packets[1], policy)?;
    let setup = parse_setup_header(packets[2])?;

    Ok(VorbisHeaderTriplet {
        ident,
        comment,
        setup,
    })
}

pub fn validate_granule_timeline(
    pages: &[OggGranulePage],
    sample_rate: Option<u32>,
) -> Result<GranuleTimelineReport, OggVorbisSpecError> {
    let Some(first) = pages.first() else {
        return Err(OggVorbisSpecError::EmptyGranuleTimeline);
    };

    let stream_serial = first.stream_serial;
    let mut expected_seq = first.page_sequence;
    let mut last_non_negative_granule: Option<i64> = None;
    let mut first_audio_granule: Option<i64> = None;
    let mut saw_eos = false;

    for (idx, page) in pages.iter().enumerate() {
        if saw_eos {
            return Err(OggVorbisSpecError::PageAfterEos {
                page_sequence: page.page_sequence,
            });
        }
        if page.stream_serial != stream_serial {
            return Err(OggVorbisSpecError::GranuleStreamSerialMismatch {
                expected_serial: stream_serial,
                actual_serial: page.stream_serial,
            });
        }
        if page.page_sequence != expected_seq {
            return Err(OggVorbisSpecError::InvalidGranulePageSequence {
                expected_seq,
                actual_seq: page.page_sequence,
            });
        }
        let expected_bos = idx == 0;
        if page.is_bos != expected_bos {
            return Err(OggVorbisSpecError::InvalidBosFlag {
                expected_bos,
                actual_bos: page.is_bos,
                page_sequence: page.page_sequence,
            });
        }

        if let Some(packet_kind) = page.header_packet {
            if page.granule_position != 0 {
                return Err(OggVorbisSpecError::NonZeroHeaderGranule {
                    packet_kind,
                    granule_position: page.granule_position,
                });
            }
        } else if page.granule_position == -1 {
        } else if page.granule_position < -1 {
            return Err(OggVorbisSpecError::UnexpectedNegativeGranule {
                granule_position: page.granule_position,
                page_sequence: page.page_sequence,
            });
        } else {
            if let Some(previous) = last_non_negative_granule
                && page.granule_position < previous
            {
                return Err(OggVorbisSpecError::GranuleNotMonotonic {
                    previous,
                    current: page.granule_position,
                    page_sequence: page.page_sequence,
                });
            }
            if first_audio_granule.is_none() {
                first_audio_granule = Some(page.granule_position);
            }
            last_non_negative_granule = Some(page.granule_position);
        }

        if page.is_eos {
            saw_eos = true;
        }
        expected_seq = expected_seq.saturating_add(1);
    }

    if !saw_eos {
        return Err(OggVorbisSpecError::MissingEosFlag);
    }

    let final_granule = last_non_negative_granule.unwrap_or(0);
    let total_duration_seconds = sample_rate
        .filter(|rate| *rate > 0)
        .map(|rate| final_granule as f64 / rate as f64);

    Ok(GranuleTimelineReport {
        stream_serial,
        page_count: pages.len(),
        first_audio_granule,
        final_granule,
        saw_eos,
        total_duration_seconds,
    })
}

pub fn missing_required_tags(
    comment: &VorbisCommentHeader,
    required_keys: &BTreeSet<String>,
) -> BTreeSet<String> {
    required_keys
        .iter()
        .map(|key| key.to_ascii_uppercase())
        .filter(|key| !comment.tags.contains_key(key))
        .collect()
}

#[cfg(test)]
mod tests;
