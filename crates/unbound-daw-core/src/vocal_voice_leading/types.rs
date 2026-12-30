use serde::{Deserialize, Serialize};

use crate::timebase::Tick;

pub const CHORD_MASK_FULL_12: u16 = 0x0FFF;
pub const MAX_UPPER_VOICE_SPACING: u8 = 12;

pub const PENALTY_PARALLEL_FIFTH: u64 = 500;
pub const PENALTY_PARALLEL_OCTAVE: u64 = 600;
pub const PENALTY_HIDDEN_FIFTH_OCTAVE: u64 = 150;
pub const PENALTY_UNRESOLVED_LEADING_TONE: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VoiceRange {
    pub min_midi: u8,
    pub max_midi: u8,
}

impl VoiceRange {
    pub const fn new(min_midi: u8, max_midi: u8) -> Self {
        Self { min_midi, max_midi }
    }

    pub const fn contains(self, midi: u8) -> bool {
        midi >= self.min_midi && midi <= self.max_midi
    }
}

pub const SOPRANO_RANGE: VoiceRange = VoiceRange::new(60, 81);
pub const ALTO_RANGE: VoiceRange = VoiceRange::new(55, 74);
pub const TENOR_RANGE: VoiceRange = VoiceRange::new(48, 67);
pub const BASS_RANGE: VoiceRange = VoiceRange::new(40, 60);

pub const SOPRANO_HIGH_RANGE: VoiceRange = VoiceRange::new(60, 84);
pub const ALTO_LOW_RANGE: VoiceRange = VoiceRange::new(52, 72);
pub const TENOR_LOW_RANGE: VoiceRange = VoiceRange::new(45, 65);
pub const BASS_LOW_RANGE: VoiceRange = VoiceRange::new(28, 55);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VoiceMode {
    FourPartSatb,
    EightPartChoir,
}

impl VoiceMode {
    pub const fn voice_count(self) -> usize {
        match self {
            Self::FourPartSatb => 4,
            Self::EightPartChoir => 8,
        }
    }

    pub const fn parts(self) -> &'static [VoicePart] {
        match self {
            Self::FourPartSatb => &[
                VoicePart::Soprano,
                VoicePart::Alto,
                VoicePart::Tenor,
                VoicePart::Bass,
            ],
            Self::EightPartChoir => &[
                VoicePart::SopranoHigh,
                VoicePart::Soprano,
                VoicePart::Alto,
                VoicePart::AltoLow,
                VoicePart::Tenor,
                VoicePart::TenorLow,
                VoicePart::Bass,
                VoicePart::BassLow,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VoicePart {
    SopranoHigh,
    Soprano,
    Alto,
    AltoLow,
    Tenor,
    TenorLow,
    Bass,
    BassLow,
}

impl VoicePart {
    pub const fn range(self) -> VoiceRange {
        match self {
            Self::SopranoHigh => SOPRANO_HIGH_RANGE,
            Self::Soprano => SOPRANO_RANGE,
            Self::Alto => ALTO_RANGE,
            Self::AltoLow => ALTO_LOW_RANGE,
            Self::Tenor => TENOR_RANGE,
            Self::TenorLow => TENOR_LOW_RANGE,
            Self::Bass => BASS_RANGE,
            Self::BassLow => BASS_LOW_RANGE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyContext {
    pub tonic_pc: u8,
    pub is_minor: bool,
}

impl KeyContext {
    pub const fn new(tonic_pc: u8, is_minor: bool) -> Self {
        Self { tonic_pc, is_minor }
    }

    pub const fn leading_tone_pc(self) -> u8 {
        (self.tonic_pc + 11) % 12
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChordSpan {
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub root_pc: u8,
    pub chord_mask_12: u16,
    pub bass_pc: Option<u8>,
}

impl ChordSpan {
    pub const fn new(start_tick: Tick, end_tick: Tick, root_pc: u8, chord_mask_12: u16) -> Self {
        Self {
            start_tick,
            end_tick,
            root_pc,
            chord_mask_12,
            bass_pc: None,
        }
    }

    pub const fn with_bass_pc(mut self, bass_pc: u8) -> Self {
        self.bass_pc = Some(bass_pc);
        self
    }

    pub const fn target_bass_pc(self) -> u8 {
        match self.bass_pc {
            Some(pc) => pc,
            None => self.root_pc,
        }
    }

    pub const fn contains_pc(self, pc: u8) -> bool {
        if pc >= 12 {
            return false;
        }
        (self.chord_mask_12 & (1u16 << pc)) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LeadPitchPoint {
    pub tick: Tick,
    pub midi_note: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VoiceWeights {
    pub soprano: u32,
    pub alto: u32,
    pub tenor: u32,
    pub bass: u32,
}

impl VoiceWeights {
    pub const fn satb_array(self) -> [u32; 4] {
        [self.soprano, self.alto, self.tenor, self.bass]
    }

    pub const fn choir_array(self) -> [u32; 8] {
        [
            self.soprano,
            self.soprano,
            self.alto,
            self.alto,
            self.tenor,
            self.tenor,
            self.bass,
            self.bass,
        ]
    }
}

impl Default for VoiceWeights {
    fn default() -> Self {
        Self {
            soprano: 10,
            alto: 10,
            tenor: 10,
            bass: 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingRequest {
    pub mode: VoiceMode,
    pub chords: Vec<ChordSpan>,
    pub lead_pitch_track: Vec<LeadPitchPoint>,
    pub key: Option<KeyContext>,
    pub weights: VoiceWeights,
}

impl VoiceLeadingRequest {
    pub fn new(mode: VoiceMode, chords: Vec<ChordSpan>) -> Self {
        Self {
            mode,
            chords,
            lead_pitch_track: Vec::new(),
            key: None,
            weights: VoiceWeights::default(),
        }
    }

    pub fn with_key(mut self, key: KeyContext) -> Self {
        self.key = Some(key);
        self
    }

    pub fn with_lead_pitch_track(mut self, lead_pitch_track: Vec<LeadPitchPoint>) -> Self {
        self.lead_pitch_track = lead_pitch_track;
        self
    }

    pub fn with_weights(mut self, weights: VoiceWeights) -> Self {
        self.weights = weights;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicedChord {
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub root_pc: u8,
    pub midi_notes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VoiceLeadingDiagnostics {
    pub parallel_fifths: u32,
    pub parallel_octaves: u32,
    pub voice_crossings: u32,
    pub total_movement_semitones: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingSolution {
    pub mode: VoiceMode,
    pub voice_parts: Vec<VoicePart>,
    pub voicings: Vec<VoicedChord>,
    pub diagnostics: VoiceLeadingDiagnostics,
    pub hidden_fifths_octaves: u32,
    pub unresolved_leading_tones: u32,
    pub total_cost: u64,
}
