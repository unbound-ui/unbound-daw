use std::collections::BTreeSet;
use std::fmt;

#[cfg(test)]
mod tests;

const NOTE_NAMES_SHARP: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const NOTE_NAMES_FLAT: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

const MAJOR_INTERVALS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NATURAL_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const HARMONIC_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 11];
const MELODIC_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 9, 11];

const TRIAD_MAJOR: [u8; 3] = [0, 4, 7];
const TRIAD_MINOR: [u8; 3] = [0, 3, 7];
const TRIAD_DIMINISHED: [u8; 3] = [0, 3, 6];
const TRIAD_AUGMENTED: [u8; 3] = [0, 4, 8];

const SEVENTH_MAJOR: [u8; 4] = [0, 4, 7, 11];
const SEVENTH_DOMINANT: [u8; 4] = [0, 4, 7, 10];
const SEVENTH_MINOR: [u8; 4] = [0, 3, 7, 10];
const SEVENTH_HALF_DIMINISHED: [u8; 4] = [0, 3, 6, 10];
const SEVENTH_DIMINISHED: [u8; 4] = [0, 3, 6, 9];
const SEVENTH_MINOR_MAJOR: [u8; 4] = [0, 3, 7, 11];
const SEVENTH_AUGMENTED_MAJOR: [u8; 4] = [0, 4, 8, 11];

const ALL_QUALITIES: [ChordQuality; 11] = [
    ChordQuality::Major,
    ChordQuality::Minor,
    ChordQuality::Diminished,
    ChordQuality::Augmented,
    ChordQuality::Major7,
    ChordQuality::Dominant7,
    ChordQuality::Minor7,
    ChordQuality::HalfDiminished7,
    ChordQuality::Diminished7,
    ChordQuality::MinorMajor7,
    ChordQuality::AugmentedMajor7,
];

const DEFAULT_MIN_MIDI: u8 = 48;
const DEFAULT_MAX_MIDI: u8 = 84;
const MAX_TEMPO_BPM: f64 = 400.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ChordPlannerError {
    EmptyChordNotes,
    TooFewChordNotes {
        count: usize,
    },
    TooManyChordNotes {
        count: usize,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    UnrecognizedChord {
        pitch_classes: Vec<u8>,
    },
    EmptyProgression,
    InvalidDurationBeats {
        index: usize,
        beats: f64,
    },
    InvalidTempoBpm {
        bpm: f64,
    },
    KeyMismatch {
        index: usize,
        chord_symbol: String,
        out_of_key: Vec<String>,
    },
    VoiceLeadingRangeInvalid {
        min_midi: u8,
        max_midi: u8,
    },
}

impl fmt::Display for ChordPlannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordNotes => write!(f, "和弦音符列表不能为空"),
            Self::TooFewChordNotes { count } => {
                write!(f, "识别和弦至少需要 3 个不同音高类，当前仅有 {count} 个")
            }
            Self::TooManyChordNotes { count } => {
                write!(
                    f,
                    "当前仅支持三和弦与七和弦（3 至 4 个不同音高类），当前有 {count} 个"
                )
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(f, "无效的 MIDI 音高 {pitch}，有效范围为 0 至 127")
            }
            Self::UnrecognizedChord { pitch_classes } => {
                write!(
                    f,
                    "无法识别音高类集合 {pitch_classes:?} 对应的三和弦或七和弦"
                )
            }
            Self::EmptyProgression => write!(f, "和弦进行不能为空"),
            Self::InvalidDurationBeats { index, beats } => {
                write!(f, "第 {index} 个和弦的时值无效（{beats}），必须为有限正数")
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(
                    f,
                    "速度参数无效（{bpm} BPM），必须为大于 0 且不超过 400 的有限数值"
                )
            }
            Self::KeyMismatch {
                index,
                chord_symbol,
                out_of_key,
            } => write!(
                f,
                "第 {index} 个和弦 {chord_symbol} 包含调外音：{}",
                out_of_key.join("、")
            ),
            Self::VoiceLeadingRangeInvalid { min_midi, max_midi } => {
                write!(
                    f,
                    "声部音域无效（{min_midi} 至 {max_midi}），要求 0 <= 下界 < 上界 <= 127 且跨度至少 12 半音"
                )
            }
        }
    }
}

impl std::error::Error for ChordPlannerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchClass(u8);

impl PitchClass {
    pub const fn new(semitone: u8) -> Self {
        Self(semitone % 12)
    }

    pub fn from_midi(midi: u8) -> Result<Self, ChordPlannerError> {
        if midi > 127 {
            return Err(ChordPlannerError::InvalidMidiPitch { pitch: midi });
        }
        Ok(Self(midi % 12))
    }

    pub const fn semitone(self) -> u8 {
        self.0
    }

    pub const fn name_sharp(self) -> &'static str {
        NOTE_NAMES_SHARP[self.0 as usize]
    }

    pub const fn name_flat(self) -> &'static str {
        NOTE_NAMES_FLAT[self.0 as usize]
    }

    pub const fn transpose(self, semitones: i8) -> Self {
        let shifted = (self.0 as i16 + semitones as i16).rem_euclid(12);
        Self(shifted as u8)
    }

    pub const fn interval_to(self, other: Self) -> u8 {
        (other.0 + 12 - self.0) % 12
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
}

impl ScaleMode {
    pub const fn intervals(self) -> [u8; 7] {
        match self {
            Self::Major => MAJOR_INTERVALS,
            Self::NaturalMinor => NATURAL_MINOR_INTERVALS,
            Self::HarmonicMinor => HARMONIC_MINOR_INTERVALS,
            Self::MelodicMinor => MELODIC_MINOR_INTERVALS,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::NaturalMinor => "natural_minor",
            Self::HarmonicMinor => "harmonic_minor",
            Self::MelodicMinor => "melodic_minor",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
        }
    }

    pub const fn has_raised_leading_tone(self) -> bool {
        matches!(self, Self::Major | Self::HarmonicMinor | Self::MelodicMinor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicFunction {
    Tonic,
    Subdominant,
    Dominant,
    Other,
}

impl HarmonicFunction {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Tonic => "主功能",
            Self::Subdominant => "下属功能",
            Self::Dominant => "属功能",
            Self::Other => "离调或借用",
        }
    }

    pub const fn from_degree(degree: u8) -> Self {
        match degree {
            1 | 3 | 6 => Self::Tonic,
            2 | 4 => Self::Subdominant,
            5 | 7 => Self::Dominant,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Major7,
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    AugmentedMajor7,
}

impl ChordQuality {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &TRIAD_MAJOR,
            Self::Minor => &TRIAD_MINOR,
            Self::Diminished => &TRIAD_DIMINISHED,
            Self::Augmented => &TRIAD_AUGMENTED,
            Self::Major7 => &SEVENTH_MAJOR,
            Self::Dominant7 => &SEVENTH_DOMINANT,
            Self::Minor7 => &SEVENTH_MINOR,
            Self::HalfDiminished7 => &SEVENTH_HALF_DIMINISHED,
            Self::Diminished7 => &SEVENTH_DIMINISHED,
            Self::MinorMajor7 => &SEVENTH_MINOR_MAJOR,
            Self::AugmentedMajor7 => &SEVENTH_AUGMENTED_MAJOR,
        }
    }

    pub const fn symbol_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Major7 => "maj7",
            Self::Dominant7 => "7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::MinorMajor7 => "mMaj7",
            Self::AugmentedMajor7 => "augMaj7",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Diminished => "减三和弦",
            Self::Augmented => "增三和弦",
            Self::Major7 => "大七和弦",
            Self::Dominant7 => "属七和弦",
            Self::Minor7 => "小七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Diminished7 => "减七和弦",
            Self::MinorMajor7 => "小大七和弦",
            Self::AugmentedMajor7 => "增大七和弦",
        }
    }

    pub const fn is_seventh(self) -> bool {
        self.intervals().len() == 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordInversion {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
}

impl ChordInversion {
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::RootPosition,
            1 => Self::FirstInversion,
            2 => Self::SecondInversion,
            _ => Self::ThirdInversion,
        }
    }

    pub const fn as_u8(self) -> u8 {
        match self {
            Self::RootPosition => 0,
            Self::FirstInversion => 1,
            Self::SecondInversion => 2,
            Self::ThirdInversion => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RootPosition => "原位",
            Self::FirstInversion => "第一转位",
            Self::SecondInversion => "第二转位",
            Self::ThirdInversion => "第三转位",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordIdentity {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: PitchClass,
    pub inversion: ChordInversion,
    pub pitch_classes: Vec<PitchClass>,
}

impl ChordIdentity {
    pub fn symbol(&self) -> String {
        let base = format!("{}{}", self.root.name_sharp(), self.quality.symbol_suffix());
        if self.inversion == ChordInversion::RootPosition {
            base
        } else {
            format!("{base}/{}", self.bass.name_sharp())
        }
    }

    pub fn to_deterministic_json(&self) -> String {
        let pcs: Vec<String> = self
            .pitch_classes
            .iter()
            .map(|pc| json_string(pc.name_sharp()))
            .collect();
        format!(
            "{{\"symbol\":{},\"root\":{},\"quality\":{},\"quality_zh\":{},\"bass\":{},\"inversion\":{},\"inversion_zh\":{},\"pitch_classes\":[{}]}}",
            json_string(&self.symbol()),
            json_string(self.root.name_sharp()),
            json_string(self.quality.symbol_suffix()),
            json_string(self.quality.label_zh()),
            json_string(self.bass.name_sharp()),
            self.inversion.as_u8(),
            json_string(self.inversion.label_zh()),
            pcs.join(",")
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleDegreeEntry {
    pub degree: u8,
    pub pitch_class: PitchClass,
    pub note_name: String,
    pub roman_numeral: String,
    pub triad_symbol: String,
    pub seventh_symbol: String,
    pub function: HarmonicFunction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalKey {
    pub tonic: PitchClass,
    pub mode: ScaleMode,
}

impl MusicalKey {
    pub const fn new(tonic: PitchClass, mode: ScaleMode) -> Self {
        Self { tonic, mode }
    }

    pub fn scale_degrees(self) -> [PitchClass; 7] {
        let intervals = self.mode.intervals();
        [
            self.tonic.transpose(intervals[0] as i8),
            self.tonic.transpose(intervals[1] as i8),
            self.tonic.transpose(intervals[2] as i8),
            self.tonic.transpose(intervals[3] as i8),
            self.tonic.transpose(intervals[4] as i8),
            self.tonic.transpose(intervals[5] as i8),
            self.tonic.transpose(intervals[6] as i8),
        ]
    }

    pub fn contains_pitch_class(self, pc: PitchClass) -> bool {
        self.scale_degrees().iter().any(|degree| *degree == pc)
    }

    pub fn degree_of(self, pc: PitchClass) -> Option<u8> {
        self.scale_degrees()
            .iter()
            .position(|degree| *degree == pc)
            .map(|idx| (idx + 1) as u8)
    }

    pub fn diatonic_triad(self, degree: u8) -> Option<ChordIdentity> {
        if !(1..=7).contains(&degree) {
            return None;
        }
        let scale = self.scale_degrees();
        let idx = (degree - 1) as usize;
        let root = scale[idx];
        let third = scale[(idx + 2) % 7];
        let fifth = scale[(idx + 4) % 7];
        recognize_pitch_classes(&[root, third, fifth], root).ok()
    }

    pub fn diatonic_seventh(self, degree: u8) -> Option<ChordIdentity> {
        if !(1..=7).contains(&degree) {
            return None;
        }
        let scale = self.scale_degrees();
        let idx = (degree - 1) as usize;
        let root = scale[idx];
        let third = scale[(idx + 2) % 7];
        let fifth = scale[(idx + 4) % 7];
        let seventh = scale[(idx + 6) % 7];
        recognize_pitch_classes(&[root, third, fifth, seventh], root).ok()
    }

    pub fn roman_numeral(self, chord: &ChordIdentity) -> String {
        const UPPER: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        const LOWER: [&str; 7] = ["i", "ii", "iii", "iv", "v", "vi", "vii"];
        let base = if let Some(degree) = self.degree_of(chord.root) {
            let idx = (degree - 1) as usize;
            let is_minor_or_dim = matches!(
                chord.quality,
                ChordQuality::Minor
                    | ChordQuality::Diminished
                    | ChordQuality::Minor7
                    | ChordQuality::HalfDiminished7
                    | ChordQuality::Diminished7
                    | ChordQuality::MinorMajor7
            );
            let numeral = if is_minor_or_dim {
                LOWER[idx]
            } else {
                UPPER[idx]
            };
            let suffix = match chord.quality {
                ChordQuality::Major | ChordQuality::Minor => "",
                ChordQuality::Diminished => "°",
                ChordQuality::Augmented => "+",
                ChordQuality::Major7 => "maj7",
                ChordQuality::Dominant7 | ChordQuality::Minor7 => "7",
                ChordQuality::HalfDiminished7 => "ø7",
                ChordQuality::Diminished7 => "°7",
                ChordQuality::MinorMajor7 => "maj7",
                ChordQuality::AugmentedMajor7 => "+maj7",
            };
            format!("{numeral}{suffix}")
        } else {
            let semitones = self.tonic.interval_to(chord.root);
            let accidental = match semitones {
                1 => "bII",
                3 => "bIII",
                6 => "bV",
                8 => "bVI",
                10 => "bVII",
                _ => "?",
            };
            format!("{accidental}{}", chord.quality.symbol_suffix())
        };
        let inversion_tag = match chord.inversion {
            ChordInversion::RootPosition => "",
            ChordInversion::FirstInversion => {
                if chord.quality.is_seventh() {
                    "65"
                } else {
                    "6"
                }
            }
            ChordInversion::SecondInversion => {
                if chord.quality.is_seventh() {
                    "43"
                } else {
                    "64"
                }
            }
            ChordInversion::ThirdInversion => "42",
        };
        format!("{base}{inversion_tag}")
    }

    pub fn scale_table(self) -> Vec<ScaleDegreeEntry> {
        let degrees = self.scale_degrees();
        let mut table = Vec::with_capacity(7);
        for (idx, pc) in degrees.iter().enumerate() {
            let degree = (idx + 1) as u8;
            let triad_symbol = match self.diatonic_triad(degree) {
                Some(chord) => chord.symbol(),
                None => String::new(),
            };
            let roman_numeral = match self.diatonic_triad(degree) {
                Some(chord) => self.roman_numeral(&chord),
                None => String::new(),
            };
            let seventh_symbol = match self.diatonic_seventh(degree) {
                Some(chord) => chord.symbol(),
                None => String::new(),
            };
            table.push(ScaleDegreeEntry {
                degree,
                pitch_class: *pc,
                note_name: pc.name_sharp().to_string(),
                roman_numeral,
                triad_symbol,
                seventh_symbol,
                function: HarmonicFunction::from_degree(degree),
            });
        }
        table
    }

    pub fn scale_table_json(self) -> String {
        let entries: Vec<String> = self
            .scale_table()
            .into_iter()
            .map(scale_degree_to_json)
            .collect();
        format!(
            "{{\"tonic\":{},\"mode\":{},\"mode_zh\":{},\"degrees\":[{}]}}",
            json_string(self.tonic.name_sharp()),
            json_string(self.mode.as_str()),
            json_string(self.mode.label_zh()),
            entries.join(",")
        )
    }

    pub fn leading_tone(self) -> Option<PitchClass> {
        if self.mode.has_raised_leading_tone() {
            Some(self.tonic.transpose(11))
        } else {
            None
        }
    }
}

pub fn recognize_chord(midi_notes: &[u8]) -> Result<ChordIdentity, ChordPlannerError> {
    if midi_notes.is_empty() {
        return Err(ChordPlannerError::EmptyChordNotes);
    }
    let mut lowest_midi = u8::MAX;
    let mut pcs = Vec::with_capacity(midi_notes.len());
    for &midi in midi_notes {
        let pc = PitchClass::from_midi(midi)?;
        if midi < lowest_midi {
            lowest_midi = midi;
        }
        pcs.push(pc);
    }
    let bass = PitchClass::from_midi(lowest_midi)?;
    recognize_pitch_classes(&pcs, bass)
}

pub fn recognize_pitch_classes(
    pcs: &[PitchClass],
    bass: PitchClass,
) -> Result<ChordIdentity, ChordPlannerError> {
    if pcs.is_empty() {
        return Err(ChordPlannerError::EmptyChordNotes);
    }
    let mut unique = BTreeSet::new();
    for &pc in pcs {
        unique.insert(pc.semitone());
    }
    let count = unique.len();
    if count < 3 {
        return Err(ChordPlannerError::TooFewChordNotes { count });
    }
    if count > 4 {
        return Err(ChordPlannerError::TooManyChordNotes { count });
    }

    let mut candidates: Vec<(bool, u8, ChordQuality)> = Vec::new();
    for &root_semi in &unique {
        let root = PitchClass::new(root_semi);
        let mut intervals: Vec<u8> = unique
            .iter()
            .map(|&semi| root.interval_to(PitchClass::new(semi)))
            .collect();
        intervals.sort_unstable();
        for &quality in &ALL_QUALITIES {
            if quality.intervals() == intervals.as_slice() {
                let is_root_bass = root == bass;
                candidates.push((is_root_bass, root_semi, quality));
            }
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let Some((_, root_semi, quality)) = candidates.first().copied() else {
        let pitch_classes: Vec<u8> = unique.into_iter().collect();
        return Err(ChordPlannerError::UnrecognizedChord { pitch_classes });
    };

    let root = PitchClass::new(root_semi);
    let pitch_classes: Vec<PitchClass> = quality
        .intervals()
        .iter()
        .map(|&iv| root.transpose(iv as i8))
        .collect();
    let inversion_idx = match pitch_classes.iter().position(|&pc| pc == bass) {
        Some(idx) => idx,
        None => 0,
    };
    let inversion = ChordInversion::from_index(inversion_idx);

    Ok(ChordIdentity {
        root,
        quality,
        bass,
        inversion,
        pitch_classes,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionScore {
    pub from_index: usize,
    pub to_index: usize,
    pub from_symbol: String,
    pub to_symbol: String,
    pub total_semitone_motion: u32,
    pub max_single_voice_leap: u32,
    pub common_tone_count: usize,
    pub parallel_fifths_count: usize,
    pub parallel_octaves_count: usize,
    pub leading_tone_resolved: Option<bool>,
    pub root_motion_semitones: u8,
    pub smoothness_score: f64,
    pub issues: Vec<String>,
}

pub fn optimize_next_voicing(
    prev_voicing: &[u8],
    target: &ChordIdentity,
    min_midi: u8,
    max_midi: u8,
) -> Result<Vec<u8>, ChordPlannerError> {
    if min_midi >= max_midi || max_midi > 127 || max_midi.saturating_sub(min_midi) < 12 {
        return Err(ChordPlannerError::VoiceLeadingRangeInvalid { min_midi, max_midi });
    }
    if target.pitch_classes.is_empty() {
        return Err(ChordPlannerError::EmptyChordNotes);
    }

    let bass_candidates = midi_candidates_for_pc(target.bass, min_midi, max_midi);
    let prev_bass = match prev_voicing.first().copied() {
        Some(v) => v,
        None => min_midi,
    };
    let bass_midi = match nearest_midi(&bass_candidates, prev_bass) {
        Some(v) => v,
        None => min_midi,
    };

    let mut upper_pcs: Vec<PitchClass> = target
        .pitch_classes
        .iter()
        .copied()
        .filter(|&pc| pc != target.bass)
        .collect();
    if upper_pcs.is_empty() {
        upper_pcs.push(target.root);
    }

    let mut voicing = Vec::with_capacity(upper_pcs.len() + 1);
    voicing.push(bass_midi);

    let prev_upper: Vec<u8> = if prev_voicing.len() > 1 {
        prev_voicing[1..].to_vec()
    } else {
        vec![bass_midi.saturating_add(7)]
    };

    for (idx, &pc) in upper_pcs.iter().enumerate() {
        let lower_bound = match voicing.last().copied() {
            Some(v) => v,
            None => min_midi,
        }
        .saturating_add(1);
        let effective_min = lower_bound.min(max_midi);
        let candidates = midi_candidates_for_pc(pc, effective_min, max_midi);
        let fallback_candidates = midi_candidates_for_pc(pc, min_midi, max_midi);
        let target_anchor = match prev_upper
            .get(idx)
            .copied()
            .or_else(|| prev_upper.last().copied())
        {
            Some(v) => v,
            None => bass_midi.saturating_add(7),
        };
        let chosen = match nearest_midi(&candidates, target_anchor)
            .or_else(|| nearest_midi(&fallback_candidates, target_anchor))
        {
            Some(v) => v,
            None => bass_midi,
        };
        voicing.push(chosen);
    }

    voicing.sort_unstable();
    Ok(voicing)
}

pub fn evaluate_transition(
    from_index: usize,
    from_chord: &ChordIdentity,
    from_voicing: &[u8],
    to_index: usize,
    to_chord: &ChordIdentity,
    to_voicing: &[u8],
    key: MusicalKey,
) -> TransitionScore {
    let from_pcs: BTreeSet<u8> = from_chord
        .pitch_classes
        .iter()
        .map(|pc| pc.semitone())
        .collect();
    let to_pcs: BTreeSet<u8> = to_chord
        .pitch_classes
        .iter()
        .map(|pc| pc.semitone())
        .collect();
    let common_tone_count = from_pcs.intersection(&to_pcs).count();

    let pair_count = from_voicing.len().min(to_voicing.len());
    let mut total_semitone_motion: u32 = 0;
    let mut max_single_voice_leap: u32 = 0;
    for idx in 0..pair_count {
        let diff = (from_voicing[idx] as i16 - to_voicing[idx] as i16).unsigned_abs() as u32;
        total_semitone_motion += diff;
        if diff > max_single_voice_leap {
            max_single_voice_leap = diff;
        }
    }

    let (parallel_fifths_count, parallel_octaves_count) =
        count_parallel_intervals(from_voicing, to_voicing);

    let leading_tone_resolved = key.leading_tone().and_then(|lt| {
        if from_pcs.contains(&lt.semitone()) {
            let resolves = to_pcs.contains(&key.tonic.semitone());
            Some(resolves)
        } else {
            None
        }
    });

    let root_motion_semitones = from_chord.root.interval_to(to_chord.root);

    let mut score: f64 = 100.0;
    let mut issues = Vec::new();

    score -= total_semitone_motion as f64 * 2.5;
    if max_single_voice_leap > 7 {
        let leap_penalty = (max_single_voice_leap - 7) as f64 * 3.0;
        score -= leap_penalty;
        issues.push(format!(
            "存在较大声部跳进（最大 {max_single_voice_leap} 半音）"
        ));
    }
    if common_tone_count > 0 {
        score += common_tone_count as f64 * 3.5;
    }
    if matches!(root_motion_semitones, 5 | 7) {
        score += 4.0;
    }
    if parallel_fifths_count > 0 {
        score -= parallel_fifths_count as f64 * 12.0;
        issues.push(format!("检测到 {parallel_fifths_count} 处平行五度"));
    }
    if parallel_octaves_count > 0 {
        score -= parallel_octaves_count as f64 * 14.0;
        issues.push(format!("检测到 {parallel_octaves_count} 处平行八度"));
    }
    if let Some(resolved) = leading_tone_resolved {
        if resolved {
            score += 4.0;
        } else {
            score -= 8.0;
            issues.push("导音未向主音解决".to_string());
        }
    }

    let smoothness_score = round_two_decimals(score.clamp(0.0, 100.0));

    TransitionScore {
        from_index,
        to_index,
        from_symbol: from_chord.symbol(),
        to_symbol: to_chord.symbol(),
        total_semitone_motion,
        max_single_voice_leap,
        common_tone_count,
        parallel_fifths_count,
        parallel_octaves_count,
        leading_tone_resolved,
        root_motion_semitones,
        smoothness_score,
        issues,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordStepInput {
    pub midi_notes: Vec<u8>,
    pub duration_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordStepReport {
    pub index: usize,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub symbol: String,
    pub root: String,
    pub quality: String,
    pub quality_zh: String,
    pub bass: String,
    pub inversion: String,
    pub roman_numeral: String,
    pub function_zh: String,
    pub in_key: bool,
    pub out_of_key_notes: Vec<String>,
    pub voicing: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressionPlan {
    pub key_tonic: String,
    pub key_mode: String,
    pub key_mode_zh: String,
    pub tempo_bpm: f64,
    pub total_beats: f64,
    pub diatonic_ratio: f64,
    pub average_smoothness_score: f64,
    pub is_fully_diatonic: bool,
    pub scale_table: Vec<ScaleDegreeEntry>,
    pub steps: Vec<ChordStepReport>,
    pub transitions: Vec<TransitionScore>,
    pub diagnostics: Vec<String>,
}

pub fn plan_progression(
    key: MusicalKey,
    tempo_bpm: f64,
    steps: &[ChordStepInput],
    strict_key: bool,
) -> Result<ProgressionPlan, ChordPlannerError> {
    if !tempo_bpm.is_finite() || tempo_bpm <= 0.0 || tempo_bpm > MAX_TEMPO_BPM {
        return Err(ChordPlannerError::InvalidTempoBpm { bpm: tempo_bpm });
    }
    if steps.is_empty() {
        return Err(ChordPlannerError::EmptyProgression);
    }

    let mut current_beat: f64 = 0.0;
    let mut identities = Vec::with_capacity(steps.len());
    let mut step_reports = Vec::with_capacity(steps.len());
    let mut voicings: Vec<Vec<u8>> = Vec::with_capacity(steps.len());
    let mut diatonic_count: usize = 0;
    let mut diagnostics = Vec::new();

    for (idx, step) in steps.iter().enumerate() {
        if !step.duration_beats.is_finite() || step.duration_beats <= 0.0 {
            return Err(ChordPlannerError::InvalidDurationBeats {
                index: idx,
                beats: step.duration_beats,
            });
        }

        let chord = recognize_chord(&step.midi_notes)?;
        let out_of_key_notes: Vec<String> = chord
            .pitch_classes
            .iter()
            .filter(|&&pc| !key.contains_pitch_class(pc))
            .map(|pc| pc.name_sharp().to_string())
            .collect();
        let in_key = out_of_key_notes.is_empty();

        if !in_key && strict_key {
            return Err(ChordPlannerError::KeyMismatch {
                index: idx,
                chord_symbol: chord.symbol(),
                out_of_key: out_of_key_notes,
            });
        }

        if in_key {
            diatonic_count += 1;
        } else {
            diagnostics.push(format!(
                "第 {idx} 个和弦 {} 含调外音：{}",
                chord.symbol(),
                out_of_key_notes.join("、")
            ));
        }

        let voicing = if let Some(prev) = voicings.last() {
            optimize_next_voicing(prev, &chord, DEFAULT_MIN_MIDI, DEFAULT_MAX_MIDI)?
        } else {
            initial_voicing(&chord, DEFAULT_MIN_MIDI, DEFAULT_MAX_MIDI)?
        };

        let degree = match key.degree_of(chord.root) {
            Some(d) => d,
            None => 0,
        };
        let function = HarmonicFunction::from_degree(degree);
        let report = ChordStepReport {
            index: idx,
            start_beat: round_two_decimals(current_beat),
            duration_beats: round_two_decimals(step.duration_beats),
            symbol: chord.symbol(),
            root: chord.root.name_sharp().to_string(),
            quality: chord.quality.symbol_suffix().to_string(),
            quality_zh: chord.quality.label_zh().to_string(),
            bass: chord.bass.name_sharp().to_string(),
            inversion: chord.inversion.label_zh().to_string(),
            roman_numeral: key.roman_numeral(&chord),
            function_zh: function.label_zh().to_string(),
            in_key,
            out_of_key_notes,
            voicing: voicing.clone(),
        };

        current_beat += step.duration_beats;
        identities.push(chord);
        voicings.push(voicing);
        step_reports.push(report);
    }

    let mut transitions = Vec::with_capacity(steps.len().saturating_sub(1));
    let mut score_sum: f64 = 0.0;
    for idx in 0..steps.len().saturating_sub(1) {
        let transition = evaluate_transition(
            idx,
            &identities[idx],
            &voicings[idx],
            idx + 1,
            &identities[idx + 1],
            &voicings[idx + 1],
            key,
        );
        score_sum += transition.smoothness_score;
        for issue in &transition.issues {
            diagnostics.push(format!(
                "进行 {} -> {}：{issue}",
                transition.from_symbol, transition.to_symbol
            ));
        }
        transitions.push(transition);
    }

    let diatonic_ratio = round_two_decimals(diatonic_count as f64 / steps.len() as f64);
    let average_smoothness_score = if transitions.is_empty() {
        100.0
    } else {
        round_two_decimals(score_sum / transitions.len() as f64)
    };

    Ok(ProgressionPlan {
        key_tonic: key.tonic.name_sharp().to_string(),
        key_mode: key.mode.as_str().to_string(),
        key_mode_zh: key.mode.label_zh().to_string(),
        tempo_bpm: round_two_decimals(tempo_bpm),
        total_beats: round_two_decimals(current_beat),
        diatonic_ratio,
        average_smoothness_score,
        is_fully_diatonic: diatonic_count == steps.len(),
        scale_table: key.scale_table(),
        steps: step_reports,
        transitions,
        diagnostics,
    })
}

impl ProgressionPlan {
    pub fn to_deterministic_json(&self) -> String {
        let scale_json: Vec<String> = self
            .scale_table
            .iter()
            .cloned()
            .map(scale_degree_to_json)
            .collect();
        let steps_json: Vec<String> = self.steps.iter().map(step_report_to_json).collect();
        let transitions_json: Vec<String> =
            self.transitions.iter().map(transition_to_json).collect();
        let diagnostics_json: Vec<String> =
            self.diagnostics.iter().map(|d| json_string(d)).collect();

        format!(
            "{{\"key_tonic\":{},\"key_mode\":{},\"key_mode_zh\":{},\"tempo_bpm\":{},\"total_beats\":{},\"diatonic_ratio\":{},\"average_smoothness_score\":{},\"is_fully_diatonic\":{},\"scale_table\":[{}],\"steps\":[{}],\"transitions\":[{}],\"diagnostics\":[{}]}}",
            json_string(&self.key_tonic),
            json_string(&self.key_mode),
            json_string(&self.key_mode_zh),
            format_f64(self.tempo_bpm),
            format_f64(self.total_beats),
            format_f64(self.diatonic_ratio),
            format_f64(self.average_smoothness_score),
            if self.is_fully_diatonic {
                "true"
            } else {
                "false"
            },
            scale_json.join(","),
            steps_json.join(","),
            transitions_json.join(","),
            diagnostics_json.join(","),
        )
    }
}

fn initial_voicing(
    chord: &ChordIdentity,
    min_midi: u8,
    max_midi: u8,
) -> Result<Vec<u8>, ChordPlannerError> {
    if min_midi >= max_midi || max_midi > 127 || max_midi.saturating_sub(min_midi) < 12 {
        return Err(ChordPlannerError::VoiceLeadingRangeInvalid { min_midi, max_midi });
    }
    let bass_candidates = midi_candidates_for_pc(chord.bass, min_midi, max_midi);
    let bass_midi = match bass_candidates.first().copied() {
        Some(v) => v,
        None => min_midi,
    };
    let mut voicing = vec![bass_midi];
    for &pc in &chord.pitch_classes {
        if pc == chord.bass {
            continue;
        }
        let lower_bound = match voicing.last().copied() {
            Some(v) => v,
            None => bass_midi,
        }
        .saturating_add(1);
        let candidates = midi_candidates_for_pc(pc, lower_bound.min(max_midi), max_midi);
        let fallback = midi_candidates_for_pc(pc, min_midi, max_midi);
        let chosen = match candidates
            .first()
            .copied()
            .or_else(|| fallback.first().copied())
        {
            Some(v) => v,
            None => bass_midi,
        };
        voicing.push(chosen);
    }
    voicing.sort_unstable();
    Ok(voicing)
}

fn midi_candidates_for_pc(pc: PitchClass, min_midi: u8, max_midi: u8) -> Vec<u8> {
    let mut out = Vec::new();
    for pitch in min_midi..=max_midi {
        if pitch % 12 == pc.semitone() {
            out.push(pitch);
        }
    }
    out
}

fn nearest_midi(candidates: &[u8], anchor: u8) -> Option<u8> {
    candidates
        .iter()
        .copied()
        .min_by_key(|&pitch| (pitch as i16 - anchor as i16).unsigned_abs())
}

fn count_parallel_intervals(from_voicing: &[u8], to_voicing: &[u8]) -> (usize, usize) {
    let count = from_voicing.len().min(to_voicing.len());
    let mut parallel_fifths = 0;
    let mut parallel_octaves = 0;
    for i in 0..count {
        for j in (i + 1)..count {
            let move_i = to_voicing[i] as i16 - from_voicing[i] as i16;
            let move_j = to_voicing[j] as i16 - from_voicing[j] as i16;
            if move_i == 0 || move_j == 0 || move_i.signum() != move_j.signum() {
                continue;
            }
            let from_iv = (from_voicing[j] as i16 - from_voicing[i] as i16).rem_euclid(12);
            let to_iv = (to_voicing[j] as i16 - to_voicing[i] as i16).rem_euclid(12);
            if from_iv == 7 && to_iv == 7 {
                parallel_fifths += 1;
            } else if from_iv == 0 && to_iv == 0 {
                parallel_octaves += 1;
            }
        }
    }
    (parallel_fifths, parallel_octaves)
}

fn round_two_decimals(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn format_f64(value: f64) -> String {
    format!("{:.2}", round_two_decimals(value))
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn scale_degree_to_json(entry: ScaleDegreeEntry) -> String {
    format!(
        "{{\"degree\":{},\"note_name\":{},\"semitone\":{},\"roman_numeral\":{},\"triad_symbol\":{},\"seventh_symbol\":{},\"function_zh\":{}}}",
        entry.degree,
        json_string(&entry.note_name),
        entry.pitch_class.semitone(),
        json_string(&entry.roman_numeral),
        json_string(&entry.triad_symbol),
        json_string(&entry.seventh_symbol),
        json_string(entry.function.label_zh()),
    )
}

fn step_report_to_json(step: &ChordStepReport) -> String {
    let out_of_key: Vec<String> = step
        .out_of_key_notes
        .iter()
        .map(|n| json_string(n))
        .collect();
    let voicing: Vec<String> = step.voicing.iter().map(|v| v.to_string()).collect();
    format!(
        "{{\"index\":{},\"start_beat\":{},\"duration_beats\":{},\"symbol\":{},\"root\":{},\"quality\":{},\"quality_zh\":{},\"bass\":{},\"inversion\":{},\"roman_numeral\":{},\"function_zh\":{},\"in_key\":{},\"out_of_key_notes\":[{}],\"voicing\":[{}]}}",
        step.index,
        format_f64(step.start_beat),
        format_f64(step.duration_beats),
        json_string(&step.symbol),
        json_string(&step.root),
        json_string(&step.quality),
        json_string(&step.quality_zh),
        json_string(&step.bass),
        json_string(&step.inversion),
        json_string(&step.roman_numeral),
        json_string(&step.function_zh),
        if step.in_key { "true" } else { "false" },
        out_of_key.join(","),
        voicing.join(","),
    )
}

fn transition_to_json(tr: &TransitionScore) -> String {
    let lt_json = match tr.leading_tone_resolved {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    };
    let issues: Vec<String> = tr.issues.iter().map(|i| json_string(i)).collect();
    format!(
        "{{\"from_index\":{},\"to_index\":{},\"from_symbol\":{},\"to_symbol\":{},\"total_semitone_motion\":{},\"max_single_voice_leap\":{},\"common_tone_count\":{},\"parallel_fifths_count\":{},\"parallel_octaves_count\":{},\"leading_tone_resolved\":{},\"root_motion_semitones\":{},\"smoothness_score\":{},\"issues\":[{}]}}",
        tr.from_index,
        tr.to_index,
        json_string(&tr.from_symbol),
        json_string(&tr.to_symbol),
        tr.total_semitone_motion,
        tr.max_single_voice_leap,
        tr.common_tone_count,
        tr.parallel_fifths_count,
        tr.parallel_octaves_count,
        lt_json,
        tr.root_motion_semitones,
        format_f64(tr.smoothness_score),
        issues.join(","),
    )
}
