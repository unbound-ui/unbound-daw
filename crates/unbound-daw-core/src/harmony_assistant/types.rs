use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::midi_fx::{ArpMode, PitchClass, ScaleType, StrumDirection, SyncRate};
use crate::timebase::{Tick, TickDuration};

pub const HARMONY_ASSISTANT_EXTENSION_KEY: &str = "harmony_assistant_v1";
pub const CHORD_PAD_COUNT: usize = 16;
pub const MAX_HARMONY_EVENTS: usize = 4096;
pub const MAX_CHORD_TENSIONS: usize = 3;
pub const MAX_CHORD_INVERSION: u8 = 3;
pub const MIN_PAD_OCTAVE_SHIFT: i8 = -2;
pub const MAX_PAD_OCTAVE_SHIFT: i8 = 2;
pub const DEFAULT_VOICING_MIN_MIDI: u8 = 48;
pub const DEFAULT_VOICING_MAX_MIDI: u8 = 79;
pub const MIN_VOICING_VOICES: usize = 3;
pub const MAX_VOICING_VOICES: usize = 6;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MIN_GATE_RATIO: f64 = 0.05;
pub const MAX_GATE_RATIO: f64 = 1.0;
pub const MIN_ARP_OCTAVES: u8 = 1;
pub const MAX_ARP_OCTAVES: u8 = 4;
pub const MAX_STRUM_SPREAD_TICKS: u32 = 1920;
pub const MAX_VELOCITY_DECAY: f64 = 0.8;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(transparent)]
pub struct HarmonyEventId(u64);

impl HarmonyEventId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum ChordQuality {
    #[default]
    Major,
    Minor,
    Augmented,
    Diminished,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Ninth,
}

impl ChordQuality {
    pub const ALL: [Self; 11] = [
        Self::Major,
        Self::Minor,
        Self::Augmented,
        Self::Diminished,
        Self::Sus2,
        Self::Sus4,
        Self::Major7,
        Self::Minor7,
        Self::Dominant7,
        Self::HalfDiminished7,
        Self::Ninth,
    ];

    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Augmented => &[0, 4, 8],
            Self::Diminished => &[0, 3, 6],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Ninth => &[0, 4, 7, 10, 14],
        }
    }

    pub const fn zh_name(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Augmented => "增三和弦",
            Self::Diminished => "减三和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Major7 => "大七和弦",
            Self::Minor7 => "小七和弦",
            Self::Dominant7 => "属七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Ninth => "九和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordTension {
    Add9,
    Flat9,
    Sharp9,
    Add11,
    Sharp11,
    Add13,
    Flat13,
}

impl ChordTension {
    pub const ALL: [Self; 7] = [
        Self::Add9,
        Self::Flat9,
        Self::Sharp9,
        Self::Add11,
        Self::Sharp11,
        Self::Add13,
        Self::Flat13,
    ];

    pub const fn semitone_offset(self) -> u8 {
        match self {
            Self::Add9 => 14,
            Self::Flat9 => 13,
            Self::Sharp9 => 15,
            Self::Add11 => 17,
            Self::Sharp11 => 18,
            Self::Add13 => 21,
            Self::Flat13 => 20,
        }
    }

    pub const fn pitch_class_offset(self) -> u8 {
        self.semitone_offset() % 12
    }

    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Add9 => "add9",
            Self::Flat9 => "b9",
            Self::Sharp9 => "#9",
            Self::Add11 => "add11",
            Self::Sharp11 => "#11",
            Self::Add13 => "add13",
            Self::Flat13 => "b13",
        }
    }

    pub const fn zh_name(self) -> &'static str {
        match self {
            Self::Add9 => "加九音",
            Self::Flat9 => "降九音",
            Self::Sharp9 => "升九音",
            Self::Add11 => "加十一音",
            Self::Sharp11 => "升十一音",
            Self::Add13 => "加十三音",
            Self::Flat13 => "降十三音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyChord {
    pub root: PitchClass,
    pub quality: ChordQuality,
    #[serde(default)]
    pub inversion: u8,
    #[serde(default)]
    pub slash_bass: Option<PitchClass>,
    #[serde(default)]
    pub tensions: Vec<ChordTension>,
}

impl Default for HarmonyChord {
    fn default() -> Self {
        Self::new(PitchClass::C, ChordQuality::Major)
    }
}

impl PartialOrd for HarmonyChord {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HarmonyChord {
    fn cmp(&self, other: &Self) -> Ordering {
        self.root
            .semitone()
            .cmp(&other.root.semitone())
            .then_with(|| self.quality.cmp(&other.quality))
            .then_with(|| self.inversion.cmp(&other.inversion))
            .then_with(|| {
                self.slash_bass
                    .map(PitchClass::semitone)
                    .cmp(&other.slash_bass.map(PitchClass::semitone))
            })
            .then_with(|| self.tensions.cmp(&other.tensions))
    }
}

impl HarmonyChord {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            inversion: 0,
            slash_bass: None,
            tensions: Vec::new(),
        }
    }

    pub fn with_inversion(mut self, inversion: u8) -> Self {
        self.inversion = inversion;
        self
    }

    pub fn with_slash_bass(mut self, bass: PitchClass) -> Self {
        self.slash_bass = Some(bass);
        self
    }

    pub fn with_tensions(mut self, mut tensions: Vec<ChordTension>) -> Self {
        tensions.sort();
        tensions.dedup();
        self.tensions = tensions;
        self
    }

    pub fn canonicalize(&mut self) {
        self.tensions.sort();
        self.tensions.dedup();
    }

    pub fn effective_bass(&self) -> PitchClass {
        if let Some(bass) = self.slash_bass {
            return bass;
        }
        let intervals = self.quality.intervals();
        let idx = usize::from(self.inversion) % intervals.len();
        PitchClass::from_semitone(self.root.semitone().wrapping_add(intervals[idx]))
    }

    pub fn pitch_classes(&self) -> Vec<PitchClass> {
        let mut seen = [false; 12];
        let mut out = Vec::new();
        let root_semi = self.root.semitone();

        for &interval in self.quality.intervals() {
            let pc = usize::from((root_semi + interval) % 12);
            if !seen[pc] {
                seen[pc] = true;
                out.push(PitchClass::from_semitone(pc as u8));
            }
        }
        for &tension in &self.tensions {
            let pc = usize::from((root_semi + tension.pitch_class_offset()) % 12);
            if !seen[pc] {
                seen[pc] = true;
                out.push(PitchClass::from_semitone(pc as u8));
            }
        }
        if let Some(bass) = self.slash_bass {
            let pc = usize::from(bass.semitone());
            if !seen[pc] {
                out.push(bass);
            }
        }
        out
    }

    pub fn root_position_voicing(&self, base_octave_midi: u8) -> Vec<u8> {
        let root_midi = base_octave_midi.saturating_add(self.root.semitone());
        let mut notes: Vec<u8> = self
            .quality
            .intervals()
            .iter()
            .map(|&interval| root_midi.saturating_add(interval).min(MAX_MIDI_PITCH))
            .collect();
        for &tension in &self.tensions {
            let pitch = root_midi
                .saturating_add(tension.semitone_offset())
                .min(MAX_MIDI_PITCH);
            if !notes.contains(&pitch) {
                notes.push(pitch);
            }
        }
        if let Some(bass) = self.slash_bass {
            let mut bass_midi = base_octave_midi
                .saturating_sub(12)
                .saturating_add(bass.semitone());
            while bass_midi >= root_midi && bass_midi >= 12 {
                bass_midi -= 12;
            }
            if !notes.contains(&bass_midi) {
                notes.push(bass_midi);
            }
        } else if self.inversion > 0 {
            let count = notes.len();
            let shifts = usize::from(self.inversion) % count;
            for item in notes.iter_mut().take(shifts) {
                *item = item.saturating_add(12).min(MAX_MIDI_PITCH);
            }
        }
        notes.sort_unstable();
        notes.dedup();
        notes
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum AccidentalPreference {
    Sharp,
    Flat,
    #[default]
    Auto,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum KeyMode {
    #[default]
    Major,
    NaturalMinor,
    HarmonicMinor,
    Dorian,
    Mixolydian,
}

impl KeyMode {
    pub const ALL: [Self; 5] = [
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::Dorian,
        Self::Mixolydian,
    ];

    pub const fn scale_intervals(self) -> [u8; 7] {
        match self {
            Self::Major => [0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => [0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
        }
    }

    pub const fn to_scale_type(self) -> ScaleType {
        match self {
            Self::Major => ScaleType::Major,
            Self::NaturalMinor => ScaleType::NaturalMinor,
            Self::HarmonicMinor => ScaleType::HarmonicMinor,
            Self::Dorian => ScaleType::Dorian,
            Self::Mixolydian => ScaleType::Mixolydian,
        }
    }

    pub const fn zh_name(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::Dorian => "多利亚调式",
            Self::Mixolydian => "混合利底亚调式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct KeySignature {
    pub tonic: PitchClass,
    pub mode: KeyMode,
}

impl PartialOrd for KeySignature {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for KeySignature {
    fn cmp(&self, other: &Self) -> Ordering {
        self.tonic
            .semitone()
            .cmp(&other.tonic.semitone())
            .then_with(|| self.mode.cmp(&other.mode))
    }
}

impl KeySignature {
    pub const fn new(tonic: PitchClass, mode: KeyMode) -> Self {
        Self { tonic, mode }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum HarmonicFunction {
    #[default]
    Tonic,
    Subdominant,
    Dominant,
    Borrowed,
    SecondaryDominant,
}

impl HarmonicFunction {
    pub const ALL: [Self; 5] = [
        Self::Tonic,
        Self::Subdominant,
        Self::Dominant,
        Self::Borrowed,
        Self::SecondaryDominant,
    ];

    pub const fn zh_name(self) -> &'static str {
        match self {
            Self::Tonic => "主功能",
            Self::Subdominant => "下属功能",
            Self::Dominant => "属功能",
            Self::Borrowed => "调式借用",
            Self::SecondaryDominant => "副属和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VoicingRange {
    pub min_midi: u8,
    pub max_midi: u8,
}

impl Default for VoicingRange {
    fn default() -> Self {
        Self {
            min_midi: DEFAULT_VOICING_MIN_MIDI,
            max_midi: DEFAULT_VOICING_MAX_MIDI,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingConfig {
    pub range: VoicingRange,
    pub avoid_parallel_fifths: bool,
    pub avoid_parallel_octaves: bool,
    pub prefer_common_tones: bool,
    pub keep_bass_lowest: bool,
    pub max_voice_step_semitones: u8,
}

impl Default for VoiceLeadingConfig {
    fn default() -> Self {
        Self {
            range: VoicingRange::default(),
            avoid_parallel_fifths: true,
            avoid_parallel_octaves: true,
            prefer_common_tones: true,
            keep_bass_lowest: true,
            max_voice_step_semitones: 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingResult {
    pub voicing: Vec<u8>,
    pub total_semitone_distance: u32,
    pub per_voice_deltas: Vec<i8>,
    pub common_tones: u8,
    pub avoided_parallels: bool,
    pub parallel_fifth_count: u8,
    pub parallel_octave_count: u8,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum PadRhythmPreset {
    #[default]
    PopEighthDrive,
    PianoSyncopatedBlock,
    BossaNovaSyncopation,
    ElectronicFourOnFloor,
    FolkBrokenChord,
    LyricalSustained,
}

impl PadRhythmPreset {
    pub const ALL: [Self; 6] = [
        Self::PopEighthDrive,
        Self::PianoSyncopatedBlock,
        Self::BossaNovaSyncopation,
        Self::ElectronicFourOnFloor,
        Self::FolkBrokenChord,
        Self::LyricalSustained,
    ];

    pub const fn zh_name(self) -> &'static str {
        match self {
            Self::PopEighthDrive => "流行八分推进",
            Self::PianoSyncopatedBlock => "钢琴柱式切分",
            Self::BossaNovaSyncopation => "波萨诺瓦切分",
            Self::ElectronicFourOnFloor => "电音四拍脉冲",
            Self::FolkBrokenChord => "民谣分解",
            Self::LyricalSustained => "抒情长音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PadPlayMode {
    BlockChord {
        follow_voice_leading: bool,
    },
    Arpeggio {
        mode: ArpMode,
        rate: SyncRate,
        octaves: u8,
        gate: f64,
    },
    Strum {
        direction: StrumDirection,
        spread_ticks: u32,
        velocity_decay: f64,
    },
    RhythmPattern {
        pattern: PadRhythmPreset,
        rate: SyncRate,
    },
}

impl Default for PadPlayMode {
    fn default() -> Self {
        Self::BlockChord {
            follow_voice_leading: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordPadSlot {
    pub index: u8,
    pub chord: HarmonyChord,
    pub function: HarmonicFunction,
    #[serde(default)]
    pub voicing_override: Option<Vec<u8>>,
    #[serde(default)]
    pub octave_shift: i8,
    #[serde(default)]
    pub play_mode: PadPlayMode,
}

impl ChordPadSlot {
    pub fn new(index: u8, chord: HarmonyChord, function: HarmonicFunction) -> Self {
        Self {
            index,
            chord,
            function,
            voicing_override: None,
            octave_shift: 0,
            play_mode: PadPlayMode::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordPadBank {
    pub slots: [ChordPadSlot; CHORD_PAD_COUNT],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyTimelineEvent {
    pub id: HarmonyEventId,
    pub start_tick: Tick,
    pub duration: TickDuration,
    pub chord: HarmonyChord,
    #[serde(default)]
    pub voicing_override: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyAssistantState {
    pub key: KeySignature,
    #[serde(default)]
    pub timeline_chords: Vec<HarmonyTimelineEvent>,
    pub pad_bank: ChordPadBank,
    #[serde(default)]
    pub voice_leading: VoiceLeadingConfig,
    #[serde(default)]
    pub last_voicing: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum HarmonyError {
    #[error("chord inversion {inversion} exceeds maximum {max}")]
    InvalidInversion { inversion: u8, max: u8 },
    #[error("chord tensions count {count} exceeds maximum {max}")]
    TooManyTensions { count: usize, max: usize },
    #[error("chord pad index {index} out of bounds (expected 0..{max})")]
    InvalidPadIndex { index: u8, max: usize },
    #[error("pad octave shift {shift} out of range [{min}, {max}]")]
    InvalidOctaveShift { shift: i8, min: i8, max: i8 },
    #[error("invalid voicing range [{min_midi}, {max_midi}]")]
    InvalidVoicingRange { min_midi: u8, max_midi: u8 },
    #[error("voicing pitch {pitch} exceeds 127")]
    InvalidVoicingNote { pitch: u8 },
    #[error("field '{field}' value {value} must be finite and within [{min}, {max}]")]
    InvalidFiniteRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("field '{field}' value {value} must be within [{min}, {max}]")]
    InvalidIntRange {
        field: &'static str,
        value: i64,
        min: i64,
        max: i64,
    },
    #[error("harmony timeline event count {count} exceeds maximum {max}")]
    TimelineCapacityExceeded { count: usize, max: usize },
    #[error("duplicate harmony timeline event id {}", id.get())]
    DuplicateTimelineEventId { id: HarmonyEventId },
    #[error("harmony timeline event {} not found", id.get())]
    TimelineEventNotFound { id: HarmonyEventId },
    #[error("progression must contain at least one chord")]
    EmptyProgression,
    #[error("invalid harmony assistant extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
    #[error("project revision overflow")]
    RevisionOverflow,
}
