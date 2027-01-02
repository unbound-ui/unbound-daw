use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarmonyError {
    InvalidKeySignature { fifths: i8 },
    InvalidAccidentalShift,
    InvalidMidiNote { midi: u8 },
    InvalidFiguredBass { detail: String },
    EmptyChordInput,
    UnrecognizedHarmony,
    EmptyProgression,
}

impl HarmonyError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidKeySignature { fifths } => {
                format!("非法调号升降号数量：{}，合法范围为 -7 至 7", fifths)
            }
            Self::InvalidAccidentalShift => String::from("变音记号偏移超出重降与重升允许范围"),
            Self::InvalidMidiNote { midi } => {
                format!("非法音高编号：{}，合法范围为 0 至 127", midi)
            }
            Self::InvalidFiguredBass { detail } => {
                format!("非法数字低音标记：{}", detail)
            }
            Self::EmptyChordInput => String::from("和弦音集合为空，无法执行罗马数字功能分析"),
            Self::UnrecognizedHarmony => String::from("无法将该音高集合识别为标准功能或变化和弦"),
            Self::EmptyProgression => String::from("四部和声进行为空，无法执行声部排列校验"),
        }
    }
}

impl fmt::Display for HarmonyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for HarmonyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    pub fn index(self) -> u8 {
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

    pub fn from_index(index: u8) -> Self {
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

    pub fn natural_semitone(self) -> u8 {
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

    pub fn name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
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
    pub fn semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitones(delta: i8) -> Result<Self, HarmonyError> {
        match delta {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            _ => Err(HarmonyError::InvalidAccidentalShift),
        }
    }

    pub fn shift(self, delta: i8) -> Result<Self, HarmonyError> {
        Self::from_semitones(self.semitones() + delta)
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: PitchLetter,
    pub accidental: Accidental,
}

impl SpelledPitch {
    pub fn new(letter: PitchLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    pub fn pitch_class(self) -> u8 {
        let raw = self.letter.natural_semitone() as i8 + self.accidental.semitones();
        raw.rem_euclid(12) as u8
    }

    pub fn label(self) -> String {
        format!("{}{}", self.letter.name(), self.accidental.symbol())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinorAscending,
    MelodicMinorDescending,
}

impl KeyMode {
    pub fn is_minor(self) -> bool {
        !matches!(self, Self::Major)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

const SHARP_ORDER: [PitchLetter; 7] = [
    PitchLetter::F,
    PitchLetter::C,
    PitchLetter::G,
    PitchLetter::D,
    PitchLetter::A,
    PitchLetter::E,
    PitchLetter::B,
];

const FLAT_ORDER: [PitchLetter; 7] = [
    PitchLetter::B,
    PitchLetter::E,
    PitchLetter::A,
    PitchLetter::D,
    PitchLetter::G,
    PitchLetter::C,
    PitchLetter::F,
];

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, HarmonyError> {
        if !(-7..=7).contains(&fifths) {
            return Err(HarmonyError::InvalidKeySignature { fifths });
        }
        Ok(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn accidentals(self) -> BTreeMap<PitchLetter, Accidental> {
        let mut map = BTreeMap::new();
        for idx in 0..7 {
            map.insert(PitchLetter::from_index(idx), Accidental::Natural);
        }
        if self.fifths > 0 {
            for letter in SHARP_ORDER.iter().take(self.fifths as usize) {
                map.insert(*letter, Accidental::Sharp);
            }
        } else if self.fifths < 0 {
            for letter in FLAT_ORDER.iter().take((-self.fifths) as usize) {
                map.insert(*letter, Accidental::Flat);
            }
        }
        map
    }

    pub fn tonic(self) -> SpelledPitch {
        let major_letter = match self.fifths {
            -7 => PitchLetter::C,
            -6 => PitchLetter::G,
            -5 => PitchLetter::D,
            -4 => PitchLetter::A,
            -3 => PitchLetter::E,
            -2 => PitchLetter::B,
            -1 => PitchLetter::F,
            0 => PitchLetter::C,
            1 => PitchLetter::G,
            2 => PitchLetter::D,
            3 => PitchLetter::A,
            4 => PitchLetter::E,
            5 => PitchLetter::B,
            6 => PitchLetter::F,
            _ => PitchLetter::C,
        };
        let target_letter = if self.mode.is_minor() {
            PitchLetter::from_index(major_letter.index() + 5)
        } else {
            major_letter
        };
        let accidental = self
            .accidentals()
            .get(&target_letter)
            .copied()
            .map_or(Accidental::Natural, |v| v);
        SpelledPitch::new(target_letter, accidental)
    }

    pub fn derive_scale(self) -> Result<[SpelledPitch; 7], HarmonyError> {
        let tonic = self.tonic();
        let acc_map = self.accidentals();
        let mut scale = [tonic; 7];
        for step in 0..7u8 {
            let letter = PitchLetter::from_index(tonic.letter.index() + step);
            let acc = acc_map
                .get(&letter)
                .copied()
                .map_or(Accidental::Natural, |v| v);
            scale[step as usize] = SpelledPitch::new(letter, acc);
        }
        match self.mode {
            KeyMode::Major | KeyMode::NaturalMinor | KeyMode::MelodicMinorDescending => {}
            KeyMode::HarmonicMinor => {
                let raised = scale[6].accidental.shift(1)?;
                scale[6] = SpelledPitch::new(scale[6].letter, raised);
            }
            KeyMode::MelodicMinorAscending => {
                let raised_sixth = scale[5].accidental.shift(1)?;
                let raised_seventh = scale[6].accidental.shift(1)?;
                scale[5] = SpelledPitch::new(scale[5].letter, raised_sixth);
                scale[6] = SpelledPitch::new(scale[6].letter, raised_seventh);
            }
        }
        Ok(scale)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordInversion {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FigureAlteration {
    None,
    Sharp,
    Flat,
    Natural,
    Raised,
    Lowered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FiguredInterval {
    pub interval: u8,
    pub alteration: FigureAlteration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiguredBassSymbol {
    pub raw: String,
    pub inversion: ChordInversion,
    pub intervals: Vec<FiguredInterval>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedChord {
    pub bass: SpelledPitch,
    pub pitches: Vec<SpelledPitch>,
    pub pitch_classes: BTreeSet<u8>,
    pub inversion: ChordInversion,
}

fn parse_alteration_char(ch: char) -> Option<FigureAlteration> {
    match ch {
        '#' => Some(FigureAlteration::Sharp),
        'b' => Some(FigureAlteration::Flat),
        'n' | '♮' => Some(FigureAlteration::Natural),
        '+' => Some(FigureAlteration::Raised),
        '-' => Some(FigureAlteration::Lowered),
        _ => None,
    }
}

fn parse_single_figure_token(token: &str) -> Result<FiguredInterval, HarmonyError> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(HarmonyError::InvalidFiguredBass {
            detail: String::from("存在空白的数字低音分段"),
        });
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() == 1 {
        if let Some(alt) = parse_alteration_char(chars[0]) {
            return Ok(FiguredInterval {
                interval: 3,
                alteration: alt,
            });
        }
    }
    let mut alteration = FigureAlteration::None;
    let mut digits = String::new();
    for ch in chars {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if let Some(alt) = parse_alteration_char(ch) {
            if alteration != FigureAlteration::None {
                return Err(HarmonyError::InvalidFiguredBass {
                    detail: format!("分段 {} 包含重复变音记号", trimmed),
                });
            }
            alteration = alt;
        } else {
            return Err(HarmonyError::InvalidFiguredBass {
                detail: format!("分段 {} 包含无法识别字符 {}", trimmed, ch),
            });
        }
    }
    if digits.is_empty() {
        return Err(HarmonyError::InvalidFiguredBass {
            detail: format!("分段 {} 缺少音程数字", trimmed),
        });
    }
    let Ok(interval) = digits.parse::<u8>() else {
        return Err(HarmonyError::InvalidFiguredBass {
            detail: format!("音程数字 {} 超出有效范围", digits),
        });
    };
    if !(2..=9).contains(&interval) {
        return Err(HarmonyError::InvalidFiguredBass {
            detail: format!("音程数字 {} 不在 2 至 9 合法范围内", interval),
        });
    }
    Ok(FiguredInterval {
        interval,
        alteration,
    })
}

pub fn parse_figured_bass(input: &str) -> Result<FiguredBassSymbol, HarmonyError> {
    let trimmed = input.trim();
    let mut explicit: BTreeMap<u8, FigureAlteration> = BTreeMap::new();
    if !trimmed.is_empty() {
        for part in trimmed.split('/') {
            let parsed = parse_single_figure_token(part)?;
            explicit.insert(parsed.interval, parsed.alteration);
        }
    }
    let keys: BTreeSet<u8> = explicit.keys().copied().collect();
    let (template, inversion): (Vec<u8>, ChordInversion) = if keys.is_empty()
        || keys == BTreeSet::from([3])
        || keys == BTreeSet::from([5])
        || keys == BTreeSet::from([3, 5])
    {
        (vec![3, 5], ChordInversion::RootPosition)
    } else if keys == BTreeSet::from([6]) || keys == BTreeSet::from([3, 6]) {
        (vec![3, 6], ChordInversion::FirstInversion)
    } else if keys == BTreeSet::from([4, 6]) {
        (vec![4, 6], ChordInversion::SecondInversion)
    } else if keys == BTreeSet::from([7])
        || keys == BTreeSet::from([3, 7])
        || keys == BTreeSet::from([5, 7])
        || keys == BTreeSet::from([3, 5, 7])
    {
        (vec![3, 5, 7], ChordInversion::RootPosition)
    } else if keys == BTreeSet::from([5, 6]) || keys == BTreeSet::from([3, 5, 6]) {
        (vec![3, 5, 6], ChordInversion::FirstInversion)
    } else if keys == BTreeSet::from([3, 4]) || keys == BTreeSet::from([3, 4, 6]) {
        (vec![3, 4, 6], ChordInversion::SecondInversion)
    } else if keys == BTreeSet::from([2])
        || keys == BTreeSet::from([2, 4])
        || keys == BTreeSet::from([2, 4, 6])
    {
        (vec![2, 4, 6], ChordInversion::ThirdInversion)
    } else {
        (keys.iter().copied().collect(), ChordInversion::RootPosition)
    };
    let mut intervals = Vec::new();
    for num in template {
        let alteration = explicit
            .get(&num)
            .copied()
            .map_or(FigureAlteration::None, |v| v);
        intervals.push(FiguredInterval {
            interval: num,
            alteration,
        });
    }
    Ok(FiguredBassSymbol {
        raw: trimmed.to_string(),
        inversion,
        intervals,
    })
}

pub fn realize_figured_bass(
    key: &KeySignature,
    bass: SpelledPitch,
    figure: &FiguredBassSymbol,
) -> Result<RealizedChord, HarmonyError> {
    let acc_map = key.accidentals();
    let mut pitches = Vec::with_capacity(figure.intervals.len() + 1);
    let mut pitch_classes = BTreeSet::new();
    pitches.push(bass);
    pitch_classes.insert(bass.pitch_class());
    for item in &figure.intervals {
        let letter = PitchLetter::from_index(bass.letter.index() + (item.interval - 1));
        let default_acc = acc_map
            .get(&letter)
            .copied()
            .map_or(Accidental::Natural, |v| v);
        let acc = match item.alteration {
            FigureAlteration::None => default_acc,
            FigureAlteration::Sharp => Accidental::Sharp,
            FigureAlteration::Flat => Accidental::Flat,
            FigureAlteration::Natural => Accidental::Natural,
            FigureAlteration::Raised => default_acc.shift(1)?,
            FigureAlteration::Lowered => default_acc.shift(-1)?,
        };
        let pitch = SpelledPitch::new(letter, acc);
        pitch_classes.insert(pitch.pitch_class());
        pitches.push(pitch);
    }
    Ok(RealizedChord {
        bass,
        pitches,
        pitch_classes,
        inversion: figure.inversion,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    DominantSeventh,
    MajorSeventh,
    MinorSeventh,
    HalfDiminishedSeventh,
    DiminishedSeventh,
    ItalianAugmentedSixth,
    FrenchAugmentedSixth,
    GermanAugmentedSixth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HarmonicFunction {
    Tonic,
    Subdominant,
    Dominant,
    SecondaryDominant,
    PredominantChromatic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomanNumeralAnalysis {
    pub symbol: String,
    pub degree: u8,
    pub target_degree: Option<u8>,
    pub quality: ChordQuality,
    pub inversion: ChordInversion,
    pub function: HarmonicFunction,
    pub root_pitch_class: u8,
}

fn diatonic_semitone_offsets(is_minor: bool) -> [u8; 7] {
    if is_minor {
        [0, 2, 3, 5, 7, 8, 10]
    } else {
        [0, 2, 4, 5, 7, 9, 11]
    }
}

fn degree_numeral(degree: u8, uppercase: bool) -> &'static str {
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

fn inversion_figure_suffix(quality: ChordQuality, inversion: ChordInversion) -> &'static str {
    let is_seventh = matches!(
        quality,
        ChordQuality::DominantSeventh
            | ChordQuality::MajorSeventh
            | ChordQuality::MinorSeventh
            | ChordQuality::HalfDiminishedSeventh
            | ChordQuality::DiminishedSeventh
    );
    match (is_seventh, inversion) {
        (false, ChordInversion::RootPosition) => "",
        (false, ChordInversion::FirstInversion) => "6",
        (false, ChordInversion::SecondInversion) => "6/4",
        (false, ChordInversion::ThirdInversion) => "",
        (true, ChordInversion::RootPosition) => "7",
        (true, ChordInversion::FirstInversion) => "6/5",
        (true, ChordInversion::SecondInversion) => "4/3",
        (true, ChordInversion::ThirdInversion) => "4/2",
    }
}

fn format_roman_base(degree: u8, quality: ChordQuality, inversion: ChordInversion) -> String {
    let uppercase = matches!(
        quality,
        ChordQuality::Major
            | ChordQuality::Augmented
            | ChordQuality::DominantSeventh
            | ChordQuality::MajorSeventh
    );
    let base = degree_numeral(degree, uppercase);
    let quality_mark = match quality {
        ChordQuality::Diminished | ChordQuality::DiminishedSeventh => "°",
        ChordQuality::HalfDiminishedSeventh => "ø",
        ChordQuality::Augmented => "+",
        _ => "",
    };
    let inv_suffix = inversion_figure_suffix(quality, inversion);
    format!("{}{}{}", base, quality_mark, inv_suffix)
}

fn detect_root_and_quality(
    pcs: &BTreeSet<u8>,
    tonic_pc: u8,
    is_minor: bool,
) -> Option<(u8, ChordQuality)> {
    let offsets = diatonic_semitone_offsets(is_minor);
    let mut dim7_candidates = Vec::new();
    for &root in pcs {
        let intervals: BTreeSet<u8> = pcs.iter().map(|&pc| (pc + 12 - root) % 12).collect();
        if intervals == BTreeSet::from([0, 4, 7]) {
            return Some((root, ChordQuality::Major));
        }
        if intervals == BTreeSet::from([0, 3, 7]) {
            return Some((root, ChordQuality::Minor));
        }
        if intervals == BTreeSet::from([0, 3, 6]) {
            return Some((root, ChordQuality::Diminished));
        }
        if intervals == BTreeSet::from([0, 4, 8]) {
            return Some((root, ChordQuality::Augmented));
        }
        if intervals == BTreeSet::from([0, 4, 7, 10]) {
            return Some((root, ChordQuality::DominantSeventh));
        }
        if intervals == BTreeSet::from([0, 4, 7, 11]) {
            return Some((root, ChordQuality::MajorSeventh));
        }
        if intervals == BTreeSet::from([0, 3, 7, 10]) {
            return Some((root, ChordQuality::MinorSeventh));
        }
        if intervals == BTreeSet::from([0, 3, 6, 10]) {
            return Some((root, ChordQuality::HalfDiminishedSeventh));
        }
        if intervals == BTreeSet::from([0, 3, 6, 9]) {
            dim7_candidates.push(root);
        }
    }
    if !dim7_candidates.is_empty() {
        for &cand in &dim7_candidates {
            if (cand + 1) % 12 == tonic_pc {
                return Some((cand, ChordQuality::DiminishedSeventh));
            }
        }
        for &cand in &dim7_candidates {
            let resolved_rel = (cand + 1 + 12 - tonic_pc) % 12;
            if offsets.iter().skip(1).any(|&o| o == resolved_rel) {
                return Some((cand, ChordQuality::DiminishedSeventh));
            }
        }
        return Some((dim7_candidates[0], ChordQuality::DiminishedSeventh));
    }
    None
}

fn determine_inversion(root_pc: u8, bass_pc: u8) -> ChordInversion {
    match (bass_pc + 12 - root_pc) % 12 {
        0 => ChordInversion::RootPosition,
        3 | 4 => ChordInversion::FirstInversion,
        6 | 7 | 8 => ChordInversion::SecondInversion,
        _ => ChordInversion::ThirdInversion,
    }
}

fn is_diatonic_functional_match(is_minor: bool, degree: u8, quality: ChordQuality) -> bool {
    if !is_minor {
        matches!(
            (degree, quality),
            (1, ChordQuality::Major | ChordQuality::MajorSeventh)
                | (2, ChordQuality::Minor | ChordQuality::MinorSeventh)
                | (3, ChordQuality::Minor | ChordQuality::MinorSeventh)
                | (4, ChordQuality::Major | ChordQuality::MajorSeventh)
                | (5, ChordQuality::Major | ChordQuality::DominantSeventh)
                | (6, ChordQuality::Minor | ChordQuality::MinorSeventh)
                | (
                    7,
                    ChordQuality::Diminished | ChordQuality::HalfDiminishedSeventh
                )
        )
    } else {
        matches!(
            (degree, quality),
            (1, ChordQuality::Minor | ChordQuality::MinorSeventh)
                | (
                    2,
                    ChordQuality::Diminished | ChordQuality::HalfDiminishedSeventh
                )
                | (
                    3,
                    ChordQuality::Major | ChordQuality::MajorSeventh | ChordQuality::Augmented
                )
                | (4, ChordQuality::Minor | ChordQuality::MinorSeventh)
                | (
                    5,
                    ChordQuality::Major
                        | ChordQuality::DominantSeventh
                        | ChordQuality::Minor
                        | ChordQuality::MinorSeventh
                )
                | (6, ChordQuality::Major | ChordQuality::MajorSeventh)
                | (
                    7,
                    ChordQuality::Diminished
                        | ChordQuality::DiminishedSeventh
                        | ChordQuality::Major
                )
        )
    }
}

fn diatonic_function(degree: u8) -> HarmonicFunction {
    match degree {
        1 | 3 | 6 => HarmonicFunction::Tonic,
        2 | 4 => HarmonicFunction::Subdominant,
        _ => HarmonicFunction::Dominant,
    }
}

fn target_degree_label(is_minor: bool, degree: u8) -> &'static str {
    let uppercase = if is_minor {
        matches!(degree, 3 | 5 | 6)
    } else {
        matches!(degree, 1 | 4 | 5)
    };
    degree_numeral(degree, uppercase)
}

pub fn analyze_roman_numeral(
    key: &KeySignature,
    bass: SpelledPitch,
    pitches: &[SpelledPitch],
) -> Result<RomanNumeralAnalysis, HarmonyError> {
    if pitches.is_empty() {
        return Err(HarmonyError::EmptyChordInput);
    }
    let mut pcs = BTreeSet::new();
    let bass_pc = bass.pitch_class();
    pcs.insert(bass_pc);
    for pitch in pitches {
        pcs.insert(pitch.pitch_class());
    }
    let tonic_pc = key.tonic().pitch_class();
    let is_minor = key.mode().is_minor();
    let rel_pcs: BTreeSet<u8> = pcs.iter().map(|&pc| (pc + 12 - tonic_pc) % 12).collect();
    let rel_bass = (bass_pc + 12 - tonic_pc) % 12;

    if rel_pcs == BTreeSet::from([0, 6, 8]) {
        return Ok(RomanNumeralAnalysis {
            symbol: String::from("It+6"),
            degree: 6,
            target_degree: Some(5),
            quality: ChordQuality::ItalianAugmentedSixth,
            inversion: ChordInversion::FirstInversion,
            function: HarmonicFunction::PredominantChromatic,
            root_pitch_class: (tonic_pc + 8) % 12,
        });
    }
    if rel_pcs == BTreeSet::from([0, 2, 6, 8]) {
        return Ok(RomanNumeralAnalysis {
            symbol: String::from("Fr+6"),
            degree: 6,
            target_degree: Some(5),
            quality: ChordQuality::FrenchAugmentedSixth,
            inversion: ChordInversion::SecondInversion,
            function: HarmonicFunction::PredominantChromatic,
            root_pitch_class: (tonic_pc + 8) % 12,
        });
    }
    if rel_pcs == BTreeSet::from([0, 3, 6, 8]) {
        return Ok(RomanNumeralAnalysis {
            symbol: String::from("Ger+6"),
            degree: 6,
            target_degree: Some(5),
            quality: ChordQuality::GermanAugmentedSixth,
            inversion: ChordInversion::FirstInversion,
            function: HarmonicFunction::PredominantChromatic,
            root_pitch_class: (tonic_pc + 8) % 12,
        });
    }
    if rel_pcs == BTreeSet::from([1, 5, 8]) {
        let (inversion, symbol) = match rel_bass {
            5 => (ChordInversion::FirstInversion, String::from("N6")),
            1 => (ChordInversion::RootPosition, String::from("bII")),
            _ => (ChordInversion::SecondInversion, String::from("bII6/4")),
        };
        return Ok(RomanNumeralAnalysis {
            symbol,
            degree: 2,
            target_degree: None,
            quality: ChordQuality::Major,
            inversion,
            function: HarmonicFunction::PredominantChromatic,
            root_pitch_class: (tonic_pc + 1) % 12,
        });
    }

    let Some((root_pc, quality)) = detect_root_and_quality(&pcs, tonic_pc, is_minor) else {
        return Err(HarmonyError::UnrecognizedHarmony);
    };
    let inversion = determine_inversion(root_pc, bass_pc);
    let rel_root = (root_pc + 12 - tonic_pc) % 12;
    let offsets = diatonic_semitone_offsets(is_minor);

    let diatonic_degree = if is_minor && rel_root == 11 {
        Some(7u8)
    } else {
        offsets
            .iter()
            .position(|&off| off == rel_root)
            .map(|idx| (idx + 1) as u8)
    };

    if let Some(degree) = diatonic_degree {
        if is_diatonic_functional_match(is_minor, degree, quality) {
            let symbol = format_roman_base(degree, quality, inversion);
            return Ok(RomanNumeralAnalysis {
                symbol,
                degree,
                target_degree: None,
                quality,
                inversion,
                function: diatonic_function(degree),
                root_pitch_class: root_pc,
            });
        }
    }

    if matches!(quality, ChordQuality::Major | ChordQuality::DominantSeventh) {
        let target_rel = (rel_root + 5) % 12;
        if let Some(idx) = offsets.iter().position(|&off| off == target_rel) {
            let target_deg = (idx + 1) as u8;
            if (2..=6).contains(&target_deg) {
                let prefix = format_roman_base(5, quality, inversion);
                let target_sym = target_degree_label(is_minor, target_deg);
                return Ok(RomanNumeralAnalysis {
                    symbol: format!("{}/{}", prefix, target_sym),
                    degree: 5,
                    target_degree: Some(target_deg),
                    quality,
                    inversion,
                    function: HarmonicFunction::SecondaryDominant,
                    root_pitch_class: root_pc,
                });
            }
        }
    }

    if matches!(
        quality,
        ChordQuality::Diminished
            | ChordQuality::HalfDiminishedSeventh
            | ChordQuality::DiminishedSeventh
    ) {
        let target_rel = (rel_root + 1) % 12;
        if let Some(idx) = offsets.iter().position(|&off| off == target_rel) {
            let target_deg = (idx + 1) as u8;
            if (2..=6).contains(&target_deg) {
                let prefix = format_roman_base(7, quality, inversion);
                let target_sym = target_degree_label(is_minor, target_deg);
                return Ok(RomanNumeralAnalysis {
                    symbol: format!("{}/{}", prefix, target_sym),
                    degree: 7,
                    target_degree: Some(target_deg),
                    quality,
                    inversion,
                    function: HarmonicFunction::SecondaryDominant,
                    root_pitch_class: root_pc,
                });
            }
        }
    }

    Err(HarmonyError::UnrecognizedHarmony)
}

pub fn analyze_figured_bass_harmony(
    key: &KeySignature,
    bass: SpelledPitch,
    figure_text: &str,
) -> Result<RomanNumeralAnalysis, HarmonyError> {
    let figure = parse_figured_bass(figure_text)?;
    let realized = realize_figured_bass(key, bass, &figure)?;
    analyze_roman_numeral(key, realized.bass, &realized.pitches)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicePart {
    Soprano,
    Alto,
    Tenor,
    Bass,
}

impl VoicePart {
    pub fn midi_range(self) -> (u8, u8) {
        match self {
            Self::Soprano => (60, 81),
            Self::Alto => (53, 77),
            Self::Tenor => (48, 69),
            Self::Bass => (40, 64),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Soprano => "女高音",
            Self::Alto => "女低音",
            Self::Tenor => "男高音",
            Self::Bass => "男低音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SatbChord {
    pub soprano: u8,
    pub alto: u8,
    pub tenor: u8,
    pub bass: u8,
}

impl SatbChord {
    pub fn new(soprano: u8, alto: u8, tenor: u8, bass: u8) -> Result<Self, HarmonyError> {
        for midi in [soprano, alto, tenor, bass] {
            if midi > 127 {
                return Err(HarmonyError::InvalidMidiNote { midi });
            }
        }
        Ok(Self {
            soprano,
            alto,
            tenor,
            bass,
        })
    }

    pub fn voice_pitch(self, part: VoicePart) -> u8 {
        match part {
            VoicePart::Soprano => self.soprano,
            VoicePart::Alto => self.alto,
            VoicePart::Tenor => self.tenor,
            VoicePart::Bass => self.bass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceLeadingViolationKind {
    ParallelFifths,
    ParallelOctaves,
    ContraryFifths,
    ContraryOctaves,
    VoiceCrossing,
    VoiceOverlap,
    RangeOutOfBounds,
    ExcessiveSpacing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingViolation {
    pub chord_index: usize,
    pub voices: (VoicePart, Option<VoicePart>),
    pub kind: VoiceLeadingViolationKind,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingReport {
    pub violations: Vec<VoiceLeadingViolation>,
    pub counts_by_kind: BTreeMap<VoiceLeadingViolationKind, usize>,
}

impl VoiceLeadingReport {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
}

const ALL_VOICES: [VoicePart; 4] = [
    VoicePart::Soprano,
    VoicePart::Alto,
    VoicePart::Tenor,
    VoicePart::Bass,
];

const ADJACENT_VOICE_PAIRS: [(VoicePart, VoicePart); 3] = [
    (VoicePart::Soprano, VoicePart::Alto),
    (VoicePart::Alto, VoicePart::Tenor),
    (VoicePart::Tenor, VoicePart::Bass),
];

const ALL_VOICE_PAIRS: [(VoicePart, VoicePart); 6] = [
    (VoicePart::Soprano, VoicePart::Alto),
    (VoicePart::Soprano, VoicePart::Tenor),
    (VoicePart::Soprano, VoicePart::Bass),
    (VoicePart::Alto, VoicePart::Tenor),
    (VoicePart::Alto, VoicePart::Bass),
    (VoicePart::Tenor, VoicePart::Bass),
];

fn push_violation(
    violations: &mut Vec<VoiceLeadingViolation>,
    counts: &mut BTreeMap<VoiceLeadingViolationKind, usize>,
    violation: VoiceLeadingViolation,
) {
    let entry = counts.entry(violation.kind).or_insert(0);
    *entry += 1;
    violations.push(violation);
}

pub fn validate_satb_progression(chords: &[SatbChord]) -> Result<VoiceLeadingReport, HarmonyError> {
    if chords.is_empty() {
        return Err(HarmonyError::EmptyProgression);
    }
    let mut violations = Vec::new();
    let mut counts = BTreeMap::new();

    for (idx, chord) in chords.iter().enumerate() {
        for part in ALL_VOICES {
            let midi = chord.voice_pitch(part);
            let (low, high) = part.midi_range();
            if midi < low || midi > high {
                push_violation(
                    &mut violations,
                    &mut counts,
                    VoiceLeadingViolation {
                        chord_index: idx,
                        voices: (part, None),
                        kind: VoiceLeadingViolationKind::RangeOutOfBounds,
                        description: format!(
                            "第 {} 个和弦中{}音高 {} 超出标准音域 {} 至 {}",
                            idx + 1,
                            part.label_zh(),
                            midi,
                            low,
                            high
                        ),
                    },
                );
            }
        }

        for (upper, lower) in ADJACENT_VOICE_PAIRS {
            let up = chord.voice_pitch(upper);
            let lo = chord.voice_pitch(lower);
            if lo > up {
                push_violation(
                    &mut violations,
                    &mut counts,
                    VoiceLeadingViolation {
                        chord_index: idx,
                        voices: (upper, Some(lower)),
                        kind: VoiceLeadingViolationKind::VoiceCrossing,
                        description: format!(
                            "第 {} 个和弦发生声部交叉：{}音高 {} 高于{}音高 {}",
                            idx + 1,
                            lower.label_zh(),
                            lo,
                            upper.label_zh(),
                            up
                        ),
                    },
                );
            }
        }

        for (upper, lower) in [
            (VoicePart::Soprano, VoicePart::Alto),
            (VoicePart::Alto, VoicePart::Tenor),
        ] {
            let up = chord.voice_pitch(upper);
            let lo = chord.voice_pitch(lower);
            if up > lo && (up - lo) > 12 {
                push_violation(
                    &mut violations,
                    &mut counts,
                    VoiceLeadingViolation {
                        chord_index: idx,
                        voices: (upper, Some(lower)),
                        kind: VoiceLeadingViolationKind::ExcessiveSpacing,
                        description: format!(
                            "第 {} 个和弦中{}与{}间距 {} 半音超过八度",
                            idx + 1,
                            upper.label_zh(),
                            lower.label_zh(),
                            up - lo
                        ),
                    },
                );
            }
        }
    }

    for idx in 0..chords.len().saturating_sub(1) {
        let prev = chords[idx];
        let next = chords[idx + 1];

        for (upper, lower) in ADJACENT_VOICE_PAIRS {
            let prev_up = prev.voice_pitch(upper);
            let prev_lo = prev.voice_pitch(lower);
            let next_up = next.voice_pitch(upper);
            let next_lo = next.voice_pitch(lower);
            if next_lo > prev_up || next_up < prev_lo {
                push_violation(
                    &mut violations,
                    &mut counts,
                    VoiceLeadingViolation {
                        chord_index: idx + 1,
                        voices: (upper, Some(lower)),
                        kind: VoiceLeadingViolationKind::VoiceOverlap,
                        description: format!(
                            "第 {} 至第 {} 个和弦间{}与{}发生声部超越",
                            idx + 1,
                            idx + 2,
                            upper.label_zh(),
                            lower.label_zh()
                        ),
                    },
                );
            }
        }

        for (upper, lower) in ALL_VOICE_PAIRS {
            let u1 = prev.voice_pitch(upper) as i16;
            let l1 = prev.voice_pitch(lower) as i16;
            let u2 = next.voice_pitch(upper) as i16;
            let l2 = next.voice_pitch(lower) as i16;
            let du = u2 - u1;
            let dl = l2 - l1;
            if du == 0 || dl == 0 {
                continue;
            }
            let iv1 = (u1 - l1).abs() % 12;
            let iv2 = (u2 - l2).abs() % 12;
            let same_dir = (du > 0 && dl > 0) || (du < 0 && dl < 0);
            let opposite_dir = (du > 0 && dl < 0) || (du < 0 && dl > 0);

            if iv1 == 7 && iv2 == 7 {
                if same_dir {
                    push_violation(
                        &mut violations,
                        &mut counts,
                        VoiceLeadingViolation {
                            chord_index: idx + 1,
                            voices: (upper, Some(lower)),
                            kind: VoiceLeadingViolationKind::ParallelFifths,
                            description: format!(
                                "第 {} 至第 {} 个和弦间{}与{}存在平行五度",
                                idx + 1,
                                idx + 2,
                                upper.label_zh(),
                                lower.label_zh()
                            ),
                        },
                    );
                } else if opposite_dir {
                    push_violation(
                        &mut violations,
                        &mut counts,
                        VoiceLeadingViolation {
                            chord_index: idx + 1,
                            voices: (upper, Some(lower)),
                            kind: VoiceLeadingViolationKind::ContraryFifths,
                            description: format!(
                                "第 {} 至第 {} 个和弦间{}与{}存在反向五度",
                                idx + 1,
                                idx + 2,
                                upper.label_zh(),
                                lower.label_zh()
                            ),
                        },
                    );
                }
            } else if iv1 == 0 && iv2 == 0 {
                if same_dir {
                    push_violation(
                        &mut violations,
                        &mut counts,
                        VoiceLeadingViolation {
                            chord_index: idx + 1,
                            voices: (upper, Some(lower)),
                            kind: VoiceLeadingViolationKind::ParallelOctaves,
                            description: format!(
                                "第 {} 至第 {} 个和弦间{}与{}存在平行八度或同度",
                                idx + 1,
                                idx + 2,
                                upper.label_zh(),
                                lower.label_zh()
                            ),
                        },
                    );
                } else if opposite_dir {
                    push_violation(
                        &mut violations,
                        &mut counts,
                        VoiceLeadingViolation {
                            chord_index: idx + 1,
                            voices: (upper, Some(lower)),
                            kind: VoiceLeadingViolationKind::ContraryOctaves,
                            description: format!(
                                "第 {} 至第 {} 个和弦间{}与{}存在反向八度或同度",
                                idx + 1,
                                idx + 2,
                                upper.label_zh(),
                                lower.label_zh()
                            ),
                        },
                    );
                }
            }
        }
    }

    Ok(VoiceLeadingReport {
        violations,
        counts_by_kind: counts,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CadenceKind {
    PerfectAuthentic,
    ImperfectAuthentic,
    HalfCadence,
    PhrygianHalfCadence,
    PlagalCadence,
    DeceptiveCadence,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CadenceAssessment {
    pub kind: CadenceKind,
    pub penultimate_symbol: String,
    pub final_symbol: String,
    pub summary: String,
}

pub fn detect_cadence(
    key: &KeySignature,
    penultimate: &RomanNumeralAnalysis,
    final_chord: &RomanNumeralAnalysis,
    final_soprano_pc: Option<u8>,
) -> CadenceAssessment {
    let tonic_pc = key.tonic().pitch_class();
    let is_minor = key.mode().is_minor();
    let pen_is_v = penultimate.degree == 5 && penultimate.target_degree.is_none();
    let pen_is_vii = penultimate.degree == 7 && penultimate.target_degree.is_none();
    let fin_is_i = final_chord.degree == 1 && final_chord.target_degree.is_none();
    let fin_is_v = final_chord.degree == 5 && final_chord.target_degree.is_none();
    let fin_is_vi = final_chord.degree == 6 && final_chord.target_degree.is_none();
    let pen_is_iv = penultimate.degree == 4 && penultimate.target_degree.is_none();

    let (kind, summary) = if (pen_is_v || pen_is_vii) && fin_is_i {
        let both_root = pen_is_v
            && penultimate.inversion == ChordInversion::RootPosition
            && final_chord.inversion == ChordInversion::RootPosition;
        let soprano_on_tonic = final_soprano_pc == Some(tonic_pc);
        if both_root && soprano_on_tonic {
            (
                CadenceKind::PerfectAuthentic,
                String::from("完全正格终止：原位属和弦解决至原位主和弦且高音落于主音"),
            )
        } else {
            (
                CadenceKind::ImperfectAuthentic,
                String::from("不完全正格终止：属功能解决至主和弦但存在转位或高音未落于主音"),
            )
        }
    } else if pen_is_v && fin_is_vi {
        (
            CadenceKind::DeceptiveCadence,
            String::from("阻碍终止：属和弦未解决至主和弦而转向六级和弦"),
        )
    } else if pen_is_iv && fin_is_i {
        (
            CadenceKind::PlagalCadence,
            String::from("变格终止：下属和弦直接解决至主和弦"),
        )
    } else if fin_is_v {
        if is_minor && pen_is_iv && penultimate.inversion == ChordInversion::FirstInversion {
            (
                CadenceKind::PhrygianHalfCadence,
                String::from("弗里吉亚半终止：小调下属六和弦半音下行至属和弦"),
            )
        } else {
            (
                CadenceKind::HalfCadence,
                String::from("半终止：乐句停顿于属和弦"),
            )
        }
    } else {
        (CadenceKind::None, String::from("未构成标准传统终止式"))
    };

    CadenceAssessment {
        kind,
        penultimate_symbol: penultimate.symbol.clone(),
        final_symbol: final_chord.symbol.clone(),
        summary,
    }
}

#[cfg(test)]
mod tests;
