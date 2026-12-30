use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::ModelError;
use crate::patch::ValueError;
use crate::sandbox::SandboxError;
use crate::timebase::{TimeSignature, TimebaseError};

pub const MIN_BASS_MIDI_PITCH: u8 = 28;
pub const MAX_BASS_MIDI_PITCH: u8 = 55;
pub const MIN_HARMONY_MIDI_PITCH: u8 = 48;
pub const MAX_HARMONY_MIDI_PITCH: u8 = 84;
pub const MAX_PROGRESSION_BARS: u16 = 64;
pub const DEFAULT_AUTO_PROGRESSION_BARS: u16 = 4;

#[derive(Debug, Error)]
pub enum SymbolicAccompError {
    #[error("chord progression cannot be empty when policy is reject")]
    EmptyChordProgression,
    #[error("bar count must be between 1 and {MAX_PROGRESSION_BARS}, got {0}")]
    InvalidBarCount(u16),
    #[error("invalid euclidean parameters: pulses={pulses}, steps={steps}")]
    InvalidEuclideanParams { pulses: usize, steps: usize },
    #[error("invalid pitch class {0}, expected 0..=11")]
    InvalidPitchClass(u8),
    #[error("invalid chord duration beats {0}, must be >= 1")]
    InvalidChordDurationBeats(u8),
    #[error("invalid variant count {0}, expected 1..=3")]
    InvalidVariantCount(usize),
    #[error("invalid midi pitch {0}")]
    InvalidMidiPitch(u8),
    #[error("invalid midi velocity {0}")]
    InvalidMidiVelocity(u8),
    #[error("tick overflow during accompaniment generation")]
    TickOverflow,
    #[error("timebase error: {0}")]
    Timebase(#[from] TimebaseError),
    #[error("model error: {0}")]
    Model(#[from] ModelError),
    #[error("value error: {0}")]
    Value(#[from] ValueError),
    #[error("sandbox error: {0}")]
    Sandbox(#[from] SandboxError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    pub fn next_range_i16(&mut self, min_inclusive: i16, max_inclusive: i16) -> i16 {
        if max_inclusive <= min_inclusive {
            return min_inclusive;
        }
        let span = i32::from(max_inclusive) - i32::from(min_inclusive) + 1;
        let offset = (self.next_u64() % (span as u64)) as i32;
        (i32::from(min_inclusive) + offset) as i16
    }

    pub fn next_usize(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        (self.next_u64() % (upper_exclusive as u64)) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PitchClass(u8);

impl PitchClass {
    pub const C: Self = Self(0);
    pub const C_SHARP: Self = Self(1);
    pub const D: Self = Self(2);
    pub const D_SHARP: Self = Self(3);
    pub const E: Self = Self(4);
    pub const F: Self = Self(5);
    pub const F_SHARP: Self = Self(6);
    pub const G: Self = Self(7);
    pub const G_SHARP: Self = Self(8);
    pub const A: Self = Self(9);
    pub const A_SHARP: Self = Self(10);
    pub const B: Self = Self(11);

    pub fn new(value: u8) -> Result<Self, SymbolicAccompError> {
        if value >= 12 {
            return Err(SymbolicAccompError::InvalidPitchClass(value));
        }
        Ok(Self(value))
    }

    pub const fn from_midi(midi_pitch: u8) -> Self {
        Self(midi_pitch % 12)
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn transpose(self, semitones: i8) -> Self {
        let shifted = (self.0 as i16 + semitones as i16).rem_euclid(12);
        Self(shifted as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    Ionian,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Aeolian,
    Locrian,
    HarmonicMinor,
}

impl ScaleMode {
    pub const fn intervals(self) -> [u8; 7] {
        match self {
            Self::Ionian => [0, 2, 4, 5, 7, 9, 11],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => [0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Self::Aeolian => [0, 2, 3, 5, 7, 8, 10],
            Self::Locrian => [0, 1, 3, 5, 6, 8, 10],
            Self::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
        }
    }

    pub fn pitch_classes(self, tonic: PitchClass) -> [PitchClass; 7] {
        let ivs = self.intervals();
        [
            tonic.transpose(ivs[0] as i8),
            tonic.transpose(ivs[1] as i8),
            tonic.transpose(ivs[2] as i8),
            tonic.transpose(ivs[3] as i8),
            tonic.transpose(ivs[4] as i8),
            tonic.transpose(ivs[5] as i8),
            tonic.transpose(ivs[6] as i8),
        ]
    }

    pub fn contains(self, tonic: PitchClass, pc: PitchClass) -> bool {
        let pcs = self.pitch_classes(tonic);
        pcs.contains(&pc)
    }

    pub fn diatonic_triad_quality(self, degree_index: usize) -> ChordQuality {
        let ivs = self.intervals();
        let root = ivs[degree_index % 7];
        let third_raw = ivs[(degree_index + 2) % 7];
        let fifth_raw = ivs[(degree_index + 4) % 7];
        let third = (third_raw + 12 - root) % 12;
        let fifth = (fifth_raw + 12 - root) % 12;
        match (third, fifth) {
            (4, 7) => ChordQuality::Major,
            (3, 7) => ChordQuality::Minor,
            (3, 6) => ChordQuality::Diminished,
            (4, 8) => ChordQuality::Augmented,
            _ => ChordQuality::Major,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Sus2,
    Sus4,
}

impl ChordQuality {
    pub fn intervals(self) -> Vec<u8> {
        match self {
            Self::Major => vec![0, 4, 7],
            Self::Minor => vec![0, 3, 7],
            Self::Diminished => vec![0, 3, 6],
            Self::Augmented => vec![0, 4, 8],
            Self::Dominant7 => vec![0, 4, 7, 10],
            Self::Major7 => vec![0, 4, 7, 11],
            Self::Minor7 => vec![0, 3, 7, 10],
            Self::HalfDiminished7 => vec![0, 3, 6, 10],
            Self::Sus2 => vec![0, 2, 7],
            Self::Sus4 => vec![0, 5, 7],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass_override: Option<PitchClass>,
    pub duration_beats: u8,
}

impl ChordSymbol {
    pub fn new(
        root: PitchClass,
        quality: ChordQuality,
        duration_beats: u8,
    ) -> Result<Self, SymbolicAccompError> {
        if duration_beats == 0 {
            return Err(SymbolicAccompError::InvalidChordDurationBeats(0));
        }
        Ok(Self {
            root,
            quality,
            bass_override: None,
            duration_beats,
        })
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass_override = Some(bass);
        self
    }

    pub fn effective_bass(&self) -> PitchClass {
        self.bass_override.unwrap_or(self.root)
    }

    pub fn pitch_classes(&self) -> Vec<PitchClass> {
        self.quality
            .intervals()
            .into_iter()
            .map(|iv| self.root.transpose(iv as i8))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleTemplate {
    Pop,
    Rock,
    Jazz,
    LoFi,
    Cinematic,
    Edm,
    Funk,
    Trap,
    OddMeter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarmonyTexture {
    BlockChords,
    ArpeggioUpDown,
    CompingSyncopated,
    SustainedPad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BassPattern {
    RootOctave,
    WalkingPassing,
    SyncopatedFunk,
    SubPedal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumVoice {
    Kick,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    Percussion,
}

impl DrumVoice {
    pub const fn gm_pitch(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::Snare => 38,
            Self::Clap => 39,
            Self::ClosedHat => 42,
            Self::OpenHat => 46,
            Self::Percussion => 37,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccompRole {
    Drums,
    Bass,
    Harmony,
    Arpeggio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmptyProgressionPolicy {
    AutoSynthesize,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariantProfile {
    CleanGroove,
    SyncopatedAdvance,
    LushTexture,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolicMidiEvent {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub role: AccompRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackEventStream {
    pub role: AccompRole,
    pub track_label: String,
    pub events: Vec<SymbolicMidiEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccompanimentRequest {
    pub tonic: PitchClass,
    pub scale_mode: ScaleMode,
    pub time_signature: TimeSignature,
    pub style: StyleTemplate,
    pub harmony_texture: HarmonyTexture,
    pub bass_pattern: BassPattern,
    pub bars: u16,
    pub seed: u64,
    pub chord_progression: Vec<ChordSymbol>,
    pub empty_progression_policy: EmptyProgressionPolicy,
    pub include_arpeggio_layer: bool,
    pub enable_phrase_fills: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceLeadingMetrics {
    pub average_semitone_movement: f64,
    pub max_semitone_movement: u8,
    pub voice_crossing_count: usize,
    pub harmony_bass_collision_count: usize,
    pub parallel_fifth_or_octave_violations: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccompanimentQualityReport {
    pub total_ticks: u64,
    pub bars: u16,
    pub in_scale_ratio: f64,
    pub kick_bass_alignment_ratio: f64,
    pub voice_leading: VoiceLeadingMetrics,
    pub event_counts_by_role: BTreeMap<AccompRole, usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccompanimentEnsemble {
    pub seed: u64,
    pub profile: VariantProfile,
    pub resolved_chords: Vec<ChordSymbol>,
    pub drums: TrackEventStream,
    pub bass: TrackEventStream,
    pub harmony: TrackEventStream,
    pub arpeggio: Option<TrackEventStream>,
    pub kick_onset_ticks: Vec<u64>,
    pub quality: AccompanimentQualityReport,
}
