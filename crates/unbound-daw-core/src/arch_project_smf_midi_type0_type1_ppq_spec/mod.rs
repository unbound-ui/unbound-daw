use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_TEMPO_MICROS: u32 = 500_000;
const MIN_MICROS_PER_QUARTER: u32 = 10_000;
const MAX_MICROS_PER_QUARTER: u32 = 6_000_000;
const MAX_VLQ_VALUE: u32 = 0x0FFF_FFFF;
const HEADER_CHUNK_ID: [u8; 4] = *b"MThd";
const TRACK_CHUNK_ID: [u8; 4] = *b"MTrk";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfSpecError {
    EmptyInput,
    InvalidChunkId {
        expected: &'static str,
        offset: usize,
    },
    TruncatedChunk {
        offset: usize,
        needed: usize,
        available: usize,
    },
    InvalidHeaderLength(u32),
    UnsupportedFormat(u16),
    ZeroTrackCount,
    InvalidTrackCountForType0(u16),
    TrackCountMismatch {
        declared: u16,
        actual: usize,
    },
    ZeroPpqDivision,
    InvalidSmpteFps(i8),
    ZeroSmpteTicksPerFrame,
    InvalidVlq {
        offset: usize,
    },
    VlqValueOverflow(u32),
    MissingEndOfTrack {
        track_index: usize,
    },
    InvalidRunningStatus {
        track_index: usize,
        offset: usize,
    },
    InvalidDataByte {
        track_index: usize,
        offset: usize,
        value: u8,
    },
    UnsupportedRealtimeInSmf {
        track_index: usize,
        status: u8,
    },
    InvalidTempoMetaLength {
        track_index: usize,
        length: usize,
    },
    ZeroTempoMicros {
        track_index: usize,
    },
    TempoOutOfRange {
        track_index: usize,
        micros_per_quarter: u32,
    },
    InvalidTimeSignatureLength {
        track_index: usize,
        length: usize,
    },
    ZeroTimeSignatureNumerator {
        track_index: usize,
    },
    InvalidTimeSignatureDenominator {
        track_index: usize,
        raw_power: u8,
    },
    TempoEventNotInConductorTrack {
        track_index: usize,
    },
    InvalidBpmValue,
    LimitExceeded(&'static str),
    DuplicateTrackName(String),
}

impl fmt::Display for SmfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "标准 MIDI 输入数据为空"),
            Self::InvalidChunkId { expected, offset } => {
                write!(f, "偏移 {offset} 处的块标识无效，期望 {expected}")
            }
            Self::TruncatedChunk {
                offset,
                needed,
                available,
            } => write!(
                f,
                "偏移 {offset} 处的块数据被截断，需要 {needed} 字节，实际仅剩 {available} 字节"
            ),
            Self::InvalidHeaderLength(len) => {
                write!(f, "MIDI 头部长度 {len} 无效，标准长度应为 6 字节")
            }
            Self::UnsupportedFormat(fmt_code) => {
                write!(f, "不支持的 SMF 格式编号 {fmt_code}")
            }
            Self::ZeroTrackCount => write!(f, "SMF 头部声明的音轨数不能为 0"),
            Self::InvalidTrackCountForType0(count) => {
                write!(f, "SMF Type 0 只能包含 1 条音轨，当前声明为 {count}")
            }
            Self::TrackCountMismatch { declared, actual } => {
                write!(
                    f,
                    "SMF 音轨数不匹配，头部声明 {declared} 条，实际解析 {actual} 条"
                )
            }
            Self::ZeroPpqDivision => write!(f, "PPQ 时基分辨率不能为 0"),
            Self::InvalidSmpteFps(fps) => write!(f, "SMPTE 帧率编码 {fps} 无效"),
            Self::ZeroSmpteTicksPerFrame => write!(f, "SMPTE 每帧 tick 数不能为 0"),
            Self::InvalidVlq { offset } => write!(f, "偏移 {offset} 处的可变长度整数编码非法"),
            Self::VlqValueOverflow(val) => write!(f, "可变长度整数值 {val} 超出 28 位上限"),
            Self::MissingEndOfTrack { track_index } => {
                write!(f, "音轨 {track_index} 缺少 End of Track 元事件")
            }
            Self::InvalidRunningStatus {
                track_index,
                offset,
            } => write!(
                f,
                "音轨 {track_index} 在偏移 {offset} 处使用了未初始化的 Running Status"
            ),
            Self::InvalidDataByte {
                track_index,
                offset,
                value,
            } => write!(
                f,
                "音轨 {track_index} 在偏移 {offset} 处的数据字节 0x{value:02X} 非法"
            ),
            Self::UnsupportedRealtimeInSmf {
                track_index,
                status,
            } => write!(
                f,
                "音轨 {track_index} 包含 SMF 中非法的状态字节 0x{status:02X}"
            ),
            Self::InvalidTempoMetaLength {
                track_index,
                length,
            } => write!(
                f,
                "音轨 {track_index} 的 Set Tempo 元事件长度 {length} 非法，期望 3 字节"
            ),
            Self::ZeroTempoMicros { track_index } => {
                write!(f, "音轨 {track_index} 的 Set Tempo 微秒值不能为 0")
            }
            Self::TempoOutOfRange {
                track_index,
                micros_per_quarter,
            } => write!(
                f,
                "音轨 {track_index} 的 Set Tempo 值 {micros_per_quarter} 微秒超出允许范围"
            ),
            Self::InvalidTimeSignatureLength {
                track_index,
                length,
            } => write!(
                f,
                "音轨 {track_index} 的拍号元事件长度 {length} 非法，期望 4 字节"
            ),
            Self::ZeroTimeSignatureNumerator { track_index } => {
                write!(f, "音轨 {track_index} 的拍号分子不能为 0")
            }
            Self::InvalidTimeSignatureDenominator {
                track_index,
                raw_power,
            } => write!(
                f,
                "音轨 {track_index} 的拍号分母幂次 {raw_power} 超出允许范围"
            ),
            Self::TempoEventNotInConductorTrack { track_index } => {
                write!(
                    f,
                    "SMF Type 1 中音轨 {track_index} 不允许包含 Set Tempo 元事件"
                )
            }
            Self::InvalidBpmValue => write!(f, "BPM 速度值必须为有限正数"),
            Self::LimitExceeded(reason) => write!(f, "超出 SMF 校验上限：{reason}"),
            Self::DuplicateTrackName(name) => write!(f, "检测到重复的音轨名称：{name}"),
        }
    }
}

impl Error for SmfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmfFormat {
    Type0SingleTrack,
    Type1MultiSync,
    Type2MultiAsync,
}

impl SmfFormat {
    pub fn as_u16(self) -> u16 {
        match self {
            Self::Type0SingleTrack => 0,
            Self::Type1MultiSync => 1,
            Self::Type2MultiAsync => 2,
        }
    }

    pub fn from_u16(raw: u16) -> Result<Self, SmfSpecError> {
        match raw {
            0 => Ok(Self::Type0SingleTrack),
            1 => Ok(Self::Type1MultiSync),
            2 => Ok(Self::Type2MultiAsync),
            _ => Err(SmfSpecError::UnsupportedFormat(raw)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFps {
    Fps24,
    Fps25,
    Fps29DropFrame,
    Fps30,
}

impl SmpteFps {
    pub fn as_signed_byte(self) -> i8 {
        match self {
            Self::Fps24 => -24,
            Self::Fps25 => -25,
            Self::Fps29DropFrame => -29,
            Self::Fps30 => -30,
        }
    }

    pub fn frames_per_second(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps29DropFrame => 30_000.0 / 1_001.0,
            Self::Fps30 => 30.0,
        }
    }

    pub fn from_signed_byte(raw: i8) -> Result<Self, SmfSpecError> {
        match raw {
            -24 => Ok(Self::Fps24),
            -25 => Ok(Self::Fps25),
            -29 => Ok(Self::Fps29DropFrame),
            -30 => Ok(Self::Fps30),
            _ => Err(SmfSpecError::InvalidSmpteFps(raw)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmfDivision {
    MetricalPpq(u16),
    Smpte { fps: SmpteFps, ticks_per_frame: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: SmfFormat,
    pub track_count: u16,
    pub division: SmfDivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfLimits {
    pub max_tracks: usize,
    pub max_events_per_track: usize,
    pub max_sysex_bytes: usize,
    pub min_micros_per_quarter: u32,
    pub max_micros_per_quarter: u32,
    pub require_tempo_in_track0_for_type1: bool,
    pub reject_duplicate_track_names: bool,
}

impl Default for SmfLimits {
    fn default() -> Self {
        Self {
            max_tracks: 256,
            max_events_per_track: 200_000,
            max_sysex_bytes: 65_536,
            min_micros_per_quarter: MIN_MICROS_PER_QUARTER,
            max_micros_per_quarter: MAX_MICROS_PER_QUARTER,
            require_tempo_in_track0_for_type1: true,
            reject_duplicate_track_names: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMessageKind {
    NoteOff,
    NoteOn,
    PolyPressure,
    ControlChange,
    ProgramChange,
    ChannelPressure,
    PitchBend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaEventKind {
    TrackName(String),
    SetTempo(u32),
    TimeSignature {
        numerator: u8,
        denominator: u8,
        clocks_per_click: u8,
        thirty_seconds_per_quarter: u8,
    },
    EndOfTrack,
    Other {
        meta_type: u8,
        data_len: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfEventBody {
    Channel {
        kind: ChannelMessageKind,
        channel: u8,
        data1: u8,
        data2: Option<u8>,
        used_running_status: bool,
    },
    Meta(MetaEventKind),
    SysEx {
        status: u8,
        length: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfEvent {
    pub delta_ticks: u32,
    pub abs_ticks: u64,
    pub body: SmfEventBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSummary {
    pub track_index: usize,
    pub name: Option<String>,
    pub event_count: usize,
    pub running_status_count: usize,
    pub meta_tempo_count: usize,
    pub total_ticks: u64,
    pub channels_used: BTreeSet<u8>,
    pub ended_with_eot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrack {
    pub summary: TrackSummary,
    pub events: Vec<SmfEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfDocument {
    pub header: SmfHeader,
    pub tracks: Vec<SmfTrack>,
    pub tempo_map: BTreeMap<u64, u32>,
    pub channel_histogram: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfAuditReport {
    pub format: SmfFormat,
    pub track_count: usize,
    pub total_events: usize,
    pub total_running_status_events: usize,
    pub tempo_change_count: usize,
    pub max_track_ticks: u64,
    pub active_channels: BTreeSet<u8>,
    pub tempo_map_sorted: bool,
    pub all_tracks_terminated: bool,
}

pub fn decode_division(raw: u16) -> Result<SmfDivision, SmfSpecError> {
    if (raw & 0x8000) == 0 {
        if raw == 0 {
            return Err(SmfSpecError::ZeroPpqDivision);
        }
        Ok(SmfDivision::MetricalPpq(raw))
    } else {
        let fps_byte = ((raw >> 8) as u8) as i8;
        let fps = SmpteFps::from_signed_byte(fps_byte)?;
        let ticks_per_frame = (raw & 0x00FF) as u8;
        if ticks_per_frame == 0 {
            return Err(SmfSpecError::ZeroSmpteTicksPerFrame);
        }
        Ok(SmfDivision::Smpte {
            fps,
            ticks_per_frame,
        })
    }
}

pub fn encode_division(division: SmfDivision) -> Result<u16, SmfSpecError> {
    match division {
        SmfDivision::MetricalPpq(ppq) => {
            if ppq == 0 || (ppq & 0x8000) != 0 {
                return Err(SmfSpecError::ZeroPpqDivision);
            }
            Ok(ppq)
        }
        SmfDivision::Smpte {
            fps,
            ticks_per_frame,
        } => {
            if ticks_per_frame == 0 {
                return Err(SmfSpecError::ZeroSmpteTicksPerFrame);
            }
            let hi = (fps.as_signed_byte() as u8) as u16;
            Ok((hi << 8) | u16::from(ticks_per_frame))
        }
    }
}

pub fn parse_header(bytes: &[u8]) -> Result<(SmfHeader, usize), SmfSpecError> {
    if bytes.is_empty() {
        return Err(SmfSpecError::EmptyInput);
    }
    if bytes.len() < 8 {
        return Err(SmfSpecError::TruncatedChunk {
            offset: 0,
            needed: 8,
            available: bytes.len(),
        });
    }
    if bytes[0..4] != HEADER_CHUNK_ID {
        return Err(SmfSpecError::InvalidChunkId {
            expected: "MThd",
            offset: 0,
        });
    }
    let header_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if header_len != 6 {
        return Err(SmfSpecError::InvalidHeaderLength(header_len));
    }
    if bytes.len() < 14 {
        return Err(SmfSpecError::TruncatedChunk {
            offset: 8,
            needed: 6,
            available: bytes.len() - 8,
        });
    }
    let format = SmfFormat::from_u16(u16::from_be_bytes([bytes[8], bytes[9]]))?;
    let track_count = u16::from_be_bytes([bytes[10], bytes[11]]);
    if track_count == 0 {
        return Err(SmfSpecError::ZeroTrackCount);
    }
    if format == SmfFormat::Type0SingleTrack && track_count != 1 {
        return Err(SmfSpecError::InvalidTrackCountForType0(track_count));
    }
    let division = decode_division(u16::from_be_bytes([bytes[12], bytes[13]]))?;
    Ok((
        SmfHeader {
            format,
            track_count,
            division,
        },
        14,
    ))
}

pub fn ticks_per_second_for_smpte(fps: SmpteFps, ticks_per_frame: u8) -> Result<f64, SmfSpecError> {
    if ticks_per_frame == 0 {
        return Err(SmfSpecError::ZeroSmpteTicksPerFrame);
    }
    Ok(fps.frames_per_second() * f64::from(ticks_per_frame))
}

pub fn tick_duration_micros(
    division: SmfDivision,
    micros_per_quarter: u32,
) -> Result<f64, SmfSpecError> {
    match division {
        SmfDivision::MetricalPpq(ppq) => {
            if ppq == 0 {
                return Err(SmfSpecError::ZeroPpqDivision);
            }
            if micros_per_quarter == 0 {
                return Err(SmfSpecError::ZeroTempoMicros { track_index: 0 });
            }
            Ok(f64::from(micros_per_quarter) / f64::from(ppq))
        }
        SmfDivision::Smpte {
            fps,
            ticks_per_frame,
        } => {
            let tps = ticks_per_second_for_smpte(fps, ticks_per_frame)?;
            Ok(1_000_000.0 / tps)
        }
    }
}

pub fn micros_per_quarter_to_bpm(micros_per_quarter: u32) -> Result<f64, SmfSpecError> {
    if micros_per_quarter == 0 {
        return Err(SmfSpecError::ZeroTempoMicros { track_index: 0 });
    }
    Ok(60_000_000.0 / f64::from(micros_per_quarter))
}

pub fn bpm_to_micros_per_quarter(bpm: f64) -> Result<u32, SmfSpecError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(SmfSpecError::InvalidBpmValue);
    }
    let raw = (60_000_000.0 / bpm).round();
    if !raw.is_finite() || raw < 1.0 || raw > f64::from(u32::MAX) {
        return Err(SmfSpecError::InvalidBpmValue);
    }
    Ok(raw as u32)
}

pub fn read_vlq(bytes: &[u8], cursor: &mut usize) -> Result<u32, SmfSpecError> {
    let start = *cursor;
    let mut value: u32 = 0;
    for step in 0..4 {
        let Some(&byte) = bytes.get(*cursor) else {
            return Err(SmfSpecError::InvalidVlq { offset: start });
        };
        *cursor += 1;
        value = (value << 7) | u32::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok(value);
        }
        if step == 3 {
            return Err(SmfSpecError::InvalidVlq { offset: start });
        }
    }
    Err(SmfSpecError::InvalidVlq { offset: start })
}

pub fn write_vlq(mut value: u32, out: &mut Vec<u8>) -> Result<(), SmfSpecError> {
    if value > MAX_VLQ_VALUE {
        return Err(SmfSpecError::VlqValueOverflow(value));
    }
    let mut buf = [0u8; 4];
    let mut len = 1usize;
    buf[0] = (value & 0x7F) as u8;
    value >>= 7;
    while value > 0 {
        buf[len] = ((value & 0x7F) as u8) | 0x80;
        len += 1;
        value >>= 7;
    }
    while len > 0 {
        len -= 1;
        out.push(buf[len]);
    }
    Ok(())
}

pub fn build_minimal_smf(
    header: &SmfHeader,
    track_payloads: &[Vec<u8>],
) -> Result<Vec<u8>, SmfSpecError> {
    if header.track_count == 0 {
        return Err(SmfSpecError::ZeroTrackCount);
    }
    if header.format == SmfFormat::Type0SingleTrack && header.track_count != 1 {
        return Err(SmfSpecError::InvalidTrackCountForType0(header.track_count));
    }
    if usize::from(header.track_count) != track_payloads.len() {
        return Err(SmfSpecError::TrackCountMismatch {
            declared: header.track_count,
            actual: track_payloads.len(),
        });
    }
    let division_raw = encode_division(header.division)?;
    let mut out = Vec::new();
    out.extend_from_slice(&HEADER_CHUNK_ID);
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&header.format.as_u16().to_be_bytes());
    out.extend_from_slice(&header.track_count.to_be_bytes());
    out.extend_from_slice(&division_raw.to_be_bytes());
    for payload in track_payloads {
        let len_u32 = u32::try_from(payload.len())
            .map_err(|_| SmfSpecError::LimitExceeded("音轨字节数超过 u32 上限"))?;
        out.extend_from_slice(&TRACK_CHUNK_ID);
        out.extend_from_slice(&len_u32.to_be_bytes());
        out.extend_from_slice(payload);
    }
    Ok(out)
}

fn channel_message_layout(status_hi: u8) -> Option<(ChannelMessageKind, bool)> {
    match status_hi {
        0x80 => Some((ChannelMessageKind::NoteOff, true)),
        0x90 => Some((ChannelMessageKind::NoteOn, true)),
        0xA0 => Some((ChannelMessageKind::PolyPressure, true)),
        0xB0 => Some((ChannelMessageKind::ControlChange, true)),
        0xC0 => Some((ChannelMessageKind::ProgramChange, false)),
        0xD0 => Some((ChannelMessageKind::ChannelPressure, false)),
        0xE0 => Some((ChannelMessageKind::PitchBend, true)),
        _ => None,
    }
}

fn read_data_byte(
    bytes: &[u8],
    cursor: &mut usize,
    track_index: usize,
) -> Result<u8, SmfSpecError> {
    let offset = *cursor;
    let Some(&val) = bytes.get(offset) else {
        return Err(SmfSpecError::TruncatedChunk {
            offset,
            needed: 1,
            available: 0,
        });
    };
    if val >= 0x80 {
        return Err(SmfSpecError::InvalidDataByte {
            track_index,
            offset,
            value: val,
        });
    }
    *cursor += 1;
    Ok(val)
}

pub fn parse_smf(bytes: &[u8], limits: &SmfLimits) -> Result<SmfDocument, SmfSpecError> {
    let (header, mut cursor) = parse_header(bytes)?;
    if usize::from(header.track_count) > limits.max_tracks {
        return Err(SmfSpecError::LimitExceeded("音轨数量超过配置上限"));
    }

    let mut tracks = Vec::with_capacity(usize::from(header.track_count));
    let mut tempo_map: BTreeMap<u64, u32> = BTreeMap::new();
    let mut channel_histogram: BTreeMap<u8, usize> = BTreeMap::new();
    let mut seen_track_names: BTreeSet<String> = BTreeSet::new();

    for track_index in 0..usize::from(header.track_count) {
        let remaining = bytes.len().saturating_sub(cursor);
        if remaining < 8 {
            return Err(SmfSpecError::TrackCountMismatch {
                declared: header.track_count,
                actual: track_index,
            });
        }
        if bytes[cursor..cursor + 4] != TRACK_CHUNK_ID {
            return Err(SmfSpecError::InvalidChunkId {
                expected: "MTrk",
                offset: cursor,
            });
        }
        let chunk_len = u32::from_be_bytes([
            bytes[cursor + 4],
            bytes[cursor + 5],
            bytes[cursor + 6],
            bytes[cursor + 7],
        ]) as usize;
        cursor += 8;
        if bytes.len().saturating_sub(cursor) < chunk_len {
            return Err(SmfSpecError::TruncatedChunk {
                offset: cursor,
                needed: chunk_len,
                available: bytes.len().saturating_sub(cursor),
            });
        }

        let track_slice = &bytes[cursor..cursor + chunk_len];
        cursor += chunk_len;

        let track = parse_track(
            track_slice,
            track_index,
            header.format,
            limits,
            &mut tempo_map,
            &mut channel_histogram,
        )?;
        if limits.reject_duplicate_track_names
            && let Some(ref name) = track.summary.name
            && !seen_track_names.insert(name.clone())
        {
            return Err(SmfSpecError::DuplicateTrackName(name.clone()));
        }
        tracks.push(track);
    }

    if tracks.len() != usize::from(header.track_count) {
        return Err(SmfSpecError::TrackCountMismatch {
            declared: header.track_count,
            actual: tracks.len(),
        });
    }

    tempo_map.entry(0).or_insert(DEFAULT_TEMPO_MICROS);

    Ok(SmfDocument {
        header,
        tracks,
        tempo_map,
        channel_histogram,
    })
}

fn parse_track(
    data: &[u8],
    track_index: usize,
    format: SmfFormat,
    limits: &SmfLimits,
    tempo_map: &mut BTreeMap<u64, u32>,
    channel_histogram: &mut BTreeMap<u8, usize>,
) -> Result<SmfTrack, SmfSpecError> {
    let mut tcursor = 0usize;
    let mut abs_ticks = 0u64;
    let mut running_status: Option<u8> = None;
    let mut events = Vec::new();
    let mut channels_used = BTreeSet::new();
    let mut running_status_count = 0usize;
    let mut meta_tempo_count = 0usize;
    let mut track_name: Option<String> = None;
    let mut ended_with_eot = false;

    while tcursor < data.len() {
        if events.len() >= limits.max_events_per_track {
            return Err(SmfSpecError::LimitExceeded("单轨事件数量超过配置上限"));
        }
        let delta_ticks = read_vlq(data, &mut tcursor)?;
        abs_ticks = abs_ticks
            .checked_add(u64::from(delta_ticks))
            .ok_or(SmfSpecError::LimitExceeded("累计 tick 时间戳溢出"))?;

        let status_offset = tcursor;
        let Some(&peek) = data.get(tcursor) else {
            return Err(SmfSpecError::MissingEndOfTrack { track_index });
        };

        let (status, used_running_status) = if peek >= 0x80 {
            tcursor += 1;
            if peek < 0xF0 {
                running_status = Some(peek);
            } else if peek == 0xF0 || peek == 0xF7 || peek == 0xFF {
                running_status = None;
            } else {
                return Err(SmfSpecError::UnsupportedRealtimeInSmf {
                    track_index,
                    status: peek,
                });
            }
            (peek, false)
        } else {
            let Some(rs) = running_status else {
                return Err(SmfSpecError::InvalidRunningStatus {
                    track_index,
                    offset: status_offset,
                });
            };
            (rs, true)
        };

        let body = if status == 0xFF {
            let Some(&meta_type) = data.get(tcursor) else {
                return Err(SmfSpecError::TruncatedChunk {
                    offset: tcursor,
                    needed: 1,
                    available: 0,
                });
            };
            tcursor += 1;
            let meta_len = read_vlq(data, &mut tcursor)? as usize;
            if data.len().saturating_sub(tcursor) < meta_len {
                return Err(SmfSpecError::TruncatedChunk {
                    offset: tcursor,
                    needed: meta_len,
                    available: data.len().saturating_sub(tcursor),
                });
            }
            let payload = &data[tcursor..tcursor + meta_len];
            tcursor += meta_len;

            let kind = match meta_type {
                0x03 => {
                    let name = String::from_utf8_lossy(payload).into_owned();
                    if track_name.is_none() {
                        track_name = Some(name.clone());
                    }
                    MetaEventKind::TrackName(name)
                }
                0x51 => {
                    if meta_len != 3 {
                        return Err(SmfSpecError::InvalidTempoMetaLength {
                            track_index,
                            length: meta_len,
                        });
                    }
                    if format == SmfFormat::Type1MultiSync
                        && limits.require_tempo_in_track0_for_type1
                        && track_index != 0
                    {
                        return Err(SmfSpecError::TempoEventNotInConductorTrack { track_index });
                    }
                    let micros = (u32::from(payload[0]) << 16)
                        | (u32::from(payload[1]) << 8)
                        | u32::from(payload[2]);
                    if micros == 0 {
                        return Err(SmfSpecError::ZeroTempoMicros { track_index });
                    }
                    if micros < limits.min_micros_per_quarter
                        || micros > limits.max_micros_per_quarter
                    {
                        return Err(SmfSpecError::TempoOutOfRange {
                            track_index,
                            micros_per_quarter: micros,
                        });
                    }
                    meta_tempo_count += 1;
                    tempo_map.insert(abs_ticks, micros);
                    MetaEventKind::SetTempo(micros)
                }
                0x58 => {
                    if meta_len != 4 {
                        return Err(SmfSpecError::InvalidTimeSignatureLength {
                            track_index,
                            length: meta_len,
                        });
                    }
                    let numerator = payload[0];
                    let raw_power = payload[1];
                    if numerator == 0 {
                        return Err(SmfSpecError::ZeroTimeSignatureNumerator { track_index });
                    }
                    if raw_power > 6 {
                        return Err(SmfSpecError::InvalidTimeSignatureDenominator {
                            track_index,
                            raw_power,
                        });
                    }
                    let denominator = 1u8 << raw_power;
                    MetaEventKind::TimeSignature {
                        numerator,
                        denominator,
                        clocks_per_click: payload[2],
                        thirty_seconds_per_quarter: payload[3],
                    }
                }
                0x2F => {
                    ended_with_eot = true;
                    MetaEventKind::EndOfTrack
                }
                _ => MetaEventKind::Other {
                    meta_type,
                    data_len: meta_len,
                },
            };
            SmfEventBody::Meta(kind)
        } else if status == 0xF0 || status == 0xF7 {
            let sysex_len = read_vlq(data, &mut tcursor)? as usize;
            if sysex_len > limits.max_sysex_bytes {
                return Err(SmfSpecError::LimitExceeded("SysEx 消息长度超过配置上限"));
            }
            if data.len().saturating_sub(tcursor) < sysex_len {
                return Err(SmfSpecError::TruncatedChunk {
                    offset: tcursor,
                    needed: sysex_len,
                    available: data.len().saturating_sub(tcursor),
                });
            }
            tcursor += sysex_len;
            SmfEventBody::SysEx {
                status,
                length: sysex_len,
            }
        } else {
            let status_hi = status & 0xF0;
            let channel = status & 0x0F;
            let Some((kind, has_second)) = channel_message_layout(status_hi) else {
                return Err(SmfSpecError::UnsupportedRealtimeInSmf {
                    track_index,
                    status,
                });
            };
            let data1 = read_data_byte(data, &mut tcursor, track_index)?;
            let data2 = if has_second {
                Some(read_data_byte(data, &mut tcursor, track_index)?)
            } else {
                None
            };
            if used_running_status {
                running_status_count += 1;
            }
            channels_used.insert(channel);
            *channel_histogram.entry(channel).or_insert(0) += 1;
            SmfEventBody::Channel {
                kind,
                channel,
                data1,
                data2,
                used_running_status,
            }
        };

        events.push(SmfEvent {
            delta_ticks,
            abs_ticks,
            body,
        });

        if ended_with_eot {
            break;
        }
    }

    if !ended_with_eot {
        return Err(SmfSpecError::MissingEndOfTrack { track_index });
    }

    Ok(SmfTrack {
        summary: TrackSummary {
            track_index,
            name: track_name,
            event_count: events.len(),
            running_status_count,
            meta_tempo_count,
            total_ticks: abs_ticks,
            channels_used,
            ended_with_eot,
        },
        events,
    })
}

pub fn ticks_to_seconds_with_tempo_map(
    doc: &SmfDocument,
    target_tick: u64,
) -> Result<f64, SmfSpecError> {
    match doc.header.division {
        SmfDivision::Smpte {
            fps,
            ticks_per_frame,
        } => {
            let tps = ticks_per_second_for_smpte(fps, ticks_per_frame)?;
            Ok((target_tick as f64) / tps)
        }
        SmfDivision::MetricalPpq(ppq) => {
            if ppq == 0 {
                return Err(SmfSpecError::ZeroPpqDivision);
            }
            let ppq_f = f64::from(ppq);
            let mut prev_tick = 0u64;
            let mut current_micros = DEFAULT_TEMPO_MICROS;
            let mut total_micros = 0.0f64;

            for (&tick, &micros) in &doc.tempo_map {
                if tick >= target_tick {
                    break;
                }
                if tick > prev_tick {
                    let span = (tick - prev_tick) as f64;
                    total_micros += span * f64::from(current_micros) / ppq_f;
                    prev_tick = tick;
                }
                current_micros = micros;
            }
            if target_tick > prev_tick {
                let span = (target_tick - prev_tick) as f64;
                total_micros += span * f64::from(current_micros) / ppq_f;
            }
            Ok(total_micros / 1_000_000.0)
        }
    }
}

pub fn audit_smf_document(doc: &SmfDocument) -> SmfAuditReport {
    let mut total_events = 0usize;
    let mut total_running_status_events = 0usize;
    let mut max_track_ticks = 0u64;
    let mut active_channels = BTreeSet::new();
    let mut all_tracks_terminated = true;

    for track in &doc.tracks {
        total_events += track.summary.event_count;
        total_running_status_events += track.summary.running_status_count;
        if track.summary.total_ticks > max_track_ticks {
            max_track_ticks = track.summary.total_ticks;
        }
        for &ch in &track.summary.channels_used {
            active_channels.insert(ch);
        }
        if !track.summary.ended_with_eot {
            all_tracks_terminated = false;
        }
    }

    let mut tempo_map_sorted = true;
    let mut last_tick: Option<u64> = None;
    for &tick in doc.tempo_map.keys() {
        if let Some(prev) = last_tick
            && tick < prev
        {
            tempo_map_sorted = false;
            break;
        }
        last_tick = Some(tick);
    }

    SmfAuditReport {
        format: doc.header.format,
        track_count: doc.tracks.len(),
        total_events,
        total_running_status_events,
        tempo_change_count: doc.tempo_map.len(),
        max_track_ticks,
        active_channels,
        tempo_map_sorted,
        all_tracks_terminated,
    }
}

#[cfg(test)]
mod tests;
