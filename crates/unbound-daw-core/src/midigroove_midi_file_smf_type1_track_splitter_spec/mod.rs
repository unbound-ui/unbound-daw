use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u16 = 960;
const MAX_SUPPORTED_PPQ: u16 = 9600;
const MAX_MIDI_CHANNEL: u8 = 15;
const DRUM_MIDI_CHANNEL: u8 = 9;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const DEFAULT_TEMPO_US_PER_QUARTER: u32 = 500_000;
const DEFAULT_TIME_SIG_NUM: u8 = 4;
const DEFAULT_TIME_SIG_DEN_POWER: u8 = 2;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn canonical_ppq() -> u16 {
    CANONICAL_PPQ
}

pub fn max_supported_ppq() -> u16 {
    MAX_SUPPORTED_PPQ
}

pub fn drum_midi_channel() -> u8 {
    DRUM_MIDI_CHANNEL
}

pub fn default_tempo_us_per_quarter() -> u32 {
    DEFAULT_TEMPO_US_PER_QUARTER
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitterError {
    UnsupportedSmfFormat {
        format: u16,
    },
    ZeroSourcePpq,
    SourcePpqTooLarge {
        ppq: u16,
        limit: u16,
    },
    ZeroTargetPpq,
    TargetPpqTooLarge {
        ppq: u16,
        limit: u16,
    },
    UnsupportedSmpteDivision {
        raw_division: u16,
    },
    EmptySourceTracks,
    Type0TrackCountInvalid {
        track_count: usize,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidPitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidTempoValue {
        us_per_quarter: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator_power: u8,
    },
    InvalidKeySignature {
        sharps_flats: i8,
        mode: u8,
    },
    InvalidFallbackDuration {
        ticks: u64,
    },
    TickOverflow {
        source_tick: u64,
        source_ppq: u16,
        target_ppq: u16,
    },
    TrackCountLimitExceeded {
        actual: usize,
        limit: usize,
    },
    UnpairedNoteOn {
        track_index: usize,
        channel: u8,
        pitch: u8,
        start_tick: u64,
    },
    OrphanNoteOff {
        track_index: usize,
        channel: u8,
        pitch: u8,
        tick: u64,
    },
    InvalidVlqEncoding {
        offset: usize,
    },
}

impl fmt::Display for SplitterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSmfFormat { format } => {
                write!(f, "不支持的标准 MIDI 文件格式类型：{}", format)
            }
            Self::ZeroSourcePpq => write!(f, "源 MIDI 文件 PPQ 分辨率不能为 0"),
            Self::SourcePpqTooLarge { ppq, limit } => {
                write!(f, "源 MIDI 文件 PPQ 分辨率 {} 超出上限 {}", ppq, limit)
            }
            Self::ZeroTargetPpq => write!(f, "目标 MIDI 文件 PPQ 分辨率不能为 0"),
            Self::TargetPpqTooLarge { ppq, limit } => {
                write!(f, "目标 MIDI 文件 PPQ 分辨率 {} 超出上限 {}", ppq, limit)
            }
            Self::UnsupportedSmpteDivision { raw_division } => {
                write!(
                    f,
                    "暂不支持 SMPTE 时间码分度值：0x{:04X}，请使用节拍 PPQ 分度",
                    raw_division
                )
            }
            Self::EmptySourceTracks => write!(f, "源 MIDI 文档不包含任何轨道"),
            Self::Type0TrackCountInvalid { track_count } => {
                write!(
                    f,
                    "SMF Type 0 文件必须恰好包含 1 条轨道，当前为 {} 条",
                    track_count
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号 {} 超出合法范围 0..=15", channel)
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "MIDI 音高编号 {} 超出合法范围 0..=127", pitch)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值 {} 超出合法范围 0..=127", velocity)
            }
            Self::InvalidTempoValue { us_per_quarter } => {
                write!(f, "速度元事件四分音符微秒数 {} 非法", us_per_quarter)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator_power,
            } => {
                write!(
                    f,
                    "拍号元事件非法：分子 {}，分母幂次 {}",
                    numerator, denominator_power
                )
            }
            Self::InvalidKeySignature { sharps_flats, mode } => {
                write!(
                    f,
                    "调号元事件非法：升降号 {}，大小调标志 {}",
                    sharps_flats, mode
                )
            }
            Self::InvalidFallbackDuration { ticks } => {
                write!(f, "未配对音符兜底时值 {} 必须大于 0", ticks)
            }
            Self::TickOverflow {
                source_tick,
                source_ppq,
                target_ppq,
            } => {
                write!(
                    f,
                    "Tick 分辨率换算溢出：源 tick={}，源 PPQ={}，目标 PPQ={}",
                    source_tick, source_ppq, target_ppq
                )
            }
            Self::TrackCountLimitExceeded { actual, limit } => {
                write!(f, "拆分后轨道数 {} 超出上限 {}", actual, limit)
            }
            Self::UnpairedNoteOn {
                track_index,
                channel,
                pitch,
                start_tick,
            } => {
                write!(
                    f,
                    "检测到未配对 NoteOn：轨道 {}，通道 {}，音高 {}，起始 tick {}",
                    track_index, channel, pitch, start_tick
                )
            }
            Self::OrphanNoteOff {
                track_index,
                channel,
                pitch,
                tick,
            } => {
                write!(
                    f,
                    "检测到孤立 NoteOff：轨道 {}，通道 {}，音高 {}，tick {}",
                    track_index, channel, pitch, tick
                )
            }
            Self::InvalidVlqEncoding { offset } => {
                write!(f, "VLQ 变长整数编码非法或截断，字节偏移 {}", offset)
            }
        }
    }
}

impl std::error::Error for SplitterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmfFormat {
    Type0,
    Type1,
}

impl SmfFormat {
    pub fn from_u16(value: u16) -> Result<Self, SplitterError> {
        match value {
            0 => Ok(Self::Type0),
            1 => Ok(Self::Type1),
            other => Err(SplitterError::UnsupportedSmfFormat { format: other }),
        }
    }

    pub fn as_u16(self) -> u16 {
        match self {
            Self::Type0 => 0,
            Self::Type1 => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PpqDivision {
    TicksPerQuarter(u16),
    SmpteRaw(u16),
}

impl PpqDivision {
    pub fn from_header_word(raw: u16) -> Result<Self, SplitterError> {
        if (raw & 0x8000) != 0 {
            return Err(SplitterError::UnsupportedSmpteDivision { raw_division: raw });
        }
        if raw == 0 {
            return Err(SplitterError::ZeroSourcePpq);
        }
        if raw > MAX_SUPPORTED_PPQ {
            return Err(SplitterError::SourcePpqTooLarge {
                ppq: raw,
                limit: MAX_SUPPORTED_PPQ,
            });
        }
        Ok(Self::TicksPerQuarter(raw))
    }

    pub fn ppq(self) -> Result<u16, SplitterError> {
        match self {
            Self::TicksPerQuarter(v) => {
                if v == 0 {
                    Err(SplitterError::ZeroSourcePpq)
                } else if v > MAX_SUPPORTED_PPQ {
                    Err(SplitterError::SourcePpqTooLarge {
                        ppq: v,
                        limit: MAX_SUPPORTED_PPQ,
                    })
                } else {
                    Ok(v)
                }
            }
            Self::SmpteRaw(raw) => {
                Err(SplitterError::UnsupportedSmpteDivision { raw_division: raw })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TickRoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnpairedNoteOnPolicy {
    CloseAtTrackEnd,
    CloseAtSongEnd,
    CloseWithFixedDuration(u64),
    DropUnpaired,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrphanNoteOffPolicy {
    Drop,
    KeepAsEvent,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverlappingNotePolicy {
    ClosePreviousBeforeNew,
    Fifo,
    Lifo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlobalMetaConflictPolicy {
    LastWins,
    FirstWins,
    KeepAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelSplitScope {
    PerChannelAcrossDocument,
    PerSourceTrackAndChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackRole {
    TempoMeta,
    ChannelTrack,
    SystemExclusive,
    TrackLocalMetaOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignatureMeta {
    pub numerator: u8,
    pub denominator_power: u8,
    pub clocks_per_metronome_click: u8,
    pub thirty_seconds_per_quarter: u8,
}

impl TimeSignatureMeta {
    pub fn validate(&self) -> Result<(), SplitterError> {
        if self.numerator == 0 || self.denominator_power > 7 {
            return Err(SplitterError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator_power: self.denominator_power,
            });
        }
        Ok(())
    }

    pub fn denominator(&self) -> u16 {
        1_u16 << u16::from(self.denominator_power)
    }

    pub fn default_four_four() -> Self {
        Self {
            numerator: DEFAULT_TIME_SIG_NUM,
            denominator_power: DEFAULT_TIME_SIG_DEN_POWER,
            clocks_per_metronome_click: 24,
            thirty_seconds_per_quarter: 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeySignatureMeta {
    pub sharps_flats: i8,
    pub mode: u8,
}

impl KeySignatureMeta {
    pub fn validate(&self) -> Result<(), SplitterError> {
        if self.sharps_flats < -7 || self.sharps_flats > 7 || self.mode > 1 {
            return Err(SplitterError::InvalidKeySignature {
                sharps_flats: self.sharps_flats,
                mode: self.mode,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetaEventKind {
    SetTempo { us_per_quarter: u32 },
    TimeSignature(TimeSignatureMeta),
    KeySignature(KeySignatureMeta),
    SmpteOffset { data: [u8; 5] },
    Marker(String),
    CuePoint(String),
    TrackName(String),
    InstrumentName(String),
    Text(String),
    Lyric(String),
    Copyright(String),
    MidiChannelPrefix(u8),
    MidiPort(u8),
    EndOfTrack,
    Other { meta_type: u8, data: Vec<u8> },
}

impl MetaEventKind {
    pub fn is_global_track0_meta(&self) -> bool {
        matches!(
            self,
            Self::SetTempo { .. }
                | Self::TimeSignature(_)
                | Self::KeySignature(_)
                | Self::SmpteOffset { .. }
                | Self::Marker(_)
                | Self::CuePoint(_)
                | Self::Copyright(_)
        )
    }

    pub fn conflict_key(&self) -> Option<u8> {
        match self {
            Self::SetTempo { .. } => Some(0x51),
            Self::TimeSignature(_) => Some(0x58),
            Self::KeySignature(_) => Some(0x59),
            Self::SmpteOffset { .. } => Some(0x54),
            Self::Copyright(_) => Some(0x02),
            _ => None,
        }
    }

    fn sort_priority(&self) -> u8 {
        match self {
            Self::SmpteOffset { .. } => 0,
            Self::Copyright(_) => 1,
            Self::TrackName(_) => 2,
            Self::InstrumentName(_) => 3,
            Self::SetTempo { .. } => 4,
            Self::TimeSignature(_) => 5,
            Self::KeySignature(_) => 6,
            Self::Marker(_) => 7,
            Self::CuePoint(_) => 8,
            Self::MidiPort(_) => 9,
            Self::MidiChannelPrefix(_) => 10,
            Self::Text(_) => 11,
            Self::Lyric(_) => 12,
            Self::Other { .. } => 13,
            Self::EndOfTrack => 255,
        }
    }

    fn validate(&self) -> Result<(), SplitterError> {
        match self {
            Self::SetTempo { us_per_quarter } => {
                if *us_per_quarter == 0 || *us_per_quarter > 0x00FF_FFFF {
                    return Err(SplitterError::InvalidTempoValue {
                        us_per_quarter: *us_per_quarter,
                    });
                }
            }
            Self::TimeSignature(ts) => ts.validate()?,
            Self::KeySignature(ks) => ks.validate()?,
            Self::MidiChannelPrefix(ch) => validate_channel(*ch)?,
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiEventPayload {
    NoteOn {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    PolyAftertouch {
        channel: u8,
        pitch: u8,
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
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    PitchBend {
        channel: u8,
        value: u16,
    },
    SysEx(Vec<u8>),
    Meta(MetaEventKind),
}

impl MidiEventPayload {
    pub fn channel(&self) -> Option<u8> {
        match self {
            Self::NoteOn { channel, .. }
            | Self::NoteOff { channel, .. }
            | Self::PolyAftertouch { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelPressure { channel, .. }
            | Self::PitchBend { channel, .. } => Some(*channel),
            Self::SysEx(_) | Self::Meta(_) => None,
        }
    }

    pub fn is_meta_end_of_track(&self) -> bool {
        matches!(self, Self::Meta(MetaEventKind::EndOfTrack))
    }

    fn sort_priority(&self) -> u8 {
        match self {
            Self::Meta(meta) => meta.sort_priority(),
            Self::SysEx(_) => 20,
            Self::ProgramChange { .. } => 30,
            Self::ControlChange { .. } => 31,
            Self::PitchBend { .. } => 32,
            Self::NoteOff { .. } => 33,
            Self::NoteOn { velocity: 0, .. } => 33,
            Self::NoteOn { .. } => 34,
            Self::PolyAftertouch { .. } => 35,
            Self::ChannelPressure { .. } => 36,
        }
    }

    fn validate(&self) -> Result<(), SplitterError> {
        match self {
            Self::NoteOn {
                channel,
                pitch,
                velocity,
            }
            | Self::NoteOff {
                channel,
                pitch,
                velocity,
            } => {
                validate_channel(*channel)?;
                validate_pitch(*pitch)?;
                validate_velocity(*velocity)?;
            }
            Self::PolyAftertouch {
                channel,
                pitch,
                pressure,
            } => {
                validate_channel(*channel)?;
                validate_pitch(*pitch)?;
                validate_velocity(*pressure)?;
            }
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                validate_channel(*channel)?;
                validate_pitch(*controller)?;
                validate_velocity(*value)?;
            }
            Self::ProgramChange { channel, program } => {
                validate_channel(*channel)?;
                validate_pitch(*program)?;
            }
            Self::ChannelPressure { channel, pressure } => {
                validate_channel(*channel)?;
                validate_velocity(*pressure)?;
            }
            Self::PitchBend { channel, .. } => {
                validate_channel(*channel)?;
            }
            Self::SysEx(_) => {}
            Self::Meta(meta) => meta.validate()?,
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedMidiEvent {
    pub tick: u64,
    pub order_hint: u64,
    pub payload: MidiEventPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTrack {
    pub name: Option<String>,
    pub events: Vec<TimedMidiEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfDocument {
    pub format: SmfFormat,
    pub ppq: u16,
    pub tracks: Vec<SourceTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitterConfig {
    pub target_ppq: u16,
    pub rounding_mode: TickRoundingMode,
    pub unpaired_note_on: UnpairedNoteOnPolicy,
    pub orphan_note_off: OrphanNoteOffPolicy,
    pub overlapping_notes: OverlappingNotePolicy,
    pub global_meta_conflict: GlobalMetaConflictPolicy,
    pub split_scope: ChannelSplitScope,
    pub synthesize_default_tempo: bool,
    pub synthesize_default_time_signature: bool,
    pub drop_empty_tracks: bool,
    pub max_output_tracks: usize,
}

impl Default for SplitterConfig {
    fn default() -> Self {
        Self {
            target_ppq: CANONICAL_PPQ,
            rounding_mode: TickRoundingMode::Nearest,
            unpaired_note_on: UnpairedNoteOnPolicy::CloseAtTrackEnd,
            orphan_note_off: OrphanNoteOffPolicy::Drop,
            overlapping_notes: OverlappingNotePolicy::ClosePreviousBeforeNew,
            global_meta_conflict: GlobalMetaConflictPolicy::LastWins,
            split_scope: ChannelSplitScope::PerChannelAcrossDocument,
            synthesize_default_tempo: true,
            synthesize_default_time_signature: true,
            drop_empty_tracks: true,
            max_output_tracks: 256,
        }
    }
}

impl SplitterConfig {
    pub fn validate(&self) -> Result<(), SplitterError> {
        if self.target_ppq == 0 {
            return Err(SplitterError::ZeroTargetPpq);
        }
        if self.target_ppq > MAX_SUPPORTED_PPQ {
            return Err(SplitterError::TargetPpqTooLarge {
                ppq: self.target_ppq,
                limit: MAX_SUPPORTED_PPQ,
            });
        }
        if let UnpairedNoteOnPolicy::CloseWithFixedDuration(ticks) = self.unpaired_note_on
            && ticks == 0
        {
            return Err(SplitterError::InvalidFallbackDuration { ticks });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNoteSpan {
    pub source_track_index: usize,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub on_velocity: u8,
    pub off_velocity: u8,
    pub auto_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaAttributionRecord {
    pub source_track_index: usize,
    pub target_track_index: usize,
    pub tick: u64,
    pub meta_label: String,
    pub moved_to_track0: bool,
    pub deduplicated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    AutoClosedNoteOn,
    DroppedUnpairedNoteOn,
    DroppedOrphanNoteOff,
    KeptOrphanNoteOff,
    ClosedOverlappingNoteOn,
    DeduplicatedGlobalMeta,
    SynthesizedDefaultTempo,
    SynthesizedDefaultTimeSignature,
    MovedGlobalMetaToTrack0,
    ZeroVelocityNoteOnConverted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitDiagnostic {
    pub kind: DiagnosticKind,
    pub source_track_index: usize,
    pub channel: Option<u8>,
    pub pitch: Option<u8>,
    pub tick: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputTrack {
    pub index: usize,
    pub role: TrackRole,
    pub name: String,
    pub channel: Option<u8>,
    pub source_track_index: Option<usize>,
    pub is_drum_channel: bool,
    pub events: Vec<TimedMidiEvent>,
    pub note_spans: Vec<ResolvedNoteSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitReport {
    pub source_format: SmfFormat,
    pub source_ppq: u16,
    pub target_ppq: u16,
    pub output_format: SmfFormat,
    pub song_end_tick: u64,
    pub output_track_count: usize,
    pub active_channels: BTreeSet<u8>,
    pub moved_global_meta_count: usize,
    pub deduplicated_meta_count: usize,
    pub resolved_note_count: usize,
    pub auto_closed_note_on_count: usize,
    pub dropped_note_on_count: usize,
    pub dropped_orphan_note_off_count: usize,
    pub kept_orphan_note_off_count: usize,
    pub overlap_closed_count: usize,
    pub zero_velocity_note_on_count: usize,
    pub max_ppq_rounding_error_ticks: u64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitResult {
    pub tracks: Vec<OutputTrack>,
    pub meta_attributions: Vec<MetaAttributionRecord>,
    pub diagnostics: Vec<SplitDiagnostic>,
    pub report: SplitReport,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum OutputTrackKey {
    ChannelGlobal(u8),
    ChannelPerSource {
        source_track_index: usize,
        channel: u8,
    },
    SysEx(usize),
    LocalMeta(usize),
}

#[derive(Debug, Clone)]
struct PendingNoteOn {
    source_track_index: usize,
    channel: u8,
    pitch: u8,
    start_tick: u64,
    velocity: u8,
    order_hint: u64,
}

#[derive(Debug, Clone)]
struct ConvertedEvent {
    source_track_index: usize,
    tick: u64,
    order_hint: u64,
    payload: MidiEventPayload,
}

fn validate_channel(channel: u8) -> Result<(), SplitterError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(SplitterError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_pitch(pitch: u8) -> Result<(), SplitterError> {
    if pitch > MAX_MIDI_PITCH {
        return Err(SplitterError::InvalidPitch { pitch });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), SplitterError> {
    if velocity > MAX_MIDI_VELOCITY {
        return Err(SplitterError::InvalidVelocity { velocity });
    }
    Ok(())
}

pub fn convert_tick_ppq(
    tick: u64,
    source_ppq: u16,
    target_ppq: u16,
    mode: TickRoundingMode,
) -> Result<u64, SplitterError> {
    if source_ppq == 0 {
        return Err(SplitterError::ZeroSourcePpq);
    }
    if source_ppq > MAX_SUPPORTED_PPQ {
        return Err(SplitterError::SourcePpqTooLarge {
            ppq: source_ppq,
            limit: MAX_SUPPORTED_PPQ,
        });
    }
    if target_ppq == 0 {
        return Err(SplitterError::ZeroTargetPpq);
    }
    if target_ppq > MAX_SUPPORTED_PPQ {
        return Err(SplitterError::TargetPpqTooLarge {
            ppq: target_ppq,
            limit: MAX_SUPPORTED_PPQ,
        });
    }
    if source_ppq == target_ppq {
        return Ok(tick);
    }
    let numerator = u128::from(tick).checked_mul(u128::from(target_ppq)).ok_or(
        SplitterError::TickOverflow {
            source_tick: tick,
            source_ppq,
            target_ppq,
        },
    )?;
    let denom = u128::from(source_ppq);
    let converted = match mode {
        TickRoundingMode::Floor => numerator / denom,
        TickRoundingMode::Ceil => numerator.div_ceil(denom),
        TickRoundingMode::Nearest => (numerator + denom / 2) / denom,
    };
    u64::try_from(converted).map_err(|_| SplitterError::TickOverflow {
        source_tick: tick,
        source_ppq,
        target_ppq,
    })
}

pub fn encode_vlq(mut value: u32, out: &mut Vec<u8>) {
    let mut buf = [0_u8; 5];
    let mut len = 1_usize;
    buf[0] = (value & 0x7F) as u8;
    value >>= 7;
    while value > 0 {
        buf[len] = ((value & 0x7F) as u8) | 0x80;
        value >>= 7;
        len += 1;
    }
    let mut idx = len;
    while idx > 0 {
        idx -= 1;
        out.push(buf[idx]);
    }
}

pub fn decode_vlq(input: &[u8], start_offset: usize) -> Result<(u32, usize), SplitterError> {
    let mut value = 0_u32;
    let mut offset = start_offset;
    let mut count = 0_usize;
    loop {
        if offset >= input.len() || count >= 4 {
            return Err(SplitterError::InvalidVlqEncoding {
                offset: start_offset,
            });
        }
        let byte = input[offset];
        offset += 1;
        count += 1;
        value = (value << 7) | u32::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok((value, offset));
        }
    }
}

fn meta_label(kind: &MetaEventKind) -> String {
    match kind {
        MetaEventKind::SetTempo { .. } => String::from("速度"),
        MetaEventKind::TimeSignature(_) => String::from("拍号"),
        MetaEventKind::KeySignature(_) => String::from("调号"),
        MetaEventKind::SmpteOffset { .. } => String::from("SMPTE偏移"),
        MetaEventKind::Marker(_) => String::from("标记"),
        MetaEventKind::CuePoint(_) => String::from("提示点"),
        MetaEventKind::TrackName(_) => String::from("轨道名"),
        MetaEventKind::InstrumentName(_) => String::from("乐器名"),
        MetaEventKind::Text(_) => String::from("文本"),
        MetaEventKind::Lyric(_) => String::from("歌词"),
        MetaEventKind::Copyright(_) => String::from("版权"),
        MetaEventKind::MidiChannelPrefix(_) => String::from("通道前缀"),
        MetaEventKind::MidiPort(_) => String::from("MIDI端口"),
        MetaEventKind::EndOfTrack => String::from("轨尾"),
        MetaEventKind::Other { meta_type, .. } => format!("扩展元事件(0x{:02X})", meta_type),
    }
}

fn fnv1a_update_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn fnv1a_update_str(state: &mut u64, text: &str) {
    fnv1a_update_u64(state, text.len() as u64);
    fnv1a_update_bytes(state, text.as_bytes());
}

fn compute_fingerprint(tracks: &[OutputTrack], target_ppq: u16) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, u64::from(target_ppq));
    fnv1a_update_u64(&mut hash, tracks.len() as u64);
    for track in tracks {
        fnv1a_update_u64(&mut hash, track.index as u64);
        fnv1a_update_str(&mut hash, &track.name);
        let role_tag = match track.role {
            TrackRole::TempoMeta => 0_u64,
            TrackRole::ChannelTrack => 1_u64,
            TrackRole::SystemExclusive => 2_u64,
            TrackRole::TrackLocalMetaOnly => 3_u64,
        };
        fnv1a_update_u64(&mut hash, role_tag);
        let ch_tag = match track.channel {
            Some(ch) => u64::from(ch) + 1,
            None => 0,
        };
        fnv1a_update_u64(&mut hash, ch_tag);
        fnv1a_update_u64(&mut hash, track.events.len() as u64);
        for event in &track.events {
            fnv1a_update_u64(&mut hash, event.tick);
            match &event.payload {
                MidiEventPayload::NoteOn {
                    channel,
                    pitch,
                    velocity,
                } => {
                    fnv1a_update_bytes(&mut hash, &[0x90, *channel, *pitch, *velocity]);
                }
                MidiEventPayload::NoteOff {
                    channel,
                    pitch,
                    velocity,
                } => {
                    fnv1a_update_bytes(&mut hash, &[0x80, *channel, *pitch, *velocity]);
                }
                MidiEventPayload::ControlChange {
                    channel,
                    controller,
                    value,
                } => {
                    fnv1a_update_bytes(&mut hash, &[0xB0, *channel, *controller, *value]);
                }
                MidiEventPayload::ProgramChange { channel, program } => {
                    fnv1a_update_bytes(&mut hash, &[0xC0, *channel, *program]);
                }
                MidiEventPayload::PitchBend { channel, value } => {
                    fnv1a_update_bytes(&mut hash, &[0xE0, *channel]);
                    fnv1a_update_u64(&mut hash, u64::from(*value));
                }
                MidiEventPayload::PolyAftertouch {
                    channel,
                    pitch,
                    pressure,
                } => {
                    fnv1a_update_bytes(&mut hash, &[0xA0, *channel, *pitch, *pressure]);
                }
                MidiEventPayload::ChannelPressure { channel, pressure } => {
                    fnv1a_update_bytes(&mut hash, &[0xD0, *channel, *pressure]);
                }
                MidiEventPayload::SysEx(data) => {
                    fnv1a_update_bytes(&mut hash, &[0xF0]);
                    fnv1a_update_bytes(&mut hash, data);
                }
                MidiEventPayload::Meta(kind) => {
                    fnv1a_update_bytes(&mut hash, &[0xFF]);
                    fnv1a_update_str(&mut hash, &meta_label(kind));
                    if let MetaEventKind::SetTempo { us_per_quarter } = kind {
                        fnv1a_update_u64(&mut hash, u64::from(*us_per_quarter));
                    }
                    if let MetaEventKind::TimeSignature(ts) = kind {
                        fnv1a_update_bytes(
                            &mut hash,
                            &[
                                ts.numerator,
                                ts.denominator_power,
                                ts.clocks_per_metronome_click,
                                ts.thirty_seconds_per_quarter,
                            ],
                        );
                    }
                }
            }
        }
    }
    hash
}

fn channel_display_name(channel: u8, source_name: Option<&str>) -> String {
    let base = if channel == DRUM_MIDI_CHANNEL {
        format!("通道 {:02} 打击乐", channel + 1)
    } else {
        format!("通道 {:02}", channel + 1)
    };
    match source_name {
        Some(name) if !name.trim().is_empty() => format!("{} - {}", name.trim(), base),
        _ => base,
    }
}

fn sort_events(events: &mut [TimedMidiEvent]) {
    events.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.payload.sort_priority().cmp(&b.payload.sort_priority()))
            .then_with(|| a.order_hint.cmp(&b.order_hint))
    });
}

fn ensure_end_of_track(events: &mut Vec<TimedMidiEvent>) {
    events.retain(|ev| !ev.payload.is_meta_end_of_track());
    let last_tick = match events.last() {
        Some(ev) => ev.tick,
        None => 0,
    };
    let next_hint = events.len() as u64;
    events.push(TimedMidiEvent {
        tick: last_tick,
        order_hint: next_hint,
        payload: MidiEventPayload::Meta(MetaEventKind::EndOfTrack),
    });
}

fn resolve_global_meta(
    raw_global: Vec<ConvertedEvent>,
    config: &SplitterConfig,
    diagnostics: &mut Vec<SplitDiagnostic>,
    meta_attributions: &mut Vec<MetaAttributionRecord>,
) -> (Vec<TimedMidiEvent>, usize, usize) {
    let mut sorted = raw_global;
    sorted.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.payload.sort_priority().cmp(&b.payload.sort_priority()))
            .then_with(|| a.source_track_index.cmp(&b.source_track_index))
            .then_with(|| a.order_hint.cmp(&b.order_hint))
    });

    let mut track0_events: Vec<TimedMidiEvent> = Vec::new();
    let mut conflict_slots: BTreeMap<(u64, u8), usize> = BTreeMap::new();
    let mut has_tempo = false;
    let mut has_time_sig = false;
    let mut moved_count = 0_usize;
    let mut dedup_count = 0_usize;

    for item in sorted {
        let meta_kind = match &item.payload {
            MidiEventPayload::Meta(kind) => kind,
            _ => continue,
        };
        if matches!(meta_kind, MetaEventKind::SetTempo { .. }) {
            has_tempo = true;
        }
        if matches!(meta_kind, MetaEventKind::TimeSignature(_)) {
            has_time_sig = true;
        }
        let label = meta_label(meta_kind);
        if item.source_track_index != 0 {
            moved_count += 1;
            diagnostics.push(SplitDiagnostic {
                kind: DiagnosticKind::MovedGlobalMetaToTrack0,
                source_track_index: item.source_track_index,
                channel: None,
                pitch: None,
                tick: item.tick,
                message: format!(
                    "已将轨道 {} 的全局元事件「{}」归并至 Track 0",
                    item.source_track_index, label
                ),
            });
        }
        let mut deduplicated = false;
        match config.global_meta_conflict {
            GlobalMetaConflictPolicy::KeepAll => {
                track0_events.push(TimedMidiEvent {
                    tick: item.tick,
                    order_hint: item.order_hint,
                    payload: item.payload,
                });
            }
            GlobalMetaConflictPolicy::FirstWins => {
                if let Some(key_tag) = meta_kind.conflict_key() {
                    let slot_key = (item.tick, key_tag);
                    if conflict_slots.contains_key(&slot_key) {
                        deduplicated = true;
                        dedup_count += 1;
                        diagnostics.push(SplitDiagnostic {
                            kind: DiagnosticKind::DeduplicatedGlobalMeta,
                            source_track_index: item.source_track_index,
                            channel: None,
                            pitch: None,
                            tick: item.tick,
                            message: format!(
                                "同一 tick {} 存在重复全局元事件「{}」，按首次优先策略去重",
                                item.tick, label
                            ),
                        });
                    } else {
                        let idx = track0_events.len();
                        conflict_slots.insert(slot_key, idx);
                        track0_events.push(TimedMidiEvent {
                            tick: item.tick,
                            order_hint: item.order_hint,
                            payload: item.payload,
                        });
                    }
                } else {
                    track0_events.push(TimedMidiEvent {
                        tick: item.tick,
                        order_hint: item.order_hint,
                        payload: item.payload,
                    });
                }
            }
            GlobalMetaConflictPolicy::LastWins => {
                if let Some(key_tag) = meta_kind.conflict_key() {
                    let slot_key = (item.tick, key_tag);
                    if let Some(existing_idx) = conflict_slots.get(&slot_key).copied() {
                        deduplicated = true;
                        dedup_count += 1;
                        track0_events[existing_idx] = TimedMidiEvent {
                            tick: item.tick,
                            order_hint: item.order_hint,
                            payload: item.payload,
                        };
                        diagnostics.push(SplitDiagnostic {
                            kind: DiagnosticKind::DeduplicatedGlobalMeta,
                            source_track_index: item.source_track_index,
                            channel: None,
                            pitch: None,
                            tick: item.tick,
                            message: format!(
                                "同一 tick {} 存在重复全局元事件「{}」，按末次覆盖策略去重",
                                item.tick, label
                            ),
                        });
                    } else {
                        let idx = track0_events.len();
                        conflict_slots.insert(slot_key, idx);
                        track0_events.push(TimedMidiEvent {
                            tick: item.tick,
                            order_hint: item.order_hint,
                            payload: item.payload,
                        });
                    }
                } else {
                    track0_events.push(TimedMidiEvent {
                        tick: item.tick,
                        order_hint: item.order_hint,
                        payload: item.payload,
                    });
                }
            }
        }
        meta_attributions.push(MetaAttributionRecord {
            source_track_index: item.source_track_index,
            target_track_index: 0,
            tick: item.tick,
            meta_label: label,
            moved_to_track0: item.source_track_index != 0,
            deduplicated,
        });
    }

    if config.synthesize_default_tempo && !has_tempo {
        track0_events.push(TimedMidiEvent {
            tick: 0,
            order_hint: 0,
            payload: MidiEventPayload::Meta(MetaEventKind::SetTempo {
                us_per_quarter: DEFAULT_TEMPO_US_PER_QUARTER,
            }),
        });
        diagnostics.push(SplitDiagnostic {
            kind: DiagnosticKind::SynthesizedDefaultTempo,
            source_track_index: 0,
            channel: None,
            pitch: None,
            tick: 0,
            message: String::from("源文档缺少速度元事件，已在 Track 0 补齐默认速度 120 BPM"),
        });
    }

    if config.synthesize_default_time_signature && !has_time_sig {
        track0_events.push(TimedMidiEvent {
            tick: 0,
            order_hint: 1,
            payload: MidiEventPayload::Meta(MetaEventKind::TimeSignature(
                TimeSignatureMeta::default_four_four(),
            )),
        });
        diagnostics.push(SplitDiagnostic {
            kind: DiagnosticKind::SynthesizedDefaultTimeSignature,
            source_track_index: 0,
            channel: None,
            pitch: None,
            tick: 0,
            message: String::from("源文档缺少拍号元事件，已在 Track 0 补齐默认拍号 4/4"),
        });
    }

    sort_events(&mut track0_events);
    ensure_end_of_track(&mut track0_events);
    (track0_events, moved_count, dedup_count)
}

fn pop_pending_note(
    queue: &mut Vec<PendingNoteOn>,
    policy: OverlappingNotePolicy,
) -> Option<PendingNoteOn> {
    if queue.is_empty() {
        return None;
    }
    match policy {
        OverlappingNotePolicy::Fifo | OverlappingNotePolicy::ClosePreviousBeforeNew => {
            Some(queue.remove(0))
        }
        OverlappingNotePolicy::Lifo => queue.pop(),
    }
}

struct NoteResolveOutcome {
    events: Vec<TimedMidiEvent>,
    spans: Vec<ResolvedNoteSpan>,
    auto_closed: usize,
    dropped_on: usize,
    dropped_off: usize,
    kept_off: usize,
    overlap_closed: usize,
}

fn resolve_track_notes(
    mut events: Vec<TimedMidiEvent>,
    source_track_index: usize,
    song_end_tick: u64,
    config: &SplitterConfig,
    diagnostics: &mut Vec<SplitDiagnostic>,
) -> Result<NoteResolveOutcome, SplitterError> {
    sort_events(&mut events);
    let track_end_tick = match events.last() {
        Some(ev) => ev.tick,
        None => 0,
    };

    let mut active_notes: BTreeMap<(u8, u8), Vec<PendingNoteOn>> = BTreeMap::new();
    let mut output_events: Vec<TimedMidiEvent> = Vec::new();
    let mut spans: Vec<ResolvedNoteSpan> = Vec::new();
    let mut auto_closed = 0_usize;
    let mut dropped_on = 0_usize;
    let mut dropped_off = 0_usize;
    let mut kept_off = 0_usize;
    let mut overlap_closed = 0_usize;
    let mut dropped_on_keys: BTreeSet<(u8, u8, u64, u64)> = BTreeSet::new();
    let mut next_hint = events.len() as u64 + 1;

    for ev in events {
        if ev.payload.is_meta_end_of_track() {
            continue;
        }
        let ev_tick = ev.tick;
        match &ev.payload {
            MidiEventPayload::NoteOn {
                channel,
                pitch,
                velocity,
            } if *velocity > 0 => {
                let ch = *channel;
                let p = *pitch;
                let vel = *velocity;
                let queue = active_notes.entry((ch, p)).or_default();
                if matches!(
                    config.overlapping_notes,
                    OverlappingNotePolicy::ClosePreviousBeforeNew
                ) && let Some(prev) = queue.pop()
                {
                    let end_tick = ev_tick.max(prev.start_tick);
                    output_events.push(TimedMidiEvent {
                        tick: end_tick,
                        order_hint: next_hint,
                        payload: MidiEventPayload::NoteOff {
                            channel: prev.channel,
                            pitch: prev.pitch,
                            velocity: 0,
                        },
                    });
                    next_hint += 1;
                    spans.push(ResolvedNoteSpan {
                        source_track_index: prev.source_track_index,
                        channel: prev.channel,
                        pitch: prev.pitch,
                        start_tick: prev.start_tick,
                        end_tick,
                        on_velocity: prev.velocity,
                        off_velocity: 0,
                        auto_closed: true,
                    });
                    overlap_closed += 1;
                    diagnostics.push(SplitDiagnostic {
                        kind: DiagnosticKind::ClosedOverlappingNoteOn,
                        source_track_index,
                        channel: Some(prev.channel),
                        pitch: Some(prev.pitch),
                        tick: end_tick,
                        message: format!(
                            "通道 {} 音高 {} 出现重叠 NoteOn，已在 tick {} 自动闭合前序音符",
                            prev.channel, prev.pitch, end_tick
                        ),
                    });
                }
                queue.push(PendingNoteOn {
                    source_track_index,
                    channel: ch,
                    pitch: p,
                    start_tick: ev_tick,
                    velocity: vel,
                    order_hint: ev.order_hint,
                });
                output_events.push(ev);
            }
            MidiEventPayload::NoteOff {
                channel,
                pitch,
                velocity,
            } => {
                let ch = *channel;
                let p = *pitch;
                let vel = *velocity;
                let matched = match active_notes.get_mut(&(ch, p)) {
                    Some(queue) => pop_pending_note(queue, config.overlapping_notes),
                    None => None,
                };
                if let Some(prev) = matched {
                    spans.push(ResolvedNoteSpan {
                        source_track_index: prev.source_track_index,
                        channel: prev.channel,
                        pitch: prev.pitch,
                        start_tick: prev.start_tick,
                        end_tick: ev_tick.max(prev.start_tick),
                        on_velocity: prev.velocity,
                        off_velocity: vel,
                        auto_closed: false,
                    });
                    output_events.push(ev);
                } else {
                    match config.orphan_note_off {
                        OrphanNoteOffPolicy::Drop => {
                            dropped_off += 1;
                            diagnostics.push(SplitDiagnostic {
                                kind: DiagnosticKind::DroppedOrphanNoteOff,
                                source_track_index,
                                channel: Some(ch),
                                pitch: Some(p),
                                tick: ev_tick,
                                message: format!(
                                    "通道 {} 音高 {} 在 tick {} 出现孤立 NoteOff，已丢弃",
                                    ch, p, ev_tick
                                ),
                            });
                        }
                        OrphanNoteOffPolicy::KeepAsEvent => {
                            kept_off += 1;
                            output_events.push(ev);
                            diagnostics.push(SplitDiagnostic {
                                kind: DiagnosticKind::KeptOrphanNoteOff,
                                source_track_index,
                                channel: Some(ch),
                                pitch: Some(p),
                                tick: ev_tick,
                                message: format!(
                                    "通道 {} 音高 {} 在 tick {} 出现孤立 NoteOff，已按策略保留事件",
                                    ch, p, ev_tick
                                ),
                            });
                        }
                        OrphanNoteOffPolicy::Error => {
                            return Err(SplitterError::OrphanNoteOff {
                                track_index: source_track_index,
                                channel: ch,
                                pitch: p,
                                tick: ev_tick,
                            });
                        }
                    }
                }
            }
            _ => {
                output_events.push(ev);
            }
        }
    }

    let mut remaining: Vec<PendingNoteOn> = Vec::new();
    for (_key, queue) in active_notes {
        remaining.extend(queue);
    }
    remaining.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.channel.cmp(&b.channel))
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.order_hint.cmp(&b.order_hint))
    });

    for pending in remaining {
        match config.unpaired_note_on {
            UnpairedNoteOnPolicy::CloseAtTrackEnd => {
                let end_tick = track_end_tick.max(pending.start_tick);
                output_events.push(TimedMidiEvent {
                    tick: end_tick,
                    order_hint: next_hint,
                    payload: MidiEventPayload::NoteOff {
                        channel: pending.channel,
                        pitch: pending.pitch,
                        velocity: 0,
                    },
                });
                next_hint += 1;
                spans.push(ResolvedNoteSpan {
                    source_track_index: pending.source_track_index,
                    channel: pending.channel,
                    pitch: pending.pitch,
                    start_tick: pending.start_tick,
                    end_tick,
                    on_velocity: pending.velocity,
                    off_velocity: 0,
                    auto_closed: true,
                });
                auto_closed += 1;
                diagnostics.push(SplitDiagnostic {
                    kind: DiagnosticKind::AutoClosedNoteOn,
                    source_track_index: pending.source_track_index,
                    channel: Some(pending.channel),
                    pitch: Some(pending.pitch),
                    tick: end_tick,
                    message: format!(
                        "通道 {} 音高 {} 未配对 NoteOn，已在轨道尾 tick {} 自动补齐 NoteOff",
                        pending.channel, pending.pitch, end_tick
                    ),
                });
            }
            UnpairedNoteOnPolicy::CloseAtSongEnd => {
                let end_tick = song_end_tick.max(pending.start_tick);
                output_events.push(TimedMidiEvent {
                    tick: end_tick,
                    order_hint: next_hint,
                    payload: MidiEventPayload::NoteOff {
                        channel: pending.channel,
                        pitch: pending.pitch,
                        velocity: 0,
                    },
                });
                next_hint += 1;
                spans.push(ResolvedNoteSpan {
                    source_track_index: pending.source_track_index,
                    channel: pending.channel,
                    pitch: pending.pitch,
                    start_tick: pending.start_tick,
                    end_tick,
                    on_velocity: pending.velocity,
                    off_velocity: 0,
                    auto_closed: true,
                });
                auto_closed += 1;
                diagnostics.push(SplitDiagnostic {
                    kind: DiagnosticKind::AutoClosedNoteOn,
                    source_track_index: pending.source_track_index,
                    channel: Some(pending.channel),
                    pitch: Some(pending.pitch),
                    tick: end_tick,
                    message: format!(
                        "通道 {} 音高 {} 未配对 NoteOn，已在乐曲尾 tick {} 自动补齐 NoteOff",
                        pending.channel, pending.pitch, end_tick
                    ),
                });
            }
            UnpairedNoteOnPolicy::CloseWithFixedDuration(duration) => {
                let end_tick = pending.start_tick.saturating_add(duration);
                output_events.push(TimedMidiEvent {
                    tick: end_tick,
                    order_hint: next_hint,
                    payload: MidiEventPayload::NoteOff {
                        channel: pending.channel,
                        pitch: pending.pitch,
                        velocity: 0,
                    },
                });
                next_hint += 1;
                spans.push(ResolvedNoteSpan {
                    source_track_index: pending.source_track_index,
                    channel: pending.channel,
                    pitch: pending.pitch,
                    start_tick: pending.start_tick,
                    end_tick,
                    on_velocity: pending.velocity,
                    off_velocity: 0,
                    auto_closed: true,
                });
                auto_closed += 1;
                diagnostics.push(SplitDiagnostic {
                    kind: DiagnosticKind::AutoClosedNoteOn,
                    source_track_index: pending.source_track_index,
                    channel: Some(pending.channel),
                    pitch: Some(pending.pitch),
                    tick: end_tick,
                    message: format!(
                        "通道 {} 音高 {} 未配对 NoteOn，已按固定时值 {} 闭合至 tick {}",
                        pending.channel, pending.pitch, duration, end_tick
                    ),
                });
            }
            UnpairedNoteOnPolicy::DropUnpaired => {
                dropped_on_keys.insert((
                    pending.channel,
                    pending.pitch,
                    pending.start_tick,
                    pending.order_hint,
                ));
                dropped_on += 1;
                diagnostics.push(SplitDiagnostic {
                    kind: DiagnosticKind::DroppedUnpairedNoteOn,
                    source_track_index: pending.source_track_index,
                    channel: Some(pending.channel),
                    pitch: Some(pending.pitch),
                    tick: pending.start_tick,
                    message: format!(
                        "通道 {} 音高 {} 在 tick {} 的未配对 NoteOn 已丢弃",
                        pending.channel, pending.pitch, pending.start_tick
                    ),
                });
            }
            UnpairedNoteOnPolicy::Error => {
                return Err(SplitterError::UnpairedNoteOn {
                    track_index: pending.source_track_index,
                    channel: pending.channel,
                    pitch: pending.pitch,
                    start_tick: pending.start_tick,
                });
            }
        }
    }

    if !dropped_on_keys.is_empty() {
        output_events.retain(|ev| match &ev.payload {
            MidiEventPayload::NoteOn {
                channel,
                pitch,
                velocity,
            } if *velocity > 0 => {
                !dropped_on_keys.contains(&(*channel, *pitch, ev.tick, ev.order_hint))
            }
            _ => true,
        });
    }

    spans.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.channel.cmp(&b.channel))
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.end_tick.cmp(&b.end_tick))
    });
    sort_events(&mut output_events);
    ensure_end_of_track(&mut output_events);

    Ok(NoteResolveOutcome {
        events: output_events,
        spans,
        auto_closed,
        dropped_on,
        dropped_off,
        kept_off,
        overlap_closed,
    })
}

pub fn split_smf_document(
    document: &SmfDocument,
    config: &SplitterConfig,
) -> Result<SplitResult, SplitterError> {
    config.validate()?;
    if document.ppq == 0 {
        return Err(SplitterError::ZeroSourcePpq);
    }
    if document.ppq > MAX_SUPPORTED_PPQ {
        return Err(SplitterError::SourcePpqTooLarge {
            ppq: document.ppq,
            limit: MAX_SUPPORTED_PPQ,
        });
    }
    if document.tracks.is_empty() {
        return Err(SplitterError::EmptySourceTracks);
    }
    if matches!(document.format, SmfFormat::Type0) && document.tracks.len() != 1 {
        return Err(SplitterError::Type0TrackCountInvalid {
            track_count: document.tracks.len(),
        });
    }

    let mut diagnostics: Vec<SplitDiagnostic> = Vec::new();
    let mut meta_attributions: Vec<MetaAttributionRecord> = Vec::new();
    let mut raw_global_meta: Vec<ConvertedEvent> = Vec::new();
    let mut bucket_events: BTreeMap<OutputTrackKey, Vec<TimedMidiEvent>> = BTreeMap::new();
    let mut source_track_names: BTreeMap<usize, String> = BTreeMap::new();
    let mut active_channels: BTreeSet<u8> = BTreeSet::new();
    let mut zero_velocity_count = 0_usize;
    let mut max_rounding_error = 0_u64;
    let mut song_end_tick = 0_u64;

    for (src_idx, track) in document.tracks.iter().enumerate() {
        if let Some(name) = &track.name
            && !name.trim().is_empty()
        {
            source_track_names.insert(src_idx, name.trim().to_string());
        }
        for ev in &track.events {
            ev.payload.validate()?;
            let converted_tick = convert_tick_ppq(
                ev.tick,
                document.ppq,
                config.target_ppq,
                config.rounding_mode,
            )?;
            let roundtrip_tick = convert_tick_ppq(
                converted_tick,
                config.target_ppq,
                document.ppq,
                TickRoundingMode::Nearest,
            )?;
            let diff = roundtrip_tick.abs_diff(ev.tick);
            if diff > max_rounding_error {
                max_rounding_error = diff;
            }
            if converted_tick > song_end_tick {
                song_end_tick = converted_tick;
            }
            let normalized_payload = match &ev.payload {
                MidiEventPayload::NoteOn {
                    channel,
                    pitch,
                    velocity: 0,
                } => {
                    zero_velocity_count += 1;
                    diagnostics.push(SplitDiagnostic {
                        kind: DiagnosticKind::ZeroVelocityNoteOnConverted,
                        source_track_index: src_idx,
                        channel: Some(*channel),
                        pitch: Some(*pitch),
                        tick: converted_tick,
                        message: format!(
                            "轨道 {} 通道 {} 音高 {} 的零力度 NoteOn 已按规范转换为 NoteOff",
                            src_idx, channel, pitch
                        ),
                    });
                    MidiEventPayload::NoteOff {
                        channel: *channel,
                        pitch: *pitch,
                        velocity: 0,
                    }
                }
                other => other.clone(),
            };

            if normalized_payload.is_meta_end_of_track() {
                continue;
            }
            if let MidiEventPayload::Meta(kind) = &normalized_payload {
                if kind.is_global_track0_meta() {
                    raw_global_meta.push(ConvertedEvent {
                        source_track_index: src_idx,
                        tick: converted_tick,
                        order_hint: ev.order_hint,
                        payload: normalized_payload,
                    });
                    continue;
                }
                if let MetaEventKind::TrackName(name) = kind
                    && !name.trim().is_empty()
                {
                    source_track_names
                        .entry(src_idx)
                        .or_insert_with(|| name.trim().to_string());
                }
                let key = OutputTrackKey::LocalMeta(src_idx);
                bucket_events.entry(key).or_default().push(TimedMidiEvent {
                    tick: converted_tick,
                    order_hint: ev.order_hint,
                    payload: normalized_payload,
                });
                continue;
            }
            if let Some(ch) = normalized_payload.channel() {
                active_channels.insert(ch);
                let key = match config.split_scope {
                    ChannelSplitScope::PerChannelAcrossDocument => {
                        OutputTrackKey::ChannelGlobal(ch)
                    }
                    ChannelSplitScope::PerSourceTrackAndChannel => {
                        OutputTrackKey::ChannelPerSource {
                            source_track_index: src_idx,
                            channel: ch,
                        }
                    }
                };
                bucket_events.entry(key).or_default().push(TimedMidiEvent {
                    tick: converted_tick,
                    order_hint: ev.order_hint,
                    payload: normalized_payload,
                });
                continue;
            }
            if matches!(normalized_payload, MidiEventPayload::SysEx(_)) {
                let key = OutputTrackKey::SysEx(src_idx);
                bucket_events.entry(key).or_default().push(TimedMidiEvent {
                    tick: converted_tick,
                    order_hint: ev.order_hint,
                    payload: normalized_payload,
                });
            }
        }
    }

    let (track0_events, moved_global_meta_count, deduplicated_meta_count) = resolve_global_meta(
        raw_global_meta,
        config,
        &mut diagnostics,
        &mut meta_attributions,
    );
    let mut output_tracks: Vec<OutputTrack> = Vec::new();
    output_tracks.push(OutputTrack {
        index: 0,
        role: TrackRole::TempoMeta,
        name: String::from("Track 0 主速度与拍号元事件"),
        channel: None,
        source_track_index: None,
        is_drum_channel: false,
        events: track0_events,
        note_spans: Vec::new(),
    });

    let mut total_resolved_notes = 0_usize;
    let mut total_auto_closed = 0_usize;
    let mut total_dropped_on = 0_usize;
    let mut total_dropped_off = 0_usize;
    let mut total_kept_off = 0_usize;
    let mut total_overlap_closed = 0_usize;

    for (key, mut evs) in bucket_events {
        if config.drop_empty_tracks && evs.iter().all(|e| e.payload.is_meta_end_of_track()) {
            continue;
        }
        let next_idx = output_tracks.len();
        match key {
            OutputTrackKey::ChannelGlobal(ch) => {
                let resolved =
                    resolve_track_notes(evs, 0, song_end_tick, config, &mut diagnostics)?;
                total_resolved_notes += resolved.spans.len();
                total_auto_closed += resolved.auto_closed;
                total_dropped_on += resolved.dropped_on;
                total_dropped_off += resolved.dropped_off;
                total_kept_off += resolved.kept_off;
                total_overlap_closed += resolved.overlap_closed;
                if let Some(last) = resolved.events.last()
                    && last.tick > song_end_tick
                {
                    song_end_tick = last.tick;
                }
                output_tracks.push(OutputTrack {
                    index: next_idx,
                    role: TrackRole::ChannelTrack,
                    name: channel_display_name(ch, None),
                    channel: Some(ch),
                    source_track_index: None,
                    is_drum_channel: ch == DRUM_MIDI_CHANNEL,
                    events: resolved.events,
                    note_spans: resolved.spans,
                });
            }
            OutputTrackKey::ChannelPerSource {
                source_track_index,
                channel,
            } => {
                let resolved = resolve_track_notes(
                    evs,
                    source_track_index,
                    song_end_tick,
                    config,
                    &mut diagnostics,
                )?;
                total_resolved_notes += resolved.spans.len();
                total_auto_closed += resolved.auto_closed;
                total_dropped_on += resolved.dropped_on;
                total_dropped_off += resolved.dropped_off;
                total_kept_off += resolved.kept_off;
                total_overlap_closed += resolved.overlap_closed;
                if let Some(last) = resolved.events.last()
                    && last.tick > song_end_tick
                {
                    song_end_tick = last.tick;
                }
                let src_name = source_track_names
                    .get(&source_track_index)
                    .map(String::as_str);
                output_tracks.push(OutputTrack {
                    index: next_idx,
                    role: TrackRole::ChannelTrack,
                    name: channel_display_name(channel, src_name),
                    channel: Some(channel),
                    source_track_index: Some(source_track_index),
                    is_drum_channel: channel == DRUM_MIDI_CHANNEL,
                    events: resolved.events,
                    note_spans: resolved.spans,
                });
            }
            OutputTrackKey::SysEx(source_track_index) => {
                sort_events(&mut evs);
                ensure_end_of_track(&mut evs);
                let name = format!("轨道 {} 系统专属消息", source_track_index);
                output_tracks.push(OutputTrack {
                    index: next_idx,
                    role: TrackRole::SystemExclusive,
                    name,
                    channel: None,
                    source_track_index: Some(source_track_index),
                    is_drum_channel: false,
                    events: evs,
                    note_spans: Vec::new(),
                });
            }
            OutputTrackKey::LocalMeta(source_track_index) => {
                for ev in &evs {
                    if let MidiEventPayload::Meta(kind) = &ev.payload {
                        meta_attributions.push(MetaAttributionRecord {
                            source_track_index,
                            target_track_index: next_idx,
                            tick: ev.tick,
                            meta_label: meta_label(kind),
                            moved_to_track0: false,
                            deduplicated: false,
                        });
                    }
                }
                sort_events(&mut evs);
                ensure_end_of_track(&mut evs);
                let name = match source_track_names.get(&source_track_index) {
                    Some(src_name) => format!("{} 局部元事件", src_name),
                    None => format!("轨道 {} 局部元事件", source_track_index),
                };
                output_tracks.push(OutputTrack {
                    index: next_idx,
                    role: TrackRole::TrackLocalMetaOnly,
                    name,
                    channel: None,
                    source_track_index: Some(source_track_index),
                    is_drum_channel: false,
                    events: evs,
                    note_spans: Vec::new(),
                });
            }
        }
    }

    if config.max_output_tracks > 0 && output_tracks.len() > config.max_output_tracks {
        return Err(SplitterError::TrackCountLimitExceeded {
            actual: output_tracks.len(),
            limit: config.max_output_tracks,
        });
    }

    let fingerprint = compute_fingerprint(&output_tracks, config.target_ppq);
    let report = SplitReport {
        source_format: document.format,
        source_ppq: document.ppq,
        target_ppq: config.target_ppq,
        output_format: SmfFormat::Type1,
        song_end_tick,
        output_track_count: output_tracks.len(),
        active_channels,
        moved_global_meta_count,
        deduplicated_meta_count,
        resolved_note_count: total_resolved_notes,
        auto_closed_note_on_count: total_auto_closed,
        dropped_note_on_count: total_dropped_on,
        dropped_orphan_note_off_count: total_dropped_off,
        kept_orphan_note_off_count: total_kept_off,
        overlap_closed_count: total_overlap_closed,
        zero_velocity_note_on_count: zero_velocity_count,
        max_ppq_rounding_error_ticks: max_rounding_error,
        fingerprint,
    };

    Ok(SplitResult {
        tracks: output_tracks,
        meta_attributions,
        diagnostics,
        report,
    })
}

#[cfg(test)]
mod tests;
