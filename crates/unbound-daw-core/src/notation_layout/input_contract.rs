use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub type PartId = u32;
pub type Tick = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
    pub fn diatonic_index(self) -> i32 {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AccidentalKind {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClefPolicy {
    Treble,
    Bass,
    Alto,
    Tenor,
    GrandStaff { split_pitch: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VoiceLane {
    Voice1,
    Voice2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DurationKind {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl DurationKind {
    pub fn base_quarters(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
        }
    }

    pub fn beam_count(self) -> u8 {
        match self {
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::Whole | Self::Half | Self::Quarter => 0,
        }
    }

    pub fn is_filled_head(self) -> bool {
        !matches!(self, Self::Whole | Self::Half)
    }

    pub fn has_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TupletGroup {
    pub actual: u8,
    pub normal: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureSpec {
    pub fn quarters_per_measure(self) -> f64 {
        let denom = if self.denominator == 0 {
            4.0
        } else {
            f64::from(self.denominator)
        };
        f64::from(self.numerator) * (4.0 / denom)
    }

    pub fn beat_group_quarters(self) -> f64 {
        if self.denominator == 8 && self.numerator.is_multiple_of(3) && self.numerator >= 6 {
            1.5
        } else if self.denominator == 8 {
            0.5
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeKind {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: ModeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarlineStyle {
    Single,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ArticulationKind {
    Staccato,
    Accent,
    Tenuto,
    Fermata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DynamicMarking {
    Pianissimo,
    Piano,
    MezzoPiano,
    MezzoForte,
    Forte,
    Fortissimo,
    Sfz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpelledPitch {
    pub letter: PitchLetter,
    pub accidental: Option<AccidentalKind>,
    pub octave: i8,
    pub written_midi: u8,
    pub sounding_midi: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotationEventKind {
    Note {
        note_id: u64,
        pitch: SpelledPitch,
    },
    Chord {
        note_ids: Vec<u64>,
        pitches: Vec<SpelledPitch>,
    },
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationEvent {
    pub id: u64,
    pub onset_ticks: u64,
    pub duration_kind: DurationKind,
    pub dots: u8,
    pub tuplet: Option<TupletGroup>,
    pub tie_start: bool,
    pub tie_stop: bool,
    pub articulations: BTreeSet<ArticulationKind>,
    pub dynamic: Option<DynamicMarking>,
    pub kind: NotationEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationMeasure {
    pub bar_index: u32,
    pub time_signature: TimeSignatureSpec,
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
    pub clef_policy: ClefPolicy,
    pub measures: Vec<NotationMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordSymbolEvent {
    pub id: u64,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricSyllable {
    pub id: u64,
    pub part_id: PartId,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub text: String,
    pub hyphen_to_next: bool,
    pub extend_to_next: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationDocument {
    pub schema_version: u16,
    pub title: String,
    pub composer: String,
    pub lyricist: String,
    pub ppq: u32,
    pub parts: BTreeMap<PartId, ScorePart>,
    pub chord_symbols: BTreeMap<Tick, ChordSymbolEvent>,
    pub lyrics: BTreeMap<(PartId, VoiceLane, Tick), LyricSyllable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    Page,
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub mode: LayoutMode,
    pub page_width_sp: f32,
    pub page_height_sp: f32,
    pub margin_left_sp: f32,
    pub margin_right_sp: f32,
    pub margin_top_sp: f32,
    pub margin_bottom_sp: f32,
    pub staff_distance_sp: f32,
    pub system_gap_sp: f32,
    pub first_system_indent_sp: f32,
    pub gourlay_scale: f32,
    pub gourlay_base_offset: f32,
    pub min_duration_quarters: f64,
    pub last_system_justify_threshold: f32,
    pub max_beam_slope: f32,
    pub min_stem_length_sp: f32,
}

impl LayoutConfig {
    pub fn default_page() -> Self {
        Self {
            mode: LayoutMode::Page,
            page_width_sp: 120.0,
            page_height_sp: 169.7,
            margin_left_sp: 8.5,
            margin_right_sp: 8.5,
            margin_top_sp: 10.0,
            margin_bottom_sp: 10.0,
            staff_distance_sp: 7.0,
            system_gap_sp: 10.0,
            first_system_indent_sp: 4.0,
            gourlay_scale: 1.55,
            gourlay_base_offset: 1.35,
            min_duration_quarters: 0.25,
            last_system_justify_threshold: 0.60,
            max_beam_slope: 0.25,
            min_stem_length_sp: 2.5,
        }
    }

    pub fn default_scroll() -> Self {
        Self {
            mode: LayoutMode::Scroll,
            page_width_sp: 2000.0,
            ..Self::default_page()
        }
    }

    pub fn usable_width_sp(&self) -> f32 {
        (self.page_width_sp - self.margin_left_sp - self.margin_right_sp).max(20.0)
    }

    pub fn usable_height_sp(&self) -> f32 {
        (self.page_height_sp - self.margin_top_sp - self.margin_bottom_sp).max(20.0)
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NotationLayoutError {
    #[error("invalid layout configuration: {reason}")]
    InvalidConfig { reason: String },
    #[error("document contains zero parts")]
    EmptyDocument,
    #[error("document ppq must be greater than zero")]
    InvalidPpq,
}
