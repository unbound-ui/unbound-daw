use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const NATURAL_PITCH_CLASSES: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const SHARP_ORDER: [LetterName; 7] = [
    LetterName::F,
    LetterName::C,
    LetterName::G,
    LetterName::D,
    LetterName::A,
    LetterName::E,
    LetterName::B,
];
const FLAT_ORDER: [LetterName; 7] = [
    LetterName::B,
    LetterName::E,
    LetterName::A,
    LetterName::D,
    LetterName::G,
    LetterName::C,
    LetterName::F,
];
const BASS_MIN_MIDI: u8 = 36;
const BASS_MAX_MIDI: u8 = 64;
const TENOR_MIN_MIDI: u8 = 48;
const TENOR_MAX_MIDI: u8 = 69;
const ALTO_MIN_MIDI: u8 = 53;
const ALTO_MAX_MIDI: u8 = 74;
const SOPRANO_MIN_MIDI: u8 = 60;
const SOPRANO_MAX_MIDI: u8 = 81;
const MAX_UPPER_ADJACENT_GAP: u8 = 12;
const MAX_TENOR_BASS_GAP: u8 = 24;
const HARD_VIOLATION_PENALTY: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FiguredBassError {
    EmptyFigureInput,
    InvalidFigureSyntax(String),
    InvalidIntervalNumber(i32),
    InvalidSuspensionSyntax(String),
    KeySignatureOutOfRange(i8),
    InvalidBassPitch(u8),
    InvalidSpelledPitch(i32),
    EmptyProgression,
    VoiceRangeUnsatisfiable { step_index: usize },
    CounterpointViolationUnavoidable { step_index: usize, reason: String },
    UnrecognizedChordForRomanNumeral,
    InvalidRomanNumeralDegree(u8),
    InvalidLayoutMetric(String),
}

impl fmt::Display for FiguredBassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFigureInput => write!(f, "数字低音输入不能为空"),
            Self::InvalidFigureSyntax(token) => {
                write!(f, "非法数字低音记号语法：无法解析片段「{}」", token)
            }
            Self::InvalidIntervalNumber(num) => {
                write!(f, "数字低音音程数字越界：{}，仅允许二至十三度", num)
            }
            Self::InvalidSuspensionSyntax(token) => {
                write!(f, "非法挂留与解决记号格式：「{}」", token)
            }
            Self::KeySignatureOutOfRange(fifths) => {
                write!(f, "调号升降号数量越界：{}，仅支持负七至正七", fifths)
            }
            Self::InvalidBassPitch(midi) => {
                write!(
                    f,
                    "无效低音音高：音高编号 {} 超出允许的低音范围（{}至{}）",
                    midi, BASS_MIN_MIDI, BASS_MAX_MIDI
                )
            }
            Self::InvalidSpelledPitch(raw_midi) => {
                write!(
                    f,
                    "音高拼写越界：计算所得音高编号 {} 超出有效范围",
                    raw_midi
                )
            }
            Self::EmptyProgression => write!(f, "数字低音和声进行序列不能为空"),
            Self::VoiceRangeUnsatisfiable { step_index } => {
                write!(
                    f,
                    "第 {} 步在标准四部和声音域与相邻声部间距约束下无可行声部排列",
                    step_index + 1
                )
            }
            Self::CounterpointViolationUnavoidable { step_index, reason } => {
                write!(
                    f,
                    "第 {} 步无法规避古典对位禁忌：{}",
                    step_index + 1,
                    reason
                )
            }
            Self::UnrecognizedChordForRomanNumeral => {
                write!(f, "无法将该和弦音高集合映射为标准罗马数字功能标记")
            }
            Self::InvalidRomanNumeralDegree(degree) => {
                write!(f, "无效的罗马数字音级：{}，仅允许一至七级", degree)
            }
            Self::InvalidLayoutMetric(detail) => {
                write!(f, "数字低音排版度量参数无效：{}", detail)
            }
        }
    }
}

impl Error for FiguredBassError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LetterName {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl LetterName {
    pub fn index(self) -> usize {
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

    pub fn from_index(index: usize) -> Self {
        match index % 7 {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn natural_pitch_class(self) -> i32 {
        NATURAL_PITCH_CLASSES[self.index()]
    }

    pub fn symbol(self) -> char {
        match self {
            Self::C => 'C',
            Self::D => 'D',
            Self::E => 'E',
            Self::F => 'F',
            Self::G => 'G',
            Self::A => 'A',
            Self::B => 'B',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn semitones(self) -> i32 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitones(delta: i32) -> Option<Self> {
        match delta {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }

    pub fn figure_glyph(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "n",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: LetterName,
    pub accidental: Accidental,
    pub octave: i8,
    pub midi: u8,
}

impl SpelledPitch {
    pub fn new(
        letter: LetterName,
        accidental: Accidental,
        octave: i8,
    ) -> Result<Self, FiguredBassError> {
        let raw_midi =
            (i32::from(octave) + 1) * 12 + letter.natural_pitch_class() + accidental.semitones();
        if !(0..=127).contains(&raw_midi) {
            return Err(FiguredBassError::InvalidSpelledPitch(raw_midi));
        }
        Ok(Self {
            letter,
            accidental,
            octave,
            midi: raw_midi as u8,
        })
    }

    pub fn pitch_class(self) -> u8 {
        self.midi % 12
    }

    pub fn diatonic_step(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.index() as i32
    }

    pub fn format_name(self) -> String {
        format!(
            "{}{}{}",
            self.letter.symbol(),
            self.accidental.symbol(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, FiguredBassError> {
        if !(-7..=7).contains(&fifths) {
            return Err(FiguredBassError::KeySignatureOutOfRange(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn tonic_letter(self) -> LetterName {
        let major_letter = match self.fifths {
            -7 => LetterName::C,
            -6 => LetterName::G,
            -5 => LetterName::D,
            -4 => LetterName::A,
            -3 => LetterName::E,
            -2 => LetterName::B,
            -1 => LetterName::F,
            0 => LetterName::C,
            1 => LetterName::G,
            2 => LetterName::D,
            3 => LetterName::A,
            4 => LetterName::E,
            5 => LetterName::B,
            6 => LetterName::F,
            _ => LetterName::C,
        };
        match self.mode {
            KeyMode::Major => major_letter,
            KeyMode::Minor => LetterName::from_index(major_letter.index() + 5),
        }
    }

    pub fn tonic_accidental(self) -> Accidental {
        self.accidental_for_letter(self.tonic_letter())
    }

    pub fn tonic_pitch_class(self) -> u8 {
        let pc = self.tonic_letter().natural_pitch_class() + self.tonic_accidental().semitones();
        pc.rem_euclid(12) as u8
    }

    pub fn accidental_for_letter(self, letter: LetterName) -> Accidental {
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if SHARP_ORDER[..count].contains(&letter) {
                return Accidental::Sharp;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if FLAT_ORDER[..count].contains(&letter) {
                return Accidental::Flat;
            }
        }
        Accidental::Natural
    }

    pub fn scale_degree_pitch_class(self, degree: u8) -> Result<u8, FiguredBassError> {
        if !(1..=7).contains(&degree) {
            return Err(FiguredBassError::InvalidRomanNumeralDegree(degree));
        }
        let letter = LetterName::from_index(self.tonic_letter().index() + (degree - 1) as usize);
        let acc = self.accidental_for_letter(letter);
        let pc = (letter.natural_pitch_class() + acc.semitones()).rem_euclid(12);
        Ok(pc as u8)
    }

    pub fn scale_degree_letter_and_accidental(
        self,
        degree: u8,
    ) -> Result<(LetterName, Accidental), FiguredBassError> {
        if !(1..=7).contains(&degree) {
            return Err(FiguredBassError::InvalidRomanNumeralDegree(degree));
        }
        let letter = LetterName::from_index(self.tonic_letter().index() + (degree - 1) as usize);
        Ok((letter, self.accidental_for_letter(letter)))
    }

    pub fn diatonic_pitch_above(
        self,
        bass: &SpelledPitch,
        interval_number: u8,
        alteration: FigureAccidental,
    ) -> Result<SpelledPitch, FiguredBassError> {
        if !(2..=13).contains(&interval_number) {
            return Err(FiguredBassError::InvalidIntervalNumber(i32::from(
                interval_number,
            )));
        }
        let target_step = bass.diatonic_step() + i32::from(interval_number - 1);
        let octave = target_step.div_euclid(7) as i8;
        let letter = LetterName::from_index(target_step.rem_euclid(7) as usize);
        let key_acc = self.accidental_for_letter(letter);
        let accidental = match alteration {
            FigureAccidental::None => key_acc,
            FigureAccidental::Sharp => Accidental::Sharp,
            FigureAccidental::Flat => Accidental::Flat,
            FigureAccidental::Natural => Accidental::Natural,
            FigureAccidental::DoubleSharp => Accidental::DoubleSharp,
            FigureAccidental::DoubleFlat => Accidental::DoubleFlat,
            FigureAccidental::Raised => match Accidental::from_semitones(key_acc.semitones() + 1) {
                Some(raised) => raised,
                None => {
                    return Err(FiguredBassError::InvalidFigureSyntax(String::from(
                        "升半音超出重升范围",
                    )));
                }
            },
        };
        SpelledPitch::new(letter, accidental, octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FigureAccidental {
    None,
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
    Raised,
}

impl FigureAccidental {
    pub fn display_glyph(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::DoubleFlat => Some("bb"),
            Self::Flat => Some("b"),
            Self::Natural => Some("n"),
            Self::Sharp => Some("#"),
            Self::DoubleSharp => Some("##"),
            Self::Raised => Some("+"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigureEntry {
    pub interval: u8,
    pub accidental: FigureAccidental,
    pub implicit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspensionResolution {
    pub from_interval: u8,
    pub to_interval: u8,
    pub from_accidental: FigureAccidental,
    pub to_accidental: FigureAccidental,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedFiguredBass {
    pub raw_symbol: String,
    pub entries: Vec<FigureEntry>,
    pub suspensions: Vec<SuspensionResolution>,
    pub has_extender: bool,
}

fn parse_accidental_prefix(s: &str) -> (FigureAccidental, &str) {
    if let Some(rest) = s.strip_prefix("##") {
        (FigureAccidental::DoubleSharp, rest)
    } else if let Some(rest) = s.strip_prefix("bb") {
        (FigureAccidental::DoubleFlat, rest)
    } else if let Some(rest) = s.strip_prefix('#') {
        (FigureAccidental::Sharp, rest)
    } else if let Some(rest) = s.strip_prefix('b') {
        (FigureAccidental::Flat, rest)
    } else if let Some(rest) = s.strip_prefix('n') {
        (FigureAccidental::Natural, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (FigureAccidental::Raised, rest)
    } else {
        (FigureAccidental::None, s)
    }
}

fn parse_single_figure_atom(atom: &str) -> Result<(u8, FigureAccidental), FiguredBassError> {
    let trimmed = atom.trim();
    if trimmed.is_empty() {
        return Err(FiguredBassError::InvalidFigureSyntax(String::from(atom)));
    }
    let (prefix_acc, after_prefix) = parse_accidental_prefix(trimmed);
    if after_prefix.is_empty() {
        if prefix_acc == FigureAccidental::None {
            return Err(FiguredBassError::InvalidFigureSyntax(String::from(atom)));
        }
        return Ok((3, prefix_acc));
    }
    let (suffix_acc, digit_part) = if let Some(core) = after_prefix.strip_suffix('+') {
        (FigureAccidental::Raised, core)
    } else if let Some(core) = after_prefix.strip_suffix('#') {
        (FigureAccidental::Sharp, core)
    } else if let Some(core) = after_prefix.strip_suffix('b') {
        (FigureAccidental::Flat, core)
    } else if let Some(core) = after_prefix.strip_suffix('n') {
        (FigureAccidental::Natural, core)
    } else {
        (FigureAccidental::None, after_prefix)
    };

    if prefix_acc != FigureAccidental::None && suffix_acc != FigureAccidental::None {
        return Err(FiguredBassError::InvalidFigureSyntax(String::from(atom)));
    }

    let interval_i32 = match digit_part.parse::<i32>() {
        Ok(v) => v,
        Err(_) => return Err(FiguredBassError::InvalidFigureSyntax(String::from(atom))),
    };
    if !(2..=13).contains(&interval_i32) {
        return Err(FiguredBassError::InvalidIntervalNumber(interval_i32));
    }
    let acc = if prefix_acc != FigureAccidental::None {
        prefix_acc
    } else {
        suffix_acc
    };
    Ok((interval_i32 as u8, acc))
}

fn expand_implicit_intervals(explicit_intervals: &[u8]) -> Vec<u8> {
    let mut set = BTreeSet::new();
    for &iv in explicit_intervals {
        set.insert(iv);
    }

    if set.is_empty() {
        return vec![5, 3];
    }

    if set.len() == 1 {
        if let Some(&only) = set.iter().next() {
            return match only {
                3 => vec![5, 3],
                5 => vec![5, 3],
                6 => vec![6, 3],
                7 => vec![7, 5, 3],
                2 => vec![6, 4, 2],
                4 => vec![6, 4],
                _ => vec![only, 5, 3],
            };
        }
    }

    let has = |v: u8| set.contains(&v);
    if has(6) && has(5) && !has(3) {
        set.insert(3);
    } else if has(4) && has(3) && !has(6) {
        set.insert(6);
    } else if has(4) && has(2) && !has(6) {
        set.insert(6);
    } else if has(7) && !has(5) && !has(3) {
        set.insert(5);
        set.insert(3);
    } else if has(7) && has(3) && !has(5) {
        set.insert(5);
    } else if has(7) && has(5) && !has(3) {
        set.insert(3);
    } else if has(6) && !has(4) && !has(5) && !has(3) {
        set.insert(3);
    } else if has(5) && !has(6) && !has(4) && !has(3) {
        set.insert(3);
    }

    let mut out: Vec<u8> = set.into_iter().collect();
    out.sort_by(|a, b| b.cmp(a));
    out
}

pub fn parse_figured_bass(input: &str) -> Result<NormalizedFiguredBass, FiguredBassError> {
    let raw_trimmed = input.trim();
    if raw_trimmed.is_empty() {
        return Ok(NormalizedFiguredBass {
            raw_symbol: String::new(),
            entries: vec![
                FigureEntry {
                    interval: 5,
                    accidental: FigureAccidental::None,
                    implicit: true,
                },
                FigureEntry {
                    interval: 3,
                    accidental: FigureAccidental::None,
                    implicit: true,
                },
            ],
            suspensions: Vec::new(),
            has_extender: false,
        });
    }

    let (body, has_extender) = if let Some(stripped) = raw_trimmed.strip_suffix('_') {
        (stripped.trim(), true)
    } else if let Some(stripped) = raw_trimmed.strip_suffix("--") {
        (stripped.trim(), true)
    } else {
        (raw_trimmed, false)
    };

    if body.is_empty() {
        return Err(FiguredBassError::EmptyFigureInput);
    }

    let mut raw_tokens: Vec<&str> = Vec::new();
    for part in body.split(&['/', ','][..]) {
        let p = part.trim();
        if p.is_empty() {
            return Err(FiguredBassError::InvalidFigureSyntax(String::from(
                raw_trimmed,
            )));
        }
        for sub in p.split_whitespace() {
            raw_tokens.push(sub);
        }
    }

    let mut explicit_map: BTreeMap<u8, FigureAccidental> = BTreeMap::new();
    let mut suspensions: Vec<SuspensionResolution> = Vec::new();

    for token in raw_tokens {
        if let Some(dash_pos) = token.find('-') {
            let left = &token[..dash_pos];
            let right = &token[dash_pos + 1..];
            if left.is_empty() || right.is_empty() || right.contains('-') {
                return Err(FiguredBassError::InvalidSuspensionSyntax(String::from(
                    token,
                )));
            }
            let (from_iv, from_acc) = parse_single_figure_atom(left)?;
            let (to_iv, to_acc) = parse_single_figure_atom(right)?;
            if from_iv == to_iv {
                return Err(FiguredBassError::InvalidSuspensionSyntax(String::from(
                    token,
                )));
            }
            suspensions.push(SuspensionResolution {
                from_interval: from_iv,
                to_interval: to_iv,
                from_accidental: from_acc,
                to_accidental: to_acc,
            });
            explicit_map.insert(to_iv, to_acc);
        } else {
            let (iv, acc) = parse_single_figure_atom(token)?;
            explicit_map.insert(iv, acc);
        }
    }

    let explicit_intervals: Vec<u8> = explicit_map.keys().copied().collect();
    let expanded = expand_implicit_intervals(&explicit_intervals);

    let mut entries = Vec::with_capacity(expanded.len());
    for iv in expanded {
        match explicit_map.get(&iv) {
            Some(&acc) => entries.push(FigureEntry {
                interval: iv,
                accidental: acc,
                implicit: false,
            }),
            None => entries.push(FigureEntry {
                interval: iv,
                accidental: FigureAccidental::None,
                implicit: true,
            }),
        }
    }

    Ok(NormalizedFiguredBass {
        raw_symbol: String::from(raw_trimmed),
        entries,
        suspensions,
        has_extender,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedChordPitchSet {
    pub bass: SpelledPitch,
    pub upper_pitches: Vec<SpelledPitch>,
    pub suspension_pitches: Vec<(SpelledPitch, SpelledPitch)>,
}

impl RealizedChordPitchSet {
    pub fn all_pitch_classes(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        set.insert(self.bass.pitch_class());
        for p in &self.upper_pitches {
            set.insert(p.pitch_class());
        }
        set
    }
}

pub fn realize_figured_bass_pitches(
    key: &KeySignature,
    bass: &SpelledPitch,
    figured: &NormalizedFiguredBass,
) -> Result<RealizedChordPitchSet, FiguredBassError> {
    if bass.midi < BASS_MIN_MIDI || bass.midi > BASS_MAX_MIDI {
        return Err(FiguredBassError::InvalidBassPitch(bass.midi));
    }

    let mut upper_pitches = Vec::with_capacity(figured.entries.len());
    for entry in &figured.entries {
        let pitch = key.diatonic_pitch_above(bass, entry.interval, entry.accidental)?;
        upper_pitches.push(pitch);
    }

    let mut suspension_pitches = Vec::with_capacity(figured.suspensions.len());
    for susp in &figured.suspensions {
        let from_p = key.diatonic_pitch_above(bass, susp.from_interval, susp.from_accidental)?;
        let to_p = key.diatonic_pitch_above(bass, susp.to_interval, susp.to_accidental)?;
        suspension_pitches.push((from_p, to_p));
    }

    Ok(RealizedChordPitchSet {
        bass: *bass,
        upper_pitches,
        suspension_pitches,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    MajorSeventh,
    DominantSeventh,
    MinorSeventh,
    HalfDiminishedSeventh,
    DiminishedSeventh,
    ItalianAugmentedSixth,
    FrenchAugmentedSixth,
    GermanAugmentedSixth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordInversion {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecondaryFunction {
    None,
    OfDegree(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomanNumeralSymbol {
    pub degree: u8,
    pub root_alteration: Accidental,
    pub quality: ChordQuality,
    pub inversion: ChordInversion,
    pub secondary: SecondaryFunction,
    pub is_neapolitan: bool,
    pub base_numeral: String,
    pub superscript_figures: Vec<String>,
    pub secondary_target: Option<String>,
    pub formatted: String,
}

fn degree_numeral_str(degree: u8, uppercase: bool) -> &'static str {
    match (degree, uppercase) {
        (1, true) => "I",
        (2, true) => "II",
        (3, true) => "III",
        (4, true) => "IV",
        (5, true) => "V",
        (6, true) => "VI",
        (7, true) => "VII",
        (1, false) => "i",
        (2, false) => "ii",
        (3, false) => "iii",
        (4, false) => "iv",
        (5, false) => "v",
        (6, false) => "vi",
        _ => "vii",
    }
}

fn inversion_figures(quality: ChordQuality, inversion: ChordInversion) -> Vec<String> {
    let is_seventh = matches!(
        quality,
        ChordQuality::MajorSeventh
            | ChordQuality::DominantSeventh
            | ChordQuality::MinorSeventh
            | ChordQuality::HalfDiminishedSeventh
            | ChordQuality::DiminishedSeventh
    );
    match (is_seventh, inversion) {
        (false, ChordInversion::RootPosition) => Vec::new(),
        (false, ChordInversion::FirstInversion) => vec![String::from("6")],
        (false, ChordInversion::SecondInversion) => vec![String::from("6"), String::from("4")],
        (false, ChordInversion::ThirdInversion) => vec![String::from("4"), String::from("2")],
        (true, ChordInversion::RootPosition) => vec![String::from("7")],
        (true, ChordInversion::FirstInversion) => vec![String::from("6"), String::from("5")],
        (true, ChordInversion::SecondInversion) => vec![String::from("4"), String::from("3")],
        (true, ChordInversion::ThirdInversion) => vec![String::from("4"), String::from("2")],
    }
}

fn match_chord_root_and_quality(
    key: &KeySignature,
    bass_pc: u8,
    pcs: &BTreeSet<u8>,
) -> Option<(u8, ChordQuality)> {
    let pc_vec: Vec<u8> = pcs.iter().copied().collect();
    for &root in &pc_vec {
        let mut intervals = BTreeSet::new();
        for &pc in &pc_vec {
            intervals.insert((pc + 12 - root) % 12);
        }
        let iv_vec: Vec<u8> = intervals.into_iter().collect();
        let quality = match iv_vec.as_slice() {
            [0, 4, 7] => Some(ChordQuality::Major),
            [0, 3, 7] => Some(ChordQuality::Minor),
            [0, 3, 6] => Some(ChordQuality::Diminished),
            [0, 4, 8] => Some(ChordQuality::Augmented),
            [0, 4, 7, 11] => Some(ChordQuality::MajorSeventh),
            [0, 4, 7, 10] => Some(ChordQuality::DominantSeventh),
            [0, 3, 7, 10] => Some(ChordQuality::MinorSeventh),
            [0, 3, 6, 10] => Some(ChordQuality::HalfDiminishedSeventh),
            [0, 3, 6, 9] => Some(ChordQuality::DiminishedSeventh),
            _ => None,
        };
        if let Some(q) = quality {
            if q == ChordQuality::DiminishedSeventh {
                let leading_tone = (key.tonic_pitch_class() + 11) % 12;
                if pcs.contains(&leading_tone) {
                    return Some((leading_tone, q));
                }
                if pcs.contains(&bass_pc) {
                    return Some((bass_pc, q));
                }
            } else if q == ChordQuality::Augmented && pcs.contains(&bass_pc) {
                return Some((bass_pc, q));
            }
            return Some((root, q));
        }
    }
    None
}

fn detect_augmented_sixth(
    key: &KeySignature,
    bass_pc: u8,
    pcs: &BTreeSet<u8>,
) -> Option<ChordQuality> {
    let tonic = key.tonic_pitch_class();
    let flat_six = (tonic + 8) % 12;
    if bass_pc != flat_six {
        return None;
    }
    let rel: Vec<u8> = pcs.iter().map(|&p| (p + 12 - tonic) % 12).collect();
    let rel_set: BTreeSet<u8> = rel.into_iter().collect();
    let iv_vec: Vec<u8> = rel_set.into_iter().collect();
    match iv_vec.as_slice() {
        [0, 6, 8] => Some(ChordQuality::ItalianAugmentedSixth),
        [0, 2, 6, 8] => Some(ChordQuality::FrenchAugmentedSixth),
        [0, 3, 6, 8] => Some(ChordQuality::GermanAugmentedSixth),
        _ => None,
    }
}

fn diatonic_degree_and_alteration(key: &KeySignature, pc: u8) -> (u8, Accidental) {
    for deg in 1..=7 {
        if let Ok(deg_pc) = key.scale_degree_pitch_class(deg) {
            if deg_pc == pc {
                return (deg, Accidental::Natural);
            }
        }
    }
    let tonic_pc = key.tonic_pitch_class();
    if key.mode == KeyMode::Minor && pc == (tonic_pc + 11) % 12 {
        return (7, Accidental::Sharp);
    }
    if pc == (tonic_pc + 1) % 12 {
        return (2, Accidental::Flat);
    }
    for deg in 1..=7 {
        if let Ok(deg_pc) = key.scale_degree_pitch_class(deg) {
            if (deg_pc + 1) % 12 == pc {
                return (deg, Accidental::Sharp);
            }
            if (deg_pc + 11) % 12 == pc {
                return (deg, Accidental::Flat);
            }
        }
    }
    (1, Accidental::Natural)
}

fn diatonic_triad_is_major(mode: KeyMode, degree: u8) -> bool {
    match mode {
        KeyMode::Major => matches!(degree, 1 | 4 | 5),
        KeyMode::Minor => matches!(degree, 3 | 5 | 6),
    }
}

fn detect_secondary_dominant(
    key: &KeySignature,
    pcs: &BTreeSet<u8>,
    root_pc: u8,
    quality: ChordQuality,
    degree: u8,
    root_alt: Accidental,
) -> Option<(u8, u8)> {
    let is_diatonic_dominant = degree == 5 && root_alt == Accidental::Natural;
    let is_diatonic_leading = degree == 7
        && (root_alt == Accidental::Natural
            || (key.mode == KeyMode::Minor && root_alt == Accidental::Sharp));
    if is_diatonic_dominant || is_diatonic_leading {
        return None;
    }

    let mut diatonic_pcs = BTreeSet::new();
    for deg in 1..=7 {
        if let Ok(pc) = key.scale_degree_pitch_class(deg) {
            diatonic_pcs.insert(pc);
        }
    }
    let has_chromatic_tone = pcs.iter().any(|pc| !diatonic_pcs.contains(pc));
    if !has_chromatic_tone {
        return None;
    }

    let tonicizable: &[u8] = match key.mode {
        KeyMode::Major => &[2, 3, 4, 5, 6],
        KeyMode::Minor => &[3, 4, 5, 6],
    };

    if matches!(quality, ChordQuality::Major | ChordQuality::DominantSeventh) {
        let target_pc = (root_pc + 5) % 12;
        for &target_deg in tonicizable {
            if let Ok(deg_pc) = key.scale_degree_pitch_class(target_deg) {
                if deg_pc == target_pc {
                    return Some((5, target_deg));
                }
            }
        }
    }

    if matches!(
        quality,
        ChordQuality::Diminished
            | ChordQuality::DiminishedSeventh
            | ChordQuality::HalfDiminishedSeventh
    ) {
        let target_pc = (root_pc + 1) % 12;
        for &target_deg in tonicizable {
            if let Ok(deg_pc) = key.scale_degree_pitch_class(target_deg) {
                if deg_pc == target_pc {
                    return Some((7, target_deg));
                }
            }
        }
    }

    None
}

fn determine_inversion(root_pc: u8, bass_pc: u8, quality: ChordQuality) -> ChordInversion {
    let diff = (bass_pc + 12 - root_pc) % 12;
    if diff == 0 {
        return ChordInversion::RootPosition;
    }
    let third = match quality {
        ChordQuality::Major
        | ChordQuality::Augmented
        | ChordQuality::MajorSeventh
        | ChordQuality::DominantSeventh => 4,
        _ => 3,
    };
    let fifth = match quality {
        ChordQuality::Diminished
        | ChordQuality::HalfDiminishedSeventh
        | ChordQuality::DiminishedSeventh => 6,
        ChordQuality::Augmented => 8,
        _ => 7,
    };
    if diff == third {
        ChordInversion::FirstInversion
    } else if diff == fifth {
        ChordInversion::SecondInversion
    } else {
        ChordInversion::ThirdInversion
    }
}

pub fn analyze_roman_numeral(
    key: &KeySignature,
    chord: &RealizedChordPitchSet,
) -> Result<RomanNumeralSymbol, FiguredBassError> {
    let pcs = chord.all_pitch_classes();
    let bass_pc = chord.bass.pitch_class();

    if let Some(aug6) = detect_augmented_sixth(key, bass_pc, &pcs) {
        let label = match aug6 {
            ChordQuality::ItalianAugmentedSixth => "It+6",
            ChordQuality::FrenchAugmentedSixth => "Fr+6",
            _ => "Ger+6",
        };
        return Ok(RomanNumeralSymbol {
            degree: 6,
            root_alteration: Accidental::Flat,
            quality: aug6,
            inversion: ChordInversion::FirstInversion,
            secondary: SecondaryFunction::None,
            is_neapolitan: false,
            base_numeral: String::from(label),
            superscript_figures: Vec::new(),
            secondary_target: None,
            formatted: String::from(label),
        });
    }

    let (root_pc, quality) = match match_chord_root_and_quality(key, bass_pc, &pcs) {
        Some(v) => v,
        None => return Err(FiguredBassError::UnrecognizedChordForRomanNumeral),
    };
    let inversion = determine_inversion(root_pc, bass_pc, quality);
    let (degree, root_alt) = diatonic_degree_and_alteration(key, root_pc);

    let flat_two_pc = (key.tonic_pitch_class() + 1) % 12;
    if root_pc == flat_two_pc
        && quality == ChordQuality::Major
        && inversion == ChordInversion::FirstInversion
    {
        return Ok(RomanNumeralSymbol {
            degree: 2,
            root_alteration: Accidental::Flat,
            quality,
            inversion,
            secondary: SecondaryFunction::None,
            is_neapolitan: true,
            base_numeral: String::from("N"),
            superscript_figures: vec![String::from("6")],
            secondary_target: None,
            formatted: String::from("N6"),
        });
    }

    let figures = inversion_figures(quality, inversion);
    let fig_str = figures.join("/");

    if let Some((sec_deg, target_deg)) =
        detect_secondary_dominant(key, &pcs, root_pc, quality, degree, root_alt)
    {
        let upper = sec_deg == 5;
        let mut base = String::from(degree_numeral_str(sec_deg, upper));
        if matches!(
            quality,
            ChordQuality::Diminished | ChordQuality::DiminishedSeventh
        ) {
            base.push('o');
        } else if quality == ChordQuality::HalfDiminishedSeventh {
            base.push('ø');
        }
        let target_upper = diatonic_triad_is_major(key.mode, target_deg);
        let target_str = String::from(degree_numeral_str(target_deg, target_upper));
        let formatted = format!("{}{}/{}", base, fig_str, target_str);
        return Ok(RomanNumeralSymbol {
            degree: sec_deg,
            root_alteration: Accidental::Natural,
            quality,
            inversion,
            secondary: SecondaryFunction::OfDegree(target_deg),
            is_neapolitan: false,
            base_numeral: base,
            superscript_figures: figures,
            secondary_target: Some(target_str),
            formatted,
        });
    }

    let is_upper = matches!(
        quality,
        ChordQuality::Major
            | ChordQuality::Augmented
            | ChordQuality::MajorSeventh
            | ChordQuality::DominantSeventh
    );

    let mut base = String::new();
    let show_alt = !(key.mode == KeyMode::Minor && degree == 7 && root_alt == Accidental::Sharp);
    if show_alt && root_alt != Accidental::Natural {
        base.push_str(root_alt.symbol());
    }
    base.push_str(degree_numeral_str(degree, is_upper));
    match quality {
        ChordQuality::Diminished | ChordQuality::DiminishedSeventh => base.push('o'),
        ChordQuality::HalfDiminishedSeventh => base.push('ø'),
        ChordQuality::Augmented => base.push('+'),
        ChordQuality::MajorSeventh => base.push_str("M"),
        _ => {}
    }

    let formatted = format!("{}{}", base, fig_str);
    Ok(RomanNumeralSymbol {
        degree,
        root_alteration: root_alt,
        quality,
        inversion,
        secondary: SecondaryFunction::None,
        is_neapolitan: false,
        base_numeral: base,
        superscript_figures: figures,
        secondary_target: None,
        formatted,
    })
}

fn spell_pitch_for_target_pc(
    letter: LetterName,
    target_pc: u8,
    octave: i8,
) -> Result<SpelledPitch, FiguredBassError> {
    let nat = letter.natural_pitch_class();
    let mut delta = i32::from(target_pc) - nat;
    while delta > 6 {
        delta -= 12;
    }
    while delta < -6 {
        delta += 12;
    }
    let acc = match Accidental::from_semitones(delta) {
        Some(a) => a,
        None => return Err(FiguredBassError::UnrecognizedChordForRomanNumeral),
    };
    SpelledPitch::new(letter, acc, octave)
}

fn accidental_diff_to_figure(key_acc: Accidental, target_acc: Accidental) -> FigureAccidental {
    if key_acc == target_acc {
        FigureAccidental::None
    } else {
        match target_acc {
            Accidental::DoubleFlat => FigureAccidental::DoubleFlat,
            Accidental::Flat => FigureAccidental::Flat,
            Accidental::Natural => FigureAccidental::Natural,
            Accidental::Sharp => FigureAccidental::Sharp,
            Accidental::DoubleSharp => FigureAccidental::DoubleSharp,
        }
    }
}

pub fn roman_numeral_to_figured_bass(
    key: &KeySignature,
    symbol: &RomanNumeralSymbol,
) -> Result<(SpelledPitch, NormalizedFiguredBass), FiguredBassError> {
    if !(1..=7).contains(&symbol.degree) {
        return Err(FiguredBassError::InvalidRomanNumeralDegree(symbol.degree));
    }

    if matches!(
        symbol.quality,
        ChordQuality::ItalianAugmentedSixth
            | ChordQuality::FrenchAugmentedSixth
            | ChordQuality::GermanAugmentedSixth
    ) {
        let (letter_6, _) = key.scale_degree_letter_and_accidental(6)?;
        let flat_six_pc = (key.tonic_pitch_class() + 8) % 12;
        let bass = spell_pitch_for_target_pc(letter_6, flat_six_pc, 2)?;
        let fig_str = match symbol.quality {
            ChordQuality::ItalianAugmentedSixth => "6+",
            ChordQuality::FrenchAugmentedSixth => "6+/4/3",
            _ => "6+/5/3",
        };
        let normalized = parse_figured_bass(fig_str)?;
        return Ok((bass, normalized));
    }

    let (root_letter, root_pc) = match symbol.secondary {
        SecondaryFunction::OfDegree(target_deg) => {
            let (target_letter, target_acc) = key.scale_degree_letter_and_accidental(target_deg)?;
            let target_pc =
                (target_letter.natural_pitch_class() + target_acc.semitones()).rem_euclid(12) as u8;
            if symbol.degree == 5 {
                let r_letter = LetterName::from_index(target_letter.index() + 4);
                (r_letter, (target_pc + 7) % 12)
            } else {
                let r_letter = LetterName::from_index(target_letter.index() + 6);
                (r_letter, (target_pc + 11) % 12)
            }
        }
        SecondaryFunction::None => {
            let (deg_letter, deg_acc) = key.scale_degree_letter_and_accidental(symbol.degree)?;
            if symbol.is_neapolitan {
                (deg_letter, (key.tonic_pitch_class() + 1) % 12)
            } else if key.mode == KeyMode::Minor
                && symbol.degree == 7
                && matches!(
                    symbol.quality,
                    ChordQuality::Diminished | ChordQuality::DiminishedSeventh
                )
            {
                (deg_letter, (key.tonic_pitch_class() + 11) % 12)
            } else {
                let pc = (deg_letter.natural_pitch_class()
                    + deg_acc.semitones()
                    + symbol.root_alteration.semitones())
                .rem_euclid(12) as u8;
                (deg_letter, pc)
            }
        }
    };

    let chord_intervals: Vec<(usize, u8)> = match symbol.quality {
        ChordQuality::Major => vec![(0, 0), (2, 4), (4, 7)],
        ChordQuality::Minor => vec![(0, 0), (2, 3), (4, 7)],
        ChordQuality::Diminished => vec![(0, 0), (2, 3), (4, 6)],
        ChordQuality::Augmented => vec![(0, 0), (2, 4), (4, 8)],
        ChordQuality::MajorSeventh => vec![(0, 0), (2, 4), (4, 7), (6, 11)],
        ChordQuality::DominantSeventh => vec![(0, 0), (2, 4), (4, 7), (6, 10)],
        ChordQuality::MinorSeventh => vec![(0, 0), (2, 3), (4, 7), (6, 10)],
        ChordQuality::HalfDiminishedSeventh => vec![(0, 0), (2, 3), (4, 6), (6, 10)],
        ChordQuality::DiminishedSeventh => vec![(0, 0), (2, 3), (4, 6), (6, 9)],
        _ => vec![(0, 0), (2, 4), (4, 7)],
    };

    let bass_idx = match symbol.inversion {
        ChordInversion::RootPosition => 0,
        ChordInversion::FirstInversion => 1,
        ChordInversion::SecondInversion => 2,
        ChordInversion::ThirdInversion => {
            if chord_intervals.len() >= 4 {
                3
            } else {
                0
            }
        }
    };

    let (bass_step_off, bass_semi_off) = chord_intervals[bass_idx];
    let bass_letter = LetterName::from_index(root_letter.index() + bass_step_off);
    let bass_pc = (root_pc + bass_semi_off) % 12;
    let mut bass = spell_pitch_for_target_pc(bass_letter, bass_pc, 3)?;
    if bass.midi > 55 {
        bass = spell_pitch_for_target_pc(bass_letter, bass_pc, 2)?;
    }

    let mut entries = Vec::new();
    for (idx, &(step_off, semi_off)) in chord_intervals.iter().enumerate() {
        if idx == bass_idx {
            continue;
        }
        let iv_step = ((step_off + 7 - bass_step_off) % 7) as u8 + 1;
        let target_letter = LetterName::from_index(root_letter.index() + step_off);
        let target_pc = (root_pc + semi_off) % 12;
        let spelled = spell_pitch_for_target_pc(target_letter, target_pc, 4)?;
        let key_acc = key.accidental_for_letter(target_letter);
        let fig_acc = accidental_diff_to_figure(key_acc, spelled.accidental);
        entries.push(FigureEntry {
            interval: iv_step,
            accidental: fig_acc,
            implicit: false,
        });
    }
    entries.sort_by(|a, b| b.interval.cmp(&a.interval));

    let raw_parts: Vec<String> = entries
        .iter()
        .map(|e| match e.accidental.display_glyph() {
            Some(g) => format!("{}{}", g, e.interval),
            None => e.interval.to_string(),
        })
        .collect();

    Ok((
        bass,
        NormalizedFiguredBass {
            raw_symbol: raw_parts.join("/"),
            entries,
            suspensions: Vec::new(),
            has_extender: false,
        },
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RomanNumeralTypographyMetrics {
    pub base_x: f64,
    pub base_y: f64,
    pub superscript_offsets: Vec<(f64, f64, String)>,
    pub total_width: f64,
}

pub fn compute_roman_numeral_typography(
    symbol: &RomanNumeralSymbol,
    font_size: f64,
    origin_x: f64,
    origin_y: f64,
) -> Result<RomanNumeralTypographyMetrics, FiguredBassError> {
    if !font_size.is_finite() || font_size <= 0.0 {
        return Err(FiguredBassError::InvalidLayoutMetric(String::from(
            "罗马数字字号必须为有限正数",
        )));
    }
    if !origin_x.is_finite() || !origin_y.is_finite() {
        return Err(FiguredBassError::InvalidLayoutMetric(String::from(
            "罗马数字排版原点坐标必须为有限数值",
        )));
    }

    let base_width = (symbol.base_numeral.chars().count() as f64) * font_size * 0.62;
    let fig_size = font_size * 0.58;
    let fig_x = origin_x + base_width + font_size * 0.08;
    let mut superscript_offsets = Vec::with_capacity(symbol.superscript_figures.len());
    for (idx, fig) in symbol.superscript_figures.iter().enumerate() {
        let y_shift = -font_size * 0.35 + (idx as f64) * fig_size * 0.95;
        superscript_offsets.push((fig_x, origin_y + y_shift, fig.clone()));
    }
    let fig_width = if symbol.superscript_figures.is_empty() {
        0.0
    } else {
        fig_size * 0.65 + font_size * 0.08
    };
    let secondary_width = match &symbol.secondary_target {
        Some(target) => (target.chars().count() as f64 + 1.0) * font_size * 0.56,
        None => 0.0,
    };
    let total_width = base_width + fig_width + secondary_width;

    Ok(RomanNumeralTypographyMetrics {
        base_x: origin_x,
        base_y: origin_y,
        superscript_offsets,
        total_width,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoicePart {
    Soprano,
    Alto,
    Tenor,
    Bass,
}

impl VoicePart {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Soprano => "女高音",
            Self::Alto => "女低音",
            Self::Tenor => "男高音",
            Self::Bass => "男低音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SatbVoicing {
    pub soprano: u8,
    pub alto: u8,
    pub tenor: u8,
    pub bass: u8,
}

impl SatbVoicing {
    pub fn pitch_of(self, part: VoicePart) -> u8 {
        match part {
            VoicePart::Soprano => self.soprano,
            VoicePart::Alto => self.alto,
            VoicePart::Tenor => self.tenor,
            VoicePart::Bass => self.bass,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CounterpointViolationKind {
    ParallelFifths {
        lower: VoicePart,
        upper: VoicePart,
    },
    ParallelOctaves {
        lower: VoicePart,
        upper: VoicePart,
    },
    HiddenFifths,
    HiddenOctaves,
    VoiceCrossing {
        lower: VoicePart,
        upper: VoicePart,
    },
    VoiceSpacingExceeded {
        lower: VoicePart,
        upper: VoicePart,
        semitones: u8,
    },
    AugmentedSecondLeap {
        voice: VoicePart,
    },
    UnresolvedLeadingTone {
        voice: VoicePart,
    },
    UnresolvedChordalSeventh {
        voice: VoicePart,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CounterpointViolation {
    pub step_index: usize,
    pub kind: CounterpointViolationKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingAuditReport {
    pub violations: Vec<CounterpointViolation>,
    pub total_voice_movement: u32,
    pub is_clean: bool,
}

fn find_chordal_seventh_pc(key: &KeySignature, chord: &RealizedChordPitchSet) -> Option<u8> {
    let pcs = chord.all_pitch_classes();
    let (root_pc, quality) = match_chord_root_and_quality(key, chord.bass.pitch_class(), &pcs)?;
    match quality {
        ChordQuality::MajorSeventh => Some((root_pc + 11) % 12),
        ChordQuality::DominantSeventh
        | ChordQuality::MinorSeventh
        | ChordQuality::HalfDiminishedSeventh => Some((root_pc + 10) % 12),
        ChordQuality::DiminishedSeventh => Some((root_pc + 9) % 12),
        _ => None,
    }
}

fn check_static_voicing_violations(
    step_index: usize,
    voicing: SatbVoicing,
) -> Vec<CounterpointViolation> {
    let mut out = Vec::new();
    let pairs = [
        (VoicePart::Bass, VoicePart::Tenor, MAX_TENOR_BASS_GAP),
        (VoicePart::Tenor, VoicePart::Alto, MAX_UPPER_ADJACENT_GAP),
        (VoicePart::Alto, VoicePart::Soprano, MAX_UPPER_ADJACENT_GAP),
    ];
    for (lower, upper, max_gap) in pairs {
        let lp = voicing.pitch_of(lower);
        let up = voicing.pitch_of(upper);
        if lp > up {
            out.push(CounterpointViolation {
                step_index,
                kind: CounterpointViolationKind::VoiceCrossing { lower, upper },
                message: format!(
                    "第 {} 步出现声部交叉：{}高于{}",
                    step_index + 1,
                    lower.chinese_name(),
                    upper.chinese_name()
                ),
            });
        } else if up - lp > max_gap {
            let semitones = up - lp;
            out.push(CounterpointViolation {
                step_index,
                kind: CounterpointViolationKind::VoiceSpacingExceeded {
                    lower,
                    upper,
                    semitones,
                },
                message: format!(
                    "第 {} 步相邻声部间距超限：{}与{}相距 {} 半音",
                    step_index + 1,
                    lower.chinese_name(),
                    upper.chinese_name(),
                    semitones
                ),
            });
        }
    }
    out
}

fn check_transition_violations(
    key: &KeySignature,
    step_index: usize,
    prev_chord: &RealizedChordPitchSet,
    curr_chord: &RealizedChordPitchSet,
    prev: SatbVoicing,
    curr: SatbVoicing,
) -> Vec<CounterpointViolation> {
    let mut out = Vec::new();

    let voice_pairs = [
        (VoicePart::Bass, VoicePart::Tenor),
        (VoicePart::Bass, VoicePart::Alto),
        (VoicePart::Bass, VoicePart::Soprano),
        (VoicePart::Tenor, VoicePart::Alto),
        (VoicePart::Tenor, VoicePart::Soprano),
        (VoicePart::Alto, VoicePart::Soprano),
    ];

    for (lower, upper) in voice_pairs {
        let p_low = prev.pitch_of(lower);
        let p_high = prev.pitch_of(upper);
        let c_low = curr.pitch_of(lower);
        let c_high = curr.pitch_of(upper);

        let d_low = i32::from(c_low) - i32::from(p_low);
        let d_high = i32::from(c_high) - i32::from(p_high);

        if d_low != 0 && d_high != 0 && d_low.signum() == d_high.signum() {
            let prev_int = p_high.abs_diff(p_low);
            let curr_int = c_high.abs_diff(c_low);
            if prev_int > 0 && curr_int > 0 && prev_int % 12 == 7 && curr_int % 12 == 7 {
                out.push(CounterpointViolation {
                    step_index,
                    kind: CounterpointViolationKind::ParallelFifths { lower, upper },
                    message: format!(
                        "第 {} 步出现平行五度：{}与{}",
                        step_index + 1,
                        lower.chinese_name(),
                        upper.chinese_name()
                    ),
                });
            }
            if prev_int % 12 == 0 && curr_int % 12 == 0 {
                out.push(CounterpointViolation {
                    step_index,
                    kind: CounterpointViolationKind::ParallelOctaves { lower, upper },
                    message: format!(
                        "第 {} 步出现平行八度：{}与{}",
                        step_index + 1,
                        lower.chinese_name(),
                        upper.chinese_name()
                    ),
                });
            }
        }
    }

    let d_bass = i32::from(curr.bass) - i32::from(prev.bass);
    let d_sop = i32::from(curr.soprano) - i32::from(prev.soprano);
    if d_bass != 0 && d_sop != 0 && d_bass.signum() == d_sop.signum() && d_sop.abs() > 2 {
        let prev_outer = prev.soprano.abs_diff(prev.bass);
        let curr_outer = curr.soprano.abs_diff(curr.bass);
        if curr_outer > 0 && curr_outer % 12 == 7 && prev_outer % 12 != 7 {
            out.push(CounterpointViolation {
                step_index,
                kind: CounterpointViolationKind::HiddenFifths,
                message: format!(
                    "第 {} 步外声部出现隐伏五度：女高音跳进且与男低音同向进入纯五度",
                    step_index + 1
                ),
            });
        } else if curr_outer % 12 == 0 && prev_outer % 12 != 0 {
            out.push(CounterpointViolation {
                step_index,
                kind: CounterpointViolationKind::HiddenOctaves,
                message: format!(
                    "第 {} 步外声部出现隐伏八度：女高音跳进且与男低音同向进入纯八度",
                    step_index + 1
                ),
            });
        }
    }

    let tonic_pc = key.tonic_pitch_class();
    let flat_six_pc = (tonic_pc + 8) % 12;
    let leading_tone_pc = (tonic_pc + 11) % 12;

    let all_voices = [
        VoicePart::Soprano,
        VoicePart::Alto,
        VoicePart::Tenor,
        VoicePart::Bass,
    ];
    for voice in all_voices {
        let p = prev.pitch_of(voice);
        let c = curr.pitch_of(voice);
        let diff = (i32::from(c) - i32::from(p)).abs();
        if diff == 3 {
            let p_pc = p % 12;
            let c_pc = c % 12;
            if (p_pc == flat_six_pc && c_pc == leading_tone_pc)
                || (p_pc == leading_tone_pc && c_pc == flat_six_pc)
            {
                out.push(CounterpointViolation {
                    step_index,
                    kind: CounterpointViolationKind::AugmentedSecondLeap { voice },
                    message: format!(
                        "第 {} 步{}出现增二度跳进",
                        step_index + 1,
                        voice.chinese_name()
                    ),
                });
            }
        }
    }

    let prev_pcs = prev_chord.all_pitch_classes();
    let curr_pcs = curr_chord.all_pitch_classes();
    let prev_has_leading = prev_pcs.contains(&leading_tone_pc);
    let curr_has_tonic = curr_pcs.contains(&tonic_pc);
    if prev_has_leading && curr_has_tonic {
        let is_dominant_like =
            match_chord_root_and_quality(key, prev_chord.bass.pitch_class(), &prev_pcs)
                .is_some_and(|(r, _)| r == (tonic_pc + 7) % 12 || r == leading_tone_pc);
        if is_dominant_like {
            for voice in [VoicePart::Soprano, VoicePart::Alto, VoicePart::Tenor] {
                let p = prev.pitch_of(voice);
                let c = curr.pitch_of(voice);
                if p % 12 == leading_tone_pc {
                    let step = i32::from(c) - i32::from(p);
                    let allowed_inner =
                        voice != VoicePart::Soprano && c % 12 == (tonic_pc + 7) % 12 && step == -4;
                    if step != 1 && !allowed_inner {
                        out.push(CounterpointViolation {
                            step_index,
                            kind: CounterpointViolationKind::UnresolvedLeadingTone { voice },
                            message: format!(
                                "第 {} 步{}导音未正确上行半音解决至主音",
                                step_index + 1,
                                voice.chinese_name()
                            ),
                        });
                    }
                }
            }
        }
    }

    if let Some(seventh_pc) = find_chordal_seventh_pc(key, prev_chord) {
        for voice in all_voices {
            let p = prev.pitch_of(voice);
            let c = curr.pitch_of(voice);
            if p % 12 == seventh_pc {
                let step = i32::from(c) - i32::from(p);
                if !matches!(step, -2 | -1 | 0) {
                    out.push(CounterpointViolation {
                        step_index,
                        kind: CounterpointViolationKind::UnresolvedChordalSeventh { voice },
                        message: format!(
                            "第 {} 步{}和弦七音未正确下行级进解决或保持共同音",
                            step_index + 1,
                            voice.chinese_name()
                        ),
                    });
                }
            }
        }
    }

    out
}

pub fn audit_satb_progression(
    key: &KeySignature,
    chords: &[RealizedChordPitchSet],
    voicings: &[SatbVoicing],
) -> VoiceLeadingAuditReport {
    let mut violations = Vec::new();
    let mut total_voice_movement = 0u32;

    for (idx, &voicing) in voicings.iter().enumerate() {
        violations.extend(check_static_voicing_violations(idx, voicing));
        if idx > 0 && idx < chords.len() {
            let prev = voicings[idx - 1];
            total_voice_movement += u32::from(voicing.soprano.abs_diff(prev.soprano))
                + u32::from(voicing.alto.abs_diff(prev.alto))
                + u32::from(voicing.tenor.abs_diff(prev.tenor))
                + u32::from(voicing.bass.abs_diff(prev.bass));
            violations.extend(check_transition_violations(
                key,
                idx,
                &chords[idx - 1],
                &chords[idx],
                prev,
                voicing,
            ));
        }
    }

    let is_clean = violations.is_empty();
    VoiceLeadingAuditReport {
        violations,
        total_voice_movement,
        is_clean,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizationConfig {
    pub strict_counterpoint: bool,
    pub preferred_soprano_center: u8,
}

impl Default for RealizationConfig {
    fn default() -> Self {
        Self {
            strict_counterpoint: true,
            preferred_soprano_center: 69,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizationResult {
    pub voicings: Vec<SatbVoicing>,
    pub roman_numerals: Vec<RomanNumeralSymbol>,
    pub audit: VoiceLeadingAuditReport,
}

fn collect_candidate_voicings(
    key: &KeySignature,
    chord: &RealizedChordPitchSet,
) -> Vec<SatbVoicing> {
    let bass = chord.bass.midi;
    let pcs = chord.all_pitch_classes();
    let leading_tone_pc = (key.tonic_pitch_class() + 11) % 12;

    let optional_fifth_pc = if pcs.len() == 4 {
        match_chord_root_and_quality(key, chord.bass.pitch_class(), &pcs).and_then(
            |(root, quality)| {
                if chord.bass.pitch_class() == root
                    && matches!(
                        quality,
                        ChordQuality::DominantSeventh
                            | ChordQuality::MajorSeventh
                            | ChordQuality::MinorSeventh
                    )
                {
                    Some((root + 7) % 12)
                } else {
                    None
                }
            },
        )
    } else {
        None
    };

    let tenor_candidates: Vec<u8> = (TENOR_MIN_MIDI..=TENOR_MAX_MIDI)
        .filter(|&m| m >= bass && m - bass <= MAX_TENOR_BASS_GAP && pcs.contains(&(m % 12)))
        .collect();
    let alto_candidates: Vec<u8> = (ALTO_MIN_MIDI..=ALTO_MAX_MIDI)
        .filter(|&m| pcs.contains(&(m % 12)))
        .collect();
    let soprano_candidates: Vec<u8> = (SOPRANO_MIN_MIDI..=SOPRANO_MAX_MIDI)
        .filter(|&m| pcs.contains(&(m % 12)))
        .collect();

    let mut out = Vec::new();
    for &t in &tenor_candidates {
        for &a in &alto_candidates {
            if a < t || a - t > MAX_UPPER_ADJACENT_GAP {
                continue;
            }
            for &s in &soprano_candidates {
                if s < a || s - a > MAX_UPPER_ADJACENT_GAP {
                    continue;
                }
                let mut present = BTreeSet::new();
                present.insert(bass % 12);
                present.insert(t % 12);
                present.insert(a % 12);
                present.insert(s % 12);

                let covers_all = pcs
                    .iter()
                    .all(|pc| present.contains(pc) || optional_fifth_pc == Some(*pc));
                if !covers_all {
                    continue;
                }

                let leading_count = [bass, t, a, s]
                    .iter()
                    .filter(|&&m| m % 12 == leading_tone_pc)
                    .count();
                if leading_count > 1 {
                    continue;
                }

                out.push(SatbVoicing {
                    soprano: s,
                    alto: a,
                    tenor: t,
                    bass,
                });
            }
        }
    }
    out.sort();
    out
}

fn initial_voicing_cost(voicing: SatbVoicing, preferred_soprano_center: u8) -> u32 {
    let sop_dist = u32::from(voicing.soprano.abs_diff(preferred_soprano_center));
    let spread_penalty = u32::from(voicing.soprano - voicing.tenor) / 4;
    sop_dist * 3 + spread_penalty
}

fn transition_cost(
    key: &KeySignature,
    step_index: usize,
    prev_chord: &RealizedChordPitchSet,
    curr_chord: &RealizedChordPitchSet,
    prev: SatbVoicing,
    curr: SatbVoicing,
    strict_counterpoint: bool,
) -> Option<u32> {
    let violations =
        check_transition_violations(key, step_index, prev_chord, curr_chord, prev, curr);
    if strict_counterpoint && !violations.is_empty() {
        return None;
    }

    let ds = u32::from(curr.soprano.abs_diff(prev.soprano));
    let da = u32::from(curr.alto.abs_diff(prev.alto));
    let dt = u32::from(curr.tenor.abs_diff(prev.tenor));
    let movement = ds * 2 + da * 2 + dt * 2;

    let mut leap_penalty = 0u32;
    for d in [ds, da, dt] {
        if d > 4 {
            leap_penalty += (d - 4) * 5;
        }
    }

    let d_bass = i32::from(curr.bass) - i32::from(prev.bass);
    let d_sop = i32::from(curr.soprano) - i32::from(prev.soprano);
    let motion_bonus = if d_bass != 0 && d_sop != 0 && d_bass.signum() != d_sop.signum() {
        0
    } else {
        2
    };

    let violation_cost = (violations.len() as u32) * HARD_VIOLATION_PENALTY;
    Some(movement + leap_penalty + motion_bonus + violation_cost)
}

pub fn realize_satb_progression(
    key: &KeySignature,
    steps: &[(SpelledPitch, NormalizedFiguredBass)],
    config: &RealizationConfig,
) -> Result<RealizationResult, FiguredBassError> {
    if steps.is_empty() {
        return Err(FiguredBassError::EmptyProgression);
    }

    let mut chords = Vec::with_capacity(steps.len());
    let mut roman_numerals = Vec::with_capacity(steps.len());
    let mut candidates: Vec<Vec<SatbVoicing>> = Vec::with_capacity(steps.len());

    for (idx, (bass, figured)) in steps.iter().enumerate() {
        let chord = realize_figured_bass_pitches(key, bass, figured)?;
        let roman = analyze_roman_numeral(key, &chord)?;
        let cands = collect_candidate_voicings(key, &chord);
        if cands.is_empty() {
            return Err(FiguredBassError::VoiceRangeUnsatisfiable { step_index: idx });
        }
        chords.push(chord);
        roman_numerals.push(roman);
        candidates.push(cands);
    }

    let n = steps.len();
    let mut dp_cost: Vec<Vec<Option<u32>>> = Vec::with_capacity(n);
    let mut dp_prev: Vec<Vec<Option<usize>>> = Vec::with_capacity(n);

    let first_costs: Vec<Option<u32>> = candidates[0]
        .iter()
        .map(|&v| Some(initial_voicing_cost(v, config.preferred_soprano_center)))
        .collect();
    let first_prev: Vec<Option<usize>> = vec![None; candidates[0].len()];
    dp_cost.push(first_costs);
    dp_prev.push(first_prev);

    for step_idx in 1..n {
        let cur_len = candidates[step_idx].len();
        let mut step_costs = vec![None; cur_len];
        let mut step_prev = vec![None; cur_len];
        let mut any_reachable = false;

        for (ci, &curr_v) in candidates[step_idx].iter().enumerate() {
            let mut best: Option<(u32, usize)> = None;
            for (pi, &prev_v) in candidates[step_idx - 1].iter().enumerate() {
                let prev_total = match dp_cost[step_idx - 1][pi] {
                    Some(c) => c,
                    None => continue,
                };
                let edge = match transition_cost(
                    key,
                    step_idx,
                    &chords[step_idx - 1],
                    &chords[step_idx],
                    prev_v,
                    curr_v,
                    config.strict_counterpoint,
                ) {
                    Some(e) => e,
                    None => continue,
                };
                let cand_total = prev_total.saturating_add(edge);
                let is_better = match best {
                    None => true,
                    Some((b_cost, _)) => cand_total < b_cost,
                };
                if is_better {
                    best = Some((cand_total, pi));
                }
            }
            if let Some((b_cost, b_pi)) = best {
                step_costs[ci] = Some(b_cost);
                step_prev[ci] = Some(b_pi);
                any_reachable = true;
            }
        }

        if !any_reachable {
            return Err(FiguredBassError::CounterpointViolationUnavoidable {
                step_index: step_idx,
                reason: String::from("所有候选声部排列均触发平行五八度或对位解决违规"),
            });
        }
        dp_cost.push(step_costs);
        dp_prev.push(step_prev);
    }

    let mut best_last: Option<(u32, usize)> = None;
    for (ci, &cost_opt) in dp_cost[n - 1].iter().enumerate() {
        if let Some(c) = cost_opt {
            let is_better = match best_last {
                None => true,
                Some((b_cost, _)) => c < b_cost,
            };
            if is_better {
                best_last = Some((c, ci));
            }
        }
    }

    let mut chosen_idx = match best_last {
        Some((_, idx)) => idx,
        None => {
            return Err(FiguredBassError::VoiceRangeUnsatisfiable { step_index: n - 1 });
        }
    };

    let mut voicings = vec![
        SatbVoicing {
            soprano: 0,
            alto: 0,
            tenor: 0,
            bass: 0,
        };
        n
    ];
    for step_idx in (0..n).rev() {
        voicings[step_idx] = candidates[step_idx][chosen_idx];
        if step_idx > 0 {
            chosen_idx = match dp_prev[step_idx][chosen_idx] {
                Some(p) => p,
                None => {
                    return Err(FiguredBassError::VoiceRangeUnsatisfiable {
                        step_index: step_idx,
                    });
                }
            };
        }
    }

    let audit = audit_satb_progression(key, &chords, &voicings);
    Ok(RealizationResult {
        voicings,
        roman_numerals,
        audit,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementSide {
    BelowStaff,
    AboveStaff,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConfig {
    pub staff_space: f64,
    pub figure_font_size: f64,
    pub row_gap: f64,
    pub accidental_gap: f64,
    pub staff_clearance: f64,
    pub placement: PlacementSide,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            staff_space: 10.0,
            figure_font_size: 14.0,
            row_gap: 12.0,
            accidental_gap: 2.5,
            staff_clearance: 10.0,
            placement: PlacementSide::BelowStaff,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FigureRowPlacement {
    pub row_index: usize,
    pub digit_text: String,
    pub accidental_text: Option<String>,
    pub digit_x: f64,
    pub accidental_x: Option<f64>,
    pub baseline_y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtenderLineGeometry {
    pub start_x: f64,
    pub end_x: f64,
    pub y: f64,
    pub thickness: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassColumnLayout {
    pub column_x: f64,
    pub anchor_y: f64,
    pub rows: Vec<FigureRowPlacement>,
    pub extenders: Vec<ExtenderLineGeometry>,
    pub bounding_box: (f64, f64, f64, f64),
}

fn validate_positive_metric(val: f64, name: &str) -> Result<(), FiguredBassError> {
    if !val.is_finite() || val <= 0.0 {
        return Err(FiguredBassError::InvalidLayoutMetric(format!(
            "{}必须为有限正数",
            name
        )));
    }
    Ok(())
}

fn bass_clef_note_y(bass: &SpelledPitch, staff_space: f64) -> f64 {
    let top_line_step = 3 * 7 + LetterName::A.index() as i32;
    let delta_steps = top_line_step - bass.diatonic_step();
    (delta_steps as f64) * (staff_space * 0.5)
}

pub fn compute_figured_bass_layout(
    bass: &SpelledPitch,
    figured: &NormalizedFiguredBass,
    column_x: f64,
    next_column_x: Option<f64>,
    config: &LayoutConfig,
) -> Result<FiguredBassColumnLayout, FiguredBassError> {
    validate_positive_metric(config.staff_space, "谱线间距")?;
    validate_positive_metric(config.figure_font_size, "数字字号")?;
    validate_positive_metric(config.row_gap, "数字行距")?;
    validate_positive_metric(config.accidental_gap, "变音号间距")?;
    validate_positive_metric(config.staff_clearance, "谱表安全净距")?;
    if !column_x.is_finite() {
        return Err(FiguredBassError::InvalidLayoutMetric(String::from(
            "列水平坐标必须为有限数值",
        )));
    }
    if let Some(nx) = next_column_x {
        if !nx.is_finite() || nx <= column_x {
            return Err(FiguredBassError::InvalidLayoutMetric(String::from(
                "下一列水平坐标必须严格大于当前列坐标",
            )));
        }
    }

    let staff_top_y = 0.0_f64;
    let staff_bottom_y = 4.0 * config.staff_space;
    let note_y = bass_clef_note_y(bass, config.staff_space);
    let notehead_half_h = config.staff_space * 0.55;

    let mut display_rows: Vec<(String, Option<String>)> = Vec::new();
    for entry in &figured.entries {
        if entry.implicit && entry.accidental == FigureAccidental::None {
            continue;
        }
        let digit = if entry.interval == 3
            && !entry.implicit
            && entry.accidental != FigureAccidental::None
            && figured.entries.iter().filter(|e| !e.implicit).count() == 1
        {
            String::new()
        } else {
            entry.interval.to_string()
        };
        let acc = entry.accidental.display_glyph().map(String::from);
        display_rows.push((digit, acc));
    }
    for susp in &figured.suspensions {
        let left_acc = match susp.from_accidental.display_glyph() {
            Some(g) => g,
            None => "",
        };
        let right_acc = match susp.to_accidental.display_glyph() {
            Some(g) => g,
            None => "",
        };
        let text = format!(
            "{}{}-{}{}",
            left_acc, susp.from_interval, right_acc, susp.to_interval
        );
        display_rows.push((text, None));
    }

    let mut max_acc_width = 0.0f64;
    for (_, acc_opt) in &display_rows {
        if let Some(acc) = acc_opt {
            let w = (acc.chars().count() as f64) * config.figure_font_size * 0.52;
            if w > max_acc_width {
                max_acc_width = w;
            }
        }
    }

    let row_count = display_rows.len();
    let total_stack_height = if row_count == 0 {
        0.0
    } else {
        (row_count as f64 - 1.0) * config.row_gap + config.figure_font_size
    };

    let anchor_y = match config.placement {
        PlacementSide::BelowStaff => {
            let lowest_obstacle = staff_bottom_y.max(note_y + notehead_half_h);
            lowest_obstacle + config.staff_clearance + config.figure_font_size
        }
        PlacementSide::AboveStaff => {
            let highest_obstacle = staff_top_y.min(note_y - notehead_half_h);
            highest_obstacle - config.staff_clearance - total_stack_height + config.figure_font_size
        }
    };

    let shared_acc_x = if max_acc_width > 0.0 {
        Some(column_x - max_acc_width - config.accidental_gap)
    } else {
        None
    };

    let mut rows = Vec::with_capacity(row_count);
    let mut min_x = column_x;
    let mut max_x = column_x;
    let mut min_y = anchor_y - config.figure_font_size;
    let mut max_y = anchor_y;

    for (idx, (digit_text, accidental_text)) in display_rows.into_iter().enumerate() {
        let baseline_y = anchor_y + (idx as f64) * config.row_gap;
        let digit_w = (digit_text.chars().count() as f64) * config.figure_font_size * 0.62;
        let acc_x = if accidental_text.is_some() {
            shared_acc_x
        } else {
            None
        };
        let row_left = match acc_x {
            Some(x) => x,
            None => column_x,
        };
        let row_right = column_x + digit_w.max(config.figure_font_size * 0.5);
        if row_left < min_x {
            min_x = row_left;
        }
        if row_right > max_x {
            max_x = row_right;
        }
        if baseline_y - config.figure_font_size < min_y {
            min_y = baseline_y - config.figure_font_size;
        }
        if baseline_y > max_y {
            max_y = baseline_y;
        }
        rows.push(FigureRowPlacement {
            row_index: idx,
            digit_text,
            accidental_text,
            digit_x: column_x,
            accidental_x: acc_x,
            baseline_y,
            width: row_right - row_left,
            height: config.figure_font_size,
        });
    }

    let mut extenders = Vec::new();
    if figured.has_extender {
        if let Some(nx) = next_column_x {
            let start_x = max_x + config.accidental_gap;
            let end_x = (nx - config.staff_space * 0.6).max(start_x + config.staff_space * 0.4);
            let ext_y = rows
                .last()
                .map_or(anchor_y, |r| r.baseline_y - config.figure_font_size * 0.15);
            if end_x > max_x {
                max_x = end_x;
            }
            extenders.push(ExtenderLineGeometry {
                start_x,
                end_x,
                y: ext_y,
                thickness: config.staff_space * 0.12,
            });
        }
    }

    Ok(FiguredBassColumnLayout {
        column_x,
        anchor_y,
        rows,
        extenders,
        bounding_box: (min_x, min_y, max_x, max_y),
    })
}

#[cfg(test)]
mod tests;
