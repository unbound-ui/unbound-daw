use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordSymbolError {
    EmptyInput,
    InvalidRoot(String),
    InvalidAccidental(String),
    InvalidQuality(String),
    InvalidExtension(String),
    InvalidBass(String),
    InvalidTranspose(String),
    InvalidLayoutConfig(String),
    LayoutOverflow(String),
}

impl fmt::Display for ChordSymbolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "和弦符号不能为空"),
            Self::InvalidRoot(detail) => write!(f, "无法识别的和弦根音：{detail}"),
            Self::InvalidAccidental(detail) => write!(f, "无效的升降号记号：{detail}"),
            Self::InvalidQuality(detail) => write!(f, "无法识别的和弦品质或后缀：{detail}"),
            Self::InvalidExtension(detail) => write!(f, "无效的延伸音或变化音记号：{detail}"),
            Self::InvalidBass(detail) => write!(f, "无效的斜杠低音记号：{detail}"),
            Self::InvalidTranspose(detail) => write!(f, "无效的移调参数：{detail}"),
            Self::InvalidLayoutConfig(detail) => write!(f, "无效的和弦排版配置：{detail}"),
            Self::LayoutOverflow(detail) => write!(f, "和弦符号排版超出有效范围：{detail}"),
        }
    }
}

impl Error for ChordSymbolError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl NoteLetter {
    pub fn from_ascii(ch: char) -> Option<Self> {
        match ch {
            'C' => Some(Self::C),
            'D' => Some(Self::D),
            'E' => Some(Self::E),
            'F' => Some(Self::F),
            'G' => Some(Self::G),
            'A' => Some(Self::A),
            'B' => Some(Self::B),
            _ => None,
        }
    }

    pub fn from_diatonic_index(index: u8) -> Self {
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

    pub fn diatonic_index(self) -> u8 {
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

    pub fn as_str(self) -> &'static str {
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
pub struct SpelledPitch {
    pub letter: NoteLetter,
    pub alter: i8,
}

impl SpelledPitch {
    pub fn new(letter: NoteLetter, alter: i8) -> Result<Self, ChordSymbolError> {
        if !(-2..=2).contains(&alter) {
            return Err(ChordSymbolError::InvalidAccidental(format!(
                "升降号偏移 {alter} 超出允许范围 -2..=2"
            )));
        }
        Ok(Self { letter, alter })
    }

    pub fn semitone(self) -> u8 {
        let base = i16::from(self.letter.natural_semitone());
        let shifted = (base + i16::from(self.alter)).rem_euclid(12);
        shifted as u8
    }

    pub fn from_semitone(semitone: u8, prefer_flats: bool) -> Self {
        let pc = semitone.rem_euclid(12);
        match (pc, prefer_flats) {
            (0, _) => Self {
                letter: NoteLetter::C,
                alter: 0,
            },
            (1, true) => Self {
                letter: NoteLetter::D,
                alter: -1,
            },
            (1, false) => Self {
                letter: NoteLetter::C,
                alter: 1,
            },
            (2, _) => Self {
                letter: NoteLetter::D,
                alter: 0,
            },
            (3, true) => Self {
                letter: NoteLetter::E,
                alter: -1,
            },
            (3, false) => Self {
                letter: NoteLetter::D,
                alter: 1,
            },
            (4, _) => Self {
                letter: NoteLetter::E,
                alter: 0,
            },
            (5, _) => Self {
                letter: NoteLetter::F,
                alter: 0,
            },
            (6, true) => Self {
                letter: NoteLetter::G,
                alter: -1,
            },
            (6, false) => Self {
                letter: NoteLetter::F,
                alter: 1,
            },
            (7, _) => Self {
                letter: NoteLetter::G,
                alter: 0,
            },
            (8, true) => Self {
                letter: NoteLetter::A,
                alter: -1,
            },
            (8, false) => Self {
                letter: NoteLetter::G,
                alter: 1,
            },
            (9, _) => Self {
                letter: NoteLetter::A,
                alter: 0,
            },
            (10, true) => Self {
                letter: NoteLetter::B,
                alter: -1,
            },
            (10, false) => Self {
                letter: NoteLetter::A,
                alter: 1,
            },
            (_, _) => Self {
                letter: NoteLetter::B,
                alter: 0,
            },
        }
    }

    pub fn transpose_by_interval(
        self,
        diatonic_steps: i8,
        semitone_delta: i8,
    ) -> Result<Self, ChordSymbolError> {
        let next_index = (i16::from(self.letter.diatonic_index()) + i16::from(diatonic_steps))
            .rem_euclid(7) as u8;
        let next_letter = NoteLetter::from_diatonic_index(next_index);
        let target_pc = (i16::from(self.semitone()) + i16::from(semitone_delta)).rem_euclid(12);
        let mut alter_diff = target_pc - i16::from(next_letter.natural_semitone());
        if alter_diff > 6 {
            alter_diff -= 12;
        } else if alter_diff < -6 {
            alter_diff += 12;
        }
        if !(-2..=2).contains(&alter_diff) {
            return Err(ChordSymbolError::InvalidTranspose(format!(
                "按音级 {diatonic_steps} 与半音 {semitone_delta} 移调后产生超限升降号 {alter_diff}"
            )));
        }
        Ok(Self {
            letter: next_letter,
            alter: alter_diff as i8,
        })
    }

    pub fn transpose_with_spec(self, spec: &TransposeSpec) -> Result<Self, ChordSymbolError> {
        spec.validate()?;
        if let Some(diatonic_steps) = spec.diatonic_hint {
            return self.transpose_by_interval(diatonic_steps, spec.semitones);
        }
        let target_pc = (i16::from(self.semitone()) + i16::from(spec.semitones)).rem_euclid(12);
        Ok(Self::from_semitone(target_pc as u8, spec.prefer_flats))
    }

    pub fn format(self, unicode: bool) -> String {
        let acc = match (self.alter, unicode) {
            (-2, true) => "𝄫",
            (-2, false) => "bb",
            (-1, true) => "♭",
            (-1, false) => "b",
            (0, _) => "",
            (1, true) => "♯",
            (1, false) => "#",
            (2, true) => "𝄪",
            (2, false) => "##",
            (_, _) => "",
        };
        format!("{}{acc}", self.letter.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeSpec {
    pub semitones: i8,
    pub prefer_flats: bool,
    pub diatonic_hint: Option<i8>,
}

impl TransposeSpec {
    pub fn concert() -> Self {
        Self {
            semitones: 0,
            prefer_flats: false,
            diatonic_hint: Some(0),
        }
    }

    pub fn bb_instrument_written() -> Self {
        Self {
            semitones: 2,
            prefer_flats: true,
            diatonic_hint: Some(1),
        }
    }

    pub fn eb_instrument_written() -> Self {
        Self {
            semitones: 9,
            prefer_flats: false,
            diatonic_hint: Some(5),
        }
    }

    pub fn f_instrument_written() -> Self {
        Self {
            semitones: 7,
            prefer_flats: true,
            diatonic_hint: Some(4),
        }
    }

    pub fn validate(&self) -> Result<(), ChordSymbolError> {
        if !(-24..=24).contains(&self.semitones) {
            return Err(ChordSymbolError::InvalidTranspose(format!(
                "半音偏移 {} 超出允许范围 -24..=24",
                self.semitones
            )));
        }
        if let Some(hint) = self.diatonic_hint
            && !(-14..=14).contains(&hint)
        {
            return Err(ChordSymbolError::InvalidTranspose(format!(
                "音级偏移 {hint} 超出允许范围 -14..=14"
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Suspended2,
    Suspended4,
    Power5,
    Dominant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordExtensionKind {
    None,
    Sixth,
    SixthNinth,
    Seventh,
    MajorSeventh,
    Ninth,
    MajorNinth,
    Eleventh,
    MajorEleventh,
    Thirteenth,
    MajorThirteenth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordAlteration {
    pub degree: u8,
    pub alter: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordDisplayStyle {
    StandardAscii,
    JazzUnicode,
    LeadSheetCompact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: SpelledPitch,
    pub quality: ChordQuality,
    pub extension: ChordExtensionKind,
    pub alterations: Vec<ChordAlteration>,
    pub added_degrees: Vec<u8>,
    pub omitted_degrees: Vec<u8>,
    pub bass: Option<SpelledPitch>,
}

impl ChordSymbol {
    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        let mut intervals: BTreeSet<i16> = BTreeSet::new();
        intervals.insert(0);

        match self.quality {
            ChordQuality::Major | ChordQuality::Dominant => {
                intervals.insert(4);
                intervals.insert(7);
            }
            ChordQuality::Minor => {
                intervals.insert(3);
                intervals.insert(7);
            }
            ChordQuality::Diminished => {
                intervals.insert(3);
                intervals.insert(6);
            }
            ChordQuality::Augmented => {
                intervals.insert(4);
                intervals.insert(8);
            }
            ChordQuality::Suspended2 => {
                intervals.insert(2);
                intervals.insert(7);
            }
            ChordQuality::Suspended4 => {
                intervals.insert(5);
                intervals.insert(7);
            }
            ChordQuality::Power5 => {
                intervals.insert(7);
            }
        }

        match self.extension {
            ChordExtensionKind::None => {}
            ChordExtensionKind::Sixth => {
                intervals.insert(9);
            }
            ChordExtensionKind::SixthNinth => {
                intervals.insert(9);
                intervals.insert(14);
            }
            ChordExtensionKind::Seventh => {
                if self.quality == ChordQuality::Diminished {
                    intervals.insert(9);
                } else {
                    intervals.insert(10);
                }
            }
            ChordExtensionKind::MajorSeventh => {
                intervals.insert(11);
            }
            ChordExtensionKind::Ninth => {
                intervals.insert(10);
                intervals.insert(14);
            }
            ChordExtensionKind::MajorNinth => {
                intervals.insert(11);
                intervals.insert(14);
            }
            ChordExtensionKind::Eleventh => {
                intervals.insert(10);
                intervals.insert(14);
                intervals.insert(17);
            }
            ChordExtensionKind::MajorEleventh => {
                intervals.insert(11);
                intervals.insert(14);
                intervals.insert(17);
            }
            ChordExtensionKind::Thirteenth => {
                intervals.insert(10);
                intervals.insert(14);
                intervals.insert(21);
            }
            ChordExtensionKind::MajorThirteenth => {
                intervals.insert(11);
                intervals.insert(14);
                intervals.insert(21);
            }
        }

        for omitted in &self.omitted_degrees {
            match omitted {
                3 => {
                    intervals.remove(&3);
                    intervals.remove(&4);
                }
                5 => {
                    intervals.remove(&6);
                    intervals.remove(&7);
                    intervals.remove(&8);
                }
                _ => {}
            }
        }

        for alt in &self.alterations {
            match alt.degree {
                5 => {
                    intervals.remove(&6);
                    intervals.remove(&7);
                    intervals.remove(&8);
                    intervals.insert(7 + i16::from(alt.alter));
                }
                9 => {
                    intervals.remove(&14);
                    intervals.insert(14 + i16::from(alt.alter));
                }
                11 => {
                    intervals.remove(&17);
                    intervals.insert(17 + i16::from(alt.alter));
                }
                13 => {
                    intervals.remove(&21);
                    intervals.insert(21 + i16::from(alt.alter));
                }
                _ => {}
            }
        }

        for added in &self.added_degrees {
            if let Some(semitone) = degree_to_semitone(*added) {
                intervals.insert(semitone);
            }
        }

        let root_pc = i16::from(self.root.semitone());
        let mut pcs = BTreeSet::new();
        for interval in intervals {
            pcs.insert((root_pc + interval).rem_euclid(12) as u8);
        }
        if let Some(bass) = self.bass {
            pcs.insert(bass.semitone());
        }
        pcs
    }

    pub fn transpose(&self, spec: &TransposeSpec) -> Result<Self, ChordSymbolError> {
        let next_root = self.root.transpose_with_spec(spec)?;
        let next_bass = match self.bass {
            Some(bass) => Some(bass.transpose_with_spec(spec)?),
            None => None,
        };
        Ok(Self {
            root: next_root,
            quality: self.quality,
            extension: self.extension,
            alterations: self.alterations.clone(),
            added_degrees: self.added_degrees.clone(),
            omitted_degrees: self.omitted_degrees.clone(),
            bass: next_bass,
        })
    }

    pub fn format(&self, style: ChordDisplayStyle) -> String {
        let unicode = matches!(style, ChordDisplayStyle::JazzUnicode);
        let mut out = self.root.format(unicode);

        let quality_str = match (self.quality, self.extension, style) {
            (ChordQuality::Major, ChordExtensionKind::None, _) => "",
            (ChordQuality::Major, ChordExtensionKind::Sixth, _) => "",
            (ChordQuality::Major, ChordExtensionKind::SixthNinth, _) => "",
            (
                ChordQuality::Major,
                ChordExtensionKind::MajorSeventh
                | ChordExtensionKind::MajorNinth
                | ChordExtensionKind::MajorEleventh
                | ChordExtensionKind::MajorThirteenth,
                ChordDisplayStyle::JazzUnicode,
            ) => "Δ",
            (
                ChordQuality::Major,
                ChordExtensionKind::MajorSeventh
                | ChordExtensionKind::MajorNinth
                | ChordExtensionKind::MajorEleventh
                | ChordExtensionKind::MajorThirteenth,
                ChordDisplayStyle::StandardAscii | ChordDisplayStyle::LeadSheetCompact,
            ) => "maj",
            (ChordQuality::Minor, _, ChordDisplayStyle::JazzUnicode) => "-",
            (ChordQuality::Minor, _, ChordDisplayStyle::LeadSheetCompact) => "m",
            (ChordQuality::Minor, _, ChordDisplayStyle::StandardAscii) => "m",
            (ChordQuality::Diminished, _, ChordDisplayStyle::JazzUnicode) => "°",
            (ChordQuality::Diminished, _, _) => "dim",
            (ChordQuality::Augmented, _, ChordDisplayStyle::JazzUnicode) => "+",
            (ChordQuality::Augmented, _, ChordDisplayStyle::LeadSheetCompact) => "+",
            (ChordQuality::Augmented, _, ChordDisplayStyle::StandardAscii) => "aug",
            (ChordQuality::Suspended2, _, _) => "sus2",
            (ChordQuality::Suspended4, _, _) => "sus4",
            (ChordQuality::Power5, _, _) => "5",
            (ChordQuality::Dominant, _, _) => "",
            (ChordQuality::Major, _, _) => "",
        };

        out.push_str(quality_str);

        let ext_str = match (self.quality, self.extension) {
            (ChordQuality::Power5, _) => "",
            (_, ChordExtensionKind::None) => "",
            (_, ChordExtensionKind::Sixth) => "6",
            (_, ChordExtensionKind::SixthNinth) => "6/9",
            (_, ChordExtensionKind::Seventh) => "7",
            (ChordQuality::Major, ChordExtensionKind::MajorSeventh) => "7",
            (ChordQuality::Minor, ChordExtensionKind::MajorSeventh) => {
                if unicode {
                    "Δ7"
                } else {
                    "maj7"
                }
            }
            (_, ChordExtensionKind::MajorSeventh) => "maj7",
            (_, ChordExtensionKind::Ninth) => "9",
            (ChordQuality::Major, ChordExtensionKind::MajorNinth) => "9",
            (_, ChordExtensionKind::MajorNinth) => "maj9",
            (_, ChordExtensionKind::Eleventh) => "11",
            (ChordQuality::Major, ChordExtensionKind::MajorEleventh) => "11",
            (_, ChordExtensionKind::MajorEleventh) => "maj11",
            (_, ChordExtensionKind::Thirteenth) => "13",
            (ChordQuality::Major, ChordExtensionKind::MajorThirteenth) => "13",
            (_, ChordExtensionKind::MajorThirteenth) => "maj13",
        };
        out.push_str(ext_str);

        for alt in &self.alterations {
            let sign = if alt.alter < 0 {
                if unicode { "♭" } else { "b" }
            } else if unicode {
                "♯"
            } else {
                "#"
            };
            out.push('(');
            for _ in 0..alt.alter.unsigned_abs() {
                out.push_str(sign);
            }
            out.push_str(&alt.degree.to_string());
            out.push(')');
        }

        for added in &self.added_degrees {
            out.push_str("add");
            out.push_str(&added.to_string());
        }

        for omitted in &self.omitted_degrees {
            out.push_str("no");
            out.push_str(&omitted.to_string());
        }

        if let Some(bass) = self.bass {
            out.push('/');
            out.push_str(&bass.format(unicode));
        }

        out
    }

    pub fn estimated_width_sp(&self, style: ChordDisplayStyle, font_scale_sp: f32) -> f32 {
        let text = self.format(style);
        let mut units = 0.0_f32;
        for ch in text.chars() {
            let w = match ch {
                'A'..='Z' => 0.72,
                '0'..='9' => 0.56,
                '♭' | '♯' | 'b' | '#' | 'Δ' | '°' | '+' | '-' => 0.44,
                '𝄫' | '𝄪' => 0.74,
                '/' | '(' | ')' => 0.34,
                _ => 0.52,
            };
            units += w;
        }
        units * font_scale_sp + 0.25
    }
}

fn degree_to_semitone(degree: u8) -> Option<i16> {
    match degree {
        2 => Some(2),
        4 => Some(5),
        6 => Some(9),
        9 => Some(14),
        11 => Some(17),
        13 => Some(21),
        _ => None,
    }
}

fn parse_pitch_prefix(input: &str) -> Result<(SpelledPitch, &str), ChordSymbolError> {
    let mut chars = input.chars();
    let first = chars.next().ok_or(ChordSymbolError::EmptyInput)?;
    let letter = NoteLetter::from_ascii(first)
        .ok_or_else(|| ChordSymbolError::InvalidRoot(String::from(input)))?;
    let mut rest = chars.as_str();

    let alter = if let Some(after) = rest.strip_prefix("𝄪") {
        rest = after;
        2
    } else if let Some(after) = rest.strip_prefix("𝄫") {
        rest = after;
        -2
    } else if let Some(after) = rest.strip_prefix("##") {
        rest = after;
        2
    } else if let Some(after) = rest.strip_prefix("bb") {
        rest = after;
        -2
    } else if let Some(after) = rest.strip_prefix('x') {
        rest = after;
        2
    } else if let Some(after) = rest.strip_prefix('♯').or_else(|| rest.strip_prefix('#')) {
        rest = after;
        1
    } else if let Some(after) = rest.strip_prefix('♭').or_else(|| rest.strip_prefix('b')) {
        rest = after;
        -1
    } else {
        0
    };

    Ok((SpelledPitch::new(letter, alter)?, rest))
}

fn normalize_alteration(alterations: &mut Vec<ChordAlteration>, degree: u8, alter: i8) {
    if let Some(existing) = alterations.iter_mut().find(|item| item.degree == degree) {
        existing.alter = alter;
    } else {
        alterations.push(ChordAlteration { degree, alter });
    }
}

fn parse_modifiers(
    mut rest: &str,
    alterations: &mut Vec<ChordAlteration>,
    added_degrees: &mut Vec<u8>,
    omitted_degrees: &mut Vec<u8>,
) -> Result<(), ChordSymbolError> {
    while !rest.is_empty() {
        let trimmed = rest.trim_start_matches(['(', ' ', ',']);
        if trimmed.is_empty() {
            break;
        }
        let next = if let Some(after) = trimmed.strip_prefix(')') {
            after
        } else if let Some(after) = trimmed.strip_prefix("alt") {
            normalize_alteration(alterations, 5, -1);
            normalize_alteration(alterations, 9, -1);
            after
        } else if let Some(after) = trimmed
            .strip_prefix("b5")
            .or_else(|| trimmed.strip_prefix("♭5"))
        {
            normalize_alteration(alterations, 5, -1);
            after
        } else if let Some(after) = trimmed
            .strip_prefix("#5")
            .or_else(|| trimmed.strip_prefix("♯5"))
        {
            normalize_alteration(alterations, 5, 1);
            after
        } else if let Some(after) = trimmed
            .strip_prefix("b9")
            .or_else(|| trimmed.strip_prefix("♭9"))
        {
            normalize_alteration(alterations, 9, -1);
            after
        } else if let Some(after) = trimmed
            .strip_prefix("#9")
            .or_else(|| trimmed.strip_prefix("♯9"))
        {
            normalize_alteration(alterations, 9, 1);
            after
        } else if let Some(after) = trimmed
            .strip_prefix("#11")
            .or_else(|| trimmed.strip_prefix("♯11"))
        {
            normalize_alteration(alterations, 11, 1);
            after
        } else if let Some(after) = trimmed
            .strip_prefix("b13")
            .or_else(|| trimmed.strip_prefix("♭13"))
        {
            normalize_alteration(alterations, 13, -1);
            after
        } else if let Some(after) = trimmed.strip_prefix("add13") {
            if !added_degrees.contains(&13) {
                added_degrees.push(13);
            }
            after
        } else if let Some(after) = trimmed.strip_prefix("add11") {
            if !added_degrees.contains(&11) {
                added_degrees.push(11);
            }
            after
        } else if let Some(after) = trimmed.strip_prefix("add9") {
            if !added_degrees.contains(&9) {
                added_degrees.push(9);
            }
            after
        } else if let Some(after) = trimmed.strip_prefix("add6") {
            if !added_degrees.contains(&6) {
                added_degrees.push(6);
            }
            after
        } else if let Some(after) = trimmed.strip_prefix("add4") {
            if !added_degrees.contains(&4) {
                added_degrees.push(4);
            }
            after
        } else if let Some(after) = trimmed.strip_prefix("add2") {
            if !added_degrees.contains(&2) {
                added_degrees.push(2);
            }
            after
        } else if let Some(after) = trimmed
            .strip_prefix("omit3")
            .or_else(|| trimmed.strip_prefix("no3"))
        {
            if !omitted_degrees.contains(&3) {
                omitted_degrees.push(3);
            }
            after
        } else if let Some(after) = trimmed
            .strip_prefix("omit5")
            .or_else(|| trimmed.strip_prefix("no5"))
        {
            if !omitted_degrees.contains(&5) {
                omitted_degrees.push(5);
            }
            after
        } else {
            return Err(ChordSymbolError::InvalidExtension(String::from(trimmed)));
        };
        rest = next;
    }

    alterations.sort();
    added_degrees.sort();
    omitted_degrees.sort();
    Ok(())
}

fn split_slash_bass(input: &str) -> Result<(&str, Option<SpelledPitch>), ChordSymbolError> {
    if let Some((head, tail)) = input.rsplit_once('/') {
        if head.ends_with('6') && tail == "9" {
            return Ok((input, None));
        }
        if tail.is_empty() {
            return Err(ChordSymbolError::InvalidBass(String::from(input)));
        }
        let (bass_pitch, rem) = parse_pitch_prefix(tail)
            .map_err(|_| ChordSymbolError::InvalidBass(String::from(tail)))?;
        if !rem.is_empty() {
            return Err(ChordSymbolError::InvalidBass(String::from(tail)));
        }
        Ok((head, Some(bass_pitch)))
    } else {
        Ok((input, None))
    }
}

pub fn parse_chord_symbol(input: &str) -> Result<ChordSymbol, ChordSymbolError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChordSymbolError::EmptyInput);
    }

    let (body, bass) = split_slash_bass(trimmed)?;
    let (root, mut rest) = parse_pitch_prefix(body)?;

    let mut quality = ChordQuality::Major;
    let mut extension = ChordExtensionKind::None;
    let mut alterations = Vec::new();
    let mut added_degrees = Vec::new();
    let mut omitted_degrees = Vec::new();

    if let Some(after) = rest
        .strip_prefix("maj13")
        .or_else(|| rest.strip_prefix("M13"))
        .or_else(|| rest.strip_prefix("Δ13"))
    {
        extension = ChordExtensionKind::MajorThirteenth;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("maj11")
        .or_else(|| rest.strip_prefix("M11"))
        .or_else(|| rest.strip_prefix("Δ11"))
    {
        extension = ChordExtensionKind::MajorEleventh;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("maj9")
        .or_else(|| rest.strip_prefix("M9"))
        .or_else(|| rest.strip_prefix("Δ9"))
    {
        extension = ChordExtensionKind::MajorNinth;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("maj7")
        .or_else(|| rest.strip_prefix("M7"))
        .or_else(|| rest.strip_prefix("Δ7"))
    {
        extension = ChordExtensionKind::MajorSeventh;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("maj")
        .or_else(|| rest.strip_prefix('M'))
        .or_else(|| rest.strip_prefix('Δ'))
    {
        quality = ChordQuality::Major;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("min")
        .or_else(|| rest.strip_prefix('m'))
        .or_else(|| rest.strip_prefix('-'))
    {
        quality = ChordQuality::Minor;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("dim")
        .or_else(|| rest.strip_prefix('°'))
        .or_else(|| rest.strip_prefix('o'))
    {
        quality = ChordQuality::Diminished;
        rest = after;
    } else if let Some(after) = rest.strip_prefix("aug").or_else(|| rest.strip_prefix('+')) {
        quality = ChordQuality::Augmented;
        rest = after;
    } else if let Some(after) = rest.strip_prefix("sus2") {
        quality = ChordQuality::Suspended2;
        rest = after;
    } else if let Some(after) = rest
        .strip_prefix("sus4")
        .or_else(|| rest.strip_prefix("sus"))
    {
        quality = ChordQuality::Suspended4;
        rest = after;
    } else if rest == "5" {
        quality = ChordQuality::Power5;
        rest = "";
    }

    if extension == ChordExtensionKind::None {
        if let Some(after) = rest.strip_prefix("6/9") {
            extension = ChordExtensionKind::SixthNinth;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("maj7") {
            extension = ChordExtensionKind::MajorSeventh;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("Δ7") {
            extension = ChordExtensionKind::MajorSeventh;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("13") {
            if quality == ChordQuality::Major {
                quality = ChordQuality::Dominant;
            }
            extension = ChordExtensionKind::Thirteenth;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("11") {
            if quality == ChordQuality::Major {
                quality = ChordQuality::Dominant;
            }
            extension = ChordExtensionKind::Eleventh;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('9') {
            if quality == ChordQuality::Major {
                quality = ChordQuality::Dominant;
            }
            extension = ChordExtensionKind::Ninth;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('7') {
            if quality == ChordQuality::Major {
                quality = ChordQuality::Dominant;
            }
            extension = ChordExtensionKind::Seventh;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('6') {
            extension = ChordExtensionKind::Sixth;
            rest = after;
        }
    }

    if !rest.is_empty() {
        parse_modifiers(
            rest,
            &mut alterations,
            &mut added_degrees,
            &mut omitted_degrees,
        )
        .map_err(|err| match err {
            ChordSymbolError::InvalidExtension(_) => err,
            other => ChordSymbolError::InvalidQuality(other.to_string()),
        })?;
    }

    Ok(ChordSymbol {
        root,
        quality,
        extension,
        alterations,
        added_degrees,
        omitted_degrees,
        bass,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordSymbolAnchor {
    pub id: u64,
    pub tick: u64,
    pub x_sp: f32,
    pub highest_content_y_sp: f32,
    pub symbol: ChordSymbol,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordLayoutConfig {
    pub font_scale_sp: f32,
    pub min_clearance_above_sp: f32,
    pub min_horizontal_gap_sp: f32,
    pub line_height_sp: f32,
    pub baseline_align_system: bool,
    pub style: ChordDisplayStyle,
    pub system_width_sp: f32,
}

impl Default for ChordLayoutConfig {
    fn default() -> Self {
        Self {
            font_scale_sp: 1.8,
            min_clearance_above_sp: 1.5,
            min_horizontal_gap_sp: 0.6,
            line_height_sp: 2.2,
            baseline_align_system: true,
            style: ChordDisplayStyle::StandardAscii,
            system_width_sp: 120.0,
        }
    }
}

impl ChordLayoutConfig {
    pub fn validate(&self) -> Result<(), ChordSymbolError> {
        if !self.font_scale_sp.is_finite() || !(0.8..=4.0).contains(&self.font_scale_sp) {
            return Err(ChordSymbolError::InvalidLayoutConfig(format!(
                "字号缩放比例 {} 超出有效范围 0.8..=4.0 sp",
                self.font_scale_sp
            )));
        }
        if !self.min_clearance_above_sp.is_finite() || self.min_clearance_above_sp < 0.5 {
            return Err(ChordSymbolError::InvalidLayoutConfig(format!(
                "上方最小净空 {} 必须为有限值且不小于 0.5 sp",
                self.min_clearance_above_sp
            )));
        }
        if !self.min_horizontal_gap_sp.is_finite() || self.min_horizontal_gap_sp < 0.1 {
            return Err(ChordSymbolError::InvalidLayoutConfig(format!(
                "最小水平间距 {} 必须为有限值且不小于 0.1 sp",
                self.min_horizontal_gap_sp
            )));
        }
        if !self.line_height_sp.is_finite() || self.line_height_sp < self.font_scale_sp {
            return Err(ChordSymbolError::InvalidLayoutConfig(format!(
                "行高 {} 必须为有限值且不小于字号缩放 {}",
                self.line_height_sp, self.font_scale_sp
            )));
        }
        if !self.system_width_sp.is_finite() || self.system_width_sp <= 0.0 {
            return Err(ChordSymbolError::InvalidLayoutConfig(format!(
                "谱行宽度 {} 必须为大于 0 的有限值",
                self.system_width_sp
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedChordSymbol {
    pub id: u64,
    pub tick: u64,
    pub text: String,
    pub x_sp: f32,
    pub baseline_y_sp: f32,
    pub width_sp: f32,
    pub height_sp: f32,
    pub lane: usize,
    pub was_shifted_x: bool,
    pub min_required_column_extra_sp: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordLayoutReport {
    pub system_baseline_y_sp: f32,
    pub max_lane_count: usize,
    pub placed: Vec<PlacedChordSymbol>,
}

impl ChordLayoutReport {
    pub fn has_horizontal_overlap(&self, min_gap_sp: f32) -> bool {
        let mut by_lane: BTreeMap<usize, Vec<&PlacedChordSymbol>> = BTreeMap::new();
        for item in &self.placed {
            by_lane.entry(item.lane).or_default().push(item);
        }
        for items in by_lane.values_mut() {
            items.sort_by(|a, b| a.x_sp.total_cmp(&b.x_sp));
            for pair in items.windows(2) {
                let left = pair[0];
                let right = pair[1];
                if left.x_sp + left.width_sp + min_gap_sp > right.x_sp + 0.001 {
                    return true;
                }
            }
        }
        false
    }

    pub fn required_column_expansions(&self) -> BTreeMap<u64, f32> {
        let mut out = BTreeMap::new();
        for item in &self.placed {
            if item.min_required_column_extra_sp > 0.0 {
                out.insert(item.tick, item.min_required_column_extra_sp);
            }
        }
        out
    }
}

pub fn layout_chord_symbols(
    anchors: &[ChordSymbolAnchor],
    config: &ChordLayoutConfig,
) -> Result<ChordLayoutReport, ChordSymbolError> {
    config.validate()?;
    if anchors.is_empty() {
        return Ok(ChordLayoutReport {
            system_baseline_y_sp: config.min_clearance_above_sp,
            max_lane_count: 0,
            placed: Vec::new(),
        });
    }

    let mut ordered: Vec<&ChordSymbolAnchor> = Vec::with_capacity(anchors.len());
    let mut max_content_y = f32::NEG_INFINITY;
    for anchor in anchors {
        if !anchor.x_sp.is_finite() || anchor.x_sp < 0.0 {
            return Err(ChordSymbolError::LayoutOverflow(format!(
                "和弦锚点 {} 的水平位置 {} 无效",
                anchor.id, anchor.x_sp
            )));
        }
        if !anchor.highest_content_y_sp.is_finite() {
            return Err(ChordSymbolError::LayoutOverflow(format!(
                "和弦锚点 {} 的纵向净空参考值 {} 非有限值",
                anchor.id, anchor.highest_content_y_sp
            )));
        }
        if anchor.highest_content_y_sp > max_content_y {
            max_content_y = anchor.highest_content_y_sp;
        }
        ordered.push(anchor);
    }

    ordered.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.x_sp.total_cmp(&b.x_sp))
            .then_with(|| a.id.cmp(&b.id))
    });

    let system_baseline_y_sp = max_content_y + config.min_clearance_above_sp;
    let mut lane_right_edges: Vec<f32> = Vec::new();
    let mut placed: Vec<PlacedChordSymbol> = Vec::with_capacity(ordered.len());

    for anchor in ordered {
        let text = anchor.symbol.format(config.style);
        let width_sp = anchor
            .symbol
            .estimated_width_sp(config.style, config.font_scale_sp);
        if width_sp > config.system_width_sp {
            return Err(ChordSymbolError::LayoutOverflow(format!(
                "和弦符号 {text} 估算宽度 {width_sp} 超过谱行宽度 {}",
                config.system_width_sp
            )));
        }

        let base_y = if config.baseline_align_system {
            system_baseline_y_sp
        } else {
            anchor.highest_content_y_sp + config.min_clearance_above_sp
        };

        let mut chosen_lane = None;
        let mut chosen_x = anchor.x_sp;
        let mut was_shifted_x = false;
        let mut extra_needed = 0.0_f32;

        if let Some(first_edge) = lane_right_edges.first().copied() {
            let min_start = first_edge + config.min_horizontal_gap_sp;
            if anchor.x_sp < min_start {
                extra_needed = min_start - anchor.x_sp;
                if min_start + width_sp <= config.system_width_sp {
                    chosen_lane = Some(0);
                    chosen_x = min_start;
                    was_shifted_x = true;
                }
            } else {
                chosen_lane = Some(0);
            }
        } else {
            chosen_lane = Some(0);
        }

        if chosen_lane.is_none() {
            for (lane_idx, right_edge) in lane_right_edges.iter().enumerate().skip(1) {
                let min_start = *right_edge + config.min_horizontal_gap_sp;
                if anchor.x_sp >= min_start {
                    chosen_lane = Some(lane_idx);
                    chosen_x = anchor.x_sp;
                    break;
                }
                if min_start + width_sp <= config.system_width_sp {
                    chosen_lane = Some(lane_idx);
                    chosen_x = min_start;
                    was_shifted_x = true;
                    break;
                }
            }
        }

        let lane = match chosen_lane {
            Some(idx) => idx,
            None => {
                let idx = lane_right_edges.len();
                lane_right_edges.push(0.0);
                idx
            }
        };

        if lane >= lane_right_edges.len() {
            lane_right_edges.resize(lane + 1, 0.0);
        }
        lane_right_edges[lane] = chosen_x + width_sp;

        let baseline_y_sp = base_y + (lane as f32) * config.line_height_sp;
        placed.push(PlacedChordSymbol {
            id: anchor.id,
            tick: anchor.tick,
            text,
            x_sp: chosen_x,
            baseline_y_sp,
            width_sp,
            height_sp: config.font_scale_sp,
            lane,
            was_shifted_x,
            min_required_column_extra_sp: extra_needed,
        });
    }

    Ok(ChordLayoutReport {
        system_baseline_y_sp,
        max_lane_count: lane_right_edges.len(),
        placed,
    })
}

#[cfg(test)]
mod tests;
