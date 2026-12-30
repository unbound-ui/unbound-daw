use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::timebase::{Tick, TimeSignature};

pub const NOTATION_SCHEMA_VERSION: u16 = 1;
pub const NOTATION_STUDIO_EXTENSION_KEY: &str = "notation_studio_v1";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NotationModelError {
    #[error("invalid midi pitch: {0}")]
    InvalidMidiPitch(u8),
    #[error("invalid key signature fifths: {0}")]
    InvalidKeyFifths(i8),
    #[error("invalid duration ticks: {0}")]
    InvalidDuration(u64),
    #[error("invalid time signature numerator: {0}")]
    InvalidTimeSignatureNumerator(u8),
    #[error("invalid tempo map: {0}")]
    InvalidTempoMap(String),
    #[error("invalid persisted notation payload: {0}")]
    InvalidPersistence(String),
    #[error("unsupported notation schema version: {0}")]
    UnsupportedSchemaVersion(u16),
    #[error("empty note spelling input")]
    EmptySpellingInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PartId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceLane {
    Voice1,
    Voice2,
    Voice3,
    Voice4,
}

impl VoiceLane {
    pub const fn prefers_stem_up(self) -> bool {
        matches!(self, Self::Voice1 | Self::Voice3)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaffIndex {
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl PitchLetter {
    pub const ALL: [Self; 7] = [
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::A,
        Self::B,
    ];

    pub const fn diatonic_index(self) -> i8 {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }

    pub const fn from_diatonic_index(idx: i8) -> Self {
        match idx.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub const fn natural_semitone(self) -> i8 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccidentalKind {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalKind {
    pub const fn semitone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub const fn from_semitone_offset(offset: i8) -> Option<Self> {
        match offset {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: ScaleMode,
}

impl Default for KeySignature {
    fn default() -> Self {
        Self {
            fifths: 0,
            mode: ScaleMode::Major,
        }
    }
}

impl KeySignature {
    pub fn new(fifths: i8, mode: ScaleMode) -> Result<Self, NotationModelError> {
        if !(-7..=7).contains(&fifths) {
            return Err(NotationModelError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub const fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: ScaleMode::Major,
        }
    }

    pub fn tonic_pitch_class(self) -> u8 {
        let major_pc = ((i16::from(self.fifths) * 7).rem_euclid(12)) as u8;
        match self.mode {
            ScaleMode::Major => major_pc,
            ScaleMode::Minor => (major_pc + 9) % 12,
        }
    }

    pub fn diatonic_accidentals(self) -> [i8; 7] {
        let mut acc = [0_i8; 7];
        const SHARP_ORDER: [usize; 7] = [3, 0, 4, 1, 5, 2, 6];
        const FLAT_ORDER: [usize; 7] = [6, 2, 5, 1, 4, 0, 3];
        if self.fifths > 0 {
            for &idx in SHARP_ORDER.iter().take(self.fifths as usize) {
                acc[idx] = 1;
            }
        } else if self.fifths < 0 {
            for &idx in FLAT_ORDER.iter().take(self.fifths.unsigned_abs() as usize) {
                acc[idx] = -1;
            }
        }
        acc
    }

    pub fn tonic_diatonic_index(self) -> i8 {
        let major_letter = (i16::from(self.fifths) * 4).rem_euclid(7) as i8;
        match self.mode {
            ScaleMode::Major => major_letter,
            ScaleMode::Minor => (major_letter + 5).rem_euclid(7),
        }
    }

    pub fn in_key_pitch_classes(self) -> BTreeSet<u8> {
        let acc = self.diatonic_accidentals();
        let mut set = BTreeSet::new();
        for letter in PitchLetter::ALL {
            let idx = letter.diatonic_index() as usize;
            let pc = (i16::from(letter.natural_semitone()) + i16::from(acc[idx])).rem_euclid(12);
            set.insert(pc as u8);
        }
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JianpuMode {
    #[default]
    MovableDo,
    FixedDo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct JianpuDegree {
    pub numeral: u8,
    pub accidental: Option<AccidentalKind>,
    pub octave_dots: i8,
    pub underline_count: u8,
    pub dash_count: u8,
    pub dot_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SpelledPitch {
    pub letter: PitchLetter,
    pub accidental: AccidentalKind,
    pub octave: i8,
    pub written_midi: u8,
    pub sounding_midi: u8,
    pub jianpu: JianpuDegree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurationKind {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl DurationKind {
    pub const ALL_DESC: [Self; 6] = [
        Self::Whole,
        Self::Half,
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
    ];

    pub const fn base_ticks_ppq960(self) -> u64 {
        match self {
            Self::Whole => 3840,
            Self::Half => 1920,
            Self::Quarter => 960,
            Self::Eighth => 480,
            Self::Sixteenth => 240,
            Self::ThirtySecond => 120,
        }
    }

    pub const fn ticks_with_dots(self, dots: u8) -> u64 {
        let base = self.base_ticks_ppq960();
        match dots {
            0 => base,
            1 => base + base / 2,
            _ => base + base / 2 + base / 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TupletGroup {
    pub actual_notes: u8,
    pub normal_notes: u8,
    pub unit: DurationKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArticulationKind {
    Staccato,
    Staccatissimo,
    Tenuto,
    Accent,
    Marcato,
    Fermata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynamicMarking {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Sfz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarlineStyle {
    #[default]
    Normal,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClefPolicy {
    #[default]
    Treble,
    Bass,
    Alto,
    Tenor,
    GrandStaff {
        split_pitch: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranspositionPreset {
    #[default]
    ConcertC,
    Bb,
    Eb,
    F,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstrumentProfile {
    pub name: String,
    pub transposition: TranspositionPreset,
    pub written_minus_sounding_semitones: i8,
    pub key_fifths_delta: i8,
}

impl Default for InstrumentProfile {
    fn default() -> Self {
        Self {
            name: String::from("Piano"),
            transposition: TranspositionPreset::ConcertC,
            written_minus_sounding_semitones: 0,
            key_fifths_delta: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationEvent {
    pub start_tick: Tick,
    pub duration_ticks: u64,
    pub kind: NotationEventKind,
    pub duration_kind: DurationKind,
    pub dots: u8,
    pub tuplet: Option<TupletGroup>,
    pub tie_start: bool,
    pub tie_stop: bool,
    pub staff: StaffIndex,
    pub articulations: BTreeSet<ArticulationKind>,
    pub dynamic: Option<DynamicMarking>,
    pub source_note_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NotationEventKind {
    Note {
        pitch: SpelledPitch,
        velocity: u8,
    },
    Chord {
        pitches: Vec<SpelledPitch>,
        velocity: u8,
    },
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationMeasure {
    pub bar_index: u32,
    pub start_tick: Tick,
    pub length_ticks: u64,
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub tempo_bpm_milli: Option<u32>,
    pub barline_left: BarlineStyle,
    pub barline_right: BarlineStyle,
    pub voices: BTreeMap<VoiceLane, Vec<NotationEvent>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScorePart {
    pub id: PartId,
    pub name: String,
    pub instrument: InstrumentProfile,
    pub clef_policy: ClefPolicy,
    pub measures: Vec<NotationMeasure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant7,
    Major7,
    Minor7,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordSymbolEvent {
    pub root_pc: u8,
    pub quality: ChordQuality,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricSyllable {
    pub text: String,
    pub hyphenated_next: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GlobalMarking {
    Rehearsal { label: String },
    TempoText { text: String },
    Fermata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationDocument {
    pub schema_version: u16,
    pub title: String,
    pub composer: String,
    pub lyricist: String,
    pub parts: BTreeMap<PartId, ScorePart>,
    pub chord_symbols: BTreeMap<Tick, ChordSymbolEvent>,
    pub lyrics: BTreeMap<(PartId, VoiceLane, Tick), LyricSyllable>,
    pub global_markings: BTreeMap<Tick, Vec<GlobalMarking>>,
}

impl Default for NotationDocument {
    fn default() -> Self {
        Self {
            schema_version: NOTATION_SCHEMA_VERSION,
            title: String::new(),
            composer: String::new(),
            lyricist: String::new(),
            parts: BTreeMap::new(),
            chord_symbols: BTreeMap::new(),
            lyrics: BTreeMap::new(),
            global_markings: BTreeMap::new(),
        }
    }
}
