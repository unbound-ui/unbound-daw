use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FiguredAccidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl FiguredAccidental {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "n",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn parse_prefix(input: &str) -> Option<(Self, &str)> {
        if let Some(rest) = input.strip_prefix("bb") {
            Some((Self::DoubleFlat, rest))
        } else if let Some(rest) = input.strip_prefix("♭♭") {
            Some((Self::DoubleFlat, rest))
        } else if let Some(rest) = input.strip_prefix("b") {
            Some((Self::Flat, rest))
        } else if let Some(rest) = input.strip_prefix("♭") {
            Some((Self::Flat, rest))
        } else if let Some(rest) = input.strip_prefix("n") {
            Some((Self::Natural, rest))
        } else if let Some(rest) = input.strip_prefix("♮") {
            Some((Self::Natural, rest))
        } else if let Some(rest) = input.strip_prefix("##") {
            Some((Self::DoubleSharp, rest))
        } else if let Some(rest) = input.strip_prefix("x") {
            Some((Self::DoubleSharp, rest))
        } else if let Some(rest) = input.strip_prefix("𝄪") {
            Some((Self::DoubleSharp, rest))
        } else if let Some(rest) = input.strip_prefix('#') {
            Some((Self::Sharp, rest))
        } else if let Some(rest) = input.strip_prefix('♯') {
            Some((Self::Sharp, rest))
        } else {
            None
        }
    }

    pub fn parse_suffix(input: &str) -> Option<(&str, Self)> {
        if let Some(head) = input.strip_suffix("bb") {
            Some((head, Self::DoubleFlat))
        } else if let Some(head) = input.strip_suffix("♭♭") {
            Some((head, Self::DoubleFlat))
        } else if let Some(head) = input.strip_suffix('b') {
            Some((head, Self::Flat))
        } else if let Some(head) = input.strip_suffix('♭') {
            Some((head, Self::Flat))
        } else if let Some(head) = input.strip_suffix('n') {
            Some((head, Self::Natural))
        } else if let Some(head) = input.strip_suffix('♮') {
            Some((head, Self::Natural))
        } else if let Some(head) = input.strip_suffix("##") {
            Some((head, Self::DoubleSharp))
        } else if let Some(head) = input.strip_suffix('x') {
            Some((head, Self::DoubleSharp))
        } else if let Some(head) = input.strip_suffix("𝄪") {
            Some((head, Self::DoubleSharp))
        } else if let Some(head) = input.strip_suffix('#') {
            Some((head, Self::Sharp))
        } else if let Some(head) = input.strip_suffix('♯') {
            Some((head, Self::Sharp))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct IntervalDegree(u8);

impl IntervalDegree {
    pub fn new(degree: u8) -> Result<Self, FiguredBassError> {
        if (1..=15).contains(&degree) {
            Ok(Self(degree))
        } else {
            Err(FiguredBassError::DegreeOutOfRange { degree })
        }
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn simple_degree(self) -> u8 {
        ((self.0 - 1) % 7) + 1
    }

    pub fn base_diatonic_semitones(self) -> u8 {
        let octaves = (self.0 - 1) / 7;
        let step = match self.simple_degree() {
            1 => 0,
            2 => 2,
            3 => 4,
            4 => 5,
            5 => 7,
            6 => 9,
            _ => 11,
        };
        octaves.saturating_mul(12).saturating_add(step)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FigureEntry {
    pub degree: IntervalDegree,
    pub accidental: Option<FiguredAccidental>,
    pub slashed: bool,
    pub explicit_third: bool,
}

impl FigureEntry {
    pub fn format_token(&self) -> String {
        let mut out = String::new();
        if let Some(acc) = self.accidental {
            out.push_str(acc.symbol());
        }
        if !self.explicit_third {
            out.push_str(&self.degree.value().to_string());
        }
        if self.slashed {
            out.push('+');
        }
        out
    }

    pub fn effective_accidental(&self) -> Option<FiguredAccidental> {
        if self.accidental.is_some() {
            self.accidental
        } else if self.slashed {
            Some(FiguredAccidental::Sharp)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum InversionKind {
    RootPositionTriad,
    FirstInversionTriad,
    SecondInversionTriad,
    RootPositionSeventh,
    FirstInversionSeventh,
    SecondInversionSeventh,
    ThirdInversionSeventh,
    Custom,
}

impl InversionKind {
    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::RootPositionTriad => "5/3",
            Self::FirstInversionTriad => "6",
            Self::SecondInversionTriad => "6/4",
            Self::RootPositionSeventh => "7",
            Self::FirstInversionSeventh => "6/5",
            Self::SecondInversionSeventh => "4/3",
            Self::ThirdInversionSeventh => "4/2",
            Self::Custom => "custom",
        }
    }

    pub fn implied_degrees(self) -> &'static [u8] {
        match self {
            Self::RootPositionTriad => &[5, 3],
            Self::FirstInversionTriad => &[6, 3],
            Self::SecondInversionTriad => &[6, 4],
            Self::RootPositionSeventh => &[7, 5, 3],
            Self::FirstInversionSeventh => &[6, 5, 3],
            Self::SecondInversionSeventh => &[6, 4, 3],
            Self::ThirdInversionSeventh => &[6, 4, 2],
            Self::Custom => &[],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FiguredBassError {
    EmptyInput,
    InvalidDegree { token: String },
    InvalidAccidental { token: String },
    DegreeOutOfRange { degree: u8 },
    DuplicateDegree { degree: u8 },
    EmptyStack,
    ConflictingAlteration { degree: u8 },
    InvalidPitchClass { midi: u8 },
    TooManyEntries { count: usize },
    InvalidSlashTarget { token: String },
    PitchOutOfMidiRange { value: i16 },
}

impl fmt::Display for FiguredBassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "数字低音输入为空"),
            Self::InvalidDegree { token } => write!(f, "无效的音程度数标记：{}", token),
            Self::InvalidAccidental { token } => write!(f, "无效的变音记号标记：{}", token),
            Self::DegreeOutOfRange { degree } => {
                write!(f, "音程度数超出有效范围（1..=15）：{}", degree)
            }
            Self::DuplicateDegree { degree } => write!(f, "音程堆叠中存在重复度数：{}", degree),
            Self::EmptyStack => write!(f, "解析后的数字低音音程堆叠为空"),
            Self::ConflictingAlteration { degree } => {
                write!(f, "音程 {} 同时指定了冲突的变音修饰", degree)
            }
            Self::InvalidPitchClass { midi } => write!(f, "低音 MIDI 音高超出范围：{}", midi),
            Self::TooManyEntries { count } => {
                write!(f, "音程条目数量超出上限（最多 8 个）：{}", count)
            }
            Self::InvalidSlashTarget { token } => {
                write!(f, "斜线升音标记无法应用于目标：{}", token)
            }
            Self::PitchOutOfMidiRange { value } => {
                write!(f, "展开后的 MIDI 音高超出 0..=127 范围：{}", value)
            }
        }
    }
}

impl std::error::Error for FiguredBassError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FiguredBassStack {
    pub entries: Vec<FigureEntry>,
    pub inversion: InversionKind,
    pub bass_pitch_class: Option<u8>,
    pub normalized_degrees: BTreeMap<u8, FigureEntry>,
}

impl FiguredBassStack {
    pub fn parse(input: &str) -> Result<Self, FiguredBassError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(FiguredBassError::EmptyInput);
        }

        let raw_tokens: Vec<&str> = trimmed
            .split(|c: char| c.is_whitespace() || c == '/' || c == ',')
            .filter(|part| !part.is_empty())
            .collect();

        if raw_tokens.is_empty() {
            return Err(FiguredBassError::EmptyInput);
        }
        if raw_tokens.len() > 8 {
            return Err(FiguredBassError::TooManyEntries {
                count: raw_tokens.len(),
            });
        }

        let mut map: BTreeMap<u8, FigureEntry> = BTreeMap::new();
        for token in raw_tokens {
            let entry = parse_single_entry(token)?;
            let deg = entry.degree.value();
            if map.contains_key(&deg) {
                return Err(FiguredBassError::DuplicateDegree { degree: deg });
            }
            map.insert(deg, entry);
        }

        if map.is_empty() {
            return Err(FiguredBassError::EmptyStack);
        }

        let mut entries: Vec<FigureEntry> = map.values().cloned().collect();
        entries.sort_by(|a, b| b.degree.value().cmp(&a.degree.value()));

        let degree_set: BTreeSet<u8> = map.keys().copied().collect();
        let inversion = FiguredBassSpecCatalog::classify_inversion(&degree_set);

        Ok(Self {
            entries,
            inversion,
            bass_pitch_class: None,
            normalized_degrees: map,
        })
    }

    pub fn parse_with_bass(input: &str, bass_midi: u8) -> Result<Self, FiguredBassError> {
        if bass_midi > 127 {
            return Err(FiguredBassError::InvalidPitchClass { midi: bass_midi });
        }
        let mut stack = Self::parse(input)?;
        stack.bass_pitch_class = Some(bass_midi % 12);
        Ok(stack)
    }

    pub fn with_implied_intervals(&self) -> BTreeMap<u8, Option<FiguredAccidental>> {
        let mut expanded: BTreeMap<u8, Option<FiguredAccidental>> = BTreeMap::new();
        for deg in self.inversion.implied_degrees() {
            expanded.insert(*deg, None);
        }
        for (deg, entry) in &self.normalized_degrees {
            expanded.insert(*deg, entry.effective_accidental());
        }
        expanded
    }

    pub fn resolve_midi_stack(
        &self,
        bass_midi: u8,
        key_signature_offsets: &BTreeMap<u8, i8>,
    ) -> Result<Vec<u8>, FiguredBassError> {
        if bass_midi > 127 {
            return Err(FiguredBassError::InvalidPitchClass { midi: bass_midi });
        }

        let expanded = self.with_implied_intervals();
        let mut pitches: Vec<u8> = Vec::with_capacity(expanded.len().saturating_add(1));
        pitches.push(bass_midi);

        for (deg_num, explicit_acc) in expanded {
            let deg = IntervalDegree::new(deg_num)?;
            let base = i16::from(deg.base_diatonic_semitones());
            let key_delta = i16::from(
                key_signature_offsets
                    .get(&deg.simple_degree())
                    .copied()
                    .unwrap_or(0),
            );
            let acc_delta = match explicit_acc {
                Some(acc) => i16::from(acc.semitone_offset()),
                None => 0,
            };
            let midi_val = i16::from(bass_midi) + base + key_delta + acc_delta;
            if !(0..=127).contains(&midi_val) {
                return Err(FiguredBassError::PitchOutOfMidiRange { value: midi_val });
            }
            pitches.push(midi_val as u8);
        }

        pitches.sort_unstable();
        pitches.dedup();
        Ok(pitches)
    }

    pub fn format_canonical(&self) -> String {
        let parts: Vec<String> = self.entries.iter().map(FigureEntry::format_token).collect();
        parts.join("/")
    }

    pub fn summary_degrees(&self) -> BTreeSet<u8> {
        let mut degrees = BTreeSet::new();
        for deg in self.with_implied_intervals().keys() {
            if let Ok(interval) = IntervalDegree::new(*deg) {
                degrees.insert(interval.simple_degree());
            }
        }
        degrees
    }
}

pub struct FiguredBassSpecCatalog;

impl FiguredBassSpecCatalog {
    pub fn standard_patterns() -> BTreeMap<String, InversionKind> {
        let mut catalog = BTreeMap::new();
        catalog.insert(String::from("5/3"), InversionKind::RootPositionTriad);
        catalog.insert(String::from("6"), InversionKind::FirstInversionTriad);
        catalog.insert(String::from("6/3"), InversionKind::FirstInversionTriad);
        catalog.insert(String::from("6/4"), InversionKind::SecondInversionTriad);
        catalog.insert(String::from("7"), InversionKind::RootPositionSeventh);
        catalog.insert(String::from("7/5/3"), InversionKind::RootPositionSeventh);
        catalog.insert(String::from("6/5"), InversionKind::FirstInversionSeventh);
        catalog.insert(String::from("6/5/3"), InversionKind::FirstInversionSeventh);
        catalog.insert(String::from("4/3"), InversionKind::SecondInversionSeventh);
        catalog.insert(String::from("6/4/3"), InversionKind::SecondInversionSeventh);
        catalog.insert(String::from("4/2"), InversionKind::ThirdInversionSeventh);
        catalog.insert(String::from("2"), InversionKind::ThirdInversionSeventh);
        catalog.insert(String::from("6/4/2"), InversionKind::ThirdInversionSeventh);
        catalog
    }

    pub fn classify_inversion(degrees: &BTreeSet<u8>) -> InversionKind {
        let list: Vec<u8> = degrees.iter().copied().collect();
        match list.as_slice() {
            [3] | [5] | [3, 5] => InversionKind::RootPositionTriad,
            [6] | [3, 6] => InversionKind::FirstInversionTriad,
            [4, 6] => InversionKind::SecondInversionTriad,
            [7] | [3, 7] | [5, 7] | [3, 5, 7] => InversionKind::RootPositionSeventh,
            [5, 6] | [3, 5, 6] => InversionKind::FirstInversionSeventh,
            [3, 4] | [3, 4, 6] => InversionKind::SecondInversionSeventh,
            [2] | [2, 4] | [2, 4, 6] => InversionKind::ThirdInversionSeventh,
            _ => InversionKind::Custom,
        }
    }

    pub fn normalize_signature(input: &str) -> Result<String, FiguredBassError> {
        let stack = FiguredBassStack::parse(input)?;
        Ok(stack.format_canonical())
    }
}

fn parse_single_entry(raw: &str) -> Result<FigureEntry, FiguredBassError> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(FiguredBassError::EmptyInput);
    }

    let (body, slashed) = if let Some(stripped) = token.strip_suffix('+') {
        (stripped, true)
    } else if let Some(stripped) = token.strip_suffix('\\') {
        (stripped, true)
    } else if let Some(stripped) = token.strip_prefix('\\') {
        (stripped, true)
    } else {
        (token, false)
    };

    if body.is_empty() {
        return Err(FiguredBassError::InvalidSlashTarget {
            token: token.to_string(),
        });
    }

    if let Some((acc, rest)) = FiguredAccidental::parse_prefix(body) {
        if rest.is_empty() {
            if slashed {
                return Err(FiguredBassError::ConflictingAlteration { degree: 3 });
            }
            return Ok(FigureEntry {
                degree: IntervalDegree::new(3)?,
                accidental: Some(acc),
                slashed: false,
                explicit_third: true,
            });
        }
        let degree_num = parse_degree_digits(rest, token)?;
        let degree = IntervalDegree::new(degree_num)?;
        if slashed && acc != FiguredAccidental::Natural {
            return Err(FiguredBassError::ConflictingAlteration { degree: degree_num });
        }
        return Ok(FigureEntry {
            degree,
            accidental: Some(acc),
            slashed,
            explicit_third: false,
        });
    }

    if let Some((head, acc)) = FiguredAccidental::parse_suffix(body) {
        if head.is_empty() {
            return Err(FiguredBassError::InvalidAccidental {
                token: token.to_string(),
            });
        }
        let degree_num = parse_degree_digits(head, token)?;
        let degree = IntervalDegree::new(degree_num)?;
        if slashed && acc != FiguredAccidental::Natural {
            return Err(FiguredBassError::ConflictingAlteration { degree: degree_num });
        }
        return Ok(FigureEntry {
            degree,
            accidental: Some(acc),
            slashed,
            explicit_third: false,
        });
    }

    let degree_num = parse_degree_digits(body, token)?;
    let degree = IntervalDegree::new(degree_num)?;
    Ok(FigureEntry {
        degree,
        accidental: None,
        slashed,
        explicit_third: false,
    })
}

fn parse_degree_digits(digits: &str, full_token: &str) -> Result<u8, FiguredBassError> {
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(FiguredBassError::InvalidDegree {
            token: full_token.to_string(),
        });
    }
    digits
        .parse::<u8>()
        .map_err(|_| FiguredBassError::InvalidDegree {
            token: full_token.to_string(),
        })
}

#[cfg(test)]
mod tests;
