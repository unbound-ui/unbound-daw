use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_MIDI_NOTE: u8 = 127;
const PITCH_CLASSES_COUNT: u8 = 12;
const MAX_CANDIDATE_POOL_LIMIT: usize = 256;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordVoicingError {
    InvalidMidiNote(u8),
    InvalidPitchClass(u8),
    InvalidNoteRange {
        min: u8,
        max: u8,
    },
    InvalidVelocity(u8),
    InvalidDuration {
        event_id: u64,
    },
    InvalidPpq(u32),
    DuplicateEventId(u64),
    EventNotFound(u64),
    OverlappingEvents {
        first_id: u64,
        second_id: u64,
        tick: u64,
    },
    EmptyChordTrack,
    EmptyPitchSet,
    UnsupportedInversion {
        requested: u8,
        max_allowed: u8,
    },
    UnsupportedVoicingStyle {
        style: String,
        tone_count: usize,
    },
    NoteOutOfRange {
        note: u8,
        min: u8,
        max: u8,
    },
    NoValidCandidate {
        event_id: u64,
    },
    PitchOverflow {
        base: u8,
        delta: i16,
    },
    ParallelViolationBlocked {
        event_id: u64,
        fifths: usize,
        octaves: usize,
    },
    InvalidOctaveRadius(i8),
    InvalidMaxCandidates(usize),
    InvalidConfig {
        reason: String,
    },
}

impl fmt::Display for ChordVoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote(n) => {
                write!(f, "无效的 MIDI 音高编号：{}（合法范围为 0..=127）", n)
            }
            Self::InvalidPitchClass(pc) => write!(f, "无效的音级编号：{}（合法范围为 0..=11）", pc),
            Self::InvalidNoteRange { min, max } => {
                write!(f, "无效的音域边界：下界 {} 大于上界 {}", min, max)
            }
            Self::InvalidVelocity(v) => write!(f, "无效的力度值：{}（合法范围为 1..=127）", v),
            Self::InvalidDuration { event_id } => {
                write!(f, "和弦事件 {} 的持续时值必须大于 0", event_id)
            }
            Self::InvalidPpq(ppq) => write!(f, "无效的时间分辨率 PPQ：{}（必须大于 0）", ppq),
            Self::DuplicateEventId(id) => write!(f, "和弦轨中已存在重复的事件编号：{}", id),
            Self::EventNotFound(id) => write!(f, "和弦轨中未找到事件编号：{}", id),
            Self::OverlappingEvents {
                first_id,
                second_id,
                tick,
            } => write!(
                f,
                "和弦事件 {} 与 {} 在 tick {} 处重叠",
                first_id, second_id, tick
            ),
            Self::EmptyChordTrack => write!(f, "和弦轨为空，无法执行声部进行求解"),
            Self::EmptyPitchSet => write!(f, "和弦音级集合为空，无法构建声部排列"),
            Self::UnsupportedInversion {
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "不支持第 {} 转位，当前和弦最大支持第 {} 转位",
                    requested, max_allowed
                )
            }
            Self::UnsupportedVoicingStyle { style, tone_count } => {
                write!(
                    f,
                    "排列方式「{}」不支持当前音数（{} 个音）",
                    style, tone_count
                )
            }
            Self::NoteOutOfRange { note, min, max } => {
                write!(f, "音符 MIDI {} 超出允许音域 [{}..={}]", note, min, max)
            }
            Self::NoValidCandidate { event_id } => {
                write!(f, "和弦事件 {} 在当前约束下无合法声部排列候选", event_id)
            }
            Self::PitchOverflow { base, delta } => {
                write!(
                    f,
                    "音符移调溢出：基准音 {} 偏移 {} 半音后超出 0..=127",
                    base, delta
                )
            }
            Self::ParallelViolationBlocked {
                event_id,
                fifths,
                octaves,
            } => {
                write!(
                    f,
                    "和弦事件 {} 触发严格平行音程拦截：五度 {} 处，八度 {} 处",
                    event_id, fifths, octaves
                )
            }
            Self::InvalidOctaveRadius(r) => {
                write!(f, "无效的候选八度半径：{}（合法范围为 0..=4）", r)
            }
            Self::InvalidMaxCandidates(n) => {
                write!(
                    f,
                    "无效的候选上限：{}（合法范围为 1..={}）",
                    n, MAX_CANDIDATE_POOL_LIMIT
                )
            }
            Self::InvalidConfig { reason } => write!(f, "配置无效：{}", reason),
        }
    }
}

impl std::error::Error for ChordVoicingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl PitchClass {
    pub fn from_semitone(value: i32) -> Self {
        const ALL: [PitchClass; 12] = [
            PitchClass::C,
            PitchClass::Cs,
            PitchClass::D,
            PitchClass::Ds,
            PitchClass::E,
            PitchClass::F,
            PitchClass::Fs,
            PitchClass::G,
            PitchClass::Gs,
            PitchClass::A,
            PitchClass::As,
            PitchClass::B,
        ];
        ALL[value.rem_euclid(i32::from(PITCH_CLASSES_COUNT)) as usize]
    }

    pub fn try_from_u8(value: u8) -> Result<Self, ChordVoicingError> {
        if value >= PITCH_CLASSES_COUNT {
            return Err(ChordVoicingError::InvalidPitchClass(value));
        }
        Ok(Self::from_semitone(i32::from(value)))
    }

    pub fn to_semitone(self) -> u8 {
        self as u8
    }

    pub fn transpose(self, semitones: i32) -> Self {
        Self::from_semitone(i32::from(self.to_semitone()) + semitones)
    }

    pub fn interval_up_to(self, target: Self) -> u8 {
        (target.to_semitone() + PITCH_CLASSES_COUNT - self.to_semitone()) % PITCH_CLASSES_COUNT
    }

    pub fn label_sharp(self) -> &'static str {
        const LABELS: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        LABELS[self.to_semitone() as usize]
    }

    pub fn label_flat(self) -> &'static str {
        const LABELS: [&str; 12] = [
            "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
        ];
        LABELS[self.to_semitone() as usize]
    }

    pub fn is_black_key(self) -> bool {
        matches!(self, Self::Cs | Self::Ds | Self::Fs | Self::Gs | Self::As)
    }
}

impl fmt::Display for PitchClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label_sharp())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNote(u8);

impl MidiNote {
    pub fn new(value: u8) -> Result<Self, ChordVoicingError> {
        if value > MAX_MIDI_NOTE {
            return Err(ChordVoicingError::InvalidMidiNote(value));
        }
        Ok(Self(value))
    }

    pub fn from_pitch_class_octave(pc: PitchClass, octave: i8) -> Result<Self, ChordVoicingError> {
        let offset = (i16::from(octave) + 1) * 12;
        let raw = offset + i16::from(pc.to_semitone());
        if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&raw) {
            return Err(ChordVoicingError::PitchOverflow {
                base: pc.to_semitone(),
                delta: offset,
            });
        }
        Ok(Self(raw as u8))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn pitch_class(self) -> PitchClass {
        PitchClass::from_semitone(i32::from(self.0))
    }

    pub fn octave(self) -> i8 {
        (self.0 / 12) as i8 - 1
    }

    pub fn transpose(self, semitones: i16) -> Result<Self, ChordVoicingError> {
        let raw = i16::from(self.0) + semitones;
        if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&raw) {
            return Err(ChordVoicingError::PitchOverflow {
                base: self.0,
                delta: semitones,
            });
        }
        Ok(Self(raw as u8))
    }

    pub fn saturating_transpose(self, semitones: i16) -> Self {
        Self((i16::from(self.0) + semitones).clamp(0, i16::from(MAX_MIDI_NOTE)) as u8)
    }

    pub fn abs_distance(self, other: Self) -> u8 {
        self.0.abs_diff(other.0)
    }

    pub fn signed_delta_to(self, other: Self) -> i16 {
        i16::from(other.0) - i16::from(self.0)
    }

    pub fn name(self) -> String {
        format!("{}{}", self.pitch_class().label_sharp(), self.octave())
    }
}

impl fmt::Display for MidiNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteRange {
    pub min: MidiNote,
    pub max: MidiNote,
}

impl NoteRange {
    pub fn new(min: MidiNote, max: MidiNote) -> Result<Self, ChordVoicingError> {
        if min.value() > max.value() {
            return Err(ChordVoicingError::InvalidNoteRange {
                min: min.value(),
                max: max.value(),
            });
        }
        Ok(Self { min, max })
    }

    pub fn from_raw(min: u8, max: u8) -> Result<Self, ChordVoicingError> {
        Self::new(MidiNote::new(min)?, MidiNote::new(max)?)
    }

    pub fn chord_default() -> Self {
        Self {
            min: MidiNote(36),
            max: MidiNote(84),
        }
    }

    pub fn bass_default() -> Self {
        Self {
            min: MidiNote(28),
            max: MidiNote(60),
        }
    }

    pub fn validate(self) -> Result<(), ChordVoicingError> {
        Self::new(self.min, self.max).map(|_| ())
    }

    pub fn contains(self, note: MidiNote) -> bool {
        note.value() >= self.min.value() && note.value() <= self.max.value()
    }

    pub fn span(self) -> u8 {
        self.max.value().saturating_sub(self.min.value())
    }

    pub fn center(self) -> MidiNote {
        MidiNote(((u16::from(self.min.value()) + u16::from(self.max.value())) / 2) as u8)
    }

    pub fn distance_outside(self, note: MidiNote) -> u8 {
        if note.value() < self.min.value() {
            self.min.value() - note.value()
        } else if note.value() > self.max.value() {
            note.value() - self.max.value()
        } else {
            0
        }
    }

    pub fn clamp_by_octave(self, note: MidiNote) -> Result<MidiNote, ChordVoicingError> {
        let mut current = i16::from(note.value());
        let (lo, hi) = (i16::from(self.min.value()), i16::from(self.max.value()));
        while current < lo {
            current += 12;
        }
        while current > hi {
            current -= 12;
        }
        if current < lo || current > hi {
            return Err(ChordVoicingError::NoteOutOfRange {
                note: note.value(),
                min: self.min.value(),
                max: self.max.value(),
            });
        }
        Ok(MidiNote(current as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Power5,
    Sus2,
    Sus4,
    Major6,
    Minor6,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Dominant7Sus4,
    Add9,
    Major9,
    Minor9,
    Dominant9,
    Dominant7Flat9,
    Dominant7Sharp9,
    Major11,
    Minor11,
    Dominant11,
    Major13,
    Minor13,
    Dominant13,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        const TABLE: [&[u8]; 28] = [
            &[0, 4, 7],
            &[0, 3, 7],
            &[0, 3, 6],
            &[0, 4, 8],
            &[0, 7],
            &[0, 2, 7],
            &[0, 5, 7],
            &[0, 4, 7, 9],
            &[0, 3, 7, 9],
            &[0, 4, 7, 11],
            &[0, 3, 7, 10],
            &[0, 4, 7, 10],
            &[0, 3, 6, 10],
            &[0, 3, 6, 9],
            &[0, 3, 7, 11],
            &[0, 5, 7, 10],
            &[0, 4, 7, 2],
            &[0, 4, 7, 11, 2],
            &[0, 3, 7, 10, 2],
            &[0, 4, 7, 10, 2],
            &[0, 4, 7, 10, 1],
            &[0, 4, 7, 10, 3],
            &[0, 4, 7, 11, 2, 5],
            &[0, 3, 7, 10, 2, 5],
            &[0, 4, 7, 10, 2, 5],
            &[0, 4, 7, 11, 2, 9],
            &[0, 3, 7, 10, 2, 9],
            &[0, 4, 7, 10, 2, 9],
        ];
        TABLE[self as usize]
    }

    pub fn suffix(self) -> &'static str {
        const TABLE: [&str; 28] = [
            "", "m", "dim", "aug", "5", "sus2", "sus4", "6", "m6", "maj7", "m7", "7", "m7b5",
            "dim7", "mMaj7", "7sus4", "add9", "maj9", "m9", "9", "7b9", "7#9", "maj11", "m11",
            "11", "maj13", "m13", "13",
        ];
        TABLE[self as usize]
    }

    pub fn is_suspended(self) -> bool {
        matches!(self, Self::Sus2 | Self::Sus4 | Self::Dominant7Sus4)
    }

    pub fn is_extended(self) -> bool {
        self as u8 >= Self::Add9 as u8
    }

    pub fn fifth_interval(self) -> u8 {
        match self {
            Self::Diminished | Self::HalfDiminished7 | Self::Diminished7 => 6,
            Self::Augmented => 8,
            _ => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub omit_fifth: bool,
    pub omit_root: bool,
}

impl ChordSymbol {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass: None,
            omit_fifth: false,
            omit_root: false,
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass = Some(bass);
        self
    }

    pub fn with_omit_fifth(mut self, omit: bool) -> Self {
        self.omit_fifth = omit;
        self
    }

    pub fn with_omit_root(mut self, omit: bool) -> Self {
        self.omit_root = omit;
        self
    }

    pub fn pitch_classes(&self) -> Vec<PitchClass> {
        let mut result = Vec::new();
        let fifth_iv = self.quality.fifth_interval();
        for &iv in self.quality.intervals() {
            if (self.omit_root && iv == 0) || (self.omit_fifth && iv == fifth_iv) {
                continue;
            }
            let pc = self.root.transpose(i32::from(iv));
            if !result.contains(&pc) {
                result.push(pc);
            }
        }
        result
    }

    pub fn omitted_pitch_classes(&self) -> Vec<PitchClass> {
        let mut omitted = Vec::new();
        if self.omit_root {
            omitted.push(self.root);
        }
        if self.omit_fifth {
            omitted.push(
                self.root
                    .transpose(i32::from(self.quality.fifth_interval())),
            );
        }
        omitted
    }

    pub fn is_slash_chord(&self) -> bool {
        matches!(self.bass, Some(b) if b != self.root)
    }

    pub fn transpose(&self, semitones: i32) -> Self {
        Self {
            root: self.root.transpose(semitones),
            quality: self.quality,
            bass: self.bass.map(|b| b.transpose(semitones)),
            omit_fifth: self.omit_fifth,
            omit_root: self.omit_root,
        }
    }

    pub fn validate(&self) -> Result<(), ChordVoicingError> {
        if self.pitch_classes().is_empty() {
            return Err(ChordVoicingError::EmptyPitchSet);
        }
        Ok(())
    }

    pub fn identify_inversion_from_bass(&self, bass_pc: PitchClass) -> Inversion {
        self.pitch_classes()
            .iter()
            .position(|&pc| pc == bass_pc)
            .map_or(Inversion::Root, |p| Inversion::from_index(p as u8))
    }

    pub fn display_name(&self) -> String {
        let mut s = format!("{}{}", self.root.label_sharp(), self.quality.suffix());
        if self.omit_fifth {
            s.push_str("(no5)");
        }
        if self.omit_root {
            s.push_str("(no1)");
        }
        if let Some(b) = self.bass {
            s.push_str(&format!("/{}", b.label_sharp()));
        }
        s
    }
}

impl fmt::Display for ChordSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Inversion {
    Root,
    First,
    Second,
    Third,
    Fourth,
    Custom(u8),
}

impl Inversion {
    pub fn index(self) -> u8 {
        match self {
            Self::Root => 0,
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
            Self::Fourth => 4,
            Self::Custom(n) => n,
        }
    }

    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Self::Root,
            1 => Self::First,
            2 => Self::Second,
            3 => Self::Third,
            4 => Self::Fourth,
            other => Self::Custom(other),
        }
    }

    pub fn max_for_chord_size(tone_count: usize) -> u8 {
        tone_count.saturating_sub(1) as u8
    }

    pub fn validate_for_chord_size(self, tone_count: usize) -> Result<(), ChordVoicingError> {
        if tone_count == 0 {
            return Err(ChordVoicingError::EmptyPitchSet);
        }
        let max_allowed = Self::max_for_chord_size(tone_count);
        if self.index() > max_allowed {
            return Err(ChordVoicingError::UnsupportedInversion {
                requested: self.index(),
                max_allowed,
            });
        }
        Ok(())
    }

    pub fn label_zh(self) -> &'static str {
        const LABELS: [&str; 5] = ["原位", "第一转位", "第二转位", "第三转位", "第四转位"];
        LABELS
            .get(self.index() as usize)
            .copied()
            .unwrap_or("自定义转位")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoicingStyle {
    Close,
    Drop2,
    Drop3,
    Open,
}

impl VoicingStyle {
    pub fn label_zh(self) -> &'static str {
        const LABELS: [&str; 4] = ["密排", "Drop-2 排列", "Drop-3 排列", "开放排列"];
        LABELS[self as usize]
    }

    pub fn min_tones(self) -> usize {
        [1, 3, 4, 3][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegisterPolicy {
    StrictClamp,
    OctaveShiftFit,
    RejectOutOfRange,
    KeepBassAnchored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackEvent {
    pub id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub symbol: ChordSymbol,
    pub velocity: u8,
    pub voicing_override: Option<VoicingStyle>,
    pub inversion_override: Option<Inversion>,
    pub register_override: Option<NoteRange>,
}

impl ChordTrackEvent {
    pub fn new(id: u64, start_tick: u64, duration_ticks: u64, symbol: ChordSymbol) -> Self {
        Self {
            id,
            start_tick,
            duration_ticks,
            symbol,
            velocity: 96,
            voicing_override: None,
            inversion_override: None,
            register_override: None,
        }
    }

    pub fn with_velocity(mut self, velocity: u8) -> Self {
        self.velocity = velocity;
        self
    }

    pub fn with_voicing_override(mut self, style: VoicingStyle) -> Self {
        self.voicing_override = Some(style);
        self
    }

    pub fn with_inversion_override(mut self, inversion: Inversion) -> Self {
        self.inversion_override = Some(inversion);
        self
    }

    pub fn with_register_override(mut self, range: NoteRange) -> Self {
        self.register_override = Some(range);
        self
    }

    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick() && other.start_tick < self.end_tick()
    }

    pub fn validate(&self) -> Result<(), ChordVoicingError> {
        if self.duration_ticks == 0 {
            return Err(ChordVoicingError::InvalidDuration { event_id: self.id });
        }
        if self.velocity == 0 || self.velocity > MAX_MIDI_NOTE {
            return Err(ChordVoicingError::InvalidVelocity(self.velocity));
        }
        self.symbol.validate()?;
        self.register_override.map_or(Ok(()), NoteRange::validate)
    }

    pub fn transpose(&self, semitones: i32) -> Self {
        let mut cloned = self.clone();
        cloned.symbol = self.symbol.transpose(semitones);
        cloned
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrack {
    pub ppq: u32,
    pub trim_overlaps: bool,
    events: BTreeMap<u64, ChordTrackEvent>,
}

impl ChordTrack {
    pub fn new(ppq: u32) -> Result<Self, ChordVoicingError> {
        if ppq == 0 {
            return Err(ChordVoicingError::InvalidPpq(ppq));
        }
        Ok(Self {
            ppq,
            trim_overlaps: true,
            events: BTreeMap::new(),
        })
    }

    pub fn with_trim_overlaps(mut self, trim: bool) -> Self {
        self.trim_overlaps = trim;
        self
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn insert_event(&mut self, event: ChordTrackEvent) -> Result<(), ChordVoicingError> {
        event.validate()?;
        if self.events.contains_key(&event.id) {
            return Err(ChordVoicingError::DuplicateEventId(event.id));
        }
        if self.trim_overlaps {
            for prev in self.events.values_mut() {
                if prev.start_tick < event.start_tick && prev.end_tick() > event.start_tick {
                    prev.duration_ticks = event.start_tick - prev.start_tick;
                }
            }
        } else {
            for existing in self.events.values() {
                if existing.overlaps(&event) {
                    return Err(ChordVoicingError::OverlappingEvents {
                        first_id: existing.id,
                        second_id: event.id,
                        tick: existing.start_tick.max(event.start_tick),
                    });
                }
            }
        }
        self.events.insert(event.id, event);
        Ok(())
    }

    pub fn remove_event(&mut self, id: u64) -> Result<ChordTrackEvent, ChordVoicingError> {
        self.events
            .remove(&id)
            .ok_or(ChordVoicingError::EventNotFound(id))
    }

    pub fn get_event(&self, id: u64) -> Option<&ChordTrackEvent> {
        self.events.get(&id)
    }

    pub fn events_ordered(&self) -> Vec<&ChordTrackEvent> {
        let mut list: Vec<&ChordTrackEvent> = self.events.values().collect();
        list.sort_by_key(|ev| (ev.start_tick, ev.id));
        list
    }

    pub fn total_duration_ticks(&self) -> u64 {
        self.events
            .values()
            .map(ChordTrackEvent::end_tick)
            .max()
            .unwrap_or(0)
    }

    pub fn transpose_all(&mut self, semitones: i32) {
        self.events = self
            .events
            .iter()
            .map(|(&id, ev)| (id, ev.transpose(semitones)))
            .collect();
    }

    pub fn validate(&self) -> Result<(), ChordVoicingError> {
        if self.ppq == 0 {
            return Err(ChordVoicingError::InvalidPpq(self.ppq));
        }
        self.events.values().try_for_each(ChordTrackEvent::validate)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub target_range: NoteRange,
    pub bass_range: NoteRange,
    pub preferred_style: VoicingStyle,
    pub preferred_inversion: Inversion,
    pub allow_style_fallback: bool,
    pub register_policy: RegisterPolicy,
    pub max_voice_leap_semitones: u8,
    pub avoid_parallel_fifths: bool,
    pub avoid_parallel_octaves: bool,
    pub strict_reject_parallels: bool,
    pub avoid_voice_crossing: bool,
    pub candidate_octave_radius: i8,
    pub max_candidates_per_chord: usize,
    pub parallel_fifth_penalty: i64,
    pub parallel_octave_penalty: i64,
    pub voice_crossing_penalty: i64,
    pub common_tone_bonus: i64,
    pub range_penalty: i64,
}

impl Default for VoiceLeadingConfig {
    fn default() -> Self {
        Self {
            target_range: NoteRange::chord_default(),
            bass_range: NoteRange::bass_default(),
            preferred_style: VoicingStyle::Close,
            preferred_inversion: Inversion::Root,
            allow_style_fallback: true,
            register_policy: RegisterPolicy::OctaveShiftFit,
            max_voice_leap_semitones: 12,
            avoid_parallel_fifths: true,
            avoid_parallel_octaves: true,
            strict_reject_parallels: false,
            avoid_voice_crossing: true,
            candidate_octave_radius: 2,
            max_candidates_per_chord: 64,
            parallel_fifth_penalty: 500,
            parallel_octave_penalty: 650,
            voice_crossing_penalty: 400,
            common_tone_bonus: 60,
            range_penalty: 250,
        }
    }
}

impl VoiceLeadingConfig {
    pub fn validate(&self) -> Result<(), ChordVoicingError> {
        self.target_range.validate()?;
        self.bass_range.validate()?;
        if !(0..=4).contains(&self.candidate_octave_radius) {
            return Err(ChordVoicingError::InvalidOctaveRadius(
                self.candidate_octave_radius,
            ));
        }
        if self.max_candidates_per_chord == 0
            || self.max_candidates_per_chord > MAX_CANDIDATE_POOL_LIMIT
        {
            return Err(ChordVoicingError::InvalidMaxCandidates(
                self.max_candidates_per_chord,
            ));
        }
        if self.max_voice_leap_semitones == 0 {
            return Err(ChordVoicingError::InvalidConfig {
                reason: "最大单声部跳跃半音数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn classical_satb() -> Self {
        let mut c = Self::default();
        c.target_range = NoteRange {
            min: MidiNote(40),
            max: MidiNote(81),
        };
        c.bass_range = NoteRange {
            min: MidiNote(40),
            max: MidiNote(60),
        };
        c.preferred_style = VoicingStyle::Open;
        c.max_voice_leap_semitones = 9;
        c.parallel_fifth_penalty = 1200;
        c.parallel_octave_penalty = 1500;
        c.voice_crossing_penalty = 900;
        c
    }

    pub fn jazz_drop2() -> Self {
        let mut c = Self::default();
        c.target_range = NoteRange {
            min: MidiNote(43),
            max: MidiNote(84),
        };
        c.bass_range = NoteRange {
            min: MidiNote(36),
            max: MidiNote(62),
        };
        c.preferred_style = VoicingStyle::Drop2;
        c.avoid_parallel_fifths = false;
        c.avoid_parallel_octaves = false;
        c.common_tone_bonus = 95;
        c
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RealizedVoicing {
    pub notes: Vec<MidiNote>,
    pub inversion: Inversion,
    pub style: VoicingStyle,
    pub bass_pitch_class: PitchClass,
    pub omitted_tones: Vec<PitchClass>,
    pub span_semitones: u8,
    pub centroid_midi: f64,
}

impl RealizedVoicing {
    pub fn from_notes(
        symbol: &ChordSymbol,
        mut notes: Vec<MidiNote>,
        style: VoicingStyle,
    ) -> Result<Self, ChordVoicingError> {
        if notes.is_empty() {
            return Err(ChordVoicingError::EmptyPitchSet);
        }
        notes.sort_unstable();
        let (bottom, top) = (notes[0], notes[notes.len() - 1]);
        let centroid_midi =
            notes.iter().map(|n| f64::from(n.value())).sum::<f64>() / (notes.len() as f64);
        Ok(Self {
            notes,
            inversion: symbol.identify_inversion_from_bass(bottom.pitch_class()),
            style,
            bass_pitch_class: bottom.pitch_class(),
            omitted_tones: symbol.omitted_pitch_classes(),
            span_semitones: top.value().saturating_sub(bottom.value()),
            centroid_midi,
        })
    }

    pub fn bottom_note(&self) -> Option<MidiNote> {
        self.notes.first().copied()
    }

    pub fn fits_range(&self, range: NoteRange) -> bool {
        self.notes.iter().all(|&n| range.contains(n))
    }

    pub fn total_range_violation(&self, range: NoteRange) -> u32 {
        self.notes
            .iter()
            .map(|&n| u32::from(range.distance_outside(n)))
            .sum()
    }

    pub fn note_values(&self) -> Vec<u8> {
        self.notes.iter().map(|n| n.value()).collect()
    }
}

pub fn build_close_voicing(
    symbol: &ChordSymbol,
    inversion: Inversion,
    target_center: MidiNote,
) -> Result<RealizedVoicing, ChordVoicingError> {
    symbol.validate()?;
    let pcs = symbol.pitch_classes();
    inversion.validate_for_chord_size(pcs.len())?;
    let rot = inversion.index() as usize;
    let rotated: Vec<PitchClass> = (0..pcs.len()).map(|i| pcs[(i + rot) % pcs.len()]).collect();
    let base =
        MidiNote::from_pitch_class_octave(rotated[0], target_center.octave().saturating_sub(1))
            .unwrap_or(target_center);
    let mut notes = stack_ascending(&rotated, nearest_midi_for_pc(rotated[0], base))?;
    center_voicing_around(&mut notes, target_center);
    RealizedVoicing::from_notes(symbol, notes, VoicingStyle::Close)
}

pub fn apply_drop2(close_notes: &[MidiNote]) -> Result<Vec<MidiNote>, ChordVoicingError> {
    apply_drop_offset(close_notes, VoicingStyle::Drop2, 2)
}

pub fn apply_drop3(close_notes: &[MidiNote]) -> Result<Vec<MidiNote>, ChordVoicingError> {
    apply_drop_offset(close_notes, VoicingStyle::Drop3, 3)
}

pub fn apply_open_voicing(close_notes: &[MidiNote]) -> Result<Vec<MidiNote>, ChordVoicingError> {
    if close_notes.len() < 3 {
        return Err(unsupported_style(VoicingStyle::Open, close_notes.len()));
    }
    let (mut out, len) = (close_notes.to_vec(), close_notes.len());
    out.sort_unstable();
    for (i, note) in out.iter_mut().enumerate() {
        if (len - 1 - i) % 2 == 1 {
            *note = note.transpose(-12)?;
        }
    }
    out.sort_unstable();
    Ok(out)
}

pub fn build_voicing_by_style(
    symbol: &ChordSymbol,
    style: VoicingStyle,
    inversion: Inversion,
    target_range: NoteRange,
    policy: RegisterPolicy,
) -> Result<RealizedVoicing, ChordVoicingError> {
    symbol.validate()?;
    target_range.validate()?;
    let base = build_close_voicing(symbol, inversion, target_range.center())?;
    let transformed = match style {
        VoicingStyle::Close => base.notes,
        VoicingStyle::Drop2 => apply_drop2(&base.notes)?,
        VoicingStyle::Drop3 => apply_drop3(&base.notes)?,
        VoicingStyle::Open => apply_open_voicing(&base.notes)?,
    };
    RealizedVoicing::from_notes(
        symbol,
        apply_register_policy(&transformed, target_range, policy)?,
        style,
    )
}

pub fn apply_register_policy(
    notes: &[MidiNote],
    range: NoteRange,
    policy: RegisterPolicy,
) -> Result<Vec<MidiNote>, ChordVoicingError> {
    range.validate()?;
    if notes.is_empty() {
        return Err(ChordVoicingError::EmptyPitchSet);
    }
    let mut out = notes.to_vec();
    out.sort_unstable();
    match policy {
        RegisterPolicy::RejectOutOfRange => {
            if let Some(&bad) = out.iter().find(|&&n| !range.contains(n)) {
                return Err(ChordVoicingError::NoteOutOfRange {
                    note: bad.value(),
                    min: range.min.value(),
                    max: range.max.value(),
                });
            }
        }
        RegisterPolicy::StrictClamp => {
            for note in &mut out {
                *note = range.clamp_by_octave(*note)?;
            }
            out.sort_unstable();
        }
        RegisterPolicy::OctaveShiftFit => {
            let (lo, hi) = (i16::from(range.min.value()), i16::from(range.max.value()));
            let (min_n, max_n) = (
                i16::from(out[0].value()),
                i16::from(out[out.len() - 1].value()),
            );
            let mut shift = 0i16;
            while min_n + shift < lo && max_n + shift + 12 <= hi {
                shift += 12;
            }
            while max_n + shift > hi && min_n + shift - 12 >= lo {
                shift -= 12;
            }
            for note in &mut out {
                let s = note.saturating_transpose(shift);
                let f = if range.contains(s) {
                    s
                } else {
                    range.clamp_by_octave(s).unwrap_or(s)
                };
                *note = MidiNote(f.value().clamp(range.min.value(), range.max.value()));
            }
            out.sort_unstable();
        }
        RegisterPolicy::KeepBassAnchored => {
            let bass = out[0];
            for note in out.iter_mut().skip(1) {
                if !range.contains(*note) {
                    *note = range.clamp_by_octave(*note).unwrap_or(*note);
                }
                if note.value() < bass.value() {
                    *note = note.saturating_transpose(12);
                }
            }
            out.sort_unstable();
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MotionType {
    Oblique,
    Parallel,
    Similar,
    Contrary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelIntervalIssue {
    pub lower_voice: usize,
    pub upper_voice: usize,
    pub prev_interval: u8,
    pub next_interval: u8,
    pub is_octave: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTransitionMetrics {
    pub voice_deltas: Vec<i16>,
    pub total_semitone_distance: u32,
    pub max_single_leap: u8,
    pub common_midi_notes: usize,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
    pub voice_crossings: usize,
    pub parallel_issues: Vec<ParallelIntervalIssue>,
    pub cost: i64,
}

pub fn detect_parallel_intervals(
    prev: &[MidiNote],
    next: &[MidiNote],
) -> Vec<ParallelIntervalIssue> {
    let (pairs, mut issues) = (align_voice_pairs(prev, next), Vec::new());
    for i in 0..pairs.len() {
        for j in (i + 1)..pairs.len() {
            let ((p_lo, n_lo), (p_hi, n_hi)) = (pairs[i], pairs[j]);
            let (d_lo, d_hi) = (p_lo.signed_delta_to(n_lo), p_hi.signed_delta_to(n_hi));
            if !((d_lo > 0 && d_hi > 0) || (d_lo < 0 && d_hi < 0)) {
                continue;
            }
            let (prev_iv, next_iv) = (p_hi.abs_distance(p_lo), n_hi.abs_distance(n_lo));
            let is_p5 = prev_iv > 0 && prev_iv % 12 == 7 && next_iv > 0 && next_iv % 12 == 7;
            let is_p8 = prev_iv % 12 == 0 && next_iv % 12 == 0;
            if is_p5 || is_p8 {
                issues.push(ParallelIntervalIssue {
                    lower_voice: i,
                    upper_voice: j,
                    prev_interval: prev_iv,
                    next_interval: next_iv,
                    is_octave: is_p8,
                });
            }
        }
    }
    issues
}

pub fn detect_voice_crossing(prev: &[MidiNote], next: &[MidiNote]) -> usize {
    let pairs: Vec<(MidiNote, MidiNote)> = if prev.len() == next.len() {
        prev.iter().copied().zip(next.iter().copied()).collect()
    } else {
        align_voice_pairs(prev, next)
    };
    let mut crossings = 0usize;
    for i in 0..pairs.len() {
        for j in (i + 1)..pairs.len() {
            let ((p_lo, n_lo), (p_hi, n_hi)) = (pairs[i], pairs[j]);
            if (p_lo.value() <= p_hi.value() && n_lo.value() > n_hi.value())
                || (n_lo.value() > p_hi.value() || n_hi.value() < p_lo.value())
            {
                crossings += 1;
            }
        }
    }
    crossings
}

pub fn count_common_tones(prev: &[MidiNote], next: &[MidiNote]) -> usize {
    let pm: BTreeSet<u8> = prev.iter().map(|n| n.value()).collect();
    let nm: BTreeSet<u8> = next.iter().map(|n| n.value()).collect();
    pm.intersection(&nm).count()
}

pub fn classify_motion(delta_a: i16, delta_b: i16) -> MotionType {
    if delta_a == 0 || delta_b == 0 {
        MotionType::Oblique
    } else if delta_a == delta_b {
        MotionType::Parallel
    } else if (delta_a > 0 && delta_b > 0) || (delta_a < 0 && delta_b < 0) {
        MotionType::Similar
    } else {
        MotionType::Contrary
    }
}

pub fn evaluate_transition(
    prev: &RealizedVoicing,
    next: &RealizedVoicing,
    config: &VoiceLeadingConfig,
    preferred_style: VoicingStyle,
    preferred_inversion: Option<Inversion>,
) -> VoiceTransitionMetrics {
    let pairs = align_voice_pairs(&prev.notes, &next.notes);
    let (mut voice_deltas, mut total_semitone_distance, mut max_single_leap) =
        (Vec::with_capacity(pairs.len()), 0u32, 0u8);
    for &(p, n) in &pairs {
        let (delta, dist) = (p.signed_delta_to(n), p.abs_distance(n));
        voice_deltas.push(delta);
        total_semitone_distance += u32::from(dist);
        max_single_leap = max_single_leap.max(dist);
    }
    let common_midi_notes = count_common_tones(&prev.notes, &next.notes);
    let parallel_issues = detect_parallel_intervals(&prev.notes, &next.notes);
    let parallel_fifths = parallel_issues.iter().filter(|x| !x.is_octave).count();
    let parallel_octaves = parallel_issues.iter().filter(|x| x.is_octave).count();
    let voice_crossings = detect_voice_crossing(&prev.notes, &next.notes);
    let mut cost = i64::from(total_semitone_distance) * 100 + i64::from(max_single_leap) * 35
        - (common_midi_notes as i64) * config.common_tone_bonus
        + evaluate_unary_cost(next, config, preferred_style, preferred_inversion);
    if max_single_leap > config.max_voice_leap_semitones {
        cost += i64::from(max_single_leap - config.max_voice_leap_semitones) * 180;
    }
    if config.avoid_parallel_fifths {
        cost += (parallel_fifths as i64) * config.parallel_fifth_penalty;
    }
    if config.avoid_parallel_octaves {
        cost += (parallel_octaves as i64) * config.parallel_octave_penalty;
    }
    if config.avoid_voice_crossing {
        cost += (voice_crossings as i64) * config.voice_crossing_penalty;
    }
    VoiceTransitionMetrics {
        voice_deltas,
        total_semitone_distance,
        max_single_leap,
        common_midi_notes,
        parallel_fifths,
        parallel_octaves,
        voice_crossings,
        parallel_issues,
        cost,
    }
}

pub fn evaluate_unary_cost(
    voicing: &RealizedVoicing,
    config: &VoiceLeadingConfig,
    preferred_style: VoicingStyle,
    preferred_inversion: Option<Inversion>,
) -> i64 {
    let mut cost =
        i64::from(voicing.total_range_violation(config.target_range)) * config.range_penalty;
    if let Some(bass) = voicing.bottom_note() {
        cost += i64::from(config.bass_range.distance_outside(bass)) * (config.range_penalty / 2);
    }
    if voicing.style == preferred_style {
        cost -= 45;
    }
    if voicing.inversion == preferred_inversion.unwrap_or(config.preferred_inversion) {
        cost -= 35;
    }
    cost
}

pub fn build_candidate_voicings(
    symbol: &ChordSymbol,
    event_style: VoicingStyle,
    event_inversion: Option<Inversion>,
    event_range: NoteRange,
    config: &VoiceLeadingConfig,
) -> Result<Vec<RealizedVoicing>, ChordVoicingError> {
    symbol.validate()?;
    event_range.validate()?;
    let pcs = symbol.pitch_classes();
    let max_inv = Inversion::max_for_chord_size(pcs.len());
    let mut styles = vec![event_style];
    if config.allow_style_fallback {
        for cand in [
            VoicingStyle::Close,
            VoicingStyle::Drop2,
            VoicingStyle::Open,
            VoicingStyle::Drop3,
        ] {
            if !styles.contains(&cand) && pcs.len() >= cand.min_tones() {
                styles.push(cand);
            }
        }
    }
    let inversions: Vec<Inversion> = match event_inversion {
        Some(inv) => {
            let mut list = vec![inv];
            list.extend(
                (0..=max_inv)
                    .map(Inversion::from_index)
                    .filter(|&i| i != inv),
            );
            list
        }
        None => (0..=max_inv).map(Inversion::from_index).collect(),
    };
    let (mut seen, mut pool, center) = (BTreeSet::new(), Vec::new(), event_range.center());
    for style in styles {
        if pcs.len() < style.min_tones() {
            continue;
        }
        for &inv in &inversions {
            if inv.index() > max_inv {
                continue;
            }
            let Ok(base) =
                build_voicing_by_style(symbol, style, inv, event_range, config.register_policy)
            else {
                continue;
            };
            for oct in -config.candidate_octave_radius..=config.candidate_octave_radius {
                let shift = i16::from(oct) * 12;
                let Some(notes): Option<Vec<MidiNote>> = base
                    .notes
                    .iter()
                    .map(|&n| {
                        n.transpose(shift)
                            .ok()
                            .filter(|&sn| event_range.contains(sn))
                    })
                    .collect()
                else {
                    continue;
                };
                if seen.insert(notes.iter().map(|n| n.value()).collect::<Vec<u8>>()) {
                    if let Ok(voicing) = RealizedVoicing::from_notes(symbol, notes, style) {
                        pool.push(voicing);
                    }
                }
            }
        }
    }
    if pool.is_empty() {
        let fallback = build_close_voicing(symbol, Inversion::Root, center)?;
        let fitted =
            apply_register_policy(&fallback.notes, event_range, RegisterPolicy::StrictClamp)?;
        pool.push(RealizedVoicing::from_notes(
            symbol,
            fitted,
            VoicingStyle::Close,
        )?);
    }
    pool.sort_by_key(|v| {
        let unary = evaluate_unary_cost(v, config, event_style, event_inversion);
        let dist_center = (v.centroid_midi - f64::from(center.value())).abs().round() as i64;
        (unary, dist_center, v.note_values())
    });
    pool.truncate(config.max_candidates_per_chord);
    Ok(pool)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolvedChordEntry {
    pub event_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub symbol: ChordSymbol,
    pub voicing: RealizedVoicing,
    pub transition_metrics: Option<VoiceTransitionMetrics>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLeadingResult {
    pub entries: Vec<SolvedChordEntry>,
    pub total_semitone_distance: u32,
    pub average_semitone_distance: f64,
    pub max_single_leap: u8,
    pub total_parallel_fifths: usize,
    pub total_parallel_octaves: usize,
    pub total_voice_crossings: usize,
    pub total_common_tones_retained: usize,
    pub total_cost: i64,
    pub passed_strict_checks: bool,
}

pub fn solve_voice_leading_sequence(
    track: &ChordTrack,
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingResult, ChordVoicingError> {
    track.validate()?;
    config.validate()?;
    let ordered = track.events_ordered();
    if ordered.is_empty() {
        return Err(ChordVoicingError::EmptyChordTrack);
    }
    let (mut candidate_lists, mut event_styles, mut event_invs) =
        (Vec::new(), Vec::new(), Vec::new());
    for ev in &ordered {
        let style = ev.voicing_override.unwrap_or(config.preferred_style);
        let range = ev.register_override.unwrap_or(config.target_range);
        let cands =
            build_candidate_voicings(&ev.symbol, style, ev.inversion_override, range, config)?;
        candidate_lists.push(cands);
        event_styles.push(style);
        event_invs.push(ev.inversion_override);
    }
    let n = ordered.len();
    let first_costs: Vec<i64> = candidate_lists[0]
        .iter()
        .map(|c| evaluate_unary_cost(c, config, event_styles[0], event_invs[0]))
        .collect();
    let (mut dp_prev, mut dp_cost) = (vec![vec![None; first_costs.len()]], vec![first_costs]);
    for t in 1..n {
        let (cur_len, prev_len) = (candidate_lists[t].len(), candidate_lists[t - 1].len());
        let (mut cur_costs, mut cur_prev) = (vec![i64::MAX / 4; cur_len], vec![None; cur_len]);
        for c_idx in 0..cur_len {
            for p_idx in 0..prev_len {
                let m = evaluate_transition(
                    &candidate_lists[t - 1][p_idx],
                    &candidate_lists[t][c_idx],
                    config,
                    event_styles[t],
                    event_invs[t],
                );
                if config.strict_reject_parallels
                    && (m.parallel_fifths > 0 || m.parallel_octaves > 0)
                {
                    continue;
                }
                let total = dp_cost[t - 1][p_idx].saturating_add(m.cost);
                if total < cur_costs[c_idx] {
                    cur_costs[c_idx] = total;
                    cur_prev[c_idx] = Some(p_idx);
                }
            }
        }
        if cur_prev.iter().all(Option::is_none) {
            return Err(if config.strict_reject_parallels {
                ChordVoicingError::ParallelViolationBlocked {
                    event_id: ordered[t].id,
                    fifths: 1,
                    octaves: 0,
                }
            } else {
                ChordVoicingError::NoValidCandidate {
                    event_id: ordered[t].id,
                }
            });
        }
        dp_cost.push(cur_costs);
        dp_prev.push(cur_prev);
    }
    let (best_last_idx, &best_total_cost) = dp_cost[n - 1]
        .iter()
        .enumerate()
        .min_by_key(|&(_, c)| c)
        .ok_or(ChordVoicingError::EmptyChordTrack)?;
    let mut chosen_indices = vec![0usize; n];
    chosen_indices[n - 1] = best_last_idx;
    for t in (1..n).rev() {
        chosen_indices[t - 1] =
            dp_prev[t][chosen_indices[t]].ok_or(ChordVoicingError::NoValidCandidate {
                event_id: ordered[t].id,
            })?;
    }
    let chosen: Vec<RealizedVoicing> = (0..n)
        .map(|t| candidate_lists[t][chosen_indices[t]].clone())
        .collect();
    let (mut entries, mut total_dist, mut max_leap) = (Vec::with_capacity(n), 0u32, 0u8);
    let (mut p5, mut p8, mut cross, mut common, mut oor) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for idx in 0..n {
        let (ev, voicing) = (ordered[idx], chosen[idx].clone());
        let range = ev.register_override.unwrap_or(config.target_range);
        if !voicing.fits_range(range) {
            oor += 1;
        }
        let transition_metrics = if idx == 0 {
            None
        } else {
            let m = evaluate_transition(
                &chosen[idx - 1],
                &voicing,
                config,
                event_styles[idx],
                event_invs[idx],
            );
            total_dist += m.total_semitone_distance;
            max_leap = max_leap.max(m.max_single_leap);
            p5 += m.parallel_fifths;
            p8 += m.parallel_octaves;
            cross += m.voice_crossings;
            common += m.common_midi_notes;
            Some(m)
        };
        entries.push(SolvedChordEntry {
            event_id: ev.id,
            start_tick: ev.start_tick,
            duration_ticks: ev.duration_ticks,
            symbol: ev.symbol.clone(),
            voicing,
            transition_metrics,
        });
    }
    let transitions = n.saturating_sub(1);
    let avg = if transitions == 0 {
        0.0
    } else {
        f64::from(total_dist) / (transitions as f64)
    };
    Ok(VoiceLeadingResult {
        entries,
        total_semitone_distance: total_dist,
        average_semitone_distance: avg,
        max_single_leap: max_leap,
        total_parallel_fifths: p5,
        total_parallel_octaves: p8,
        total_voice_crossings: cross,
        total_common_tones_retained: common,
        total_cost: best_total_cost,
        passed_strict_checks: p5 == 0 && p8 == 0 && cross == 0 && oor == 0,
    })
}

pub fn export_voicing_summary(result: &VoiceLeadingResult) -> String {
    let mut lines = vec![format!(
        "和弦轨声部进行报告：{} 个事件，总移动 {} 半音，平均 {:.2}，最大跳跃 {}，平行五度 {}，平行八度 {}，交叉 {}，共同音 {}",
        result.entries.len(),
        result.total_semitone_distance,
        result.average_semitone_distance,
        result.max_single_leap,
        result.total_parallel_fifths,
        result.total_parallel_octaves,
        result.total_voice_crossings,
        result.total_common_tones_retained
    )];
    for entry in &result.entries {
        let names: Vec<String> = entry.voicing.notes.iter().map(|n| n.name()).collect();
        let dist = entry
            .transition_metrics
            .as_ref()
            .map(|m| format!("移动={}", m.total_semitone_distance))
            .unwrap_or_else(|| "起始".to_string());
        lines.push(format!(
            "  #{} @{} {} [{} / {}] -> [{}] {}",
            entry.event_id,
            entry.start_tick,
            entry.symbol.display_name(),
            entry.voicing.style.label_zh(),
            entry.voicing.inversion.label_zh(),
            names.join(", "),
            dist
        ));
    }
    lines.join("\n")
}

pub fn fingerprint_result(result: &VoiceLeadingResult) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    for entry in &result.entries {
        for b in entry.event_id.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(FNV_PRIME);
        }
        for &n in &entry.voicing.notes {
            h = (h ^ u64::from(n.value())).wrapping_mul(FNV_PRIME);
        }
    }
    for b in result.total_semitone_distance.to_le_bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    h
}

fn apply_drop_offset(
    close_notes: &[MidiNote],
    style: VoicingStyle,
    offset: usize,
) -> Result<Vec<MidiNote>, ChordVoicingError> {
    if close_notes.len() < offset.max(style.min_tones()) {
        return Err(unsupported_style(style, close_notes.len()));
    }
    let mut out = close_notes.to_vec();
    out.sort_unstable();
    let idx = out.len() - offset;
    out[idx] = out[idx].transpose(-12)?;
    out.sort_unstable();
    Ok(out)
}

fn stack_ascending(
    pcs: &[PitchClass],
    first: MidiNote,
) -> Result<Vec<MidiNote>, ChordVoicingError> {
    let mut notes = vec![first];
    for &pc in &pcs[1..] {
        let prev = notes[notes.len() - 1];
        let step = prev.pitch_class().interval_up_to(pc);
        notes.push(prev.transpose(i16::from(if step == 0 { 12 } else { step }))?);
    }
    Ok(notes)
}

fn align_voice_pairs(prev: &[MidiNote], next: &[MidiNote]) -> Vec<(MidiNote, MidiNote)> {
    if prev.is_empty() || next.is_empty() {
        return Vec::new();
    }
    let (mut ps, mut ns) = (prev.to_vec(), next.to_vec());
    ps.sort_unstable();
    ns.sort_unstable();
    if ps.len() == ns.len() {
        return ps.into_iter().zip(ns).collect();
    }
    let count = ps.len().min(ns.len());
    let mut pairs: Vec<(MidiNote, MidiNote)> = (0..count)
        .map(|i| {
            (
                ps[(i * (ps.len() - 1)) / (count - 1).max(1)],
                ns[(i * (ns.len() - 1)) / (count - 1).max(1)],
            )
        })
        .collect();
    for &p in &ps {
        if !pairs.iter().any(|&(pp, _)| pp == p) {
            if let Some(&n) = ns.iter().min_by_key(|&&x| x.abs_distance(p)) {
                pairs.push((p, n));
            }
        }
    }
    for &n in &ns {
        if !pairs.iter().any(|&(_, nn)| nn == n) {
            if let Some(&p) = ps.iter().min_by_key(|&&x| x.abs_distance(n)) {
                pairs.push((p, n));
            }
        }
    }
    pairs.sort_by_key(|&(p, n)| (p.value(), n.value()));
    pairs
}

fn nearest_midi_for_pc(pc: PitchClass, target: MidiNote) -> MidiNote {
    let base_oct = target.octave();
    (-2i8..=2i8)
        .filter_map(|d| MidiNote::from_pitch_class_octave(pc, base_oct + d).ok())
        .min_by_key(|&c| c.abs_distance(target))
        .unwrap_or(target)
}

fn center_voicing_around(notes: &mut [MidiNote], target_center: MidiNote) {
    if notes.is_empty() {
        return;
    }
    let avg = notes.iter().map(|n| f64::from(n.value())).sum::<f64>() / (notes.len() as f64);
    let delta = ((f64::from(target_center.value()) - avg) / 12.0).round() as i16 * 12;
    if delta != 0 && notes.iter().all(|n| n.transpose(delta).is_ok()) {
        for n in notes.iter_mut() {
            *n = n.saturating_transpose(delta);
        }
    }
}

fn unsupported_style(style: VoicingStyle, tone_count: usize) -> ChordVoicingError {
    ChordVoicingError::UnsupportedVoicingStyle {
        style: style.label_zh().to_string(),
        tone_count,
    }
}
