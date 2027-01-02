use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_VLQ_BYTES: usize = 4;
const MAX_VLQ_VALUE: u32 = 0x0FFF_FFFF;
const HEADER_CHUNK_ID: [u8; 4] = *b"MThd";
const TRACK_CHUNK_ID: [u8; 4] = *b"MTrk";
const HEADER_DATA_LEN: u32 = 6;
const MAX_TEMPO_MICROS: u32 = 16_777_215;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfSpecError {
    UnexpectedEof {
        context: &'static str,
        offset: usize,
    },
    InvalidChunkId {
        expected: [u8; 4],
        actual: [u8; 4],
        offset: usize,
    },
    InvalidHeaderLength {
        length: u32,
    },
    UnsupportedFormat {
        format: u16,
    },
    InvalidTrackCountForFormat0 {
        tracks: u16,
    },
    ZeroTrackCount,
    InvalidDivision {
        raw: u16,
    },
    VlqOverflow {
        offset: usize,
    },
    VlqTooLong {
        offset: usize,
        bytes: usize,
    },
    MissingRunningStatus {
        offset: usize,
        data_byte: u8,
    },
    InvalidDataByte {
        offset: usize,
        byte: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    TruncatedMetaEvent {
        offset: usize,
        meta_type: u8,
        declared_len: usize,
        remaining: usize,
    },
    TruncatedSysexEvent {
        offset: usize,
        declared_len: usize,
        remaining: usize,
    },
    MissingEndOfTrack {
        track_index: usize,
    },
    EventsAfterEndOfTrack {
        track_index: usize,
        offset: usize,
    },
    MultipleEndOfTrack {
        track_index: usize,
        offset: usize,
    },
    TempoOutOfRange {
        micros_per_quarter: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator_power: u8,
    },
    InvalidKeySignature {
        sharps_flats: i8,
        mode: u8,
    },
    InvalidMetaLength {
        meta_type: u8,
        expected: usize,
        actual: usize,
    },
    InvalidChannelPrefix {
        channel: u8,
    },
    TrackLengthMismatch {
        declared: usize,
        actual: usize,
    },
    TrackCountMismatch {
        declared: usize,
        actual: usize,
    },
    AbsoluteTickOverflow {
        track_index: usize,
    },
    UnsupportedStatusByte {
        offset: usize,
        status: u8,
    },
    VlqEncodeOverflow {
        value: u32,
    },
}

impl fmt::Display for SmfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof { context, offset } => {
                write!(f, "在偏移 {} 处读取{}时遇到意外文件结束", offset, context)
            }
            Self::InvalidChunkId {
                expected,
                actual,
                offset,
            } => write!(
                f,
                "在偏移 {} 处块标识无效，期望 {:?}，实际 {:?}",
                offset, expected, actual
            ),
            Self::InvalidHeaderLength { length } => {
                write!(f, "文件头长度无效，期望 6 字节，实际 {} 字节", length)
            }
            Self::UnsupportedFormat { format } => {
                write!(f, "不支持的标准 MIDI 文件格式 {}", format)
            }
            Self::InvalidTrackCountForFormat0 { tracks } => {
                write!(f, "格式 0 文件轨道数必须为 1，实际为 {}", tracks)
            }
            Self::ZeroTrackCount => write!(f, "标准 MIDI 文件轨道数不能为 0"),
            Self::InvalidDivision { raw } => {
                write!(f, "时间分度字段无效，原始值 0x{:04X}", raw)
            }
            Self::VlqOverflow { offset } => {
                write!(f, "在偏移 {} 处变长数量超过 28 位上限", offset)
            }
            Self::VlqTooLong { offset, bytes } => {
                write!(
                    f,
                    "在偏移 {} 处变长数量超过 4 字节上限，已读取 {} 字节",
                    offset, bytes
                )
            }
            Self::MissingRunningStatus { offset, data_byte } => write!(
                f,
                "在偏移 {} 处遇到数据字节 0x{:02X}，但当前无有效运行状态",
                offset, data_byte
            ),
            Self::InvalidDataByte { offset, byte } => write!(
                f,
                "在偏移 {} 处数据字节 0x{:02X} 非法，最高位必须为 0",
                offset, byte
            ),
            Self::InvalidChannel { channel } => {
                write!(f, "通道号 {} 超出合法范围 0..=15", channel)
            }
            Self::TruncatedMetaEvent {
                offset,
                meta_type,
                declared_len,
                remaining,
            } => write!(
                f,
                "在偏移 {} 处元事件 0x{:02X} 数据被截断，声明长度 {}，剩余 {}",
                offset, meta_type, declared_len, remaining
            ),
            Self::TruncatedSysexEvent {
                offset,
                declared_len,
                remaining,
            } => write!(
                f,
                "在偏移 {} 处系统独占事件数据被截断，声明长度 {}，剩余 {}",
                offset, declared_len, remaining
            ),
            Self::MissingEndOfTrack { track_index } => {
                write!(f, "轨道 {} 缺少轨道结束元事件", track_index)
            }
            Self::EventsAfterEndOfTrack {
                track_index,
                offset,
            } => write!(
                f,
                "轨道 {} 在偏移 {} 处存在轨道结束元事件之后的残留事件",
                track_index, offset
            ),
            Self::MultipleEndOfTrack {
                track_index,
                offset,
            } => write!(
                f,
                "轨道 {} 在偏移 {} 处出现重复的轨道结束元事件",
                track_index, offset
            ),
            Self::TempoOutOfRange { micros_per_quarter } => write!(
                f,
                "速度元事件值 {} 超出合法范围 1..=16777215 微秒每拍",
                micros_per_quarter
            ),
            Self::InvalidTimeSignature {
                numerator,
                denominator_power,
            } => write!(
                f,
                "拍号元事件无效，分子 {}，分母幂 {}",
                numerator, denominator_power
            ),
            Self::InvalidKeySignature { sharps_flats, mode } => write!(
                f,
                "调号元事件无效，升降号数 {}，调式 {}",
                sharps_flats, mode
            ),
            Self::InvalidMetaLength {
                meta_type,
                expected,
                actual,
            } => write!(
                f,
                "元事件 0x{:02X} 长度无效，期望 {} 字节，实际 {} 字节",
                meta_type, expected, actual
            ),
            Self::InvalidChannelPrefix { channel } => {
                write!(f, "通道前缀元事件通道号 {} 超出合法范围 0..=15", channel)
            }
            Self::TrackLengthMismatch { declared, actual } => write!(
                f,
                "轨道块长度不匹配，声明 {} 字节，实际可用 {} 字节",
                declared, actual
            ),
            Self::TrackCountMismatch { declared, actual } => {
                write!(
                    f,
                    "轨道数量不匹配，文件头声明 {}，实际解析 {}",
                    declared, actual
                )
            }
            Self::AbsoluteTickOverflow { track_index } => {
                write!(f, "轨道 {} 绝对时钟计数溢出", track_index)
            }
            Self::UnsupportedStatusByte { offset, status } => {
                write!(
                    f,
                    "在偏移 {} 处遇到不支持的状态字节 0x{:02X}",
                    offset, status
                )
            }
            Self::VlqEncodeOverflow { value } => {
                write!(f, "待编码变长数量 {} 超出 28 位上限", value)
            }
        }
    }
}

impl std::error::Error for SmfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmfFormat {
    Type0,
    Type1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmfDivision {
    TicksPerQuarter(u16),
    Smpte {
        frames_per_second: i8,
        ticks_per_frame: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: SmfFormat,
    pub track_count: u16,
    pub division: SmfDivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlqDecodeResult {
    pub value: u32,
    pub bytes_consumed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMessage {
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    PolyAftertouch {
        channel: u8,
        note: u8,
        pressure: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    ChannelAftertouch {
        channel: u8,
        pressure: u8,
    },
    PitchBend {
        channel: u8,
        value: i16,
    },
}

impl ChannelMessage {
    pub fn channel(self) -> u8 {
        match self {
            Self::NoteOff { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::PolyAftertouch { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelAftertouch { channel, .. }
            | Self::PitchBend { channel, .. } => channel,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaEvent {
    SequenceNumber(u16),
    Text(String),
    Copyright(String),
    TrackName(String),
    InstrumentName(String),
    Lyric(String),
    Marker(String),
    CuePoint(String),
    ChannelPrefix(u8),
    EndOfTrack,
    SetTempo {
        micros_per_quarter: u32,
    },
    SmpteOffset([u8; 5]),
    TimeSignature {
        numerator: u8,
        denominator_power: u8,
        clocks_per_click: u8,
        thirty_seconds_per_quarter: u8,
    },
    KeySignature {
        sharps_flats: i8,
        mode: u8,
    },
    SequencerSpecific(Vec<u8>),
    Unknown {
        meta_type: u8,
        data: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfEventKind {
    Channel(ChannelMessage),
    Meta(MetaEvent),
    Sysex { status: u8, data: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrackEvent {
    pub delta_ticks: u32,
    pub abs_tick: u64,
    pub used_running_status: bool,
    pub kind: SmfEventKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunningStatusState {
    active_status: Option<u8>,
}

impl RunningStatusState {
    pub fn new() -> Self {
        Self {
            active_status: None,
        }
    }

    pub fn active_status(self) -> Option<u8> {
        self.active_status
    }

    pub fn on_channel_status(&mut self, status: u8) {
        if (0x80..=0xEF).contains(&status) {
            self.active_status = Some(status);
        }
    }

    pub fn clear(&mut self) {
        self.active_status = None;
    }

    pub fn resolve_status(
        &self,
        first_byte: u8,
        offset: usize,
    ) -> Result<(u8, bool), SmfSpecError> {
        if first_byte >= 0x80 {
            Ok((first_byte, false))
        } else {
            match self.active_status {
                Some(status) => Ok((status, true)),
                None => Err(SmfSpecError::MissingRunningStatus {
                    offset,
                    data_byte: first_byte,
                }),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackValidationSummary {
    pub track_index: usize,
    pub event_count: usize,
    pub running_status_hits: usize,
    pub total_ticks: u64,
    pub has_end_of_track: bool,
    pub tempo_changes: usize,
    pub time_signature_changes: usize,
    pub key_signature_changes: usize,
    pub active_notes_remaining: usize,
    pub channels_used: BTreeSet<u8>,
    pub meta_type_counts: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrack {
    pub events: Vec<SmfTrackEvent>,
    pub summary: TrackValidationSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfFile {
    pub header: SmfHeader,
    pub tracks: Vec<SmfTrack>,
}

pub fn decode_vlq(bytes: &[u8], start_offset: usize) -> Result<VlqDecodeResult, SmfSpecError> {
    let mut value: u32 = 0;
    let mut cursor = start_offset;
    for idx in 0..MAX_VLQ_BYTES {
        let byte = *bytes.get(cursor).ok_or(SmfSpecError::UnexpectedEof {
            context: "变长数量",
            offset: cursor,
        })?;
        cursor += 1;
        value = value.checked_shl(7).ok_or(SmfSpecError::VlqOverflow {
            offset: start_offset,
        })?;
        value |= u32::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok(VlqDecodeResult {
                value,
                bytes_consumed: idx + 1,
            });
        }
    }
    Err(SmfSpecError::VlqTooLong {
        offset: start_offset,
        bytes: MAX_VLQ_BYTES,
    })
}

pub fn encode_vlq(value: u32) -> Result<Vec<u8>, SmfSpecError> {
    if value > MAX_VLQ_VALUE {
        return Err(SmfSpecError::VlqEncodeOverflow { value });
    }
    let mut buf = [0_u8; MAX_VLQ_BYTES];
    let mut len = 1_usize;
    let mut remaining = value;
    buf[0] = (remaining & 0x7F) as u8;
    remaining >>= 7;
    while remaining > 0 {
        buf[len] = ((remaining & 0x7F) as u8) | 0x80;
        remaining >>= 7;
        len += 1;
    }
    let mut out = Vec::with_capacity(len);
    for idx in (0..len).rev() {
        out.push(buf[idx]);
    }
    Ok(out)
}

fn read_u16_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u16, SmfSpecError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(SmfSpecError::UnexpectedEof { context, offset })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u32, SmfSpecError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(SmfSpecError::UnexpectedEof { context, offset })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_chunk_id(
    bytes: &[u8],
    offset: usize,
    expected: [u8; 4],
    context: &'static str,
) -> Result<(), SmfSpecError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(SmfSpecError::UnexpectedEof { context, offset })?;
    let actual = [slice[0], slice[1], slice[2], slice[3]];
    if actual != expected {
        return Err(SmfSpecError::InvalidChunkId {
            expected,
            actual,
            offset,
        });
    }
    Ok(())
}

fn read_data_byte(bytes: &[u8], offset: usize) -> Result<u8, SmfSpecError> {
    let byte = *bytes.get(offset).ok_or(SmfSpecError::UnexpectedEof {
        context: "消息数据字节",
        offset,
    })?;
    if byte >= 0x80 {
        return Err(SmfSpecError::InvalidDataByte { offset, byte });
    }
    Ok(byte)
}

pub fn parse_header(bytes: &[u8]) -> Result<(SmfHeader, usize), SmfSpecError> {
    read_chunk_id(bytes, 0, HEADER_CHUNK_ID, "文件头标识")?;
    let length = read_u32_be(bytes, 4, "文件头长度")?;
    if length != HEADER_DATA_LEN {
        return Err(SmfSpecError::InvalidHeaderLength { length });
    }
    let raw_format = read_u16_be(bytes, 8, "文件格式")?;
    let format = match raw_format {
        0 => SmfFormat::Type0,
        1 => SmfFormat::Type1,
        other => return Err(SmfSpecError::UnsupportedFormat { format: other }),
    };
    let track_count = read_u16_be(bytes, 10, "轨道数")?;
    if track_count == 0 {
        return Err(SmfSpecError::ZeroTrackCount);
    }
    if format == SmfFormat::Type0 && track_count != 1 {
        return Err(SmfSpecError::InvalidTrackCountForFormat0 {
            tracks: track_count,
        });
    }
    let raw_division = read_u16_be(bytes, 12, "时间分度")?;
    let division = if (raw_division & 0x8000) == 0 {
        if raw_division == 0 {
            return Err(SmfSpecError::InvalidDivision { raw: raw_division });
        }
        SmfDivision::TicksPerQuarter(raw_division)
    } else {
        let frames_per_second = ((raw_division >> 8) as u8) as i8;
        let ticks_per_frame = (raw_division & 0x00FF) as u8;
        let valid_fps = matches!(frames_per_second, -24 | -25 | -29 | -30);
        if !valid_fps || ticks_per_frame == 0 {
            return Err(SmfSpecError::InvalidDivision { raw: raw_division });
        }
        SmfDivision::Smpte {
            frames_per_second,
            ticks_per_frame,
        }
    };
    Ok((
        SmfHeader {
            format,
            track_count,
            division,
        },
        14,
    ))
}

fn parse_meta_event(meta_type: u8, data: &[u8]) -> Result<MetaEvent, SmfSpecError> {
    match meta_type {
        0x00 => {
            if data.len() != 2 {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 2,
                    actual: data.len(),
                });
            }
            Ok(MetaEvent::SequenceNumber(u16::from_be_bytes([
                data[0], data[1],
            ])))
        }
        0x01 => Ok(MetaEvent::Text(String::from_utf8_lossy(data).into_owned())),
        0x02 => Ok(MetaEvent::Copyright(
            String::from_utf8_lossy(data).into_owned(),
        )),
        0x03 => Ok(MetaEvent::TrackName(
            String::from_utf8_lossy(data).into_owned(),
        )),
        0x04 => Ok(MetaEvent::InstrumentName(
            String::from_utf8_lossy(data).into_owned(),
        )),
        0x05 => Ok(MetaEvent::Lyric(String::from_utf8_lossy(data).into_owned())),
        0x06 => Ok(MetaEvent::Marker(
            String::from_utf8_lossy(data).into_owned(),
        )),
        0x07 => Ok(MetaEvent::CuePoint(
            String::from_utf8_lossy(data).into_owned(),
        )),
        0x20 => {
            if data.len() != 1 {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 1,
                    actual: data.len(),
                });
            }
            let channel = data[0];
            if channel > 15 {
                return Err(SmfSpecError::InvalidChannelPrefix { channel });
            }
            Ok(MetaEvent::ChannelPrefix(channel))
        }
        0x2F => {
            if !data.is_empty() {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 0,
                    actual: data.len(),
                });
            }
            Ok(MetaEvent::EndOfTrack)
        }
        0x51 => {
            if data.len() != 3 {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 3,
                    actual: data.len(),
                });
            }
            let micros_per_quarter =
                (u32::from(data[0]) << 16) | (u32::from(data[1]) << 8) | u32::from(data[2]);
            if micros_per_quarter == 0 || micros_per_quarter > MAX_TEMPO_MICROS {
                return Err(SmfSpecError::TempoOutOfRange { micros_per_quarter });
            }
            Ok(MetaEvent::SetTempo { micros_per_quarter })
        }
        0x54 => {
            if data.len() != 5 {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 5,
                    actual: data.len(),
                });
            }
            Ok(MetaEvent::SmpteOffset([
                data[0], data[1], data[2], data[3], data[4],
            ]))
        }
        0x58 => {
            if data.len() != 4 {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 4,
                    actual: data.len(),
                });
            }
            let numerator = data[0];
            let denominator_power = data[1];
            if numerator == 0 || denominator_power > 6 {
                return Err(SmfSpecError::InvalidTimeSignature {
                    numerator,
                    denominator_power,
                });
            }
            Ok(MetaEvent::TimeSignature {
                numerator,
                denominator_power,
                clocks_per_click: data[2],
                thirty_seconds_per_quarter: data[3],
            })
        }
        0x59 => {
            if data.len() != 2 {
                return Err(SmfSpecError::InvalidMetaLength {
                    meta_type,
                    expected: 2,
                    actual: data.len(),
                });
            }
            let sharps_flats = data[0] as i8;
            let mode = data[1];
            if !(-7..=7).contains(&sharps_flats) || mode > 1 {
                return Err(SmfSpecError::InvalidKeySignature { sharps_flats, mode });
            }
            Ok(MetaEvent::KeySignature { sharps_flats, mode })
        }
        0x7F => Ok(MetaEvent::SequencerSpecific(data.to_vec())),
        other => Ok(MetaEvent::Unknown {
            meta_type: other,
            data: data.to_vec(),
        }),
    }
}

fn parse_channel_message(
    status: u8,
    payload: &[u8],
    offset: usize,
) -> Result<(ChannelMessage, usize), SmfSpecError> {
    let kind = status & 0xF0;
    let channel = status & 0x0F;
    if channel > 15 {
        return Err(SmfSpecError::InvalidChannel { channel });
    }
    match kind {
        0x80 => {
            let note = read_data_byte(payload, offset)?;
            let velocity = read_data_byte(payload, offset + 1)?;
            Ok((
                ChannelMessage::NoteOff {
                    channel,
                    note,
                    velocity,
                },
                2,
            ))
        }
        0x90 => {
            let note = read_data_byte(payload, offset)?;
            let velocity = read_data_byte(payload, offset + 1)?;
            Ok((
                ChannelMessage::NoteOn {
                    channel,
                    note,
                    velocity,
                },
                2,
            ))
        }
        0xA0 => {
            let note = read_data_byte(payload, offset)?;
            let pressure = read_data_byte(payload, offset + 1)?;
            Ok((
                ChannelMessage::PolyAftertouch {
                    channel,
                    note,
                    pressure,
                },
                2,
            ))
        }
        0xB0 => {
            let controller = read_data_byte(payload, offset)?;
            let value = read_data_byte(payload, offset + 1)?;
            Ok((
                ChannelMessage::ControlChange {
                    channel,
                    controller,
                    value,
                },
                2,
            ))
        }
        0xC0 => {
            let program = read_data_byte(payload, offset)?;
            Ok((ChannelMessage::ProgramChange { channel, program }, 1))
        }
        0xD0 => {
            let pressure = read_data_byte(payload, offset)?;
            Ok((ChannelMessage::ChannelAftertouch { channel, pressure }, 1))
        }
        0xE0 => {
            let lsb = read_data_byte(payload, offset)?;
            let msb = read_data_byte(payload, offset + 1)?;
            let raw = (u16::from(msb) << 7) | u16::from(lsb);
            let value = (raw as i16) - 8192;
            Ok((ChannelMessage::PitchBend { channel, value }, 2))
        }
        _ => Err(SmfSpecError::UnsupportedStatusByte { offset, status }),
    }
}

pub fn parse_track_chunk(
    bytes: &[u8],
    chunk_offset: usize,
    track_index: usize,
) -> Result<(SmfTrack, usize), SmfSpecError> {
    read_chunk_id(bytes, chunk_offset, TRACK_CHUNK_ID, "轨道块标识")?;
    let declared_len = read_u32_be(bytes, chunk_offset + 4, "轨道块长度")? as usize;
    let payload_start = chunk_offset + 8;
    let payload_end =
        payload_start
            .checked_add(declared_len)
            .ok_or(SmfSpecError::TrackLengthMismatch {
                declared: declared_len,
                actual: bytes.len().saturating_sub(payload_start),
            })?;
    let payload =
        bytes
            .get(payload_start..payload_end)
            .ok_or(SmfSpecError::TrackLengthMismatch {
                declared: declared_len,
                actual: bytes.len().saturating_sub(payload_start),
            })?;

    let mut cursor = 0_usize;
    let mut abs_tick = 0_u64;
    let mut running = RunningStatusState::new();
    let mut events = Vec::new();
    let mut channels_used = BTreeSet::new();
    let mut meta_type_counts = BTreeMap::new();
    let mut active_notes: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut running_status_hits = 0_usize;
    let mut has_end_of_track = false;
    let mut tempo_changes = 0_usize;
    let mut time_signature_changes = 0_usize;
    let mut key_signature_changes = 0_usize;

    while cursor < payload.len() {
        if has_end_of_track {
            return Err(SmfSpecError::EventsAfterEndOfTrack {
                track_index,
                offset: payload_start + cursor,
            });
        }
        let delta = decode_vlq(payload, cursor)?;
        cursor += delta.bytes_consumed;
        abs_tick = abs_tick
            .checked_add(u64::from(delta.value))
            .ok_or(SmfSpecError::AbsoluteTickOverflow { track_index })?;

        let first_byte = *payload.get(cursor).ok_or(SmfSpecError::UnexpectedEof {
            context: "轨道事件状态字节",
            offset: payload_start + cursor,
        })?;
        let (status, used_running_status) =
            running.resolve_status(first_byte, payload_start + cursor)?;
        if !used_running_status {
            cursor += 1;
        } else {
            running_status_hits += 1;
        }

        let kind = match status {
            0x80..=0xEF => {
                running.on_channel_status(status);
                let (msg, consumed) = parse_channel_message(status, payload, cursor)?;
                cursor += consumed;
                channels_used.insert(msg.channel());
                match msg {
                    ChannelMessage::NoteOn {
                        channel,
                        note,
                        velocity,
                    } if velocity > 0 => {
                        let count = active_notes.entry((channel, note)).or_insert(0);
                        *count += 1;
                    }
                    ChannelMessage::NoteOn { channel, note, .. }
                    | ChannelMessage::NoteOff { channel, note, .. } => {
                        if let Some(count) = active_notes.get_mut(&(channel, note)) {
                            if *count > 1 {
                                *count -= 1;
                            } else {
                                active_notes.remove(&(channel, note));
                            }
                        }
                    }
                    _ => {}
                }
                SmfEventKind::Channel(msg)
            }
            0xFF => {
                running.clear();
                let meta_type = *payload.get(cursor).ok_or(SmfSpecError::UnexpectedEof {
                    context: "元事件类型字节",
                    offset: payload_start + cursor,
                })?;
                cursor += 1;
                let meta_len = decode_vlq(payload, cursor)?;
                cursor += meta_len.bytes_consumed;
                let data_len = meta_len.value as usize;
                let remaining = payload.len().saturating_sub(cursor);
                if data_len > remaining {
                    return Err(SmfSpecError::TruncatedMetaEvent {
                        offset: payload_start + cursor,
                        meta_type,
                        declared_len: data_len,
                        remaining,
                    });
                }
                let data = &payload[cursor..cursor + data_len];
                cursor += data_len;
                let meta_event = parse_meta_event(meta_type, data)?;
                let count = meta_type_counts.entry(meta_type).or_insert(0);
                *count += 1;
                match meta_event {
                    MetaEvent::EndOfTrack => {
                        if has_end_of_track {
                            return Err(SmfSpecError::MultipleEndOfTrack {
                                track_index,
                                offset: payload_start + cursor,
                            });
                        }
                        has_end_of_track = true;
                    }
                    MetaEvent::SetTempo { .. } => tempo_changes += 1,
                    MetaEvent::TimeSignature { .. } => time_signature_changes += 1,
                    MetaEvent::KeySignature { .. } => key_signature_changes += 1,
                    _ => {}
                }
                SmfEventKind::Meta(meta_event)
            }
            0xF0 | 0xF7 => {
                running.clear();
                let sysex_len = decode_vlq(payload, cursor)?;
                cursor += sysex_len.bytes_consumed;
                let data_len = sysex_len.value as usize;
                let remaining = payload.len().saturating_sub(cursor);
                if data_len > remaining {
                    return Err(SmfSpecError::TruncatedSysexEvent {
                        offset: payload_start + cursor,
                        declared_len: data_len,
                        remaining,
                    });
                }
                let data = payload[cursor..cursor + data_len].to_vec();
                cursor += data_len;
                SmfEventKind::Sysex { status, data }
            }
            other => {
                return Err(SmfSpecError::UnsupportedStatusByte {
                    offset: payload_start + cursor,
                    status: other,
                });
            }
        };

        events.push(SmfTrackEvent {
            delta_ticks: delta.value,
            abs_tick,
            used_running_status,
            kind,
        });
    }

    if !has_end_of_track {
        return Err(SmfSpecError::MissingEndOfTrack { track_index });
    }

    let active_notes_remaining = active_notes.values().copied().sum();
    let summary = TrackValidationSummary {
        track_index,
        event_count: events.len(),
        running_status_hits,
        total_ticks: abs_tick,
        has_end_of_track,
        tempo_changes,
        time_signature_changes,
        key_signature_changes,
        active_notes_remaining,
        channels_used,
        meta_type_counts,
    };

    Ok((SmfTrack { events, summary }, payload_end))
}

pub fn validate_track_meta_order(track: &SmfTrack) -> Result<(), SmfSpecError> {
    let mut eot_index: Option<usize> = None;
    for (idx, event) in track.events.iter().enumerate() {
        if matches!(event.kind, SmfEventKind::Meta(MetaEvent::EndOfTrack)) {
            if eot_index.is_some() {
                return Err(SmfSpecError::MultipleEndOfTrack {
                    track_index: track.summary.track_index,
                    offset: idx,
                });
            }
            eot_index = Some(idx);
        }
    }
    match eot_index {
        None => Err(SmfSpecError::MissingEndOfTrack {
            track_index: track.summary.track_index,
        }),
        Some(idx) if idx + 1 != track.events.len() => Err(SmfSpecError::EventsAfterEndOfTrack {
            track_index: track.summary.track_index,
            offset: idx + 1,
        }),
        Some(_) => Ok(()),
    }
}

pub fn parse_smf(bytes: &[u8]) -> Result<SmfFile, SmfSpecError> {
    let (header, mut cursor) = parse_header(bytes)?;
    let expected_tracks = usize::from(header.track_count);
    let mut tracks = Vec::with_capacity(expected_tracks);
    for track_index in 0..expected_tracks {
        if cursor >= bytes.len() {
            return Err(SmfSpecError::TrackCountMismatch {
                declared: expected_tracks,
                actual: track_index,
            });
        }
        let (track, next_cursor) = parse_track_chunk(bytes, cursor, track_index)?;
        validate_track_meta_order(&track)?;
        tracks.push(track);
        cursor = next_cursor;
    }
    if tracks.len() != expected_tracks {
        return Err(SmfSpecError::TrackCountMismatch {
            declared: expected_tracks,
            actual: tracks.len(),
        });
    }
    Ok(SmfFile { header, tracks })
}

#[cfg(test)]
mod tests;
