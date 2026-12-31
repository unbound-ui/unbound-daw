use std::fmt;

pub const PPQ: u64 = 960;
pub const PITCH_CLASS_COUNT: usize = 12;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MAX_CONFIDENCE_PERMILLE: u16 = 1000;
pub const FULL_MASK_12: u16 = 0x0FFF;

const SHARP_NAMES: [&str; PITCH_CLASS_COUNT] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const FLAT_NAMES: [&str; PITCH_CLASS_COUNT] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

const SHARP_NAMES_ZH: [&str; PITCH_CLASS_COUNT] = [
    "C", "升C", "D", "升D", "E", "F", "升F", "G", "升G", "A", "升A", "B",
];

const FLAT_NAMES_ZH: [&str; PITCH_CLASS_COUNT] = [
    "C", "降D", "D", "降E", "E", "F", "降G", "G", "降A", "A", "降B", "B",
];

const MAJOR_SCALE_INTERVALS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NATURAL_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const HARMONIC_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 11];

const ROMAN_UPPER: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
const ROMAN_LOWER: [&str; 7] = ["i", "ii", "iii", "iv", "v", "vi", "vii"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordDetectorError {
    EmptyNoteSet,
    InvalidMidiNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidDuration { duration_ticks: u64 },
    InvalidPitchClass { pitch_class: u8 },
    InvalidWindowSize { window_ticks: u64 },
    InvalidFrameRange { start_tick: u64, end_tick: u64 },
    NonMonotonicFrame { prev_start: u64, current_start: u64 },
    InvalidConfidenceThreshold { threshold: u16 },
    InvalidMaxCandidates { limit: usize },
}

impl fmt::Display for ChordDetectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteSet => write!(f, "音符集合为空，无法识别和弦"),
            Self::InvalidMidiNote { note } => {
                write!(f, "音符编号 {note} 超出有效范围（0 至 127）")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "音符力度 {velocity} 超出有效范围（1 至 127）")
            }
            Self::InvalidDuration { duration_ticks } => {
                write!(f, "音符时值 {duration_ticks} 无效，必须大于 0")
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "音高类 {pitch_class} 超出有效范围（0 至 11）")
            }
            Self::InvalidWindowSize { window_ticks } => {
                write!(f, "分析窗口长度 {window_ticks} 无效，必须大于 0")
            }
            Self::InvalidFrameRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "和弦帧时间范围无效：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::NonMonotonicFrame {
                prev_start,
                current_start,
            } => write!(
                f,
                "和弦帧顺序无效：当前起始 {current_start} 早于前一帧起始 {prev_start}"
            ),
            Self::InvalidConfidenceThreshold { threshold } => write!(
                f,
                "置信度阈值 {threshold} 超出有效范围（0 至 {MAX_CONFIDENCE_PERMILLE}）"
            ),
            Self::InvalidMaxCandidates { limit } => {
                write!(f, "候选数量上限 {limit} 无效，必须大于 0")
            }
        }
    }
}

impl std::error::Error for ChordDetectorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteEvent {
    pub midi_note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl NoteEvent {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn pitch_class(&self) -> u8 {
        self.midi_note % 12
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    AugmentedMajor7,
    Augmented7,
    SevenSus4,
    Add9,
    MinorAdd9,
    SixNine,
    Major9,
    Dominant9,
    Minor9,
    NineSus4,
    Major11,
    Dominant11,
    Minor11,
    Major13,
    Dominant13,
    Minor13,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChordTemplate {
    quality: ChordQuality,
    intervals: &'static [u8],
    required_mask: u16,
    symbol: &'static str,
    name_zh: &'static str,
    complexity_rank: i64,
}

const CHORD_TEMPLATES: [ChordTemplate; 31] = [
    ChordTemplate {
        quality: ChordQuality::Major,
        intervals: &[0, 4, 7],
        required_mask: (1 << 0) | (1 << 4),
        symbol: "",
        name_zh: "大三和弦",
        complexity_rank: 0,
    },
    ChordTemplate {
        quality: ChordQuality::Minor,
        intervals: &[0, 3, 7],
        required_mask: (1 << 0) | (1 << 3),
        symbol: "m",
        name_zh: "小三和弦",
        complexity_rank: 1,
    },
    ChordTemplate {
        quality: ChordQuality::Diminished,
        intervals: &[0, 3, 6],
        required_mask: (1 << 0) | (1 << 3) | (1 << 6),
        symbol: "dim",
        name_zh: "减三和弦",
        complexity_rank: 2,
    },
    ChordTemplate {
        quality: ChordQuality::Augmented,
        intervals: &[0, 4, 8],
        required_mask: (1 << 0) | (1 << 4) | (1 << 8),
        symbol: "aug",
        name_zh: "增三和弦",
        complexity_rank: 3,
    },
    ChordTemplate {
        quality: ChordQuality::Sus4,
        intervals: &[0, 5, 7],
        required_mask: (1 << 0) | (1 << 5) | (1 << 7),
        symbol: "sus4",
        name_zh: "挂四和弦",
        complexity_rank: 4,
    },
    ChordTemplate {
        quality: ChordQuality::Sus2,
        intervals: &[0, 2, 7],
        required_mask: (1 << 0) | (1 << 2) | (1 << 7),
        symbol: "sus2",
        name_zh: "挂二和弦",
        complexity_rank: 5,
    },
    ChordTemplate {
        quality: ChordQuality::Power5,
        intervals: &[0, 7],
        required_mask: (1 << 0) | (1 << 7),
        symbol: "5",
        name_zh: "五度强力和弦",
        complexity_rank: 6,
    },
    ChordTemplate {
        quality: ChordQuality::Dominant7,
        intervals: &[0, 4, 7, 10],
        required_mask: (1 << 0) | (1 << 4) | (1 << 10),
        symbol: "7",
        name_zh: "属七和弦",
        complexity_rank: 10,
    },
    ChordTemplate {
        quality: ChordQuality::Major7,
        intervals: &[0, 4, 7, 11],
        required_mask: (1 << 0) | (1 << 4) | (1 << 11),
        symbol: "maj7",
        name_zh: "大七和弦",
        complexity_rank: 11,
    },
    ChordTemplate {
        quality: ChordQuality::Minor7,
        intervals: &[0, 3, 7, 10],
        required_mask: (1 << 0) | (1 << 3) | (1 << 10),
        symbol: "m7",
        name_zh: "小七和弦",
        complexity_rank: 12,
    },
    ChordTemplate {
        quality: ChordQuality::HalfDiminished7,
        intervals: &[0, 3, 6, 10],
        required_mask: (1 << 0) | (1 << 3) | (1 << 6) | (1 << 10),
        symbol: "m7b5",
        name_zh: "半减七和弦",
        complexity_rank: 13,
    },
    ChordTemplate {
        quality: ChordQuality::Diminished7,
        intervals: &[0, 3, 6, 9],
        required_mask: (1 << 0) | (1 << 3) | (1 << 6) | (1 << 9),
        symbol: "dim7",
        name_zh: "减七和弦",
        complexity_rank: 14,
    },
    ChordTemplate {
        quality: ChordQuality::MinorMajor7,
        intervals: &[0, 3, 7, 11],
        required_mask: (1 << 0) | (1 << 3) | (1 << 11),
        symbol: "mMaj7",
        name_zh: "小大七和弦",
        complexity_rank: 15,
    },
    ChordTemplate {
        quality: ChordQuality::AugmentedMajor7,
        intervals: &[0, 4, 8, 11],
        required_mask: (1 << 0) | (1 << 4) | (1 << 8) | (1 << 11),
        symbol: "augMaj7",
        name_zh: "增大七和弦",
        complexity_rank: 16,
    },
    ChordTemplate {
        quality: ChordQuality::Augmented7,
        intervals: &[0, 4, 8, 10],
        required_mask: (1 << 0) | (1 << 4) | (1 << 8) | (1 << 10),
        symbol: "aug7",
        name_zh: "增七和弦",
        complexity_rank: 17,
    },
    ChordTemplate {
        quality: ChordQuality::SevenSus4,
        intervals: &[0, 5, 7, 10],
        required_mask: (1 << 0) | (1 << 5) | (1 << 10),
        symbol: "7sus4",
        name_zh: "属七挂四和弦",
        complexity_rank: 18,
    },
    ChordTemplate {
        quality: ChordQuality::Major6,
        intervals: &[0, 4, 7, 9],
        required_mask: (1 << 0) | (1 << 4) | (1 << 9),
        symbol: "6",
        name_zh: "大六和弦",
        complexity_rank: 19,
    },
    ChordTemplate {
        quality: ChordQuality::Minor6,
        intervals: &[0, 3, 7, 9],
        required_mask: (1 << 0) | (1 << 3) | (1 << 9),
        symbol: "m6",
        name_zh: "小六和弦",
        complexity_rank: 20,
    },
    ChordTemplate {
        quality: ChordQuality::Add9,
        intervals: &[0, 2, 4, 7],
        required_mask: (1 << 0) | (1 << 2) | (1 << 4),
        symbol: "add9",
        name_zh: "加九和弦",
        complexity_rank: 22,
    },
    ChordTemplate {
        quality: ChordQuality::MinorAdd9,
        intervals: &[0, 2, 3, 7],
        required_mask: (1 << 0) | (1 << 2) | (1 << 3),
        symbol: "madd9",
        name_zh: "小加九和弦",
        complexity_rank: 23,
    },
    ChordTemplate {
        quality: ChordQuality::SixNine,
        intervals: &[0, 2, 4, 7, 9],
        required_mask: (1 << 0) | (1 << 2) | (1 << 4) | (1 << 9),
        symbol: "6/9",
        name_zh: "六九和弦",
        complexity_rank: 24,
    },
    ChordTemplate {
        quality: ChordQuality::Dominant9,
        intervals: &[0, 2, 4, 7, 10],
        required_mask: (1 << 0) | (1 << 2) | (1 << 4) | (1 << 10),
        symbol: "9",
        name_zh: "属九和弦",
        complexity_rank: 30,
    },
    ChordTemplate {
        quality: ChordQuality::Major9,
        intervals: &[0, 2, 4, 7, 11],
        required_mask: (1 << 0) | (1 << 2) | (1 << 4) | (1 << 11),
        symbol: "maj9",
        name_zh: "大九和弦",
        complexity_rank: 31,
    },
    ChordTemplate {
        quality: ChordQuality::Minor9,
        intervals: &[0, 2, 3, 7, 10],
        required_mask: (1 << 0) | (1 << 2) | (1 << 3) | (1 << 10),
        symbol: "m9",
        name_zh: "小九和弦",
        complexity_rank: 32,
    },
    ChordTemplate {
        quality: ChordQuality::NineSus4,
        intervals: &[0, 2, 5, 7, 10],
        required_mask: (1 << 0) | (1 << 2) | (1 << 5) | (1 << 10),
        symbol: "9sus4",
        name_zh: "九挂四和弦",
        complexity_rank: 33,
    },
    ChordTemplate {
        quality: ChordQuality::Dominant11,
        intervals: &[0, 2, 4, 5, 7, 10],
        required_mask: (1 << 0) | (1 << 5) | (1 << 10),
        symbol: "11",
        name_zh: "属十一和弦",
        complexity_rank: 40,
    },
    ChordTemplate {
        quality: ChordQuality::Major11,
        intervals: &[0, 2, 4, 5, 7, 11],
        required_mask: (1 << 0) | (1 << 5) | (1 << 11),
        symbol: "maj11",
        name_zh: "大十一和弦",
        complexity_rank: 41,
    },
    ChordTemplate {
        quality: ChordQuality::Minor11,
        intervals: &[0, 2, 3, 5, 7, 10],
        required_mask: (1 << 0) | (1 << 3) | (1 << 5) | (1 << 10),
        symbol: "m11",
        name_zh: "小十一和弦",
        complexity_rank: 42,
    },
    ChordTemplate {
        quality: ChordQuality::Dominant13,
        intervals: &[0, 2, 4, 7, 9, 10],
        required_mask: (1 << 0) | (1 << 4) | (1 << 9) | (1 << 10),
        symbol: "13",
        name_zh: "属十三和弦",
        complexity_rank: 50,
    },
    ChordTemplate {
        quality: ChordQuality::Major13,
        intervals: &[0, 2, 4, 7, 9, 11],
        required_mask: (1 << 0) | (1 << 4) | (1 << 9) | (1 << 11),
        symbol: "maj13",
        name_zh: "大十三和弦",
        complexity_rank: 51,
    },
    ChordTemplate {
        quality: ChordQuality::Minor13,
        intervals: &[0, 2, 3, 7, 9, 10],
        required_mask: (1 << 0) | (1 << 3) | (1 << 9) | (1 << 10),
        symbol: "m13",
        name_zh: "小十三和弦",
        complexity_rank: 52,
    },
];

impl ChordQuality {
    pub fn symbol(self) -> &'static str {
        find_template(self).symbol
    }

    pub fn name_zh(self) -> &'static str {
        find_template(self).name_zh
    }

    pub fn intervals(self) -> &'static [u8] {
        find_template(self).intervals
    }

    pub fn is_triad(self) -> bool {
        matches!(
            self,
            Self::Major | Self::Minor | Self::Diminished | Self::Augmented
        )
    }

    pub fn is_seventh(self) -> bool {
        matches!(
            self,
            Self::Major7
                | Self::Dominant7
                | Self::Minor7
                | Self::HalfDiminished7
                | Self::Diminished7
                | Self::MinorMajor7
                | Self::AugmentedMajor7
                | Self::Augmented7
                | Self::SevenSus4
        )
    }

    pub fn is_suspended(self) -> bool {
        matches!(
            self,
            Self::Sus2 | Self::Sus4 | Self::SevenSus4 | Self::NineSus4
        )
    }

    pub fn is_extended(self) -> bool {
        matches!(
            self,
            Self::Add9
                | Self::MinorAdd9
                | Self::SixNine
                | Self::Major9
                | Self::Dominant9
                | Self::Minor9
                | Self::NineSus4
                | Self::Major11
                | Self::Dominant11
                | Self::Minor11
                | Self::Major13
                | Self::Dominant13
                | Self::Minor13
        )
    }

    pub fn chord_mask(self, root_pc: u8) -> u16 {
        let root = root_pc % 12;
        let mut mask = 0_u16;
        for &interval in self.intervals() {
            let pc = (root + interval) % 12;
            mask |= 1_u16 << pc;
        }
        mask
    }
}

fn find_template(quality: ChordQuality) -> &'static ChordTemplate {
    for template in &CHORD_TEMPLATES {
        if template.quality == quality {
            return template;
        }
    }
    &CHORD_TEMPLATES[0]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordInversion {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
    SlashBass(u8),
}

impl ChordInversion {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::RootPosition => "原位",
            Self::FirstInversion => "第一转位",
            Self::SecondInversion => "第二转位",
            Self::ThirdInversion => "第三转位",
            Self::SlashBass(_) => "斜杠低音",
        }
    }

    pub fn figure(self, quality: ChordQuality) -> &'static str {
        match self {
            Self::RootPosition | Self::SlashBass(_) => "",
            Self::FirstInversion => {
                if quality.is_seventh() {
                    "6/5"
                } else {
                    "6"
                }
            }
            Self::SecondInversion => {
                if quality.is_seventh() {
                    "4/3"
                } else {
                    "6/4"
                }
            }
            Self::ThirdInversion => "4/2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
}

impl KeyMode {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
        }
    }

    pub fn scale_intervals(self) -> &'static [u8; 7] {
        match self {
            Self::Major => &MAJOR_SCALE_INTERVALS,
            Self::NaturalMinor => &NATURAL_MINOR_INTERVALS,
            Self::HarmonicMinor => &HARMONIC_MINOR_INTERVALS,
        }
    }

    pub fn prefers_flats(self, tonic_pc: u8) -> bool {
        let tonic = tonic_pc % 12;
        match self {
            Self::Major => matches!(tonic, 1 | 3 | 5 | 8 | 10),
            Self::NaturalMinor | Self::HarmonicMinor => matches!(tonic, 0 | 2 | 3 | 5 | 7 | 8 | 10),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    pub tonic_pc: u8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(tonic_pc: u8, mode: KeyMode) -> Result<Self, ChordDetectorError> {
        if tonic_pc >= 12 {
            return Err(ChordDetectorError::InvalidPitchClass {
                pitch_class: tonic_pc,
            });
        }
        Ok(Self { tonic_pc, mode })
    }

    pub fn scale_mask(&self) -> u16 {
        let mut mask = 0_u16;
        for &interval in self.mode.scale_intervals() {
            mask |= 1_u16 << ((self.tonic_pc + interval) % 12);
        }
        mask
    }

    pub fn name_zh(&self) -> String {
        let use_flats = self.mode.prefers_flats(self.tonic_pc);
        let tonic_name = pitch_class_name_zh(self.tonic_pc, use_flats);
        format!("{tonic_name}{}", self.mode.name_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicFunction {
    Tonic,
    Subdominant,
    Dominant,
    Secondary,
    Chromatic,
}

impl HarmonicFunction {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Tonic => "主功能",
            Self::Subdominant => "下属功能",
            Self::Dominant => "属功能",
            Self::Secondary => "副属/借用",
            Self::Chromatic => "离调/变化",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomanNumeralAnalysis {
    pub roman: String,
    pub degree: u8,
    pub is_diatonic: bool,
    pub function: HarmonicFunction,
    pub inversion_figure: &'static str,
    pub description_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordDetection {
    pub root_pc: u8,
    pub bass_pc: u8,
    pub quality: ChordQuality,
    pub inversion: ChordInversion,
    pub chord_mask: u16,
    pub observed_mask: u16,
    pub matched_count: u8,
    pub missing_count: u8,
    pub extra_count: u8,
    pub score: i64,
    pub confidence_permille: u16,
    pub symbol: String,
    pub description_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordFrame {
    pub start_tick: u64,
    pub end_tick: u64,
    pub detection: Option<ChordDetection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebounceConfig {
    pub min_duration_ticks: u64,
    pub min_confidence_permille: u16,
    pub fill_short_gaps_ticks: u64,
}

impl Default for DebounceConfig {
    fn default() -> Self {
        Self {
            min_duration_ticks: PPQ / 2,
            min_confidence_permille: 450,
            fill_short_gaps_ticks: PPQ / 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub detection: ChordDetection,
    pub frame_count: usize,
    pub avg_confidence_permille: u16,
    pub roman_analysis: Option<RomanNumeralAnalysis>,
}

impl ChordSegment {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

pub fn pitch_class_name(pitch_class: u8, use_flats: bool) -> &'static str {
    let idx = (pitch_class % 12) as usize;
    if use_flats {
        FLAT_NAMES[idx]
    } else {
        SHARP_NAMES[idx]
    }
}

pub fn pitch_class_name_zh(pitch_class: u8, use_flats: bool) -> &'static str {
    let idx = (pitch_class % 12) as usize;
    if use_flats {
        FLAT_NAMES_ZH[idx]
    } else {
        SHARP_NAMES_ZH[idx]
    }
}

pub fn rotate_mask_to_root(mask: u16, root_pc: u8) -> u16 {
    let masked = mask & FULL_MASK_12;
    let shift = u32::from(root_pc % 12);
    if shift == 0 {
        return masked;
    }
    ((masked >> shift) | (masked << (12 - shift))) & FULL_MASK_12
}

pub fn format_chord_symbol(
    root_pc: u8,
    quality: ChordQuality,
    bass_pc: u8,
    use_flats: bool,
) -> String {
    let root_name = pitch_class_name(root_pc, use_flats);
    let qual_symbol = quality.symbol();
    if bass_pc % 12 == root_pc % 12 {
        format!("{root_name}{qual_symbol}")
    } else {
        let bass_name = pitch_class_name(bass_pc, use_flats);
        format!("{root_name}{qual_symbol}/{bass_name}")
    }
}

pub fn format_chord_description_zh(
    root_pc: u8,
    quality: ChordQuality,
    bass_pc: u8,
    inversion: ChordInversion,
    use_flats: bool,
) -> String {
    let root_name = pitch_class_name_zh(root_pc, use_flats);
    if bass_pc % 12 == root_pc % 12 {
        format!(
            "{root_name}{}（{}）",
            quality.name_zh(),
            inversion.name_zh()
        )
    } else {
        let bass_name = pitch_class_name_zh(bass_pc, use_flats);
        format!(
            "{root_name}{}（{}，低音 {bass_name}）",
            quality.name_zh(),
            inversion.name_zh()
        )
    }
}

pub fn resolve_inversion(root_pc: u8, quality: ChordQuality, bass_pc: u8) -> ChordInversion {
    let root = root_pc % 12;
    let bass = bass_pc % 12;
    if bass == root {
        return ChordInversion::RootPosition;
    }
    let rel_bass = (bass + 12 - root) % 12;
    match quality {
        ChordQuality::Major
        | ChordQuality::Minor
        | ChordQuality::Diminished
        | ChordQuality::Augmented
        | ChordQuality::Sus2
        | ChordQuality::Sus4 => match rel_bass {
            2 | 3 | 4 | 5 => ChordInversion::FirstInversion,
            6 | 7 | 8 => ChordInversion::SecondInversion,
            _ => ChordInversion::SlashBass(bass),
        },
        ChordQuality::Power5 => {
            if rel_bass == 7 {
                ChordInversion::SecondInversion
            } else {
                ChordInversion::SlashBass(bass)
            }
        }
        ChordQuality::Major6 | ChordQuality::Minor6 => match rel_bass {
            3 | 4 => ChordInversion::FirstInversion,
            7 => ChordInversion::SecondInversion,
            9 => ChordInversion::ThirdInversion,
            _ => ChordInversion::SlashBass(bass),
        },
        _ => match rel_bass {
            3 | 4 | 5 => ChordInversion::FirstInversion,
            6 | 7 | 8 => ChordInversion::SecondInversion,
            9 | 10 | 11 => ChordInversion::ThirdInversion,
            _ => ChordInversion::SlashBass(bass),
        },
    }
}

fn validate_notes(notes: &[NoteEvent]) -> Result<(), ChordDetectorError> {
    if notes.is_empty() {
        return Err(ChordDetectorError::EmptyNoteSet);
    }
    for note in notes {
        if note.midi_note > MAX_MIDI_NOTE {
            return Err(ChordDetectorError::InvalidMidiNote {
                note: note.midi_note,
            });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(ChordDetectorError::InvalidVelocity {
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(ChordDetectorError::InvalidDuration {
                duration_ticks: note.duration_ticks,
            });
        }
    }
    Ok(())
}

struct PitchClassProfile {
    mask: u16,
    weights: [u64; PITCH_CLASS_COUNT],
    total_weight: u64,
    bass_pc: u8,
}

fn build_profile(notes: &[NoteEvent]) -> Result<PitchClassProfile, ChordDetectorError> {
    validate_notes(notes)?;
    let mut mask = 0_u16;
    let mut weights = [0_u64; PITCH_CLASS_COUNT];
    let mut total_weight = 0_u64;

    let mut lowest_note = notes[0];
    for &note in notes {
        let pc = note.pitch_class() as usize;
        mask |= 1_u16 << pc;
        let dur_factor = note.duration_ticks.clamp(1, PPQ * 8);
        let weight = u64::from(note.velocity).saturating_mul(dur_factor);
        weights[pc] = weights[pc].saturating_add(weight);
        total_weight = total_weight.saturating_add(weight);

        let is_lower = note.midi_note < lowest_note.midi_note;
        let tie_earlier =
            note.midi_note == lowest_note.midi_note && note.start_tick < lowest_note.start_tick;
        let tie_louder = note.midi_note == lowest_note.midi_note
            && note.start_tick == lowest_note.start_tick
            && note.velocity > lowest_note.velocity;
        if is_lower || tie_earlier || tie_louder {
            lowest_note = note;
        }
    }

    Ok(PitchClassProfile {
        mask,
        weights,
        total_weight,
        bass_pc: lowest_note.pitch_class(),
    })
}

fn interval_importance(interval: u8) -> i64 {
    match interval {
        0 => 140,
        3 | 4 => 130,
        10 | 11 => 115,
        5 | 2 => 100,
        6 | 8 => 105,
        7 => 95,
        9 => 90,
        _ => 80,
    }
}

fn evaluate_candidate(
    profile: &PitchClassProfile,
    root_pc: u8,
    template: &ChordTemplate,
    use_flats: bool,
) -> ChordDetection {
    let rel_mask = rotate_mask_to_root(profile.mask, root_pc);
    let mut tmpl_mask = 0_u16;
    let mut matched_weight = 0_u64;
    let mut matched_count = 0_u8;
    let mut missing_count = 0_u8;
    let mut interval_bonus = 0_i64;
    let mut max_interval_bonus = 0_i64;
    let mut weak_tone_penalty = 0_i64;
    let weak_threshold =
        profile.total_weight / ((template.intervals.len() as u64).saturating_mul(8).max(1));

    for &interval in template.intervals {
        let bit = 1_u16 << interval;
        tmpl_mask |= bit;
        let imp = interval_importance(interval);
        max_interval_bonus += imp;
        if (rel_mask & bit) != 0 {
            let abs_pc = ((root_pc + interval) % 12) as usize;
            let tone_weight = profile.weights[abs_pc];
            matched_weight = matched_weight.saturating_add(tone_weight);
            matched_count += 1;
            interval_bonus += imp;
            if interval != 0 && tone_weight < weak_threshold {
                weak_tone_penalty += 360;
            }
        } else {
            missing_count += 1;
        }
    }

    let extra_mask = rel_mask & !tmpl_mask;
    let extra_count = extra_mask.count_ones() as u8;
    let unmatched_weight = profile.total_weight.saturating_sub(matched_weight);

    let total_w = profile.total_weight.max(1);
    let matched_weight_ratio = ((matched_weight.saturating_mul(1000)) / total_w) as i64;
    let unmatched_weight_ratio = ((unmatched_weight.saturating_mul(1000)) / total_w) as i64;
    let interval_coverage = if max_interval_bonus > 0 {
        (interval_bonus * 1000) / max_interval_bonus
    } else {
        0
    };

    let missing_required = (template.required_mask & !rel_mask).count_ones() as i64;
    let required_penalty = missing_required * 280;
    let extra_penalty = i64::from(extra_count) * 140 + unmatched_weight_ratio / 2;
    let bass_bonus = if profile.bass_pc == root_pc {
        110
    } else if (tmpl_mask & (1_u16 << ((profile.bass_pc + 12 - root_pc) % 12))) != 0 {
        25
    } else {
        -60
    };
    let root_present_bonus = if (rel_mask & 1) != 0 { 60 } else { -220 };
    let complexity_penalty = template.complexity_rank;
    let exact_match_bonus = if missing_count == 0 && extra_count == 0 {
        160
    } else {
        0
    };

    let score = matched_weight_ratio
        + interval_coverage
        + bass_bonus
        + root_present_bonus
        + exact_match_bonus
        - required_penalty
        - extra_penalty
        - weak_tone_penalty
        - complexity_penalty;

    let raw_conf = ((score + 200) * 1000) / 2350;
    let confidence_permille = raw_conf.clamp(0, i64::from(MAX_CONFIDENCE_PERMILLE)) as u16;
    let chord_mask = template.quality.chord_mask(root_pc);
    let inversion = resolve_inversion(root_pc, template.quality, profile.bass_pc);
    let symbol = format_chord_symbol(root_pc, template.quality, profile.bass_pc, use_flats);
    let description_zh = format_chord_description_zh(
        root_pc,
        template.quality,
        profile.bass_pc,
        inversion,
        use_flats,
    );

    ChordDetection {
        root_pc,
        bass_pc: profile.bass_pc,
        quality: template.quality,
        inversion,
        chord_mask,
        observed_mask: profile.mask,
        matched_count,
        missing_count,
        extra_count,
        score,
        confidence_permille,
        symbol,
        description_zh,
    }
}

fn compare_candidates(
    a: &ChordDetection,
    b: &ChordDetection,
    profile: &PitchClassProfile,
) -> std::cmp::Ordering {
    b.score
        .cmp(&a.score)
        .then_with(|| {
            let a_root_bass = a.root_pc == profile.bass_pc;
            let b_root_bass = b.root_pc == profile.bass_pc;
            b_root_bass.cmp(&a_root_bass)
        })
        .then_with(|| a.extra_count.cmp(&b.extra_count))
        .then_with(|| a.missing_count.cmp(&b.missing_count))
        .then_with(|| {
            let a_rank = find_template(a.quality).complexity_rank;
            let b_rank = find_template(b.quality).complexity_rank;
            a_rank.cmp(&b_rank)
        })
        .then_with(|| {
            let a_weight = profile.weights[a.root_pc as usize];
            let b_weight = profile.weights[b.root_pc as usize];
            b_weight.cmp(&a_weight)
        })
        .then_with(|| a.root_pc.cmp(&b.root_pc))
}

pub fn detect_chord_candidates(
    notes: &[NoteEvent],
    use_flats: bool,
    max_candidates: usize,
) -> Result<Vec<ChordDetection>, ChordDetectorError> {
    if max_candidates == 0 {
        return Err(ChordDetectorError::InvalidMaxCandidates {
            limit: max_candidates,
        });
    }
    let profile = build_profile(notes)?;
    let mut candidates = Vec::with_capacity(PITCH_CLASS_COUNT * CHORD_TEMPLATES.len());
    for root_pc in 0..12_u8 {
        if (profile.mask & (1_u16 << root_pc)) == 0 {
            continue;
        }
        for template in &CHORD_TEMPLATES {
            candidates.push(evaluate_candidate(&profile, root_pc, template, use_flats));
        }
    }
    candidates.sort_by(|a, b| compare_candidates(a, b, &profile));
    candidates.truncate(max_candidates);
    Ok(candidates)
}

pub fn detect_chord(
    notes: &[NoteEvent],
    use_flats: bool,
) -> Result<ChordDetection, ChordDetectorError> {
    let mut list = detect_chord_candidates(notes, use_flats, 1)?;
    if let Some(best) = list.pop() {
        return Ok(best);
    }
    Err(ChordDetectorError::EmptyNoteSet)
}

fn diatonic_triad_quality(mode: KeyMode, degree: usize) -> ChordQuality {
    match mode {
        KeyMode::Major => match degree {
            0 | 3 | 4 => ChordQuality::Major,
            1 | 2 | 5 => ChordQuality::Minor,
            _ => ChordQuality::Diminished,
        },
        KeyMode::NaturalMinor => match degree {
            0 | 3 | 4 => ChordQuality::Minor,
            1 => ChordQuality::Diminished,
            _ => ChordQuality::Major,
        },
        KeyMode::HarmonicMinor => match degree {
            0 | 3 => ChordQuality::Minor,
            1 | 6 => ChordQuality::Diminished,
            2 => ChordQuality::Augmented,
            _ => ChordQuality::Major,
        },
    }
}

fn diatonic_seventh_quality(mode: KeyMode, degree: usize) -> ChordQuality {
    match mode {
        KeyMode::Major => match degree {
            0 | 3 => ChordQuality::Major7,
            1 | 2 | 5 => ChordQuality::Minor7,
            4 => ChordQuality::Dominant7,
            _ => ChordQuality::HalfDiminished7,
        },
        KeyMode::NaturalMinor => match degree {
            0 | 3 | 4 => ChordQuality::Minor7,
            1 => ChordQuality::HalfDiminished7,
            2 | 5 => ChordQuality::Major7,
            _ => ChordQuality::Dominant7,
        },
        KeyMode::HarmonicMinor => match degree {
            0 => ChordQuality::MinorMajor7,
            1 => ChordQuality::HalfDiminished7,
            2 => ChordQuality::AugmentedMajor7,
            3 => ChordQuality::Minor7,
            4 => ChordQuality::Dominant7,
            5 => ChordQuality::Major7,
            _ => ChordQuality::Diminished7,
        },
    }
}

fn harmonic_function_for_degree(mode: KeyMode, degree: usize) -> HarmonicFunction {
    match mode {
        KeyMode::Major | KeyMode::NaturalMinor | KeyMode::HarmonicMinor => match degree {
            0 | 2 | 5 => HarmonicFunction::Tonic,
            1 | 3 => HarmonicFunction::Subdominant,
            _ => HarmonicFunction::Dominant,
        },
    }
}

fn is_minor_like(quality: ChordQuality) -> bool {
    matches!(
        quality,
        ChordQuality::Minor
            | ChordQuality::Diminished
            | ChordQuality::Minor6
            | ChordQuality::Minor7
            | ChordQuality::HalfDiminished7
            | ChordQuality::Diminished7
            | ChordQuality::MinorMajor7
            | ChordQuality::MinorAdd9
            | ChordQuality::Minor9
            | ChordQuality::Minor11
            | ChordQuality::Minor13
    )
}

fn quality_roman_suffix(quality: ChordQuality) -> &'static str {
    match quality {
        ChordQuality::Major | ChordQuality::Minor => "",
        ChordQuality::Diminished => "°",
        ChordQuality::Augmented => "+",
        ChordQuality::Power5 => "5",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Major6 | ChordQuality::Minor6 => "6",
        ChordQuality::Major7 => "maj7",
        ChordQuality::Dominant7 | ChordQuality::Minor7 => "7",
        ChordQuality::HalfDiminished7 => "ø7",
        ChordQuality::Diminished7 => "°7",
        ChordQuality::MinorMajor7 => "mMaj7",
        ChordQuality::AugmentedMajor7 => "+maj7",
        ChordQuality::Augmented7 => "+7",
        ChordQuality::SevenSus4 => "7sus4",
        ChordQuality::Add9 | ChordQuality::MinorAdd9 => "add9",
        ChordQuality::SixNine => "6/9",
        ChordQuality::Major9 | ChordQuality::Minor9 | ChordQuality::Dominant9 => "9",
        ChordQuality::NineSus4 => "9sus4",
        ChordQuality::Major11 | ChordQuality::Minor11 | ChordQuality::Dominant11 => "11",
        ChordQuality::Major13 | ChordQuality::Minor13 | ChordQuality::Dominant13 => "13",
    }
}

fn chromatic_degree_info(rel_semitone: u8) -> (&'static str, u8) {
    match rel_semitone % 12 {
        0 => ("", 1),
        1 => ("b", 2),
        2 => ("", 2),
        3 => ("b", 3),
        4 => ("", 3),
        5 => ("", 4),
        6 => ("#", 4),
        7 => ("", 5),
        8 => ("b", 6),
        9 => ("", 6),
        10 => ("b", 7),
        _ => ("", 7),
    }
}

pub fn analyze_roman_numeral(
    detection: &ChordDetection,
    key: KeySignature,
) -> RomanNumeralAnalysis {
    let rel_root = (detection.root_pc + 12 - key.tonic_pc) % 12;
    let scale = key.mode.scale_intervals();
    let mut diatonic_degree: Option<usize> = None;
    for (idx, &interval) in scale.iter().enumerate() {
        if interval == rel_root {
            diatonic_degree = Some(idx);
            break;
        }
    }

    let figure = detection.inversion.figure(detection.quality);
    let suffix = quality_roman_suffix(detection.quality);
    let lower = is_minor_like(detection.quality);

    if let Some(deg_idx) = diatonic_degree {
        let base = if lower {
            ROMAN_LOWER[deg_idx]
        } else {
            ROMAN_UPPER[deg_idx]
        };
        let expected_triad = diatonic_triad_quality(key.mode, deg_idx);
        let expected_seventh = diatonic_seventh_quality(key.mode, deg_idx);
        let is_exact_diatonic = detection.quality == expected_triad
            || detection.quality == expected_seventh
            || (detection.chord_mask & !key.scale_mask()) == 0;
        let function = if is_exact_diatonic {
            harmonic_function_for_degree(key.mode, deg_idx)
        } else if matches!(deg_idx, 1 | 5)
            && matches!(
                detection.quality,
                ChordQuality::Dominant7 | ChordQuality::Major
            )
        {
            HarmonicFunction::Secondary
        } else {
            HarmonicFunction::Chromatic
        };
        let roman = format!("{base}{suffix}");
        let degree_num = (deg_idx + 1) as u8;
        let description_zh = if figure.is_empty() {
            format!(
                "{} 第 {degree_num} 级 {}（{}）",
                key.name_zh(),
                detection.quality.name_zh(),
                function.name_zh()
            )
        } else {
            format!(
                "{} 第 {degree_num} 级 {}（{}，转位数字 {figure}）",
                key.name_zh(),
                detection.quality.name_zh(),
                function.name_zh()
            )
        };
        return RomanNumeralAnalysis {
            roman,
            degree: degree_num,
            is_diatonic: is_exact_diatonic,
            function,
            inversion_figure: figure,
            description_zh,
        };
    }

    let (accidental, degree_num) = chromatic_degree_info(rel_root);
    let deg_idx = (degree_num.saturating_sub(1)) as usize;
    let base = if lower {
        ROMAN_LOWER[deg_idx.min(6)]
    } else {
        ROMAN_UPPER[deg_idx.min(6)]
    };
    let function = if matches!(rel_root, 3 | 8 | 10) {
        HarmonicFunction::Secondary
    } else {
        HarmonicFunction::Chromatic
    };
    let roman = format!("{accidental}{base}{suffix}");
    let description_zh = format!(
        "{} 离调和弦 {roman} {}（{}）",
        key.name_zh(),
        detection.quality.name_zh(),
        function.name_zh()
    );
    RomanNumeralAnalysis {
        roman,
        degree: degree_num,
        is_diatonic: false,
        function,
        inversion_figure: figure,
        description_zh,
    }
}

fn same_chord_label(a: &ChordDetection, b: &ChordDetection) -> bool {
    a.root_pc == b.root_pc && a.quality == b.quality && a.bass_pc == b.bass_pc
}

fn avg_conf(total: u64, count: usize) -> u16 {
    if count == 0 {
        return 0;
    }
    (total / (count as u64)).min(u64::from(MAX_CONFIDENCE_PERMILLE)) as u16
}

#[derive(Debug, Clone)]
struct SegmentAcc {
    start_tick: u64,
    end_tick: u64,
    detection: ChordDetection,
    frame_count: usize,
    conf_sum: u64,
}

impl SegmentAcc {
    fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    fn into_segment(self, key: Option<KeySignature>) -> ChordSegment {
        let avg_confidence_permille = avg_conf(self.conf_sum, self.frame_count);
        let roman_analysis = key.map(|k| analyze_roman_numeral(&self.detection, k));
        ChordSegment {
            start_tick: self.start_tick,
            end_tick: self.end_tick,
            detection: self.detection,
            frame_count: self.frame_count,
            avg_confidence_permille,
            roman_analysis,
        }
    }
}

fn merge_adjacent_segments(mut segments: Vec<SegmentAcc>, max_gap: u64) -> Vec<SegmentAcc> {
    let mut merged: Vec<SegmentAcc> = Vec::with_capacity(segments.len());
    for seg in segments.drain(..) {
        if let Some(last) = merged.last_mut() {
            let gap = seg.start_tick.saturating_sub(last.end_tick);
            if gap <= max_gap && same_chord_label(&last.detection, &seg.detection) {
                if seg.detection.score > last.detection.score {
                    last.detection = seg.detection;
                }
                last.end_tick = last.end_tick.max(seg.end_tick);
                last.frame_count += seg.frame_count;
                last.conf_sum = last.conf_sum.saturating_add(seg.conf_sum);
                continue;
            }
        }
        merged.push(seg);
    }
    merged
}

pub fn debounce_progression(
    frames: &[ChordFrame],
    config: DebounceConfig,
    key: Option<KeySignature>,
) -> Result<Vec<ChordSegment>, ChordDetectorError> {
    if config.min_confidence_permille > MAX_CONFIDENCE_PERMILLE {
        return Err(ChordDetectorError::InvalidConfidenceThreshold {
            threshold: config.min_confidence_permille,
        });
    }

    let mut raw_segments: Vec<SegmentAcc> = Vec::new();
    let mut prev_start: Option<u64> = None;

    for frame in frames {
        if frame.end_tick <= frame.start_tick {
            return Err(ChordDetectorError::InvalidFrameRange {
                start_tick: frame.start_tick,
                end_tick: frame.end_tick,
            });
        }
        if let Some(prev) = prev_start {
            if frame.start_tick < prev {
                return Err(ChordDetectorError::NonMonotonicFrame {
                    prev_start: prev,
                    current_start: frame.start_tick,
                });
            }
        }
        prev_start = Some(frame.start_tick);

        let Some(det) = &frame.detection else {
            continue;
        };
        if det.confidence_permille < config.min_confidence_permille {
            continue;
        }
        let conf = u64::from(det.confidence_permille);
        if let Some(last) = raw_segments.last_mut() {
            let gap = frame.start_tick.saturating_sub(last.end_tick);
            if gap <= config.fill_short_gaps_ticks && same_chord_label(&last.detection, det) {
                if det.score > last.detection.score {
                    last.detection = det.clone();
                }
                last.end_tick = last.end_tick.max(frame.end_tick);
                last.frame_count += 1;
                last.conf_sum = last.conf_sum.saturating_add(conf);
                continue;
            }
        }
        raw_segments.push(SegmentAcc {
            start_tick: frame.start_tick,
            end_tick: frame.end_tick,
            detection: det.clone(),
            frame_count: 1,
            conf_sum: conf,
        });
    }

    if raw_segments.is_empty() {
        return Ok(Vec::new());
    }

    let mut filtered: Vec<SegmentAcc> = Vec::with_capacity(raw_segments.len());
    let mut pending_short_start: Option<u64> = None;

    for (idx, seg) in raw_segments.iter().enumerate() {
        let is_short = seg.duration() < config.min_duration_ticks;
        if !is_short {
            let mut next = seg.clone();
            if let Some(s) = pending_short_start.take() {
                next.start_tick = next.start_tick.min(s);
            }
            filtered.push(next);
            continue;
        }

        if let Some(prev) = filtered.last_mut() {
            let gap_prev = seg.start_tick.saturating_sub(prev.end_tick);
            let gap_next = raw_segments
                .get(idx + 1)
                .map(|n| n.start_tick.saturating_sub(seg.end_tick));
            let attach_prev = match gap_next {
                Some(gn) => gap_prev <= gn && gap_prev <= config.fill_short_gaps_ticks,
                None => gap_prev <= config.fill_short_gaps_ticks,
            };
            if attach_prev {
                prev.end_tick = prev.end_tick.max(seg.end_tick);
                continue;
            }
        }

        if let Some(next_raw) = raw_segments.get(idx + 1) {
            let gap_next = next_raw.start_tick.saturating_sub(seg.end_tick);
            if gap_next <= config.fill_short_gaps_ticks && pending_short_start.is_none() {
                pending_short_start = Some(seg.start_tick);
            }
        }
    }

    let merged = merge_adjacent_segments(filtered, config.fill_short_gaps_ticks);
    Ok(merged.into_iter().map(|s| s.into_segment(key)).collect())
}

pub fn analyze_progression_from_notes(
    notes: &[NoteEvent],
    window_ticks: u64,
    config: DebounceConfig,
    key: Option<KeySignature>,
) -> Result<Vec<ChordSegment>, ChordDetectorError> {
    if window_ticks == 0 {
        return Err(ChordDetectorError::InvalidWindowSize { window_ticks });
    }
    validate_notes(notes)?;

    let mut min_start = u64::MAX;
    let mut max_end = 0_u64;
    for note in notes {
        min_start = min_start.min(note.start_tick);
        max_end = max_end.max(note.end_tick());
    }
    let aligned_start = (min_start / window_ticks) * window_ticks;
    let use_flats = key
        .map(|k| k.mode.prefers_flats(k.tonic_pc))
        .unwrap_or(false);

    let mut frames: Vec<ChordFrame> = Vec::new();
    let mut cursor = aligned_start;
    while cursor < max_end {
        let win_end = cursor.saturating_add(window_ticks);
        let mut slice: Vec<NoteEvent> = Vec::new();
        for note in notes {
            let overlap_start = note.start_tick.max(cursor);
            let overlap_end = note.end_tick().min(win_end);
            if overlap_end > overlap_start {
                slice.push(NoteEvent {
                    midi_note: note.midi_note,
                    velocity: note.velocity,
                    start_tick: overlap_start,
                    duration_ticks: overlap_end - overlap_start,
                });
            }
        }
        let detection = if slice.is_empty() {
            None
        } else {
            Some(detect_chord(&slice, use_flats)?)
        };
        frames.push(ChordFrame {
            start_tick: cursor,
            end_tick: win_end,
            detection,
        });
        cursor = win_end;
    }

    debounce_progression(&frames, config, key)
}

#[cfg(test)]
mod tests;
