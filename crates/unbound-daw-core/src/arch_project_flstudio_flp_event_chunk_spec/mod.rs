use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FLHD_MAGIC: [u8; 4] = *b"FLhd";
const FLDT_MAGIC: [u8; 4] = *b"FLdt";
const FLHD_BODY_LEN: u32 = 6;
const FLHD_CHUNK_LEN: usize = 14;
const FLDT_HEADER_LEN: usize = 8;
const MIN_HEADER_LEN: usize = FLHD_CHUNK_LEN + FLDT_HEADER_LEN;
const MIN_PPQ: u16 = 24;
const MAX_PPQ: u16 = 960;
const DEFAULT_PPQ: u16 = 96;
const MAX_VLQ_BYTES: usize = 5;
const MAX_DATA_CHUNK_BYTES: u32 = 64 * 1024 * 1024;
const STANDARD_PPQ_VALUES: [u16; 7] = [24, 48, 96, 120, 192, 384, 960];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlpFormat {
    Song,
    Score,
    Unknown(u16),
}

impl FlpFormat {
    pub fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::Song,
            1 => Self::Score,
            other => Self::Unknown(other),
        }
    }

    pub fn to_raw(self) -> u16 {
        match self {
            Self::Song => 0,
            Self::Score => 1,
            Self::Unknown(other) => other,
        }
    }

    pub fn is_supported(self) -> bool {
        matches!(self, Self::Song | Self::Score)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlpEventKind {
    Byte,
    Word,
    DWord,
    Text,
}

impl FlpEventKind {
    pub fn from_event_id(id: u8) -> Self {
        match id {
            0..=63 => Self::Byte,
            64..=127 => Self::Word,
            128..=191 => Self::DWord,
            192..=255 => Self::Text,
        }
    }

    pub fn fixed_payload_len(self) -> Option<usize> {
        match self {
            Self::Byte => Some(1),
            Self::Word => Some(2),
            Self::DWord => Some(4),
            Self::Text => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlpEventPayload {
    Byte(u8),
    Word(u16),
    DWord(u32),
    Data(Vec<u8>),
}

impl FlpEventPayload {
    pub fn kind(&self) -> FlpEventKind {
        match self {
            Self::Byte(_) => FlpEventKind::Byte,
            Self::Word(_) => FlpEventKind::Word,
            Self::DWord(_) => FlpEventKind::DWord,
            Self::Data(_) => FlpEventKind::Text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlpEvent {
    pub id: u8,
    pub payload: FlpEventPayload,
}

impl FlpEvent {
    pub fn new(id: u8, payload: FlpEventPayload) -> Result<Self, FlpError> {
        let expected = FlpEventKind::from_event_id(id);
        let actual = payload.kind();
        if expected != actual {
            return Err(FlpError::EventKindMismatch {
                id,
                expected,
                actual,
            });
        }
        Ok(Self { id, payload })
    }

    pub fn kind(&self) -> FlpEventKind {
        FlpEventKind::from_event_id(self.id)
    }

    pub fn decode_utf8(&self) -> Result<&str, FlpError> {
        match &self.payload {
            FlpEventPayload::Data(bytes) => {
                let trimmed = trim_trailing_nul(bytes);
                std::str::from_utf8(trimmed).map_err(|_| FlpError::InvalidUtf8Text { id: self.id })
            }
            other => Err(FlpError::EventKindMismatch {
                id: self.id,
                expected: FlpEventKind::Text,
                actual: other.kind(),
            }),
        }
    }

    pub fn decode_utf16le(&self) -> Result<String, FlpError> {
        match &self.payload {
            FlpEventPayload::Data(bytes) => {
                if bytes.len() % 2 != 0 {
                    return Err(FlpError::InvalidUtf16Text { id: self.id });
                }
                let mut units = Vec::with_capacity(bytes.len() / 2);
                let mut idx = 0usize;
                while idx + 1 < bytes.len() {
                    units.push(u16::from_le_bytes([bytes[idx], bytes[idx + 1]]));
                    idx += 2;
                }
                while units.last() == Some(&0) {
                    units.pop();
                }
                String::from_utf16(&units).map_err(|_| FlpError::InvalidUtf16Text { id: self.id })
            }
            other => Err(FlpError::EventKindMismatch {
                id: self.id,
                expected: FlpEventKind::Text,
                actual: other.kind(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlpHeader {
    pub format: FlpFormat,
    pub channel_count: u16,
    pub ppq: u16,
    pub data_length: u32,
}

impl FlpHeader {
    pub fn validate(&self) -> Result<(), FlpError> {
        if !self.format.is_supported() {
            return Err(FlpError::UnsupportedFormat {
                raw: self.format.to_raw(),
            });
        }
        validate_ppq(self.ppq)?;
        if self.data_length > MAX_DATA_CHUNK_BYTES {
            return Err(FlpError::DataChunkTooLarge {
                declared: self.data_length,
                max_allowed: MAX_DATA_CHUNK_BYTES,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlpPpqSpec {
    pub ppq: u16,
    pub is_standard: bool,
    pub is_smpte_flagged: bool,
}

impl FlpPpqSpec {
    pub fn parse(raw: u16) -> Result<Self, FlpError> {
        if raw & 0x8000 != 0 {
            return Err(FlpError::SmpteDivisionUnsupported { raw });
        }
        validate_ppq(raw)?;
        let is_standard = STANDARD_PPQ_VALUES.contains(&raw);
        Ok(Self {
            ppq: raw,
            is_standard,
            is_smpte_flagged: false,
        })
    }

    pub fn default_spec() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            is_standard: true,
            is_smpte_flagged: false,
        }
    }

    pub fn nearest_standard(self) -> u16 {
        let mut best = STANDARD_PPQ_VALUES[0];
        let mut best_diff = abs_diff_u16(self.ppq, best);
        for candidate in STANDARD_PPQ_VALUES {
            let diff = abs_diff_u16(self.ppq, candidate);
            if diff < best_diff {
                best = candidate;
                best_diff = diff;
            }
        }
        best
    }

    pub fn ticks_to_beats(self, ticks: u64) -> f64 {
        ticks as f64 / self.ppq as f64
    }

    pub fn beats_to_ticks(self, beats: f64) -> Result<u64, FlpError> {
        if !beats.is_finite() || beats < 0.0 {
            return Err(FlpError::InvalidMusicalDuration);
        }
        let scaled = (beats * self.ppq as f64).round();
        if !scaled.is_finite() || scaled > u64::MAX as f64 {
            return Err(FlpError::TickOverflow);
        }
        Ok(scaled as u64)
    }

    pub fn ticks_to_seconds(self, ticks: u64, bpm: f64) -> Result<f64, FlpError> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(FlpError::InvalidTempo);
        }
        let beats = self.ticks_to_beats(ticks);
        Ok(beats * (60.0 / bpm))
    }

    pub fn rescale_ticks(self, ticks: u64, target: Self) -> Result<u64, FlpError> {
        let numerator = (ticks as u128)
            .checked_mul(target.ppq as u128)
            .ok_or(FlpError::TickOverflow)?;
        let denom = self.ppq as u128;
        let rounded = numerator
            .checked_add(denom / 2)
            .ok_or(FlpError::TickOverflow)?
            / denom;
        if rounded > u64::MAX as u128 {
            return Err(FlpError::TickOverflow);
        }
        Ok(rounded as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlpProject {
    pub header: FlpHeader,
    pub events: Vec<FlpEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlpEventStats {
    pub total_events: usize,
    pub byte_count: usize,
    pub word_count: usize,
    pub dword_count: usize,
    pub text_count: usize,
    pub id_histogram: BTreeMap<u8, usize>,
    pub distinct_ids: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlpError {
    TruncatedHeader {
        actual: usize,
        expected: usize,
    },
    InvalidFlhdMagic {
        actual: [u8; 4],
    },
    InvalidFlhdLength {
        actual: u32,
        expected: u32,
    },
    InvalidFldtMagic {
        actual: [u8; 4],
    },
    UnsupportedFormat {
        raw: u16,
    },
    SmpteDivisionUnsupported {
        raw: u16,
    },
    InvalidPpq {
        ppq: u16,
        min: u16,
        max: u16,
    },
    DataChunkTooLarge {
        declared: u32,
        max_allowed: u32,
    },
    DataChunkLengthMismatch {
        declared: u32,
        actual: usize,
    },
    TruncatedEventPayload {
        id: u8,
        offset: usize,
        expected: usize,
        available: usize,
    },
    TruncatedVlq {
        offset: usize,
    },
    VlqOverflow {
        offset: usize,
    },
    EventKindMismatch {
        id: u8,
        expected: FlpEventKind,
        actual: FlpEventKind,
    },
    InvalidUtf8Text {
        id: u8,
    },
    InvalidUtf16Text {
        id: u8,
    },
    InvalidTempo,
    InvalidMusicalDuration,
    TickOverflow,
}

impl fmt::Display for FlpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader { actual, expected } => {
                write!(
                    f,
                    "工程文件头长度不足：实际 {actual} 字节，需要 {expected} 字节"
                )
            }
            Self::InvalidFlhdMagic { actual } => {
                write!(f, "无效的 FLhd 块标识：{actual:?}")
            }
            Self::InvalidFlhdLength { actual, expected } => {
                write!(
                    f,
                    "FLhd 块长度非法：实际 {actual} 字节，预期 {expected} 字节"
                )
            }
            Self::InvalidFldtMagic { actual } => {
                write!(f, "无效的 FLdt 块标识：{actual:?}")
            }
            Self::UnsupportedFormat { raw } => {
                write!(f, "不支持的 FLP 工程格式值：{raw}")
            }
            Self::SmpteDivisionUnsupported { raw } => {
                write!(f, "暂不支持 SMPTE 时间基准分割值：0x{raw:04X}")
            }
            Self::InvalidPpq { ppq, min, max } => {
                write!(f, "PPQ 值超出有效范围：{ppq}（允许范围 {min}..={max}）")
            }
            Self::DataChunkTooLarge {
                declared,
                max_allowed,
            } => {
                write!(
                    f,
                    "FLdt 数据块声明长度过大：{declared} 字节，上限 {max_allowed} 字节"
                )
            }
            Self::DataChunkLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "FLdt 数据块长度不匹配：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::TruncatedEventPayload {
                id,
                offset,
                expected,
                available,
            } => {
                write!(
                    f,
                    "事件 0x{id:02X}（偏移 {offset}）负载截断：需要 {expected} 字节，仅剩 {available} 字节"
                )
            }
            Self::TruncatedVlq { offset } => {
                write!(f, "偏移 {offset} 处的变长整数未完整结束")
            }
            Self::VlqOverflow { offset } => {
                write!(f, "偏移 {offset} 处的变长整数超出 u32 范围")
            }
            Self::EventKindMismatch {
                id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "事件 0x{id:02X} 负载类型不匹配：预期 {expected:?}，实际 {actual:?}"
                )
            }
            Self::InvalidUtf8Text { id } => {
                write!(f, "事件 0x{id:02X} 的文本负载不是有效的 UTF-8 编码")
            }
            Self::InvalidUtf16Text { id } => {
                write!(f, "事件 0x{id:02X} 的文本负载不是有效的 UTF-16LE 编码")
            }
            Self::InvalidTempo => {
                write!(f, "速度 BPM 必须为大于 0 的有限数值")
            }
            Self::InvalidMusicalDuration => {
                write!(f, "音乐节拍时长必须为非负有限数值")
            }
            Self::TickOverflow => {
                write!(f, "Tick 换算结果溢出")
            }
        }
    }
}

impl std::error::Error for FlpError {}

pub fn parse_flp_header(bytes: &[u8]) -> Result<FlpHeader, FlpError> {
    if bytes.len() < MIN_HEADER_LEN {
        return Err(FlpError::TruncatedHeader {
            actual: bytes.len(),
            expected: MIN_HEADER_LEN,
        });
    }
    let flhd_magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if flhd_magic != FLHD_MAGIC {
        return Err(FlpError::InvalidFlhdMagic { actual: flhd_magic });
    }
    let flhd_len = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if flhd_len != FLHD_BODY_LEN {
        return Err(FlpError::InvalidFlhdLength {
            actual: flhd_len,
            expected: FLHD_BODY_LEN,
        });
    }
    let raw_format = u16::from_le_bytes([bytes[8], bytes[9]]);
    let channel_count = u16::from_le_bytes([bytes[10], bytes[11]]);
    let raw_ppq = u16::from_le_bytes([bytes[12], bytes[13]]);
    let fldt_magic = [bytes[14], bytes[15], bytes[16], bytes[17]];
    if fldt_magic != FLDT_MAGIC {
        return Err(FlpError::InvalidFldtMagic { actual: fldt_magic });
    }
    let data_length = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let format = FlpFormat::from_raw(raw_format);
    if !format.is_supported() {
        return Err(FlpError::UnsupportedFormat { raw: raw_format });
    }
    let ppq_spec = FlpPpqSpec::parse(raw_ppq)?;
    let header = FlpHeader {
        format,
        channel_count,
        ppq: ppq_spec.ppq,
        data_length,
    };
    header.validate()?;
    Ok(header)
}

pub fn encode_flp_header(header: &FlpHeader) -> Result<[u8; MIN_HEADER_LEN], FlpError> {
    header.validate()?;
    let mut buf = [0u8; MIN_HEADER_LEN];
    buf[0..4].copy_from_slice(&FLHD_MAGIC);
    buf[4..8].copy_from_slice(&FLHD_BODY_LEN.to_le_bytes());
    buf[8..10].copy_from_slice(&header.format.to_raw().to_le_bytes());
    buf[10..12].copy_from_slice(&header.channel_count.to_le_bytes());
    buf[12..14].copy_from_slice(&header.ppq.to_le_bytes());
    buf[14..18].copy_from_slice(&FLDT_MAGIC);
    buf[18..22].copy_from_slice(&header.data_length.to_le_bytes());
    Ok(buf)
}

pub fn encode_vlq(mut value: u32, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

pub fn parse_vlq(bytes: &[u8], start: usize) -> Result<(u32, usize), FlpError> {
    let mut value = 0u32;
    let mut shift = 0u32;
    let mut consumed = 0usize;
    while consumed < MAX_VLQ_BYTES {
        let idx = start + consumed;
        if idx >= bytes.len() {
            return Err(FlpError::TruncatedVlq { offset: start });
        }
        let byte = bytes[idx];
        consumed += 1;
        let low = (byte & 0x7F) as u32;
        if consumed == MAX_VLQ_BYTES && low > 0x0F {
            return Err(FlpError::VlqOverflow { offset: start });
        }
        value |= low << shift;
        if byte & 0x80 == 0 {
            return Ok((value, consumed));
        }
        shift += 7;
    }
    Err(FlpError::VlqOverflow { offset: start })
}

pub fn parse_flp_events(data: &[u8]) -> Result<Vec<FlpEvent>, FlpError> {
    let mut events = Vec::new();
    let mut cursor = 0usize;
    while cursor < data.len() {
        let event_offset = cursor;
        let id = data[cursor];
        cursor += 1;
        let kind = FlpEventKind::from_event_id(id);
        let payload = match kind {
            FlpEventKind::Byte => {
                let available = data.len() - cursor;
                if available < 1 {
                    return Err(FlpError::TruncatedEventPayload {
                        id,
                        offset: event_offset,
                        expected: 1,
                        available,
                    });
                }
                let val = data[cursor];
                cursor += 1;
                FlpEventPayload::Byte(val)
            }
            FlpEventKind::Word => {
                let available = data.len() - cursor;
                if available < 2 {
                    return Err(FlpError::TruncatedEventPayload {
                        id,
                        offset: event_offset,
                        expected: 2,
                        available,
                    });
                }
                let val = u16::from_le_bytes([data[cursor], data[cursor + 1]]);
                cursor += 2;
                FlpEventPayload::Word(val)
            }
            FlpEventKind::DWord => {
                let available = data.len() - cursor;
                if available < 4 {
                    return Err(FlpError::TruncatedEventPayload {
                        id,
                        offset: event_offset,
                        expected: 4,
                        available,
                    });
                }
                let val = u32::from_le_bytes([
                    data[cursor],
                    data[cursor + 1],
                    data[cursor + 2],
                    data[cursor + 3],
                ]);
                cursor += 4;
                FlpEventPayload::DWord(val)
            }
            FlpEventKind::Text => {
                let (len_u32, vlq_len) = parse_vlq(data, cursor)?;
                cursor += vlq_len;
                let expected = len_u32 as usize;
                let available = data.len() - cursor;
                if available < expected {
                    return Err(FlpError::TruncatedEventPayload {
                        id,
                        offset: event_offset,
                        expected,
                        available,
                    });
                }
                let slice = data[cursor..cursor + expected].to_vec();
                cursor += expected;
                FlpEventPayload::Data(slice)
            }
        };
        events.push(FlpEvent { id, payload });
    }
    Ok(events)
}

pub fn encode_flp_events(events: &[FlpEvent]) -> Result<Vec<u8>, FlpError> {
    let mut out = Vec::new();
    for event in events {
        let expected = FlpEventKind::from_event_id(event.id);
        let actual = event.payload.kind();
        if expected != actual {
            return Err(FlpError::EventKindMismatch {
                id: event.id,
                expected,
                actual,
            });
        }
        out.push(event.id);
        match &event.payload {
            FlpEventPayload::Byte(v) => out.push(*v),
            FlpEventPayload::Word(v) => out.extend_from_slice(&v.to_le_bytes()),
            FlpEventPayload::DWord(v) => out.extend_from_slice(&v.to_le_bytes()),
            FlpEventPayload::Data(bytes) => {
                let len_u32 =
                    u32::try_from(bytes.len()).map_err(|_| FlpError::DataChunkTooLarge {
                        declared: u32::MAX,
                        max_allowed: MAX_DATA_CHUNK_BYTES,
                    })?;
                encode_vlq(len_u32, &mut out);
                out.extend_from_slice(bytes);
            }
        }
    }
    Ok(out)
}

pub fn parse_flp_project(bytes: &[u8]) -> Result<FlpProject, FlpError> {
    let header = parse_flp_header(bytes)?;
    let data = &bytes[MIN_HEADER_LEN..];
    if data.len() != header.data_length as usize {
        return Err(FlpError::DataChunkLengthMismatch {
            declared: header.data_length,
            actual: data.len(),
        });
    }
    let events = parse_flp_events(data)?;
    Ok(FlpProject { header, events })
}

pub fn encode_flp_project(
    format: FlpFormat,
    channel_count: u16,
    ppq: u16,
    events: &[FlpEvent],
) -> Result<Vec<u8>, FlpError> {
    let payload = encode_flp_events(events)?;
    let data_length = u32::try_from(payload.len()).map_err(|_| FlpError::DataChunkTooLarge {
        declared: u32::MAX,
        max_allowed: MAX_DATA_CHUNK_BYTES,
    })?;
    let header = FlpHeader {
        format,
        channel_count,
        ppq,
        data_length,
    };
    let encoded_header = encode_flp_header(&header)?;
    let mut out = Vec::with_capacity(MIN_HEADER_LEN + payload.len());
    out.extend_from_slice(&encoded_header);
    out.extend_from_slice(&payload);
    Ok(out)
}

pub fn summarize_events(events: &[FlpEvent]) -> FlpEventStats {
    let mut byte_count = 0usize;
    let mut word_count = 0usize;
    let mut dword_count = 0usize;
    let mut text_count = 0usize;
    let mut id_histogram = BTreeMap::new();
    let mut distinct_ids = BTreeSet::new();
    for event in events {
        match event.kind() {
            FlpEventKind::Byte => byte_count += 1,
            FlpEventKind::Word => word_count += 1,
            FlpEventKind::DWord => dword_count += 1,
            FlpEventKind::Text => text_count += 1,
        }
        *id_histogram.entry(event.id).or_insert(0) += 1;
        distinct_ids.insert(event.id);
    }
    FlpEventStats {
        total_events: events.len(),
        byte_count,
        word_count,
        dword_count,
        text_count,
        id_histogram,
        distinct_ids,
    }
}

pub fn extract_ppq_spec(header: &FlpHeader) -> Result<FlpPpqSpec, FlpError> {
    FlpPpqSpec::parse(header.ppq)
}

fn validate_ppq(ppq: u16) -> Result<(), FlpError> {
    if ppq < MIN_PPQ || ppq > MAX_PPQ {
        return Err(FlpError::InvalidPpq {
            ppq,
            min: MIN_PPQ,
            max: MAX_PPQ,
        });
    }
    Ok(())
}

fn trim_trailing_nul(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    &bytes[..end]
}

fn abs_diff_u16(a: u16, b: u16) -> u16 {
    a.abs_diff(b)
}

#[cfg(test)]
mod tests;
