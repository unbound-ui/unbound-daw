use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_DEFAULT_EVENTS: usize = 4096;
const MAX_DEFAULT_TRACKS: usize = 256;
const MAX_DEFAULT_CLIPS_PER_TRACK: usize = 1024;
const MAX_DEFAULT_NOTES_PER_CLIP: usize = 8192;
const MAX_DEFAULT_LOCKS: usize = 2048;
const MAX_DEFAULT_HISTORY: usize = 64;
const MIN_BPM_MILLIS: u32 = 20_000;
const MAX_BPM_MILLIS: u32 = 400_000;
const MAX_AUDIO_SHIFT_LIMIT: i8 = 24;
const MIN_TICKS_PER_QUARTER: u64 = 24;
const MAX_TICKS_PER_QUARTER: u64 = 15_360;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressionSnapError {
    InvalidTickRange {
        start: u64,
        end: u64,
    },
    InvalidMidiNote {
        value: u8,
    },
    InvalidPitchClass {
        semitone: u8,
    },
    InvalidOctave {
        octave: i8,
    },
    InvalidBpmMillis {
        bpm_millis: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTicksPerQuarter {
        tpq: u64,
    },
    InvalidTransposeAmount {
        semitones: i8,
    },
    InvalidAudioShiftLimit {
        semitones: i8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidConfidence {
        confidence_bps: u16,
    },
    InvalidGainDb {
        tenths_db: i16,
    },
    InvalidScaleDegree {
        degree: u8,
    },
    InvalidPitchBounds {
        min_note: u8,
        max_note: u8,
    },
    InvalidMinDuration {
        ticks: u64,
    },
    InvalidCrossfade {
        ticks: u64,
    },
    InvalidAccentStrength {
        strength: u8,
    },
    InvalidTensionWeight {
        weight: u32,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateChordEventId {
        id: u64,
    },
    MissingChordEventId {
        id: u64,
    },
    OverlappingChordEvent {
        id: u64,
        existing_id: u64,
    },
    DuplicateMarkerId {
        id: u64,
    },
    MissingMarkerId {
        id: u64,
    },
    DuplicateTrackId {
        id: u64,
    },
    MissingTrackId {
        id: u64,
    },
    DuplicateClipId {
        id: u64,
    },
    MissingClipId {
        id: u64,
    },
    DuplicateNoteId {
        id: u64,
    },
    MissingNoteId {
        id: u64,
    },
    DuplicateLockId {
        id: u64,
    },
    MissingLockId {
        id: u64,
    },
    TrackKindMismatch {
        track_id: u64,
        expected: &'static str,
    },
    ClipTrackMismatch {
        clip_id: u64,
        expected_track_id: u64,
        actual_track_id: u64,
    },
    NoteOutsideClipRange {
        note_id: u64,
        clip_id: u64,
    },
    CapacityExceeded {
        kind: &'static str,
        limit: usize,
    },
    EmptyProgression,
    NoHistoryAvailable {
        direction: &'static str,
    },
    SnapshotVersionMismatch {
        expected: u64,
        actual: u64,
    },
    ChordEventLocked {
        id: u64,
    },
    TrackLocked {
        id: u64,
    },
    ClipLocked {
        id: u64,
    },
    InvalidMergeSelection {
        first_id: u64,
        second_id: u64,
    },
    SplitPointOutsideRange {
        tick: u64,
        start: u64,
        end: u64,
    },
    InvalidLockPriority {
        priority: u16,
    },
    UnsupportedModeForTrackKind {
        mode: &'static str,
        kind: &'static str,
    },
    InvalidVoicingSpread {
        spread: u8,
    },
}

impl fmt::Display for ProgressionSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickRange { start, end } => {
                write!(f, "无效时间范围：起始 {start} 必须小于结束 {end}")
            }
            Self::InvalidMidiNote { value } => {
                write!(f, "无效 MIDI 音符编号：{value}，有效范围为 0 到 127")
            }
            Self::InvalidPitchClass { semitone } => {
                write!(f, "无效音级半音值：{semitone}，有效范围为 0 到 11")
            }
            Self::InvalidOctave { octave } => {
                write!(f, "无效八度编号：{octave}，有效范围为 -1 到 9")
            }
            Self::InvalidBpmMillis { bpm_millis } => {
                write!(f, "无效速度值（千分之一拍每分）：{bpm_millis}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效拍号：{numerator}/{denominator}")
            }
            Self::InvalidTicksPerQuarter { tpq } => {
                write!(f, "无效四分音符刻度数：{tpq}")
            }
            Self::InvalidTransposeAmount { semitones } => {
                write!(f, "无效转调半音数：{semitones}，有效范围为 -48 到 48")
            }
            Self::InvalidAudioShiftLimit { semitones } => {
                write!(
                    f,
                    "无效音频变调上限：{semitones}，有效范围为 0 到 {MAX_AUDIO_SHIFT_LIMIT}"
                )
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效力度值：{velocity}，有效范围为 1 到 127")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "无效 MIDI 通道：{channel}，有效范围为 0 到 15")
            }
            Self::InvalidConfidence { confidence_bps } => {
                write!(
                    f,
                    "无效音高检测置信度：{confidence_bps}，有效范围为 0 到 10000"
                )
            }
            Self::InvalidGainDb { tenths_db } => {
                write!(f, "无效音频切片增益（0.1dB）：{tenths_db}")
            }
            Self::InvalidScaleDegree { degree } => {
                write!(f, "无效音阶级数：{degree}，有效范围为 1 到 7")
            }
            Self::InvalidPitchBounds { min_note, max_note } => {
                write!(f, "无效音域上下限：最低 {min_note} 高于最高 {max_note}")
            }
            Self::InvalidMinDuration { ticks } => {
                write!(f, "无效最小音符时长：{ticks}")
            }
            Self::InvalidCrossfade { ticks } => {
                write!(f, "无效交叉淡化时长：{ticks}")
            }
            Self::InvalidAccentStrength { strength } => {
                write!(f, "无效重音强度：{strength}，有效范围为 0 到 100")
            }
            Self::InvalidTensionWeight { weight } => {
                write!(f, "无效声部张力权重：{weight}")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "必填标识字段为空：{field}")
            }
            Self::DuplicateChordEventId { id } => {
                write!(f, "和弦进行事件编号重复：{id}")
            }
            Self::MissingChordEventId { id } => {
                write!(f, "未找到和弦进行事件：{id}")
            }
            Self::OverlappingChordEvent { id, existing_id } => {
                write!(f, "和弦进行事件 {id} 与既有事件 {existing_id} 时间区间重叠")
            }
            Self::DuplicateMarkerId { id } => {
                write!(f, "调号标记编号重复：{id}")
            }
            Self::MissingMarkerId { id } => {
                write!(f, "未找到调号标记：{id}")
            }
            Self::DuplicateTrackId { id } => {
                write!(f, "轨道编号重复：{id}")
            }
            Self::MissingTrackId { id } => {
                write!(f, "未找到轨道：{id}")
            }
            Self::DuplicateClipId { id } => {
                write!(f, "片段编号重复：{id}")
            }
            Self::MissingClipId { id } => {
                write!(f, "未找到片段：{id}")
            }
            Self::DuplicateNoteId { id } => {
                write!(f, "音符或音频切片编号重复：{id}")
            }
            Self::MissingNoteId { id } => {
                write!(f, "未找到音符或音频切片：{id}")
            }
            Self::DuplicateLockId { id } => {
                write!(f, "局部锁定规则编号重复：{id}")
            }
            Self::MissingLockId { id } => {
                write!(f, "未找到局部锁定规则：{id}")
            }
            Self::TrackKindMismatch { track_id, expected } => {
                write!(f, "轨道 {track_id} 类型不匹配，期望：{expected}")
            }
            Self::ClipTrackMismatch {
                clip_id,
                expected_track_id,
                actual_track_id,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 归属轨道不匹配：期望 {expected_track_id}，实际 {actual_track_id}"
                )
            }
            Self::NoteOutsideClipRange { note_id, clip_id } => {
                write!(f, "事件 {note_id} 超出片段 {clip_id} 的时间范围")
            }
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{kind}数量超出上限：{limit}")
            }
            Self::EmptyProgression => {
                write!(f, "和弦进行轨为空，无法执行吸附求解")
            }
            Self::NoHistoryAvailable { direction } => {
                write!(f, "当前没有可用的{direction}历史快照")
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                write!(f, "快照版本不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ChordEventLocked { id } => {
                write!(f, "和弦进行事件 {id} 处于锁定状态，禁止修改")
            }
            Self::TrackLocked { id } => {
                write!(f, "轨道 {id} 处于锁定状态，禁止修改")
            }
            Self::ClipLocked { id } => {
                write!(f, "片段 {id} 处于锁定状态，禁止修改")
            }
            Self::InvalidMergeSelection {
                first_id,
                second_id,
            } => {
                write!(f, "无法合并非相邻和弦事件：{first_id} 与 {second_id}")
            }
            Self::SplitPointOutsideRange { tick, start, end } => {
                write!(f, "切分位置 {tick} 必须严格位于区间 ({start}, {end}) 内")
            }
            Self::InvalidLockPriority { priority } => {
                write!(f, "无效锁定优先级：{priority}")
            }
            Self::UnsupportedModeForTrackKind { mode, kind } => {
                write!(f, "轨道类型 {kind} 不支持跟随模式：{mode}")
            }
            Self::InvalidVoicingSpread { spread } => {
                write!(f, "无效声部展开宽度：{spread}，有效范围为 0 到 24")
            }
        }
    }
}

impl std::error::Error for ProgressionSnapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChordEventId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LockId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickRange {
    pub start: u64,
    pub end: u64,
}

impl TickRange {
    pub fn new(start: u64, end: u64) -> Result<Self, ProgressionSnapError> {
        if start >= end {
            return Err(ProgressionSnapError::InvalidTickRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn duration(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start && tick < self.end
    }

    pub fn contains_range(&self, other: Self) -> bool {
        other.start >= self.start && other.end <= self.end
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
        let s = self.start.max(other.start);
        let e = self.end.min(other.end);
        if s < e {
            Some(Self { start: s, end: e })
        } else {
            None
        }
    }

    pub fn shifted_by(&self, delta: i64) -> Result<Self, ProgressionSnapError> {
        let s = if delta >= 0 {
            self.start.checked_add(delta as u64)
        } else {
            self.start.checked_sub(delta.unsigned_abs())
        };
        let e = if delta >= 0 {
            self.end.checked_add(delta as u64)
        } else {
            self.end.checked_sub(delta.unsigned_abs())
        };
        match (s, e) {
            (Some(start), Some(end)) => Self::new(start, end),
            _ => Err(ProgressionSnapError::InvalidTickRange {
                start: self.start,
                end: self.end,
            }),
        }
    }

    pub fn split_at(&self, tick: u64) -> Result<(Self, Self), ProgressionSnapError> {
        if tick <= self.start || tick >= self.end {
            return Err(ProgressionSnapError::SplitPointOutsideRange {
                tick,
                start: self.start,
                end: self.end,
            });
        }
        Ok((
            Self {
                start: self.start,
                end: tick,
            },
            Self {
                start: tick,
                end: self.end,
            },
        ))
    }

    pub fn is_adjacent_before(&self, other: Self) -> bool {
        self.end == other.start
    }

    pub fn union_bounds(&self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C = 0,
    Cs = 1,
    D = 2,
    Ds = 3,
    E = 4,
    F = 5,
    Fs = 6,
    G = 7,
    Gs = 8,
    A = 9,
    As = 10,
    B = 11,
}

impl PitchClass {
    pub fn from_semitone(semitone: u8) -> Result<Self, ProgressionSnapError> {
        match semitone {
            0 => Ok(Self::C),
            1 => Ok(Self::Cs),
            2 => Ok(Self::D),
            3 => Ok(Self::Ds),
            4 => Ok(Self::E),
            5 => Ok(Self::F),
            6 => Ok(Self::Fs),
            7 => Ok(Self::G),
            8 => Ok(Self::Gs),
            9 => Ok(Self::A),
            10 => Ok(Self::As),
            11 => Ok(Self::B),
            _ => Err(ProgressionSnapError::InvalidPitchClass { semitone }),
        }
    }

    pub fn from_semitone_mod(semitone: i32) -> Self {
        let m = semitone.rem_euclid(12) as u8;
        match m {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    pub fn semitone(&self) -> u8 {
        *self as u8
    }

    pub fn transpose(&self, semitones: i8) -> Self {
        Self::from_semitone_mod(i32::from(self.semitone()) + i32::from(semitones))
    }

    pub fn interval_up_to(&self, target: Self) -> u8 {
        let diff = i32::from(target.semitone()) - i32::from(self.semitone());
        diff.rem_euclid(12) as u8
    }

    pub fn shortest_signed_delta(&self, target: Self) -> i8 {
        let up = self.interval_up_to(target) as i8;
        if up > 6 { up - 12 } else { up }
    }

    pub fn sharp_name(&self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "C#",
            Self::D => "D",
            Self::Ds => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "G#",
            Self::A => "A",
            Self::As => "A#",
            Self::B => "B",
        }
    }

    pub fn flat_name(&self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "Db",
            Self::D => "D",
            Self::Ds => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "Gb",
            Self::G => "G",
            Self::Gs => "Ab",
            Self::A => "A",
            Self::As => "Bb",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNote(u8);

impl MidiNote {
    pub fn new(value: u8) -> Result<Self, ProgressionSnapError> {
        if value > 127 {
            return Err(ProgressionSnapError::InvalidMidiNote { value });
        }
        Ok(Self(value))
    }

    pub fn from_pc_octave(pc: PitchClass, octave: i8) -> Result<Self, ProgressionSnapError> {
        if !(-1..=9).contains(&octave) {
            return Err(ProgressionSnapError::InvalidOctave { octave });
        }
        let raw = (i16::from(octave) + 1) * 12 + i16::from(pc.semitone());
        if !(0..=127).contains(&raw) {
            return Err(ProgressionSnapError::InvalidMidiNote {
                value: raw.clamp(0, 255) as u8,
            });
        }
        Ok(Self(raw as u8))
    }

    pub fn value(&self) -> u8 {
        self.0
    }

    pub fn pitch_class(&self) -> PitchClass {
        PitchClass::from_semitone_mod(i32::from(self.0))
    }

    pub fn octave(&self) -> i8 {
        (i16::from(self.0) / 12 - 1) as i8
    }

    pub fn transpose_clamped(&self, semitones: i8, min_note: u8, max_note: u8) -> Self {
        let raw = i16::from(self.0) + i16::from(semitones);
        let lo = i16::from(min_note.min(max_note).min(127));
        let hi = i16::from(max_note.max(min_note).min(127));
        Self(raw.clamp(lo, hi) as u8)
    }

    pub fn transpose_checked(&self, semitones: i8) -> Result<Self, ProgressionSnapError> {
        let raw = i16::from(self.0) + i16::from(semitones);
        if !(0..=127).contains(&raw) {
            return Err(ProgressionSnapError::InvalidMidiNote {
                value: raw.clamp(0, 255) as u8,
            });
        }
        Ok(Self(raw as u8))
    }

    pub fn distance_to(&self, other: Self) -> u8 {
        self.0.abs_diff(other.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Sus2,
    Sus4,
    Add9,
    Minor9,
    Major9,
    Dominant9,
    Power5,
    Sixth,
    MinorSixth,
}

impl ChordQuality {
    pub fn intervals(&self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Add9 => &[0, 4, 7, 2],
            Self::Minor9 => &[0, 3, 7, 10, 2],
            Self::Major9 => &[0, 4, 7, 11, 2],
            Self::Dominant9 => &[0, 4, 7, 10, 2],
            Self::Power5 => &[0, 7],
            Self::Sixth => &[0, 4, 7, 9],
            Self::MinorSixth => &[0, 3, 7, 9],
        }
    }

    pub fn symbol_suffix(&self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Add9 => "add9",
            Self::Minor9 => "m9",
            Self::Major9 => "maj9",
            Self::Dominant9 => "9",
            Self::Power5 => "5",
            Self::Sixth => "6",
            Self::MinorSixth => "m6",
        }
    }

    pub fn tension_score(&self) -> u16 {
        match self {
            Self::Power5 => 5,
            Self::Major => 10,
            Self::Minor => 14,
            Self::Sixth => 18,
            Self::MinorSixth => 22,
            Self::Sus2 => 20,
            Self::Sus4 => 24,
            Self::Add9 => 26,
            Self::Major7 => 28,
            Self::Minor7 => 30,
            Self::Major9 => 34,
            Self::Minor9 => 36,
            Self::Dominant7 => 48,
            Self::Dominant9 => 52,
            Self::Augmented => 58,
            Self::Diminished => 62,
            Self::HalfDiminished7 => 68,
            Self::Diminished7 => 74,
        }
    }

    pub fn is_minor_family(&self) -> bool {
        matches!(
            self,
            Self::Minor | Self::Minor7 | Self::Minor9 | Self::MinorSixth | Self::HalfDiminished7
        )
    }

    pub fn is_dominant_family(&self) -> bool {
        matches!(self, Self::Dominant7 | Self::Dominant9)
    }

    pub fn is_suspended(&self) -> bool {
        matches!(self, Self::Sus2 | Self::Sus4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    WholeTone,
    Chromatic,
}

impl ScaleKind {
    pub fn intervals(&self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::PentatonicMajor => &[0, 2, 4, 7, 9],
            Self::PentatonicMinor => &[0, 3, 5, 7, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::WholeTone => &[0, 2, 4, 6, 8, 10],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }

    pub fn display_name_zh(&self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音音阶",
            Self::Chromatic => "半音音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicalKey {
    pub tonic: PitchClass,
    pub scale: ScaleKind,
}

impl MusicalKey {
    pub fn new(tonic: PitchClass, scale: ScaleKind) -> Self {
        Self { tonic, scale }
    }

    pub fn pitch_classes(&self) -> BTreeSet<PitchClass> {
        self.scale
            .intervals()
            .iter()
            .map(|interval| self.tonic.transpose(*interval as i8))
            .collect()
    }

    pub fn contains_pc(&self, pc: PitchClass) -> bool {
        let interval = self.tonic.interval_up_to(pc);
        self.scale.intervals().contains(&interval)
    }

    pub fn degree_of(&self, pc: PitchClass) -> Option<u8> {
        let interval = self.tonic.interval_up_to(pc);
        self.scale
            .intervals()
            .iter()
            .position(|v| *v == interval)
            .map(|idx| (idx + 1) as u8)
    }

    pub fn diatonic_triad(&self, degree: u8) -> Result<ChordSymbol, ProgressionSnapError> {
        if !(1..=7).contains(&degree) {
            return Err(ProgressionSnapError::InvalidScaleDegree { degree });
        }
        let intervals = self.scale.intervals();
        if intervals.len() < 7 {
            let idx = ((degree - 1) as usize) % intervals.len();
            let root = self.tonic.transpose(intervals[idx] as i8);
            return Ok(ChordSymbol::new(root, ChordQuality::Power5));
        }
        let i0 = ((degree - 1) as usize) % intervals.len();
        let i2 = (i0 + 2) % intervals.len();
        let i4 = (i0 + 4) % intervals.len();
        let root = self.tonic.transpose(intervals[i0] as i8);
        let third = self.tonic.transpose(intervals[i2] as i8);
        let fifth = self.tonic.transpose(intervals[i4] as i8);
        let d3 = root.interval_up_to(third);
        let d5 = root.interval_up_to(fifth);
        let quality = match (d3, d5) {
            (4, 7) => ChordQuality::Major,
            (3, 7) => ChordQuality::Minor,
            (3, 6) => ChordQuality::Diminished,
            (4, 8) => ChordQuality::Augmented,
            _ => ChordQuality::Power5,
        };
        Ok(ChordSymbol::new(root, quality))
    }

    pub fn relative_key(&self) -> Self {
        match self.scale {
            ScaleKind::Major => Self {
                tonic: self.tonic.transpose(-3),
                scale: ScaleKind::NaturalMinor,
            },
            ScaleKind::NaturalMinor => Self {
                tonic: self.tonic.transpose(3),
                scale: ScaleKind::Major,
            },
            _ => *self,
        }
    }

    pub fn parallel_key(&self) -> Self {
        match self.scale {
            ScaleKind::Major => Self {
                tonic: self.tonic,
                scale: ScaleKind::NaturalMinor,
            },
            ScaleKind::NaturalMinor => Self {
                tonic: self.tonic,
                scale: ScaleKind::Major,
            },
            _ => *self,
        }
    }

    pub fn transpose(&self, semitones: i8) -> Result<Self, ProgressionSnapError> {
        validate_transpose(semitones)?;
        Ok(Self {
            tonic: self.tonic.transpose(semitones),
            scale: self.scale,
        })
    }

    pub fn label_zh(&self) -> String {
        format!(
            "{}{}",
            self.tonic.sharp_name(),
            self.scale.display_name_zh()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub inversion: u8,
    pub voicing_spread: u8,
}

impl ChordSymbol {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass: None,
            inversion: 0,
            voicing_spread: 12,
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass = Some(bass);
        self
    }

    pub fn with_inversion(mut self, inversion: u8) -> Self {
        self.inversion = inversion;
        self
    }

    pub fn with_voicing_spread(mut self, spread: u8) -> Result<Self, ProgressionSnapError> {
        if spread > 24 {
            return Err(ProgressionSnapError::InvalidVoicingSpread { spread });
        }
        self.voicing_spread = spread;
        Ok(self)
    }

    pub fn chord_pitch_classes(&self) -> BTreeSet<PitchClass> {
        let mut set: BTreeSet<PitchClass> = self
            .quality
            .intervals()
            .iter()
            .map(|interval| self.root.transpose(*interval as i8))
            .collect();
        if let Some(bass_pc) = self.bass {
            set.insert(bass_pc);
        }
        set
    }

    pub fn effective_bass(&self) -> PitchClass {
        if let Some(b) = self.bass {
            return b;
        }
        let intervals = self.quality.intervals();
        if intervals.is_empty() {
            return self.root;
        }
        let idx = (self.inversion as usize) % intervals.len();
        self.root.transpose(intervals[idx] as i8)
    }

    pub fn contains_pitch_class(&self, pc: PitchClass) -> bool {
        self.chord_pitch_classes().contains(&pc)
    }

    pub fn transpose(&self, semitones: i8) -> Result<Self, ProgressionSnapError> {
        validate_transpose(semitones)?;
        Ok(Self {
            root: self.root.transpose(semitones),
            quality: self.quality,
            bass: self.bass.map(|b| b.transpose(semitones)),
            inversion: self.inversion,
            voicing_spread: self.voicing_spread,
        })
    }

    pub fn common_tone_count(&self, other: &Self) -> usize {
        let a = self.chord_pitch_classes();
        let b = other.chord_pitch_classes();
        a.intersection(&b).count()
    }

    pub fn common_tone_ratio_bps(&self, other: &Self) -> u16 {
        let a = self.chord_pitch_classes();
        let b = other.chord_pitch_classes();
        let denom = a.len().max(b.len());
        if denom == 0 {
            return 10_000;
        }
        ((a.intersection(&b).count() * 10_000) / denom) as u16
    }

    pub fn voice_leading_cost(&self, next: &Self) -> u32 {
        let from_pcs = self.chord_pitch_classes();
        let to_pcs = next.chord_pitch_classes();
        let mut total = 0u32;
        for pc in &from_pcs {
            let best = to_pcs
                .iter()
                .map(|target| pc.shortest_signed_delta(*target).unsigned_abs() as u32)
                .min()
                .unwrap_or(0);
            total = total.saturating_add(best);
        }
        let bass_delta = self
            .effective_bass()
            .shortest_signed_delta(next.effective_bass())
            .unsigned_abs() as u32;
        total.saturating_add(bass_delta)
    }

    pub fn format_label(&self) -> String {
        match self.bass {
            Some(bass_pc) if bass_pc != self.root => {
                format!(
                    "{}{}/{}",
                    self.root.sharp_name(),
                    self.quality.symbol_suffix(),
                    bass_pc.sharp_name()
                )
            }
            _ => format!("{}{}", self.root.sharp_name(), self.quality.symbol_suffix()),
        }
    }

    pub fn is_diatonic_in(&self, key: MusicalKey) -> bool {
        let key_pcs = key.pitch_classes();
        self.chord_pitch_classes()
            .iter()
            .all(|pc| key_pcs.contains(pc))
    }

    pub fn roman_numeral_in_key(&self, key: MusicalKey) -> String {
        let base = match key.degree_of(self.root) {
            Some(1) => "I",
            Some(2) => "II",
            Some(3) => "III",
            Some(4) => "IV",
            Some(5) => "V",
            Some(6) => "VI",
            Some(7) => "VII",
            _ => "?",
        };
        let cased = if self.quality.is_minor_family()
            || matches!(
                self.quality,
                ChordQuality::Diminished | ChordQuality::Diminished7
            ) {
            base.to_ascii_lowercase()
        } else {
            base.to_string()
        };
        format!("{cased}{}", self.quality.symbol_suffix())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub ticks_per_quarter: u64,
}

impl TimeSignature {
    pub fn new(
        numerator: u8,
        denominator: u8,
        ticks_per_quarter: u64,
    ) -> Result<Self, ProgressionSnapError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(ProgressionSnapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if !(MIN_TICKS_PER_QUARTER..=MAX_TICKS_PER_QUARTER).contains(&ticks_per_quarter) {
            return Err(ProgressionSnapError::InvalidTicksPerQuarter {
                tpq: ticks_per_quarter,
            });
        }
        Ok(Self {
            numerator,
            denominator,
            ticks_per_quarter,
        })
    }

    pub fn standard_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
            ticks_per_quarter: 480,
        }
    }

    pub fn ticks_per_beat(&self) -> u64 {
        (self.ticks_per_quarter * 4) / u64::from(self.denominator)
    }

    pub fn ticks_per_bar(&self) -> u64 {
        self.ticks_per_beat()
            .saturating_mul(u64::from(self.numerator))
    }

    pub fn bar_beat_tick(&self, tick: u64) -> (u64, u64, u64) {
        let bar_ticks = self.ticks_per_bar().max(1);
        let beat_ticks = self.ticks_per_beat().max(1);
        let bar = tick / bar_ticks + 1;
        let rem = tick % bar_ticks;
        let beat = rem / beat_ticks + 1;
        let sub_tick = rem % beat_ticks;
        (bar, beat, sub_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapDirection {
    Nearest,
    Down,
    Up,
    NearestPreferDown,
    NearestPreferUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceLeadingPolicy {
    PreserveContour,
    MinimalMovement,
    BassAnchor,
    KeepCommonTones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    Midi,
    Audio,
}

impl TrackKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Midi => "MIDI 轨",
            Self::Audio => "音频轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowMode {
    Off,
    RootOnly,
    Scale,
    ChordTones,
}

impl FollowMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::RootOnly => "仅根音",
            Self::Scale => "音阶",
            Self::ChordTones => "和弦内音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioPitchAlgorithm {
    ElasticTime,
    FormantPreserve,
    TransientSafe,
    MonoBass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetriggerMode {
    None,
    CutAndRetrigger,
    Crossfade,
    SustainOverlap,
    TieIfCommonTone,
    QuantizeToGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockScope {
    TrackAll,
    ClipRange,
    NoteSet,
    PitchRange,
    BeatWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocalLockReason {
    UserManual,
    VocalMelody,
    DrumTransient,
    PedalPoint,
    SoundEffect,
    HarmonicTension,
}

impl LocalLockReason {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::UserManual => "用户手动锁定",
            Self::VocalMelody => "主唱旋律保护",
            Self::DrumTransient => "打击乐瞬态保护",
            Self::PedalPoint => "持续低音锁定",
            Self::SoundEffect => "音效免转调",
            Self::HarmonicTension => "有意张力保留",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictResolution {
    LocalLockWins,
    GlobalProgressionWins,
    SkipLockedNotes,
    SplitAtBoundary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionChordEvent {
    pub id: ChordEventId,
    pub range: TickRange,
    pub chord: ChordSymbol,
    pub key_override: Option<MusicalKey>,
    pub label: String,
    pub accent_strength: u8,
    pub retrigger_override: Option<RetriggerMode>,
    pub locked: bool,
    pub tags: BTreeSet<String>,
}

impl ProgressionChordEvent {
    pub fn new(
        id: ChordEventId,
        range: TickRange,
        chord: ChordSymbol,
        label: impl Into<String>,
    ) -> Result<Self, ProgressionSnapError> {
        let label_str = label.into();
        let final_label = if label_str.trim().is_empty() {
            chord.format_label()
        } else {
            label_str
        };
        Ok(Self {
            id,
            range,
            chord,
            key_override: None,
            label: final_label,
            accent_strength: 60,
            retrigger_override: None,
            locked: false,
            tags: BTreeSet::new(),
        })
    }

    pub fn with_accent(mut self, strength: u8) -> Result<Self, ProgressionSnapError> {
        if strength > 100 {
            return Err(ProgressionSnapError::InvalidAccentStrength { strength });
        }
        self.accent_strength = strength;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChangeMarker {
    pub id: MarkerId,
    pub tick: u64,
    pub key: MusicalKey,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionTrack {
    pub name: String,
    pub time_sig: TimeSignature,
    pub default_key: MusicalKey,
    pub bpm_millis: u32,
    pub events: BTreeMap<ChordEventId, ProgressionChordEvent>,
    pub key_changes: BTreeMap<MarkerId, KeyChangeMarker>,
    pub max_events: usize,
}

impl ProgressionTrack {
    pub fn new(
        name: impl Into<String>,
        time_sig: TimeSignature,
        default_key: MusicalKey,
        bpm_millis: u32,
    ) -> Result<Self, ProgressionSnapError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(ProgressionSnapError::EmptyIdentifier {
                field: "进行轨名称",
            });
        }
        if !(MIN_BPM_MILLIS..=MAX_BPM_MILLIS).contains(&bpm_millis) {
            return Err(ProgressionSnapError::InvalidBpmMillis { bpm_millis });
        }
        Ok(Self {
            name: name_str,
            time_sig,
            default_key,
            bpm_millis,
            events: BTreeMap::new(),
            key_changes: BTreeMap::new(),
            max_events: MAX_DEFAULT_EVENTS,
        })
    }

    pub fn add_event(&mut self, event: ProgressionChordEvent) -> Result<(), ProgressionSnapError> {
        if self.events.len() >= self.max_events {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "和弦进行事件",
                limit: self.max_events,
            });
        }
        if self.events.contains_key(&event.id) {
            return Err(ProgressionSnapError::DuplicateChordEventId { id: event.id.0 });
        }
        for existing in self.events.values() {
            if existing.range.overlaps(event.range) {
                return Err(ProgressionSnapError::OverlappingChordEvent {
                    id: event.id.0,
                    existing_id: existing.id.0,
                });
            }
        }
        self.events.insert(event.id, event);
        Ok(())
    }

    pub fn remove_event(
        &mut self,
        id: ChordEventId,
    ) -> Result<ProgressionChordEvent, ProgressionSnapError> {
        let ev = self
            .events
            .get(&id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: id.0 })?;
        if ev.locked {
            return Err(ProgressionSnapError::ChordEventLocked { id: id.0 });
        }
        self.events
            .remove(&id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: id.0 })
    }

    pub fn update_chord(
        &mut self,
        id: ChordEventId,
        chord: ChordSymbol,
    ) -> Result<(), ProgressionSnapError> {
        let ev = self
            .events
            .get_mut(&id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: id.0 })?;
        if ev.locked {
            return Err(ProgressionSnapError::ChordEventLocked { id: id.0 });
        }
        ev.chord = chord;
        ev.label = chord.format_label();
        Ok(())
    }

    pub fn set_event_locked(
        &mut self,
        id: ChordEventId,
        locked: bool,
    ) -> Result<(), ProgressionSnapError> {
        let ev = self
            .events
            .get_mut(&id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: id.0 })?;
        ev.locked = locked;
        Ok(())
    }

    pub fn split_event(
        &mut self,
        id: ChordEventId,
        split_tick: u64,
        new_id: ChordEventId,
    ) -> Result<(), ProgressionSnapError> {
        if self.events.contains_key(&new_id) {
            return Err(ProgressionSnapError::DuplicateChordEventId { id: new_id.0 });
        }
        if self.events.len() >= self.max_events {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "和弦进行事件",
                limit: self.max_events,
            });
        }
        let original = self
            .events
            .get(&id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: id.0 })?
            .clone();
        if original.locked {
            return Err(ProgressionSnapError::ChordEventLocked { id: id.0 });
        }
        let (left, right) = original.range.split_at(split_tick)?;
        let mut right_event = original.clone();
        right_event.id = new_id;
        right_event.range = right;
        if let Some(ev) = self.events.get_mut(&id) {
            ev.range = left;
        }
        self.events.insert(new_id, right_event);
        Ok(())
    }

    pub fn merge_adjacent_events(
        &mut self,
        first_id: ChordEventId,
        second_id: ChordEventId,
    ) -> Result<(), ProgressionSnapError> {
        if first_id == second_id {
            return Err(ProgressionSnapError::InvalidMergeSelection {
                first_id: first_id.0,
                second_id: second_id.0,
            });
        }
        let first = self
            .events
            .get(&first_id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: first_id.0 })?
            .clone();
        let second = self
            .events
            .get(&second_id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: second_id.0 })?
            .clone();
        if first.locked {
            return Err(ProgressionSnapError::ChordEventLocked { id: first_id.0 });
        }
        if second.locked {
            return Err(ProgressionSnapError::ChordEventLocked { id: second_id.0 });
        }
        if !first.range.is_adjacent_before(second.range) {
            return Err(ProgressionSnapError::InvalidMergeSelection {
                first_id: first_id.0,
                second_id: second_id.0,
            });
        }
        if let Some(ev) = self.events.get_mut(&first_id) {
            ev.range = first.range.union_bounds(second.range);
            for tag in second.tags {
                ev.tags.insert(tag);
            }
        }
        self.events.remove(&second_id);
        Ok(())
    }

    pub fn add_key_change(&mut self, marker: KeyChangeMarker) -> Result<(), ProgressionSnapError> {
        if self.key_changes.contains_key(&marker.id) {
            return Err(ProgressionSnapError::DuplicateMarkerId { id: marker.id.0 });
        }
        self.key_changes.insert(marker.id, marker);
        Ok(())
    }

    pub fn remove_key_change(
        &mut self,
        id: MarkerId,
    ) -> Result<KeyChangeMarker, ProgressionSnapError> {
        self.key_changes
            .remove(&id)
            .ok_or(ProgressionSnapError::MissingMarkerId { id: id.0 })
    }

    pub fn ordered_events(&self) -> Vec<&ProgressionChordEvent> {
        let mut list: Vec<&ProgressionChordEvent> = self.events.values().collect();
        list.sort_by_key(|ev| (ev.range.start, ev.range.end, ev.id.0));
        list
    }

    pub fn event_at(&self, tick: u64) -> Option<&ProgressionChordEvent> {
        self.events.values().find(|ev| ev.range.contains_tick(tick))
    }

    pub fn events_overlapping(&self, range: TickRange) -> Vec<&ProgressionChordEvent> {
        let mut matched: Vec<&ProgressionChordEvent> = self
            .events
            .values()
            .filter(|ev| ev.range.overlaps(range))
            .collect();
        matched.sort_by_key(|ev| (ev.range.start, ev.id.0));
        matched
    }

    pub fn active_key_at(&self, tick: u64) -> MusicalKey {
        if let Some(ev) = self.event_at(tick)
            && let Some(override_key) = ev.key_override
        {
            return override_key;
        }
        let mut best_marker: Option<&KeyChangeMarker> = None;
        for marker in self.key_changes.values() {
            if marker.tick <= tick {
                match best_marker {
                    None => best_marker = Some(marker),
                    Some(prev) if marker.tick >= prev.tick => best_marker = Some(marker),
                    _ => {}
                }
            }
        }
        best_marker.map(|m| m.key).unwrap_or(self.default_key)
    }

    pub fn chord_change_points(&self, range: TickRange) -> Vec<u64> {
        let mut points = BTreeSet::new();
        for ev in self.events_overlapping(range) {
            if ev.range.start > range.start && ev.range.start < range.end {
                points.insert(ev.range.start);
            }
        }
        points.into_iter().collect()
    }

    pub fn transpose_all(&mut self, semitones: i8) -> Result<usize, ProgressionSnapError> {
        validate_transpose(semitones)?;
        let mut changed = 0usize;
        for ev in self.events.values_mut() {
            if ev.locked {
                continue;
            }
            ev.chord = ev.chord.transpose(semitones)?;
            if let Some(k) = ev.key_override {
                ev.key_override = Some(k.transpose(semitones)?);
            }
            ev.label = ev.chord.format_label();
            changed += 1;
        }
        for marker in self.key_changes.values_mut() {
            marker.key = marker.key.transpose(semitones)?;
        }
        self.default_key = self.default_key.transpose(semitones)?;
        Ok(changed)
    }

    pub fn total_voice_leading_cost(&self) -> u32 {
        let ordered = self.ordered_events();
        let mut total = 0u32;
        for pair in ordered.windows(2) {
            total = total.saturating_add(pair[0].chord.voice_leading_cost(&pair[1].chord));
        }
        total
    }

    pub fn optimize_inversions(&mut self) -> u32 {
        let ids: Vec<ChordEventId> = self.ordered_events().iter().map(|e| e.id).collect();
        if ids.len() < 2 {
            return 0;
        }
        let mut improvements = 0u32;
        for idx in 1..ids.len() {
            let prev = match self.events.get(&ids[idx - 1]) {
                Some(ev) => ev.chord,
                None => continue,
            };
            let current = match self.events.get(&ids[idx]) {
                Some(ev) if !ev.locked && ev.chord.bass.is_none() => ev.chord,
                _ => continue,
            };
            let count = current.quality.intervals().len().max(1) as u8;
            let mut best_inv = current.inversion;
            let mut best_cost = prev.voice_leading_cost(&current);
            for inv in 0..count {
                let candidate = current.with_inversion(inv);
                let cost = prev.voice_leading_cost(&candidate);
                if cost < best_cost {
                    best_cost = cost;
                    best_inv = inv;
                }
            }
            if best_inv != current.inversion
                && let Some(ev) = self.events.get_mut(&ids[idx])
            {
                ev.chord.inversion = best_inv;
                improvements += 1;
            }
        }
        improvements
    }

    pub fn average_tension_score(&self) -> u16 {
        if self.events.is_empty() {
            return 0;
        }
        let mut weighted_sum = 0u128;
        let mut total_dur = 0u128;
        for ev in self.events.values() {
            let dur = u128::from(ev.range.duration());
            weighted_sum += dur * u128::from(ev.chord.quality.tension_score());
            total_dur += dur;
        }
        if total_dur == 0 {
            0
        } else {
            (weighted_sum / total_dur) as u16
        }
    }

    pub fn non_diatonic_event_ids(&self) -> Vec<ChordEventId> {
        self.ordered_events()
            .into_iter()
            .filter(|ev| !ev.chord.is_diatonic_in(self.active_key_at(ev.range.start)))
            .map(|ev| ev.id)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: NoteId,
    pub note: MidiNote,
    pub original_note: MidiNote,
    pub range: TickRange,
    pub velocity: u8,
    pub channel: u8,
    pub is_drum_excluded: bool,
    pub locked: bool,
}

impl MidiNoteEvent {
    pub fn new(
        id: NoteId,
        note: MidiNote,
        range: TickRange,
        velocity: u8,
        channel: u8,
    ) -> Result<Self, ProgressionSnapError> {
        if velocity == 0 || velocity > 127 {
            return Err(ProgressionSnapError::InvalidVelocity { velocity });
        }
        if channel > 15 {
            return Err(ProgressionSnapError::InvalidChannel { channel });
        }
        Ok(Self {
            id,
            note,
            original_note: note,
            range,
            velocity,
            channel,
            is_drum_excluded: false,
            locked: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSliceEvent {
    pub id: NoteId,
    pub range: TickRange,
    pub detected_root: PitchClass,
    pub original_root: PitchClass,
    pub detected_midi_center: MidiNote,
    pub confidence_bps: u16,
    pub gain_tenths_db: i16,
    pub preserve_formant: bool,
    pub locked: bool,
}

impl AudioSliceEvent {
    pub fn new(
        id: NoteId,
        range: TickRange,
        detected_midi_center: MidiNote,
        confidence_bps: u16,
        gain_tenths_db: i16,
    ) -> Result<Self, ProgressionSnapError> {
        if confidence_bps > 10_000 {
            return Err(ProgressionSnapError::InvalidConfidence { confidence_bps });
        }
        if !(-600..=240).contains(&gain_tenths_db) {
            return Err(ProgressionSnapError::InvalidGainDb {
                tenths_db: gain_tenths_db,
            });
        }
        let pc = detected_midi_center.pitch_class();
        Ok(Self {
            id,
            range,
            detected_root: pc,
            original_root: pc,
            detected_midi_center,
            confidence_bps,
            gain_tenths_db,
            preserve_formant: true,
            locked: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFollowConfig {
    pub mode: FollowMode,
    pub snap_direction: SnapDirection,
    pub voice_leading: VoiceLeadingPolicy,
    pub retrigger_mode: RetriggerMode,
    pub retrigger_quantize_ticks: u64,
    pub crossfade_ticks: u64,
    pub min_note_duration_ticks: u64,
    pub follow_bass_slash: bool,
    pub min_note: u8,
    pub max_note: u8,
    pub preserve_drum_notes: bool,
    pub audio_algorithm: AudioPitchAlgorithm,
    pub max_audio_shift_semitones: i8,
    pub transpose_offset: i8,
    pub velocity_accent_on_change: i8,
    pub common_tone_tie_enabled: bool,
    pub enabled: bool,
}

impl TrackFollowConfig {
    pub fn default_for(kind: TrackKind) -> Self {
        match kind {
            TrackKind::Midi => Self {
                mode: FollowMode::ChordTones,
                snap_direction: SnapDirection::Nearest,
                voice_leading: VoiceLeadingPolicy::MinimalMovement,
                retrigger_mode: RetriggerMode::TieIfCommonTone,
                retrigger_quantize_ticks: 0,
                crossfade_ticks: 0,
                min_note_duration_ticks: 30,
                follow_bass_slash: true,
                min_note: 24,
                max_note: 108,
                preserve_drum_notes: true,
                audio_algorithm: AudioPitchAlgorithm::ElasticTime,
                max_audio_shift_semitones: 12,
                transpose_offset: 0,
                velocity_accent_on_change: 0,
                common_tone_tie_enabled: true,
                enabled: true,
            },
            TrackKind::Audio => Self {
                mode: FollowMode::RootOnly,
                snap_direction: SnapDirection::Nearest,
                voice_leading: VoiceLeadingPolicy::BassAnchor,
                retrigger_mode: RetriggerMode::Crossfade,
                retrigger_quantize_ticks: 0,
                crossfade_ticks: 60,
                min_note_duration_ticks: 120,
                follow_bass_slash: true,
                min_note: 24,
                max_note: 96,
                preserve_drum_notes: false,
                audio_algorithm: AudioPitchAlgorithm::FormantPreserve,
                max_audio_shift_semitones: 7,
                transpose_offset: 0,
                velocity_accent_on_change: 0,
                common_tone_tie_enabled: false,
                enabled: true,
            },
        }
    }

    pub fn validate(&self, kind: TrackKind) -> Result<(), ProgressionSnapError> {
        if self.min_note > self.max_note || self.max_note > 127 {
            return Err(ProgressionSnapError::InvalidPitchBounds {
                min_note: self.min_note,
                max_note: self.max_note,
            });
        }
        if self.min_note_duration_ticks == 0 {
            return Err(ProgressionSnapError::InvalidMinDuration {
                ticks: self.min_note_duration_ticks,
            });
        }
        if self.crossfade_ticks > 4800 {
            return Err(ProgressionSnapError::InvalidCrossfade {
                ticks: self.crossfade_ticks,
            });
        }
        if self.max_audio_shift_semitones < 0
            || self.max_audio_shift_semitones > MAX_AUDIO_SHIFT_LIMIT
        {
            return Err(ProgressionSnapError::InvalidAudioShiftLimit {
                semitones: self.max_audio_shift_semitones,
            });
        }
        validate_transpose(self.transpose_offset)?;
        if kind == TrackKind::Audio && self.mode == FollowMode::ChordTones {
            return Err(ProgressionSnapError::UnsupportedModeForTrackKind {
                mode: self.mode.label_zh(),
                kind: kind.label_zh(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalLockRule {
    pub id: LockId,
    pub scope: LockScope,
    pub track_id: Option<TrackId>,
    pub clip_id: Option<ClipId>,
    pub range: Option<TickRange>,
    pub locked_notes: BTreeSet<NoteId>,
    pub pitch_min: Option<u8>,
    pub pitch_max: Option<u8>,
    pub reason: LocalLockReason,
    pub priority: u16,
    pub enabled: bool,
}

impl LocalLockRule {
    pub fn validate(&self) -> Result<(), ProgressionSnapError> {
        if self.priority > 1000 {
            return Err(ProgressionSnapError::InvalidLockPriority {
                priority: self.priority,
            });
        }
        if let (Some(lo), Some(hi)) = (self.pitch_min, self.pitch_max)
            && (lo > hi || hi > 127)
        {
            return Err(ProgressionSnapError::InvalidPitchBounds {
                min_note: lo,
                max_note: hi,
            });
        }
        Ok(())
    }

    pub fn matches_midi(&self, track_id: TrackId, clip_id: ClipId, note: &MidiNoteEvent) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(target_track) = self.track_id
            && target_track != track_id
        {
            return false;
        }
        if let Some(target_clip) = self.clip_id
            && target_clip != clip_id
        {
            return false;
        }
        match self.scope {
            LockScope::TrackAll => true,
            LockScope::ClipRange | LockScope::BeatWindow => {
                self.range.is_some_and(|r| r.overlaps(note.range))
            }
            LockScope::NoteSet => self.locked_notes.contains(&note.id),
            LockScope::PitchRange => {
                let val = note.note.value();
                let lo = self.pitch_min.unwrap_or(0);
                let hi = self.pitch_max.unwrap_or(127);
                val >= lo && val <= hi && self.range.is_none_or(|r| r.overlaps(note.range))
            }
        }
    }

    pub fn matches_audio(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
        slice: &AudioSliceEvent,
    ) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(target_track) = self.track_id
            && target_track != track_id
        {
            return false;
        }
        if let Some(target_clip) = self.clip_id
            && target_clip != clip_id
        {
            return false;
        }
        match self.scope {
            LockScope::TrackAll => true,
            LockScope::ClipRange | LockScope::BeatWindow => {
                self.range.is_some_and(|r| r.overlaps(slice.range))
            }
            LockScope::NoteSet => self.locked_notes.contains(&slice.id),
            LockScope::PitchRange => {
                let val = slice.detected_midi_center.value();
                let lo = self.pitch_min.unwrap_or(0);
                let hi = self.pitch_max.unwrap_or(127);
                val >= lo && val <= hi && self.range.is_none_or(|r| r.overlaps(slice.range))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub name: String,
    pub range: TickRange,
    pub kind: TrackKind,
    pub midi_notes: BTreeMap<NoteId, MidiNoteEvent>,
    pub audio_slices: BTreeMap<NoteId, AudioSliceEvent>,
    pub follow_override: Option<FollowMode>,
    pub retrigger_override: Option<RetriggerMode>,
    pub locked: bool,
}

impl TimelineClip {
    pub fn new(
        id: ClipId,
        track_id: TrackId,
        name: impl Into<String>,
        range: TickRange,
        kind: TrackKind,
    ) -> Result<Self, ProgressionSnapError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(ProgressionSnapError::EmptyIdentifier {
                field: "片段名称"
            });
        }
        Ok(Self {
            id,
            track_id,
            name: name_str,
            range,
            kind,
            midi_notes: BTreeMap::new(),
            audio_slices: BTreeMap::new(),
            follow_override: None,
            retrigger_override: None,
            locked: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTrack {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub follow_config: TrackFollowConfig,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    pub max_clips: usize,
    pub max_notes_per_clip: usize,
}

impl TimelineTrack {
    pub fn new(
        id: TrackId,
        name: impl Into<String>,
        kind: TrackKind,
    ) -> Result<Self, ProgressionSnapError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(ProgressionSnapError::EmptyIdentifier {
                field: "轨道名称"
            });
        }
        Ok(Self {
            id,
            name: name_str,
            kind,
            follow_config: TrackFollowConfig::default_for(kind),
            clips: BTreeMap::new(),
            muted: false,
            solo: false,
            locked: false,
            max_clips: MAX_DEFAULT_CLIPS_PER_TRACK,
            max_notes_per_clip: MAX_DEFAULT_NOTES_PER_CLIP,
        })
    }

    pub fn set_follow_config(
        &mut self,
        config: TrackFollowConfig,
    ) -> Result<(), ProgressionSnapError> {
        config.validate(self.kind)?;
        self.follow_config = config;
        Ok(())
    }

    pub fn add_clip(&mut self, clip: TimelineClip) -> Result<(), ProgressionSnapError> {
        if self.locked {
            return Err(ProgressionSnapError::TrackLocked { id: self.id.0 });
        }
        if clip.track_id != self.id {
            return Err(ProgressionSnapError::ClipTrackMismatch {
                clip_id: clip.id.0,
                expected_track_id: self.id.0,
                actual_track_id: clip.track_id.0,
            });
        }
        if clip.kind != self.kind {
            return Err(ProgressionSnapError::TrackKindMismatch {
                track_id: self.id.0,
                expected: self.kind.label_zh(),
            });
        }
        if self.clips.len() >= self.max_clips {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "轨道片段",
                limit: self.max_clips,
            });
        }
        if self.clips.contains_key(&clip.id) {
            return Err(ProgressionSnapError::DuplicateClipId { id: clip.id.0 });
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_midi_note(
        &mut self,
        clip_id: ClipId,
        note: MidiNoteEvent,
    ) -> Result<(), ProgressionSnapError> {
        if self.kind != TrackKind::Midi {
            return Err(ProgressionSnapError::TrackKindMismatch {
                track_id: self.id.0,
                expected: TrackKind::Midi.label_zh(),
            });
        }
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ProgressionSnapError::MissingClipId { id: clip_id.0 })?;
        if clip.locked {
            return Err(ProgressionSnapError::ClipLocked { id: clip_id.0 });
        }
        if !clip.range.contains_range(note.range) {
            return Err(ProgressionSnapError::NoteOutsideClipRange {
                note_id: note.id.0,
                clip_id: clip_id.0,
            });
        }
        if clip.midi_notes.len() >= self.max_notes_per_clip {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "片段音符",
                limit: self.max_notes_per_clip,
            });
        }
        if clip.midi_notes.contains_key(&note.id) {
            return Err(ProgressionSnapError::DuplicateNoteId { id: note.id.0 });
        }
        clip.midi_notes.insert(note.id, note);
        Ok(())
    }

    pub fn add_audio_slice(
        &mut self,
        clip_id: ClipId,
        slice: AudioSliceEvent,
    ) -> Result<(), ProgressionSnapError> {
        if self.kind != TrackKind::Audio {
            return Err(ProgressionSnapError::TrackKindMismatch {
                track_id: self.id.0,
                expected: TrackKind::Audio.label_zh(),
            });
        }
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ProgressionSnapError::MissingClipId { id: clip_id.0 })?;
        if clip.locked {
            return Err(ProgressionSnapError::ClipLocked { id: clip_id.0 });
        }
        if !clip.range.contains_range(slice.range) {
            return Err(ProgressionSnapError::NoteOutsideClipRange {
                note_id: slice.id.0,
                clip_id: clip_id.0,
            });
        }
        if clip.audio_slices.len() >= self.max_notes_per_clip {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "片段音频切片",
                limit: self.max_notes_per_clip,
            });
        }
        if clip.audio_slices.contains_key(&slice.id) {
            return Err(ProgressionSnapError::DuplicateNoteId { id: slice.id.0 });
        }
        clip.audio_slices.insert(slice.id, slice);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetriggerSegment {
    pub note_id: NoteId,
    pub segment_index: u32,
    pub range: TickRange,
    pub pitch: MidiNote,
    pub chord_event_id: ChordEventId,
    pub is_retrigger_attack: bool,
    pub is_tied_continuation: bool,
    pub velocity: u8,
    pub crossfade_in_ticks: u64,
    pub crossfade_out_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteSnapOutcome {
    pub note_id: NoteId,
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub original_note: MidiNote,
    pub resolved_note: MidiNote,
    pub semitone_delta: i8,
    pub was_locked: bool,
    pub lock_id: Option<LockId>,
    pub lock_reason: Option<LocalLockReason>,
    pub applied_mode: FollowMode,
    pub chord_event_id: Option<ChordEventId>,
    pub retriggered: bool,
    pub tied_common_tone: bool,
    pub split_segments: Vec<RetriggerSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSliceSnapOutcome {
    pub slice_id: NoteId,
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub original_root: PitchClass,
    pub resolved_root: PitchClass,
    pub semitone_shift: i8,
    pub clamped_by_limit: bool,
    pub was_locked: bool,
    pub lock_id: Option<LockId>,
    pub applied_mode: FollowMode,
    pub chord_event_id: Option<ChordEventId>,
    pub retriggered: bool,
    pub crossfade_ticks: u64,
    pub algorithm: AudioPitchAlgorithm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetriggerEvent {
    pub tick: u64,
    pub chord_event_id: ChordEventId,
    pub previous_chord_id: Option<ChordEventId>,
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub affected_notes: usize,
    pub mode: RetriggerMode,
    pub common_tone_count: usize,
    pub voice_lead_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SnapResolutionReport {
    pub note_outcomes: Vec<NoteSnapOutcome>,
    pub audio_outcomes: Vec<AudioSliceSnapOutcome>,
    pub retrigger_events: Vec<RetriggerEvent>,
    pub skipped_locked_count: usize,
    pub transposed_count: usize,
    pub unchanged_count: usize,
    pub clamped_count: usize,
    pub split_segment_count: usize,
    pub total_voice_lead_cost: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockConflictInfo {
    pub first_lock_id: LockId,
    pub second_lock_id: LockId,
    pub track_id: Option<TrackId>,
    pub overlapping_range: Option<TickRange>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSnapStats {
    pub track_id: TrackId,
    pub track_name: String,
    pub kind: TrackKind,
    pub follow_mode: FollowMode,
    pub total_clips: usize,
    pub total_items: usize,
    pub locked_items: usize,
    pub drum_excluded_items: usize,
    pub active_lock_rules: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionSummary {
    pub event_count: usize,
    pub key_change_count: usize,
    pub total_duration_ticks: u64,
    pub average_tension: u16,
    pub total_voice_lead_cost: u32,
    pub non_diatonic_count: usize,
    pub default_key_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArrangerSnapshot {
    revision: u64,
    progression: ProgressionTrack,
    tracks: BTreeMap<TrackId, TimelineTrack>,
    locks: BTreeMap<LockId, LocalLockRule>,
    conflict_resolution: ConflictResolution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordProgressionArranger {
    pub progression: ProgressionTrack,
    pub tracks: BTreeMap<TrackId, TimelineTrack>,
    pub locks: BTreeMap<LockId, LocalLockRule>,
    pub conflict_resolution: ConflictResolution,
    pub max_tracks: usize,
    pub max_locks: usize,
    pub max_history: usize,
    revision: u64,
    undo_stack: Vec<ArrangerSnapshot>,
    redo_stack: Vec<ArrangerSnapshot>,
}

impl ChordProgressionArranger {
    pub fn new(progression: ProgressionTrack) -> Self {
        Self {
            progression,
            tracks: BTreeMap::new(),
            locks: BTreeMap::new(),
            conflict_resolution: ConflictResolution::LocalLockWins,
            max_tracks: MAX_DEFAULT_TRACKS,
            max_locks: MAX_DEFAULT_LOCKS,
            max_history: MAX_DEFAULT_HISTORY,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn capture_snapshot(&self) -> ArrangerSnapshot {
        ArrangerSnapshot {
            revision: self.revision,
            progression: self.progression.clone(),
            tracks: self.tracks.clone(),
            locks: self.locks.clone(),
            conflict_resolution: self.conflict_resolution,
        }
    }

    fn push_undo_checkpoint(&mut self) {
        let snap = self.capture_snapshot();
        if self.undo_stack.len() >= self.max_history && !self.undo_stack.is_empty() {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);
    }

    pub fn undo(&mut self) -> Result<u64, ProgressionSnapError> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or(ProgressionSnapError::NoHistoryAvailable {
                direction: "撤销"
            })?;
        let current = self.capture_snapshot();
        self.redo_stack.push(current);
        self.progression = prev.progression;
        self.tracks = prev.tracks;
        self.locks = prev.locks;
        self.conflict_resolution = prev.conflict_resolution;
        self.revision = prev.revision;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, ProgressionSnapError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(ProgressionSnapError::NoHistoryAvailable {
                direction: "重做"
            })?;
        let current = self.capture_snapshot();
        self.undo_stack.push(current);
        self.progression = next.progression;
        self.tracks = next.tracks;
        self.locks = next.locks;
        self.conflict_resolution = next.conflict_resolution;
        self.revision = next.revision;
        Ok(self.revision)
    }

    pub fn add_track(&mut self, track: TimelineTrack) -> Result<(), ProgressionSnapError> {
        if self.tracks.len() >= self.max_tracks {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "时间轴轨道",
                limit: self.max_tracks,
            });
        }
        if self.tracks.contains_key(&track.id) {
            return Err(ProgressionSnapError::DuplicateTrackId { id: track.id.0 });
        }
        track.follow_config.validate(track.kind)?;
        self.push_undo_checkpoint();
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn remove_track(&mut self, id: TrackId) -> Result<TimelineTrack, ProgressionSnapError> {
        let tr = self
            .tracks
            .get(&id)
            .ok_or(ProgressionSnapError::MissingTrackId { id: id.0 })?;
        if tr.locked {
            return Err(ProgressionSnapError::TrackLocked { id: id.0 });
        }
        self.push_undo_checkpoint();
        self.tracks
            .remove(&id)
            .ok_or(ProgressionSnapError::MissingTrackId { id: id.0 })
    }

    pub fn add_lock(&mut self, rule: LocalLockRule) -> Result<(), ProgressionSnapError> {
        rule.validate()?;
        if self.locks.len() >= self.max_locks {
            return Err(ProgressionSnapError::CapacityExceeded {
                kind: "局部锁定规则",
                limit: self.max_locks,
            });
        }
        if self.locks.contains_key(&rule.id) {
            return Err(ProgressionSnapError::DuplicateLockId { id: rule.id.0 });
        }
        self.push_undo_checkpoint();
        self.locks.insert(rule.id, rule);
        Ok(())
    }

    pub fn remove_lock(&mut self, id: LockId) -> Result<LocalLockRule, ProgressionSnapError> {
        if !self.locks.contains_key(&id) {
            return Err(ProgressionSnapError::MissingLockId { id: id.0 });
        }
        self.push_undo_checkpoint();
        self.locks
            .remove(&id)
            .ok_or(ProgressionSnapError::MissingLockId { id: id.0 })
    }

    pub fn set_lock_enabled(
        &mut self,
        id: LockId,
        enabled: bool,
    ) -> Result<(), ProgressionSnapError> {
        if !self.locks.contains_key(&id) {
            return Err(ProgressionSnapError::MissingLockId { id: id.0 });
        }
        self.push_undo_checkpoint();
        if let Some(rule) = self.locks.get_mut(&id) {
            rule.enabled = enabled;
        }
        Ok(())
    }

    pub fn detect_lock_conflicts(&self) -> Vec<LockConflictInfo> {
        let rules: Vec<&LocalLockRule> = self.locks.values().filter(|r| r.enabled).collect();
        let mut conflicts = Vec::new();
        for i in 0..rules.len() {
            for j in (i + 1)..rules.len() {
                let a = rules[i];
                let b = rules[j];
                let same_track =
                    a.track_id.is_none() || b.track_id.is_none() || a.track_id == b.track_id;
                if !same_track {
                    continue;
                }
                let overlap = match (a.range, b.range) {
                    (Some(ra), Some(rb)) => ra.intersection(rb),
                    _ => None,
                };
                if (a.range.is_none() || b.range.is_none() || overlap.is_some())
                    && a.reason != b.reason
                {
                    conflicts.push(LockConflictInfo {
                        first_lock_id: a.id,
                        second_lock_id: b.id,
                        track_id: a.track_id.or(b.track_id),
                        overlapping_range: overlap,
                        detail_zh: format!(
                            "锁定规则 {}（{}）与 {}（{}）存在作用区间交叉",
                            a.id.0,
                            a.reason.label_zh(),
                            b.id.0,
                            b.reason.label_zh()
                        ),
                    });
                }
            }
        }
        conflicts
    }

    fn highest_priority_lock_for_midi(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
        note: &MidiNoteEvent,
    ) -> Option<&LocalLockRule> {
        self.locks
            .values()
            .filter(|rule| rule.matches_midi(track_id, clip_id, note))
            .max_by_key(|rule| (rule.priority, rule.id.0))
    }

    fn highest_priority_lock_for_audio(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
        slice: &AudioSliceEvent,
    ) -> Option<&LocalLockRule> {
        self.locks
            .values()
            .filter(|rule| rule.matches_audio(track_id, clip_id, slice))
            .max_by_key(|rule| (rule.priority, rule.id.0))
    }

    pub fn resolve_all(&self) -> Result<SnapResolutionReport, ProgressionSnapError> {
        self.resolve_internal(None, None)
    }

    pub fn resolve_range(
        &self,
        range: TickRange,
    ) -> Result<SnapResolutionReport, ProgressionSnapError> {
        self.resolve_internal(None, Some(range))
    }

    pub fn resolve_track(
        &self,
        track_id: TrackId,
        range: Option<TickRange>,
    ) -> Result<SnapResolutionReport, ProgressionSnapError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(ProgressionSnapError::MissingTrackId { id: track_id.0 });
        }
        self.resolve_internal(Some(track_id), range)
    }

    fn resolve_internal(
        &self,
        target_track: Option<TrackId>,
        filter_range: Option<TickRange>,
    ) -> Result<SnapResolutionReport, ProgressionSnapError> {
        if self.progression.events.is_empty() {
            return Err(ProgressionSnapError::EmptyProgression);
        }
        let mut report = SnapResolutionReport::default();
        for track in self.tracks.values() {
            if let Some(tid) = target_track
                && track.id != tid
            {
                continue;
            }
            if !track.follow_config.enabled {
                continue;
            }
            for clip in track.clips.values() {
                if let Some(range) = filter_range
                    && !clip.range.overlaps(range)
                {
                    continue;
                }
                let effective_mode = clip.follow_override.unwrap_or(track.follow_config.mode);
                let effective_retrigger = clip
                    .retrigger_override
                    .unwrap_or(track.follow_config.retrigger_mode);
                if track.kind == TrackKind::Audio && effective_mode == FollowMode::ChordTones {
                    return Err(ProgressionSnapError::UnsupportedModeForTrackKind {
                        mode: effective_mode.label_zh(),
                        kind: track.kind.label_zh(),
                    });
                }
                match track.kind {
                    TrackKind::Midi => {
                        self.resolve_midi_clip(
                            track,
                            clip,
                            effective_mode,
                            effective_retrigger,
                            filter_range,
                            &mut report,
                        );
                    }
                    TrackKind::Audio => {
                        self.resolve_audio_clip(
                            track,
                            clip,
                            effective_mode,
                            effective_retrigger,
                            filter_range,
                            &mut report,
                        );
                    }
                }
            }
        }
        Ok(report)
    }

    fn resolve_midi_clip(
        &self,
        track: &TimelineTrack,
        clip: &TimelineClip,
        effective_mode: FollowMode,
        effective_retrigger: RetriggerMode,
        filter_range: Option<TickRange>,
        report: &mut SnapResolutionReport,
    ) {
        let mut retrigger_tally: BTreeMap<
            (u64, ChordEventId),
            (Option<ChordEventId>, usize, RetriggerMode, usize, u32),
        > = BTreeMap::new();
        for note in clip.midi_notes.values() {
            if let Some(range) = filter_range
                && !note.range.overlaps(range)
            {
                continue;
            }
            if track.follow_config.preserve_drum_notes && note.is_drum_excluded {
                report.skipped_locked_count += 1;
                report.note_outcomes.push(NoteSnapOutcome {
                    note_id: note.id,
                    track_id: track.id,
                    clip_id: clip.id,
                    original_note: note.note,
                    resolved_note: note.note,
                    semitone_delta: 0,
                    was_locked: true,
                    lock_id: None,
                    lock_reason: Some(LocalLockReason::DrumTransient),
                    applied_mode: FollowMode::Off,
                    chord_event_id: None,
                    retriggered: false,
                    tied_common_tone: false,
                    split_segments: Vec::new(),
                });
                continue;
            }
            let matched_lock = self.highest_priority_lock_for_midi(track.id, clip.id, note);
            let is_locked = track.locked || clip.locked || note.locked || matched_lock.is_some();
            let obey_lock = is_locked
                && matches!(
                    self.conflict_resolution,
                    ConflictResolution::LocalLockWins
                        | ConflictResolution::SkipLockedNotes
                        | ConflictResolution::SplitAtBoundary
                );
            if obey_lock || effective_mode == FollowMode::Off {
                if is_locked {
                    report.skipped_locked_count += 1;
                } else {
                    report.unchanged_count += 1;
                }
                report.note_outcomes.push(NoteSnapOutcome {
                    note_id: note.id,
                    track_id: track.id,
                    clip_id: clip.id,
                    original_note: note.note,
                    resolved_note: note.note,
                    semitone_delta: 0,
                    was_locked: is_locked,
                    lock_id: matched_lock.map(|l| l.id),
                    lock_reason: matched_lock.map(|l| l.reason),
                    applied_mode: if is_locked {
                        FollowMode::Off
                    } else {
                        effective_mode
                    },
                    chord_event_id: None,
                    retriggered: false,
                    tied_common_tone: false,
                    split_segments: Vec::new(),
                });
                continue;
            }

            let overlapping = self.progression.events_overlapping(note.range);
            if overlapping.is_empty() {
                report.unchanged_count += 1;
                report.note_outcomes.push(NoteSnapOutcome {
                    note_id: note.id,
                    track_id: track.id,
                    clip_id: clip.id,
                    original_note: note.note,
                    resolved_note: note.note,
                    semitone_delta: 0,
                    was_locked: false,
                    lock_id: None,
                    lock_reason: None,
                    applied_mode: effective_mode,
                    chord_event_id: None,
                    retriggered: false,
                    tied_common_tone: false,
                    split_segments: Vec::new(),
                });
                continue;
            }

            let primary_ev = overlapping[0];
            let active_key = self.progression.active_key_at(note.range.start);
            let shifted = note.note.transpose_clamped(
                track.follow_config.transpose_offset,
                track.follow_config.min_note,
                track.follow_config.max_note,
            );
            let resolved_primary = snap_midi_note_for_event(
                shifted,
                &primary_ev.chord,
                active_key,
                effective_mode,
                &track.follow_config,
            );
            let delta = i16::from(resolved_primary.value()) - i16::from(note.note.value());
            let mut segments = Vec::new();
            let mut tied_any = false;
            let mut retriggered_any = false;

            if overlapping.len() > 1 && effective_retrigger != RetriggerMode::None {
                let mut prev_pitch = resolved_primary;
                let mut prev_ev: Option<&ProgressionChordEvent> = None;
                for (seg_idx, ev) in overlapping.iter().enumerate() {
                    let seg_range = match note.range.intersection(ev.range) {
                        Some(r) => r,
                        None => continue,
                    };
                    if seg_range.duration() < track.follow_config.min_note_duration_ticks {
                        report.warnings.push(format!(
                            "音符 {} 在和弦 {} 的切分片段短于最小时长 {}，已跳过独立重触发",
                            note.id.0, ev.label, track.follow_config.min_note_duration_ticks
                        ));
                        continue;
                    }
                    let ev_key = self.progression.active_key_at(seg_range.start);
                    let seg_pitch = snap_midi_note_for_event(
                        shifted,
                        &ev.chord,
                        ev_key,
                        effective_mode,
                        &track.follow_config,
                    );
                    let seg_retrigger = ev.retrigger_override.unwrap_or(effective_retrigger);
                    let is_common = seg_idx > 0 && seg_pitch == prev_pitch;
                    let is_tied = is_common
                        && track.follow_config.common_tone_tie_enabled
                        && matches!(
                            seg_retrigger,
                            RetriggerMode::TieIfCommonTone | RetriggerMode::SustainOverlap
                        );
                    let is_attack = seg_idx == 0 || !is_tied;
                    if is_tied {
                        tied_any = true;
                    } else if seg_idx > 0 {
                        retriggered_any = true;
                        let entry = retrigger_tally
                            .entry((seg_range.start, ev.id))
                            .or_insert_with(|| {
                                let common_cnt = prev_ev
                                    .map(|p| p.chord.common_tone_count(&ev.chord))
                                    .unwrap_or(0);
                                let cost = prev_ev
                                    .map(|p| p.chord.voice_leading_cost(&ev.chord))
                                    .unwrap_or(0);
                                (prev_ev.map(|p| p.id), 0, seg_retrigger, common_cnt, cost)
                            });
                        entry.1 += 1;
                    }
                    let vel = adjusted_velocity(
                        note.velocity,
                        if is_attack && seg_idx > 0 {
                            track.follow_config.velocity_accent_on_change
                        } else {
                            0
                        },
                    );
                    let xfade = if seg_retrigger == RetriggerMode::Crossfade {
                        track
                            .follow_config
                            .crossfade_ticks
                            .min(seg_range.duration() / 2)
                    } else {
                        0
                    };
                    segments.push(RetriggerSegment {
                        note_id: note.id,
                        segment_index: seg_idx as u32,
                        range: seg_range,
                        pitch: seg_pitch,
                        chord_event_id: ev.id,
                        is_retrigger_attack: is_attack,
                        is_tied_continuation: is_tied,
                        velocity: vel,
                        crossfade_in_ticks: if seg_idx > 0 { xfade } else { 0 },
                        crossfade_out_ticks: if seg_idx + 1 < overlapping.len() {
                            xfade
                        } else {
                            0
                        },
                    });
                    prev_pitch = seg_pitch;
                    prev_ev = Some(ev);
                }
                report.split_segment_count += segments.len();
            }

            if delta == 0 {
                report.unchanged_count += 1;
            } else {
                report.transposed_count += 1;
                report.total_voice_lead_cost = report
                    .total_voice_lead_cost
                    .saturating_add(delta.unsigned_abs() as u32);
            }
            report.note_outcomes.push(NoteSnapOutcome {
                note_id: note.id,
                track_id: track.id,
                clip_id: clip.id,
                original_note: note.note,
                resolved_note: resolved_primary,
                semitone_delta: delta.clamp(-127, 127) as i8,
                was_locked: false,
                lock_id: None,
                lock_reason: None,
                applied_mode: effective_mode,
                chord_event_id: Some(primary_ev.id),
                retriggered: retriggered_any,
                tied_common_tone: tied_any,
                split_segments: segments,
            });
        }

        for ((tick, chord_id), (prev_id, affected, mode, common_cnt, vl_cost)) in retrigger_tally {
            report.retrigger_events.push(RetriggerEvent {
                tick,
                chord_event_id: chord_id,
                previous_chord_id: prev_id,
                track_id: track.id,
                clip_id: clip.id,
                affected_notes: affected,
                mode,
                common_tone_count: common_cnt,
                voice_lead_cost: vl_cost,
            });
        }
    }

    fn resolve_audio_clip(
        &self,
        track: &TimelineTrack,
        clip: &TimelineClip,
        effective_mode: FollowMode,
        effective_retrigger: RetriggerMode,
        filter_range: Option<TickRange>,
        report: &mut SnapResolutionReport,
    ) {
        for slice in clip.audio_slices.values() {
            if let Some(range) = filter_range
                && !slice.range.overlaps(range)
            {
                continue;
            }
            let matched_lock = self.highest_priority_lock_for_audio(track.id, clip.id, slice);
            let is_locked = track.locked || clip.locked || slice.locked || matched_lock.is_some();
            if is_locked || effective_mode == FollowMode::Off {
                if is_locked {
                    report.skipped_locked_count += 1;
                } else {
                    report.unchanged_count += 1;
                }
                report.audio_outcomes.push(AudioSliceSnapOutcome {
                    slice_id: slice.id,
                    track_id: track.id,
                    clip_id: clip.id,
                    original_root: slice.detected_root,
                    resolved_root: slice.detected_root,
                    semitone_shift: 0,
                    clamped_by_limit: false,
                    was_locked: is_locked,
                    lock_id: matched_lock.map(|l| l.id),
                    applied_mode: if is_locked {
                        FollowMode::Off
                    } else {
                        effective_mode
                    },
                    chord_event_id: None,
                    retriggered: false,
                    crossfade_ticks: 0,
                    algorithm: track.follow_config.audio_algorithm,
                });
                continue;
            }
            let overlapping = self.progression.events_overlapping(slice.range);
            if overlapping.is_empty() {
                report.unchanged_count += 1;
                report.audio_outcomes.push(AudioSliceSnapOutcome {
                    slice_id: slice.id,
                    track_id: track.id,
                    clip_id: clip.id,
                    original_root: slice.detected_root,
                    resolved_root: slice.detected_root,
                    semitone_shift: 0,
                    clamped_by_limit: false,
                    was_locked: false,
                    lock_id: None,
                    applied_mode: effective_mode,
                    chord_event_id: None,
                    retriggered: false,
                    crossfade_ticks: 0,
                    algorithm: track.follow_config.audio_algorithm,
                });
                continue;
            }
            let ev = overlapping[0];
            let active_key = self.progression.active_key_at(slice.range.start);
            let raw_shift = match effective_mode {
                FollowMode::RootOnly => {
                    let target_root = if track.follow_config.follow_bass_slash {
                        ev.chord.effective_bass()
                    } else {
                        ev.chord.root
                    };
                    slice.detected_root.shortest_signed_delta(target_root)
                }
                FollowMode::Scale => {
                    let snapped = snap_pc_to_key(
                        slice.detected_root,
                        active_key,
                        track.follow_config.snap_direction,
                    );
                    slice.detected_root.shortest_signed_delta(snapped)
                }
                FollowMode::Off | FollowMode::ChordTones => 0,
            };
            let limit = track.follow_config.max_audio_shift_semitones;
            let clamped_shift = raw_shift.clamp(-limit, limit);
            let was_clamped = clamped_shift != raw_shift;
            if was_clamped {
                report.clamped_count += 1;
            }
            let resolved_root = slice.detected_root.transpose(clamped_shift);
            let retriggered = overlapping.len() > 1 && effective_retrigger != RetriggerMode::None;
            if clamped_shift == 0 {
                report.unchanged_count += 1;
            } else {
                report.transposed_count += 1;
                report.total_voice_lead_cost = report
                    .total_voice_lead_cost
                    .saturating_add(clamped_shift.unsigned_abs() as u32);
            }
            let xfade = if retriggered || effective_retrigger == RetriggerMode::Crossfade {
                track
                    .follow_config
                    .crossfade_ticks
                    .min(slice.range.duration() / 2)
            } else {
                0
            };
            report.audio_outcomes.push(AudioSliceSnapOutcome {
                slice_id: slice.id,
                track_id: track.id,
                clip_id: clip.id,
                original_root: slice.detected_root,
                resolved_root,
                semitone_shift: clamped_shift,
                clamped_by_limit: was_clamped,
                was_locked: false,
                lock_id: None,
                applied_mode: effective_mode,
                chord_event_id: Some(ev.id),
                retriggered,
                crossfade_ticks: xfade,
                algorithm: track.follow_config.audio_algorithm,
            });
        }
    }

    pub fn apply_snap_to_timeline(
        &mut self,
        range: Option<TickRange>,
    ) -> Result<SnapResolutionReport, ProgressionSnapError> {
        let report = self.resolve_internal(None, range)?;
        self.push_undo_checkpoint();
        for outcome in &report.note_outcomes {
            if outcome.was_locked {
                continue;
            }
            if let Some(track) = self.tracks.get_mut(&outcome.track_id)
                && let Some(clip) = track.clips.get_mut(&outcome.clip_id)
                && let Some(note) = clip.midi_notes.get_mut(&outcome.note_id)
            {
                note.note = outcome.resolved_note;
            }
        }
        for outcome in &report.audio_outcomes {
            if outcome.was_locked {
                continue;
            }
            if let Some(track) = self.tracks.get_mut(&outcome.track_id)
                && let Some(clip) = track.clips.get_mut(&outcome.clip_id)
                && let Some(slice) = clip.audio_slices.get_mut(&outcome.slice_id)
            {
                slice.detected_root = outcome.resolved_root;
                slice.detected_midi_center =
                    slice
                        .detected_midi_center
                        .transpose_clamped(outcome.semitone_shift, 0, 127);
            }
        }
        Ok(report)
    }

    pub fn preview_chord_transpose(
        &self,
        event_id: ChordEventId,
        semitones: i8,
    ) -> Result<SnapResolutionReport, ProgressionSnapError> {
        validate_transpose(semitones)?;
        let mut preview = self.clone();
        let ev = preview
            .progression
            .events
            .get_mut(&event_id)
            .ok_or(ProgressionSnapError::MissingChordEventId { id: event_id.0 })?;
        let target_range = ev.range;
        ev.chord = ev.chord.transpose(semitones)?;
        ev.label = ev.chord.format_label();
        preview.resolve_range(target_range)
    }

    pub fn transpose_progression(&mut self, semitones: i8) -> Result<usize, ProgressionSnapError> {
        validate_transpose(semitones)?;
        self.push_undo_checkpoint();
        self.progression.transpose_all(semitones)
    }

    pub fn restore_original_pitches(
        &mut self,
        target_track: Option<TrackId>,
    ) -> Result<usize, ProgressionSnapError> {
        if let Some(tid) = target_track
            && !self.tracks.contains_key(&tid)
        {
            return Err(ProgressionSnapError::MissingTrackId { id: tid.0 });
        }
        self.push_undo_checkpoint();
        let mut restored = 0usize;
        for track in self.tracks.values_mut() {
            if let Some(tid) = target_track
                && track.id != tid
            {
                continue;
            }
            for clip in track.clips.values_mut() {
                for note in clip.midi_notes.values_mut() {
                    if note.note != note.original_note {
                        note.note = note.original_note;
                        restored += 1;
                    }
                }
                for slice in clip.audio_slices.values_mut() {
                    if slice.detected_root != slice.original_root {
                        let shift = slice
                            .detected_root
                            .shortest_signed_delta(slice.original_root);
                        slice.detected_root = slice.original_root;
                        slice.detected_midi_center =
                            slice.detected_midi_center.transpose_clamped(shift, 0, 127);
                        restored += 1;
                    }
                }
            }
        }
        Ok(restored)
    }

    pub fn compute_track_stats(
        &self,
        track_id: TrackId,
    ) -> Result<TrackSnapStats, ProgressionSnapError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(ProgressionSnapError::MissingTrackId { id: track_id.0 })?;
        let mut total_items = 0usize;
        let mut locked_items = 0usize;
        let mut drum_excluded_items = 0usize;
        for clip in track.clips.values() {
            match track.kind {
                TrackKind::Midi => {
                    for note in clip.midi_notes.values() {
                        total_items += 1;
                        if note.is_drum_excluded {
                            drum_excluded_items += 1;
                        }
                        if track.locked
                            || clip.locked
                            || note.locked
                            || self
                                .highest_priority_lock_for_midi(track.id, clip.id, note)
                                .is_some()
                        {
                            locked_items += 1;
                        }
                    }
                }
                TrackKind::Audio => {
                    for slice in clip.audio_slices.values() {
                        total_items += 1;
                        if track.locked
                            || clip.locked
                            || slice.locked
                            || self
                                .highest_priority_lock_for_audio(track.id, clip.id, slice)
                                .is_some()
                        {
                            locked_items += 1;
                        }
                    }
                }
            }
        }
        let active_lock_rules = self
            .locks
            .values()
            .filter(|r| r.enabled && (r.track_id.is_none() || r.track_id == Some(track_id)))
            .count();
        Ok(TrackSnapStats {
            track_id: track.id,
            track_name: track.name.clone(),
            kind: track.kind,
            follow_mode: track.follow_config.mode,
            total_clips: track.clips.len(),
            total_items,
            locked_items,
            drum_excluded_items,
            active_lock_rules,
        })
    }

    pub fn compute_progression_summary(&self) -> ProgressionSummary {
        let total_duration_ticks = self
            .progression
            .events
            .values()
            .map(|e| e.range.duration())
            .sum();
        ProgressionSummary {
            event_count: self.progression.events.len(),
            key_change_count: self.progression.key_changes.len(),
            total_duration_ticks,
            average_tension: self.progression.average_tension_score(),
            total_voice_lead_cost: self.progression.total_voice_leading_cost(),
            non_diatonic_count: self.progression.non_diatonic_event_ids().len(),
            default_key_label: self.progression.default_key.label_zh(),
        }
    }

    pub fn export_diagnostic_lines(&self) -> Vec<String> {
        let summary = self.compute_progression_summary();
        let mut lines = Vec::new();
        lines.push(format!(
            "进行轨={} 默认调式={} 事件数={} 调号变更={} 平均张力={} 声部总代价={}",
            self.progression.name,
            summary.default_key_label,
            summary.event_count,
            summary.key_change_count,
            summary.average_tension,
            summary.total_voice_lead_cost
        ));
        lines.push(format!(
            "轨道数={} 局部锁定数={} 修订号={}",
            self.tracks.len(),
            self.locks.len(),
            self.revision
        ));
        for ev in self.progression.ordered_events() {
            let (bar, beat, sub) = self.progression.time_sig.bar_beat_tick(ev.range.start);
            lines.push(format!(
                "事件#{} @{}:{}:{} [{}..{}) {} 锁定={}",
                ev.id.0, bar, beat, sub, ev.range.start, ev.range.end, ev.label, ev.locked
            ));
        }
        lines
    }
}

fn validate_transpose(semitones: i8) -> Result<(), ProgressionSnapError> {
    if !(-48..=48).contains(&semitones) {
        return Err(ProgressionSnapError::InvalidTransposeAmount { semitones });
    }
    Ok(())
}

fn adjusted_velocity(base: u8, delta: i8) -> u8 {
    let val = i16::from(base) + i16::from(delta);
    val.clamp(1, 127) as u8
}

pub fn snap_pc_to_key(pc: PitchClass, key: MusicalKey, direction: SnapDirection) -> PitchClass {
    let key_pcs = key.pitch_classes();
    if key_pcs.contains(&pc) {
        return pc;
    }
    choose_target_pc(pc, &key_pcs, direction)
}

pub fn snap_midi_note_for_event(
    note: MidiNote,
    chord: &ChordSymbol,
    key: MusicalKey,
    mode: FollowMode,
    config: &TrackFollowConfig,
) -> MidiNote {
    match mode {
        FollowMode::Off => note,
        FollowMode::RootOnly => {
            let target_pc = if config.follow_bass_slash {
                chord.effective_bass()
            } else {
                chord.root
            };
            let delta = choose_signed_delta_for_target_pc(
                note.pitch_class(),
                target_pc,
                config.snap_direction,
            );
            note.transpose_clamped(delta, config.min_note, config.max_note)
        }
        FollowMode::Scale => {
            let target_pc = snap_pc_to_key(note.pitch_class(), key, config.snap_direction);
            let delta = choose_signed_delta_for_target_pc(
                note.pitch_class(),
                target_pc,
                config.snap_direction,
            );
            note.transpose_clamped(delta, config.min_note, config.max_note)
        }
        FollowMode::ChordTones => {
            let pcs = chord.chord_pitch_classes();
            if pcs.contains(&note.pitch_class()) {
                return note.transpose_clamped(0, config.min_note, config.max_note);
            }
            let target_pc = choose_target_pc(note.pitch_class(), &pcs, config.snap_direction);
            let delta = choose_signed_delta_for_target_pc(
                note.pitch_class(),
                target_pc,
                config.snap_direction,
            );
            note.transpose_clamped(delta, config.min_note, config.max_note)
        }
    }
}

fn choose_target_pc(
    pc: PitchClass,
    candidates: &BTreeSet<PitchClass>,
    direction: SnapDirection,
) -> PitchClass {
    if candidates.is_empty() {
        return pc;
    }
    match direction {
        SnapDirection::Up => candidates
            .iter()
            .copied()
            .min_by_key(|c| pc.interval_up_to(*c))
            .unwrap_or(pc),
        SnapDirection::Down => candidates
            .iter()
            .copied()
            .min_by_key(|c| c.interval_up_to(pc))
            .unwrap_or(pc),
        SnapDirection::Nearest | SnapDirection::NearestPreferDown => candidates
            .iter()
            .copied()
            .min_by_key(|c| {
                let d = pc.shortest_signed_delta(*c);
                (
                    d.unsigned_abs(),
                    if d < 0 { 0u8 } else { 1u8 },
                    c.semitone(),
                )
            })
            .unwrap_or(pc),
        SnapDirection::NearestPreferUp => candidates
            .iter()
            .copied()
            .min_by_key(|c| {
                let d = pc.shortest_signed_delta(*c);
                (
                    d.unsigned_abs(),
                    if d >= 0 { 0u8 } else { 1u8 },
                    c.semitone(),
                )
            })
            .unwrap_or(pc),
    }
}

fn choose_signed_delta_for_target_pc(
    from: PitchClass,
    to: PitchClass,
    direction: SnapDirection,
) -> i8 {
    if from == to {
        return 0;
    }
    let up = from.interval_up_to(to) as i8;
    let down = up - 12;
    match direction {
        SnapDirection::Up => up,
        SnapDirection::Down => down,
        SnapDirection::Nearest | SnapDirection::NearestPreferDown => {
            if up.abs() < down.abs() {
                up
            } else {
                down
            }
        }
        SnapDirection::NearestPreferUp => {
            if up.abs() <= down.abs() {
                up
            } else {
                down
            }
        }
    }
}

#[cfg(test)]
mod tests;
