use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_IXML_BYTES: usize = 16 * 1024 * 1024;
const MAX_XML_DEPTH: usize = 32;
const MAX_TRACKS: usize = 256;
const RIFF_HEADER_LEN: usize = 12;
const CHUNK_HEADER_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IxmlError {
    InvalidRiffHeader(String),
    ChunkTruncated { chunk_id: String, offset: usize },
    ChunkSizeOverflow,
    PayloadTooLarge { size: usize, limit: usize },
    InvalidUtf8(String),
    XmlSyntax(String),
    XmlDepthExceeded { limit: usize },
    UnexpectedRootTag(String),
    InvalidFieldValue { field: String, value: String },
    ValidationFailed(String),
    TooManyTracks { count: usize, limit: usize },
}

impl fmt::Display for IxmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRiffHeader(msg) => write!(f, "RIFF/WAVE 文件头无效：{msg}"),
            Self::ChunkTruncated { chunk_id, offset } => {
                write!(f, "RIFF 块 {chunk_id} 在偏移量 {offset} 处被截断")
            }
            Self::ChunkSizeOverflow => write!(f, "RIFF 块长度或文件总长度超出 u32 表示范围"),
            Self::PayloadTooLarge { size, limit } => {
                write!(f, "iXML 载荷大小 {size} 字节超过上限 {limit} 字节")
            }
            Self::InvalidUtf8(msg) => write!(f, "iXML 文本不是合法 UTF-8：{msg}"),
            Self::XmlSyntax(msg) => write!(f, "iXML 语法错误：{msg}"),
            Self::XmlDepthExceeded { limit } => {
                write!(f, "iXML 标签嵌套深度超过上限 {limit}")
            }
            Self::UnexpectedRootTag(tag) => {
                write!(f, "iXML 根节点必须为 BWFXML，实际为：{tag}")
            }
            Self::InvalidFieldValue { field, value } => {
                write!(f, "字段 {field} 的取值非法：{value}")
            }
            Self::ValidationFailed(msg) => write!(f, "iXML 元数据校验失败：{msg}"),
            Self::TooManyTracks { count, limit } => {
                write!(f, "轨道数量 {count} 超过上限 {limit}")
            }
        }
    }
}

impl Error for IxmlError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiffChunkSpan {
    pub id: [u8; 4],
    pub offset: usize,
    pub payload_size: usize,
    pub padded_size: usize,
}

impl RiffChunkSpan {
    pub fn id_ascii(&self) -> String {
        self.id.iter().map(|b| char::from(*b)).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IxmlTimecodeFlag {
    Ndf,
    Df,
}

impl IxmlTimecodeFlag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ndf => "NDF",
            Self::Df => "DF",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, IxmlError> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("NDF") {
            Ok(Self::Ndf)
        } else if trimmed.eq_ignore_ascii_case("DF") {
            Ok(Self::Df)
        } else {
            Err(IxmlError::InvalidFieldValue {
                field: String::from("TIMECODE_FLAG"),
                value: String::from(trimmed),
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IxmlRationalRate {
    pub numerator: u64,
    pub denominator: u64,
}

impl IxmlRationalRate {
    pub fn parse_str(raw: &str) -> Result<Self, IxmlError> {
        let trimmed = raw.trim();
        let (num_str, den_str) = match trimmed.split_once('/') {
            Some(pair) => pair,
            None => (trimmed, "1"),
        };
        let numerator =
            num_str
                .trim()
                .parse::<u64>()
                .map_err(|_| IxmlError::InvalidFieldValue {
                    field: String::from("SPEED_RATE"),
                    value: String::from(trimmed),
                })?;
        let denominator =
            den_str
                .trim()
                .parse::<u64>()
                .map_err(|_| IxmlError::InvalidFieldValue {
                    field: String::from("SPEED_RATE"),
                    value: String::from(trimmed),
                })?;
        if numerator == 0 || denominator == 0 {
            return Err(IxmlError::InvalidFieldValue {
                field: String::from("SPEED_RATE"),
                value: String::from(trimmed),
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn format_ratio(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlFileSet {
    pub total_files: Option<u32>,
    pub family_uid: Option<String>,
    pub family_name: Option<String>,
    pub file_set_index: Option<u32>,
}

impl IxmlFileSet {
    pub fn is_empty(&self) -> bool {
        self.total_files.is_none()
            && self.family_uid.is_none()
            && self.family_name.is_none()
            && self.file_set_index.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlSpeed {
    pub note: Option<String>,
    pub master_speed: Option<String>,
    pub current_speed: Option<String>,
    pub timecode_rate: Option<String>,
    pub timecode_flag: Option<IxmlTimecodeFlag>,
    pub file_sample_rate: Option<u64>,
    pub audio_bit_depth: Option<u16>,
    pub digitizer_sample_rate: Option<u64>,
    pub timestamp_samples_since_midnight_hi: Option<u32>,
    pub timestamp_samples_since_midnight_lo: Option<u32>,
    pub timestamp_sample_rate: Option<u64>,
}

impl IxmlSpeed {
    pub fn is_empty(&self) -> bool {
        self.note.is_none()
            && self.master_speed.is_none()
            && self.current_speed.is_none()
            && self.timecode_rate.is_none()
            && self.timecode_flag.is_none()
            && self.file_sample_rate.is_none()
            && self.audio_bit_depth.is_none()
            && self.digitizer_sample_rate.is_none()
            && self.timestamp_samples_since_midnight_hi.is_none()
            && self.timestamp_samples_since_midnight_lo.is_none()
            && self.timestamp_sample_rate.is_none()
    }

    pub fn timestamp_samples_u64(&self) -> Option<u64> {
        let hi = self.timestamp_samples_since_midnight_hi?;
        let lo = self.timestamp_samples_since_midnight_lo?;
        Some((u64::from(hi) << 32) | u64::from(lo))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlTrack {
    pub channel_index: Option<u32>,
    pub interleave_index: Option<u32>,
    pub name: Option<String>,
    pub function: Option<String>,
    pub extra_tags: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlTrackList {
    pub track_count: Option<u32>,
    pub tracks: Vec<IxmlTrack>,
}

impl IxmlTrackList {
    pub fn is_empty(&self) -> bool {
        self.track_count.is_none() && self.tracks.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlDocument {
    pub ixml_version: Option<String>,
    pub project: Option<String>,
    pub scene: Option<String>,
    pub take: Option<String>,
    pub tape: Option<String>,
    pub circled: Option<bool>,
    pub wild_track: Option<bool>,
    pub no_good: Option<bool>,
    pub false_start: Option<bool>,
    pub file_uid: Option<String>,
    pub ubits: Option<String>,
    pub note: Option<String>,
    pub take_type: Option<String>,
    pub file_set: Option<IxmlFileSet>,
    pub speed: Option<IxmlSpeed>,
    pub track_list: IxmlTrackList,
    pub extra_tags: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlTakePatch {
    pub project: Option<String>,
    pub scene: Option<String>,
    pub take: Option<String>,
    pub tape: Option<String>,
    pub circled: Option<bool>,
    pub no_good: Option<bool>,
    pub wild_track: Option<bool>,
    pub false_start: Option<bool>,
    pub note: Option<String>,
    pub track_names: BTreeMap<u32, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IxmlBwfSyncSummary {
    pub slate_label: String,
    pub tape: Option<String>,
    pub circled: bool,
    pub no_good: bool,
    pub track_count: usize,
    pub timestamp_samples: Option<u64>,
    pub timestamp_sample_rate: Option<u64>,
}

impl IxmlDocument {
    pub fn apply_take_patch(&mut self, patch: &IxmlTakePatch) -> Result<(), IxmlError> {
        if let Some(project) = &patch.project {
            self.project = Some(project.clone());
        }
        if let Some(scene) = &patch.scene {
            self.scene = Some(scene.clone());
        }
        if let Some(take) = &patch.take {
            self.take = Some(take.clone());
        }
        if let Some(tape) = &patch.tape {
            self.tape = Some(tape.clone());
        }
        if let Some(circled) = patch.circled {
            self.circled = Some(circled);
        }
        if let Some(no_good) = patch.no_good {
            self.no_good = Some(no_good);
        }
        if let Some(wild_track) = patch.wild_track {
            self.wild_track = Some(wild_track);
        }
        if let Some(false_start) = patch.false_start {
            self.false_start = Some(false_start);
        }
        if let Some(note) = &patch.note {
            self.note = Some(note.clone());
        }
        for (channel_idx, name) in &patch.track_names {
            let mut found = false;
            for track in &mut self.track_list.tracks {
                if track.channel_index == Some(*channel_idx) {
                    track.name = Some(name.clone());
                    found = true;
                    break;
                }
            }
            if !found {
                self.track_list.tracks.push(IxmlTrack {
                    channel_index: Some(*channel_idx),
                    interleave_index: Some(*channel_idx),
                    name: Some(name.clone()),
                    function: None,
                    extra_tags: BTreeMap::new(),
                });
            }
        }
        if !patch.track_names.is_empty() {
            let len_u32 = u32::try_from(self.track_list.tracks.len())
                .map_err(|_| IxmlError::ValidationFailed(String::from("轨道数量超出 u32 上限")))?;
            self.track_list.track_count = Some(len_u32);
        }
        Ok(())
    }

    pub fn has_flag_conflict(&self) -> bool {
        self.circled == Some(true) && self.no_good == Some(true)
    }

    pub fn format_slate_label(&self) -> String {
        let scene = self.scene.as_deref().unwrap_or("?");
        let take = self.take.as_deref().unwrap_or("?");
        let mark = if self.circled == Some(true) {
            "*"
        } else if self.no_good == Some(true) {
            "!"
        } else {
            ""
        };
        format!("S{scene}-T{take}{mark}")
    }

    pub fn build_bwf_sync_summary(&self) -> IxmlBwfSyncSummary {
        let track_count = match self.track_list.track_count {
            Some(c) if self.track_list.tracks.is_empty() => c as usize,
            _ => self.track_list.tracks.len(),
        };
        let (timestamp_samples, timestamp_sample_rate) = match &self.speed {
            Some(speed) => (speed.timestamp_samples_u64(), speed.timestamp_sample_rate),
            None => (None, None),
        };
        IxmlBwfSyncSummary {
            slate_label: self.format_slate_label(),
            tape: self.tape.clone(),
            circled: self.circled.unwrap_or(false),
            no_good: self.no_good.unwrap_or(false),
            track_count,
            timestamp_samples,
            timestamp_sample_rate,
        }
    }
}

pub fn validate_document(doc: &IxmlDocument) -> Result<(), IxmlError> {
    validate_non_blank("PROJECT", doc.project.as_deref())?;
    validate_non_blank("SCENE", doc.scene.as_deref())?;
    validate_non_blank("TAKE", doc.take.as_deref())?;
    validate_non_blank("TAPE", doc.tape.as_deref())?;

    if doc.track_list.tracks.len() > MAX_TRACKS {
        return Err(IxmlError::TooManyTracks {
            count: doc.track_list.tracks.len(),
            limit: MAX_TRACKS,
        });
    }

    if let Some(expected_count) = doc.track_list.track_count
        && !doc.track_list.tracks.is_empty()
        && expected_count as usize != doc.track_list.tracks.len()
    {
        return Err(IxmlError::ValidationFailed(format!(
            "TRACK_COUNT ({expected_count}) 与实际轨道条目数 ({}) 不一致",
            doc.track_list.tracks.len()
        )));
    }

    let mut channel_seen = BTreeSet::new();
    let mut interleave_seen = BTreeSet::new();
    for track in &doc.track_list.tracks {
        if let Some(ch) = track.channel_index {
            if ch == 0 {
                return Err(IxmlError::ValidationFailed(String::from(
                    "CHANNEL_INDEX 必须从 1 开始",
                )));
            }
            if !channel_seen.insert(ch) {
                return Err(IxmlError::ValidationFailed(format!(
                    "CHANNEL_INDEX 重复：{ch}"
                )));
            }
        }
        if let Some(il) = track.interleave_index {
            if il == 0 {
                return Err(IxmlError::ValidationFailed(String::from(
                    "INTERLEAVE_INDEX 必须从 1 开始",
                )));
            }
            if !interleave_seen.insert(il) {
                return Err(IxmlError::ValidationFailed(format!(
                    "INTERLEAVE_INDEX 重复：{il}"
                )));
            }
        }
    }

    if let Some(file_set) = &doc.file_set
        && let (Some(idx), Some(total)) = (file_set.file_set_index, file_set.total_files)
        && (idx == 0 || total == 0 || idx > total)
    {
        return Err(IxmlError::ValidationFailed(format!(
            "FILE_SET_INDEX ({idx}) 超出 TOTAL_FILES ({total}) 有效范围"
        )));
    }

    if let Some(ubits) = doc.ubits.as_deref() {
        let trimmed = ubits.trim();
        if trimmed.len() != 8 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(IxmlError::InvalidFieldValue {
                field: String::from("UBITS"),
                value: String::from(trimmed),
            });
        }
    }

    if let Some(speed) = &doc.speed {
        if let Some(master) = speed.master_speed.as_deref() {
            let _ = IxmlRationalRate::parse_str(master)?;
        }
        if let Some(current) = speed.current_speed.as_deref() {
            let _ = IxmlRationalRate::parse_str(current)?;
        }
        if let Some(tc_rate) = speed.timecode_rate.as_deref() {
            let _ = IxmlRationalRate::parse_str(tc_rate)?;
        }
    }

    Ok(())
}

fn validate_non_blank(field: &str, value: Option<&str>) -> Result<(), IxmlError> {
    if let Some(text) = value
        && text.trim().is_empty()
    {
        return Err(IxmlError::ValidationFailed(format!(
            "字段 {field} 不允许仅包含空白字符"
        )));
    }
    Ok(())
}

pub fn extract_riff_chunk_index(wav: &[u8]) -> Result<Vec<RiffChunkSpan>, IxmlError> {
    if wav.len() < RIFF_HEADER_LEN {
        return Err(IxmlError::InvalidRiffHeader(String::from(
            "文件长度不足 12 字节",
        )));
    }
    if &wav[0..4] != b"RIFF" {
        return Err(IxmlError::InvalidRiffHeader(String::from("缺少 RIFF 标识")));
    }
    if &wav[8..12] != b"WAVE" {
        return Err(IxmlError::InvalidRiffHeader(String::from("缺少 WAVE 标识")));
    }
    let riff_size = read_u32_le(wav, 4)? as usize;
    let total_end = riff_size
        .checked_add(8)
        .ok_or(IxmlError::ChunkSizeOverflow)?;
    let scan_end = total_end.min(wav.len());

    let mut offset = RIFF_HEADER_LEN;
    let mut chunks = Vec::new();
    while offset < scan_end {
        if offset + CHUNK_HEADER_LEN > scan_end {
            return Err(IxmlError::ChunkTruncated {
                chunk_id: String::from("HEADER"),
                offset,
            });
        }
        let id = [
            wav[offset],
            wav[offset + 1],
            wav[offset + 2],
            wav[offset + 3],
        ];
        let payload_size = read_u32_le(wav, offset + 4)? as usize;
        let padded_size = payload_size + (payload_size & 1);
        let chunk_end = offset
            .checked_add(CHUNK_HEADER_LEN)
            .and_then(|v| v.checked_add(padded_size))
            .ok_or(IxmlError::ChunkSizeOverflow)?;
        if offset
            .checked_add(CHUNK_HEADER_LEN)
            .and_then(|v| v.checked_add(payload_size))
            .is_none_or(|v| v > wav.len())
        {
            return Err(IxmlError::ChunkTruncated {
                chunk_id: id.iter().map(|b| char::from(*b)).collect(),
                offset,
            });
        }
        let actual_padded = if chunk_end > wav.len() {
            payload_size
        } else {
            padded_size
        };
        chunks.push(RiffChunkSpan {
            id,
            offset,
            payload_size,
            padded_size: actual_padded,
        });
        offset = offset
            .checked_add(CHUNK_HEADER_LEN)
            .and_then(|v| v.checked_add(actual_padded))
            .ok_or(IxmlError::ChunkSizeOverflow)?;
    }

    Ok(chunks)
}

pub fn extract_ixml_chunk(wav: &[u8]) -> Result<Option<&[u8]>, IxmlError> {
    let chunks = extract_riff_chunk_index(wav)?;
    for chunk in chunks {
        if &chunk.id == b"iXML" {
            if chunk.payload_size > MAX_IXML_BYTES {
                return Err(IxmlError::PayloadTooLarge {
                    size: chunk.payload_size,
                    limit: MAX_IXML_BYTES,
                });
            }
            let start = chunk.offset + CHUNK_HEADER_LEN;
            let end = start + chunk.payload_size;
            return Ok(Some(&wav[start..end]));
        }
    }
    Ok(None)
}

pub fn upsert_ixml_chunk(wav: &[u8], ixml_payload: &[u8]) -> Result<Vec<u8>, IxmlError> {
    if ixml_payload.len() > MAX_IXML_BYTES {
        return Err(IxmlError::PayloadTooLarge {
            size: ixml_payload.len(),
            limit: MAX_IXML_BYTES,
        });
    }
    let chunks = extract_riff_chunk_index(wav)?;
    let mut body = Vec::with_capacity(wav.len() + ixml_payload.len() + 16);
    body.extend_from_slice(b"WAVE");

    let mut replaced = false;
    for chunk in chunks {
        if &chunk.id == b"iXML" {
            if !replaced {
                append_chunk(&mut body, *b"iXML", ixml_payload)?;
                replaced = true;
            }
        } else {
            let start = chunk.offset + CHUNK_HEADER_LEN;
            let end = start + chunk.payload_size;
            append_chunk(&mut body, chunk.id, &wav[start..end])?;
        }
    }

    if !replaced {
        append_chunk(&mut body, *b"iXML", ixml_payload)?;
    }

    let riff_size = u32::try_from(body.len()).map_err(|_| IxmlError::ChunkSizeOverflow)?;
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn remove_ixml_chunk(wav: &[u8]) -> Result<Vec<u8>, IxmlError> {
    let chunks = extract_riff_chunk_index(wav)?;
    let mut body = Vec::with_capacity(wav.len());
    body.extend_from_slice(b"WAVE");

    for chunk in chunks {
        if &chunk.id != b"iXML" {
            let start = chunk.offset + CHUNK_HEADER_LEN;
            let end = start + chunk.payload_size;
            append_chunk(&mut body, chunk.id, &wav[start..end])?;
        }
    }

    let riff_size = u32::try_from(body.len()).map_err(|_| IxmlError::ChunkSizeOverflow)?;
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

fn append_chunk(buf: &mut Vec<u8>, id: [u8; 4], payload: &[u8]) -> Result<(), IxmlError> {
    let size = u32::try_from(payload.len()).map_err(|_| IxmlError::ChunkSizeOverflow)?;
    buf.extend_from_slice(&id);
    buf.extend_from_slice(&size.to_le_bytes());
    buf.extend_from_slice(payload);
    if (payload.len() & 1) == 1 {
        buf.push(0);
    }
    Ok(())
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, IxmlError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(IxmlError::InvalidRiffHeader(String::from(
            "读取长度字段越界",
        )))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn parse_ixml_bytes(bytes: &[u8]) -> Result<IxmlDocument, IxmlError> {
    if bytes.len() > MAX_IXML_BYTES {
        return Err(IxmlError::PayloadTooLarge {
            size: bytes.len(),
            limit: MAX_IXML_BYTES,
        });
    }
    let trimmed_nul = match bytes.iter().position(|b| *b == 0) {
        Some(idx) => &bytes[..idx],
        None => bytes,
    };
    let without_bom = trimmed_nul
        .strip_prefix(&[0xEF, 0xBB, 0xBF])
        .unwrap_or(trimmed_nul);
    let text = core::str::from_utf8(without_bom)
        .map_err(|e| IxmlError::InvalidUtf8(e.to_string()))?
        .trim();
    parse_ixml_str(text)
}

pub fn parse_ixml_from_wav(wav: &[u8]) -> Result<Option<IxmlDocument>, IxmlError> {
    match extract_ixml_chunk(wav)? {
        Some(payload) => Ok(Some(parse_ixml_bytes(payload)?)),
        None => Ok(None),
    }
}

pub fn patch_ixml_in_wav(wav: &[u8], doc: &IxmlDocument) -> Result<Vec<u8>, IxmlError> {
    validate_document(doc)?;
    let xml = serialize_ixml(doc);
    upsert_ixml_chunk(wav, xml.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct XmlNode {
    name: String,
    text: String,
    children: Vec<XmlNode>,
}

pub fn parse_ixml_str(xml: &str) -> Result<IxmlDocument, IxmlError> {
    let root = parse_xml_document(xml)?;
    if root.name != "BWFXML" {
        return Err(IxmlError::UnexpectedRootTag(root.name));
    }

    let mut doc = IxmlDocument::default();
    for child in root.children {
        match child.name.as_str() {
            "IXML_VERSION" => doc.ixml_version = non_empty_opt(&child.text),
            "PROJECT" => doc.project = non_empty_opt(&child.text),
            "SCENE" => doc.scene = non_empty_opt(&child.text),
            "TAKE" => doc.take = non_empty_opt(&child.text),
            "TAPE" => doc.tape = non_empty_opt(&child.text),
            "CIRCLED" => doc.circled = parse_opt_bool("CIRCLED", &child.text)?,
            "WILD_TRACK" => doc.wild_track = parse_opt_bool("WILD_TRACK", &child.text)?,
            "NO_GOOD" => doc.no_good = parse_opt_bool("NO_GOOD", &child.text)?,
            "FALSE_START" => doc.false_start = parse_opt_bool("FALSE_START", &child.text)?,
            "FILE_UID" => doc.file_uid = non_empty_opt(&child.text),
            "UBITS" => doc.ubits = non_empty_opt(&child.text),
            "NOTE" => doc.note = non_empty_opt(&child.text),
            "TAKE_TYPE" => doc.take_type = non_empty_opt(&child.text),
            "FILE_SET" => doc.file_set = Some(parse_file_set(&child)?),
            "SPEED" => doc.speed = Some(parse_speed(&child)?),
            "TRACK_LIST" => doc.track_list = parse_track_list(&child)?,
            other => {
                if child.children.is_empty() && !child.text.is_empty() {
                    doc.extra_tags.insert(String::from(other), child.text);
                }
            }
        }
    }

    validate_document(&doc)?;
    Ok(doc)
}

fn parse_file_set(node: &XmlNode) -> Result<IxmlFileSet, IxmlError> {
    let mut fs = IxmlFileSet::default();
    for child in &node.children {
        match child.name.as_str() {
            "TOTAL_FILES" => fs.total_files = parse_opt_u32("TOTAL_FILES", &child.text)?,
            "FAMILY_UID" => fs.family_uid = non_empty_opt(&child.text),
            "FAMILY_NAME" => fs.family_name = non_empty_opt(&child.text),
            "FILE_SET_INDEX" => fs.file_set_index = parse_opt_u32("FILE_SET_INDEX", &child.text)?,
            _ => {}
        }
    }
    Ok(fs)
}

fn parse_speed(node: &XmlNode) -> Result<IxmlSpeed, IxmlError> {
    let mut speed = IxmlSpeed::default();
    for child in &node.children {
        match child.name.as_str() {
            "NOTE" => speed.note = non_empty_opt(&child.text),
            "MASTER_SPEED" => speed.master_speed = non_empty_opt(&child.text),
            "CURRENT_SPEED" => speed.current_speed = non_empty_opt(&child.text),
            "TIMECODE_RATE" => speed.timecode_rate = non_empty_opt(&child.text),
            "TIMECODE_FLAG" => {
                let raw = child.text.trim();
                if !raw.is_empty() {
                    speed.timecode_flag = Some(IxmlTimecodeFlag::parse_str(raw)?);
                }
            }
            "FILE_SAMPLE_RATE" => {
                speed.file_sample_rate = parse_opt_u64("FILE_SAMPLE_RATE", &child.text)?
            }
            "AUDIO_BIT_DEPTH" => {
                speed.audio_bit_depth = parse_opt_u16("AUDIO_BIT_DEPTH", &child.text)?
            }
            "DIGITIZER_SAMPLE_RATE" => {
                speed.digitizer_sample_rate = parse_opt_u64("DIGITIZER_SAMPLE_RATE", &child.text)?
            }
            "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI" => {
                speed.timestamp_samples_since_midnight_hi =
                    parse_opt_u32("TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI", &child.text)?
            }
            "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO" => {
                speed.timestamp_samples_since_midnight_lo =
                    parse_opt_u32("TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO", &child.text)?
            }
            "TIMESTAMP_SAMPLE_RATE" => {
                speed.timestamp_sample_rate = parse_opt_u64("TIMESTAMP_SAMPLE_RATE", &child.text)?
            }
            _ => {}
        }
    }
    Ok(speed)
}

fn parse_track_list(node: &XmlNode) -> Result<IxmlTrackList, IxmlError> {
    let mut list = IxmlTrackList::default();
    for child in &node.children {
        match child.name.as_str() {
            "TRACK_COUNT" => list.track_count = parse_opt_u32("TRACK_COUNT", &child.text)?,
            "TRACK" => {
                if list.tracks.len() >= MAX_TRACKS {
                    return Err(IxmlError::TooManyTracks {
                        count: list.tracks.len() + 1,
                        limit: MAX_TRACKS,
                    });
                }
                list.tracks.push(parse_track(child)?);
            }
            _ => {}
        }
    }
    Ok(list)
}

fn parse_track(node: &XmlNode) -> Result<IxmlTrack, IxmlError> {
    let mut track = IxmlTrack::default();
    for child in &node.children {
        match child.name.as_str() {
            "CHANNEL_INDEX" => track.channel_index = parse_opt_u32("CHANNEL_INDEX", &child.text)?,
            "INTERLEAVE_INDEX" => {
                track.interleave_index = parse_opt_u32("INTERLEAVE_INDEX", &child.text)?
            }
            "NAME" => track.name = non_empty_opt(&child.text),
            "FUNCTION" => track.function = non_empty_opt(&child.text),
            other => {
                if child.children.is_empty() && !child.text.is_empty() {
                    track
                        .extra_tags
                        .insert(String::from(other), child.text.clone());
                }
            }
        }
    }
    Ok(track)
}

fn non_empty_opt(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(String::from(trimmed))
    }
}

fn parse_opt_bool(field: &str, raw: &str) -> Result<Option<bool>, IxmlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.eq_ignore_ascii_case("TRUE") || trimmed == "1" {
        Ok(Some(true))
    } else if trimmed.eq_ignore_ascii_case("FALSE") || trimmed == "0" {
        Ok(Some(false))
    } else {
        Err(IxmlError::InvalidFieldValue {
            field: String::from(field),
            value: String::from(trimmed),
        })
    }
}

fn parse_opt_u32(field: &str, raw: &str) -> Result<Option<u32>, IxmlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<u32>()
        .map(Some)
        .map_err(|_| IxmlError::InvalidFieldValue {
            field: String::from(field),
            value: String::from(trimmed),
        })
}

fn parse_opt_u64(field: &str, raw: &str) -> Result<Option<u64>, IxmlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<u64>()
        .map(Some)
        .map_err(|_| IxmlError::InvalidFieldValue {
            field: String::from(field),
            value: String::from(trimmed),
        })
}

fn parse_opt_u16(field: &str, raw: &str) -> Result<Option<u16>, IxmlError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<u16>()
        .map(Some)
        .map_err(|_| IxmlError::InvalidFieldValue {
            field: String::from(field),
            value: String::from(trimmed),
        })
}

fn parse_xml_document(input: &str) -> Result<XmlNode, IxmlError> {
    let mut pos = 0usize;
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    while pos < input.len() {
        let rest = &input[pos..];
        let next_lt = rest.find('<');
        match next_lt {
            None => {
                if !rest.trim().is_empty() {
                    if let Some(top) = stack.last_mut() {
                        top.text.push_str(&unescape_xml(rest)?);
                    } else {
                        return Err(IxmlError::XmlSyntax(String::from("根节点外存在多余文本")));
                    }
                }
                break;
            }
            Some(rel) => {
                if rel > 0 {
                    let text_chunk = &rest[..rel];
                    if let Some(top) = stack.last_mut() {
                        top.text.push_str(&unescape_xml(text_chunk)?);
                    } else if !text_chunk.trim().is_empty() {
                        return Err(IxmlError::XmlSyntax(String::from("根节点外存在多余文本")));
                    }
                    pos += rel;
                }
                let tag_rest = &input[pos..];
                if tag_rest.starts_with("<?") {
                    let end = tag_rest
                        .find("?>")
                        .ok_or_else(|| IxmlError::XmlSyntax(String::from("XML 声明未闭合")))?;
                    pos += end + 2;
                } else if tag_rest.starts_with("<!--") {
                    let end = tag_rest
                        .find("-->")
                        .ok_or_else(|| IxmlError::XmlSyntax(String::from("XML 注解未闭合")))?;
                    pos += end + 3;
                } else if tag_rest.starts_with("</") {
                    let end = tag_rest
                        .find('>')
                        .ok_or_else(|| IxmlError::XmlSyntax(String::from("闭合标签缺少 >")))?;
                    let raw_name = tag_rest[2..end].trim();
                    let node = stack.pop().ok_or_else(|| {
                        IxmlError::XmlSyntax(format!("出现多余的闭合标签：{raw_name}"))
                    })?;
                    if node.name != raw_name {
                        return Err(IxmlError::XmlSyntax(format!(
                            "标签不匹配：起始为 {}，闭合为 {}",
                            node.name, raw_name
                        )));
                    }
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else if root.is_some() {
                        return Err(IxmlError::XmlSyntax(String::from("存在多个根节点")));
                    } else {
                        root = Some(node);
                    }
                    pos += end + 1;
                } else {
                    let end = tag_rest
                        .find('>')
                        .ok_or_else(|| IxmlError::XmlSyntax(String::from("起始标签缺少 >")))?;
                    let inner = tag_rest[1..end].trim();
                    let self_closing = inner.ends_with('/');
                    let inner_clean = if self_closing {
                        inner[..inner.len() - 1].trim()
                    } else {
                        inner
                    };
                    let tag_name = inner_clean.split_whitespace().next().unwrap_or("").trim();
                    if tag_name.is_empty() || !is_valid_tag_name(tag_name) {
                        return Err(IxmlError::XmlSyntax(format!("非法标签名：{tag_name}")));
                    }
                    let node = XmlNode {
                        name: String::from(tag_name),
                        text: String::new(),
                        children: Vec::new(),
                    };
                    if self_closing {
                        if let Some(parent) = stack.last_mut() {
                            parent.children.push(node);
                        } else if root.is_some() {
                            return Err(IxmlError::XmlSyntax(String::from("存在多个根节点")));
                        } else {
                            root = Some(node);
                        }
                    } else {
                        if stack.len() + 1 > MAX_XML_DEPTH {
                            return Err(IxmlError::XmlDepthExceeded {
                                limit: MAX_XML_DEPTH,
                            });
                        }
                        stack.push(node);
                    }
                    pos += end + 1;
                }
            }
        }
    }

    if let Some(unclosed) = stack.pop() {
        return Err(IxmlError::XmlSyntax(format!(
            "标签未闭合：{}",
            unclosed.name
        )));
    }
    root.ok_or_else(|| IxmlError::XmlSyntax(String::from("缺少 BWFXML 根节点")))
}

fn is_valid_tag_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ':' || c == '.')
}

fn unescape_xml(raw: &str) -> Result<String, IxmlError> {
    if !raw.contains('&') {
        return Ok(String::from(raw));
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after = &rest[amp_idx + 1..];
        let semi_idx = after
            .find(';')
            .ok_or_else(|| IxmlError::XmlSyntax(String::from("XML 实体缺少分号")))?;
        let entity = &after[..semi_idx];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let code = u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| IxmlError::XmlSyntax(format!("非法十六进制实体：&{entity};")))?;
                out.push(code);
            }
            _ if entity.starts_with('#') => {
                let code = entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| IxmlError::XmlSyntax(format!("非法十进制实体：&{entity};")))?;
                out.push(code);
            }
            other => {
                return Err(IxmlError::XmlSyntax(format!(
                    "不支持的 XML 实体：&{other};"
                )));
            }
        }
        rest = &after[semi_idx + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

fn write_tag(buf: &mut String, indent: &str, name: &str, value: &str) {
    buf.push_str(indent);
    buf.push('<');
    buf.push_str(name);
    buf.push('>');
    buf.push_str(&escape_xml(value));
    buf.push_str("</");
    buf.push_str(name);
    buf.push_str(">\n");
}

pub fn serialize_ixml(doc: &IxmlDocument) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<BWFXML>\n");

    if let Some(v) = &doc.ixml_version {
        write_tag(&mut out, "  ", "IXML_VERSION", v);
    }
    if let Some(v) = &doc.project {
        write_tag(&mut out, "  ", "PROJECT", v);
    }
    if let Some(v) = &doc.scene {
        write_tag(&mut out, "  ", "SCENE", v);
    }
    if let Some(v) = &doc.take {
        write_tag(&mut out, "  ", "TAKE", v);
    }
    if let Some(v) = &doc.tape {
        write_tag(&mut out, "  ", "TAPE", v);
    }
    if let Some(v) = doc.circled {
        write_tag(&mut out, "  ", "CIRCLED", if v { "TRUE" } else { "FALSE" });
    }
    if let Some(v) = doc.wild_track {
        write_tag(
            &mut out,
            "  ",
            "WILD_TRACK",
            if v { "TRUE" } else { "FALSE" },
        );
    }
    if let Some(v) = doc.no_good {
        write_tag(&mut out, "  ", "NO_GOOD", if v { "TRUE" } else { "FALSE" });
    }
    if let Some(v) = doc.false_start {
        write_tag(
            &mut out,
            "  ",
            "FALSE_START",
            if v { "TRUE" } else { "FALSE" },
        );
    }
    if let Some(v) = &doc.file_uid {
        write_tag(&mut out, "  ", "FILE_UID", v);
    }
    if let Some(v) = &doc.ubits {
        write_tag(&mut out, "  ", "UBITS", v);
    }
    if let Some(v) = &doc.take_type {
        write_tag(&mut out, "  ", "TAKE_TYPE", v);
    }
    if let Some(v) = &doc.note {
        write_tag(&mut out, "  ", "NOTE", v);
    }

    if let Some(fs) = &doc.file_set
        && !fs.is_empty()
    {
        out.push_str("  <FILE_SET>\n");
        if let Some(v) = fs.total_files {
            write_tag(&mut out, "    ", "TOTAL_FILES", &v.to_string());
        }
        if let Some(v) = &fs.family_uid {
            write_tag(&mut out, "    ", "FAMILY_UID", v);
        }
        if let Some(v) = &fs.family_name {
            write_tag(&mut out, "    ", "FAMILY_NAME", v);
        }
        if let Some(v) = fs.file_set_index {
            write_tag(&mut out, "    ", "FILE_SET_INDEX", &v.to_string());
        }
        out.push_str("  </FILE_SET>\n");
    }

    if let Some(speed) = &doc.speed
        && !speed.is_empty()
    {
        out.push_str("  <SPEED>\n");
        if let Some(v) = &speed.note {
            write_tag(&mut out, "    ", "NOTE", v);
        }
        if let Some(v) = &speed.master_speed {
            write_tag(&mut out, "    ", "MASTER_SPEED", v);
        }
        if let Some(v) = &speed.current_speed {
            write_tag(&mut out, "    ", "CURRENT_SPEED", v);
        }
        if let Some(v) = &speed.timecode_rate {
            write_tag(&mut out, "    ", "TIMECODE_RATE", v);
        }
        if let Some(v) = speed.timecode_flag {
            write_tag(&mut out, "    ", "TIMECODE_FLAG", v.as_str());
        }
        if let Some(v) = speed.file_sample_rate {
            write_tag(&mut out, "    ", "FILE_SAMPLE_RATE", &v.to_string());
        }
        if let Some(v) = speed.audio_bit_depth {
            write_tag(&mut out, "    ", "AUDIO_BIT_DEPTH", &v.to_string());
        }
        if let Some(v) = speed.digitizer_sample_rate {
            write_tag(&mut out, "    ", "DIGITIZER_SAMPLE_RATE", &v.to_string());
        }
        if let Some(v) = speed.timestamp_samples_since_midnight_hi {
            write_tag(
                &mut out,
                "    ",
                "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI",
                &v.to_string(),
            );
        }
        if let Some(v) = speed.timestamp_samples_since_midnight_lo {
            write_tag(
                &mut out,
                "    ",
                "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO",
                &v.to_string(),
            );
        }
        if let Some(v) = speed.timestamp_sample_rate {
            write_tag(&mut out, "    ", "TIMESTAMP_SAMPLE_RATE", &v.to_string());
        }
        out.push_str("  </SPEED>\n");
    }

    if !doc.track_list.is_empty() {
        out.push_str("  <TRACK_LIST>\n");
        let count_val = doc
            .track_list
            .track_count
            .or_else(|| u32::try_from(doc.track_list.tracks.len()).ok());
        if let Some(count) = count_val {
            write_tag(&mut out, "    ", "TRACK_COUNT", &count.to_string());
        }
        for track in &doc.track_list.tracks {
            out.push_str("    <TRACK>\n");
            if let Some(ch) = track.channel_index {
                write_tag(&mut out, "      ", "CHANNEL_INDEX", &ch.to_string());
            }
            if let Some(il) = track.interleave_index {
                write_tag(&mut out, "      ", "INTERLEAVE_INDEX", &il.to_string());
            }
            if let Some(name) = &track.name {
                write_tag(&mut out, "      ", "NAME", name);
            }
            if let Some(func) = &track.function {
                write_tag(&mut out, "      ", "FUNCTION", func);
            }
            for (k, v) in &track.extra_tags {
                write_tag(&mut out, "      ", k, v);
            }
            out.push_str("    </TRACK>\n");
        }
        out.push_str("  </TRACK_LIST>\n");
    }

    for (k, v) in &doc.extra_tags {
        write_tag(&mut out, "  ", k, v);
    }

    out.push_str("</BWFXML>\n");
    out
}

#[cfg(test)]
mod tests;
