use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[cfg(test)]
mod tests;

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

    pub fn from_char(ch: char) -> Option<Self> {
        match ch {
            'C' | 'c' => Some(Self::C),
            'D' | 'd' => Some(Self::D),
            'E' | 'e' => Some(Self::E),
            'F' | 'f' => Some(Self::F),
            'G' | 'g' => Some(Self::G),
            'A' | 'a' => Some(Self::A),
            'B' | 'b' => Some(Self::B),
            _ => None,
        }
    }
}

impl Display for PitchLetter {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitone_offset(offset: i8) -> Option<Self> {
        match offset {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn canonical_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }

    pub fn explicit_figure_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "♮",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClass {
    pub letter: PitchLetter,
    pub accidental: Accidental,
}

impl PitchClass {
    pub fn new(letter: PitchLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    pub fn natural(letter: PitchLetter) -> Self {
        Self {
            letter,
            accidental: Accidental::Natural,
        }
    }

    pub fn semitone(self) -> u8 {
        let raw = i16::from(self.letter.natural_semitone())
            + i16::from(self.accidental.semitone_offset());
        raw.rem_euclid(12) as u8
    }

    pub fn enharmonic_eq(self, other: Self) -> bool {
        self.semitone() == other.semitone()
    }

    pub fn parse(input: &str) -> Result<Self, HarmonySpecError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(HarmonySpecError::EmptyInput {
                context: "音名解析",
            });
        }
        let mut chars = trimmed.chars();
        let first = match chars.next() {
            Some(ch) => ch,
            None => {
                return Err(HarmonySpecError::EmptyInput {
                    context: "音名解析",
                });
            }
        };
        let letter = match PitchLetter::from_char(first) {
            Some(l) => l,
            None => {
                return Err(HarmonySpecError::InvalidPitchName {
                    raw: trimmed.to_string(),
                });
            }
        };
        let rest = chars.as_str();
        let accidental = match rest {
            "" | "♮" => Accidental::Natural,
            "#" | "♯" => Accidental::Sharp,
            "##" | "x" | "X" | "𝄪" => Accidental::DoubleSharp,
            "b" | "♭" => Accidental::Flat,
            "bb" | "♭♭" | "𝄫" => Accidental::DoubleFlat,
            _ => {
                return Err(HarmonySpecError::InvalidPitchName {
                    raw: trimmed.to_string(),
                });
            }
        };
        Ok(Self { letter, accidental })
    }

    pub fn transpose_interval(
        self,
        diatonic_steps: u8,
        semitones: i8,
    ) -> Result<Self, HarmonySpecError> {
        let target_letter =
            PitchLetter::from_diatonic_index(self.letter.diatonic_index() + diatonic_steps);
        let desired_pc = (i16::from(self.semitone()) + i16::from(semitones)).rem_euclid(12) as i8;
        let base_pc = target_letter.natural_semitone() as i8;
        let mut diff = (desired_pc - base_pc).rem_euclid(12);
        if diff > 6 {
            diff -= 12;
        }
        match Accidental::from_semitone_offset(diff) {
            Some(accidental) => Ok(Self {
                letter: target_letter,
                accidental,
            }),
            None => Err(HarmonySpecError::AccidentalOutOfRange {
                letter: target_letter,
                semitone_offset: diff,
            }),
        }
    }

    pub fn format_canonical(self) -> String {
        format!(
            "{}{}",
            self.letter.as_str(),
            self.accidental.canonical_symbol()
        )
    }
}

impl Display for PitchClass {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_canonical())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub tonic: PitchClass,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(tonic: PitchClass, mode: KeyMode) -> Self {
        Self { tonic, mode }
    }

    pub fn major(tonic: PitchClass) -> Self {
        Self {
            tonic,
            mode: KeyMode::Major,
        }
    }

    pub fn minor(tonic: PitchClass) -> Self {
        Self {
            tonic,
            mode: KeyMode::Minor,
        }
    }

    pub fn scale_degree_pitch(
        self,
        degree: u8,
        alteration: i8,
    ) -> Result<PitchClass, HarmonySpecError> {
        if !(1..=7).contains(&degree) {
            return Err(HarmonySpecError::InvalidScaleDegree { degree });
        }
        let major_semitones: [i8; 7] = [0, 2, 4, 5, 7, 9, 11];
        let minor_semitones: [i8; 7] = [0, 2, 3, 5, 7, 8, 10];
        let idx = (degree - 1) as usize;
        let base_semi = match self.mode {
            KeyMode::Major => major_semitones[idx],
            KeyMode::Minor => minor_semitones[idx],
        };
        self.tonic
            .transpose_interval(degree - 1, base_semi + alteration)
    }

    pub fn leading_tone(self) -> Result<PitchClass, HarmonySpecError> {
        self.tonic.transpose_interval(6, 11)
    }

    pub fn diatonic_pitch_for_letter(
        self,
        letter: PitchLetter,
    ) -> Result<PitchClass, HarmonySpecError> {
        let tonic_idx = self.tonic.letter.diatonic_index();
        let target_idx = letter.diatonic_index();
        let steps = (target_idx + 7 - tonic_idx) % 7;
        self.scale_degree_pitch(steps + 1, 0)
    }

    pub fn secondary_key(
        self,
        target_degree: u8,
        target_alteration: i8,
        target_mode: KeyMode,
    ) -> Result<Self, HarmonySpecError> {
        let new_tonic = self.scale_degree_pitch(target_degree, target_alteration)?;
        Ok(Self {
            tonic: new_tonic,
            mode: target_mode,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarmonySpecError {
    EmptyInput {
        context: &'static str,
    },
    InvalidPitchName {
        raw: String,
    },
    AccidentalOutOfRange {
        letter: PitchLetter,
        semitone_offset: i8,
    },
    InvalidFigureInterval {
        raw: String,
        reason: String,
    },
    ConflictingFigureAccidental {
        interval: u8,
        detail: String,
    },
    InvalidRomanNumeral {
        raw: String,
        reason: String,
    },
    InvalidScaleDegree {
        degree: u8,
    },
    InvalidChordSymbol {
        raw: String,
        reason: String,
    },
    UnsupportedConversion {
        reason: String,
    },
}

impl Display for HarmonySpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput { context } => write!(f, "{}输入为空，无法解析有效和声标记", context),
            Self::InvalidPitchName { raw } => {
                write!(f, "无效音名“{}”，仅支持标准音级字母与升降还原记号", raw)
            }
            Self::AccidentalOutOfRange {
                letter,
                semitone_offset,
            } => write!(
                f,
                "音级 {} 的变音偏移量 {} 超出重降到重升范围",
                letter, semitone_offset
            ),
            Self::InvalidFigureInterval { raw, reason } => {
                write!(f, "数字低音标记“{}”无效：{}", raw, reason)
            }
            Self::ConflictingFigureAccidental { interval, detail } => {
                write!(f, "数字低音第 {} 度存在冲突变音标记：{}", interval, detail)
            }
            Self::InvalidRomanNumeral { raw, reason } => {
                write!(f, "罗马数字和声标记“{}”无效：{}", raw, reason)
            }
            Self::InvalidScaleDegree { degree } => {
                write!(f, "调式音级 {} 超出有效范围（应为 1 至 7）", degree)
            }
            Self::InvalidChordSymbol { raw, reason } => {
                write!(f, "和弦记号“{}”无效：{}", raw, reason)
            }
            Self::UnsupportedConversion { reason } => {
                write!(f, "无法完成和声结构转换：{}", reason)
            }
        }
    }
}

impl Error for HarmonySpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FigureAccidentalPosition {
    Prefix,
    Suffix,
    Standalone,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FigureIntervalEntry {
    pub interval: u8,
    pub accidental: Option<Accidental>,
    pub accidental_position: Option<FigureAccidentalPosition>,
    pub slashed: bool,
    pub continuation: bool,
    pub resolution_target: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassInversionKind {
    RootTriad,
    FirstInversionTriad,
    SecondInversionTriad,
    RootSeventh,
    FirstInversionSeventh,
    SecondInversionSeventh,
    ThirdInversionSeventh,
    SuspensionOrExtended,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FiguredBassSymbol {
    pub entries: Vec<FigureIntervalEntry>,
    pub has_continuation_line: bool,
}

impl FiguredBassSymbol {
    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
            has_continuation_line: false,
        }
    }

    pub fn parse(input: &str) -> Result<Self, HarmonySpecError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(Self::empty());
        }

        let mut tokens: Vec<String> = Vec::new();
        let mut current = String::new();
        let chars: Vec<char> = trimmed.chars().collect();
        let mut idx = 0;
        while idx < chars.len() {
            let ch = chars[idx];
            if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' || ch == ',' {
                if !current.is_empty() {
                    tokens.push(current.clone());
                    current.clear();
                }
                idx += 1;
                continue;
            }
            if ch == '/' {
                let next_is_sep_or_end = idx + 1 >= chars.len()
                    || matches!(chars[idx + 1], ' ' | '\t' | '\n' | '\r' | ',');
                let prev_is_digit = current.chars().last().is_some_and(|c| c.is_ascii_digit());
                if prev_is_digit && next_is_sep_or_end {
                    current.push('/');
                } else if !current.is_empty() {
                    tokens.push(current.clone());
                    current.clear();
                } else {
                    return Err(HarmonySpecError::InvalidFigureInterval {
                        raw: trimmed.to_string(),
                        reason: "斜杠分隔符缺少前置数字".to_string(),
                    });
                }
                idx += 1;
                continue;
            }
            current.push(ch);
            idx += 1;
        }
        if !current.is_empty() {
            tokens.push(current);
        }

        let mut entries = Vec::new();
        let mut has_continuation_line = false;

        for token in tokens {
            if token == "-" || token == "_" || token == "—" {
                has_continuation_line = true;
                continue;
            }
            let entry = parse_single_figure_token(&token)?;
            if entry.continuation {
                has_continuation_line = true;
            }
            entries.push(entry);
        }

        let symbol = Self {
            entries,
            has_continuation_line,
        };
        symbol.validate()?;
        Ok(symbol.normalize())
    }

    pub fn validate(&self) -> Result<(), HarmonySpecError> {
        let mut seen: BTreeMap<u8, (Option<Accidental>, bool)> = BTreeMap::new();
        for entry in &self.entries {
            if !(2..=13).contains(&entry.interval) {
                return Err(HarmonySpecError::InvalidFigureInterval {
                    raw: entry.interval.to_string(),
                    reason: "数字低音音程必须在 2 至 13 之间".to_string(),
                });
            }
            if let Some(target) = entry.resolution_target
                && !(1..=13).contains(&target)
            {
                return Err(HarmonySpecError::InvalidFigureInterval {
                    raw: format!("{}-{}", entry.interval, target),
                    reason: "延留解决目标音程必须在 1 至 13 之间".to_string(),
                });
            }
            if entry.slashed
                && matches!(
                    entry.accidental,
                    Some(Accidental::Flat | Accidental::DoubleFlat)
                )
            {
                return Err(HarmonySpecError::ConflictingFigureAccidental {
                    interval: entry.interval,
                    detail: "斜杠升半音记号不能与降号同时出现".to_string(),
                });
            }
            if let Some((prev_acc, prev_slashed)) = seen.get(&entry.interval) {
                if *prev_acc != entry.accidental || *prev_slashed != entry.slashed {
                    return Err(HarmonySpecError::ConflictingFigureAccidental {
                        interval: entry.interval,
                        detail: "同一音程重复出现且变音记号不一致".to_string(),
                    });
                }
            } else {
                seen.insert(entry.interval, (entry.accidental, entry.slashed));
            }
        }
        Ok(())
    }

    pub fn normalize(&self) -> Self {
        let mut dedup: BTreeMap<u8, FigureIntervalEntry> = BTreeMap::new();
        for entry in &self.entries {
            let mut normalized = entry.clone();
            if normalized.slashed && normalized.accidental.is_none() {
                normalized.accidental = Some(Accidental::Sharp);
                normalized.accidental_position = Some(FigureAccidentalPosition::Suffix);
            }
            dedup.entry(normalized.interval).or_insert(normalized);
        }
        let mut list: Vec<FigureIntervalEntry> = dedup.into_values().collect();
        list.sort_by(|a, b| b.interval.cmp(&a.interval));

        let intervals: Vec<u8> = list.iter().map(|e| e.interval).collect();
        let all_unmodified = list.iter().all(|e| {
            e.accidental.is_none() && !e.slashed && e.resolution_target.is_none() && !e.continuation
        });

        if all_unmodified {
            let shorthand: Option<Vec<u8>> = match intervals.as_slice() {
                [5, 3] => Some(vec![5, 3]),
                [6, 3] => Some(vec![6]),
                [7, 5, 3] | [7, 5] | [7, 3] => Some(vec![7]),
                [6, 5, 3] => Some(vec![6, 5]),
                [6, 4, 3] => Some(vec![4, 3]),
                [6, 4, 2] | [2] => Some(vec![4, 2]),
                _ => None,
            };
            if let Some(keep) = shorthand {
                list = keep
                    .into_iter()
                    .map(|iv| FigureIntervalEntry {
                        interval: iv,
                        accidental: None,
                        accidental_position: None,
                        slashed: false,
                        continuation: false,
                        resolution_target: None,
                    })
                    .collect();
            }
        }

        let has_continuation_line =
            self.has_continuation_line || list.iter().any(|e| e.continuation);
        Self {
            entries: list,
            has_continuation_line,
        }
    }

    pub fn inversion_kind(&self) -> FiguredBassInversionKind {
        if self
            .entries
            .iter()
            .any(|e| e.resolution_target.is_some() || e.interval >= 8)
        {
            return FiguredBassInversionKind::SuspensionOrExtended;
        }
        let intervals: Vec<u8> = self.entries.iter().map(|e| e.interval).collect();
        match intervals.as_slice() {
            [] | [3] | [5] | [5, 3] => FiguredBassInversionKind::RootTriad,
            [6] | [6, 3] => FiguredBassInversionKind::FirstInversionTriad,
            [6, 4] => FiguredBassInversionKind::SecondInversionTriad,
            [7] | [7, 5] | [7, 3] | [7, 5, 3] => FiguredBassInversionKind::RootSeventh,
            [6, 5] | [6, 5, 3] => FiguredBassInversionKind::FirstInversionSeventh,
            [4, 3] | [6, 4, 3] => FiguredBassInversionKind::SecondInversionSeventh,
            [4, 2] | [2] | [6, 4, 2] => FiguredBassInversionKind::ThirdInversionSeventh,
            _ => FiguredBassInversionKind::Custom,
        }
    }

    pub fn canonical_string(&self) -> String {
        if self.entries.is_empty() {
            if self.has_continuation_line {
                return "-".to_string();
            }
            return String::new();
        }
        let mut parts = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            let mut part = String::new();
            if entry.interval == 3
                && entry.accidental_position == Some(FigureAccidentalPosition::Standalone)
                && let Some(acc) = entry.accidental
            {
                part.push_str(acc.explicit_figure_symbol());
            } else {
                if let Some(acc) = entry.accidental
                    && !entry.slashed
                {
                    part.push_str(acc.explicit_figure_symbol());
                }
                part.push_str(&entry.interval.to_string());
                if entry.slashed {
                    part.push('+');
                }
            }
            if let Some(target) = entry.resolution_target {
                part.push('-');
                part.push_str(&target.to_string());
            } else if entry.continuation {
                part.push('-');
            }
            parts.push(part);
        }
        let mut out = parts.join("/");
        if self.has_continuation_line && !self.entries.iter().any(|e| e.continuation) {
            out.push('-');
        }
        out
    }

    pub fn realize_pitches(
        &self,
        key: &KeySignature,
        bass: PitchClass,
    ) -> Result<Vec<PitchClass>, HarmonySpecError> {
        let mut required_intervals: BTreeMap<u8, Option<Accidental>> = BTreeMap::new();
        match self.inversion_kind() {
            FiguredBassInversionKind::RootTriad => {
                required_intervals.insert(3, None);
                required_intervals.insert(5, None);
            }
            FiguredBassInversionKind::FirstInversionTriad => {
                required_intervals.insert(3, None);
                required_intervals.insert(6, None);
            }
            FiguredBassInversionKind::SecondInversionTriad => {
                required_intervals.insert(4, None);
                required_intervals.insert(6, None);
            }
            FiguredBassInversionKind::RootSeventh => {
                required_intervals.insert(3, None);
                required_intervals.insert(5, None);
                required_intervals.insert(7, None);
            }
            FiguredBassInversionKind::FirstInversionSeventh => {
                required_intervals.insert(3, None);
                required_intervals.insert(5, None);
                required_intervals.insert(6, None);
            }
            FiguredBassInversionKind::SecondInversionSeventh => {
                required_intervals.insert(3, None);
                required_intervals.insert(4, None);
                required_intervals.insert(6, None);
            }
            FiguredBassInversionKind::ThirdInversionSeventh => {
                required_intervals.insert(2, None);
                required_intervals.insert(4, None);
                required_intervals.insert(6, None);
            }
            FiguredBassInversionKind::SuspensionOrExtended | FiguredBassInversionKind::Custom => {
                for entry in &self.entries {
                    required_intervals.insert(entry.interval, entry.accidental);
                }
            }
        }

        for entry in &self.entries {
            let acc_override = if entry.slashed && entry.accidental.is_none() {
                Some(Accidental::Sharp)
            } else {
                entry.accidental
            };
            required_intervals.insert(entry.interval, acc_override);
        }

        let mut pitches = vec![bass];
        for (interval, acc_override) in required_intervals {
            let diatonic_steps = (interval - 1) % 7;
            let target_letter =
                PitchLetter::from_diatonic_index(bass.letter.diatonic_index() + diatonic_steps);
            let diatonic_pitch = key.diatonic_pitch_for_letter(target_letter)?;
            let final_pitch = match acc_override {
                None => diatonic_pitch,
                Some(Accidental::Natural) => PitchClass::natural(target_letter),
                Some(acc) => {
                    if self
                        .entries
                        .iter()
                        .any(|e| e.interval == interval && e.slashed)
                    {
                        let new_offset = diatonic_pitch.accidental.semitone_offset() + 1;
                        let new_acc = match Accidental::from_semitone_offset(new_offset) {
                            Some(a) => a,
                            None => {
                                return Err(HarmonySpecError::AccidentalOutOfRange {
                                    letter: target_letter,
                                    semitone_offset: new_offset,
                                });
                            }
                        };
                        PitchClass::new(target_letter, new_acc)
                    } else {
                        PitchClass::new(target_letter, acc)
                    }
                }
            };
            pitches.push(final_pitch);
        }
        Ok(pitches)
    }
}

fn parse_accidental_prefix(s: &str) -> (Option<Accidental>, &str) {
    if let Some(rest) = s.strip_prefix("##") {
        (Some(Accidental::DoubleSharp), rest)
    } else if let Some(rest) = s.strip_prefix("𝄪") {
        (Some(Accidental::DoubleSharp), rest)
    } else if let Some(rest) = s.strip_prefix("bb") {
        (Some(Accidental::DoubleFlat), rest)
    } else if let Some(rest) = s.strip_prefix("𝄫") {
        (Some(Accidental::DoubleFlat), rest)
    } else if let Some(rest) = s.strip_prefix('#').or_else(|| s.strip_prefix('♯')) {
        (Some(Accidental::Sharp), rest)
    } else if let Some(rest) = s.strip_prefix('b').or_else(|| s.strip_prefix('♭')) {
        (Some(Accidental::Flat), rest)
    } else if let Some(rest) = s.strip_prefix('♮') {
        (Some(Accidental::Natural), rest)
    } else {
        (None, s)
    }
}

fn parse_accidental_suffix(s: &str) -> (Option<Accidental>, &str) {
    if let Some(rest) = s.strip_suffix("##") {
        (Some(Accidental::DoubleSharp), rest)
    } else if let Some(rest) = s.strip_suffix("𝄪") {
        (Some(Accidental::DoubleSharp), rest)
    } else if let Some(rest) = s.strip_suffix("bb") {
        (Some(Accidental::DoubleFlat), rest)
    } else if let Some(rest) = s.strip_suffix("𝄫") {
        (Some(Accidental::DoubleFlat), rest)
    } else if let Some(rest) = s.strip_suffix('#').or_else(|| s.strip_suffix('♯')) {
        (Some(Accidental::Sharp), rest)
    } else if let Some(rest) = s.strip_suffix('b').or_else(|| s.strip_suffix('♭')) {
        (Some(Accidental::Flat), rest)
    } else if let Some(rest) = s.strip_suffix('♮') {
        (Some(Accidental::Natural), rest)
    } else {
        (None, s)
    }
}

fn parse_single_figure_token(token: &str) -> Result<FigureIntervalEntry, HarmonySpecError> {
    let raw = token.trim();
    if raw.is_empty() {
        return Err(HarmonySpecError::EmptyInput {
            context: "数字低音项解析",
        });
    }

    let standalone_acc = match raw {
        "#" | "♯" => Some(Accidental::Sharp),
        "##" | "𝄪" => Some(Accidental::DoubleSharp),
        "b" | "♭" => Some(Accidental::Flat),
        "bb" | "𝄫" => Some(Accidental::DoubleFlat),
        "♮" => Some(Accidental::Natural),
        _ => None,
    };
    if let Some(acc) = standalone_acc {
        return Ok(FigureIntervalEntry {
            interval: 3,
            accidental: Some(acc),
            accidental_position: Some(FigureAccidentalPosition::Standalone),
            slashed: false,
            continuation: false,
            resolution_target: None,
        });
    }

    let mut work = raw;
    let mut continuation = false;
    let mut resolution_target = None;

    if let Some(stripped) = work.strip_suffix('-').or_else(|| work.strip_suffix('_')) {
        continuation = true;
        work = stripped;
    } else if let Some(dash_pos) = work.find('-') {
        let left = &work[..dash_pos];
        let right = &work[dash_pos + 1..];
        if !left.is_empty() && !right.is_empty() {
            let target_val = match right.parse::<u8>() {
                Ok(v) => v,
                Err(_) => {
                    return Err(HarmonySpecError::InvalidFigureInterval {
                        raw: raw.to_string(),
                        reason: "延留解决目标不是有效数字".to_string(),
                    });
                }
            };
            resolution_target = Some(target_val);
            work = left;
        }
    }

    let mut slashed = false;
    if let Some(stripped) = work.strip_suffix('/').or_else(|| work.strip_suffix('+')) {
        slashed = true;
        work = stripped;
    }

    let (prefix_acc, after_prefix) = parse_accidental_prefix(work);
    let (suffix_acc, digits_part) = parse_accidental_suffix(after_prefix);

    if prefix_acc.is_some() && suffix_acc.is_some() {
        return Err(HarmonySpecError::InvalidFigureInterval {
            raw: raw.to_string(),
            reason: "同一数字前后同时出现变音记号".to_string(),
        });
    }

    if digits_part.is_empty() || !digits_part.chars().all(|c| c.is_ascii_digit()) {
        return Err(HarmonySpecError::InvalidFigureInterval {
            raw: raw.to_string(),
            reason: "包含无法识别的数字低音字符".to_string(),
        });
    }

    let interval = match digits_part.parse::<u8>() {
        Ok(v) => v,
        Err(_) => {
            return Err(HarmonySpecError::InvalidFigureInterval {
                raw: raw.to_string(),
                reason: "数字低音音程数值溢出".to_string(),
            });
        }
    };

    let (accidental, accidental_position) = if let Some(acc) = prefix_acc {
        (Some(acc), Some(FigureAccidentalPosition::Prefix))
    } else if let Some(acc) = suffix_acc {
        (Some(acc), Some(FigureAccidentalPosition::Suffix))
    } else {
        (None, None)
    };

    Ok(FigureIntervalEntry {
        interval,
        accidental,
        accidental_position,
        slashed,
        continuation,
        resolution_target,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RomanNumeralQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    DominantSeventh,
    MajorSeventh,
    MinorSeventh,
    HalfDiminishedSeventh,
    DiminishedSeventh,
    AugmentedMajorSeventh,
    Neapolitan,
    ItalianAugmentedSixth,
    FrenchAugmentedSixth,
    GermanAugmentedSixth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RomanInversion {
    Root,
    First,
    Second,
    Third,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SecondaryFunction {
    pub target_degree: u8,
    pub target_alteration: i8,
    pub target_mode: KeyMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RomanNumeralSymbol {
    pub degree: u8,
    pub degree_alteration: i8,
    pub quality: RomanNumeralQuality,
    pub inversion: RomanInversion,
    pub is_seventh: bool,
    pub secondary: Option<SecondaryFunction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedHarmony {
    pub root: PitchClass,
    pub bass: PitchClass,
    pub tones: Vec<PitchClass>,
    pub pitch_class_set: BTreeSet<u8>,
}

impl RomanNumeralSymbol {
    pub fn parse(input: &str) -> Result<Self, HarmonySpecError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(HarmonySpecError::EmptyInput {
                context: "罗马数字和声解析",
            });
        }

        let (primary_part, secondary_part) = split_roman_secondary(trimmed);
        let secondary = match secondary_part {
            Some(sec) => Some(parse_secondary_target(sec)?),
            None => None,
        };

        if let Some(special) = parse_special_roman(primary_part)? {
            let mut sym = special;
            sym.secondary = secondary;
            return Ok(sym);
        }

        let (deg_alt, after_alt) = parse_roman_alteration(primary_part);
        let (degree, is_upper, after_numeral) = parse_roman_digits(after_alt, trimmed)?;
        let (quality_marker, after_quality) = parse_roman_quality_marker(after_numeral);
        let (inversion, is_seventh) = parse_roman_inversion(after_quality, trimmed)?;

        if inversion == RomanInversion::Third && !is_seventh {
            return Err(HarmonySpecError::InvalidRomanNumeral {
                raw: trimmed.to_string(),
                reason: "三和弦不支持第三转位（4/2）".to_string(),
            });
        }

        let quality = resolve_roman_quality(is_upper, quality_marker, is_seventh, degree, trimmed)?;

        Ok(Self {
            degree,
            degree_alteration: deg_alt,
            quality,
            inversion,
            is_seventh,
            secondary,
        })
    }

    pub fn interval_set(&self) -> BTreeSet<u8> {
        let intervals: &[u8] = match self.quality {
            RomanNumeralQuality::Major | RomanNumeralQuality::Neapolitan => &[0, 4, 7],
            RomanNumeralQuality::Minor => &[0, 3, 7],
            RomanNumeralQuality::Diminished => &[0, 3, 6],
            RomanNumeralQuality::Augmented => &[0, 4, 8],
            RomanNumeralQuality::DominantSeventh => &[0, 4, 7, 10],
            RomanNumeralQuality::MajorSeventh => &[0, 4, 7, 11],
            RomanNumeralQuality::MinorSeventh => &[0, 3, 7, 10],
            RomanNumeralQuality::HalfDiminishedSeventh => &[0, 3, 6, 10],
            RomanNumeralQuality::DiminishedSeventh => &[0, 3, 6, 9],
            RomanNumeralQuality::AugmentedMajorSeventh => &[0, 4, 8, 11],
            RomanNumeralQuality::ItalianAugmentedSixth => &[0, 4, 10],
            RomanNumeralQuality::FrenchAugmentedSixth => &[0, 4, 6, 10],
            RomanNumeralQuality::GermanAugmentedSixth => &[0, 4, 7, 10],
        };
        intervals.iter().copied().collect()
    }

    pub fn to_figured_bass(&self) -> FiguredBassSymbol {
        if matches!(
            self.quality,
            RomanNumeralQuality::ItalianAugmentedSixth
                | RomanNumeralQuality::FrenchAugmentedSixth
                | RomanNumeralQuality::GermanAugmentedSixth
        ) {
            return FiguredBassSymbol {
                entries: vec![FigureIntervalEntry {
                    interval: 6,
                    accidental: Some(Accidental::Sharp),
                    accidental_position: Some(FigureAccidentalPosition::Prefix),
                    slashed: false,
                    continuation: false,
                    resolution_target: None,
                }],
                has_continuation_line: false,
            };
        }
        let intervals: Vec<u8> = match (self.is_seventh, self.inversion) {
            (false, RomanInversion::Root) => vec![],
            (false, RomanInversion::First) => vec![6],
            (false, RomanInversion::Second) => vec![6, 4],
            (false, RomanInversion::Third) => vec![6, 4],
            (true, RomanInversion::Root) => vec![7],
            (true, RomanInversion::First) => vec![6, 5],
            (true, RomanInversion::Second) => vec![4, 3],
            (true, RomanInversion::Third) => vec![4, 2],
        };
        FiguredBassSymbol {
            entries: intervals
                .into_iter()
                .map(|iv| FigureIntervalEntry {
                    interval: iv,
                    accidental: None,
                    accidental_position: None,
                    slashed: false,
                    continuation: false,
                    resolution_target: None,
                })
                .collect(),
            has_continuation_line: false,
        }
    }

    pub fn realize_harmony(&self, key: &KeySignature) -> Result<RealizedHarmony, HarmonySpecError> {
        let effective_key = match self.secondary {
            Some(sec) => {
                key.secondary_key(sec.target_degree, sec.target_alteration, sec.target_mode)?
            }
            None => *key,
        };

        if matches!(
            self.quality,
            RomanNumeralQuality::ItalianAugmentedSixth
                | RomanNumeralQuality::FrenchAugmentedSixth
                | RomanNumeralQuality::GermanAugmentedSixth
        ) {
            let bass = effective_key.tonic.transpose_interval(5, 8)?;
            let tonic = effective_key.tonic;
            let aug_sixth = effective_key.tonic.transpose_interval(3, 6)?;
            let mut tones = vec![bass, tonic, aug_sixth];
            if self.quality == RomanNumeralQuality::FrenchAugmentedSixth {
                tones.push(effective_key.tonic.transpose_interval(1, 2)?);
            } else if self.quality == RomanNumeralQuality::GermanAugmentedSixth {
                tones.push(effective_key.tonic.transpose_interval(2, 3)?);
            }
            let pitch_class_set = tones.iter().map(|p| p.semitone()).collect();
            return Ok(RealizedHarmony {
                root: bass,
                bass,
                tones,
                pitch_class_set,
            });
        }

        let root = if self.quality == RomanNumeralQuality::Neapolitan {
            effective_key.tonic.transpose_interval(1, 1)?
        } else if self.degree == 7
            && effective_key.mode == KeyMode::Minor
            && self.degree_alteration == 0
            && matches!(
                self.quality,
                RomanNumeralQuality::Diminished
                    | RomanNumeralQuality::DiminishedSeventh
                    | RomanNumeralQuality::HalfDiminishedSeventh
            )
        {
            effective_key.leading_tone()?
        } else {
            effective_key.scale_degree_pitch(self.degree, self.degree_alteration)?
        };

        let chord_steps: Vec<(u8, i8)> = match self.quality {
            RomanNumeralQuality::Major | RomanNumeralQuality::Neapolitan => {
                vec![(0, 0), (2, 4), (4, 7)]
            }
            RomanNumeralQuality::Minor => vec![(0, 0), (2, 3), (4, 7)],
            RomanNumeralQuality::Diminished => vec![(0, 0), (2, 3), (4, 6)],
            RomanNumeralQuality::Augmented => vec![(0, 0), (2, 4), (4, 8)],
            RomanNumeralQuality::DominantSeventh => vec![(0, 0), (2, 4), (4, 7), (6, 10)],
            RomanNumeralQuality::MajorSeventh => vec![(0, 0), (2, 4), (4, 7), (6, 11)],
            RomanNumeralQuality::MinorSeventh => vec![(0, 0), (2, 3), (4, 7), (6, 10)],
            RomanNumeralQuality::HalfDiminishedSeventh => vec![(0, 0), (2, 3), (4, 6), (6, 10)],
            RomanNumeralQuality::DiminishedSeventh => vec![(0, 0), (2, 3), (4, 6), (6, 9)],
            RomanNumeralQuality::AugmentedMajorSeventh => vec![(0, 0), (2, 4), (4, 8), (6, 11)],
            RomanNumeralQuality::ItalianAugmentedSixth
            | RomanNumeralQuality::FrenchAugmentedSixth
            | RomanNumeralQuality::GermanAugmentedSixth => vec![(0, 0)],
        };

        let mut tones = Vec::with_capacity(chord_steps.len());
        for (steps, semis) in chord_steps {
            tones.push(root.transpose_interval(steps, semis)?);
        }

        let bass_idx = match self.inversion {
            RomanInversion::Root => 0,
            RomanInversion::First => 1,
            RomanInversion::Second => 2,
            RomanInversion::Third => 3,
        };
        let bass = match tones.get(bass_idx) {
            Some(p) => *p,
            None => root,
        };
        let pitch_class_set = tones.iter().map(|p| p.semitone()).collect();

        Ok(RealizedHarmony {
            root,
            bass,
            tones,
            pitch_class_set,
        })
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        match self.quality {
            RomanNumeralQuality::Neapolitan => {
                out.push('N');
                if self.inversion == RomanInversion::First {
                    out.push('6');
                }
            }
            RomanNumeralQuality::ItalianAugmentedSixth => out.push_str("It+6"),
            RomanNumeralQuality::FrenchAugmentedSixth => out.push_str("Fr+6"),
            RomanNumeralQuality::GermanAugmentedSixth => out.push_str("Ger+6"),
            _ => {
                if self.degree_alteration < 0 {
                    out.push('b');
                } else if self.degree_alteration > 0 {
                    out.push('#');
                }
                let is_upper = matches!(
                    self.quality,
                    RomanNumeralQuality::Major
                        | RomanNumeralQuality::Augmented
                        | RomanNumeralQuality::DominantSeventh
                        | RomanNumeralQuality::MajorSeventh
                        | RomanNumeralQuality::AugmentedMajorSeventh
                );
                out.push_str(roman_degree_str(self.degree, is_upper));
                match self.quality {
                    RomanNumeralQuality::Diminished | RomanNumeralQuality::DiminishedSeventh => {
                        out.push('°');
                    }
                    RomanNumeralQuality::HalfDiminishedSeventh => {
                        out.push('ø');
                    }
                    RomanNumeralQuality::Augmented => {
                        out.push('+');
                    }
                    RomanNumeralQuality::AugmentedMajorSeventh => {
                        out.push_str("+M");
                    }
                    RomanNumeralQuality::MajorSeventh => {
                        out.push('M');
                    }
                    _ => {}
                }
                match (self.is_seventh, self.inversion) {
                    (false, RomanInversion::Root) => {}
                    (false, RomanInversion::First) => out.push('6'),
                    (false, RomanInversion::Second) => out.push_str("6/4"),
                    (false, RomanInversion::Third) => out.push_str("6/4"),
                    (true, RomanInversion::Root) => out.push('7'),
                    (true, RomanInversion::First) => out.push_str("6/5"),
                    (true, RomanInversion::Second) => out.push_str("4/3"),
                    (true, RomanInversion::Third) => out.push_str("4/2"),
                }
            }
        }

        if let Some(sec) = self.secondary {
            out.push('/');
            if sec.target_alteration < 0 {
                out.push('b');
            } else if sec.target_alteration > 0 {
                out.push('#');
            }
            out.push_str(roman_degree_str(
                sec.target_degree,
                sec.target_mode == KeyMode::Major,
            ));
        }

        out
    }
}

fn split_roman_secondary(input: &str) -> (&str, Option<&str>) {
    let bytes = input.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'/' {
            let right = &input[idx + 1..];
            if right
                .chars()
                .next()
                .is_some_and(|c| matches!(c, 'I' | 'V' | 'i' | 'v' | 'b' | '#' | '♭' | '♯'))
            {
                return (&input[..idx], Some(right));
            }
        }
    }
    (input, None)
}

fn parse_secondary_target(input: &str) -> Result<SecondaryFunction, HarmonySpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(HarmonySpecError::InvalidRomanNumeral {
            raw: input.to_string(),
            reason: "副功能目标音级为空".to_string(),
        });
    }
    let (alt, rest) = parse_roman_alteration(trimmed);
    let (degree, is_upper, tail) = parse_roman_digits(rest, input)?;
    if !tail.is_empty() {
        return Err(HarmonySpecError::InvalidRomanNumeral {
            raw: input.to_string(),
            reason: "副功能目标包含多余字符".to_string(),
        });
    }
    if degree == 1 && alt == 0 {
        return Err(HarmonySpecError::InvalidRomanNumeral {
            raw: input.to_string(),
            reason: "副属或副导和弦目标不应为主音 I".to_string(),
        });
    }
    Ok(SecondaryFunction {
        target_degree: degree,
        target_alteration: alt,
        target_mode: if is_upper {
            KeyMode::Major
        } else {
            KeyMode::Minor
        },
    })
}

fn parse_special_roman(input: &str) -> Result<Option<RomanNumeralSymbol>, HarmonySpecError> {
    match input {
        "N" => Ok(Some(RomanNumeralSymbol {
            degree: 2,
            degree_alteration: -1,
            quality: RomanNumeralQuality::Neapolitan,
            inversion: RomanInversion::Root,
            is_seventh: false,
            secondary: None,
        })),
        "N6" => Ok(Some(RomanNumeralSymbol {
            degree: 2,
            degree_alteration: -1,
            quality: RomanNumeralQuality::Neapolitan,
            inversion: RomanInversion::First,
            is_seventh: false,
            secondary: None,
        })),
        "It+6" | "It6" => Ok(Some(RomanNumeralSymbol {
            degree: 6,
            degree_alteration: -1,
            quality: RomanNumeralQuality::ItalianAugmentedSixth,
            inversion: RomanInversion::First,
            is_seventh: false,
            secondary: None,
        })),
        "Fr+6" | "Fr6" | "Fr4/3" => Ok(Some(RomanNumeralSymbol {
            degree: 6,
            degree_alteration: -1,
            quality: RomanNumeralQuality::FrenchAugmentedSixth,
            inversion: RomanInversion::Second,
            is_seventh: true,
            secondary: None,
        })),
        "Ger+6" | "Ger6" | "Ger6/5" => Ok(Some(RomanNumeralSymbol {
            degree: 6,
            degree_alteration: -1,
            quality: RomanNumeralQuality::GermanAugmentedSixth,
            inversion: RomanInversion::First,
            is_seventh: true,
            secondary: None,
        })),
        _ => Ok(None),
    }
}

fn parse_roman_alteration(input: &str) -> (i8, &str) {
    if let Some(rest) = input.strip_prefix('b').or_else(|| input.strip_prefix('♭')) {
        (-1, rest)
    } else if let Some(rest) = input.strip_prefix('#').or_else(|| input.strip_prefix('♯')) {
        (1, rest)
    } else {
        (0, input)
    }
}

fn parse_roman_digits<'a>(
    input: &'a str,
    full_raw: &str,
) -> Result<(u8, bool, &'a str), HarmonySpecError> {
    let candidates: [(&str, u8, bool); 14] = [
        ("VII", 7, true),
        ("vii", 7, false),
        ("III", 3, true),
        ("iii", 3, false),
        ("VI", 6, true),
        ("vi", 6, false),
        ("IV", 4, true),
        ("iv", 4, false),
        ("II", 2, true),
        ("ii", 2, false),
        ("V", 5, true),
        ("v", 5, false),
        ("I", 1, true),
        ("i", 1, false),
    ];
    for (prefix, degree, is_upper) in candidates {
        if let Some(rest) = input.strip_prefix(prefix) {
            return Ok((degree, is_upper, rest));
        }
    }
    Err(HarmonySpecError::InvalidRomanNumeral {
        raw: full_raw.to_string(),
        reason: "缺少有效的罗马数字音级（I 至 VII）".to_string(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RomanQualityMarker {
    None,
    Diminished,
    HalfDiminished,
    Augmented,
    MajorSeventh,
    AugmentedMajorSeventh,
}

fn parse_roman_quality_marker(input: &str) -> (RomanQualityMarker, &str) {
    if let Some(rest) = input
        .strip_prefix("+M")
        .or_else(|| input.strip_prefix("+maj"))
    {
        (RomanQualityMarker::AugmentedMajorSeventh, rest)
    } else if let Some(rest) = input.strip_prefix('ø').or_else(|| input.strip_prefix("%")) {
        (RomanQualityMarker::HalfDiminished, rest)
    } else if let Some(rest) = input.strip_prefix('°').or_else(|| input.strip_prefix('o')) {
        (RomanQualityMarker::Diminished, rest)
    } else if let Some(rest) = input.strip_prefix('+') {
        (RomanQualityMarker::Augmented, rest)
    } else if let Some(rest) = input
        .strip_prefix("maj")
        .or_else(|| input.strip_prefix('M'))
        .or_else(|| input.strip_prefix('Δ'))
    {
        (RomanQualityMarker::MajorSeventh, rest)
    } else {
        (RomanQualityMarker::None, input)
    }
}

fn parse_roman_inversion(
    input: &str,
    full_raw: &str,
) -> Result<(RomanInversion, bool), HarmonySpecError> {
    match input {
        "" => Ok((RomanInversion::Root, false)),
        "6" => Ok((RomanInversion::First, false)),
        "6/4" | "64" => Ok((RomanInversion::Second, false)),
        "7" => Ok((RomanInversion::Root, true)),
        "6/5" | "65" => Ok((RomanInversion::First, true)),
        "4/3" | "43" => Ok((RomanInversion::Second, true)),
        "4/2" | "42" | "2" => Ok((RomanInversion::Third, true)),
        _ => Err(HarmonySpecError::InvalidRomanNumeral {
            raw: full_raw.to_string(),
            reason: format!("无法识别的转位或后缀“{}”", input),
        }),
    }
}

fn resolve_roman_quality(
    is_upper: bool,
    marker: RomanQualityMarker,
    is_seventh: bool,
    degree: u8,
    full_raw: &str,
) -> Result<RomanNumeralQuality, HarmonySpecError> {
    match (is_upper, marker, is_seventh) {
        (true, RomanQualityMarker::None, false) => Ok(RomanNumeralQuality::Major),
        (false, RomanQualityMarker::None, false) => Ok(RomanNumeralQuality::Minor),
        (false, RomanQualityMarker::Diminished, false) => Ok(RomanNumeralQuality::Diminished),
        (true, RomanQualityMarker::Augmented, false) => Ok(RomanNumeralQuality::Augmented),
        (true, RomanQualityMarker::None, true) => {
            if degree == 5 {
                Ok(RomanNumeralQuality::DominantSeventh)
            } else {
                Ok(RomanNumeralQuality::DominantSeventh)
            }
        }
        (true, RomanQualityMarker::MajorSeventh, true) => Ok(RomanNumeralQuality::MajorSeventh),
        (false, RomanQualityMarker::None, true) => Ok(RomanNumeralQuality::MinorSeventh),
        (false, RomanQualityMarker::HalfDiminished, true) => {
            Ok(RomanNumeralQuality::HalfDiminishedSeventh)
        }
        (false, RomanQualityMarker::Diminished, true) => Ok(RomanNumeralQuality::DiminishedSeventh),
        (true, RomanQualityMarker::AugmentedMajorSeventh, true) => {
            Ok(RomanNumeralQuality::AugmentedMajorSeventh)
        }
        (false, RomanQualityMarker::HalfDiminished, false) => {
            Err(HarmonySpecError::InvalidRomanNumeral {
                raw: full_raw.to_string(),
                reason: "半减符号 ø 仅适用于七和弦".to_string(),
            })
        }
        _ => Err(HarmonySpecError::InvalidRomanNumeral {
            raw: full_raw.to_string(),
            reason: "罗马数字大小写与性质记号组合不合法".to_string(),
        }),
    }
}

fn roman_degree_str(degree: u8, upper: bool) -> &'static str {
    match (degree, upper) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordTriadQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Power5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordSeventhKind {
    None,
    MinorSeventh,
    MajorSeventh,
    DiminishedSeventh,
    Sixth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordExtensionKind {
    Add9,
    Add11,
    Add13,
    Ninth,
    Eleventh,
    Thirteenth,
    SixNine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordAlterationKind {
    FlatFive,
    SharpFive,
    FlatNine,
    SharpNine,
    SharpEleven,
    FlatThirteen,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub triad: ChordTriadQuality,
    pub seventh: ChordSeventhKind,
    pub extensions: BTreeSet<ChordExtensionKind>,
    pub alterations: BTreeSet<ChordAlterationKind>,
    pub omissions: BTreeSet<u8>,
    pub slash_bass: Option<PitchClass>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordStructure {
    pub root: PitchClass,
    pub bass: PitchClass,
    pub intervals_semitones: BTreeSet<u8>,
    pub tones: Vec<PitchClass>,
    pub triad: ChordTriadQuality,
    pub seventh: ChordSeventhKind,
    pub extensions: BTreeSet<ChordExtensionKind>,
    pub alterations: BTreeSet<ChordAlterationKind>,
    pub omissions: BTreeSet<u8>,
    pub has_explicit_slash_bass: bool,
}

impl ChordStructure {
    pub fn to_chord_symbol(&self) -> ChordSymbol {
        let slash_bass = if self.has_explicit_slash_bass || self.bass != self.root {
            Some(self.bass)
        } else {
            None
        };
        ChordSymbol {
            root: self.root,
            triad: self.triad,
            seventh: self.seventh,
            extensions: self.extensions.clone(),
            alterations: self.alterations.clone(),
            omissions: self.omissions.clone(),
            slash_bass,
        }
    }
}

impl ChordSymbol {
    pub fn parse(input: &str) -> Result<Self, HarmonySpecError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(HarmonySpecError::EmptyInput {
                context: "和弦记号解析",
            });
        }

        let (chord_body, slash_bass) = split_chord_slash_bass(trimmed)?;
        let (root, mut rest) = parse_chord_root(chord_body, trimmed)?;

        let mut triad = ChordTriadQuality::Major;
        let mut seventh = ChordSeventhKind::None;
        let mut extensions = BTreeSet::new();
        let mut alterations = BTreeSet::new();
        let mut omissions = BTreeSet::new();

        if let Some(after) = rest
            .strip_prefix("mMaj")
            .or_else(|| rest.strip_prefix("minMaj"))
            .or_else(|| rest.strip_prefix("m(maj"))
        {
            triad = ChordTriadQuality::Minor;
            seventh = ChordSeventhKind::MajorSeventh;
            rest = after.trim_start_matches('7').trim_start_matches(')');
        } else if let Some(after) = rest.strip_prefix("maj").or_else(|| rest.strip_prefix('Δ')) {
            triad = ChordTriadQuality::Major;
            seventh = ChordSeventhKind::MajorSeventh;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('M') {
            if after.starts_with('7')
                || after.starts_with('9')
                || after.starts_with("11")
                || after.starts_with("13")
            {
                triad = ChordTriadQuality::Major;
                seventh = ChordSeventhKind::MajorSeventh;
                rest = after;
            } else {
                triad = ChordTriadQuality::Major;
                rest = after;
            }
        } else if let Some(after) = rest
            .strip_prefix("min")
            .or_else(|| rest.strip_prefix('m'))
            .or_else(|| rest.strip_prefix('-'))
        {
            triad = ChordTriadQuality::Minor;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("dim").or_else(|| rest.strip_prefix('°')) {
            triad = ChordTriadQuality::Diminished;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('ø') {
            triad = ChordTriadQuality::Minor;
            seventh = ChordSeventhKind::MinorSeventh;
            alterations.insert(ChordAlterationKind::FlatFive);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("aug").or_else(|| rest.strip_prefix('+')) {
            triad = ChordTriadQuality::Augmented;
            rest = after;
        }

        if let Some(after) = rest.strip_prefix("6/9") {
            seventh = ChordSeventhKind::Sixth;
            extensions.insert(ChordExtensionKind::SixNine);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("13") {
            if seventh == ChordSeventhKind::None {
                seventh = ChordSeventhKind::MinorSeventh;
            }
            extensions.insert(ChordExtensionKind::Thirteenth);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("11") {
            if seventh == ChordSeventhKind::None {
                seventh = ChordSeventhKind::MinorSeventh;
            }
            extensions.insert(ChordExtensionKind::Eleventh);
            rest = after;
        } else if let Some(after) = rest.strip_prefix('9') {
            if seventh == ChordSeventhKind::None {
                seventh = ChordSeventhKind::MinorSeventh;
            }
            extensions.insert(ChordExtensionKind::Ninth);
            rest = after;
        } else if let Some(after) = rest.strip_prefix('7') {
            if seventh == ChordSeventhKind::None {
                seventh = if triad == ChordTriadQuality::Diminished {
                    ChordSeventhKind::DiminishedSeventh
                } else {
                    ChordSeventhKind::MinorSeventh
                };
            }
            rest = after;
        } else if let Some(after) = rest.strip_prefix('6') {
            seventh = ChordSeventhKind::Sixth;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('5')
            && triad == ChordTriadQuality::Major
            && seventh == ChordSeventhKind::None
        {
            triad = ChordTriadQuality::Power5;
            rest = after;
        }

        while !rest.is_empty() {
            if let Some(after) = rest
                .strip_prefix('(')
                .or_else(|| rest.strip_prefix(')'))
                .or_else(|| rest.strip_prefix(','))
                .or_else(|| rest.strip_prefix(' '))
            {
                rest = after;
                continue;
            }
            if let Some(after) = rest.strip_prefix("sus2") {
                triad = ChordTriadQuality::Sus2;
                rest = after;
            } else if let Some(after) = rest
                .strip_prefix("sus4")
                .or_else(|| rest.strip_prefix("sus"))
            {
                triad = ChordTriadQuality::Sus4;
                rest = after;
            } else if let Some(after) = rest.strip_prefix("add9") {
                extensions.insert(ChordExtensionKind::Add9);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("add11") {
                extensions.insert(ChordExtensionKind::Add11);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("add13") {
                extensions.insert(ChordExtensionKind::Add13);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("no3") {
                omissions.insert(3);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("no5") {
                omissions.insert(5);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("alt") {
                alterations.insert(ChordAlterationKind::FlatFive);
                alterations.insert(ChordAlterationKind::SharpFive);
                alterations.insert(ChordAlterationKind::FlatNine);
                alterations.insert(ChordAlterationKind::SharpNine);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("b5").or_else(|| rest.strip_prefix("♭5"))
            {
                alterations.insert(ChordAlterationKind::FlatFive);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("#5").or_else(|| rest.strip_prefix("♯5"))
            {
                alterations.insert(ChordAlterationKind::SharpFive);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("b9").or_else(|| rest.strip_prefix("♭9"))
            {
                alterations.insert(ChordAlterationKind::FlatNine);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("#9").or_else(|| rest.strip_prefix("♯9"))
            {
                alterations.insert(ChordAlterationKind::SharpNine);
                rest = after;
            } else if let Some(after) = rest
                .strip_prefix("#11")
                .or_else(|| rest.strip_prefix("♯11"))
            {
                alterations.insert(ChordAlterationKind::SharpEleven);
                rest = after;
            } else if let Some(after) = rest
                .strip_prefix("b13")
                .or_else(|| rest.strip_prefix("♭13"))
            {
                alterations.insert(ChordAlterationKind::FlatThirteen);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("maj7") {
                seventh = ChordSeventhKind::MajorSeventh;
                rest = after;
            } else {
                return Err(HarmonySpecError::InvalidChordSymbol {
                    raw: trimmed.to_string(),
                    reason: format!("无法识别的和弦修饰符“{}”", rest),
                });
            }
        }

        Ok(Self {
            root,
            triad,
            seventh,
            extensions,
            alterations,
            omissions,
            slash_bass,
        })
    }

    pub fn to_structure(&self) -> Result<ChordStructure, HarmonySpecError> {
        let mut step_semi: Vec<(u8, i8)> = vec![(0, 0)];

        if !self.omissions.contains(&3) {
            match self.triad {
                ChordTriadQuality::Major | ChordTriadQuality::Augmented => step_semi.push((2, 4)),
                ChordTriadQuality::Minor | ChordTriadQuality::Diminished => step_semi.push((2, 3)),
                ChordTriadQuality::Sus2 => step_semi.push((1, 2)),
                ChordTriadQuality::Sus4 => step_semi.push((3, 5)),
                ChordTriadQuality::Power5 => {}
            }
        }

        let has_b5 = self.alterations.contains(&ChordAlterationKind::FlatFive);
        let has_s5 = self.alterations.contains(&ChordAlterationKind::SharpFive);
        if !self.omissions.contains(&5) {
            if has_b5 || has_s5 {
                if has_b5 {
                    step_semi.push((4, 6));
                }
                if has_s5 {
                    step_semi.push((4, 8));
                }
            } else {
                match self.triad {
                    ChordTriadQuality::Diminished => step_semi.push((4, 6)),
                    ChordTriadQuality::Augmented => step_semi.push((4, 8)),
                    _ => step_semi.push((4, 7)),
                }
            }
        }

        match self.seventh {
            ChordSeventhKind::None => {}
            ChordSeventhKind::MinorSeventh => step_semi.push((6, 10)),
            ChordSeventhKind::MajorSeventh => step_semi.push((6, 11)),
            ChordSeventhKind::DiminishedSeventh => step_semi.push((6, 9)),
            ChordSeventhKind::Sixth => step_semi.push((5, 9)),
        }

        if self.extensions.contains(&ChordExtensionKind::Add9)
            || self.extensions.contains(&ChordExtensionKind::Ninth)
            || self.extensions.contains(&ChordExtensionKind::SixNine)
        {
            step_semi.push((1, 2));
        }
        if self.extensions.contains(&ChordExtensionKind::Add11)
            || self.extensions.contains(&ChordExtensionKind::Eleventh)
        {
            if self.extensions.contains(&ChordExtensionKind::Eleventh) {
                step_semi.push((1, 2));
            }
            step_semi.push((3, 5));
        }
        if self.extensions.contains(&ChordExtensionKind::Add13)
            || self.extensions.contains(&ChordExtensionKind::Thirteenth)
        {
            if self.extensions.contains(&ChordExtensionKind::Thirteenth) {
                step_semi.push((1, 2));
            }
            step_semi.push((5, 9));
        }

        if self.alterations.contains(&ChordAlterationKind::FlatNine) {
            step_semi.push((1, 1));
        }
        if self.alterations.contains(&ChordAlterationKind::SharpNine) {
            step_semi.push((1, 3));
        }
        if self.alterations.contains(&ChordAlterationKind::SharpEleven) {
            step_semi.push((3, 6));
        }
        if self
            .alterations
            .contains(&ChordAlterationKind::FlatThirteen)
        {
            step_semi.push((5, 8));
        }

        let mut tones = Vec::new();
        let mut intervals_semitones = BTreeSet::new();
        for (steps, semis) in step_semi {
            let pitch = self.root.transpose_interval(steps, semis)?;
            if !tones.contains(&pitch) {
                tones.push(pitch);
            }
            intervals_semitones.insert(semis.rem_euclid(12) as u8);
        }

        let bass = self.slash_bass.unwrap_or(self.root);
        if let Some(sb) = self.slash_bass
            && !tones.contains(&sb)
        {
            tones.insert(0, sb);
        }

        Ok(ChordStructure {
            root: self.root,
            bass,
            intervals_semitones,
            tones,
            triad: self.triad,
            seventh: self.seventh,
            extensions: self.extensions.clone(),
            alterations: self.alterations.clone(),
            omissions: self.omissions.clone(),
            has_explicit_slash_bass: self.slash_bass.is_some(),
        })
    }

    pub fn canonical_string(&self) -> String {
        let mut out = self.root.format_canonical();
        match self.triad {
            ChordTriadQuality::Major => {}
            ChordTriadQuality::Minor => out.push('m'),
            ChordTriadQuality::Diminished => out.push_str("dim"),
            ChordTriadQuality::Augmented => out.push_str("aug"),
            ChordTriadQuality::Sus2 => {}
            ChordTriadQuality::Sus4 => {}
            ChordTriadQuality::Power5 => out.push('5'),
        }

        if self.extensions.contains(&ChordExtensionKind::SixNine) {
            out.push_str("6/9");
        } else {
            match self.seventh {
                ChordSeventhKind::None => {}
                ChordSeventhKind::MinorSeventh => {
                    if self.extensions.contains(&ChordExtensionKind::Thirteenth) {
                        out.push_str("13");
                    } else if self.extensions.contains(&ChordExtensionKind::Eleventh) {
                        out.push_str("11");
                    } else if self.extensions.contains(&ChordExtensionKind::Ninth) {
                        out.push('9');
                    } else {
                        out.push('7');
                    }
                }
                ChordSeventhKind::MajorSeventh => {
                    out.push_str("maj");
                    if self.extensions.contains(&ChordExtensionKind::Thirteenth) {
                        out.push_str("13");
                    } else if self.extensions.contains(&ChordExtensionKind::Eleventh) {
                        out.push_str("11");
                    } else if self.extensions.contains(&ChordExtensionKind::Ninth) {
                        out.push('9');
                    } else {
                        out.push('7');
                    }
                }
                ChordSeventhKind::DiminishedSeventh => out.push('7'),
                ChordSeventhKind::Sixth => out.push('6'),
            }
        }

        match self.triad {
            ChordTriadQuality::Sus2 => out.push_str("sus2"),
            ChordTriadQuality::Sus4 => out.push_str("sus4"),
            _ => {}
        }

        for ext in &self.extensions {
            match ext {
                ChordExtensionKind::Add9 => out.push_str("add9"),
                ChordExtensionKind::Add11 => out.push_str("add11"),
                ChordExtensionKind::Add13 => out.push_str("add13"),
                ChordExtensionKind::Ninth
                | ChordExtensionKind::Eleventh
                | ChordExtensionKind::Thirteenth
                | ChordExtensionKind::SixNine => {}
            }
        }

        for alt in &self.alterations {
            match alt {
                ChordAlterationKind::FlatFive => out.push_str("b5"),
                ChordAlterationKind::SharpFive => out.push_str("#5"),
                ChordAlterationKind::FlatNine => out.push_str("b9"),
                ChordAlterationKind::SharpNine => out.push_str("#9"),
                ChordAlterationKind::SharpEleven => out.push_str("#11"),
                ChordAlterationKind::FlatThirteen => out.push_str("b13"),
            }
        }

        for omit in &self.omissions {
            out.push_str(&format!("no{}", omit));
        }

        if let Some(bass) = self.slash_bass {
            out.push('/');
            out.push_str(&bass.format_canonical());
        }

        out
    }

    pub fn from_roman_numeral(
        roman: &RomanNumeralSymbol,
        key: &KeySignature,
    ) -> Result<Self, HarmonySpecError> {
        let realized = roman.realize_harmony(key)?;
        let (triad, seventh, alterations) = match roman.quality {
            RomanNumeralQuality::Major | RomanNumeralQuality::Neapolitan => (
                ChordTriadQuality::Major,
                ChordSeventhKind::None,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::Minor => (
                ChordTriadQuality::Minor,
                ChordSeventhKind::None,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::Diminished => (
                ChordTriadQuality::Diminished,
                ChordSeventhKind::None,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::Augmented => (
                ChordTriadQuality::Augmented,
                ChordSeventhKind::None,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::DominantSeventh | RomanNumeralQuality::GermanAugmentedSixth => (
                ChordTriadQuality::Major,
                ChordSeventhKind::MinorSeventh,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::MajorSeventh => (
                ChordTriadQuality::Major,
                ChordSeventhKind::MajorSeventh,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::MinorSeventh => (
                ChordTriadQuality::Minor,
                ChordSeventhKind::MinorSeventh,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::HalfDiminishedSeventh => {
                let mut alts = BTreeSet::new();
                alts.insert(ChordAlterationKind::FlatFive);
                (
                    ChordTriadQuality::Minor,
                    ChordSeventhKind::MinorSeventh,
                    alts,
                )
            }
            RomanNumeralQuality::DiminishedSeventh => (
                ChordTriadQuality::Diminished,
                ChordSeventhKind::DiminishedSeventh,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::AugmentedMajorSeventh => (
                ChordTriadQuality::Augmented,
                ChordSeventhKind::MajorSeventh,
                BTreeSet::new(),
            ),
            RomanNumeralQuality::FrenchAugmentedSixth => {
                let mut alts = BTreeSet::new();
                alts.insert(ChordAlterationKind::FlatFive);
                (
                    ChordTriadQuality::Major,
                    ChordSeventhKind::MinorSeventh,
                    alts,
                )
            }
            RomanNumeralQuality::ItalianAugmentedSixth => {
                let mut sym = Self {
                    root: realized.root,
                    triad: ChordTriadQuality::Major,
                    seventh: ChordSeventhKind::MinorSeventh,
                    extensions: BTreeSet::new(),
                    alterations: BTreeSet::new(),
                    omissions: BTreeSet::from([5]),
                    slash_bass: None,
                };
                if realized.bass != realized.root {
                    sym.slash_bass = Some(realized.bass);
                }
                return Ok(sym);
            }
        };

        let slash_bass = if realized.bass != realized.root {
            Some(realized.bass)
        } else {
            None
        };

        Ok(Self {
            root: realized.root,
            triad,
            seventh,
            extensions: BTreeSet::new(),
            alterations,
            omissions: BTreeSet::new(),
            slash_bass,
        })
    }

    pub fn to_roman_numeral(
        &self,
        key: &KeySignature,
    ) -> Result<RomanNumeralSymbol, HarmonySpecError> {
        let tonic_idx = key.tonic.letter.diatonic_index();
        let root_idx = self.root.letter.diatonic_index();
        let degree = ((root_idx + 7 - tonic_idx) % 7) + 1;
        let diatonic_root = key.scale_degree_pitch(degree, 0)?;
        let mut alt = (self.root.semitone() as i8 - diatonic_root.semitone() as i8).rem_euclid(12);
        if alt > 6 {
            alt -= 12;
        }
        if !(-1..=1).contains(&alt) {
            return Err(HarmonySpecError::UnsupportedConversion {
                reason: "和弦根音相对当前调式偏离超过一个半音，无法直接表示为标准罗马数字"
                    .to_string(),
            });
        }

        let is_half_dim = self.triad == ChordTriadQuality::Minor
            && self.seventh == ChordSeventhKind::MinorSeventh
            && self.alterations.contains(&ChordAlterationKind::FlatFive);

        let (quality, is_seventh) = if is_half_dim {
            (RomanNumeralQuality::HalfDiminishedSeventh, true)
        } else {
            match (self.triad, self.seventh) {
                (ChordTriadQuality::Major, ChordSeventhKind::None) => {
                    if degree == 2 && alt == -1 {
                        (RomanNumeralQuality::Neapolitan, false)
                    } else {
                        (RomanNumeralQuality::Major, false)
                    }
                }
                (ChordTriadQuality::Minor, ChordSeventhKind::None) => {
                    (RomanNumeralQuality::Minor, false)
                }
                (ChordTriadQuality::Diminished, ChordSeventhKind::None) => {
                    (RomanNumeralQuality::Diminished, false)
                }
                (ChordTriadQuality::Augmented, ChordSeventhKind::None) => {
                    (RomanNumeralQuality::Augmented, false)
                }
                (ChordTriadQuality::Major, ChordSeventhKind::MinorSeventh) => {
                    (RomanNumeralQuality::DominantSeventh, true)
                }
                (ChordTriadQuality::Major, ChordSeventhKind::MajorSeventh) => {
                    (RomanNumeralQuality::MajorSeventh, true)
                }
                (ChordTriadQuality::Minor, ChordSeventhKind::MinorSeventh) => {
                    (RomanNumeralQuality::MinorSeventh, true)
                }
                (ChordTriadQuality::Diminished, ChordSeventhKind::DiminishedSeventh) => {
                    (RomanNumeralQuality::DiminishedSeventh, true)
                }
                (ChordTriadQuality::Augmented, ChordSeventhKind::MajorSeventh) => {
                    (RomanNumeralQuality::AugmentedMajorSeventh, true)
                }
                _ => {
                    return Err(HarmonySpecError::UnsupportedConversion {
                        reason: "当前和弦包含挂留音或非标准七和弦结构，无法无歧义映射为罗马数字"
                            .to_string(),
                    });
                }
            }
        };

        let structure = self.to_structure()?;
        let inversion = match self.slash_bass {
            None => RomanInversion::Root,
            Some(sb) => {
                if sb.enharmonic_eq(self.root) {
                    RomanInversion::Root
                } else {
                    let mut found = None;
                    for (idx, tone) in structure.tones.iter().enumerate() {
                        if tone.enharmonic_eq(sb) {
                            found = Some(idx);
                            break;
                        }
                    }
                    match found {
                        Some(0) => RomanInversion::Root,
                        Some(1) => RomanInversion::First,
                        Some(2) => RomanInversion::Second,
                        Some(3) if is_seventh => RomanInversion::Third,
                        _ => {
                            return Err(HarmonySpecError::UnsupportedConversion {
                                reason: "斜杠低音不属于该和弦基本和弦音，无法直接转为罗马数字转位"
                                    .to_string(),
                            });
                        }
                    }
                }
            }
        };

        Ok(RomanNumeralSymbol {
            degree,
            degree_alteration: alt,
            quality,
            inversion,
            is_seventh,
            secondary: None,
        })
    }
}

fn split_chord_slash_bass(input: &str) -> Result<(&str, Option<PitchClass>), HarmonySpecError> {
    if let Some(slash_idx) = input.rfind('/') {
        let left = &input[..slash_idx];
        let right = &input[slash_idx + 1..];
        if right == "9" && left.ends_with('6') {
            return Ok((input, None));
        }
        let bass = PitchClass::parse(right).map_err(|_| HarmonySpecError::InvalidChordSymbol {
            raw: input.to_string(),
            reason: format!("斜杠低音“{}”不是有效音名", right),
        })?;
        return Ok((left, Some(bass)));
    }
    Ok((input, None))
}

fn parse_chord_root<'a>(
    input: &'a str,
    full_raw: &str,
) -> Result<(PitchClass, &'a str), HarmonySpecError> {
    let mut chars = input.chars();
    let first = match chars.next() {
        Some(ch) => ch,
        None => {
            return Err(HarmonySpecError::InvalidChordSymbol {
                raw: full_raw.to_string(),
                reason: "缺少和弦根音".to_string(),
            });
        }
    };
    let letter = match PitchLetter::from_char(first) {
        Some(l) if first.is_ascii_uppercase() => l,
        _ => {
            return Err(HarmonySpecError::InvalidChordSymbol {
                raw: full_raw.to_string(),
                reason: "和弦根音必须以大写音名 A 至 G 开头".to_string(),
            });
        }
    };
    let after_letter = chars.as_str();
    let (acc, rest) = if let Some(r) = after_letter
        .strip_prefix("##")
        .or_else(|| after_letter.strip_prefix("𝄪"))
    {
        (Accidental::DoubleSharp, r)
    } else if let Some(r) = after_letter
        .strip_prefix("bb")
        .or_else(|| after_letter.strip_prefix("𝄫"))
    {
        (Accidental::DoubleFlat, r)
    } else if let Some(r) = after_letter
        .strip_prefix('#')
        .or_else(|| after_letter.strip_prefix('♯'))
    {
        (Accidental::Sharp, r)
    } else if let Some(r) = after_letter
        .strip_prefix('b')
        .or_else(|| after_letter.strip_prefix('♭'))
    {
        (Accidental::Flat, r)
    } else {
        (Accidental::Natural, after_letter)
    };
    Ok((PitchClass::new(letter, acc), rest))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceNote {
    pub midi_pitch: u8,
    pub spelled: PitchClass,
}

impl VoiceNote {
    pub fn new(midi_pitch: u8, spelled: PitchClass) -> Self {
        Self {
            midi_pitch,
            spelled,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonicSlice {
    pub measure: u32,
    pub beat_numerator: u16,
    pub beat_denominator: u16,
    pub key: KeySignature,
    pub voices_low_to_high: Vec<VoiceNote>,
    pub figured_bass: Option<FiguredBassSymbol>,
    pub roman_numeral: Option<RomanNumeralSymbol>,
    pub chord_symbol: Option<ChordSymbol>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationCode {
    InvalidSliceStructure,
    BassChordMismatch,
    FiguredBassPitchMismatch,
    RomanChordSymbolConflict,
    ParallelFifth,
    ParallelOctave,
    UnresolvedLeadingTone,
    CrossBarContinuationBroken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: ValidationCode,
    pub severity: ValidationSeverity,
    pub measure: u32,
    pub beat_label: String,
    pub voice_pair: Option<(usize, usize)>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonyValidationReport {
    pub slice_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub is_valid: bool,
    pub issues: Vec<ValidationIssue>,
    pub counts_by_code: BTreeMap<ValidationCode, usize>,
}

pub fn validate_harmonic_progression(slices: &[HarmonicSlice]) -> HarmonyValidationReport {
    let mut issues: Vec<ValidationIssue> = Vec::new();

    for (slice_idx, slice) in slices.iter().enumerate() {
        let beat_label = format!("{}/{}", slice.beat_numerator, slice.beat_denominator);

        if slice.measure == 0
            || slice.beat_numerator == 0
            || !matches!(slice.beat_denominator, 1 | 2 | 4 | 8 | 16)
        {
            issues.push(ValidationIssue {
                code: ValidationCode::InvalidSliceStructure,
                severity: ValidationSeverity::Error,
                measure: slice.measure,
                beat_label: beat_label.clone(),
                voice_pair: None,
                message: format!(
                    "第 {} 小节第 {} 拍位置参数无效，小节号与拍号分母需满足规范",
                    slice.measure, beat_label
                ),
            });
        }

        if slice.voices_low_to_high.len() < 2 {
            issues.push(ValidationIssue {
                code: ValidationCode::InvalidSliceStructure,
                severity: ValidationSeverity::Error,
                measure: slice.measure,
                beat_label: beat_label.clone(),
                voice_pair: None,
                message: format!(
                    "第 {} 小节第 {} 拍声部数量不足，至少需要 2 个声部才能执行和声校验",
                    slice.measure, beat_label
                ),
            });
            continue;
        }

        for (v_idx, note) in slice.voices_low_to_high.iter().enumerate() {
            if note.midi_pitch > 127 || note.midi_pitch % 12 != note.spelled.semitone() {
                issues.push(ValidationIssue {
                    code: ValidationCode::InvalidSliceStructure,
                    severity: ValidationSeverity::Error,
                    measure: slice.measure,
                    beat_label: beat_label.clone(),
                    voice_pair: Some((v_idx, v_idx)),
                    message: format!(
                        "第 {} 小节第 {} 拍第 {} 声部音高 MIDI {} 与拼写音名 {} 不一致",
                        slice.measure,
                        beat_label,
                        v_idx + 1,
                        note.midi_pitch,
                        note.spelled.format_canonical()
                    ),
                });
            }
            if v_idx > 0 && slice.voices_low_to_high[v_idx - 1].midi_pitch > note.midi_pitch {
                issues.push(ValidationIssue {
                    code: ValidationCode::InvalidSliceStructure,
                    severity: ValidationSeverity::Warning,
                    measure: slice.measure,
                    beat_label: beat_label.clone(),
                    voice_pair: Some((v_idx - 1, v_idx)),
                    message: format!(
                        "第 {} 小节第 {} 拍第 {} 与第 {} 声部发生声部交叉",
                        slice.measure,
                        beat_label,
                        v_idx,
                        v_idx + 1
                    ),
                });
            }
        }

        let bass_note = slice.voices_low_to_high[0];
        let actual_pcs: BTreeSet<u8> = slice
            .voices_low_to_high
            .iter()
            .map(|n| n.spelled.semitone())
            .collect();

        if let Some(fb) = &slice.figured_bass {
            match fb.realize_pitches(&slice.key, bass_note.spelled) {
                Ok(expected_pitches) => {
                    let expected_pcs: BTreeSet<u8> =
                        expected_pitches.iter().map(|p| p.semitone()).collect();
                    let extra_or_missing: Vec<u8> = expected_pcs
                        .iter()
                        .copied()
                        .filter(|pc| !actual_pcs.contains(pc))
                        .collect();
                    if !extra_or_missing.is_empty() && fb.entries.iter().any(|e| e.interval != 5) {
                        issues.push(ValidationIssue {
                            code: ValidationCode::FiguredBassPitchMismatch,
                            severity: ValidationSeverity::Warning,
                            measure: slice.measure,
                            beat_label: beat_label.clone(),
                            voice_pair: None,
                            message: format!(
                                "第 {} 小节第 {} 拍数字低音“{}”推导音级未在当前声部中完整呈现",
                                slice.measure,
                                beat_label,
                                fb.canonical_string()
                            ),
                        });
                    }
                }
                Err(err) => {
                    issues.push(ValidationIssue {
                        code: ValidationCode::FiguredBassPitchMismatch,
                        severity: ValidationSeverity::Error,
                        measure: slice.measure,
                        beat_label: beat_label.clone(),
                        voice_pair: None,
                        message: format!(
                            "第 {} 小节第 {} 拍数字低音推导失败：{}",
                            slice.measure, beat_label, err
                        ),
                    });
                }
            }
        }

        let roman_realized = match &slice.roman_numeral {
            Some(rn) => match rn.realize_harmony(&slice.key) {
                Ok(r) => {
                    if !r.bass.enharmonic_eq(bass_note.spelled) {
                        issues.push(ValidationIssue {
                            code: ValidationCode::BassChordMismatch,
                            severity: ValidationSeverity::Error,
                            measure: slice.measure,
                            beat_label: beat_label.clone(),
                            voice_pair: Some((0, 0)),
                            message: format!(
                                "第 {} 小节第 {} 拍实际低音 {} 与罗马数字“{}”预期低音 {} 不一致",
                                slice.measure,
                                beat_label,
                                bass_note.spelled.format_canonical(),
                                rn.canonical_string(),
                                r.bass.format_canonical()
                            ),
                        });
                    }
                    Some(r)
                }
                Err(err) => {
                    issues.push(ValidationIssue {
                        code: ValidationCode::InvalidSliceStructure,
                        severity: ValidationSeverity::Error,
                        measure: slice.measure,
                        beat_label: beat_label.clone(),
                        voice_pair: None,
                        message: format!(
                            "第 {} 小节第 {} 拍罗马数字和声推导失败：{}",
                            slice.measure, beat_label, err
                        ),
                    });
                    None
                }
            },
            None => None,
        };

        let chord_structure = match &slice.chord_symbol {
            Some(cs) => match cs.to_structure() {
                Ok(st) => {
                    if !st.bass.enharmonic_eq(bass_note.spelled) {
                        issues.push(ValidationIssue {
                            code: ValidationCode::BassChordMismatch,
                            severity: ValidationSeverity::Error,
                            measure: slice.measure,
                            beat_label: beat_label.clone(),
                            voice_pair: Some((0, 0)),
                            message: format!(
                                "第 {} 小节第 {} 拍实际低音 {} 与和弦记号“{}”预期低音 {} 不一致",
                                slice.measure,
                                beat_label,
                                bass_note.spelled.format_canonical(),
                                cs.canonical_string(),
                                st.bass.format_canonical()
                            ),
                        });
                    }
                    Some(st)
                }
                Err(err) => {
                    issues.push(ValidationIssue {
                        code: ValidationCode::InvalidSliceStructure,
                        severity: ValidationSeverity::Error,
                        measure: slice.measure,
                        beat_label: beat_label.clone(),
                        voice_pair: None,
                        message: format!(
                            "第 {} 小节第 {} 拍和弦结构展开失败：{}",
                            slice.measure, beat_label, err
                        ),
                    });
                    None
                }
            },
            None => None,
        };

        if let (Some(rn), Some(st), Some(rn_sym), Some(cs_sym)) = (
            &roman_realized,
            &chord_structure,
            &slice.roman_numeral,
            &slice.chord_symbol,
        ) {
            let chord_pcs: BTreeSet<u8> = st.tones.iter().map(|p| p.semitone()).collect();
            if rn.pitch_class_set != chord_pcs {
                issues.push(ValidationIssue {
                    code: ValidationCode::RomanChordSymbolConflict,
                    severity: ValidationSeverity::Error,
                    measure: slice.measure,
                    beat_label: beat_label.clone(),
                    voice_pair: None,
                    message: format!(
                        "第 {} 小节第 {} 拍罗马数字“{}”与和弦记号“{}”所表达的和弦音级集合存在冲突",
                        slice.measure,
                        beat_label,
                        rn_sym.canonical_string(),
                        cs_sym.canonical_string()
                    ),
                });
            }
        }

        if slice_idx > 0 {
            let prev = &slices[slice_idx - 1];
            check_voice_leading_transition(prev, slice, &beat_label, &mut issues);
            check_leading_tone_resolution(prev, slice, &beat_label, &mut issues);
            check_cross_bar_continuation(prev, slice, &beat_label, &mut issues);
        }
    }

    issues.sort_by(|a, b| {
        a.measure
            .cmp(&b.measure)
            .then_with(|| a.beat_label.cmp(&b.beat_label))
            .then_with(|| a.severity.cmp(&b.severity))
            .then_with(|| a.code.cmp(&b.code))
            .then_with(|| a.voice_pair.cmp(&b.voice_pair))
            .then_with(|| a.message.cmp(&b.message))
    });

    let mut counts_by_code = BTreeMap::new();
    let mut error_count = 0usize;
    let mut warning_count = 0usize;
    let mut info_count = 0usize;

    for issue in &issues {
        *counts_by_code.entry(issue.code).or_insert(0) += 1;
        match issue.severity {
            ValidationSeverity::Error => error_count += 1,
            ValidationSeverity::Warning => warning_count += 1,
            ValidationSeverity::Info => info_count += 1,
        }
    }

    HarmonyValidationReport {
        slice_count: slices.len(),
        error_count,
        warning_count,
        info_count,
        is_valid: error_count == 0,
        issues,
        counts_by_code,
    }
}

fn check_voice_leading_transition(
    prev: &HarmonicSlice,
    curr: &HarmonicSlice,
    beat_label: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let common_voices = prev
        .voices_low_to_high
        .len()
        .min(curr.voices_low_to_high.len());
    if common_voices < 2 {
        return;
    }
    for low in 0..common_voices {
        for high in (low + 1)..common_voices {
            let p_low = prev.voices_low_to_high[low].midi_pitch as i16;
            let p_high = prev.voices_low_to_high[high].midi_pitch as i16;
            let c_low = curr.voices_low_to_high[low].midi_pitch as i16;
            let c_high = curr.voices_low_to_high[high].midi_pitch as i16;

            let d_low = c_low - p_low;
            let d_high = c_high - p_high;
            if d_low == 0 || d_high == 0 || d_low.signum() != d_high.signum() {
                continue;
            }

            let prev_interval = (p_high - p_low).abs() % 12;
            let curr_interval = (c_high - c_low).abs() % 12;

            if prev_interval == 7 && curr_interval == 7 {
                issues.push(ValidationIssue {
                    code: ValidationCode::ParallelFifth,
                    severity: ValidationSeverity::Error,
                    measure: curr.measure,
                    beat_label: beat_label.to_string(),
                    voice_pair: Some((low, high)),
                    message: format!(
                        "第 {} 小节第 {} 拍第 {} 与第 {} 声部存在平行纯五度进行",
                        curr.measure,
                        beat_label,
                        low + 1,
                        high + 1
                    ),
                });
            } else if prev_interval == 0 && curr_interval == 0 {
                issues.push(ValidationIssue {
                    code: ValidationCode::ParallelOctave,
                    severity: ValidationSeverity::Error,
                    measure: curr.measure,
                    beat_label: beat_label.to_string(),
                    voice_pair: Some((low, high)),
                    message: format!(
                        "第 {} 小节第 {} 拍第 {} 与第 {} 声部存在平行八度或同度进行",
                        curr.measure,
                        beat_label,
                        low + 1,
                        high + 1
                    ),
                });
            }
        }
    }
}

fn check_leading_tone_resolution(
    prev: &HarmonicSlice,
    curr: &HarmonicSlice,
    beat_label: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let is_dominant_to_tonic = match (&prev.roman_numeral, &curr.roman_numeral) {
        (Some(p), Some(c)) => {
            p.secondary.is_none()
                && c.secondary.is_none()
                && (p.degree == 5 || p.degree == 7)
                && c.degree == 1
        }
        _ => false,
    };
    if !is_dominant_to_tonic {
        return;
    }

    let Ok(leading_tone) = prev.key.leading_tone() else {
        return;
    };
    let tonic_semi = prev.key.tonic.semitone();
    let common_voices = prev
        .voices_low_to_high
        .len()
        .min(curr.voices_low_to_high.len());

    for v in 0..common_voices {
        let prev_note = prev.voices_low_to_high[v];
        if prev_note.spelled.enharmonic_eq(leading_tone) {
            let curr_note = curr.voices_low_to_high[v];
            let step = curr_note.midi_pitch as i16 - prev_note.midi_pitch as i16;
            let resolved_up = step == 1 && curr_note.spelled.semitone() == tonic_semi;
            if !resolved_up {
                let is_outer_voice = v == 0 || v + 1 == common_voices;
                issues.push(ValidationIssue {
                    code: ValidationCode::UnresolvedLeadingTone,
                    severity: if is_outer_voice {
                        ValidationSeverity::Warning
                    } else {
                        ValidationSeverity::Info
                    },
                    measure: curr.measure,
                    beat_label: beat_label.to_string(),
                    voice_pair: Some((v, v)),
                    message: format!(
                        "第 {} 小节第 {} 拍第 {} 声部导音 {} 在属到主进行中未上行小二度解决至主音 {}",
                        curr.measure,
                        beat_label,
                        v + 1,
                        prev_note.spelled.format_canonical(),
                        prev.key.tonic.format_canonical()
                    ),
                });
            }
        }
    }
}

fn check_cross_bar_continuation(
    prev: &HarmonicSlice,
    curr: &HarmonicSlice,
    beat_label: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(prev_fb) = &prev.figured_bass else {
        return;
    };
    if !prev_fb.has_continuation_line {
        return;
    }
    if prev.voices_low_to_high.is_empty() || curr.voices_low_to_high.is_empty() {
        return;
    }
    let prev_bass = prev.voices_low_to_high[0];
    let curr_bass = curr.voices_low_to_high[0];
    let prev_upper: BTreeSet<u8> = prev.voices_low_to_high[1..]
        .iter()
        .map(|n| n.midi_pitch)
        .collect();
    let curr_upper: BTreeSet<u8> = curr.voices_low_to_high[1..]
        .iter()
        .map(|n| n.midi_pitch)
        .collect();

    let bass_changed = prev_bass.midi_pitch != curr_bass.midi_pitch;
    let has_sustained_upper = prev_upper.intersection(&curr_upper).next().is_some();

    if curr.measure > prev.measure && bass_changed && !has_sustained_upper {
        issues.push(ValidationIssue {
            code: ValidationCode::CrossBarContinuationBroken,
            severity: ValidationSeverity::Warning,
            measure: curr.measure,
            beat_label: beat_label.to_string(),
            voice_pair: Some((0, 0)),
            message: format!(
                "第 {} 小节第 {} 拍跨小节延留线中断：前一拍数字低音要求延续，但低音与上方声部均未保持",
                curr.measure, beat_label
            ),
        });
    }
}
