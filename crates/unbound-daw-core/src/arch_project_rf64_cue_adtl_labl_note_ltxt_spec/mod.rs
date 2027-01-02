use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FOURCC_LIST: [u8; 4] = *b"LIST";
const FOURCC_ADTL: [u8; 4] = *b"adtl";
const FOURCC_LABL: [u8; 4] = *b"labl";
const FOURCC_NOTE: [u8; 4] = *b"note";
const FOURCC_LTXT: [u8; 4] = *b"ltxt";
const RF64_U32_MAX: u64 = u32::MAX as u64;
const LTXT_FIXED_LEN: usize = 20;
const FNV1A_OFFSET: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextEncoding {
    Utf8,
    Ascii,
    Windows1252,
    Iso8859_1,
}

impl TextEncoding {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Ascii => "ASCII",
            Self::Windows1252 => "Windows-1252",
            Self::Iso8859_1 => "ISO-8859-1",
        }
    }

    pub fn from_code_page(code_page: u16) -> Option<Self> {
        match code_page {
            0 | 65001 => Some(Self::Utf8),
            20127 => Some(Self::Ascii),
            1252 => Some(Self::Windows1252),
            28591 => Some(Self::Iso8859_1),
            _ => None,
        }
    }

    pub fn to_code_page(self) -> u16 {
        match self {
            Self::Utf8 => 65001,
            Self::Ascii => 20127,
            Self::Windows1252 => 1252,
            Self::Iso8859_1 => 28591,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineEndingPolicy {
    Preserve,
    Lf,
    CrLf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizationPolicy {
    pub source_encoding: TextEncoding,
    pub line_ending: LineEndingPolicy,
    pub strip_utf8_bom: bool,
    pub strip_control_chars: bool,
    pub trim_trailing_nul: bool,
    pub trim_outer_whitespace: bool,
    pub max_text_bytes: usize,
    pub reject_unknown_subchunks: bool,
    pub require_zero_pad_byte: bool,
    pub allow_duplicate_labels: bool,
    pub allow_duplicate_notes: bool,
}

impl Default for NormalizationPolicy {
    fn default() -> Self {
        Self {
            source_encoding: TextEncoding::Utf8,
            line_ending: LineEndingPolicy::Lf,
            strip_utf8_bom: true,
            strip_control_chars: true,
            trim_trailing_nul: true,
            trim_outer_whitespace: false,
            max_text_bytes: 65536,
            reject_unknown_subchunks: false,
            require_zero_pad_byte: true,
            allow_duplicate_labels: false,
            allow_duplicate_notes: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedText {
    pub value: String,
    pub stripped_bom: bool,
    pub removed_control_chars: usize,
    pub line_endings_normalized: usize,
    pub replacement_chars: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LablEntry {
    pub cue_point_id: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteEntry {
    pub cue_point_id: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LtxtEntry {
    pub cue_point_id: u32,
    pub sample_length: u32,
    pub purpose_id: [u8; 4],
    pub country: u16,
    pub language: u16,
    pub dialect: u16,
    pub code_page: u16,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownSubchunk {
    pub chunk_id: [u8; 4],
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AdtlList {
    pub labels: Vec<LablEntry>,
    pub notes: Vec<NoteEntry>,
    pub labeled_texts: Vec<LtxtEntry>,
    pub unknown_subchunks: Vec<UnknownSubchunk>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CuePointRef {
    pub id: u32,
    pub sample_offset: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdtlRegionAnnotation {
    pub cue_point_id: u32,
    pub sample_offset: u64,
    pub sample_length: Option<u32>,
    pub purpose_id: Option<[u8; 4]>,
    pub labels: Vec<String>,
    pub notes: Vec<String>,
    pub labeled_texts: Vec<LtxtEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdtlAuditReport {
    pub label_count: usize,
    pub note_count: usize,
    pub ltxt_count: usize,
    pub unknown_count: usize,
    pub referenced_cue_ids: BTreeSet<u32>,
    pub orphan_cue_ids: BTreeSet<u32>,
    pub duplicate_label_cue_ids: BTreeSet<u32>,
    pub total_payload_bytes: u64,
    pub padding_bytes: usize,
    pub requires_rf64_ds64: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdtlSpecError {
    ChunkTooShort {
        actual: usize,
        expected_min: usize,
    },
    InvalidListFourCc {
        found: [u8; 4],
    },
    InvalidListType {
        found: [u8; 4],
    },
    DeclaredSizeMismatch {
        declared: usize,
        available: usize,
    },
    SubchunkTruncated {
        chunk_id: [u8; 4],
        declared: usize,
        available: usize,
    },
    SubchunkTooShort {
        chunk_id: [u8; 4],
        actual: usize,
        expected_min: usize,
    },
    MissingPaddingByte {
        chunk_id: [u8; 4],
    },
    NonZeroPaddingByte {
        chunk_id: [u8; 4],
        byte: u8,
    },
    UnknownSubchunkRejected {
        chunk_id: [u8; 4],
    },
    InvalidAsciiByte {
        byte: u8,
        offset: usize,
    },
    InvalidUtf8 {
        detail: String,
    },
    TextTooLong {
        actual: usize,
        max: usize,
    },
    SizeOverflow {
        context: &'static str,
    },
    InvalidPurposeId {
        found: [u8; 4],
    },
    OrphanCueReference {
        cue_point_id: u32,
    },
    DuplicateLabelCue {
        cue_point_id: u32,
    },
    DuplicateNoteCue {
        cue_point_id: u32,
    },
    DuplicateCuePointId {
        cue_point_id: u32,
    },
    RegionOutOfBounds {
        cue_point_id: u32,
        start: u64,
        length: u64,
        total_frames: u64,
    },
    InvalidMaxTextBytes {
        value: usize,
    },
}

impl fmt::Display for AdtlSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooShort {
                actual,
                expected_min,
            } => {
                write!(
                    f,
                    "关联数据列表块长度不足：实际 {actual} 字节，至少需要 {expected_min} 字节"
                )
            }
            Self::InvalidListFourCc { found } => {
                write!(f, "容器块标识非法：期望 LIST，实际为 {:?}", found)
            }
            Self::InvalidListType { found } => {
                write!(f, "列表类型标识非法：期望 adtl，实际为 {:?}", found)
            }
            Self::DeclaredSizeMismatch {
                declared,
                available,
            } => {
                write!(
                    f,
                    "列表声明长度与可用数据不匹配：声明 {declared} 字节，实际可用 {available} 字节"
                )
            }
            Self::SubchunkTruncated {
                chunk_id,
                declared,
                available,
            } => {
                write!(
                    f,
                    "子块 {:?} 数据截断：声明 {declared} 字节，实际可用 {available} 字节",
                    chunk_id
                )
            }
            Self::SubchunkTooShort {
                chunk_id,
                actual,
                expected_min,
            } => {
                write!(
                    f,
                    "子块 {:?} 长度不足：实际 {actual} 字节，至少需要 {expected_min} 字节",
                    chunk_id
                )
            }
            Self::MissingPaddingByte { chunk_id } => {
                write!(f, "奇数长度子块 {:?} 缺少偶数对齐填充字节", chunk_id)
            }
            Self::NonZeroPaddingByte { chunk_id, byte } => {
                write!(
                    f,
                    "子块 {:?} 的对齐填充字节必须为 0x00，实际为 0x{byte:02X}",
                    chunk_id
                )
            }
            Self::UnknownSubchunkRejected { chunk_id } => {
                write!(f, "当前策略拒绝未知关联数据子块：{:?}", chunk_id)
            }
            Self::InvalidAsciiByte { byte, offset } => {
                write!(
                    f,
                    "ASCII 文本在偏移 {offset} 处包含非 7 位字节 0x{byte:02X}"
                )
            }
            Self::InvalidUtf8 { detail } => {
                write!(f, "UTF-8 文本解码失败：{detail}")
            }
            Self::TextTooLong { actual, max } => {
                write!(
                    f,
                    "注释文本长度超出上限：实际 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::SizeOverflow { context } => {
                write!(f, "计算 {context} 时发生长度溢出")
            }
            Self::InvalidPurposeId { found } => {
                write!(f, "ltxt 用途标识包含非法控制字符：{:?}", found)
            }
            Self::OrphanCueReference { cue_point_id } => {
                write!(f, "引用了不存在的 Cue 标记编号：{cue_point_id}")
            }
            Self::DuplicateLabelCue { cue_point_id } => {
                write!(f, "Cue 标记编号 {cue_point_id} 存在重复的 labl 标签")
            }
            Self::DuplicateNoteCue { cue_point_id } => {
                write!(f, "Cue 标记编号 {cue_point_id} 存在重复的 note 注释")
            }
            Self::DuplicateCuePointId { cue_point_id } => {
                write!(f, "Cue 标记列表存在重复编号：{cue_point_id}")
            }
            Self::RegionOutOfBounds {
                cue_point_id,
                start,
                length,
                total_frames,
            } => {
                write!(
                    f,
                    "区间注释 {cue_point_id} 越界：起点 {start} 帧 + 长度 {length} 帧超出总帧数 {total_frames}"
                )
            }
            Self::InvalidMaxTextBytes { value } => {
                write!(f, "最大文本字节上限配置非法：{value}，必须大于 0")
            }
        }
    }
}

impl std::error::Error for AdtlSpecError {}

pub fn needs_rf64_ds64(payload_len: u64) -> bool {
    payload_len > RF64_U32_MAX
}

pub fn validate_policy(policy: &NormalizationPolicy) -> Result<(), AdtlSpecError> {
    if policy.max_text_bytes == 0 {
        return Err(AdtlSpecError::InvalidMaxTextBytes { value: 0 });
    }
    Ok(())
}

pub fn validate_purpose_id(purpose_id: [u8; 4]) -> Result<(), AdtlSpecError> {
    for byte in purpose_id {
        if !(0x20..=0x7E).contains(&byte) {
            return Err(AdtlSpecError::InvalidPurposeId { found: purpose_id });
        }
    }
    Ok(())
}

fn decode_windows_1252_byte(byte: u8) -> char {
    match byte {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        other => other as char,
    }
}

pub fn normalize_text_bytes(
    raw: &[u8],
    encoding: TextEncoding,
    policy: &NormalizationPolicy,
) -> Result<NormalizedText, AdtlSpecError> {
    validate_policy(policy)?;
    let mut slice = raw;
    if policy.trim_trailing_nul {
        while let Some(&0) = slice.last() {
            slice = &slice[..slice.len() - 1];
        }
    }

    let mut stripped_bom = false;
    if policy.strip_utf8_bom
        && encoding == TextEncoding::Utf8
        && slice.starts_with(&[0xEF, 0xBB, 0xBF])
    {
        slice = &slice[3..];
        stripped_bom = true;
    }

    let decoded = match encoding {
        TextEncoding::Utf8 => std::str::from_utf8(slice)
            .map(|s| s.to_owned())
            .map_err(|err| AdtlSpecError::InvalidUtf8 {
                detail: err.to_string(),
            })?,
        TextEncoding::Ascii => {
            let mut out = String::with_capacity(slice.len());
            for (idx, &byte) in slice.iter().enumerate() {
                if byte > 0x7F {
                    return Err(AdtlSpecError::InvalidAsciiByte { byte, offset: idx });
                }
                out.push(byte as char);
            }
            out
        }
        TextEncoding::Windows1252 => slice.iter().map(|&b| decode_windows_1252_byte(b)).collect(),
        TextEncoding::Iso8859_1 => slice.iter().map(|&b| b as char).collect(),
    };

    normalize_text_str(&decoded, policy, stripped_bom)
}

fn normalize_text_str(
    input: &str,
    policy: &NormalizationPolicy,
    stripped_bom: bool,
) -> Result<NormalizedText, AdtlSpecError> {
    let mut removed_control_chars = 0usize;
    let mut line_endings_normalized = 0usize;
    let mut replacement_chars = 0usize;

    let mut filtered = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{FFFD}' {
            replacement_chars += 1;
        }
        if ch == '\r' {
            let had_lf = matches!(chars.peek(), Some('\n'));
            if had_lf {
                let _ = chars.next();
            }
            match policy.line_ending {
                LineEndingPolicy::Preserve => {
                    filtered.push('\r');
                    if had_lf {
                        filtered.push('\n');
                    }
                }
                LineEndingPolicy::Lf => {
                    filtered.push('\n');
                    line_endings_normalized += 1;
                }
                LineEndingPolicy::CrLf => {
                    filtered.push('\r');
                    filtered.push('\n');
                    if !had_lf {
                        line_endings_normalized += 1;
                    }
                }
            }
            continue;
        }
        if ch == '\n' {
            match policy.line_ending {
                LineEndingPolicy::CrLf => {
                    filtered.push('\r');
                    filtered.push('\n');
                    line_endings_normalized += 1;
                }
                LineEndingPolicy::Preserve | LineEndingPolicy::Lf => {
                    filtered.push('\n');
                }
            }
            continue;
        }
        if policy.strip_control_chars && ch.is_control() && ch != '\t' {
            removed_control_chars += 1;
            continue;
        }
        filtered.push(ch);
    }

    let final_value = if policy.trim_outer_whitespace {
        filtered.trim().to_owned()
    } else {
        filtered
    };

    if final_value.len() > policy.max_text_bytes {
        return Err(AdtlSpecError::TextTooLong {
            actual: final_value.len(),
            max: policy.max_text_bytes,
        });
    }

    Ok(NormalizedText {
        value: final_value,
        stripped_bom,
        removed_control_chars,
        line_endings_normalized,
        replacement_chars,
    })
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    let arr: [u8; 4] = slice.try_into().ok()?;
    Some(u32::from_le_bytes(arr))
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    let arr: [u8; 2] = slice.try_into().ok()?;
    Some(u16::from_le_bytes(arr))
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Option<[u8; 4]> {
    let slice = bytes.get(offset..offset + 4)?;
    slice.try_into().ok()
}

fn push_subchunk(
    out: &mut Vec<u8>,
    chunk_id: [u8; 4],
    payload: &[u8],
) -> Result<usize, AdtlSpecError> {
    let len_u32 = u32::try_from(payload.len()).map_err(|_| AdtlSpecError::SizeOverflow {
        context: "关联数据子块长度",
    })?;
    out.extend_from_slice(&chunk_id);
    out.extend_from_slice(&len_u32.to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
        Ok(1)
    } else {
        Ok(0)
    }
}

pub fn encode_adtl_payload(
    list: &AdtlList,
    policy: &NormalizationPolicy,
) -> Result<Vec<u8>, AdtlSpecError> {
    validate_policy(policy)?;
    let mut seen_labels = BTreeSet::new();
    let mut seen_notes = BTreeSet::new();

    let mut out = Vec::with_capacity(64);
    out.extend_from_slice(&FOURCC_ADTL);

    for entry in &list.labels {
        if !policy.allow_duplicate_labels && !seen_labels.insert(entry.cue_point_id) {
            return Err(AdtlSpecError::DuplicateLabelCue {
                cue_point_id: entry.cue_point_id,
            });
        }
        let norm = normalize_text_str(&entry.text, policy, false)?;
        let mut payload = Vec::with_capacity(4 + norm.value.len() + 1);
        payload.extend_from_slice(&entry.cue_point_id.to_le_bytes());
        payload.extend_from_slice(norm.value.as_bytes());
        payload.push(0);
        let _ = push_subchunk(&mut out, FOURCC_LABL, &payload)?;
    }

    for entry in &list.notes {
        if !policy.allow_duplicate_notes && !seen_notes.insert(entry.cue_point_id) {
            return Err(AdtlSpecError::DuplicateNoteCue {
                cue_point_id: entry.cue_point_id,
            });
        }
        let norm = normalize_text_str(&entry.text, policy, false)?;
        let mut payload = Vec::with_capacity(4 + norm.value.len() + 1);
        payload.extend_from_slice(&entry.cue_point_id.to_le_bytes());
        payload.extend_from_slice(norm.value.as_bytes());
        payload.push(0);
        let _ = push_subchunk(&mut out, FOURCC_NOTE, &payload)?;
    }

    for entry in &list.labeled_texts {
        validate_purpose_id(entry.purpose_id)?;
        let norm = normalize_text_str(&entry.text, policy, false)?;
        let mut payload = Vec::with_capacity(LTXT_FIXED_LEN + norm.value.len() + 1);
        payload.extend_from_slice(&entry.cue_point_id.to_le_bytes());
        payload.extend_from_slice(&entry.sample_length.to_le_bytes());
        payload.extend_from_slice(&entry.purpose_id);
        payload.extend_from_slice(&entry.country.to_le_bytes());
        payload.extend_from_slice(&entry.language.to_le_bytes());
        payload.extend_from_slice(&entry.dialect.to_le_bytes());
        payload.extend_from_slice(&entry.code_page.to_le_bytes());
        if !norm.value.is_empty() {
            payload.extend_from_slice(norm.value.as_bytes());
            payload.push(0);
        }
        let _ = push_subchunk(&mut out, FOURCC_LTXT, &payload)?;
    }

    for unknown in &list.unknown_subchunks {
        if policy.reject_unknown_subchunks {
            return Err(AdtlSpecError::UnknownSubchunkRejected {
                chunk_id: unknown.chunk_id,
            });
        }
        let _ = push_subchunk(&mut out, unknown.chunk_id, &unknown.data)?;
    }

    Ok(out)
}

pub fn encode_adtl_chunk(
    list: &AdtlList,
    policy: &NormalizationPolicy,
) -> Result<Vec<u8>, AdtlSpecError> {
    let payload = encode_adtl_payload(list, policy)?;
    let size_u32 = u32::try_from(payload.len()).map_err(|_| AdtlSpecError::SizeOverflow {
        context: "LIST adtl 块总长度",
    })?;
    let mut chunk = Vec::with_capacity(8 + payload.len());
    chunk.extend_from_slice(&FOURCC_LIST);
    chunk.extend_from_slice(&size_u32.to_le_bytes());
    chunk.extend_from_slice(&payload);
    Ok(chunk)
}

pub fn decode_adtl_payload(
    payload: &[u8],
    policy: &NormalizationPolicy,
) -> Result<AdtlList, AdtlSpecError> {
    validate_policy(policy)?;
    if payload.len() < 4 {
        return Err(AdtlSpecError::ChunkTooShort {
            actual: payload.len(),
            expected_min: 4,
        });
    }
    let list_type = read_fourcc(payload, 0).ok_or(AdtlSpecError::ChunkTooShort {
        actual: payload.len(),
        expected_min: 4,
    })?;
    if list_type != FOURCC_ADTL {
        return Err(AdtlSpecError::InvalidListType { found: list_type });
    }

    let mut list = AdtlList::default();
    let mut seen_labels = BTreeSet::new();
    let mut seen_notes = BTreeSet::new();
    let mut offset = 4usize;

    while offset < payload.len() {
        let remaining = payload.len() - offset;
        if remaining < 8 {
            return Err(AdtlSpecError::ChunkTooShort {
                actual: remaining,
                expected_min: 8,
            });
        }
        let chunk_id = read_fourcc(payload, offset).ok_or(AdtlSpecError::ChunkTooShort {
            actual: remaining,
            expected_min: 8,
        })?;
        let declared_u32 =
            read_u32_le(payload, offset + 4).ok_or(AdtlSpecError::ChunkTooShort {
                actual: remaining,
                expected_min: 8,
            })?;
        let declared = declared_u32 as usize;
        let data_start = offset.checked_add(8).ok_or(AdtlSpecError::SizeOverflow {
            context: "子块起始偏移",
        })?;
        let data_end = data_start
            .checked_add(declared)
            .ok_or(AdtlSpecError::SizeOverflow {
                context: "子块结束偏移",
            })?;
        if data_end > payload.len() {
            return Err(AdtlSpecError::SubchunkTruncated {
                chunk_id,
                declared,
                available: payload.len().saturating_sub(data_start),
            });
        }
        let sub_data = &payload[data_start..data_end];
        let mut next_offset = data_end;
        if declared % 2 == 1 {
            let pad = *payload
                .get(data_end)
                .ok_or(AdtlSpecError::MissingPaddingByte { chunk_id })?;
            if policy.require_zero_pad_byte && pad != 0 {
                return Err(AdtlSpecError::NonZeroPaddingByte {
                    chunk_id,
                    byte: pad,
                });
            }
            next_offset = data_end.checked_add(1).ok_or(AdtlSpecError::SizeOverflow {
                context: "子块填充偏移",
            })?;
        }

        if chunk_id == FOURCC_LABL {
            if sub_data.len() < 4 {
                return Err(AdtlSpecError::SubchunkTooShort {
                    chunk_id,
                    actual: sub_data.len(),
                    expected_min: 4,
                });
            }
            let cue_point_id = read_u32_le(sub_data, 0).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: 4,
            })?;
            if !policy.allow_duplicate_labels && !seen_labels.insert(cue_point_id) {
                return Err(AdtlSpecError::DuplicateLabelCue { cue_point_id });
            }
            let norm = normalize_text_bytes(&sub_data[4..], policy.source_encoding, policy)?;
            list.labels.push(LablEntry {
                cue_point_id,
                text: norm.value,
            });
        } else if chunk_id == FOURCC_NOTE {
            if sub_data.len() < 4 {
                return Err(AdtlSpecError::SubchunkTooShort {
                    chunk_id,
                    actual: sub_data.len(),
                    expected_min: 4,
                });
            }
            let cue_point_id = read_u32_le(sub_data, 0).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: 4,
            })?;
            if !policy.allow_duplicate_notes && !seen_notes.insert(cue_point_id) {
                return Err(AdtlSpecError::DuplicateNoteCue { cue_point_id });
            }
            let norm = normalize_text_bytes(&sub_data[4..], policy.source_encoding, policy)?;
            list.notes.push(NoteEntry {
                cue_point_id,
                text: norm.value,
            });
        } else if chunk_id == FOURCC_LTXT {
            if sub_data.len() < LTXT_FIXED_LEN {
                return Err(AdtlSpecError::SubchunkTooShort {
                    chunk_id,
                    actual: sub_data.len(),
                    expected_min: LTXT_FIXED_LEN,
                });
            }
            let cue_point_id = read_u32_le(sub_data, 0).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: LTXT_FIXED_LEN,
            })?;
            let sample_length =
                read_u32_le(sub_data, 4).ok_or(AdtlSpecError::SubchunkTooShort {
                    chunk_id,
                    actual: sub_data.len(),
                    expected_min: LTXT_FIXED_LEN,
                })?;
            let purpose_id = read_fourcc(sub_data, 8).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: LTXT_FIXED_LEN,
            })?;
            validate_purpose_id(purpose_id)?;
            let country = read_u16_le(sub_data, 12).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: LTXT_FIXED_LEN,
            })?;
            let language = read_u16_le(sub_data, 14).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: LTXT_FIXED_LEN,
            })?;
            let dialect = read_u16_le(sub_data, 16).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: LTXT_FIXED_LEN,
            })?;
            let code_page = read_u16_le(sub_data, 18).ok_or(AdtlSpecError::SubchunkTooShort {
                chunk_id,
                actual: sub_data.len(),
                expected_min: LTXT_FIXED_LEN,
            })?;
            let eff_encoding =
                TextEncoding::from_code_page(code_page).unwrap_or(policy.source_encoding);
            let norm = normalize_text_bytes(&sub_data[LTXT_FIXED_LEN..], eff_encoding, policy)?;
            list.labeled_texts.push(LtxtEntry {
                cue_point_id,
                sample_length,
                purpose_id,
                country,
                language,
                dialect,
                code_page,
                text: norm.value,
            });
        } else {
            if policy.reject_unknown_subchunks {
                return Err(AdtlSpecError::UnknownSubchunkRejected { chunk_id });
            }
            list.unknown_subchunks.push(UnknownSubchunk {
                chunk_id,
                data: sub_data.to_vec(),
            });
        }

        offset = next_offset;
    }

    Ok(list)
}

pub fn decode_adtl_chunk(
    bytes: &[u8],
    policy: &NormalizationPolicy,
) -> Result<AdtlList, AdtlSpecError> {
    if bytes.len() < 12 {
        return Err(AdtlSpecError::ChunkTooShort {
            actual: bytes.len(),
            expected_min: 12,
        });
    }
    let container_id = read_fourcc(bytes, 0).ok_or(AdtlSpecError::ChunkTooShort {
        actual: bytes.len(),
        expected_min: 12,
    })?;
    if container_id != FOURCC_LIST {
        return Err(AdtlSpecError::InvalidListFourCc {
            found: container_id,
        });
    }
    let declared = read_u32_le(bytes, 4).ok_or(AdtlSpecError::ChunkTooShort {
        actual: bytes.len(),
        expected_min: 12,
    })? as usize;
    let available = bytes.len() - 8;
    if declared > available {
        return Err(AdtlSpecError::DeclaredSizeMismatch {
            declared,
            available,
        });
    }
    decode_adtl_payload(&bytes[8..8 + declared], policy)
}

pub fn validate_against_cues(
    list: &AdtlList,
    cues: &[CuePointRef],
    total_frames: u64,
) -> Result<(), AdtlSpecError> {
    let mut cue_map = BTreeMap::new();
    for cue in cues {
        if cue_map.insert(cue.id, cue.sample_offset).is_some() {
            return Err(AdtlSpecError::DuplicateCuePointId {
                cue_point_id: cue.id,
            });
        }
    }

    for entry in &list.labels {
        if !cue_map.contains_key(&entry.cue_point_id) {
            return Err(AdtlSpecError::OrphanCueReference {
                cue_point_id: entry.cue_point_id,
            });
        }
    }

    for entry in &list.notes {
        if !cue_map.contains_key(&entry.cue_point_id) {
            return Err(AdtlSpecError::OrphanCueReference {
                cue_point_id: entry.cue_point_id,
            });
        }
    }

    for entry in &list.labeled_texts {
        let Some(&start) = cue_map.get(&entry.cue_point_id) else {
            return Err(AdtlSpecError::OrphanCueReference {
                cue_point_id: entry.cue_point_id,
            });
        };
        let length = entry.sample_length as u64;
        let end = start
            .checked_add(length)
            .ok_or(AdtlSpecError::SizeOverflow {
                context: "区间注释终点帧",
            })?;
        if end > total_frames {
            return Err(AdtlSpecError::RegionOutOfBounds {
                cue_point_id: entry.cue_point_id,
                start,
                length,
                total_frames,
            });
        }
    }

    Ok(())
}

pub fn build_region_annotations(
    list: &AdtlList,
    cues: &[CuePointRef],
) -> BTreeMap<u32, AdtlRegionAnnotation> {
    let mut cue_map = BTreeMap::new();
    for cue in cues {
        cue_map.insert(cue.id, cue.sample_offset);
    }

    let mut regions: BTreeMap<u32, AdtlRegionAnnotation> = BTreeMap::new();
    for (&id, &offset) in &cue_map {
        regions.insert(
            id,
            AdtlRegionAnnotation {
                cue_point_id: id,
                sample_offset: offset,
                sample_length: None,
                purpose_id: None,
                labels: Vec::new(),
                notes: Vec::new(),
                labeled_texts: Vec::new(),
            },
        );
    }

    for entry in &list.labels {
        if let Some(region) = regions.get_mut(&entry.cue_point_id) {
            region.labels.push(entry.text.clone());
        }
    }
    for entry in &list.notes {
        if let Some(region) = regions.get_mut(&entry.cue_point_id) {
            region.notes.push(entry.text.clone());
        }
    }
    for entry in &list.labeled_texts {
        if let Some(region) = regions.get_mut(&entry.cue_point_id) {
            if region.sample_length.is_none() {
                region.sample_length = Some(entry.sample_length);
                region.purpose_id = Some(entry.purpose_id);
            }
            region.labeled_texts.push(entry.clone());
        }
    }

    regions
}

pub fn audit_adtl_list(list: &AdtlList, cues: &[CuePointRef]) -> AdtlAuditReport {
    let known_cues: BTreeSet<u32> = cues.iter().map(|c| c.id).collect();
    let mut referenced = BTreeSet::new();
    let mut orphans = BTreeSet::new();
    let mut seen_labels = BTreeSet::new();
    let mut duplicate_labels = BTreeSet::new();
    let mut total_payload_bytes = 4u64;
    let mut padding_bytes = 0usize;

    for entry in &list.labels {
        referenced.insert(entry.cue_point_id);
        if !known_cues.contains(&entry.cue_point_id) {
            orphans.insert(entry.cue_point_id);
        }
        if !seen_labels.insert(entry.cue_point_id) {
            duplicate_labels.insert(entry.cue_point_id);
        }
        let body = 4 + entry.text.len() + 1;
        let pad = body % 2;
        padding_bytes += pad;
        total_payload_bytes += (8 + body + pad) as u64;
    }

    for entry in &list.notes {
        referenced.insert(entry.cue_point_id);
        if !known_cues.contains(&entry.cue_point_id) {
            orphans.insert(entry.cue_point_id);
        }
        let body = 4 + entry.text.len() + 1;
        let pad = body % 2;
        padding_bytes += pad;
        total_payload_bytes += (8 + body + pad) as u64;
    }

    for entry in &list.labeled_texts {
        referenced.insert(entry.cue_point_id);
        if !known_cues.contains(&entry.cue_point_id) {
            orphans.insert(entry.cue_point_id);
        }
        let text_len = if entry.text.is_empty() {
            0
        } else {
            entry.text.len() + 1
        };
        let body = LTXT_FIXED_LEN + text_len;
        let pad = body % 2;
        padding_bytes += pad;
        total_payload_bytes += (8 + body + pad) as u64;
    }

    for unknown in &list.unknown_subchunks {
        let body = unknown.data.len();
        let pad = body % 2;
        padding_bytes += pad;
        total_payload_bytes += (8 + body + pad) as u64;
    }

    AdtlAuditReport {
        label_count: list.labels.len(),
        note_count: list.notes.len(),
        ltxt_count: list.labeled_texts.len(),
        unknown_count: list.unknown_subchunks.len(),
        referenced_cue_ids: referenced,
        orphan_cue_ids: orphans,
        duplicate_label_cue_ids: duplicate_labels,
        total_payload_bytes,
        padding_bytes,
        requires_rf64_ds64: needs_rf64_ds64(total_payload_bytes),
    }
}

pub fn merge_adtl_lists(base: &AdtlList, incoming: &AdtlList) -> AdtlList {
    let mut labels_map: BTreeMap<u32, String> = BTreeMap::new();
    for entry in &base.labels {
        labels_map.insert(entry.cue_point_id, entry.text.clone());
    }
    for entry in &incoming.labels {
        labels_map.insert(entry.cue_point_id, entry.text.clone());
    }

    let mut notes_map: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for entry in &base.notes {
        notes_map
            .entry(entry.cue_point_id)
            .or_default()
            .push(entry.text.clone());
    }
    for entry in &incoming.notes {
        let bucket = notes_map.entry(entry.cue_point_id).or_default();
        if !bucket.contains(&entry.text) {
            bucket.push(entry.text.clone());
        }
    }

    let mut ltxt_map: BTreeMap<(u32, [u8; 4]), LtxtEntry> = BTreeMap::new();
    for entry in &base.labeled_texts {
        ltxt_map.insert((entry.cue_point_id, entry.purpose_id), entry.clone());
    }
    for entry in &incoming.labeled_texts {
        ltxt_map.insert((entry.cue_point_id, entry.purpose_id), entry.clone());
    }

    let labels = labels_map
        .into_iter()
        .map(|(cue_point_id, text)| LablEntry { cue_point_id, text })
        .collect();
    let mut notes = Vec::new();
    for (cue_point_id, texts) in notes_map {
        for text in texts {
            notes.push(NoteEntry { cue_point_id, text });
        }
    }
    let labeled_texts = ltxt_map.into_values().collect();
    let mut unknown_subchunks = base.unknown_subchunks.clone();
    unknown_subchunks.extend(incoming.unknown_subchunks.iter().cloned());

    AdtlList {
        labels,
        notes,
        labeled_texts,
        unknown_subchunks,
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn deterministic_fingerprint(list: &AdtlList) -> u64 {
    let mut hash = FNV1A_OFFSET;
    hash = fnv1a_update(hash, &FOURCC_ADTL);

    let mut sorted_labels: Vec<&LablEntry> = list.labels.iter().collect();
    sorted_labels.sort_by(|a, b| {
        a.cue_point_id
            .cmp(&b.cue_point_id)
            .then(a.text.cmp(&b.text))
    });
    for entry in sorted_labels {
        hash = fnv1a_update(hash, &FOURCC_LABL);
        hash = fnv1a_update(hash, &entry.cue_point_id.to_le_bytes());
        hash = fnv1a_update(hash, entry.text.as_bytes());
        hash = fnv1a_update(hash, &[0]);
    }

    let mut sorted_notes: Vec<&NoteEntry> = list.notes.iter().collect();
    sorted_notes.sort_by(|a, b| {
        a.cue_point_id
            .cmp(&b.cue_point_id)
            .then(a.text.cmp(&b.text))
    });
    for entry in sorted_notes {
        hash = fnv1a_update(hash, &FOURCC_NOTE);
        hash = fnv1a_update(hash, &entry.cue_point_id.to_le_bytes());
        hash = fnv1a_update(hash, entry.text.as_bytes());
        hash = fnv1a_update(hash, &[0]);
    }

    let mut sorted_ltxt: Vec<&LtxtEntry> = list.labeled_texts.iter().collect();
    sorted_ltxt.sort_by(|a, b| {
        a.cue_point_id
            .cmp(&b.cue_point_id)
            .then(a.purpose_id.cmp(&b.purpose_id))
            .then(a.sample_length.cmp(&b.sample_length))
            .then(a.text.cmp(&b.text))
    });
    for entry in sorted_ltxt {
        hash = fnv1a_update(hash, &FOURCC_LTXT);
        hash = fnv1a_update(hash, &entry.cue_point_id.to_le_bytes());
        hash = fnv1a_update(hash, &entry.sample_length.to_le_bytes());
        hash = fnv1a_update(hash, &entry.purpose_id);
        hash = fnv1a_update(hash, &entry.country.to_le_bytes());
        hash = fnv1a_update(hash, &entry.language.to_le_bytes());
        hash = fnv1a_update(hash, &entry.dialect.to_le_bytes());
        hash = fnv1a_update(hash, &entry.code_page.to_le_bytes());
        hash = fnv1a_update(hash, entry.text.as_bytes());
        hash = fnv1a_update(hash, &[0]);
    }

    for unknown in &list.unknown_subchunks {
        hash = fnv1a_update(hash, &unknown.chunk_id);
        hash = fnv1a_update(hash, &(unknown.data.len() as u64).to_le_bytes());
        hash = fnv1a_update(hash, &unknown.data);
    }

    hash
}

#[cfg(test)]
mod tests;
