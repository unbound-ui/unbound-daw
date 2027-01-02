use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SMF_HEADER_MAGIC: [u8; 4] = *b"MThd";
const SMF_TRACK_MAGIC: [u8; 4] = *b"MTrk";
const SMF_HEADER_LENGTH: u32 = 6;
const VLQ_MAX_VALUE: u32 = 0x0FFF_FFFF;
const VLQ_MAX_BYTES: usize = 4;
const DEFAULT_TEMPO_US_PER_QUARTER: u32 = 500_000;
const MIDI_CHANNEL_COUNT: u8 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfError {
    HeaderTooShort {
        actual: usize,
    },
    InvalidHeaderMagic {
        found: [u8; 4],
    },
    InvalidHeaderLength {
        length: u32,
    },
    UnsupportedFormat {
        format: u16,
    },
    ZeroDivision,
    ZeroTracks,
    TrackCountMismatch {
        declared: u16,
        parsed: usize,
    },
    TruncatedTrackHeader {
        track_index: usize,
        offset: usize,
    },
    InvalidTrackMagic {
        track_index: usize,
        offset: usize,
        found: [u8; 4],
    },
    TruncatedTrackData {
        track_index: usize,
        declared: usize,
        available: usize,
    },
    UnexpectedEof {
        track_index: usize,
        offset: usize,
        needed: &'static str,
    },
    VlqOverflow {
        track_index: usize,
        offset: usize,
    },
    VlqValueOutOfRange {
        value: u32,
    },
    InvalidRunningStatus {
        track_index: usize,
        offset: usize,
        data_byte: u8,
    },
    InvalidStatusByte {
        track_index: usize,
        offset: usize,
        status: u8,
    },
    InvalidMetaLength {
        track_index: usize,
        offset: usize,
        meta_type: u8,
        length: usize,
    },
    MissingEndOfTrack {
        track_index: usize,
        offset: usize,
    },
    Format2NotSupported,
    InvalidChannel {
        channel: u8,
    },
    InvalidDataByte {
        value: u8,
        field: &'static str,
    },
    InvalidTempo {
        microseconds_per_quarter: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator_power: u8,
    },
    InvalidKeySignature {
        sharps_flats: i8,
        minor: u8,
    },
    TooManyTracks {
        count: usize,
    },
    TooManyEvents {
        limit: usize,
        actual: usize,
    },
    TrackLengthOverflow {
        track_index: usize,
    },
    DivisionFormatMismatch,
    EmptyInput,
}

impl fmt::Display for SmfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTooShort { actual } => {
                write!(
                    f,
                    "标准 MIDI 文件头长度不足，实际仅 {} 字节，至少需要 14 字节",
                    actual
                )
            }
            Self::InvalidHeaderMagic { found } => {
                write!(f, "无效的文件头魔数，期望 MThd，实际为 {:02X?}", found)
            }
            Self::InvalidHeaderLength { length } => {
                write!(
                    f,
                    "无效的文件头数据长度 {}，标准格式要求不少于 6 字节",
                    length
                )
            }
            Self::UnsupportedFormat { format } => {
                write!(f, "不支持的标准 MIDI 文件格式编号 {}", format)
            }
            Self::ZeroDivision => write!(f, "时间精度分频值不能为零"),
            Self::ZeroTracks => write!(f, "文件头声明的音轨数量不能为零"),
            Self::TrackCountMismatch { declared, parsed } => {
                write!(
                    f,
                    "音轨数量不匹配，文件头声明 {} 条，实际解析 {} 条",
                    declared, parsed
                )
            }
            Self::TruncatedTrackHeader {
                track_index,
                offset,
            } => {
                write!(
                    f,
                    "第 {} 条音轨块头在字节偏移 {} 处被截断",
                    track_index, offset
                )
            }
            Self::InvalidTrackMagic {
                track_index,
                offset,
                found,
            } => {
                write!(
                    f,
                    "第 {} 条音轨在偏移 {} 处魔数无效，期望 MTrk，实际 {:02X?}",
                    track_index, offset, found
                )
            }
            Self::TruncatedTrackData {
                track_index,
                declared,
                available,
            } => {
                write!(
                    f,
                    "第 {} 条音轨数据被截断，声明 {} 字节，实际仅剩 {} 字节",
                    track_index, declared, available
                )
            }
            Self::UnexpectedEof {
                track_index,
                offset,
                needed,
            } => {
                write!(
                    f,
                    "第 {} 条音轨在偏移 {} 处意外结束，缺少 {}",
                    track_index, offset, needed
                )
            }
            Self::VlqOverflow {
                track_index,
                offset,
            } => {
                write!(
                    f,
                    "第 {} 条音轨在偏移 {} 处变长编码溢出，超过 4 字节上限",
                    track_index, offset
                )
            }
            Self::VlqValueOutOfRange { value } => {
                write!(
                    f,
                    "变长编码数值 {} 超出 28 位无符号上限 {}",
                    value, VLQ_MAX_VALUE
                )
            }
            Self::InvalidRunningStatus {
                track_index,
                offset,
                data_byte,
            } => {
                write!(
                    f,
                    "第 {} 条音轨在偏移 {} 处遇到数据字节 0x{:02X}，但无有效运行状态可沿用",
                    track_index, offset, data_byte
                )
            }
            Self::InvalidStatusByte {
                track_index,
                offset,
                status,
            } => {
                write!(
                    f,
                    "第 {} 条音轨在偏移 {} 处遇到无效状态字节 0x{:02X}",
                    track_index, offset, status
                )
            }
            Self::InvalidMetaLength {
                track_index,
                offset,
                meta_type,
                length,
            } => {
                write!(
                    f,
                    "第 {} 条音轨偏移 {} 处元事件 0x{:02X} 载荷长度 {} 非法",
                    track_index, offset, meta_type, length
                )
            }
            Self::MissingEndOfTrack {
                track_index,
                offset,
            } => {
                write!(
                    f,
                    "第 {} 条音轨在偏移 {} 处结束，但缺少音轨结束元事件",
                    track_index, offset
                )
            }
            Self::Format2NotSupported => {
                write!(f, "暂不支持将 Format 2 异步多序列文件拆分为 Format 1")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号 {} 越界，有效范围为 0 至 15", channel)
            }
            Self::InvalidDataByte { value, field } => {
                write!(
                    f,
                    "字段 {} 的数据字节 0x{:02X} 超出 7 位有效范围",
                    field, value
                )
            }
            Self::InvalidTempo {
                microseconds_per_quarter,
            } => {
                write!(
                    f,
                    "速度值 {} 微秒每四分音符非法，必须大于零且不超过 24 位上限",
                    microseconds_per_quarter
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator_power,
            } => {
                write!(
                    f,
                    "拍号参数非法，分子为 {}，分母指数为 {}",
                    numerator, denominator_power
                )
            }
            Self::InvalidKeySignature {
                sharps_flats,
                minor,
            } => {
                write!(
                    f,
                    "调号参数非法，升降号数为 {}，大小调标志为 {}",
                    sharps_flats, minor
                )
            }
            Self::TooManyTracks { count } => {
                write!(f, "输出音轨总数 {} 超过 16 位上限 65535", count)
            }
            Self::TooManyEvents { limit, actual } => {
                write!(f, "解析事件总数 {} 超过安全上限 {}", actual, limit)
            }
            Self::TrackLengthOverflow { track_index } => {
                write!(f, "第 {} 条音轨编码字节长度超过 32 位上限", track_index)
            }
            Self::DivisionFormatMismatch => write!(f, "时间分频类型参数与当前模式不匹配"),
            Self::EmptyInput => write!(f, "输入 MIDI 字节流为空"),
        }
    }
}

impl std::error::Error for SmfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmfFormat {
    Format0,
    Format1,
    Format2,
}

impl SmfFormat {
    pub fn from_u16(value: u16) -> Result<Self, SmfError> {
        match value {
            0 => Ok(Self::Format0),
            1 => Ok(Self::Format1),
            2 => Ok(Self::Format2),
            other => Err(SmfError::UnsupportedFormat { format: other }),
        }
    }

    pub fn as_u16(self) -> u16 {
        match self {
            Self::Format0 => 0,
            Self::Format1 => 1,
            Self::Format2 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeDivision {
    TicksPerQuarter(u16),
    Smpte { fps: i8, ticks_per_frame: u8 },
}

impl TimeDivision {
    pub fn from_u16(raw: u16) -> Result<Self, SmfError> {
        if raw == 0 {
            return Err(SmfError::ZeroDivision);
        }
        if raw & 0x8000 == 0 {
            Ok(Self::TicksPerQuarter(raw))
        } else {
            let hi = ((raw >> 8) & 0xFF) as i8;
            let lo = (raw & 0xFF) as u8;
            if lo == 0 {
                return Err(SmfError::ZeroDivision);
            }
            Ok(Self::Smpte {
                fps: hi,
                ticks_per_frame: lo,
            })
        }
    }

    pub fn to_u16(self) -> Result<u16, SmfError> {
        match self {
            Self::TicksPerQuarter(tpq) => {
                if tpq == 0 || tpq & 0x8000 != 0 {
                    return Err(SmfError::DivisionFormatMismatch);
                }
                Ok(tpq)
            }
            Self::Smpte {
                fps,
                ticks_per_frame,
            } => {
                if fps >= 0 || ticks_per_frame == 0 {
                    return Err(SmfError::DivisionFormatMismatch);
                }
                Ok(((fps as u8 as u16) << 8) | (ticks_per_frame as u16))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: SmfFormat,
    pub track_count: u16,
    pub division: TimeDivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncationMode {
    Strict,
    LenientRecover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaBroadcastPolicy {
    ConductorOnly,
    BroadcastGlobalToAllTracks,
    BroadcastTempoAndMarkers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysExPlacement {
    ConductorTrack,
    DedicatedTrack,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    TruncatedTrackHeader,
    TruncatedTrackData,
    TrackCountMismatch,
    UnexpectedEof,
    VlqOverflow,
    InvalidRunningStatus,
    InvalidStatusByte,
    InvalidMetaPayload,
    MissingEndOfTrack,
    ExtraTrailingBytes,
    UnsupportedSysExEscape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseWarning {
    pub kind: WarningKind,
    pub track_index: usize,
    pub byte_offset: usize,
    pub tick: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitterConfig {
    pub truncation_mode: TruncationMode,
    pub meta_broadcast: MetaBroadcastPolicy,
    pub sysex_placement: SysExPlacement,
    pub normalize_note_on_zero: bool,
    pub assign_channel_track_names: bool,
    pub align_tracks_to_end_tick: bool,
    pub encode_running_status: bool,
    pub resplit_format1_channels: bool,
    pub max_events: usize,
    pub conductor_track_name: String,
}

impl Default for SplitterConfig {
    fn default() -> Self {
        Self {
            truncation_mode: TruncationMode::Strict,
            meta_broadcast: MetaBroadcastPolicy::ConductorOnly,
            sysex_placement: SysExPlacement::ConductorTrack,
            normalize_note_on_zero: false,
            assign_channel_track_names: true,
            align_tracks_to_end_tick: false,
            encode_running_status: true,
            resplit_format1_channels: true,
            max_events: 500_000,
            conductor_track_name: String::from("全局控制轨"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelMessage {
    NoteOff {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    NoteOn {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    PolyAftertouch {
        channel: u8,
        key: u8,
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
        value: u16,
    },
}

impl ChannelMessage {
    pub fn channel(&self) -> u8 {
        match self {
            Self::NoteOff { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::PolyAftertouch { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelAftertouch { channel, .. }
            | Self::PitchBend { channel, .. } => *channel,
        }
    }

    pub fn status_byte(&self) -> u8 {
        match self {
            Self::NoteOff { channel, .. } => 0x80 | (channel & 0x0F),
            Self::NoteOn { channel, .. } => 0x90 | (channel & 0x0F),
            Self::PolyAftertouch { channel, .. } => 0xA0 | (channel & 0x0F),
            Self::ControlChange { channel, .. } => 0xB0 | (channel & 0x0F),
            Self::ProgramChange { channel, .. } => 0xC0 | (channel & 0x0F),
            Self::ChannelAftertouch { channel, .. } => 0xD0 | (channel & 0x0F),
            Self::PitchBend { channel, .. } => 0xE0 | (channel & 0x0F),
        }
    }

    pub fn validate(&self) -> Result<(), SmfError> {
        let ch = self.channel();
        if ch >= MIDI_CHANNEL_COUNT {
            return Err(SmfError::InvalidChannel { channel: ch });
        }
        match self {
            Self::NoteOff { key, velocity, .. } | Self::NoteOn { key, velocity, .. } => {
                check_data_byte(*key, "音符编号")?;
                check_data_byte(*velocity, "力度值")?;
            }
            Self::PolyAftertouch { key, pressure, .. } => {
                check_data_byte(*key, "音符编号")?;
                check_data_byte(*pressure, "触后压力")?;
            }
            Self::ControlChange {
                controller, value, ..
            } => {
                check_data_byte(*controller, "控制器编号")?;
                check_data_byte(*value, "控制器取值")?;
            }
            Self::ProgramChange { program, .. } => {
                check_data_byte(*program, "音色编号")?;
            }
            Self::ChannelAftertouch { pressure, .. } => {
                check_data_byte(*pressure, "通道触后")?;
            }
            Self::PitchBend { value, .. } => {
                if *value > 0x3FFF {
                    return Err(SmfError::InvalidDataByte {
                        value: (*value >> 7) as u8,
                        field: "弯音值",
                    });
                }
            }
        }
        Ok(())
    }

    fn write_data_bytes(&self, out: &mut Vec<u8>) {
        match self {
            Self::NoteOff { key, velocity, .. } | Self::NoteOn { key, velocity, .. } => {
                out.push(*key & 0x7F);
                out.push(*velocity & 0x7F);
            }
            Self::PolyAftertouch { key, pressure, .. } => {
                out.push(*key & 0x7F);
                out.push(*pressure & 0x7F);
            }
            Self::ControlChange {
                controller, value, ..
            } => {
                out.push(*controller & 0x7F);
                out.push(*value & 0x7F);
            }
            Self::ProgramChange { program, .. } => {
                out.push(*program & 0x7F);
            }
            Self::ChannelAftertouch { pressure, .. } => {
                out.push(*pressure & 0x7F);
            }
            Self::PitchBend { value, .. } => {
                let clamped = (*value).min(0x3FFF);
                out.push((clamped & 0x7F) as u8);
                out.push(((clamped >> 7) & 0x7F) as u8);
            }
        }
    }
}

fn check_data_byte(value: u8, field: &'static str) -> Result<(), SmfError> {
    if value > 0x7F {
        Err(SmfError::InvalidDataByte { value, field })
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaEvent {
    SequenceNumber(u16),
    Text(Vec<u8>),
    Copyright(Vec<u8>),
    TrackName(Vec<u8>),
    InstrumentName(Vec<u8>),
    Lyric(Vec<u8>),
    Marker(Vec<u8>),
    CuePoint(Vec<u8>),
    ChannelPrefix(u8),
    MidiPort(u8),
    EndOfTrack,
    Tempo(u32),
    SmpteOffset {
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
        fractional: u8,
    },
    TimeSignature {
        numerator: u8,
        denominator_power: u8,
        clocks_per_click: u8,
        thirty_seconds_per_quarter: u8,
    },
    KeySignature {
        sharps_flats: i8,
        minor: u8,
    },
    SequencerSpecific(Vec<u8>),
    Unknown {
        meta_type: u8,
        data: Vec<u8>,
    },
}

impl MetaEvent {
    pub fn is_conductor_global(&self) -> bool {
        matches!(
            self,
            Self::SequenceNumber(_)
                | Self::Copyright(_)
                | Self::Tempo(_)
                | Self::SmpteOffset { .. }
                | Self::TimeSignature { .. }
                | Self::KeySignature { .. }
        )
    }

    pub fn is_tempo_or_marker(&self) -> bool {
        matches!(
            self,
            Self::Tempo(_)
                | Self::TimeSignature { .. }
                | Self::KeySignature { .. }
                | Self::Marker(_)
                | Self::CuePoint(_)
        )
    }

    pub fn is_end_of_track(&self) -> bool {
        matches!(self, Self::EndOfTrack)
    }

    pub fn tempo_bpm(&self) -> Option<f64> {
        match self {
            Self::Tempo(us) if *us > 0 => Some(60_000_000.0 / (*us as f64)),
            _ => None,
        }
    }

    pub fn time_signature_denominator(&self) -> Option<u32> {
        match self {
            Self::TimeSignature {
                denominator_power, ..
            } if *denominator_power < 31 => Some(1u32 << (*denominator_power as u32)),
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<(), SmfError> {
        match self {
            Self::Tempo(us) => {
                if *us == 0 || *us > 0x00FF_FFFF {
                    return Err(SmfError::InvalidTempo {
                        microseconds_per_quarter: *us,
                    });
                }
            }
            Self::TimeSignature {
                numerator,
                denominator_power,
                ..
            } => {
                if *numerator == 0 || *denominator_power > 7 {
                    return Err(SmfError::InvalidTimeSignature {
                        numerator: *numerator,
                        denominator_power: *denominator_power,
                    });
                }
            }
            Self::KeySignature {
                sharps_flats,
                minor,
            } => {
                if *sharps_flats < -7 || *sharps_flats > 7 || *minor > 1 {
                    return Err(SmfError::InvalidKeySignature {
                        sharps_flats: *sharps_flats,
                        minor: *minor,
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), SmfError> {
        self.validate()?;
        out.push(0xFF);
        match self {
            Self::SequenceNumber(n) => {
                out.push(0x00);
                out.push(2);
                out.extend_from_slice(&n.to_be_bytes());
            }
            Self::Text(bytes) => write_meta_blob(out, 0x01, bytes)?,
            Self::Copyright(bytes) => write_meta_blob(out, 0x02, bytes)?,
            Self::TrackName(bytes) => write_meta_blob(out, 0x03, bytes)?,
            Self::InstrumentName(bytes) => write_meta_blob(out, 0x04, bytes)?,
            Self::Lyric(bytes) => write_meta_blob(out, 0x05, bytes)?,
            Self::Marker(bytes) => write_meta_blob(out, 0x06, bytes)?,
            Self::CuePoint(bytes) => write_meta_blob(out, 0x07, bytes)?,
            Self::ChannelPrefix(ch) => {
                out.push(0x20);
                out.push(1);
                out.push(*ch);
            }
            Self::MidiPort(port) => {
                out.push(0x21);
                out.push(1);
                out.push(*port);
            }
            Self::EndOfTrack => {
                out.push(0x2F);
                out.push(0x00);
            }
            Self::Tempo(us) => {
                out.push(0x51);
                out.push(3);
                out.push(((*us >> 16) & 0xFF) as u8);
                out.push(((*us >> 8) & 0xFF) as u8);
                out.push((*us & 0xFF) as u8);
            }
            Self::SmpteOffset {
                hour,
                minute,
                second,
                frame,
                fractional,
            } => {
                out.push(0x54);
                out.push(5);
                out.push(*hour);
                out.push(*minute);
                out.push(*second);
                out.push(*frame);
                out.push(*fractional);
            }
            Self::TimeSignature {
                numerator,
                denominator_power,
                clocks_per_click,
                thirty_seconds_per_quarter,
            } => {
                out.push(0x58);
                out.push(4);
                out.push(*numerator);
                out.push(*denominator_power);
                out.push(*clocks_per_click);
                out.push(*thirty_seconds_per_quarter);
            }
            Self::KeySignature {
                sharps_flats,
                minor,
            } => {
                out.push(0x59);
                out.push(2);
                out.push(*sharps_flats as u8);
                out.push(*minor);
            }
            Self::SequencerSpecific(bytes) => write_meta_blob(out, 0x7F, bytes)?,
            Self::Unknown { meta_type, data } => write_meta_blob(out, *meta_type, data)?,
        }
        Ok(())
    }
}

fn write_meta_blob(out: &mut Vec<u8>, meta_type: u8, bytes: &[u8]) -> Result<(), SmfError> {
    let len = u32::try_from(bytes.len()).map_err(|_| SmfError::VlqValueOutOfRange {
        value: VLQ_MAX_VALUE.saturating_add(1),
    })?;
    out.push(meta_type);
    encode_vlq(len, out)?;
    out.extend_from_slice(bytes);
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackEventKind {
    Channel(ChannelMessage),
    Meta(MetaEvent),
    SysEx { escape: bool, data: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEvent {
    pub delta_ticks: u32,
    pub kind: TrackEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrack {
    pub events: Vec<TrackEvent>,
}

impl SmfTrack {
    pub fn total_ticks(&self) -> u64 {
        self.events
            .iter()
            .fold(0u64, |acc, ev| acc.saturating_add(ev.delta_ticks as u64))
    }

    pub fn track_name(&self) -> Option<String> {
        for ev in &self.events {
            if let TrackEventKind::Meta(MetaEvent::TrackName(bytes)) = &ev.kind {
                return Some(String::from_utf8_lossy(bytes).into_owned());
            }
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfFile {
    pub header: SmfHeader,
    pub tracks: Vec<SmfTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseReport {
    pub file: SmfFile,
    pub warnings: Vec<ParseWarning>,
    pub total_events: usize,
    pub running_status_reuses: usize,
    pub channels_seen: BTreeSet<u8>,
    pub tempo_changes: usize,
    pub time_signature_changes: usize,
    pub key_signature_changes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitResult {
    pub file: SmfFile,
    pub warnings: Vec<ParseWarning>,
    pub input_format: SmfFormat,
    pub output_track_count: usize,
    pub channel_tracks: BTreeMap<u8, usize>,
    pub channels_used: BTreeSet<u8>,
    pub conductor_event_count: usize,
    pub broadcasted_meta_count: usize,
    pub running_status_reuses: usize,
    pub running_status_compressed_bytes: usize,
    pub total_ticks: u64,
    pub initial_tempo_us_per_quarter: u32,
    pub encoded_fingerprint: u64,
}

#[derive(Debug, Clone)]
struct AbsEvent {
    tick: u64,
    order: usize,
    kind: TrackEventKind,
}

pub fn vlq_encoded_len(value: u32) -> Result<usize, SmfError> {
    if value > VLQ_MAX_VALUE {
        return Err(SmfError::VlqValueOutOfRange { value });
    }
    if value < 0x80 {
        Ok(1)
    } else if value < 0x4000 {
        Ok(2)
    } else if value < 0x0020_0000 {
        Ok(3)
    } else {
        Ok(4)
    }
}

pub fn encode_vlq(value: u32, out: &mut Vec<u8>) -> Result<usize, SmfError> {
    if value > VLQ_MAX_VALUE {
        return Err(SmfError::VlqValueOutOfRange { value });
    }
    let mut buf = [0u8; VLQ_MAX_BYTES];
    let mut count = 1usize;
    buf[0] = (value & 0x7F) as u8;
    let mut v = value >> 7;
    while v > 0 {
        buf[count] = ((v & 0x7F) as u8) | 0x80;
        count += 1;
        v >>= 7;
    }
    let mut idx = count;
    while idx > 0 {
        idx -= 1;
        out.push(buf[idx]);
    }
    Ok(count)
}

pub fn decode_vlq(
    input: &[u8],
    offset: usize,
    track_index: usize,
) -> Result<(u32, usize), SmfError> {
    let mut value: u32 = 0;
    let mut cursor = offset;
    let mut read_count = 0usize;
    loop {
        if cursor >= input.len() {
            return Err(SmfError::UnexpectedEof {
                track_index,
                offset: cursor,
                needed: "变长编码字节",
            });
        }
        let byte = input[cursor];
        cursor += 1;
        read_count += 1;
        if read_count > VLQ_MAX_BYTES {
            return Err(SmfError::VlqOverflow {
                track_index,
                offset: cursor.saturating_sub(1),
            });
        }
        value = (value << 7) | u32::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return Ok((value, cursor));
        }
        if read_count == VLQ_MAX_BYTES {
            return Err(SmfError::VlqOverflow {
                track_index,
                offset: cursor.saturating_sub(1),
            });
        }
    }
}

pub fn parse_smf_header(data: &[u8]) -> Result<(SmfHeader, usize), SmfError> {
    if data.is_empty() {
        return Err(SmfError::EmptyInput);
    }
    if data.len() < 14 {
        return Err(SmfError::HeaderTooShort { actual: data.len() });
    }
    let magic = [data[0], data[1], data[2], data[3]];
    if magic != SMF_HEADER_MAGIC {
        return Err(SmfError::InvalidHeaderMagic { found: magic });
    }
    let header_len = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    if header_len < SMF_HEADER_LENGTH {
        return Err(SmfError::InvalidHeaderLength { length: header_len });
    }
    let total_header = 8usize.saturating_add(header_len as usize);
    if data.len() < total_header {
        return Err(SmfError::HeaderTooShort { actual: data.len() });
    }
    let format = SmfFormat::from_u16(u16::from_be_bytes([data[8], data[9]]))?;
    let track_count = u16::from_be_bytes([data[10], data[11]]);
    if track_count == 0 {
        return Err(SmfError::ZeroTracks);
    }
    let division = TimeDivision::from_u16(u16::from_be_bytes([data[12], data[13]]))?;
    Ok((
        SmfHeader {
            format,
            track_count,
            division,
        },
        total_header,
    ))
}

pub fn parse_smf(data: &[u8], config: &SplitterConfig) -> Result<ParseReport, SmfError> {
    let (header, mut cursor) = parse_smf_header(data)?;
    let mut warnings = Vec::new();
    let mut tracks = Vec::with_capacity(header.track_count as usize);
    let mut total_events = 0usize;
    let mut running_status_reuses = 0usize;
    let mut channels_seen = BTreeSet::new();
    let mut tempo_changes = 0usize;
    let mut time_signature_changes = 0usize;
    let mut key_signature_changes = 0usize;

    for track_index in 0..(header.track_count as usize) {
        if cursor >= data.len() {
            if config.truncation_mode == TruncationMode::Strict {
                return Err(SmfError::TrackCountMismatch {
                    declared: header.track_count,
                    parsed: tracks.len(),
                });
            }
            warnings.push(ParseWarning {
                kind: WarningKind::TrackCountMismatch,
                track_index,
                byte_offset: cursor,
                tick: 0,
                message: format!(
                    "文件提前结束，文件头声明 {} 条音轨，实际仅解析 {} 条",
                    header.track_count,
                    tracks.len()
                ),
            });
            break;
        }
        if cursor.saturating_add(8) > data.len() {
            if config.truncation_mode == TruncationMode::Strict {
                return Err(SmfError::TruncatedTrackHeader {
                    track_index,
                    offset: cursor,
                });
            }
            warnings.push(ParseWarning {
                kind: WarningKind::TruncatedTrackHeader,
                track_index,
                byte_offset: cursor,
                tick: 0,
                message: format!(
                    "第 {} 条音轨块头在偏移 {} 处被截断，已停止继续读取",
                    track_index, cursor
                ),
            });
            break;
        }
        let magic = [
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ];
        if magic != SMF_TRACK_MAGIC {
            return Err(SmfError::InvalidTrackMagic {
                track_index,
                offset: cursor,
                found: magic,
            });
        }
        let declared_len = u32::from_be_bytes([
            data[cursor + 4],
            data[cursor + 5],
            data[cursor + 6],
            data[cursor + 7],
        ]) as usize;
        cursor += 8;
        let available = data.len().saturating_sub(cursor);
        let slice_len = if declared_len > available {
            if config.truncation_mode == TruncationMode::Strict {
                return Err(SmfError::TruncatedTrackData {
                    track_index,
                    declared: declared_len,
                    available,
                });
            }
            warnings.push(ParseWarning {
                kind: WarningKind::TruncatedTrackData,
                track_index,
                byte_offset: cursor,
                tick: 0,
                message: format!(
                    "第 {} 条音轨声明 {} 字节，实际仅剩 {} 字节，按截断容错模式恢复已读取事件",
                    track_index, declared_len, available
                ),
            });
            available
        } else {
            declared_len
        };

        let track_slice = &data[cursor..cursor + slice_len];
        let parsed = parse_single_track(track_slice, track_index, config, &mut warnings)?;
        total_events = total_events.saturating_add(parsed.track.events.len());
        if total_events > config.max_events {
            return Err(SmfError::TooManyEvents {
                limit: config.max_events,
                actual: total_events,
            });
        }
        running_status_reuses = running_status_reuses.saturating_add(parsed.running_status_reuses);
        for ch in parsed.channels_seen {
            channels_seen.insert(ch);
        }
        tempo_changes = tempo_changes.saturating_add(parsed.tempo_changes);
        time_signature_changes =
            time_signature_changes.saturating_add(parsed.time_signature_changes);
        key_signature_changes = key_signature_changes.saturating_add(parsed.key_signature_changes);
        tracks.push(parsed.track);
        cursor = cursor.saturating_add(slice_len);
    }

    if tracks.len() != header.track_count as usize
        && config.truncation_mode == TruncationMode::Strict
    {
        return Err(SmfError::TrackCountMismatch {
            declared: header.track_count,
            parsed: tracks.len(),
        });
    }

    Ok(ParseReport {
        file: SmfFile { header, tracks },
        warnings,
        total_events,
        running_status_reuses,
        channels_seen,
        tempo_changes,
        time_signature_changes,
        key_signature_changes,
    })
}

struct SingleTrackResult {
    track: SmfTrack,
    running_status_reuses: usize,
    channels_seen: BTreeSet<u8>,
    tempo_changes: usize,
    time_signature_changes: usize,
    key_signature_changes: usize,
}

fn parse_single_track(
    data: &[u8],
    track_index: usize,
    config: &SplitterConfig,
    warnings: &mut Vec<ParseWarning>,
) -> Result<SingleTrackResult, SmfError> {
    let mut events = Vec::new();
    let mut cursor = 0usize;
    let mut abs_tick = 0u64;
    let mut running_status: Option<u8> = None;
    let mut running_status_reuses = 0usize;
    let mut channels_seen = BTreeSet::new();
    let mut tempo_changes = 0usize;
    let mut time_signature_changes = 0usize;
    let mut key_signature_changes = 0usize;
    let mut saw_eot = false;

    while cursor < data.len() {
        let (delta, next_cursor) = match decode_vlq(data, cursor, track_index) {
            Ok(pair) => pair,
            Err(err) => {
                if config.truncation_mode == TruncationMode::Strict {
                    return Err(err);
                }
                let kind = match err {
                    SmfError::VlqOverflow { .. } => WarningKind::VlqOverflow,
                    _ => WarningKind::UnexpectedEof,
                };
                warnings.push(ParseWarning {
                    kind,
                    track_index,
                    byte_offset: cursor,
                    tick: abs_tick,
                    message: format!("解析增量时间失败，已截断恢复：{}", err),
                });
                break;
            }
        };
        cursor = next_cursor;
        abs_tick = abs_tick.saturating_add(delta as u64);

        if cursor >= data.len() {
            if config.truncation_mode == TruncationMode::Strict {
                return Err(SmfError::UnexpectedEof {
                    track_index,
                    offset: cursor,
                    needed: "事件状态字节",
                });
            }
            warnings.push(ParseWarning {
                kind: WarningKind::UnexpectedEof,
                track_index,
                byte_offset: cursor,
                tick: abs_tick,
                message: String::from("增量时间后缺少事件状态字节，已停止该轨解析"),
            });
            break;
        }

        let first = data[cursor];
        let status = if first & 0x80 != 0 {
            cursor += 1;
            if (0x80..=0xEF).contains(&first) {
                running_status = Some(first);
            } else if first < 0xF8 {
                running_status = None;
            }
            first
        } else {
            match running_status {
                Some(prev) => {
                    running_status_reuses = running_status_reuses.saturating_add(1);
                    prev
                }
                None => {
                    if config.truncation_mode == TruncationMode::Strict {
                        return Err(SmfError::InvalidRunningStatus {
                            track_index,
                            offset: cursor,
                            data_byte: first,
                        });
                    }
                    warnings.push(ParseWarning {
                        kind: WarningKind::InvalidRunningStatus,
                        track_index,
                        byte_offset: cursor,
                        tick: abs_tick,
                        message: format!(
                            "偏移 {} 处出现无运行状态的数据字节 0x{:02X}，已停止该轨解析",
                            cursor, first
                        ),
                    });
                    break;
                }
            }
        };

        if (0x80..=0xEF).contains(&status) {
            let msg = match parse_channel_message(
                status,
                data,
                &mut cursor,
                track_index,
                config.normalize_note_on_zero,
            ) {
                Ok(m) => m,
                Err(err) => {
                    if config.truncation_mode == TruncationMode::Strict {
                        return Err(err);
                    }
                    warnings.push(ParseWarning {
                        kind: WarningKind::UnexpectedEof,
                        track_index,
                        byte_offset: cursor,
                        tick: abs_tick,
                        message: format!("通道事件在偏移 {} 处被截断：{}", cursor, err),
                    });
                    break;
                }
            };
            channels_seen.insert(msg.channel());
            events.push(TrackEvent {
                delta_ticks: delta,
                kind: TrackEventKind::Channel(msg),
            });
        } else if status == 0xFF {
            let meta = match parse_meta_event(
                data,
                &mut cursor,
                track_index,
                config,
                warnings,
                abs_tick,
            ) {
                Ok(m) => m,
                Err(err) => {
                    if config.truncation_mode == TruncationMode::Strict {
                        return Err(err);
                    }
                    warnings.push(ParseWarning {
                        kind: WarningKind::UnexpectedEof,
                        track_index,
                        byte_offset: cursor,
                        tick: abs_tick,
                        message: format!("元事件在偏移 {} 处被截断：{}", cursor, err),
                    });
                    break;
                }
            };
            match meta {
                MetaEvent::Tempo(_) => tempo_changes = tempo_changes.saturating_add(1),
                MetaEvent::TimeSignature { .. } => {
                    time_signature_changes = time_signature_changes.saturating_add(1)
                }
                MetaEvent::KeySignature { .. } => {
                    key_signature_changes = key_signature_changes.saturating_add(1)
                }
                MetaEvent::EndOfTrack => {
                    saw_eot = true;
                    events.push(TrackEvent {
                        delta_ticks: delta,
                        kind: TrackEventKind::Meta(meta),
                    });
                    if cursor < data.len() {
                        warnings.push(ParseWarning {
                            kind: WarningKind::ExtraTrailingBytes,
                            track_index,
                            byte_offset: cursor,
                            tick: abs_tick,
                            message: format!(
                                "音轨结束元事件后仍存在 {} 字节冗余数据，已忽略",
                                data.len() - cursor
                            ),
                        });
                    }
                    break;
                }
                _ => {}
            }
            events.push(TrackEvent {
                delta_ticks: delta,
                kind: TrackEventKind::Meta(meta),
            });
        } else if status == 0xF0 || status == 0xF7 {
            let (len, next_c) = match decode_vlq(data, cursor, track_index) {
                Ok(pair) => pair,
                Err(err) => {
                    if config.truncation_mode == TruncationMode::Strict {
                        return Err(err);
                    }
                    warnings.push(ParseWarning {
                        kind: WarningKind::UnexpectedEof,
                        track_index,
                        byte_offset: cursor,
                        tick: abs_tick,
                        message: format!("系统专属消息长度被截断：{}", err),
                    });
                    break;
                }
            };
            cursor = next_c;
            let len_usize = len as usize;
            if cursor.saturating_add(len_usize) > data.len() {
                if config.truncation_mode == TruncationMode::Strict {
                    return Err(SmfError::UnexpectedEof {
                        track_index,
                        offset: cursor,
                        needed: "系统专属消息载荷",
                    });
                }
                let avail = data.len().saturating_sub(cursor);
                let partial = data[cursor..cursor + avail].to_vec();
                warnings.push(ParseWarning {
                    kind: WarningKind::UnexpectedEof,
                    track_index,
                    byte_offset: cursor,
                    tick: abs_tick,
                    message: format!(
                        "系统专属消息载荷被截断，声明 {} 字节，仅恢复 {} 字节",
                        len_usize, avail
                    ),
                });
                events.push(TrackEvent {
                    delta_ticks: delta,
                    kind: TrackEventKind::SysEx {
                        escape: status == 0xF7,
                        data: partial,
                    },
                });
                break;
            }
            let payload = data[cursor..cursor + len_usize].to_vec();
            cursor += len_usize;
            if status == 0xF7 {
                warnings.push(ParseWarning {
                    kind: WarningKind::UnsupportedSysExEscape,
                    track_index,
                    byte_offset: cursor,
                    tick: abs_tick,
                    message: String::from("检测到 F7 转义系统消息，已按原样透传保存"),
                });
            }
            events.push(TrackEvent {
                delta_ticks: delta,
                kind: TrackEventKind::SysEx {
                    escape: status == 0xF7,
                    data: payload,
                },
            });
        } else {
            if config.truncation_mode == TruncationMode::Strict {
                return Err(SmfError::InvalidStatusByte {
                    track_index,
                    offset: cursor.saturating_sub(1),
                    status,
                });
            }
            warnings.push(ParseWarning {
                kind: WarningKind::InvalidStatusByte,
                track_index,
                byte_offset: cursor.saturating_sub(1),
                tick: abs_tick,
                message: format!("检测到无效状态字节 0x{:02X}，已停止该轨解析", status),
            });
            break;
        }
        if events.len() > config.max_events {
            return Err(SmfError::TooManyEvents {
                limit: config.max_events,
                actual: events.len(),
            });
        }
    }

    if !saw_eot {
        if config.truncation_mode == TruncationMode::Strict {
            return Err(SmfError::MissingEndOfTrack {
                track_index,
                offset: data.len(),
            });
        }
        warnings.push(ParseWarning {
            kind: WarningKind::MissingEndOfTrack,
            track_index,
            byte_offset: data.len(),
            tick: abs_tick,
            message: format!("第 {} 条音轨缺少结束元事件，已在末尾自动补齐", track_index),
        });
        events.push(TrackEvent {
            delta_ticks: 0,
            kind: TrackEventKind::Meta(MetaEvent::EndOfTrack),
        });
    }

    Ok(SingleTrackResult {
        track: SmfTrack { events },
        running_status_reuses,
        channels_seen,
        tempo_changes,
        time_signature_changes,
        key_signature_changes,
    })
}

fn read_data_byte(data: &[u8], cursor: &mut usize, track_index: usize) -> Result<u8, SmfError> {
    if *cursor >= data.len() {
        return Err(SmfError::UnexpectedEof {
            track_index,
            offset: *cursor,
            needed: "通道事件数据字节",
        });
    }
    let b = data[*cursor];
    *cursor += 1;
    Ok(b & 0x7F)
}

fn parse_channel_message(
    status: u8,
    data: &[u8],
    cursor: &mut usize,
    track_index: usize,
    normalize_note_on_zero: bool,
) -> Result<ChannelMessage, SmfError> {
    let channel = status & 0x0F;
    let kind = status & 0xF0;
    let msg = match kind {
        0x80 => {
            let key = read_data_byte(data, cursor, track_index)?;
            let velocity = read_data_byte(data, cursor, track_index)?;
            ChannelMessage::NoteOff {
                channel,
                key,
                velocity,
            }
        }
        0x90 => {
            let key = read_data_byte(data, cursor, track_index)?;
            let velocity = read_data_byte(data, cursor, track_index)?;
            if normalize_note_on_zero && velocity == 0 {
                ChannelMessage::NoteOff {
                    channel,
                    key,
                    velocity: 0,
                }
            } else {
                ChannelMessage::NoteOn {
                    channel,
                    key,
                    velocity,
                }
            }
        }
        0xA0 => {
            let key = read_data_byte(data, cursor, track_index)?;
            let pressure = read_data_byte(data, cursor, track_index)?;
            ChannelMessage::PolyAftertouch {
                channel,
                key,
                pressure,
            }
        }
        0xB0 => {
            let controller = read_data_byte(data, cursor, track_index)?;
            let value = read_data_byte(data, cursor, track_index)?;
            ChannelMessage::ControlChange {
                channel,
                controller,
                value,
            }
        }
        0xC0 => {
            let program = read_data_byte(data, cursor, track_index)?;
            ChannelMessage::ProgramChange { channel, program }
        }
        0xD0 => {
            let pressure = read_data_byte(data, cursor, track_index)?;
            ChannelMessage::ChannelAftertouch { channel, pressure }
        }
        0xE0 => {
            let lsb = read_data_byte(data, cursor, track_index)? as u16;
            let msb = read_data_byte(data, cursor, track_index)? as u16;
            ChannelMessage::PitchBend {
                channel,
                value: (msb << 7) | lsb,
            }
        }
        _ => {
            return Err(SmfError::InvalidStatusByte {
                track_index,
                offset: cursor.saturating_sub(1),
                status,
            });
        }
    };
    Ok(msg)
}

fn parse_meta_event(
    data: &[u8],
    cursor: &mut usize,
    track_index: usize,
    config: &SplitterConfig,
    warnings: &mut Vec<ParseWarning>,
    abs_tick: u64,
) -> Result<MetaEvent, SmfError> {
    if *cursor >= data.len() {
        return Err(SmfError::UnexpectedEof {
            track_index,
            offset: *cursor,
            needed: "元事件类型字节",
        });
    }
    let meta_type = data[*cursor];
    *cursor += 1;
    let (len, next_c) = decode_vlq(data, *cursor, track_index)?;
    *cursor = next_c;
    let len_usize = len as usize;
    if cursor.saturating_add(len_usize) > data.len() {
        return Err(SmfError::UnexpectedEof {
            track_index,
            offset: *cursor,
            needed: "元事件载荷",
        });
    }
    let payload = &data[*cursor..*cursor + len_usize];
    *cursor += len_usize;

    let meta = match meta_type {
        0x00 => {
            if payload.len() != 2 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::SequenceNumber(u16::from_be_bytes([payload[0], payload[1]]))
        }
        0x01 => MetaEvent::Text(payload.to_vec()),
        0x02 => MetaEvent::Copyright(payload.to_vec()),
        0x03 => MetaEvent::TrackName(payload.to_vec()),
        0x04 => MetaEvent::InstrumentName(payload.to_vec()),
        0x05 => MetaEvent::Lyric(payload.to_vec()),
        0x06 => MetaEvent::Marker(payload.to_vec()),
        0x07 => MetaEvent::CuePoint(payload.to_vec()),
        0x20 => {
            if payload.len() != 1 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::ChannelPrefix(payload[0])
        }
        0x21 => {
            if payload.len() != 1 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::MidiPort(payload[0])
        }
        0x2F => {
            if !payload.is_empty() {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::EndOfTrack
        }
        0x51 => {
            if payload.len() != 3 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            let us = (u32::from(payload[0]) << 16)
                | (u32::from(payload[1]) << 8)
                | u32::from(payload[2]);
            if us == 0 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::Tempo(us)
        }
        0x54 => {
            if payload.len() != 5 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::SmpteOffset {
                hour: payload[0],
                minute: payload[1],
                second: payload[2],
                frame: payload[3],
                fractional: payload[4],
            }
        }
        0x58 => {
            if payload.len() != 4 || payload[0] == 0 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::TimeSignature {
                numerator: payload[0],
                denominator_power: payload[1],
                clocks_per_click: payload[2],
                thirty_seconds_per_quarter: payload[3],
            }
        }
        0x59 => {
            if payload.len() != 2 {
                return handle_bad_meta(
                    config,
                    warnings,
                    track_index,
                    *cursor,
                    abs_tick,
                    meta_type,
                    payload,
                );
            }
            MetaEvent::KeySignature {
                sharps_flats: payload[0] as i8,
                minor: payload[1],
            }
        }
        0x7F => MetaEvent::SequencerSpecific(payload.to_vec()),
        other => MetaEvent::Unknown {
            meta_type: other,
            data: payload.to_vec(),
        },
    };
    Ok(meta)
}

fn handle_bad_meta(
    config: &SplitterConfig,
    warnings: &mut Vec<ParseWarning>,
    track_index: usize,
    offset: usize,
    tick: u64,
    meta_type: u8,
    payload: &[u8],
) -> Result<MetaEvent, SmfError> {
    if config.truncation_mode == TruncationMode::Strict {
        return Err(SmfError::InvalidMetaLength {
            track_index,
            offset,
            meta_type,
            length: payload.len(),
        });
    }
    warnings.push(ParseWarning {
        kind: WarningKind::InvalidMetaPayload,
        track_index,
        byte_offset: offset,
        tick,
        message: format!(
            "元事件 0x{:02X} 载荷长度 {} 异常，已作为未知元事件原样保留",
            meta_type,
            payload.len()
        ),
    });
    Ok(MetaEvent::Unknown {
        meta_type,
        data: payload.to_vec(),
    })
}

pub fn split_smf_to_format1(data: &[u8], config: &SplitterConfig) -> Result<SplitResult, SmfError> {
    let report = parse_smf(data, config)?;
    let input_format = report.file.header.format;
    if input_format == SmfFormat::Format2 {
        return Err(SmfError::Format2NotSupported);
    }

    let mut conductor_events: Vec<AbsEvent> = Vec::new();
    let mut sysex_events: Vec<AbsEvent> = Vec::new();
    let mut channel_buckets: BTreeMap<u8, Vec<AbsEvent>> = BTreeMap::new();
    let mut broadcast_events: Vec<AbsEvent> = Vec::new();
    let mut preserved_tracks: Vec<Vec<AbsEvent>> = Vec::new();
    let mut global_order = 0usize;
    let mut max_tick = 0u64;
    let mut initial_tempo = DEFAULT_TEMPO_US_PER_QUARTER;
    let mut saw_initial_tempo = false;

    for (src_idx, track) in report.file.tracks.iter().enumerate() {
        let mut tick = 0u64;
        let should_split_track =
            input_format == SmfFormat::Format0 || config.resplit_format1_channels;
        let mut passthrough = Vec::new();
        for ev in &track.events {
            tick = tick.saturating_add(ev.delta_ticks as u64);
            if tick > max_tick {
                max_tick = tick;
            }
            global_order = global_order.saturating_add(1);
            match &ev.kind {
                TrackEventKind::Meta(MetaEvent::EndOfTrack) => {}
                TrackEventKind::Meta(meta) => {
                    if let MetaEvent::Tempo(us) = meta
                        && !saw_initial_tempo
                    {
                        initial_tempo = *us;
                        saw_initial_tempo = true;
                    }
                    let is_global = meta.is_conductor_global()
                        || matches!(meta, MetaEvent::Marker(_) | MetaEvent::CuePoint(_));
                    let should_broadcast = match config.meta_broadcast {
                        MetaBroadcastPolicy::ConductorOnly => false,
                        MetaBroadcastPolicy::BroadcastGlobalToAllTracks => {
                            meta.is_conductor_global()
                        }
                        MetaBroadcastPolicy::BroadcastTempoAndMarkers => meta.is_tempo_or_marker(),
                    };
                    if should_broadcast {
                        broadcast_events.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    }
                    if is_global || (input_format == SmfFormat::Format1 && src_idx == 0) {
                        conductor_events.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    } else if should_split_track {
                        conductor_events.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    } else {
                        passthrough.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    }
                }
                TrackEventKind::Channel(msg) => {
                    if should_split_track {
                        let ch = msg.channel();
                        channel_buckets.entry(ch).or_default().push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    } else {
                        passthrough.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    }
                }
                TrackEventKind::SysEx { .. } => match config.sysex_placement {
                    SysExPlacement::ConductorTrack => {
                        conductor_events.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    }
                    SysExPlacement::DedicatedTrack => {
                        sysex_events.push(AbsEvent {
                            tick,
                            order: global_order,
                            kind: ev.kind.clone(),
                        });
                    }
                    SysExPlacement::Drop => {}
                },
            }
        }
        if !should_split_track && !passthrough.is_empty() {
            preserved_tracks.push(passthrough);
        }
    }

    let end_tick = if config.align_tracks_to_end_tick {
        Some(max_tick)
    } else {
        None
    };
    let mut output_tracks = Vec::new();
    let mut channels_used = BTreeSet::new();
    let mut channel_tracks = BTreeMap::new();
    let mut broadcasted_meta_count = 0usize;

    let has_conductor_name = conductor_events
        .iter()
        .any(|e| matches!(e.kind, TrackEventKind::Meta(MetaEvent::TrackName(_))));
    if !config.conductor_track_name.is_empty() && !has_conductor_name {
        conductor_events.insert(
            0,
            AbsEvent {
                tick: 0,
                order: 0,
                kind: TrackEventKind::Meta(MetaEvent::TrackName(
                    config.conductor_track_name.as_bytes().to_vec(),
                )),
            },
        );
    }
    let conductor_event_count = conductor_events.len();
    output_tracks.push(materialize_track(conductor_events, end_tick));

    if config.sysex_placement == SysExPlacement::DedicatedTrack && !sysex_events.is_empty() {
        sysex_events.insert(
            0,
            AbsEvent {
                tick: 0,
                order: 0,
                kind: TrackEventKind::Meta(MetaEvent::TrackName(b"SysEx".to_vec())),
            },
        );
        output_tracks.push(materialize_track(sysex_events, end_tick));
    }

    for (ch, mut bucket) in channel_buckets {
        channels_used.insert(ch);
        if config.assign_channel_track_names {
            let label = if ch == 9 {
                format!("打击乐通道 {}", ch + 1)
            } else {
                format!("通道 {}", ch + 1)
            };
            bucket.insert(
                0,
                AbsEvent {
                    tick: 0,
                    order: 0,
                    kind: TrackEventKind::Meta(MetaEvent::TrackName(label.into_bytes())),
                },
            );
        }
        if !broadcast_events.is_empty() {
            broadcasted_meta_count = broadcasted_meta_count.saturating_add(broadcast_events.len());
            for bev in &broadcast_events {
                bucket.push(bev.clone());
            }
        }
        let target_idx = output_tracks.len();
        channel_tracks.insert(ch, target_idx);
        output_tracks.push(materialize_track(bucket, end_tick));
    }

    for mut extra in preserved_tracks {
        if !broadcast_events.is_empty() {
            broadcasted_meta_count = broadcasted_meta_count.saturating_add(broadcast_events.len());
            for bev in &broadcast_events {
                extra.push(bev.clone());
            }
        }
        output_tracks.push(materialize_track(extra, end_tick));
    }

    let out_track_count =
        u16::try_from(output_tracks.len()).map_err(|_| SmfError::TooManyTracks {
            count: output_tracks.len(),
        })?;

    let output_file = SmfFile {
        header: SmfHeader {
            format: SmfFormat::Format1,
            track_count: out_track_count,
            division: report.file.header.division,
        },
        tracks: output_tracks,
    };

    let (encoded, saved_bytes) = encode_smf_with_stats(&output_file, config.encode_running_status)?;
    let fingerprint = fnv1a_64(&encoded);

    Ok(SplitResult {
        file: output_file,
        warnings: report.warnings,
        input_format,
        output_track_count: out_track_count as usize,
        channel_tracks,
        channels_used,
        conductor_event_count,
        broadcasted_meta_count,
        running_status_reuses: report.running_status_reuses,
        running_status_compressed_bytes: saved_bytes,
        total_ticks: max_tick,
        initial_tempo_us_per_quarter: initial_tempo,
        encoded_fingerprint: fingerprint,
    })
}

fn materialize_track(mut abs_events: Vec<AbsEvent>, align_end_tick: Option<u64>) -> SmfTrack {
    abs_events.sort_by_key(|ev| (ev.tick, ev.order));
    let mut events = Vec::with_capacity(abs_events.len().saturating_add(1));
    let mut prev_tick = 0u64;
    for ev in abs_events {
        let diff = ev.tick.saturating_sub(prev_tick);
        let delta = diff.min(VLQ_MAX_VALUE as u64) as u32;
        events.push(TrackEvent {
            delta_ticks: delta,
            kind: ev.kind,
        });
        prev_tick = ev.tick;
    }
    let tail_delta = match align_end_tick {
        Some(target) if target > prev_tick => {
            target.saturating_sub(prev_tick).min(VLQ_MAX_VALUE as u64) as u32
        }
        _ => 0,
    };
    events.push(TrackEvent {
        delta_ticks: tail_delta,
        kind: TrackEventKind::Meta(MetaEvent::EndOfTrack),
    });
    SmfTrack { events }
}

pub fn encode_smf(file: &SmfFile, use_running_status: bool) -> Result<Vec<u8>, SmfError> {
    let (bytes, _) = encode_smf_with_stats(file, use_running_status)?;
    Ok(bytes)
}

pub fn encode_smf_with_stats(
    file: &SmfFile,
    use_running_status: bool,
) -> Result<(Vec<u8>, usize), SmfError> {
    let track_count = u16::try_from(file.tracks.len()).map_err(|_| SmfError::TooManyTracks {
        count: file.tracks.len(),
    })?;
    if track_count == 0 {
        return Err(SmfError::ZeroTracks);
    }
    let division_raw = file.header.division.to_u16()?;

    let mut out = Vec::new();
    out.extend_from_slice(&SMF_HEADER_MAGIC);
    out.extend_from_slice(&SMF_HEADER_LENGTH.to_be_bytes());
    out.extend_from_slice(&file.header.format.as_u16().to_be_bytes());
    out.extend_from_slice(&track_count.to_be_bytes());
    out.extend_from_slice(&division_raw.to_be_bytes());

    let mut total_saved = 0usize;
    for (idx, track) in file.tracks.iter().enumerate() {
        let mut body = Vec::new();
        let mut running_status: Option<u8> = None;
        for ev in &track.events {
            encode_vlq(ev.delta_ticks, &mut body)?;
            match &ev.kind {
                TrackEventKind::Channel(msg) => {
                    msg.validate()?;
                    let status = msg.status_byte();
                    if use_running_status && running_status == Some(status) {
                        total_saved = total_saved.saturating_add(1);
                    } else {
                        body.push(status);
                        running_status = Some(status);
                    }
                    msg.write_data_bytes(&mut body);
                }
                TrackEventKind::Meta(meta) => {
                    running_status = None;
                    meta.encode_into(&mut body)?;
                }
                TrackEventKind::SysEx { escape, data } => {
                    running_status = None;
                    body.push(if *escape { 0xF7 } else { 0xF0 });
                    let len =
                        u32::try_from(data.len()).map_err(|_| SmfError::VlqValueOutOfRange {
                            value: VLQ_MAX_VALUE.saturating_add(1),
                        })?;
                    encode_vlq(len, &mut body)?;
                    body.extend_from_slice(data);
                }
            }
        }
        let body_len = u32::try_from(body.len())
            .map_err(|_| SmfError::TrackLengthOverflow { track_index: idx })?;
        out.extend_from_slice(&SMF_TRACK_MAGIC);
        out.extend_from_slice(&body_len.to_be_bytes());
        out.extend_from_slice(&body);
    }

    Ok((out, total_saved))
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
