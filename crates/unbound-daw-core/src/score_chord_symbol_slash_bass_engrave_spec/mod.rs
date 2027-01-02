use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchLetter {
    C = 0,
    D = 1,
    E = 2,
    F = 3,
    G = 4,
    A = 5,
    B = 6,
}

impl PitchLetter {
    pub fn diatonic_index(self) -> i8 {
        self as i8
    }

    pub fn from_diatonic_index(index: i8) -> Self {
        match index.rem_euclid(7) {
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
        [0, 2, 4, 5, 7, 9, 11][self as usize]
    }

    pub fn line_of_fifths_base(self) -> i8 {
        [0, 2, 4, -1, 1, 3, 5][self as usize]
    }

    pub fn as_str(self) -> &'static str {
        ["C", "D", "E", "F", "G", "A", "B"][self as usize]
    }

    pub fn parse_char(ch: char) -> Option<Self> {
        "CDEFGAB"
            .find(ch.to_ascii_uppercase())
            .map(|i| Self::from_diatonic_index(i as i8))
    }
}

#[repr(i8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    DoubleFlat = -2,
    Flat = -1,
    Natural = 0,
    Sharp = 1,
    DoubleSharp = 2,
}

impl Accidental {
    pub fn semitone_offset(self) -> i8 {
        self as i8
    }

    pub fn from_offset(offset: i8) -> Option<Self> {
        match offset {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn symbol(self, unicode: bool) -> &'static str {
        let i = (self as i8 + 2) as usize;
        if unicode {
            ["𝄫", "♭", "", "♯", "𝄪"][i]
        } else {
            ["bb", "b", "", "#", "##"][i]
        }
    }

    pub fn complexity_cost(self) -> u8 {
        [4, 1, 0, 1, 4][(self as i8 + 2) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClassSpell {
    pub letter: PitchLetter,
    pub accidental: Accidental,
}

impl PitchClassSpell {
    pub fn new(letter: PitchLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    pub fn natural(letter: PitchLetter) -> Self {
        Self::new(letter, Accidental::Natural)
    }

    pub fn pitch_class(self) -> u8 {
        (i16::from(self.letter.natural_semitone()) + i16::from(self.accidental as i8))
            .rem_euclid(12) as u8
    }

    pub fn line_of_fifths(self) -> i8 {
        self.letter.line_of_fifths_base() + (self.accidental as i8) * 7
    }

    pub fn is_enharmonic_with(self, other: Self) -> bool {
        self.pitch_class() == other.pitch_class()
    }

    pub fn is_awkward_white_key_accidental(self) -> bool {
        matches!(
            (self.letter, self.accidental),
            (PitchLetter::E | PitchLetter::B, Accidental::Sharp)
                | (PitchLetter::F | PitchLetter::C, Accidental::Flat)
        )
    }

    pub fn format_label(self, unicode: bool) -> String {
        format!(
            "{}{}",
            self.letter.as_str(),
            self.accidental.symbol(unicode)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant,
    MajorSeventh,
    MinorSeventh,
    MinorMajorSeventh,
    HalfDiminished,
    Diminished,
    DiminishedSeventh,
    Augmented,
    AugmentedMajorSeventh,
    AugmentedSeventh,
    SuspendedSecond,
    SuspendedFourth,
    SeventhSuspendedFourth,
    Sixth,
    MinorSixth,
    SixNine,
    MinorSixNine,
    PowerFifth,
    AlteredDominant,
}

impl ChordQuality {
    fn spec(self) -> (&'static [u8], &'static str, &'static str, bool) {
        match self {
            Self::Major => (&[0, 4, 7], "", "", false),
            Self::Minor => (&[0, 3, 7], "-", "m", false),
            Self::Dominant => (&[0, 4, 7, 10], "7", "7", true),
            Self::MajorSeventh => (&[0, 4, 7, 11], "Δ7", "maj7", true),
            Self::MinorSeventh => (&[0, 3, 7, 10], "-7", "m7", true),
            Self::MinorMajorSeventh => (&[0, 3, 7, 11], "-Δ7", "m(maj7)", true),
            Self::HalfDiminished => (&[0, 3, 6, 10], "ø7", "m7b5", true),
            Self::Diminished => (&[0, 3, 6], "°", "dim", false),
            Self::DiminishedSeventh => (&[0, 3, 6, 9], "°7", "dim7", false),
            Self::Augmented => (&[0, 4, 8], "+", "aug", false),
            Self::AugmentedMajorSeventh => (&[0, 4, 8, 11], "+Δ7", "maj7#5", true),
            Self::AugmentedSeventh => (&[0, 4, 8, 10], "+7", "7#5", true),
            Self::SuspendedSecond => (&[0, 2, 7], "sus2", "sus2", false),
            Self::SuspendedFourth => (&[0, 5, 7], "sus4", "sus4", false),
            Self::SeventhSuspendedFourth => (&[0, 5, 7, 10], "7sus4", "7sus4", true),
            Self::Sixth => (&[0, 4, 7, 9], "6", "6", false),
            Self::MinorSixth => (&[0, 3, 7, 9], "-6", "m6", false),
            Self::SixNine => (&[0, 4, 7, 9, 2], "6/9", "6/9", false),
            Self::MinorSixNine => (&[0, 3, 7, 9, 2], "-6/9", "m6/9", false),
            Self::PowerFifth => (&[0, 7], "5", "5", false),
            Self::AlteredDominant => (&[0, 4, 10, 1, 3, 6, 8], "7alt", "7alt", false),
        }
    }

    pub fn base_intervals(self) -> &'static [u8] {
        self.spec().0
    }

    pub fn supports_extension(self) -> bool {
        self.spec().3
    }

    pub fn canonical_label(self, jazz: bool) -> &'static str {
        let s = self.spec();
        if jazz { s.1 } else { s.2 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExtensionDegree {
    Ninth,
    Eleventh,
    Thirteenth,
}

impl ExtensionDegree {
    pub fn number_str(self) -> &'static str {
        match self {
            Self::Ninth => "9",
            Self::Eleventh => "11",
            Self::Thirteenth => "13",
        }
    }

    pub fn implied_intervals(self) -> &'static [u8] {
        match self {
            Self::Ninth => &[2],
            Self::Eleventh => &[2, 5],
            Self::Thirteenth => &[2, 5, 9],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlterationKind {
    FlatFifth,
    SharpFifth,
    FlatNinth,
    SharpNinth,
    SharpEleventh,
    FlatThirteenth,
    NaturalNinth,
    NaturalEleventh,
    NaturalThirteenth,
}

impl AlterationKind {
    fn spec(self) -> (u8, Option<u8>, &'static str, &'static str) {
        match self {
            Self::FlatFifth => (6, Some(7), "♭5", "b5"),
            Self::SharpFifth => (8, Some(7), "♯5", "#5"),
            Self::FlatNinth => (1, Some(2), "♭9", "b9"),
            Self::SharpNinth => (3, Some(2), "♯9", "#9"),
            Self::SharpEleventh => (6, Some(5), "♯11", "#11"),
            Self::FlatThirteenth => (8, Some(9), "♭13", "b13"),
            Self::NaturalNinth => (2, None, "♮9", "9"),
            Self::NaturalEleventh => (5, None, "♮11", "11"),
            Self::NaturalThirteenth => (9, None, "♮13", "13"),
        }
    }

    pub fn semitone_interval(self) -> u8 {
        self.spec().0
    }

    pub fn format_label(self, unicode: bool) -> &'static str {
        let s = self.spec();
        if unicode { s.2 } else { s.3 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AddTone {
    Add2,
    Add4,
    Add9,
    Add11,
    Add13,
}

impl AddTone {
    pub fn semitone_interval(self) -> u8 {
        match self {
            Self::Add2 | Self::Add9 => 2,
            Self::Add4 | Self::Add11 => 5,
            Self::Add13 => 9,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add2 => "add2",
            Self::Add4 => "add4",
            Self::Add9 => "add9",
            Self::Add11 => "add11",
            Self::Add13 => "add13",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OmitTone {
    No3,
    No5,
    NoRoot,
}

impl OmitTone {
    pub fn removed_intervals(self) -> &'static [u8] {
        match self {
            Self::No3 => &[3, 4],
            Self::No5 => &[7],
            Self::NoRoot => &[0],
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::No3 => "no3",
            Self::No5 => "no5",
            Self::NoRoot => "no1",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedVoicingParts {
    pub root_letter: String,
    pub root_accidental: String,
    pub quality_core: String,
    pub superscript_primary: String,
    pub stacked_alterations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicingAst {
    pub root: PitchClassSpell,
    pub quality: ChordQuality,
    pub extension: Option<ExtensionDegree>,
    pub alterations: Vec<AlterationKind>,
    pub additions: Vec<AddTone>,
    pub omissions: Vec<OmitTone>,
}

fn check_unique<T: Copy + Ord>(
    items: &[T],
    on_dup: fn(T) -> ChordSpecError,
) -> Result<(), ChordSpecError> {
    let mut seen = BTreeSet::new();
    for &item in items {
        if !seen.insert(item) {
            return Err(on_dup(item));
        }
    }
    Ok(())
}

impl ChordVoicingAst {
    pub fn new(root: PitchClassSpell, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            extension: None,
            alterations: Vec::new(),
            additions: Vec::new(),
            omissions: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), ChordSpecError> {
        if let Some(extension) = self.extension
            && !self.quality.supports_extension()
        {
            return Err(ChordSpecError::IncompatibleExtension {
                quality: self.quality,
                extension,
            });
        }
        check_unique(&self.alterations, ChordSpecError::DuplicateAlteration)?;
        check_unique(&self.additions, ChordSpecError::DuplicateAddition)?;
        check_unique(&self.omissions, ChordSpecError::DuplicateOmission)?;
        let sus4 = matches!(
            self.quality,
            ChordQuality::SuspendedFourth | ChordQuality::SeventhSuspendedFourth
        );
        if (sus4 && self.additions.contains(&AddTone::Add4))
            || (self.quality == ChordQuality::SuspendedSecond
                && self.additions.contains(&AddTone::Add2))
        {
            return Err(ChordSpecError::ConflictingSuspensionAndAddition);
        }
        Ok(())
    }

    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        let root_pc = self.root.pitch_class();
        let mut ivs: BTreeSet<u8> = self.quality.base_intervals().iter().copied().collect();
        if let Some(ext) = self.extension {
            ivs.extend(ext.implied_intervals().iter().copied());
        }
        for &alt in &self.alterations {
            if let Some(r) = alt.spec().1 {
                ivs.remove(&r);
            }
            ivs.insert(alt.semitone_interval());
        }
        ivs.extend(self.additions.iter().map(|a| a.semitone_interval()));
        for omit in &self.omissions {
            for r in omit.removed_intervals() {
                ivs.remove(r);
            }
        }
        ivs.into_iter().map(|iv| (root_pc + iv) % 12).collect()
    }

    pub fn format_parts(&self, jazz: bool, unicode_acc: bool) -> FormattedVoicingParts {
        use ChordQuality as Q;
        let ext = match self.extension {
            Some(e) => e.number_str(),
            None => "7",
        };
        let (q_core, sup) = match self.quality {
            Q::Dominant => (String::new(), ext.into()),
            Q::MajorSeventh => (if jazz { "Δ" } else { "maj" }.into(), ext.into()),
            Q::MinorSeventh => (if jazz { "-" } else { "m" }.into(), ext.into()),
            Q::MinorMajorSeventh if jazz => ("-Δ".into(), ext.into()),
            Q::MinorMajorSeventh => ("m(maj".into(), format!("{ext})")),
            Q::HalfDiminished if jazz => ("ø".into(), ext.into()),
            Q::HalfDiminished => (
                "m".into(),
                format!("{ext}{}", if unicode_acc { "♭5" } else { "b5" }),
            ),
            Q::SeventhSuspendedFourth => (String::new(), format!("{ext}sus4")),
            Q::AugmentedSeventh => (if jazz { "+" } else { "aug" }.into(), ext.into()),
            Q::AugmentedMajorSeventh if jazz => ("+Δ".into(), ext.into()),
            Q::AugmentedMajorSeventh => (
                "maj".into(),
                format!("{ext}{}", if unicode_acc { "♯5" } else { "#5" }),
            ),
            other => match other.canonical_label(jazz) {
                raw @ ("6" | "6/9" | "5" | "7alt") => (String::new(), raw.into()),
                raw => match raw.strip_suffix('7') {
                    Some(prefix) => (prefix.into(), "7".into()),
                    None => (raw.into(), String::new()),
                },
            },
        };
        let mut stacked: Vec<String> = self
            .alterations
            .iter()
            .map(|a| a.format_label(unicode_acc).into())
            .collect();
        stacked.extend(self.additions.iter().map(|a| a.as_str().into()));
        stacked.extend(self.omissions.iter().map(|o| o.as_str().into()));
        FormattedVoicingParts {
            root_letter: self.root.letter.as_str().into(),
            root_accidental: self.root.accidental.symbol(unicode_acc).into(),
            quality_core: q_core,
            superscript_primary: sup,
            stacked_alterations: stacked,
        }
    }

    pub fn format_text(&self, jazz: bool, unicode_acc: bool) -> String {
        let p = self.format_parts(jazz, unicode_acc);
        let mut out = format!(
            "{}{}{}{}",
            p.root_letter, p.root_accidental, p.quality_core, p.superscript_primary
        );
        match p.stacked_alterations.len() {
            0 => {}
            1 => out.push_str(&p.stacked_alterations[0]),
            _ => out.push_str(&format!("({})", p.stacked_alterations.join(","))),
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BassOrPolychord {
    None,
    SlashBass(PitchClassSpell),
    Polychord(Box<ChordVoicingAst>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbolAst {
    pub no_chord: bool,
    pub primary: Option<ChordVoicingAst>,
    pub lower: BassOrPolychord,
}

impl ChordSymbolAst {
    pub fn no_chord_symbol() -> Self {
        Self {
            no_chord: true,
            primary: None,
            lower: BassOrPolychord::None,
        }
    }

    pub fn single(v: ChordVoicingAst) -> Self {
        Self {
            no_chord: false,
            primary: Some(v),
            lower: BassOrPolychord::None,
        }
    }

    pub fn with_slash_bass(v: ChordVoicingAst, bass: PitchClassSpell) -> Self {
        Self {
            no_chord: false,
            primary: Some(v),
            lower: BassOrPolychord::SlashBass(bass),
        }
    }

    pub fn polychord(upper: ChordVoicingAst, lower: ChordVoicingAst) -> Self {
        let low = BassOrPolychord::Polychord(Box::new(lower));
        Self {
            no_chord: false,
            primary: Some(upper),
            lower: low,
        }
    }

    pub fn validate(&self) -> Result<(), ChordSpecError> {
        if self.no_chord {
            return if self.primary.is_some() || !matches!(self.lower, BassOrPolychord::None) {
                Err(ChordSpecError::InvalidNoChordCombination)
            } else {
                Ok(())
            };
        }
        let Some(p) = &self.primary else {
            return Err(ChordSpecError::EmptyChordSymbol);
        };
        p.validate()?;
        if let BassOrPolychord::Polychord(low) = &self.lower {
            low.validate()?;
        }
        Ok(())
    }

    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        let mut pcs = match &self.primary {
            Some(v) if !self.no_chord => v.pitch_classes(),
            _ => return BTreeSet::new(),
        };
        match &self.lower {
            BassOrPolychord::None => {}
            BassOrPolychord::SlashBass(b) => {
                pcs.insert(b.pitch_class());
            }
            BassOrPolychord::Polychord(low) => pcs.extend(low.pitch_classes()),
        }
        pcs
    }

    pub fn has_redundant_slash_bass(&self) -> bool {
        matches!(
            (&self.primary, &self.lower),
            (Some(v), BassOrPolychord::SlashBass(b)) if v.root.is_enharmonic_with(*b)
        )
    }

    pub fn format_text(&self, jazz: bool, unicode_acc: bool) -> String {
        if self.no_chord {
            return "N.C.".into();
        }
        let Some(p) = &self.primary else {
            return String::new();
        };
        let up = p.format_text(jazz, unicode_acc);
        match &self.lower {
            BassOrPolychord::None => up,
            BassOrPolychord::SlashBass(b) => format!("{up}/{}", b.format_label(unicode_acc)),
            BassOrPolychord::Polychord(l) => format!("{up}|{}", l.format_text(jazz, unicode_acc)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordSpecError {
    EmptyChordSymbol,
    InvalidRootLetter(String),
    UnrecognizedSuffix(String),
    InvalidSlashBass(String),
    InvalidPolychord(String),
    UnmatchedParenthesis,
    IncompatibleExtension {
        quality: ChordQuality,
        extension: ExtensionDegree,
    },
    DuplicateAlteration(AlterationKind),
    DuplicateAddition(AddTone),
    DuplicateOmission(OmitTone),
    ConflictingSuspensionAndAddition,
    InvalidNoChordCombination,
    InvalidKeySignatureFifths(i8),
    InvalidStyleParameter(String),
    InvalidSystemLayoutParameter(String),
}

impl fmt::Display for ChordSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordSymbol => f.write_str("和弦标记不能为空"),
            Self::InvalidRootLetter(s) => write!(f, "无效的和弦根音音名：{s}"),
            Self::UnrecognizedSuffix(s) => write!(f, "无法识别的和弦性质或延伸音后缀：{s}"),
            Self::InvalidSlashBass(s) => write!(f, "无效的斜杠低音标记：{s}"),
            Self::InvalidPolychord(s) => write!(f, "无效的多和弦分隔结构：{s}"),
            Self::UnmatchedParenthesis => f.write_str("和弦延伸音括号未正确闭合"),
            Self::IncompatibleExtension { quality, extension } => {
                write!(f, "和弦性质 {quality:?} 不支持上标延伸音 {extension:?}")
            }
            Self::DuplicateAlteration(a) => write!(f, "和弦包含重复的变化延伸音：{a:?}"),
            Self::DuplicateAddition(a) => write!(f, "和弦包含重复的附加音：{a:?}"),
            Self::DuplicateOmission(o) => write!(f, "和弦包含重复的省略音：{o:?}"),
            Self::ConflictingSuspensionAndAddition => f.write_str("挂留和弦与同音级附加音存在冲突"),
            Self::InvalidNoChordCombination => {
                f.write_str("无和弦标记不能与主和弦、斜杠低音或多和弦同时存在")
            }
            Self::InvalidKeySignatureFifths(v) => {
                write!(f, "调号五度圈升降数超出有效范围（-7..=7）：{v}")
            }
            Self::InvalidStyleParameter(m) => write!(f, "排版样式参数无效：{m}"),
            Self::InvalidSystemLayoutParameter(m) => write!(f, "谱行布局参数无效：{m}"),
        }
    }
}

impl std::error::Error for ChordSpecError {}

fn normalize_acc_chars(input: &str) -> String {
    input
        .replace('𝄪', "##")
        .replace('𝄫', "bb")
        .replace('♯', "#")
        .replace('♭', "b")
        .replace('♮', "nat")
}

fn strip_ext_or_seven(s: &str) -> (Option<ExtensionDegree>, bool, &str) {
    for (p, ext) in [
        ("13", Some(ExtensionDegree::Thirteenth)),
        ("11", Some(ExtensionDegree::Eleventh)),
        ("9", Some(ExtensionDegree::Ninth)),
        ("7", None),
    ] {
        if let Some(r) = s.strip_prefix(p) {
            return (ext, true, r);
        }
    }
    (None, false, s)
}

fn parse_pitch_prefix(input: &str) -> Result<(PitchClassSpell, &str), ChordSpecError> {
    let mut chars = input.chars();
    let Some(first) = chars.next() else {
        return Err(ChordSpecError::EmptyChordSymbol);
    };
    let Some(letter) = PitchLetter::parse_char(first) else {
        return Err(ChordSpecError::InvalidRootLetter(first.into()));
    };
    let rest = chars.as_str();
    for (pat, acc) in [
        ("##", Accidental::DoubleSharp),
        ("bb", Accidental::DoubleFlat),
        ("#", Accidental::Sharp),
        ("b", Accidental::Flat),
    ] {
        if let Some(after) = rest.strip_prefix(pat) {
            return Ok((PitchClassSpell::new(letter, acc), after));
        }
    }
    Ok((PitchClassSpell::natural(letter), rest))
}

fn parse_quality_and_extension(
    rest: &str,
) -> Result<(ChordQuality, Option<ExtensionDegree>, &str), ChordSpecError> {
    use ChordQuality as Q;
    use ExtensionDegree as E;
    if rest.is_empty() {
        return Ok((Q::Major, None, rest));
    }
    if let Some(s) = rest.strip_prefix("m(maj") {
        let (ext, has, tail) = strip_ext_or_seven(s);
        if !has {
            return Err(ChordSpecError::UnrecognizedSuffix(rest.into()));
        }
        let after = tail
            .strip_prefix(')')
            .ok_or(ChordSpecError::UnmatchedParenthesis)?;
        return Ok((Q::MinorMajorSeventh, ext, after));
    }
    for (pat, q, paren) in [
        ("-Δ", Q::MinorMajorSeventh, false),
        ("mΔ", Q::MinorMajorSeventh, false),
        ("mM", Q::MinorMajorSeventh, false),
        ("minMaj", Q::MinorMajorSeventh, false),
        ("mmaj", Q::MinorMajorSeventh, false),
        ("ø", Q::HalfDiminished, false),
        ("+Δ", Q::AugmentedMajorSeventh, false),
        ("+maj", Q::AugmentedMajorSeventh, false),
        ("aug(maj", Q::AugmentedMajorSeventh, true),
    ] {
        if let Some(s) = rest.strip_prefix(pat) {
            let (ext, _, after) = strip_ext_or_seven(s);
            let tail = if paren {
                after
                    .strip_prefix(')')
                    .ok_or(ChordSpecError::UnmatchedParenthesis)?
            } else {
                after
            };
            return Ok((q, ext, tail));
        }
    }
    for (pat, q, ext) in [
        ("m7b5", Q::HalfDiminished, None),
        ("min7b5", Q::HalfDiminished, None),
        ("-7b5", Q::HalfDiminished, None),
        ("dim7", Q::DiminishedSeventh, None),
        ("°7", Q::DiminishedSeventh, None),
        ("dim", Q::Diminished, None),
        ("°", Q::Diminished, None),
        ("maj7#5", Q::AugmentedMajorSeventh, None),
        ("7alt", Q::AlteredDominant, None),
        ("alt", Q::AlteredDominant, None),
        ("13sus4", Q::SeventhSuspendedFourth, Some(E::Thirteenth)),
        ("13sus", Q::SeventhSuspendedFourth, Some(E::Thirteenth)),
        ("9sus4", Q::SeventhSuspendedFourth, Some(E::Ninth)),
        ("9sus", Q::SeventhSuspendedFourth, Some(E::Ninth)),
        ("7sus4", Q::SeventhSuspendedFourth, None),
        ("7sus", Q::SeventhSuspendedFourth, None),
        ("sus2", Q::SuspendedSecond, None),
        ("sus4", Q::SuspendedFourth, None),
        ("sus", Q::SuspendedFourth, None),
    ] {
        if let Some(s) = rest.strip_prefix(pat) {
            return Ok((q, ext, s));
        }
    }
    for (pat, base_q, sev_q) in [
        ("maj", Q::Major, Q::MajorSeventh),
        ("Δ", Q::MajorSeventh, Q::MajorSeventh),
        ("M", Q::Major, Q::MajorSeventh),
        ("aug", Q::Augmented, Q::AugmentedSeventh),
        ("+", Q::Augmented, Q::AugmentedSeventh),
    ] {
        if let Some(s) = rest.strip_prefix(pat) {
            let (ext, has, tail) = strip_ext_or_seven(s);
            return Ok((if has { sev_q } else { base_q }, ext, tail));
        }
    }
    for pat in ["min", "m", "-"] {
        if let Some(s) = rest.strip_prefix(pat) {
            if let Some(r) = s.strip_prefix("6/9").or_else(|| s.strip_prefix("69")) {
                return Ok((Q::MinorSixNine, None, r));
            }
            if let Some(r) = s.strip_prefix('6') {
                return Ok((Q::MinorSixth, None, r));
            }
            let (ext, has, tail) = strip_ext_or_seven(s);
            return Ok((if has { Q::MinorSeventh } else { Q::Minor }, ext, tail));
        }
    }
    if let Some(r) = rest.strip_prefix("6/9").or_else(|| rest.strip_prefix("69")) {
        return Ok((Q::SixNine, None, r));
    }
    if let Some(r) = rest.strip_prefix('6') {
        return Ok((Q::Sixth, None, r));
    }
    let (ext, has, tail) = strip_ext_or_seven(rest);
    if has {
        return Ok((Q::Dominant, ext, tail));
    }
    if let Some(r) = rest.strip_prefix('5') {
        return Ok((Q::PowerFifth, None, r));
    }
    Ok((Q::Major, None, rest))
}

#[derive(Clone, Copy)]
enum ModTok {
    Alt(AlterationKind),
    Add(AddTone),
    Omit(OmitTone),
    Altered,
}

fn parse_modifier_stream(mut s: &str, v: &mut ChordVoicingAst) -> Result<(), ChordSpecError> {
    use AddTone as Ad;
    use AlterationKind as Al;
    use ModTok as M;
    use OmitTone as O;
    const TABLE: [(&str, ModTok); 22] = [
        ("add13", M::Add(Ad::Add13)),
        ("add11", M::Add(Ad::Add11)),
        ("add9", M::Add(Ad::Add9)),
        ("add4", M::Add(Ad::Add4)),
        ("add2", M::Add(Ad::Add2)),
        ("omit3", M::Omit(O::No3)),
        ("no3", M::Omit(O::No3)),
        ("omit5", M::Omit(O::No5)),
        ("no5", M::Omit(O::No5)),
        ("noroot", M::Omit(O::NoRoot)),
        ("omit1", M::Omit(O::NoRoot)),
        ("no1", M::Omit(O::NoRoot)),
        ("b13", M::Alt(Al::FlatThirteenth)),
        ("#11", M::Alt(Al::SharpEleventh)),
        ("#9", M::Alt(Al::SharpNinth)),
        ("b9", M::Alt(Al::FlatNinth)),
        ("#5", M::Alt(Al::SharpFifth)),
        ("b5", M::Alt(Al::FlatFifth)),
        ("nat13", M::Alt(Al::NaturalThirteenth)),
        ("nat11", M::Alt(Al::NaturalEleventh)),
        ("nat9", M::Alt(Al::NaturalNinth)),
        ("alt", M::Altered),
    ];
    while !s.is_empty() {
        s = s.trim_start_matches([',', ' ']);
        if s.is_empty() {
            break;
        }
        let Some((tok, rem)) = TABLE
            .iter()
            .find_map(|(p, t)| s.strip_prefix(p).map(|r| (*t, r)))
        else {
            return Err(ChordSpecError::UnrecognizedSuffix(s.into()));
        };
        match tok {
            M::Alt(a) => v.alterations.push(a),
            M::Add(a) => v.additions.push(a),
            M::Omit(o) => v.omissions.push(o),
            M::Altered => v.quality = ChordQuality::AlteredDominant,
        }
        s = rem;
    }
    Ok(())
}

fn parse_modifiers(mut rest: &str, v: &mut ChordVoicingAst) -> Result<(), ChordSpecError> {
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('(') {
            let close = after
                .find(')')
                .ok_or(ChordSpecError::UnmatchedParenthesis)?;
            for tok in after[..close]
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                parse_modifier_stream(tok, v)?;
            }
            rest = &after[close + 1..];
        } else if rest.starts_with(')') {
            return Err(ChordSpecError::UnmatchedParenthesis);
        } else if let Some(open) = rest.find('(') {
            parse_modifier_stream(&rest[..open], v)?;
            rest = &rest[open..];
        } else {
            parse_modifier_stream(rest, v)?;
            break;
        }
    }
    Ok(())
}

pub fn parse_voicing(input: &str) -> Result<ChordVoicingAst, ChordSpecError> {
    let norm = normalize_acc_chars(input.trim());
    if norm.is_empty() {
        return Err(ChordSpecError::EmptyChordSymbol);
    }
    let (root, after_root) = parse_pitch_prefix(&norm)?;
    let (quality, extension, after_q) = parse_quality_and_extension(after_root)?;
    let mut v = ChordVoicingAst::new(root, quality);
    v.extension = extension;
    parse_modifiers(after_q, &mut v)?;
    v.validate()?;
    Ok(v)
}

fn find_slash_bass_split(input: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, &b) in input.as_bytes().iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'/' if depth == 0
                && !(input[..idx].ends_with('6') && input[idx + 1..].starts_with('9')) =>
            {
                return Some(idx);
            }
            _ => {}
        }
    }
    None
}

pub fn parse_chord_symbol(input: &str) -> Result<ChordSymbolAst, ChordSpecError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(ChordSpecError::EmptyChordSymbol);
    }
    if s.eq_ignore_ascii_case("N.C.") || s.eq_ignore_ascii_case("NC") {
        return Ok(ChordSymbolAst::no_chord_symbol());
    }
    let ast = if let Some(bar) = s.find('|') {
        let (up, low) = (s[..bar].trim(), s[bar + 1..].trim());
        if up.is_empty() || low.is_empty() || low.contains('|') {
            return Err(ChordSpecError::InvalidPolychord(s.into()));
        }
        ChordSymbolAst::polychord(parse_voicing(up)?, parse_voicing(low)?)
    } else if let Some(slash) = find_slash_bass_split(s) {
        let (up, bass) = (s[..slash].trim(), s[slash + 1..].trim());
        if up.is_empty() || bass.is_empty() {
            return Err(ChordSpecError::InvalidSlashBass(s.into()));
        }
        let up_v = parse_voicing(up)?;
        let nb = normalize_acc_chars(bass);
        let (bp, tail) =
            parse_pitch_prefix(&nb).map_err(|_| ChordSpecError::InvalidSlashBass(bass.into()))?;
        if !tail.is_empty() {
            return Err(ChordSpecError::InvalidSlashBass(bass.into()));
        }
        ChordSymbolAst::with_slash_bass(up_v, bp)
    } else {
        ChordSymbolAst::single(parse_voicing(s)?)
    };
    ast.validate()?;
    Ok(ast)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignatureContext {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignatureContext {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, ChordSpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(ChordSpecError::InvalidKeySignatureFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Major,
        }
    }

    pub fn center_line_of_fifths(self) -> i8 {
        self.fifths + if self.mode == KeyMode::Major { 2 } else { 1 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnharmonicPolicy {
    AutoKeySignature,
    PreferSharps,
    PreferFlats,
    MinimizeAccidentals,
    StrictDiatonicInterval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeInterval {
    pub semitones: i16,
    pub diatonic_steps: Option<i8>,
}

impl TransposeInterval {
    pub fn chromatic(semitones: i16) -> Self {
        Self {
            semitones,
            diatonic_steps: None,
        }
    }

    pub fn diatonic(semitones: i16, diatonic_steps: i8) -> Self {
        Self {
            semitones,
            diatonic_steps: Some(diatonic_steps),
        }
    }

    pub fn concert_to_bb_instrument() -> Self {
        Self::diatonic(2, 1)
    }

    pub fn concert_to_eb_instrument() -> Self {
        Self::diatonic(9, 5)
    }

    pub fn concert_to_f_instrument() -> Self {
        Self::diatonic(7, 4)
    }
}

pub fn spell_pitch_for_key(
    pitch_class: u8,
    key: KeySignatureContext,
    policy: EnharmonicPolicy,
) -> PitchClassSpell {
    use EnharmonicPolicy as P;
    let target = pitch_class % 12;
    let center = i16::from(key.center_line_of_fifths());
    let lof_w = if matches!(policy, P::PreferSharps | P::PreferFlats) {
        1
    } else {
        4
    };
    let mut best = PitchClassSpell::natural(PitchLetter::C);
    let mut best_score = i32::MAX;
    for idx in 0..7i8 {
        let letter = PitchLetter::from_diatonic_index(idx);
        for off in -2..=2i8 {
            let Some(acc) = Accidental::from_offset(off) else {
                continue;
            };
            let cand = PitchClassSpell::new(letter, acc);
            if cand.pitch_class() != target {
                continue;
            }
            let lof_dist = i32::from((i16::from(cand.line_of_fifths()) - center).abs());
            let acc_cost = i32::from(acc.complexity_cost());
            let awkward = if cand.is_awkward_white_key_accidental() {
                let extreme = (letter == PitchLetter::F && off == -1 && key.fifths <= -6)
                    || (letter == PitchLetter::C && off == -1 && key.fifths <= -7)
                    || (letter == PitchLetter::E && off == 1 && key.fifths >= 6)
                    || (letter == PitchLetter::B && off == 1 && key.fifths >= 7);
                if extreme { 6 } else { 40 }
            } else {
                0
            };
            let dbl = if off.abs() == 2 { 80 } else { 0 };
            let bias = match policy {
                P::AutoKeySignature => {
                    if (key.fifths < 0 && off > 0) || (key.fifths > 0 && off < 0) {
                        12
                    } else if key.fifths == 0 && off > 0 {
                        2
                    } else {
                        0
                    }
                }
                P::PreferSharps => [120, 80, 0, 1, 60][(off + 2) as usize],
                P::PreferFlats => [60, 1, 0, 80, 120][(off + 2) as usize],
                P::MinimizeAccidentals => acc_cost * 15,
                P::StrictDiatonicInterval => lof_dist * 2,
            };
            let score = lof_dist * lof_w + acc_cost * 5 + awkward + dbl + bias;
            if score < best_score {
                best_score = score;
                best = cand;
            }
        }
    }
    best
}

pub fn transpose_pitch(
    pitch: PitchClassSpell,
    interval: TransposeInterval,
    target_key: KeySignatureContext,
    policy: EnharmonicPolicy,
) -> PitchClassSpell {
    let target_pc = (i16::from(pitch.pitch_class()) + interval.semitones).rem_euclid(12) as u8;
    if policy == EnharmonicPolicy::StrictDiatonicInterval
        && let Some(steps) = interval.diatonic_steps
    {
        let nl = PitchLetter::from_diatonic_index(pitch.letter.diatonic_index() + steps);
        let mut diff = i16::from(target_pc) - i16::from(nl.natural_semitone());
        if diff > 6 {
            diff -= 12;
        } else if diff < -6 {
            diff += 12;
        }
        if let Some(acc) = Accidental::from_offset(diff as i8) {
            return PitchClassSpell::new(nl, acc);
        }
    }
    spell_pitch_for_key(target_pc, target_key, policy)
}

pub fn transpose_chord_symbol(
    chord: &ChordSymbolAst,
    interval: TransposeInterval,
    target_key: KeySignatureContext,
    policy: EnharmonicPolicy,
    collapse_redundant_slash_bass: bool,
) -> ChordSymbolAst {
    if chord.no_chord {
        return ChordSymbolAst::no_chord_symbol();
    }
    let shift_v = |v: &ChordVoicingAst| {
        let mut c = v.clone();
        c.root = transpose_pitch(v.root, interval, target_key, policy);
        c
    };
    let primary = chord.primary.as_ref().map(shift_v);
    let lower = match &chord.lower {
        BassOrPolychord::None => BassOrPolychord::None,
        BassOrPolychord::SlashBass(bass) => {
            let nb = transpose_pitch(*bass, interval, target_key, policy);
            if collapse_redundant_slash_bass
                && let Some(p) = &primary
                && p.root.is_enharmonic_with(nb)
            {
                BassOrPolychord::None
            } else {
                BassOrPolychord::SlashBass(nb)
            }
        }
        BassOrPolychord::Polychord(low) => BassOrPolychord::Polychord(Box::new(shift_v(low))),
    };
    ChordSymbolAst {
        no_chord: false,
        primary,
        lower,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlashBassLayoutMode {
    InlineDiagonal,
    DiagonalSubscript,
    StackedCompact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaselineAlignmentMode {
    RootBaseline,
    BottomEdge,
    OpticalCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionResolutionPolicy {
    ShiftRightOnly,
    CompressThenShift,
    LiftOnSevereOverlap,
}

fn check_style(cond: bool, msg: &str) -> Result<(), ChordSpecError> {
    if cond {
        Ok(())
    } else {
        Err(ChordSpecError::InvalidStyleParameter(msg.into()))
    }
}

fn check_sys(cond: bool, msg: &str) -> Result<(), ChordSpecError> {
    if cond {
        Ok(())
    } else {
        Err(ChordSpecError::InvalidSystemLayoutParameter(msg.into()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolychordRuleConfig {
    pub rule_thickness_sp: f64,
    pub upper_gap_sp: f64,
    pub lower_gap_sp: f64,
    pub overhang_sp: f64,
    pub lower_scale_ratio: f64,
}

impl PolychordRuleConfig {
    pub fn jazz_default() -> Self {
        Self {
            rule_thickness_sp: 0.14,
            upper_gap_sp: 0.24,
            lower_gap_sp: 0.24,
            overhang_sp: 0.22,
            lower_scale_ratio: 0.92,
        }
    }

    pub fn validate(&self) -> Result<(), ChordSpecError> {
        check_style(
            self.rule_thickness_sp.is_finite() && self.rule_thickness_sp > 0.0,
            "多和弦横线粗细必须为正有限数",
        )?;
        let non_neg = [self.upper_gap_sp, self.lower_gap_sp, self.overhang_sp]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0);
        check_style(non_neg, "多和弦横线留白与外伸量不能为负数")?;
        let ratio_ok =
            self.lower_scale_ratio.is_finite() && (0.5..=1.2).contains(&self.lower_scale_ratio);
        check_style(ratio_ok, "多和弦下层缩放比例必须在 0.5 到 1.2 之间")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordSymbolStyleProfile {
    pub use_jazz_glyphs: bool,
    pub use_unicode_accidentals: bool,
    pub root_font_sp: f64,
    pub accidental_scale: f64,
    pub accidental_rise_sp: f64,
    pub quality_scale: f64,
    pub superscript_scale: f64,
    pub superscript_rise_sp: f64,
    pub stacked_alt_scale: f64,
    pub stacked_alt_leading_sp: f64,
    pub slash_mode: SlashBassLayoutMode,
    pub slash_bass_scale: f64,
    pub slash_drop_sp: f64,
    pub slash_clearance_sp: f64,
    pub polychord_rule: PolychordRuleConfig,
    pub baseline_mode: BaselineAlignmentMode,
    pub min_horizontal_gap_sp: f64,
    pub min_staff_clearance_sp: f64,
    pub max_uniform_lift_sp: f64,
    pub collision_policy: CollisionResolutionPolicy,
}

impl ChordSymbolStyleProfile {
    pub fn jazz_lead_sheet() -> Self {
        Self {
            use_jazz_glyphs: true,
            use_unicode_accidentals: true,
            root_font_sp: 2.0,
            accidental_scale: 0.72,
            accidental_rise_sp: 0.42,
            quality_scale: 0.86,
            superscript_scale: 0.68,
            superscript_rise_sp: 0.56,
            stacked_alt_scale: 0.58,
            stacked_alt_leading_sp: 0.68,
            slash_mode: SlashBassLayoutMode::DiagonalSubscript,
            slash_bass_scale: 0.88,
            slash_drop_sp: 0.46,
            slash_clearance_sp: 0.18,
            polychord_rule: PolychordRuleConfig::jazz_default(),
            baseline_mode: BaselineAlignmentMode::RootBaseline,
            min_horizontal_gap_sp: 0.65,
            min_staff_clearance_sp: 1.25,
            max_uniform_lift_sp: 2.5,
            collision_policy: CollisionResolutionPolicy::CompressThenShift,
        }
    }

    pub fn pop_commercial() -> Self {
        Self {
            use_jazz_glyphs: false,
            use_unicode_accidentals: false,
            root_font_sp: 1.9,
            slash_mode: SlashBassLayoutMode::InlineDiagonal,
            slash_bass_scale: 0.94,
            slash_drop_sp: 0.0,
            min_horizontal_gap_sp: 0.7,
            collision_policy: CollisionResolutionPolicy::ShiftRightOnly,
            ..Self::jazz_lead_sheet()
        }
    }

    pub fn real_book_compact() -> Self {
        let mut p = Self {
            root_font_sp: 1.8,
            superscript_scale: 0.62,
            stacked_alt_scale: 0.54,
            slash_mode: SlashBassLayoutMode::StackedCompact,
            slash_bass_scale: 0.82,
            slash_drop_sp: 0.62,
            min_horizontal_gap_sp: 0.5,
            min_staff_clearance_sp: 1.1,
            max_uniform_lift_sp: 2.0,
            ..Self::jazz_lead_sheet()
        };
        p.polychord_rule.overhang_sp = 0.16;
        p
    }

    pub fn validate(&self) -> Result<(), ChordSpecError> {
        check_style(
            self.root_font_sp.is_finite() && self.root_font_sp > 0.4,
            "根音基准字号必须大于 0.4 谱间单位",
        )?;
        let sup_ok =
            self.superscript_scale.is_finite() && (0.2..=1.0).contains(&self.superscript_scale);
        check_style(sup_ok, "延伸音上标缩放比例必须在 0.2 到 1.0 之间")?;
        let gaps_ok = [self.min_horizontal_gap_sp, self.min_staff_clearance_sp]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0);
        check_style(gaps_ok, "最小水平间距与谱表安全距不能为负数")?;
        self.polychord_rule.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl BoundingBox {
    pub fn width(self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn translated(self, dx: f64, dy: f64) -> Self {
        Self {
            min_x: self.min_x + dx,
            max_x: self.max_x + dx,
            min_y: self.min_y + dy,
            max_y: self.max_y + dy,
        }
    }

    pub fn union(self, o: Self) -> Self {
        Self {
            min_x: self.min_x.min(o.min_x),
            max_x: self.max_x.max(o.max_x),
            min_y: self.min_y.min(o.min_y),
            max_y: self.max_y.max(o.max_y),
        }
    }

    pub fn overlaps(self, o: Self) -> bool {
        self.min_x < o.max_x && self.max_x > o.min_x && self.min_y < o.max_y && self.max_y > o.min_y
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlyphRunRole {
    NoChord,
    RootLetter,
    RootAccidental,
    QualityCore,
    SuperscriptExtension,
    StackedAlteration,
    SlashStroke,
    SlashBassLetter,
    SlashBassAccidental,
    PolychordLowerRoot,
    PolychordLowerDetail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlyphRun {
    pub role: GlyphRunRole,
    pub text: String,
    pub x_sp: f64,
    pub baseline_y_sp: f64,
    pub font_size_sp: f64,
    pub bounds: BoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HorizontalRuleBox {
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub center_y_sp: f64,
    pub thickness_sp: f64,
}

impl HorizontalRuleBox {
    pub fn bounds(&self) -> BoundingBox {
        let h = self.thickness_sp * 0.5;
        BoundingBox {
            min_x: self.start_x_sp,
            max_x: self.end_x_sp,
            min_y: self.center_y_sp - h,
            max_y: self.center_y_sp + h,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngravedChordBox {
    pub display_text: String,
    pub runs: Vec<GlyphRun>,
    pub polychord_rule: Option<HorizontalRuleBox>,
    pub bounds: BoundingBox,
    pub root_baseline_y_sp: f64,
    pub compression_factor: f64,
}

fn measure_text_advance_sp(text: &str, font_size_sp: f64) -> f64 {
    text.chars()
        .map(|ch| match ch {
            'W' | 'M' => 0.82,
            'I' | 'i' | 'l' | '1' | '.' => 0.34,
            '♭' | '♯' | '♮' | 'b' | '#' => 0.44,
            '𝄫' | '𝄪' => 0.72,
            'Δ' | 'ø' | '°' | '+' => 0.64,
            '(' | ')' | ',' => 0.32,
            '/' => 0.48,
            '-' => 0.42,
            _ if ch.is_ascii_uppercase() => 0.66,
            _ if ch.is_ascii_digit() => 0.56,
            _ => 0.54,
        })
        .sum::<f64>()
        * font_size_sp
}

fn make_run(role: GlyphRunRole, text: String, x_sp: f64, y: f64, sz: f64) -> (GlyphRun, f64) {
    let w = measure_text_advance_sp(&text, sz);
    let bounds = BoundingBox {
        min_x: x_sp,
        max_x: x_sp + w,
        min_y: y - sz * 0.16,
        max_y: y + sz * 0.76,
    };
    (
        GlyphRun {
            role,
            text,
            x_sp,
            baseline_y_sp: y,
            font_size_sp: sz,
            bounds,
        },
        w,
    )
}

fn build_voicing_runs(
    voicing: &ChordVoicingAst,
    style: &ChordSymbolStyleProfile,
    scale: f64,
    comp: f64,
    is_lower: bool,
) -> (Vec<GlyphRun>, BoundingBox, f64) {
    use GlyphRunRole as R;
    let p = voicing.format_parts(style.use_jazz_glyphs, style.use_unicode_accidentals);
    let rsz = style.root_font_sp * scale;
    let r_role = if is_lower {
        R::PolychordLowerRoot
    } else {
        R::RootLetter
    };
    let (root_run, rw) = make_run(r_role, p.root_letter, 0.0, 0.0, rsz);
    let mut total = root_run.bounds;
    let mut runs = vec![root_run];
    let mut add = |role: R, text: String, x: f64, y: f64, sz: f64| -> f64 {
        let rr = if is_lower {
            R::PolychordLowerDetail
        } else {
            role
        };
        let (run, w) = make_run(rr, text, x, y, sz);
        total = total.union(run.bounds);
        runs.push(run);
        w
    };
    let mut cx = rw + 0.05 * rsz * comp;
    for (r, txt, y, sz, gap) in [
        (
            R::RootAccidental,
            p.root_accidental,
            style.accidental_rise_sp * scale,
            rsz * style.accidental_scale,
            0.04,
        ),
        (
            R::QualityCore,
            p.quality_core,
            0.0,
            rsz * style.quality_scale,
            0.04,
        ),
        (
            R::SuperscriptExtension,
            p.superscript_primary,
            style.superscript_rise_sp * scale,
            rsz * style.superscript_scale,
            0.06,
        ),
    ] {
        if !txt.is_empty() {
            cx += add(r, txt, cx, y, sz) + gap * rsz * comp;
        }
    }
    if !p.stacked_alterations.is_empty() {
        let asz = rsz * style.stacked_alt_scale;
        let lead = style.stacked_alt_leading_sp * scale;
        let top = style.superscript_rise_sp * scale
            + if p.stacked_alterations.len() > 1 {
                lead * 0.55
            } else {
                0.0
            };
        let mut mw = 0.0f64;
        for (i, txt) in p.stacked_alterations.into_iter().enumerate() {
            mw = mw.max(add(
                R::StackedAlteration,
                txt,
                cx,
                top - (i as f64) * lead,
                asz,
            ));
        }
        cx += mw + 0.05 * rsz * comp;
    }
    (runs, total, cx)
}

pub fn engrave_chord_symbol(
    chord: &ChordSymbolAst,
    style: &ChordSymbolStyleProfile,
    compression_factor: f64,
) -> Result<EngravedChordBox, ChordSpecError> {
    use GlyphRunRole as R;
    chord.validate()?;
    style.validate()?;
    let comp = compression_factor.clamp(0.7, 1.0);
    let display_text = chord.format_text(style.use_jazz_glyphs, style.use_unicode_accidentals);
    if chord.no_chord {
        let (run, _) = make_run(
            R::NoChord,
            "N.C.".into(),
            0.0,
            0.0,
            style.root_font_sp * 0.85,
        );
        let bounds = run.bounds;
        return Ok(EngravedChordBox {
            display_text,
            runs: vec![run],
            polychord_rule: None,
            bounds,
            root_baseline_y_sp: 0.0,
            compression_factor: comp,
        });
    }
    let Some(primary) = &chord.primary else {
        return Err(ChordSpecError::EmptyChordSymbol);
    };
    let (mut runs, mut total, adv) = build_voicing_runs(primary, style, 1.0, comp, false);
    let mut polychord_rule = None;
    match &chord.lower {
        BassOrPolychord::None => {}
        BassOrPolychord::SlashBass(bass) => {
            let (bsz, ssz) = (
                style.root_font_sp * style.slash_bass_scale,
                style.root_font_sp * 0.96,
            );
            let sw = measure_text_advance_sp("/", ssz);
            let cl = style.slash_clearance_sp * comp;
            let (sx, sy, bx, by) = match style.slash_mode {
                SlashBassLayoutMode::InlineDiagonal => {
                    (adv + cl, 0.0, adv + cl + sw + cl * 0.7, 0.0)
                }
                SlashBassLayoutMode::DiagonalSubscript => (
                    adv + cl,
                    -style.slash_drop_sp * 0.45,
                    adv + cl + sw + cl * 0.65,
                    -style.slash_drop_sp,
                ),
                SlashBassLayoutMode::StackedCompact => (
                    adv + cl * 0.65,
                    -style.slash_drop_sp * 0.55,
                    adv + cl * 0.65 + sw + cl * 0.45,
                    -style.slash_drop_sp,
                ),
            };
            let mut add = |role: R, text: String, x: f64, y: f64, sz: f64| -> f64 {
                let (run, w) = make_run(role, text, x, y, sz);
                total = total.union(run.bounds);
                runs.push(run);
                w
            };
            add(R::SlashStroke, "/".into(), sx, sy, ssz);
            let bw = add(R::SlashBassLetter, bass.letter.as_str().into(), bx, by, bsz);
            let acc = bass.accidental.symbol(style.use_unicode_accidentals);
            if !acc.is_empty() {
                let ay = by + style.accidental_rise_sp * style.slash_bass_scale;
                add(
                    R::SlashBassAccidental,
                    acc.into(),
                    bx + bw + 0.04 * bsz * comp,
                    ay,
                    bsz * style.accidental_scale,
                );
            }
        }
        BassOrPolychord::Polychord(low_v) => {
            let cfg = &style.polychord_rule;
            let (low_runs, low_b, _) =
                build_voicing_runs(low_v, style, cfg.lower_scale_ratio, comp, true);
            let rw = total.width().max(low_b.width()) + 2.0 * cfg.overhang_sp;
            let udx = (rw - total.width()) * 0.5 - total.min_x;
            let ldx = (rw - low_b.width()) * 0.5 - low_b.min_x;
            for r in &mut runs {
                r.x_sp += udx;
                r.bounds = r.bounds.translated(udx, 0.0);
            }
            total = total.translated(udx, 0.0);
            let rule = HorizontalRuleBox {
                start_x_sp: 0.0,
                end_x_sp: rw,
                center_y_sp: total.min_y - cfg.upper_gap_sp - cfg.rule_thickness_sp * 0.5,
                thickness_sp: cfg.rule_thickness_sp,
            };
            let rb = rule.bounds();
            let ldy = (rb.min_y - cfg.lower_gap_sp) - low_b.max_y;
            for mut lr in low_runs {
                lr.x_sp += ldx;
                lr.baseline_y_sp += ldy;
                lr.bounds = lr.bounds.translated(ldx, ldy);
                total = total.union(lr.bounds);
                runs.push(lr);
            }
            total = total.union(rb);
            polychord_rule = Some(rule);
        }
    }
    Ok(EngravedChordBox {
        display_text,
        runs,
        polychord_rule,
        bounds: total,
        root_baseline_y_sp: 0.0,
        compression_factor: comp,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureChordAnchor {
    pub measure_index: u32,
    pub beat_position: f64,
    pub anchor_x_sp: f64,
    pub staff_top_clearance_sp: f64,
    pub chord: ChordSymbolAst,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedChordSymbol {
    pub measure_index: u32,
    pub beat_position: f64,
    pub anchor_x_sp: f64,
    pub placed_x_sp: f64,
    pub baseline_y_sp: f64,
    pub horizontal_shift_sp: f64,
    pub local_lift_sp: f64,
    pub engraved: EngravedChordBox,
    pub system_bounds: BoundingBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EngraveDiagnosticCode {
    RedundantSlashBass,
    HorizontalCollisionShifted,
    CompressedForTightSpacing,
    LocalVerticalLiftApplied,
    SystemRightMarginOverflow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngraveDiagnostic {
    pub code: EngraveDiagnosticCode,
    pub measure_index: u32,
    pub beat_position: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngraveAuditReport {
    pub chord_count: usize,
    pub shifted_count: usize,
    pub compressed_count: usize,
    pub locally_lifted_count: usize,
    pub overflow_count: usize,
    pub max_horizontal_shift_sp: f64,
    pub min_adjacent_gap_sp: Option<f64>,
    pub has_any_overlap: bool,
    pub diagnostic_counts: BTreeMap<EngraveDiagnosticCode, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemChordLineLayout {
    pub system_width_sp: f64,
    pub unified_baseline_y_sp: f64,
    pub placed_chords: Vec<PlacedChordSymbol>,
    pub diagnostics: Vec<EngraveDiagnostic>,
    pub audit: EngraveAuditReport,
}

fn baseline_offset_for_mode(engraved: &EngravedChordBox, mode: BaselineAlignmentMode) -> f64 {
    match mode {
        BaselineAlignmentMode::RootBaseline => 0.0,
        BaselineAlignmentMode::BottomEdge => -engraved.bounds.min_y,
        BaselineAlignmentMode::OpticalCenter => {
            -(engraved.bounds.min_y + engraved.bounds.max_y) * 0.5
        }
    }
}

pub fn solve_system_chord_line(
    anchors: &[MeasureChordAnchor],
    system_width_sp: f64,
    base_staff_top_sp: f64,
    style: &ChordSymbolStyleProfile,
) -> Result<SystemChordLineLayout, ChordSpecError> {
    use CollisionResolutionPolicy as C;
    use EngraveDiagnosticCode as D;
    style.validate()?;
    check_sys(
        system_width_sp.is_finite() && system_width_sp > 0.0,
        "谱行总宽度必须为正有限数",
    )?;
    check_sys(
        base_staff_top_sp.is_finite(),
        "谱表基准顶边坐标必须为有限数",
    )?;
    let mut sorted: Vec<&MeasureChordAnchor> = anchors.iter().collect();
    sorted.sort_by(|a, b| {
        a.anchor_x_sp
            .total_cmp(&b.anchor_x_sp)
            .then_with(|| a.measure_index.cmp(&b.measure_index))
            .then_with(|| a.beat_position.total_cmp(&b.beat_position))
    });
    let mut diags = Vec::new();
    let mut add_diag = |code: D, it: &MeasureChordAnchor, detail: &str| {
        diags.push(EngraveDiagnostic {
            code,
            measure_index: it.measure_index,
            beat_position: it.beat_position,
            message: format!(
                "第 {} 小节第 {:.2} 拍{detail}",
                it.measure_index, it.beat_position
            ),
        });
    };
    let mut init_boxes = Vec::with_capacity(sorted.len());
    for item in &sorted {
        check_sys(
            item.anchor_x_sp.is_finite() && item.staff_top_clearance_sp.is_finite(),
            "和弦锚点横坐标与谱表顶边避让高度必须为有限数",
        )?;
        if item.chord.has_redundant_slash_bass() {
            add_diag(D::RedundantSlashBass, item, "和弦斜杠低音与主根音等音重复");
        }
        init_boxes.push(engrave_chord_symbol(&item.chord, style, 1.0)?);
    }
    let default_y = base_staff_top_sp + style.min_staff_clearance_sp;
    let req_ys: Vec<f64> = sorted
        .iter()
        .zip(init_boxes.iter())
        .map(|(it, b)| {
            let low = b.bounds.min_y + baseline_offset_for_mode(b, style.baseline_mode);
            (it.staff_top_clearance_sp + style.min_staff_clearance_sp - low).max(default_y)
        })
        .collect();
    let max_cap = default_y + style.max_uniform_lift_sp;
    let unified_y = req_ys
        .iter()
        .copied()
        .filter(|&r| r <= max_cap)
        .fold(default_y, f64::max);
    let mut placed: Vec<PlacedChordSymbol> = Vec::with_capacity(sorted.len());
    let (mut shifted, mut compressed, mut lifted, mut overflow) = (0usize, 0usize, 0usize, 0usize);
    let mut max_shift = 0.0f64;

    for (idx, item) in sorted.iter().enumerate() {
        let mut engraved = init_boxes[idx].clone();
        let local_lift = if req_ys[idx] > unified_y {
            lifted += 1;
            add_diag(
                D::LocalVerticalLiftApplied,
                item,
                "因高音符超出统一基线阈值，已执行局部垂直抬升",
            );
            req_ys[idx] - unified_y
        } else {
            0.0
        };
        let mut baseline_y =
            unified_y + baseline_offset_for_mode(&engraved, style.baseline_mode) + local_lift;
        let mut placed_x = item.anchor_x_sp;
        if let Some(prev) = placed.last() {
            let min_x = prev.system_bounds.max_x + style.min_horizontal_gap_sp;
            if placed_x + engraved.bounds.min_x < min_x {
                if style.collision_policy == C::CompressThenShift {
                    engraved = engrave_chord_symbol(&item.chord, style, 0.78)?;
                    compressed += 1;
                    add_diag(
                        D::CompressedForTightSpacing,
                        item,
                        "间距紧凑，已压缩延伸音与斜杠字距",
                    );
                }
                let updated_left = placed_x + engraved.bounds.min_x;
                if updated_left < min_x {
                    let ov = min_x - updated_left;
                    if style.collision_policy == C::LiftOnSevereOverlap
                        && ov > style.root_font_sp * 1.4
                    {
                        baseline_y += prev.system_bounds.height() + 0.35;
                        lifted += 1;
                        add_diag(
                            D::LocalVerticalLiftApplied,
                            item,
                            "存在重度水平重叠，已抬升避让",
                        );
                    } else {
                        placed_x += ov;
                        shifted += 1;
                        max_shift = max_shift.max(ov);
                        let msg = format!("与前序和弦碰撞，已右移 {ov:.2} 谱间单位");
                        add_diag(D::HorizontalCollisionShifted, item, &msg);
                    }
                }
            }
        }
        let sys_bounds = engraved.bounds.translated(placed_x, baseline_y);
        if sys_bounds.max_x > system_width_sp {
            overflow += 1;
            let msg = format!(
                "和弦右边界 {:.2} 超出谱行宽度 {system_width_sp:.2}",
                sys_bounds.max_x
            );
            add_diag(D::SystemRightMarginOverflow, item, &msg);
        }
        placed.push(PlacedChordSymbol {
            measure_index: item.measure_index,
            beat_position: item.beat_position,
            anchor_x_sp: item.anchor_x_sp,
            placed_x_sp: placed_x,
            baseline_y_sp: baseline_y,
            horizontal_shift_sp: placed_x - item.anchor_x_sp,
            local_lift_sp: local_lift,
            engraved,
            system_bounds: sys_bounds,
        });
    }
    let has_any_overlap = placed
        .windows(2)
        .any(|p| p[0].system_bounds.overlaps(p[1].system_bounds));
    let min_adjacent_gap = placed
        .windows(2)
        .map(|p| p[1].system_bounds.min_x - p[0].system_bounds.max_x)
        .reduce(f64::min);
    let mut diagnostic_counts = BTreeMap::new();
    for d in &diags {
        *diagnostic_counts.entry(d.code).or_insert(0usize) += 1;
    }
    Ok(SystemChordLineLayout {
        system_width_sp,
        unified_baseline_y_sp: unified_y,
        placed_chords: placed,
        diagnostics: diags,
        audit: EngraveAuditReport {
            chord_count: sorted.len(),
            shifted_count: shifted,
            compressed_count: compressed,
            locally_lifted_count: lifted,
            overflow_count: overflow,
            max_horizontal_shift_sp: max_shift,
            min_adjacent_gap_sp: min_adjacent_gap,
            has_any_overlap,
            diagnostic_counts,
        },
    })
}

pub fn transpose_and_engrave_system(
    anchors: &[MeasureChordAnchor],
    interval: TransposeInterval,
    target_key: KeySignatureContext,
    policy: EnharmonicPolicy,
    collapse_redundant_slash_bass: bool,
    system_width_sp: f64,
    base_staff_top_sp: f64,
    style: &ChordSymbolStyleProfile,
) -> Result<SystemChordLineLayout, ChordSpecError> {
    let transposed: Vec<MeasureChordAnchor> = anchors
        .iter()
        .map(|a| MeasureChordAnchor {
            chord: transpose_chord_symbol(
                &a.chord,
                interval,
                target_key,
                policy,
                collapse_redundant_slash_bass,
            ),
            ..a.clone()
        })
        .collect();
    solve_system_chord_line(&transposed, system_width_sp, base_staff_top_sp, style)
}

#[cfg(test)]
mod tests;
