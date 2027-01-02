use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmfTextMetaKind {
    Text,
    TrackName,
    Lyric,
    Marker,
    CuePoint,
}

impl SmfTextMetaKind {
    pub fn from_meta_type(meta_type: u8) -> Option<Self> {
        match meta_type {
            0x01 => Some(Self::Text),
            0x03 => Some(Self::TrackName),
            0x05 => Some(Self::Lyric),
            0x06 => Some(Self::Marker),
            0x07 => Some(Self::CuePoint),
            _ => None,
        }
    }

    pub fn meta_type(self) -> u8 {
        match self {
            Self::Text => 0x01,
            Self::TrackName => 0x03,
            Self::Lyric => 0x05,
            Self::Marker => 0x06,
            Self::CuePoint => 0x07,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "文本事件",
            Self::TrackName => "轨道名称",
            Self::Lyric => "歌词",
            Self::Marker => "标记",
            Self::CuePoint => "提示点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DetectedEncoding {
    Ascii,
    Utf8,
    Utf8Bom,
    Utf16LeBom,
    Utf16BeBom,
    ShiftJis,
    Gbk,
    Latin1,
}

impl DetectedEncoding {
    pub fn is_lossless_unicode(self) -> bool {
        matches!(
            self,
            Self::Ascii | Self::Utf8 | Self::Utf8Bom | Self::Utf16LeBom | Self::Utf16BeBom
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ascii => "ASCII",
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8-BOM",
            Self::Utf16LeBom => "UTF-16LE-BOM",
            Self::Utf16BeBom => "UTF-16BE-BOM",
            Self::ShiftJis => "Shift-JIS",
            Self::Gbk => "GBK",
            Self::Latin1 => "Latin-1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TranscodePolicy {
    StrictUtf8,
    PreserveAutoDetected,
    ForceFallbackLatin1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfTextError {
    TruncatedHeader {
        offset: usize,
    },
    UnexpectedStatus {
        offset: usize,
        found: u8,
    },
    UnsupportedMetaType {
        offset: usize,
        meta_type: u8,
    },
    VlqOverflow {
        offset: usize,
    },
    TruncatedVlq {
        offset: usize,
    },
    PayloadOutOfBounds {
        offset: usize,
        declared: usize,
        remaining: usize,
    },
    InvalidUtf8Strict {
        offset: usize,
    },
    EmptyBatch,
}

impl fmt::Display for SmfTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader { offset } => {
                write!(f, "偏移 {} 处元事件头部截断", offset)
            }
            Self::UnexpectedStatus { offset, found } => {
                write!(
                    f,
                    "偏移 {} 处期望元事件状态字节 0xFF，实际为 0x{:02X}",
                    offset, found
                )
            }
            Self::UnsupportedMetaType { offset, meta_type } => {
                write!(
                    f,
                    "偏移 {} 处不支持的文本元事件类型 0x{:02X}",
                    offset, meta_type
                )
            }
            Self::VlqOverflow { offset } => {
                write!(f, "偏移 {} 处可变长度数值超过四字节上限", offset)
            }
            Self::TruncatedVlq { offset } => {
                write!(f, "偏移 {} 处可变长度数值未完整结束", offset)
            }
            Self::PayloadOutOfBounds {
                offset,
                declared,
                remaining,
            } => {
                write!(
                    f,
                    "偏移 {} 处文本载荷越界，声明 {} 字节，仅剩 {} 字节",
                    offset, declared, remaining
                )
            }
            Self::InvalidUtf8Strict { offset } => {
                write!(f, "偏移 {} 处在严格 UTF-8 策略下解码失败", offset)
            }
            Self::EmptyBatch => write!(f, "待审计的文本元事件列表为空"),
        }
    }
}

impl std::error::Error for SmfTextError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlqDecoded {
    pub value: usize,
    pub consumed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTextMetaEvent {
    pub tick: u64,
    pub track_index: usize,
    pub kind: SmfTextMetaKind,
    pub payload: Vec<u8>,
    pub byte_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedTextMetaEvent {
    pub tick: u64,
    pub track_index: usize,
    pub kind: SmfTextMetaKind,
    pub detected_encoding: DetectedEncoding,
    pub text: String,
    pub used_replacement: bool,
    pub replacement_count: usize,
    pub had_bom: bool,
    pub byte_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MojibakeAuditEntry {
    pub tick: u64,
    pub track_index: usize,
    pub kind: SmfTextMetaKind,
    pub detected_encoding: DetectedEncoding,
    pub replacement_count: usize,
    pub raw_length: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateAuditEntry {
    pub tick: u64,
    pub kind: SmfTextMetaKind,
    pub normalized_text: String,
    pub kept_track_index: usize,
    pub dropped_track_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTextAuditReport {
    pub total_events: usize,
    pub retained_events: Vec<DecodedTextMetaEvent>,
    pub duplicates_removed: Vec<DuplicateAuditEntry>,
    pub mojibake_fallbacks: Vec<MojibakeAuditEntry>,
    pub encoding_histogram: BTreeMap<DetectedEncoding, usize>,
    pub kind_histogram: BTreeMap<SmfTextMetaKind, usize>,
    pub used_tracks: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeOutcome {
    pub text: String,
    pub detected_encoding: DetectedEncoding,
    pub used_replacement: bool,
    pub replacement_count: usize,
    pub had_bom: bool,
}

pub fn decode_vlq(bytes: &[u8], offset: usize) -> Result<VlqDecoded, SmfTextError> {
    let mut value: usize = 0;
    let mut index = offset;
    for step in 0..4 {
        let Some(&byte) = bytes.get(index) else {
            return Err(SmfTextError::TruncatedVlq { offset });
        };
        value = (value << 7) | usize::from(byte & 0x7F);
        index += 1;
        if (byte & 0x80) == 0 {
            return Ok(VlqDecoded {
                value,
                consumed: step + 1,
            });
        }
    }
    Err(SmfTextError::VlqOverflow { offset })
}

pub fn encode_vlq(mut value: u32) -> Vec<u8> {
    let mut buffer = [0u8; 4];
    let mut len = 1usize;
    buffer[0] = (value as u8) & 0x7F;
    value >>= 7;
    while value > 0 && len < 4 {
        buffer[len] = ((value as u8) & 0x7F) | 0x80;
        value >>= 7;
        len += 1;
    }
    let mut out = Vec::with_capacity(len);
    for idx in (0..len).rev() {
        out.push(buffer[idx]);
    }
    out
}

pub fn parse_text_meta_event(
    bytes: &[u8],
    offset: usize,
    tick: u64,
    track_index: usize,
) -> Result<(RawTextMetaEvent, usize), SmfTextError> {
    if bytes.len().saturating_sub(offset) < 2 {
        return Err(SmfTextError::TruncatedHeader { offset });
    }
    let status = bytes[offset];
    if status != 0xFF {
        return Err(SmfTextError::UnexpectedStatus {
            offset,
            found: status,
        });
    }
    let meta_type = bytes[offset + 1];
    let Some(kind) = SmfTextMetaKind::from_meta_type(meta_type) else {
        return Err(SmfTextError::UnsupportedMetaType {
            offset: offset + 1,
            meta_type,
        });
    };
    let vlq = decode_vlq(bytes, offset + 2)?;
    let payload_start = offset + 2 + vlq.consumed;
    let remaining = bytes.len().saturating_sub(payload_start);
    if vlq.value > remaining {
        return Err(SmfTextError::PayloadOutOfBounds {
            offset: payload_start,
            declared: vlq.value,
            remaining,
        });
    }
    let payload_end = payload_start + vlq.value;
    let payload = bytes[payload_start..payload_end].to_vec();
    let event = RawTextMetaEvent {
        tick,
        track_index,
        kind,
        payload,
        byte_offset: offset,
    };
    Ok((event, payload_end))
}

pub fn parse_text_meta_stream(
    bytes: &[u8],
    track_index: usize,
) -> Result<Vec<RawTextMetaEvent>, SmfTextError> {
    let mut events = Vec::new();
    let mut offset = 0usize;
    let mut tick = 0u64;
    while offset < bytes.len() {
        let delta = decode_vlq(bytes, offset)?;
        offset += delta.consumed;
        tick = tick.saturating_add(delta.value as u64);
        let (event, next_offset) = parse_text_meta_event(bytes, offset, tick, track_index)?;
        events.push(event);
        offset = next_offset;
    }
    Ok(events)
}

pub fn detect_bom(bytes: &[u8]) -> Option<(DetectedEncoding, usize)> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Some((DetectedEncoding::Utf8Bom, 3));
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return Some((DetectedEncoding::Utf16LeBom, 2));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return Some((DetectedEncoding::Utf16BeBom, 2));
    }
    None
}

pub fn is_valid_ascii(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b < 0x80)
}

fn is_sjis_lead(b: u8) -> bool {
    (0x81..=0x9F).contains(&b) || (0xE0..=0xFC).contains(&b)
}

fn is_sjis_trail(b: u8) -> bool {
    (0x40..=0x7E).contains(&b) || (0x80..=0xFC).contains(&b)
}

pub fn shift_jis_score(bytes: &[u8]) -> Option<u32> {
    let mut i = 0usize;
    let mut score = 0u32;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
            continue;
        }
        if (0xA1..=0xDF).contains(&b) {
            score += 2;
            i += 1;
            continue;
        }
        if is_sjis_lead(b) {
            let Some(&trail) = bytes.get(i + 1) else {
                return None;
            };
            if !is_sjis_trail(trail) {
                return None;
            }
            if b == 0x82 && (0x9F..=0xF1).contains(&trail) {
                score += 6;
            } else if b == 0x83 && (0x40..=0x96).contains(&trail) && trail != 0x7F {
                score += 6;
            } else if b == 0x81 && (trail == 0x40 || trail == 0x5B) {
                score += 4;
            } else {
                score += 3;
            }
            i += 2;
            continue;
        }
        return None;
    }
    Some(score)
}

pub fn gbk_score(bytes: &[u8]) -> Option<u32> {
    let mut i = 0usize;
    let mut score = 0u32;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
            continue;
        }
        if (0x81..=0xFE).contains(&b) {
            let Some(&trail) = bytes.get(i + 1) else {
                return None;
            };
            if (0x40..=0xFE).contains(&trail) && trail != 0x7F {
                if (0xB0..=0xF7).contains(&b) && (0xA1..=0xFE).contains(&trail) {
                    score += 5;
                } else if (0xA1..=0xA9).contains(&b) && (0xA1..=0xFE).contains(&trail) {
                    score += 4;
                } else {
                    score += 2;
                }
                i += 2;
                continue;
            }
            return None;
        }
        return None;
    }
    Some(score)
}

pub fn detect_encoding(bytes: &[u8]) -> DetectedEncoding {
    if let Some((enc, _)) = detect_bom(bytes) {
        return enc;
    }
    if is_valid_ascii(bytes) {
        return DetectedEncoding::Ascii;
    }
    if core::str::from_utf8(bytes).is_ok() {
        return DetectedEncoding::Utf8;
    }
    let sjis = shift_jis_score(bytes);
    let gbk = gbk_score(bytes);
    match (sjis, gbk) {
        (Some(s), Some(g)) => {
            if s >= g {
                DetectedEncoding::ShiftJis
            } else {
                DetectedEncoding::Gbk
            }
        }
        (Some(_), None) => DetectedEncoding::ShiftJis,
        (None, Some(_)) => DetectedEncoding::Gbk,
        (None, None) => DetectedEncoding::Latin1,
    }
}

fn decode_utf16_bytes(bytes: &[u8], little_endian: bool) -> (String, usize) {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0usize;
    let mut replacements = 0usize;
    while i + 1 < bytes.len() {
        let unit = if little_endian {
            u16::from_le_bytes([bytes[i], bytes[i + 1]])
        } else {
            u16::from_be_bytes([bytes[i], bytes[i + 1]])
        };
        units.push(unit);
        i += 2;
    }
    if i < bytes.len() {
        replacements += 1;
    }
    let mut out = String::new();
    for ch in char::decode_utf16(units) {
        match ch {
            Ok(c) => out.push(c),
            Err(_) => {
                out.push('\u{FFFD}');
                replacements += 1;
            }
        }
    }
    if i < bytes.len() {
        out.push('\u{FFFD}');
    }
    (out, replacements)
}

fn decode_shift_jis_bytes(bytes: &[u8]) -> (String, usize) {
    let mut out = String::new();
    let mut replacements = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
            continue;
        }
        if (0xA1..=0xDF).contains(&b) {
            let code = 0xFF61u32 + u32::from(b - 0xA1);
            if let Some(c) = char::from_u32(code) {
                out.push(c);
            } else {
                out.push('\u{FFFD}');
                replacements += 1;
            }
            i += 1;
            continue;
        }
        if is_sjis_lead(b) && i + 1 < bytes.len() && is_sjis_trail(bytes[i + 1]) {
            let trail = bytes[i + 1];
            let mapped = if b == 0x81 && trail == 0x40 {
                Some('\u{3000}')
            } else if b == 0x81 && trail == 0x5B {
                Some('\u{30FC}')
            } else if b == 0x82 && (0x9F..=0xF1).contains(&trail) {
                char::from_u32(0x3041u32 + u32::from(trail - 0x9F))
            } else if b == 0x83 && (0x40..=0x7E).contains(&trail) {
                char::from_u32(0x30A1u32 + u32::from(trail - 0x40))
            } else if b == 0x83 && (0x80..=0x96).contains(&trail) {
                char::from_u32(0x30E0u32 + u32::from(trail - 0x80))
            } else {
                None
            };
            if let Some(c) = mapped {
                out.push(c);
            } else {
                out.push('\u{FFFD}');
                replacements += 1;
            }
            i += 2;
            continue;
        }
        out.push('\u{FFFD}');
        replacements += 1;
        i += 1;
    }
    (out, replacements)
}

fn decode_gbk_bytes(bytes: &[u8]) -> (String, usize) {
    let mut out = String::new();
    let mut replacements = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
            continue;
        }
        if (0x81..=0xFE).contains(&b)
            && i + 1 < bytes.len()
            && (0x40..=0xFE).contains(&bytes[i + 1])
            && bytes[i + 1] != 0x7F
        {
            let trail = bytes[i + 1];
            let mapped = if b == 0xA1 && trail == 0xA1 {
                Some('\u{3000}')
            } else if b == 0xA1 && trail == 0xA2 {
                Some('\u{3001}')
            } else if b == 0xA1 && trail == 0xA3 {
                Some('\u{3002}')
            } else if b == 0xA3 && (0xA1..=0xFE).contains(&trail) {
                char::from_u32(0xFF01u32 + u32::from(trail - 0xA1))
            } else {
                None
            };
            if let Some(c) = mapped {
                out.push(c);
            } else {
                out.push('\u{FFFD}');
                replacements += 1;
            }
            i += 2;
            continue;
        }
        out.push('\u{FFFD}');
        replacements += 1;
        i += 1;
    }
    (out, replacements)
}

fn decode_latin1_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

pub fn decode_bytes_with_policy(
    bytes: &[u8],
    policy: TranscodePolicy,
    base_offset: usize,
) -> Result<DecodeOutcome, SmfTextError> {
    if matches!(policy, TranscodePolicy::ForceFallbackLatin1) {
        let detected = detect_encoding(bytes);
        let (_, bom_len) = detect_bom(bytes).unwrap_or((detected, 0));
        let text = decode_latin1_bytes(&bytes[bom_len..]);
        return Ok(DecodeOutcome {
            text,
            detected_encoding: DetectedEncoding::Latin1,
            used_replacement: false,
            replacement_count: 0,
            had_bom: bom_len > 0,
        });
    }

    let detected = detect_encoding(bytes);
    let bom_len = match detect_bom(bytes) {
        Some((_, len)) => len,
        None => 0,
    };
    let had_bom = bom_len > 0;
    let body = &bytes[bom_len..];

    if matches!(policy, TranscodePolicy::StrictUtf8) {
        if matches!(
            detected,
            DetectedEncoding::Ascii | DetectedEncoding::Utf8 | DetectedEncoding::Utf8Bom
        ) {
            if let Ok(valid) = core::str::from_utf8(body) {
                return Ok(DecodeOutcome {
                    text: valid.to_owned(),
                    detected_encoding: detected,
                    used_replacement: false,
                    replacement_count: 0,
                    had_bom,
                });
            }
        }
        return Err(SmfTextError::InvalidUtf8Strict {
            offset: base_offset,
        });
    }

    match detected {
        DetectedEncoding::Ascii | DetectedEncoding::Utf8 | DetectedEncoding::Utf8Bom => {
            if let Ok(valid) = core::str::from_utf8(body) {
                Ok(DecodeOutcome {
                    text: valid.to_owned(),
                    detected_encoding: detected,
                    used_replacement: false,
                    replacement_count: 0,
                    had_bom,
                })
            } else {
                let text = String::from_utf8_lossy(body).into_owned();
                let replacement_count = text.chars().filter(|&c| c == '\u{FFFD}').count();
                Ok(DecodeOutcome {
                    text,
                    detected_encoding: detected,
                    used_replacement: replacement_count > 0,
                    replacement_count,
                    had_bom,
                })
            }
        }
        DetectedEncoding::Utf16LeBom => {
            let (text, replacement_count) = decode_utf16_bytes(body, true);
            Ok(DecodeOutcome {
                text,
                detected_encoding: detected,
                used_replacement: replacement_count > 0,
                replacement_count,
                had_bom: true,
            })
        }
        DetectedEncoding::Utf16BeBom => {
            let (text, replacement_count) = decode_utf16_bytes(body, false);
            Ok(DecodeOutcome {
                text,
                detected_encoding: detected,
                used_replacement: replacement_count > 0,
                replacement_count,
                had_bom: true,
            })
        }
        DetectedEncoding::ShiftJis => {
            let (text, replacement_count) = decode_shift_jis_bytes(body);
            Ok(DecodeOutcome {
                text,
                detected_encoding: detected,
                used_replacement: replacement_count > 0,
                replacement_count,
                had_bom: false,
            })
        }
        DetectedEncoding::Gbk => {
            let (text, replacement_count) = decode_gbk_bytes(body);
            Ok(DecodeOutcome {
                text,
                detected_encoding: detected,
                used_replacement: replacement_count > 0,
                replacement_count,
                had_bom: false,
            })
        }
        DetectedEncoding::Latin1 => Ok(DecodeOutcome {
            text: decode_latin1_bytes(body),
            detected_encoding: detected,
            used_replacement: false,
            replacement_count: 0,
            had_bom: false,
        }),
    }
}

pub fn decode_event(
    event: &RawTextMetaEvent,
    policy: TranscodePolicy,
) -> Result<DecodedTextMetaEvent, SmfTextError> {
    let outcome = decode_bytes_with_policy(&event.payload, policy, event.byte_offset)?;
    Ok(DecodedTextMetaEvent {
        tick: event.tick,
        track_index: event.track_index,
        kind: event.kind,
        detected_encoding: outcome.detected_encoding,
        text: outcome.text,
        used_replacement: outcome.used_replacement,
        replacement_count: outcome.replacement_count,
        had_bom: outcome.had_bom,
        byte_offset: event.byte_offset,
    })
}

pub fn normalize_marker_text(text: &str) -> String {
    let mut out = String::new();
    let mut last_was_space = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub fn deduplicate_and_audit(
    events: &[RawTextMetaEvent],
    policy: TranscodePolicy,
) -> Result<SmfTextAuditReport, SmfTextError> {
    if events.is_empty() {
        return Err(SmfTextError::EmptyBatch);
    }

    let mut ordered: Vec<&RawTextMetaEvent> = events.iter().collect();
    ordered.sort_by_key(|ev| (ev.tick, ev.kind, ev.track_index, ev.byte_offset));

    let mut retained_events = Vec::new();
    let mut duplicates_removed = Vec::new();
    let mut mojibake_fallbacks = Vec::new();
    let mut encoding_histogram: BTreeMap<DetectedEncoding, usize> = BTreeMap::new();
    let mut kind_histogram: BTreeMap<SmfTextMetaKind, usize> = BTreeMap::new();
    let mut used_tracks: BTreeSet<usize> = BTreeSet::new();
    let mut seen: BTreeMap<(u64, SmfTextMetaKind, String), usize> = BTreeMap::new();

    for raw in ordered {
        let decoded = decode_event(raw, policy)?;
        *encoding_histogram
            .entry(decoded.detected_encoding)
            .or_insert(0) += 1;
        *kind_histogram.entry(decoded.kind).or_insert(0) += 1;
        used_tracks.insert(decoded.track_index);

        let has_high_byte = raw.payload.iter().any(|&b| b >= 0x80);
        if decoded.used_replacement {
            mojibake_fallbacks.push(MojibakeAuditEntry {
                tick: decoded.tick,
                track_index: decoded.track_index,
                kind: decoded.kind,
                detected_encoding: decoded.detected_encoding,
                replacement_count: decoded.replacement_count,
                raw_length: raw.payload.len(),
                reason: format!(
                    "{}解码包含 {} 个替换字符，已触发乱码回退审计",
                    decoded.detected_encoding.label(),
                    decoded.replacement_count
                ),
            });
        } else if decoded.detected_encoding == DetectedEncoding::Latin1 && has_high_byte {
            mojibake_fallbacks.push(MojibakeAuditEntry {
                tick: decoded.tick,
                track_index: decoded.track_index,
                kind: decoded.kind,
                detected_encoding: decoded.detected_encoding,
                replacement_count: 0,
                raw_length: raw.payload.len(),
                reason: "未识别多字节编码，已按 Latin-1 无损字节回退保留".to_owned(),
            });
        }

        let norm = normalize_marker_text(&decoded.text);
        let key = (decoded.tick, decoded.kind, norm.clone());
        if let Some(&kept_track_index) = seen.get(&key) {
            duplicates_removed.push(DuplicateAuditEntry {
                tick: decoded.tick,
                kind: decoded.kind,
                normalized_text: norm,
                kept_track_index,
                dropped_track_index: decoded.track_index,
            });
        } else {
            seen.insert(key, decoded.track_index);
            retained_events.push(decoded);
        }
    }

    Ok(SmfTextAuditReport {
        total_events: events.len(),
        retained_events,
        duplicates_removed,
        mojibake_fallbacks,
        encoding_histogram,
        kind_histogram,
        used_tracks,
    })
}

#[cfg(test)]
mod tests;
