use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChordSpecError {
    EmptySymbol,
    InvalidRootLetter(char),
    InvalidAccidental(String),
    InvalidQuality(String),
    InvalidExtension(String),
    InvalidAlteration(String),
    InvalidAddTone(String),
    InvalidOmitTone(String),
    InvalidBassNote(String),
    DuplicateSlashSeparator,
    IntervalOutOfRange(i8),
    InvalidKeyFifths(i8),
    InvalidStaffGeometry(String),
    InvalidTimeSpan { start_tick: u64, end_tick: u64 },
    NegativeDimension(String),
    UnsupportedNotation(String),
}

impl fmt::Display for ChordSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySymbol => write!(f, "和弦标记不能为空"),
            Self::InvalidRootLetter(ch) => write!(f, "无效的根音音名字符：{ch}"),
            Self::InvalidAccidental(text) => write!(f, "无效的变音记号：{text}"),
            Self::InvalidQuality(text) => write!(f, "无法识别的和弦性质：{text}"),
            Self::InvalidExtension(text) => write!(f, "无法识别的延伸张力音：{text}"),
            Self::InvalidAlteration(text) => write!(f, "无法识别的变化音标记：{text}"),
            Self::InvalidAddTone(text) => write!(f, "无法识别的附加音标记：{text}"),
            Self::InvalidOmitTone(text) => write!(f, "无法识别的省略音标记：{text}"),
            Self::InvalidBassNote(text) => write!(f, "无效的斜杠低音音名：{text}"),
            Self::DuplicateSlashSeparator => write!(f, "和弦标记包含多个斜杠分隔符"),
            Self::IntervalOutOfRange(value) => write!(f, "移调半音数超出允许范围：{value}"),
            Self::InvalidKeyFifths(value) => write!(f, "调号升降号数量超出范围（-7..=7）：{value}"),
            Self::InvalidStaffGeometry(detail) => write!(f, "谱表几何参数无效：{detail}"),
            Self::InvalidTimeSpan {
                start_tick,
                end_tick,
            } => write!(f, "时间区间无效：起始 {start_tick} 大于结束 {end_tick}"),
            Self::NegativeDimension(detail) => write!(f, "排版尺寸不能为负数或非有限值：{detail}"),
            Self::UnsupportedNotation(detail) => write!(f, "不支持的和弦记谱语法：{detail}"),
        }
    }
}

impl std::error::Error for ChordSpecError {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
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
    pub fn from_char(ch: char) -> Result<Self, ChordSpecError> {
        match ch {
            'C' => Ok(Self::C),
            'D' => Ok(Self::D),
            'E' => Ok(Self::E),
            'F' => Ok(Self::F),
            'G' => Ok(Self::G),
            'A' => Ok(Self::A),
            'B' => Ok(Self::B),
            other => Err(ChordSpecError::InvalidRootLetter(other)),
        }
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

    pub fn diatonic_index(self) -> i8 {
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

    pub fn natural_semitone(self) -> i8 {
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

    pub fn as_ascii(self) -> char {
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

    pub fn shift_steps(self, steps: i8) -> Self {
        Self::from_diatonic_index(self.diatonic_index() + steps)
    }

    pub fn diatonic_distance_up(self, target: Self) -> i8 {
        (target.diatonic_index() - self.diatonic_index()).rem_euclid(7)
    }

    pub fn all_letters() -> [Self; 7] {
        [
            Self::C,
            Self::D,
            Self::E,
            Self::F,
            Self::G,
            Self::A,
            Self::B,
        ]
    }
}

impl fmt::Display for NoteLetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_ascii())
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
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

    pub fn from_offset(offset: i8) -> Result<Self, ChordSpecError> {
        match offset {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            other => Err(ChordSpecError::InvalidAccidental(other.to_string())),
        }
    }

    pub fn as_ascii(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }

    pub fn as_unicode(self) -> &'static str {
        match self {
            Self::DoubleFlat => "𝄫",
            Self::Flat => "♭",
            Self::Natural => "",
            Self::Sharp => "♯",
            Self::DoubleSharp => "𝄪",
        }
    }

    pub fn is_double(self) -> bool {
        matches!(self, Self::DoubleFlat | Self::DoubleSharp)
    }

    pub fn complexity_cost(self) -> u8 {
        match self {
            Self::Natural => 0,
            Self::Sharp | Self::Flat => 1,
            Self::DoubleSharp | Self::DoubleFlat => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EnharmonicPreference {
    Auto,
    PreferSharp,
    PreferFlat,
    KeySignature,
    SimplifyOnly,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NoteSpelling {
    pub letter: NoteLetter,
    pub accidental: Accidental,
}

impl NoteSpelling {
    pub fn new(letter: NoteLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    pub fn natural(letter: NoteLetter) -> Self {
        Self {
            letter,
            accidental: Accidental::Natural,
        }
    }

    pub fn pitch_class(self) -> u8 {
        let raw = self.letter.natural_semitone() + self.accidental.semitone_offset();
        raw.rem_euclid(12) as u8
    }

    pub fn is_enharmonic_with(self, other: Self) -> bool {
        self.pitch_class() == other.pitch_class()
    }

    pub fn is_rare_natural_enharmonic(self) -> bool {
        matches!(
            (self.letter, self.accidental),
            (NoteLetter::C, Accidental::Flat)
                | (NoteLetter::F, Accidental::Flat)
                | (NoteLetter::E, Accidental::Sharp)
                | (NoteLetter::B, Accidental::Sharp)
        )
    }

    pub fn format_ascii(self) -> String {
        format!("{}{}", self.letter.as_ascii(), self.accidental.as_ascii())
    }

    pub fn format_unicode(self) -> String {
        format!("{}{}", self.letter.as_ascii(), self.accidental.as_unicode())
    }

    pub fn from_pitch_class_sharp(pc: u8) -> Self {
        match pc % 12 {
            0 => Self::natural(NoteLetter::C),
            1 => Self::new(NoteLetter::C, Accidental::Sharp),
            2 => Self::natural(NoteLetter::D),
            3 => Self::new(NoteLetter::D, Accidental::Sharp),
            4 => Self::natural(NoteLetter::E),
            5 => Self::natural(NoteLetter::F),
            6 => Self::new(NoteLetter::F, Accidental::Sharp),
            7 => Self::natural(NoteLetter::G),
            8 => Self::new(NoteLetter::G, Accidental::Sharp),
            9 => Self::natural(NoteLetter::A),
            10 => Self::new(NoteLetter::A, Accidental::Sharp),
            _ => Self::natural(NoteLetter::B),
        }
    }

    pub fn from_pitch_class_flat(pc: u8) -> Self {
        match pc % 12 {
            0 => Self::natural(NoteLetter::C),
            1 => Self::new(NoteLetter::D, Accidental::Flat),
            2 => Self::natural(NoteLetter::D),
            3 => Self::new(NoteLetter::E, Accidental::Flat),
            4 => Self::natural(NoteLetter::E),
            5 => Self::natural(NoteLetter::F),
            6 => Self::new(NoteLetter::G, Accidental::Flat),
            7 => Self::natural(NoteLetter::G),
            8 => Self::new(NoteLetter::A, Accidental::Flat),
            9 => Self::natural(NoteLetter::A),
            10 => Self::new(NoteLetter::B, Accidental::Flat),
            _ => Self::natural(NoteLetter::B),
        }
    }

    pub fn transpose_by_interval(
        self,
        interval: TranspositionInterval,
    ) -> Result<Self, ChordSpecError> {
        if !(-24..=24).contains(&interval.semitones) {
            return Err(ChordSpecError::IntervalOutOfRange(interval.semitones));
        }
        let target_letter = self.letter.shift_steps(interval.diatonic_steps);
        let source_pc = self.pitch_class() as i8;
        let target_pc = (source_pc + interval.semitones).rem_euclid(12);
        let mut diff = target_pc - target_letter.natural_semitone();
        while diff > 6 {
            diff -= 12;
        }
        while diff < -6 {
            diff += 12;
        }
        if !(-2..=2).contains(&diff) {
            return Ok(Self::from_pitch_class_flat(target_pc as u8));
        }
        let accidental = Accidental::from_offset(diff)?;
        Ok(Self::new(target_letter, accidental))
    }

    pub fn simplify(
        self,
        preference: EnharmonicPreference,
        target_key: Option<KeySignature>,
        simplify_double: bool,
        simplify_rare: bool,
    ) -> (Self, bool) {
        let pc = self.pitch_class();
        let sharp_candidate = Self::from_pitch_class_sharp(pc);
        let flat_candidate = Self::from_pitch_class_flat(pc);

        let needs_double_fix = simplify_double && self.accidental.is_double();
        let needs_rare_fix = simplify_rare && self.is_rare_natural_enharmonic();

        let chosen = match preference {
            EnharmonicPreference::SimplifyOnly => {
                if needs_double_fix || needs_rare_fix {
                    if let Some(key) = target_key {
                        if key.prefers_flats() {
                            flat_candidate
                        } else {
                            sharp_candidate
                        }
                    } else if self.accidental == Accidental::DoubleFlat {
                        flat_candidate
                    } else if self.accidental == Accidental::DoubleSharp {
                        sharp_candidate
                    } else {
                        match (self.letter, self.accidental) {
                            (NoteLetter::C, Accidental::Flat) => Self::natural(NoteLetter::B),
                            (NoteLetter::F, Accidental::Flat) => Self::natural(NoteLetter::E),
                            (NoteLetter::E, Accidental::Sharp) => Self::natural(NoteLetter::F),
                            (NoteLetter::B, Accidental::Sharp) => Self::natural(NoteLetter::C),
                            _ => self,
                        }
                    }
                } else {
                    self
                }
            }
            EnharmonicPreference::PreferSharp => {
                if sharp_candidate.accidental == Accidental::Natural {
                    sharp_candidate
                } else if self.accidental == Accidental::Sharp && !needs_rare_fix {
                    self
                } else {
                    sharp_candidate
                }
            }
            EnharmonicPreference::PreferFlat => {
                if flat_candidate.accidental == Accidental::Natural {
                    flat_candidate
                } else if self.accidental == Accidental::Flat && !needs_rare_fix {
                    self
                } else {
                    flat_candidate
                }
            }
            EnharmonicPreference::KeySignature => {
                if let Some(key) = target_key {
                    let sharp_score = key.spelling_fit_score(sharp_candidate);
                    let flat_score = key.spelling_fit_score(flat_candidate);
                    if flat_score > sharp_score {
                        flat_candidate
                    } else if sharp_score > flat_score {
                        sharp_candidate
                    } else if key.prefers_flats() {
                        flat_candidate
                    } else {
                        sharp_candidate
                    }
                } else if needs_double_fix || needs_rare_fix {
                    flat_candidate
                } else {
                    self
                }
            }
            EnharmonicPreference::Auto => {
                if let Some(key) = target_key {
                    if key.prefers_flats() {
                        if flat_candidate.accidental == Accidental::Natural
                            || flat_candidate.complexity_score() <= self.complexity_score()
                        {
                            flat_candidate
                        } else {
                            self
                        }
                    } else if sharp_candidate.accidental == Accidental::Natural
                        || sharp_candidate.complexity_score() <= self.complexity_score()
                    {
                        sharp_candidate
                    } else {
                        self
                    }
                } else if needs_double_fix || needs_rare_fix {
                    if self.accidental == Accidental::DoubleSharp
                        || (self.letter == NoteLetter::E && self.accidental == Accidental::Sharp)
                        || (self.letter == NoteLetter::B && self.accidental == Accidental::Sharp)
                    {
                        sharp_candidate
                    } else {
                        flat_candidate
                    }
                } else {
                    self
                }
            }
        };

        (chosen, chosen != self)
    }

    pub fn complexity_score(self) -> u8 {
        let base = self.accidental.complexity_cost();
        if self.is_rare_natural_enharmonic() {
            base + 2
        } else {
            base
        }
    }

    pub fn parse_prefix(input: &str) -> Result<(Self, &str), ChordSpecError> {
        let mut chars = input.char_indices();
        let Some((_, first)) = chars.next() else {
            return Err(ChordSpecError::EmptySymbol);
        };
        let letter = NoteLetter::from_char(first)?;
        let rest_start = first.len_utf8();
        let rest = &input[rest_start..];
        let (accidental, consumed) = parse_accidental_prefix(rest)?;
        Ok((Self::new(letter, accidental), &rest[consumed..]))
    }

    pub fn parse_exact(input: &str) -> Result<Self, ChordSpecError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(ChordSpecError::EmptySymbol);
        }
        let (spelling, rest) = Self::parse_prefix(trimmed)?;
        if !rest.is_empty() {
            return Err(ChordSpecError::InvalidBassNote(trimmed.to_string()));
        }
        Ok(spelling)
    }
}

impl fmt::Display for NoteSpelling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_ascii())
    }
}

fn parse_accidental_prefix(input: &str) -> Result<(Accidental, usize), ChordSpecError> {
    if let Some(stripped) = input.strip_prefix("##") {
        let _ = stripped;
        return Ok((Accidental::DoubleSharp, 2));
    }
    if let Some(stripped) = input.strip_prefix("𝄪") {
        let _ = stripped;
        return Ok((Accidental::DoubleSharp, "𝄪".len()));
    }
    if let Some(stripped) = input.strip_prefix("𝄫") {
        let _ = stripped;
        return Ok((Accidental::DoubleFlat, "𝄫".len()));
    }
    if let Some(stripped) = input.strip_prefix("bb") {
        let _ = stripped;
        return Ok((Accidental::DoubleFlat, 2));
    }
    if let Some(stripped) = input.strip_prefix("♯♯") {
        let _ = stripped;
        return Ok((Accidental::DoubleSharp, "♯♯".len()));
    }
    if let Some(stripped) = input.strip_prefix("♭♭") {
        let _ = stripped;
        return Ok((Accidental::DoubleFlat, "♭♭".len()));
    }
    if input.starts_with('#') {
        return Ok((Accidental::Sharp, 1));
    }
    if input.starts_with('♯') {
        return Ok((Accidental::Sharp, '♯'.len_utf8()));
    }
    if input.starts_with('♭') {
        return Ok((Accidental::Flat, '♭'.len_utf8()));
    }
    if input.starts_with('b') {
        return Ok((Accidental::Flat, 1));
    }
    Ok((Accidental::Natural, 0))
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct KeySignature {
    pub fifths: i8,
    pub is_minor: bool,
}

impl KeySignature {
    pub fn new(fifths: i8, is_minor: bool) -> Result<Self, ChordSpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(ChordSpecError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, is_minor })
    }

    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            is_minor: false,
        }
    }

    pub fn prefers_flats(self) -> bool {
        self.fifths < 0
    }

    pub fn sharp_letters(self) -> BTreeSet<NoteLetter> {
        let order = [
            NoteLetter::F,
            NoteLetter::C,
            NoteLetter::G,
            NoteLetter::D,
            NoteLetter::A,
            NoteLetter::E,
            NoteLetter::B,
        ];
        let mut set = BTreeSet::new();
        if self.fifths > 0 {
            let count = (self.fifths as usize).min(order.len());
            for letter in order.iter().take(count) {
                set.insert(*letter);
            }
        }
        set
    }

    pub fn flat_letters(self) -> BTreeSet<NoteLetter> {
        let order = [
            NoteLetter::B,
            NoteLetter::E,
            NoteLetter::A,
            NoteLetter::D,
            NoteLetter::G,
            NoteLetter::C,
            NoteLetter::F,
        ];
        let mut set = BTreeSet::new();
        if self.fifths < 0 {
            let count = ((-self.fifths) as usize).min(order.len());
            for letter in order.iter().take(count) {
                set.insert(*letter);
            }
        }
        set
    }

    pub fn spelling_fit_score(self, spelling: NoteSpelling) -> i8 {
        let mut score = 0i8;
        if spelling.accidental == Accidental::Natural {
            score += 2;
        }
        if self.sharp_letters().contains(&spelling.letter)
            && spelling.accidental == Accidental::Sharp
        {
            score += 4;
        }
        if self.flat_letters().contains(&spelling.letter) && spelling.accidental == Accidental::Flat
        {
            score += 4;
        }
        if self.fifths < 0 && spelling.accidental == Accidental::Sharp {
            score -= 2;
        }
        if self.fifths > 0 && spelling.accidental == Accidental::Flat {
            score -= 2;
        }
        if spelling.accidental.is_double() {
            score -= 6;
        }
        if spelling.is_rare_natural_enharmonic() {
            score -= 3;
        }
        score
    }

    pub fn transpose_by_interval(
        self,
        interval: TranspositionInterval,
    ) -> Result<Self, ChordSpecError> {
        let circle_delta = semitones_to_fifths_delta(interval.semitones);
        let raw_fifths = self.fifths + circle_delta;
        let normalized = normalize_fifths(raw_fifths);
        Self::new(normalized, self.is_minor)
    }

    pub fn label_zh(self) -> String {
        let major_names = [
            "Cb 大调",
            "Gb 大调",
            "Db 大调",
            "Ab 大调",
            "Eb 大调",
            "Bb 大调",
            "F 大调",
            "C 大调",
            "G 大调",
            "D 大调",
            "A 大调",
            "E 大调",
            "B 大调",
            "F# 大调",
            "C# 大调",
        ];
        let minor_names = [
            "Ab 小调",
            "Eb 小调",
            "Bb 小调",
            "F 小调",
            "C 小调",
            "G 小调",
            "D 小调",
            "A 小调",
            "E 小调",
            "B 小调",
            "F# 小调",
            "C# 小调",
            "G# 小调",
            "D# 小调",
            "A# 小调",
        ];
        let idx = (self.fifths + 7) as usize;
        if self.is_minor {
            minor_names[idx].to_string()
        } else {
            major_names[idx].to_string()
        }
    }
}

fn semitones_to_fifths_delta(semitones: i8) -> i8 {
    match semitones.rem_euclid(12) {
        0 => 0,
        1 => -5,
        2 => 2,
        3 => -3,
        4 => 4,
        5 => -1,
        6 => 6,
        7 => 1,
        8 => -4,
        9 => 3,
        10 => -2,
        _ => 5,
    }
}

fn normalize_fifths(raw: i8) -> i8 {
    let mut value = raw;
    while value > 7 {
        value -= 12;
    }
    while value < -7 {
        value += 12;
    }
    if value == 7 {
        -5
    } else if value == -7 {
        5
    } else {
        value
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TranspositionInterval {
    pub diatonic_steps: i8,
    pub semitones: i8,
}

impl TranspositionInterval {
    pub fn new(diatonic_steps: i8, semitones: i8) -> Result<Self, ChordSpecError> {
        if !(-24..=24).contains(&semitones) {
            return Err(ChordSpecError::IntervalOutOfRange(semitones));
        }
        Ok(Self {
            diatonic_steps,
            semitones,
        })
    }

    pub fn inverse(self) -> Self {
        Self {
            diatonic_steps: -self.diatonic_steps,
            semitones: -self.semitones,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TranspositionDirection {
    ConcertToWritten,
    WrittenToConcert,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TransposingInstrument {
    ConcertC,
    InstrumentBb,
    InstrumentEb,
    InstrumentF,
    InstrumentA,
    InstrumentG,
    InstrumentD,
    Custom {
        label: String,
        diatonic_steps_written_above_concert: i8,
        semitones_written_above_concert: i8,
    },
}

impl TransposingInstrument {
    pub fn interval_for_direction(
        &self,
        direction: TranspositionDirection,
    ) -> Result<TranspositionInterval, ChordSpecError> {
        let base = match self {
            Self::ConcertC => TranspositionInterval::new(0, 0)?,
            Self::InstrumentBb => TranspositionInterval::new(1, 2)?,
            Self::InstrumentEb => TranspositionInterval::new(5, 9)?,
            Self::InstrumentF => TranspositionInterval::new(4, 7)?,
            Self::InstrumentA => TranspositionInterval::new(2, 3)?,
            Self::InstrumentG => TranspositionInterval::new(3, 5)?,
            Self::InstrumentD => TranspositionInterval::new(-1, -2)?,
            Self::Custom {
                diatonic_steps_written_above_concert,
                semitones_written_above_concert,
                ..
            } => TranspositionInterval::new(
                *diatonic_steps_written_above_concert,
                *semitones_written_above_concert,
            )?,
        };
        Ok(match direction {
            TranspositionDirection::ConcertToWritten => base,
            TranspositionDirection::WrittenToConcert => base.inverse(),
        })
    }

    pub fn label_zh(&self) -> String {
        match self {
            Self::ConcertC => "C 调实音乐器".to_string(),
            Self::InstrumentBb => "Bb 调移调乐器".to_string(),
            Self::InstrumentEb => "Eb 调移调乐器".to_string(),
            Self::InstrumentF => "F 调移调乐器".to_string(),
            Self::InstrumentA => "A 调移调乐器".to_string(),
            Self::InstrumentG => "G 调移调乐器".to_string(),
            Self::InstrumentD => "D 调移调乐器".to_string(),
            Self::Custom { label, .. } => format!("自定义移调乐器（{label}）"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TranspositionConfig {
    pub instrument: TransposingInstrument,
    pub direction: TranspositionDirection,
    pub preference: EnharmonicPreference,
    pub source_key: KeySignature,
    pub simplify_double_accidentals: bool,
    pub simplify_rare_naturals: bool,
    pub transpose_bass_synchronously: bool,
    pub sync_bass_preference_with_root: bool,
}

impl Default for TranspositionConfig {
    fn default() -> Self {
        Self {
            instrument: TransposingInstrument::ConcertC,
            direction: TranspositionDirection::ConcertToWritten,
            preference: EnharmonicPreference::KeySignature,
            source_key: KeySignature::c_major(),
            simplify_double_accidentals: true,
            simplify_rare_naturals: true,
            transpose_bass_synchronously: true,
            sync_bass_preference_with_root: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ChordQuality {
    Major,
    Minor,
    Augmented,
    Diminished,
    Suspended2,
    Suspended4,
    Power5,
}

impl ChordQuality {
    pub fn triad_semitones(self) -> Vec<u8> {
        match self {
            Self::Major => vec![0, 4, 7],
            Self::Minor => vec![0, 3, 7],
            Self::Augmented => vec![0, 4, 8],
            Self::Diminished => vec![0, 3, 6],
            Self::Suspended2 => vec![0, 2, 7],
            Self::Suspended4 => vec![0, 5, 7],
            Self::Power5 => vec![0, 7],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Augmented => "增三和弦",
            Self::Diminished => "减三和弦",
            Self::Suspended2 => "挂二和弦",
            Self::Suspended4 => "挂四和弦",
            Self::Power5 => "强力五度",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ChordSeventh {
    None,
    Major7,
    Dominant7,
    Minor7,
    Diminished7,
    HalfDiminished7,
    MinorMajor7,
}

impl ChordSeventh {
    pub fn semitone(self) -> Option<u8> {
        match self {
            Self::None => None,
            Self::Major7 | Self::MinorMajor7 => Some(11),
            Self::Dominant7 | Self::Minor7 | Self::HalfDiminished7 => Some(10),
            Self::Diminished7 => Some(9),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ChordSixth {
    None,
    Major6,
    Minor6,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TensionExtension {
    Ninth,
    Eleventh,
    Thirteenth,
}

impl TensionExtension {
    pub fn degree_number(self) -> u8 {
        match self {
            Self::Ninth => 9,
            Self::Eleventh => 11,
            Self::Thirteenth => 13,
        }
    }

    pub fn semitone_mod_12(self) -> u8 {
        match self {
            Self::Ninth => 2,
            Self::Eleventh => 5,
            Self::Thirteenth => 9,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AlterationKind {
    Flat5,
    Sharp5,
    Flat9,
    Sharp9,
    Sharp11,
    Flat13,
}

impl AlterationKind {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Flat5 => "b5",
            Self::Sharp5 => "#5",
            Self::Flat9 => "b9",
            Self::Sharp9 => "#9",
            Self::Sharp11 => "#11",
            Self::Flat13 => "b13",
        }
    }

    pub fn as_unicode_token(self) -> &'static str {
        match self {
            Self::Flat5 => "♭5",
            Self::Sharp5 => "♯5",
            Self::Flat9 => "♭9",
            Self::Sharp9 => "♯9",
            Self::Sharp11 => "♯11",
            Self::Flat13 => "♭13",
        }
    }

    pub fn semitone_mod_12(self) -> u8 {
        match self {
            Self::Flat5 => 6,
            Self::Sharp5 => 8,
            Self::Flat9 => 1,
            Self::Sharp9 => 3,
            Self::Sharp11 => 6,
            Self::Flat13 => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AddTone {
    Add2,
    Add4,
    Add9,
    Add11,
    Add13,
}

impl AddTone {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Add2 => "add2",
            Self::Add4 => "add4",
            Self::Add9 => "add9",
            Self::Add11 => "add11",
            Self::Add13 => "add13",
        }
    }

    pub fn semitone_mod_12(self) -> u8 {
        match self {
            Self::Add2 | Self::Add9 => 2,
            Self::Add4 | Self::Add11 => 5,
            Self::Add13 => 9,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OmitTone {
    No3,
    No5,
    No7,
}

impl OmitTone {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::No3 => "no3",
            Self::No5 => "no5",
            Self::No7 => "no7",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ChordNotationStyle {
    JazzAscii,
    UnicodeGlyph,
    CompactLeadSheet,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BassInversion {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
    NonChordBass,
}

impl BassInversion {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RootPosition => "根音位置",
            Self::FirstInversion => "第一转位",
            Self::SecondInversion => "第二转位",
            Self::ThirdInversion => "第三转位",
            Self::NonChordBass => "外音低音",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChordSymbol {
    pub root: NoteSpelling,
    pub quality: ChordQuality,
    pub seventh: ChordSeventh,
    pub sixth: ChordSixth,
    pub extension: Option<TensionExtension>,
    pub alterations: BTreeSet<AlterationKind>,
    pub add_tones: BTreeSet<AddTone>,
    pub omit_tones: BTreeSet<OmitTone>,
    pub bass: Option<NoteSpelling>,
}

impl ChordSymbol {
    pub fn parse(input: &str) -> Result<Self, ChordSpecError> {
        parse_chord_symbol(input)
    }

    pub fn format_with_style(&self, style: ChordNotationStyle) -> String {
        let root_text = match style {
            ChordNotationStyle::UnicodeGlyph => self.root.format_unicode(),
            ChordNotationStyle::JazzAscii | ChordNotationStyle::CompactLeadSheet => {
                self.root.format_ascii()
            }
        };

        let mut out = String::new();
        out.push_str(&root_text);

        let is_half_dim = self.seventh == ChordSeventh::HalfDiminished7;
        let is_dim7 = self.seventh == ChordSeventh::Diminished7;
        let is_min_maj7 = self.seventh == ChordSeventh::MinorMajor7;

        if is_half_dim {
            match style {
                ChordNotationStyle::UnicodeGlyph => out.push('ø'),
                ChordNotationStyle::CompactLeadSheet => out.push_str("m7b5"),
                ChordNotationStyle::JazzAscii => out.push_str("m7b5"),
            }
        } else if is_dim7 {
            match style {
                ChordNotationStyle::UnicodeGlyph => out.push_str("°7"),
                ChordNotationStyle::JazzAscii | ChordNotationStyle::CompactLeadSheet => {
                    out.push_str("dim7")
                }
            }
        } else if is_min_maj7 {
            match style {
                ChordNotationStyle::UnicodeGlyph => out.push_str("mΔ7"),
                ChordNotationStyle::CompactLeadSheet => out.push_str("mM7"),
                ChordNotationStyle::JazzAscii => out.push_str("m(maj7)"),
            }
        } else {
            match self.quality {
                ChordQuality::Major => {}
                ChordQuality::Minor => out.push('m'),
                ChordQuality::Augmented => match style {
                    ChordNotationStyle::UnicodeGlyph | ChordNotationStyle::CompactLeadSheet => {
                        out.push('+')
                    }
                    ChordNotationStyle::JazzAscii => out.push_str("aug"),
                },
                ChordQuality::Diminished => match style {
                    ChordNotationStyle::UnicodeGlyph => out.push('°'),
                    ChordNotationStyle::JazzAscii | ChordNotationStyle::CompactLeadSheet => {
                        out.push_str("dim")
                    }
                },
                ChordQuality::Suspended2 => out.push_str("sus2"),
                ChordQuality::Suspended4 => out.push_str("sus4"),
                ChordQuality::Power5 => out.push('5'),
            }

            if let Some(ext) = self.extension {
                match self.seventh {
                    ChordSeventh::Major7 => match style {
                        ChordNotationStyle::UnicodeGlyph => out.push_str("Δ"),
                        ChordNotationStyle::CompactLeadSheet => out.push('M'),
                        ChordNotationStyle::JazzAscii => out.push_str("maj"),
                    },
                    ChordSeventh::Dominant7 | ChordSeventh::Minor7 | ChordSeventh::None => {}
                    ChordSeventh::Diminished7
                    | ChordSeventh::HalfDiminished7
                    | ChordSeventh::MinorMajor7 => {}
                }
                out.push_str(&ext.degree_number().to_string());
            } else if self.sixth != ChordSixth::None {
                out.push('6');
            } else {
                match self.seventh {
                    ChordSeventh::None => {}
                    ChordSeventh::Major7 => match style {
                        ChordNotationStyle::UnicodeGlyph => out.push_str("Δ7"),
                        ChordNotationStyle::CompactLeadSheet => out.push_str("M7"),
                        ChordNotationStyle::JazzAscii => out.push_str("maj7"),
                    },
                    ChordSeventh::Dominant7 | ChordSeventh::Minor7 => out.push('7'),
                    ChordSeventh::Diminished7
                    | ChordSeventh::HalfDiminished7
                    | ChordSeventh::MinorMajor7 => {}
                }
            }
        }

        let mut alt_tokens = Vec::new();
        for alt in &self.alterations {
            if is_half_dim && *alt == AlterationKind::Flat5 {
                continue;
            }
            let token = match style {
                ChordNotationStyle::UnicodeGlyph => alt.as_unicode_token(),
                ChordNotationStyle::JazzAscii | ChordNotationStyle::CompactLeadSheet => {
                    alt.as_token()
                }
            };
            alt_tokens.push(token);
        }

        if !alt_tokens.is_empty() {
            match style {
                ChordNotationStyle::JazzAscii => {
                    out.push('(');
                    out.push_str(&alt_tokens.join(","));
                    out.push(')');
                }
                ChordNotationStyle::UnicodeGlyph | ChordNotationStyle::CompactLeadSheet => {
                    for token in alt_tokens {
                        out.push_str(token);
                    }
                }
            }
        }

        for add_tone in &self.add_tones {
            out.push_str(add_tone.as_token());
        }

        for omit_tone in &self.omit_tones {
            out.push('(');
            out.push_str(omit_tone.as_token());
            out.push(')');
        }

        if let Some(bass) = self.bass {
            out.push('/');
            match style {
                ChordNotationStyle::UnicodeGlyph => out.push_str(&bass.format_unicode()),
                ChordNotationStyle::JazzAscii | ChordNotationStyle::CompactLeadSheet => {
                    out.push_str(&bass.format_ascii())
                }
            }
        }

        out
    }

    pub fn voicing_pitch_classes(&self) -> Vec<u8> {
        let mut intervals = BTreeSet::new();
        let triad = self.quality.triad_semitones();
        for interval in triad {
            if self.omit_tones.contains(&OmitTone::No3) && (interval == 3 || interval == 4) {
                continue;
            }
            if self.omit_tones.contains(&OmitTone::No5)
                && (interval == 6 || interval == 7 || interval == 8)
            {
                continue;
            }
            intervals.insert(interval);
        }

        if self.alterations.contains(&AlterationKind::Flat5) {
            intervals.remove(&7);
            intervals.insert(6);
        }
        if self.alterations.contains(&AlterationKind::Sharp5) {
            intervals.remove(&7);
            intervals.insert(8);
        }

        if !self.omit_tones.contains(&OmitTone::No7) {
            if let Some(sev) = self.seventh.semitone() {
                intervals.insert(sev);
            }
        }

        if self.sixth != ChordSixth::None {
            intervals.insert(9);
        }

        if let Some(ext) = self.extension {
            match ext {
                TensionExtension::Ninth => {
                    intervals.insert(2);
                }
                TensionExtension::Eleventh => {
                    intervals.insert(2);
                    intervals.insert(5);
                }
                TensionExtension::Thirteenth => {
                    intervals.insert(2);
                    intervals.insert(5);
                    intervals.insert(9);
                }
            }
        }

        for alt in &self.alterations {
            intervals.insert(alt.semitone_mod_12());
        }

        for add_tone in &self.add_tones {
            intervals.insert(add_tone.semitone_mod_12());
        }

        let root_pc = self.root.pitch_class();
        let mut pcs = BTreeSet::new();
        for interval in intervals {
            pcs.insert((root_pc + interval) % 12);
        }
        if let Some(bass) = self.bass {
            pcs.insert(bass.pitch_class());
        }
        pcs.into_iter().collect()
    }

    pub fn classify_bass_inversion(&self) -> BassInversion {
        let Some(bass) = self.bass else {
            return BassInversion::RootPosition;
        };
        let delta = (bass.pitch_class() as i8 - self.root.pitch_class() as i8).rem_euclid(12);
        if delta == 0 {
            return BassInversion::RootPosition;
        }
        let triad = self.quality.triad_semitones();
        if triad.len() >= 2 && delta as u8 == triad[1] {
            return BassInversion::FirstInversion;
        }
        if self.alterations.contains(&AlterationKind::Flat5) && delta == 6 {
            return BassInversion::SecondInversion;
        }
        if self.alterations.contains(&AlterationKind::Sharp5) && delta == 8 {
            return BassInversion::SecondInversion;
        }
        if triad.len() >= 3 && delta as u8 == triad[2] {
            return BassInversion::SecondInversion;
        }
        if let Some(sev) = self.seventh.semitone() {
            if delta as u8 == sev {
                return BassInversion::ThirdInversion;
            }
        }
        BassInversion::NonChordBass
    }

    pub fn transpose(
        &self,
        config: &TranspositionConfig,
    ) -> Result<TransposedChord, ChordSpecError> {
        let interval = config.instrument.interval_for_direction(config.direction)?;
        let target_key = config.source_key.transpose_by_interval(interval)?;

        let raw_root = self.root.transpose_by_interval(interval)?;
        let (root_final, root_simplified) = raw_root.simplify(
            config.preference,
            Some(target_key),
            config.simplify_double_accidentals,
            config.simplify_rare_naturals,
        );

        let mut bass_simplified = false;
        let bass_final = if let Some(bass) = self.bass {
            if config.transpose_bass_synchronously {
                let raw_bass = bass.transpose_by_interval(interval)?;
                let bass_pref = if config.sync_bass_preference_with_root {
                    match root_final.accidental {
                        Accidental::Flat => EnharmonicPreference::PreferFlat,
                        Accidental::Sharp => EnharmonicPreference::PreferSharp,
                        Accidental::Natural | Accidental::DoubleFlat | Accidental::DoubleSharp => {
                            config.preference
                        }
                    }
                } else {
                    config.preference
                };
                let (simplified, changed) = raw_bass.simplify(
                    bass_pref,
                    Some(target_key),
                    config.simplify_double_accidentals,
                    config.simplify_rare_naturals,
                );
                bass_simplified = changed;
                Some(simplified)
            } else {
                Some(bass)
            }
        } else {
            None
        };

        let result_symbol = ChordSymbol {
            root: root_final,
            quality: self.quality,
            seventh: self.seventh,
            sixth: self.sixth,
            extension: self.extension,
            alterations: self.alterations.clone(),
            add_tones: self.add_tones.clone(),
            omit_tones: self.omit_tones.clone(),
            bass: bass_final,
        };

        let inversion = result_symbol.classify_bass_inversion();

        Ok(TransposedChord {
            original: self.clone(),
            transposed: result_symbol,
            target_key,
            interval,
            root_simplified,
            bass_simplified,
            inversion,
            instrument_label: config.instrument.label_zh(),
        })
    }
}

impl fmt::Display for ChordSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            self.format_with_style(ChordNotationStyle::CompactLeadSheet)
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransposedChord {
    pub original: ChordSymbol,
    pub transposed: ChordSymbol,
    pub target_key: KeySignature,
    pub interval: TranspositionInterval,
    pub root_simplified: bool,
    pub bass_simplified: bool,
    pub inversion: BassInversion,
    pub instrument_label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TranspositionAuditSummary {
    pub total_chords: usize,
    pub slash_chord_count: usize,
    pub root_simplified_count: usize,
    pub bass_simplified_count: usize,
    pub inversion_counts: BTreeMap<String, usize>,
    pub root_histogram: BTreeMap<String, usize>,
}

pub fn batch_transpose(
    symbols: &[ChordSymbol],
    config: &TranspositionConfig,
) -> Result<Vec<TransposedChord>, ChordSpecError> {
    let mut results = Vec::with_capacity(symbols.len());
    for symbol in symbols {
        results.push(symbol.transpose(config)?);
    }
    Ok(results)
}

pub fn audit_transposition_batch(results: &[TransposedChord]) -> TranspositionAuditSummary {
    let mut slash_chord_count = 0usize;
    let mut root_simplified_count = 0usize;
    let mut bass_simplified_count = 0usize;
    let mut inversion_counts = BTreeMap::new();
    let mut root_histogram = BTreeMap::new();

    for item in results {
        if item.transposed.bass.is_some() {
            slash_chord_count += 1;
        }
        if item.root_simplified {
            root_simplified_count += 1;
        }
        if item.bass_simplified {
            bass_simplified_count += 1;
        }
        let inv_key = item.inversion.label_zh().to_string();
        *inversion_counts.entry(inv_key).or_insert(0) += 1;
        let root_key = item.transposed.root.format_ascii();
        *root_histogram.entry(root_key).or_insert(0) += 1;
    }

    TranspositionAuditSummary {
        total_chords: results.len(),
        slash_chord_count,
        root_simplified_count,
        bass_simplified_count,
        inversion_counts,
        root_histogram,
    }
}

pub fn parse_chord_symbol(input: &str) -> Result<ChordSymbol, ChordSpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChordSpecError::EmptySymbol);
    }

    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() > 2 {
        return Err(ChordSpecError::DuplicateSlashSeparator);
    }

    let main_part = parts[0].trim();
    if main_part.is_empty() {
        return Err(ChordSpecError::EmptySymbol);
    }

    let (root, mut rest) = NoteSpelling::parse_prefix(main_part)?;

    let bass = if parts.len() == 2 {
        let bass_str = parts[1].trim();
        if bass_str.is_empty() {
            return Err(ChordSpecError::InvalidBassNote(String::new()));
        }
        Some(NoteSpelling::parse_exact(bass_str)?)
    } else {
        None
    };

    let mut quality = ChordQuality::Major;
    let mut seventh = ChordSeventh::None;
    let mut sixth = ChordSixth::None;
    let mut extension = None;
    let mut alterations = BTreeSet::new();
    let mut add_tones = BTreeSet::new();
    let mut omit_tones = BTreeSet::new();

    if let Some(after) = strip_any_prefix(rest, &["m(maj7)", "mMaj7", "minmaj7", "mΔ7", "-Δ7"]) {
        quality = ChordQuality::Minor;
        seventh = ChordSeventh::MinorMajor7;
        rest = after;
    } else if let Some(after) = strip_any_prefix(rest, &["m7b5", "min7b5", "m7♭5", "ø7", "ø"]) {
        quality = ChordQuality::Diminished;
        seventh = ChordSeventh::HalfDiminished7;
        alterations.insert(AlterationKind::Flat5);
        rest = after;
    } else if let Some(after) = strip_any_prefix(rest, &["dim7", "o7", "°7"]) {
        quality = ChordQuality::Diminished;
        seventh = ChordSeventh::Diminished7;
        rest = after;
    } else if let Some(after) = strip_any_prefix(rest, &["dim", "o", "°"]) {
        quality = ChordQuality::Diminished;
        rest = after;
    } else if let Some(after) = strip_any_prefix(rest, &["aug", "+"]) {
        quality = ChordQuality::Augmented;
        rest = after;
    } else if let Some(after) = strip_any_prefix(rest, &["maj", "Maj", "Δ"]) {
        quality = ChordQuality::Major;
        if let Some(after_num) = after.strip_prefix("13") {
            seventh = ChordSeventh::Major7;
            extension = Some(TensionExtension::Thirteenth);
            rest = after_num;
        } else if let Some(after_num) = after.strip_prefix("11") {
            seventh = ChordSeventh::Major7;
            extension = Some(TensionExtension::Eleventh);
            rest = after_num;
        } else if let Some(after_num) = after.strip_prefix('9') {
            seventh = ChordSeventh::Major7;
            extension = Some(TensionExtension::Ninth);
            rest = after_num;
        } else if let Some(after_num) = after.strip_prefix('7') {
            seventh = ChordSeventh::Major7;
            rest = after_num;
        } else {
            seventh = ChordSeventh::Major7;
            rest = after;
        }
    } else if let Some(after) = strip_any_prefix(rest, &["min", "m", "-"]) {
        quality = ChordQuality::Minor;
        rest = after;
    } else if let Some(after) = strip_any_prefix(rest, &["M13", "M11", "M9", "M7"]) {
        quality = ChordQuality::Major;
        seventh = ChordSeventh::Major7;
        if rest.starts_with("M13") {
            extension = Some(TensionExtension::Thirteenth);
        } else if rest.starts_with("M11") {
            extension = Some(TensionExtension::Eleventh);
        } else if rest.starts_with("M9") {
            extension = Some(TensionExtension::Ninth);
        }
        rest = after;
    }

    if quality == ChordQuality::Major && seventh == ChordSeventh::None && extension.is_none() {
        if let Some(after) = rest.strip_prefix("sus2") {
            quality = ChordQuality::Suspended2;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("sus4") {
            quality = ChordQuality::Suspended4;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("sus") {
            quality = ChordQuality::Suspended4;
            rest = after;
        } else if rest == "5" || rest.starts_with("5(") {
            quality = ChordQuality::Power5;
            rest = &rest[1..];
        }
    }

    if seventh == ChordSeventh::None && sixth == ChordSixth::None && extension.is_none() {
        if let Some(after) = rest.strip_prefix("13") {
            extension = Some(TensionExtension::Thirteenth);
            seventh = if quality == ChordQuality::Minor {
                ChordSeventh::Minor7
            } else {
                ChordSeventh::Dominant7
            };
            rest = after;
        } else if let Some(after) = rest.strip_prefix("11") {
            extension = Some(TensionExtension::Eleventh);
            seventh = if quality == ChordQuality::Minor {
                ChordSeventh::Minor7
            } else {
                ChordSeventh::Dominant7
            };
            rest = after;
        } else if let Some(after) = rest.strip_prefix('9') {
            extension = Some(TensionExtension::Ninth);
            seventh = if quality == ChordQuality::Minor {
                ChordSeventh::Minor7
            } else {
                ChordSeventh::Dominant7
            };
            rest = after;
        } else if let Some(after) = rest.strip_prefix('7') {
            seventh = if quality == ChordQuality::Minor {
                ChordSeventh::Minor7
            } else {
                ChordSeventh::Dominant7
            };
            rest = after;
        } else if let Some(after) = rest.strip_prefix('6') {
            sixth = if quality == ChordQuality::Minor {
                ChordSixth::Minor6
            } else {
                ChordSixth::Major6
            };
            rest = after;
        }
    }

    if quality != ChordQuality::Suspended2 && quality != ChordQuality::Suspended4 {
        if let Some(after) = rest.strip_prefix("sus2") {
            quality = ChordQuality::Suspended2;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("sus4") {
            quality = ChordQuality::Suspended4;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("sus") {
            quality = ChordQuality::Suspended4;
            rest = after;
        }
    }

    while !rest.is_empty() {
        let trimmed_rest = rest.trim_start();
        if trimmed_rest.is_empty() {
            break;
        }
        if let Some(after_open) = trimmed_rest.strip_prefix('(') {
            let Some(close_idx) = after_open.find(')') else {
                return Err(ChordSpecError::UnsupportedNotation(
                    trimmed_rest.to_string(),
                ));
            };
            let inside = &after_open[..close_idx];
            for token in inside.split(',') {
                let tok = token.trim();
                if tok.is_empty() {
                    continue;
                }
                apply_modifier_token(tok, &mut alterations, &mut add_tones, &mut omit_tones)?;
            }
            rest = &after_open[close_idx + 1..];
            continue;
        }

        if let Some(after) = parse_inline_modifier(
            trimmed_rest,
            &mut alterations,
            &mut add_tones,
            &mut omit_tones,
        )? {
            rest = after;
        } else {
            return Err(ChordSpecError::InvalidQuality(trimmed_rest.to_string()));
        }
    }

    Ok(ChordSymbol {
        root,
        quality,
        seventh,
        sixth,
        extension,
        alterations,
        add_tones,
        omit_tones,
        bass,
    })
}

fn strip_any_prefix<'a>(input: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    for prefix in prefixes {
        if let Some(rest) = input.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    None
}

fn apply_modifier_token(
    token: &str,
    alterations: &mut BTreeSet<AlterationKind>,
    add_tones: &mut BTreeSet<AddTone>,
    omit_tones: &mut BTreeSet<OmitTone>,
) -> Result<(), ChordSpecError> {
    match token {
        "b5" | "♭5" => {
            alterations.insert(AlterationKind::Flat5);
            Ok(())
        }
        "#5" | "♯5" => {
            alterations.insert(AlterationKind::Sharp5);
            Ok(())
        }
        "b9" | "♭9" => {
            alterations.insert(AlterationKind::Flat9);
            Ok(())
        }
        "#9" | "♯9" => {
            alterations.insert(AlterationKind::Sharp9);
            Ok(())
        }
        "#11" | "♯11" => {
            alterations.insert(AlterationKind::Sharp11);
            Ok(())
        }
        "b13" | "♭13" => {
            alterations.insert(AlterationKind::Flat13);
            Ok(())
        }
        "alt" => {
            alterations.insert(AlterationKind::Flat5);
            alterations.insert(AlterationKind::Sharp5);
            alterations.insert(AlterationKind::Flat9);
            alterations.insert(AlterationKind::Sharp9);
            Ok(())
        }
        "add2" => {
            add_tones.insert(AddTone::Add2);
            Ok(())
        }
        "add4" => {
            add_tones.insert(AddTone::Add4);
            Ok(())
        }
        "add9" => {
            add_tones.insert(AddTone::Add9);
            Ok(())
        }
        "add11" => {
            add_tones.insert(AddTone::Add11);
            Ok(())
        }
        "add13" => {
            add_tones.insert(AddTone::Add13);
            Ok(())
        }
        "no3" | "omit3" => {
            omit_tones.insert(OmitTone::No3);
            Ok(())
        }
        "no5" | "omit5" => {
            omit_tones.insert(OmitTone::No5);
            Ok(())
        }
        "no7" | "omit7" => {
            omit_tones.insert(OmitTone::No7);
            Ok(())
        }
        other => {
            if other.starts_with("add") {
                Err(ChordSpecError::InvalidAddTone(other.to_string()))
            } else if other.starts_with("no") || other.starts_with("omit") {
                Err(ChordSpecError::InvalidOmitTone(other.to_string()))
            } else if other.starts_with('b')
                || other.starts_with('#')
                || other.starts_with('♭')
                || other.starts_with('♯')
            {
                Err(ChordSpecError::InvalidAlteration(other.to_string()))
            } else {
                Err(ChordSpecError::InvalidExtension(other.to_string()))
            }
        }
    }
}

fn parse_inline_modifier<'a>(
    input: &'a str,
    alterations: &mut BTreeSet<AlterationKind>,
    add_tones: &mut BTreeSet<AddTone>,
    omit_tones: &mut BTreeSet<OmitTone>,
) -> Result<Option<&'a str>, ChordSpecError> {
    let table: &[(&str, &str)] = &[
        ("add13", "add13"),
        ("add11", "add11"),
        ("add9", "add9"),
        ("add4", "add4"),
        ("add2", "add2"),
        ("omit7", "omit7"),
        ("omit5", "omit5"),
        ("omit3", "omit3"),
        ("no7", "no7"),
        ("no5", "no5"),
        ("no3", "no3"),
        ("#11", "#11"),
        ("♯11", "♯11"),
        ("b13", "b13"),
        ("♭13", "♭13"),
        ("b5", "b5"),
        ("♭5", "♭5"),
        ("#5", "#5"),
        ("♯5", "♯5"),
        ("b9", "b9"),
        ("♭9", "♭9"),
        ("#9", "#9"),
        ("♯9", "♯9"),
        ("alt", "alt"),
    ];
    for (prefix, token) in table {
        if let Some(after) = input.strip_prefix(prefix) {
            apply_modifier_token(token, alterations, add_tones, omit_tones)?;
            return Ok(Some(after));
        }
    }
    Ok(None)
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ChordAlignment {
    Left,
    Center,
    RootAligned,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Beam,
    LedgerLine,
    TieOrSlur,
    Articulation,
    DynamicOrText,
    TupletBracket,
    BarlineMarker,
}

impl ObstacleKind {
    pub fn extra_padding_spaces(self) -> f64 {
        match self {
            Self::Notehead => 0.4,
            Self::Stem => 0.5,
            Self::Beam => 0.6,
            Self::LedgerLine => 0.55,
            Self::TieOrSlur => 0.45,
            Self::Articulation => 0.7,
            Self::DynamicOrText => 0.8,
            Self::TupletBracket => 0.75,
            Self::BarlineMarker => 0.3,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaffObstacle {
    pub id: String,
    pub measure_index: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub left_x: f64,
    pub right_x: f64,
    pub top_y: f64,
    pub kind: ObstacleKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaffLayoutConfig {
    pub staff_top_line_y: f64,
    pub staff_space_pt: f64,
    pub min_clearance_spaces: f64,
    pub glyph_cap_height_spaces: f64,
    pub glyph_descender_spaces: f64,
    pub char_advance_spaces: f64,
    pub slash_width_multiplier: f64,
    pub row_step_spaces: f64,
    pub max_stack_rows: u8,
    pub horizontal_padding_pt: f64,
    pub alignment: ChordAlignment,
    pub system_baseline_lock: bool,
    pub notation_style: ChordNotationStyle,
}

impl Default for StaffLayoutConfig {
    fn default() -> Self {
        Self {
            staff_top_line_y: 0.0,
            staff_space_pt: 7.0,
            min_clearance_spaces: 1.5,
            glyph_cap_height_spaces: 2.0,
            glyph_descender_spaces: 0.4,
            char_advance_spaces: 0.95,
            slash_width_multiplier: 1.15,
            row_step_spaces: 2.6,
            max_stack_rows: 3,
            horizontal_padding_pt: 3.5,
            alignment: ChordAlignment::RootAligned,
            system_baseline_lock: true,
            notation_style: ChordNotationStyle::CompactLeadSheet,
        }
    }
}

impl StaffLayoutConfig {
    pub fn validate(&self) -> Result<(), ChordSpecError> {
        if !self.staff_top_line_y.is_finite() {
            return Err(ChordSpecError::InvalidStaffGeometry(
                "谱表顶线坐标必须为有限值".to_string(),
            ));
        }
        if !self.staff_space_pt.is_finite() || self.staff_space_pt <= 0.0 {
            return Err(ChordSpecError::NegativeDimension(
                "谱间高度必须大于零".to_string(),
            ));
        }
        if !self.min_clearance_spaces.is_finite() || self.min_clearance_spaces < 0.0 {
            return Err(ChordSpecError::NegativeDimension(
                "最小避让间距不能为负".to_string(),
            ));
        }
        if !self.glyph_cap_height_spaces.is_finite() || self.glyph_cap_height_spaces <= 0.0 {
            return Err(ChordSpecError::NegativeDimension(
                "字符高度必须大于零".to_string(),
            ));
        }
        if !self.glyph_descender_spaces.is_finite() || self.glyph_descender_spaces < 0.0 {
            return Err(ChordSpecError::NegativeDimension(
                "字符下伸部不能为负".to_string(),
            ));
        }
        if !self.row_step_spaces.is_finite() || self.row_step_spaces <= 0.0 {
            return Err(ChordSpecError::NegativeDimension(
                "避让堆叠行距必须大于零".to_string(),
            ));
        }
        if !self.horizontal_padding_pt.is_finite() || self.horizontal_padding_pt < 0.0 {
            return Err(ChordSpecError::NegativeDimension(
                "水平避让边距不能为负".to_string(),
            ));
        }
        if self.max_stack_rows == 0 {
            return Err(ChordSpecError::InvalidStaffGeometry(
                "最大避让堆叠行数至少为 1".to_string(),
            ));
        }
        Ok(())
    }

    pub fn estimate_symbol_width_pt(&self, text: &str, is_slash: bool) -> f64 {
        let count = text.chars().count().max(1) as f64;
        let base = count * self.char_advance_spaces * self.staff_space_pt;
        if is_slash {
            base * self.slash_width_multiplier
        } else {
            base
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChordPlacementInput {
    pub symbol_id: String,
    pub measure_index: u32,
    pub system_index: u32,
    pub anchor_tick: u64,
    pub anchor_x: f64,
    pub symbol: ChordSymbol,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChordPlacementResult {
    pub symbol_id: String,
    pub formatted_text: String,
    pub measure_index: u32,
    pub system_index: u32,
    pub anchor_tick: u64,
    pub left_x: f64,
    pub right_x: f64,
    pub baseline_y: f64,
    pub bottom_y: f64,
    pub top_y: f64,
    pub stack_row: u8,
    pub avoided_obstacle_ids: BTreeSet<String>,
    pub clearance_above_staff_spaces: f64,
    pub had_horizontal_collision: bool,
    pub had_overflow_warning: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemBaselineSummary {
    pub system_index: u32,
    pub baseline_y: f64,
    pub max_stack_row: u8,
    pub placement_count: usize,
    pub collision_count: usize,
    pub overflow_count: usize,
    pub max_clearance_spaces: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngravingLayoutReport {
    pub placements: Vec<ChordPlacementResult>,
    pub system_summaries: BTreeMap<u32, SystemBaselineSummary>,
    pub measure_counts: BTreeMap<u32, usize>,
    pub total_obstacles_avoided: usize,
    pub total_collisions: usize,
    pub total_overflows: usize,
}

fn validate_obstacle(obstacle: &StaffObstacle) -> Result<(), ChordSpecError> {
    if obstacle.start_tick > obstacle.end_tick {
        return Err(ChordSpecError::InvalidTimeSpan {
            start_tick: obstacle.start_tick,
            end_tick: obstacle.end_tick,
        });
    }
    if !obstacle.left_x.is_finite() || !obstacle.right_x.is_finite() || !obstacle.top_y.is_finite()
    {
        return Err(ChordSpecError::InvalidStaffGeometry(
            "障碍物包围盒坐标必须为有限值".to_string(),
        ));
    }
    if obstacle.right_x < obstacle.left_x {
        return Err(ChordSpecError::InvalidStaffGeometry(
            "障碍物右边界不能小于左边界".to_string(),
        ));
    }
    Ok(())
}

fn compute_horizontal_span(
    anchor_x: f64,
    width_pt: f64,
    root_text_len: usize,
    total_text_len: usize,
    alignment: ChordAlignment,
) -> (f64, f64) {
    match alignment {
        ChordAlignment::Left => (anchor_x, anchor_x + width_pt),
        ChordAlignment::Center => (anchor_x - width_pt * 0.5, anchor_x + width_pt * 0.5),
        ChordAlignment::RootAligned => {
            let ratio = if total_text_len == 0 {
                0.5
            } else {
                (root_text_len as f64 / total_text_len as f64).clamp(0.15, 0.85)
            };
            let left_part = width_pt * ratio * 0.5;
            (anchor_x - left_part, anchor_x - left_part + width_pt)
        }
    }
}

fn ranges_overlap(a_left: f64, a_right: f64, b_left: f64, b_right: f64, padding: f64) -> bool {
    a_left < b_right + padding && b_left < a_right + padding
}

pub fn compute_avoidance_layout(
    inputs: &[ChordPlacementInput],
    obstacles: &[StaffObstacle],
    config: &StaffLayoutConfig,
) -> Result<EngravingLayoutReport, ChordSpecError> {
    config.validate()?;
    for obstacle in obstacles {
        validate_obstacle(obstacle)?;
    }

    let mut ordered_inputs: Vec<&ChordPlacementInput> = inputs.iter().collect();
    ordered_inputs.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.measure_index.cmp(&b.measure_index))
            .then_with(|| a.anchor_tick.cmp(&b.anchor_tick))
            .then_with(|| a.anchor_x.total_cmp(&b.anchor_x))
            .then_with(|| a.symbol_id.cmp(&b.symbol_id))
    });

    let base_y = config.staff_top_line_y
        + (config.min_clearance_spaces + config.glyph_descender_spaces) * config.staff_space_pt;

    let mut placements = Vec::with_capacity(ordered_inputs.len());
    let mut system_baselines: BTreeMap<u32, f64> = BTreeMap::new();
    let mut measure_counts: BTreeMap<u32, usize> = BTreeMap::new();
    let mut occupied_by_system: BTreeMap<u32, Vec<(f64, f64, u8)>> = BTreeMap::new();

    for input in ordered_inputs {
        if !input.anchor_x.is_finite() {
            return Err(ChordSpecError::InvalidStaffGeometry(
                "和弦锚点横坐标必须为有限值".to_string(),
            ));
        }

        let formatted_text = input.symbol.format_with_style(config.notation_style);
        let root_text = match config.notation_style {
            ChordNotationStyle::UnicodeGlyph => input.symbol.root.format_unicode(),
            ChordNotationStyle::JazzAscii | ChordNotationStyle::CompactLeadSheet => {
                input.symbol.root.format_ascii()
            }
        };
        let width_pt =
            config.estimate_symbol_width_pt(&formatted_text, input.symbol.bass.is_some());
        let (left_x, right_x) = compute_horizontal_span(
            input.anchor_x,
            width_pt,
            root_text.chars().count(),
            formatted_text.chars().count(),
            config.alignment,
        );

        let mut required_baseline_y = base_y;
        let mut avoided_obstacle_ids = BTreeSet::new();

        for obstacle in obstacles {
            if obstacle.measure_index != input.measure_index {
                continue;
            }
            if !ranges_overlap(
                left_x,
                right_x,
                obstacle.left_x,
                obstacle.right_x,
                config.horizontal_padding_pt,
            ) {
                continue;
            }
            let clearance_pt = (config.min_clearance_spaces
                + obstacle.kind.extra_padding_spaces()
                + config.glyph_descender_spaces)
                * config.staff_space_pt;
            let needed_y = obstacle.top_y + clearance_pt;
            if needed_y > required_baseline_y {
                required_baseline_y = needed_y;
            }
            if obstacle.top_y >= config.staff_top_line_y {
                avoided_obstacle_ids.insert(obstacle.id.clone());
            }
        }

        let current_sys_base = system_baselines.entry(input.system_index).or_insert(base_y);
        if required_baseline_y > *current_sys_base {
            *current_sys_base = required_baseline_y;
        }

        let occ_list = occupied_by_system.entry(input.system_index).or_default();
        let mut stack_row = 0u8;
        let mut had_horizontal_collision = false;
        let mut had_overflow_warning = false;

        loop {
            let collides = occ_list.iter().any(|(ox_left, ox_right, row)| {
                *row == stack_row
                    && ranges_overlap(
                        left_x,
                        right_x,
                        *ox_left,
                        *ox_right,
                        config.horizontal_padding_pt,
                    )
            });
            if !collides {
                break;
            }
            had_horizontal_collision = true;
            if stack_row + 1 >= config.max_stack_rows {
                had_overflow_warning = true;
                break;
            }
            stack_row += 1;
        }
        occ_list.push((left_x, right_x, stack_row));

        let baseline_y = required_baseline_y
            + (stack_row as f64) * config.row_step_spaces * config.staff_space_pt;
        let bottom_y = baseline_y - config.glyph_descender_spaces * config.staff_space_pt;
        let top_y = baseline_y + config.glyph_cap_height_spaces * config.staff_space_pt;
        let clearance_above_staff_spaces =
            (bottom_y - config.staff_top_line_y) / config.staff_space_pt;

        *measure_counts.entry(input.measure_index).or_insert(0) += 1;

        placements.push(ChordPlacementResult {
            symbol_id: input.symbol_id.clone(),
            formatted_text,
            measure_index: input.measure_index,
            system_index: input.system_index,
            anchor_tick: input.anchor_tick,
            left_x,
            right_x,
            baseline_y,
            bottom_y,
            top_y,
            stack_row,
            avoided_obstacle_ids,
            clearance_above_staff_spaces,
            had_horizontal_collision,
            had_overflow_warning,
        });
    }

    if config.system_baseline_lock {
        for placement in &mut placements {
            if let Some(sys_base) = system_baselines.get(&placement.system_index) {
                let locked_y = *sys_base
                    + (placement.stack_row as f64) * config.row_step_spaces * config.staff_space_pt;
                if locked_y > placement.baseline_y {
                    placement.baseline_y = locked_y;
                    placement.bottom_y =
                        locked_y - config.glyph_descender_spaces * config.staff_space_pt;
                    placement.top_y =
                        locked_y + config.glyph_cap_height_spaces * config.staff_space_pt;
                    placement.clearance_above_staff_spaces =
                        (placement.bottom_y - config.staff_top_line_y) / config.staff_space_pt;
                }
            }
        }
    }

    let mut system_summaries = BTreeMap::new();
    let mut total_obstacles_avoided = 0usize;
    let mut total_collisions = 0usize;
    let mut total_overflows = 0usize;

    for placement in &placements {
        total_obstacles_avoided += placement.avoided_obstacle_ids.len();
        if placement.had_horizontal_collision {
            total_collisions += 1;
        }
        if placement.had_overflow_warning {
            total_overflows += 1;
        }

        let summary = system_summaries
            .entry(placement.system_index)
            .or_insert_with(|| SystemBaselineSummary {
                system_index: placement.system_index,
                baseline_y: placement.baseline_y,
                max_stack_row: placement.stack_row,
                placement_count: 0,
                collision_count: 0,
                overflow_count: 0,
                max_clearance_spaces: placement.clearance_above_staff_spaces,
            });
        if placement.stack_row == 0 && placement.baseline_y > summary.baseline_y {
            summary.baseline_y = placement.baseline_y;
        }
        if placement.stack_row > summary.max_stack_row {
            summary.max_stack_row = placement.stack_row;
        }
        summary.placement_count += 1;
        if placement.had_horizontal_collision {
            summary.collision_count += 1;
        }
        if placement.had_overflow_warning {
            summary.overflow_count += 1;
        }
        if placement.clearance_above_staff_spaces > summary.max_clearance_spaces {
            summary.max_clearance_spaces = placement.clearance_above_staff_spaces;
        }
    }

    Ok(EngravingLayoutReport {
        placements,
        system_summaries,
        measure_counts,
        total_obstacles_avoided,
        total_collisions,
        total_overflows,
    })
}
