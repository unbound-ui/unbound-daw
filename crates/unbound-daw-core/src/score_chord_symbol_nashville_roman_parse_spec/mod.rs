use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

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

    pub fn from_diatonic_index(index: i32) -> Self {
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

    pub fn as_ascii_upper(self) -> char {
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

    pub fn from_ascii_upper(ch: char) -> Option<Self> {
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

    pub fn as_symbol(self) -> &'static str {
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
pub struct PitchClassSpelling {
    pub letter: PitchLetter,
    pub accidental: Accidental,
}

impl PitchClassSpelling {
    pub fn new(letter: PitchLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    pub fn semitone(self) -> u8 {
        let base = i32::from(self.letter.natural_semitone());
        let off = i32::from(self.accidental.semitone_offset());
        (base + off).rem_euclid(12) as u8
    }

    pub fn from_semitone(semitone: u8, prefer_flats: bool) -> Self {
        let normalized = semitone % 12;
        if prefer_flats {
            match normalized {
                0 => Self::new(PitchLetter::C, Accidental::Natural),
                1 => Self::new(PitchLetter::D, Accidental::Flat),
                2 => Self::new(PitchLetter::D, Accidental::Natural),
                3 => Self::new(PitchLetter::E, Accidental::Flat),
                4 => Self::new(PitchLetter::E, Accidental::Natural),
                5 => Self::new(PitchLetter::F, Accidental::Natural),
                6 => Self::new(PitchLetter::G, Accidental::Flat),
                7 => Self::new(PitchLetter::G, Accidental::Natural),
                8 => Self::new(PitchLetter::A, Accidental::Flat),
                9 => Self::new(PitchLetter::A, Accidental::Natural),
                10 => Self::new(PitchLetter::B, Accidental::Flat),
                _ => Self::new(PitchLetter::B, Accidental::Natural),
            }
        } else {
            match normalized {
                0 => Self::new(PitchLetter::C, Accidental::Natural),
                1 => Self::new(PitchLetter::C, Accidental::Sharp),
                2 => Self::new(PitchLetter::D, Accidental::Natural),
                3 => Self::new(PitchLetter::D, Accidental::Sharp),
                4 => Self::new(PitchLetter::E, Accidental::Natural),
                5 => Self::new(PitchLetter::F, Accidental::Natural),
                6 => Self::new(PitchLetter::F, Accidental::Sharp),
                7 => Self::new(PitchLetter::G, Accidental::Natural),
                8 => Self::new(PitchLetter::G, Accidental::Sharp),
                9 => Self::new(PitchLetter::A, Accidental::Natural),
                10 => Self::new(PitchLetter::A, Accidental::Sharp),
                _ => Self::new(PitchLetter::B, Accidental::Natural),
            }
        }
    }

    pub fn format_ascii(self) -> String {
        let mut out = String::with_capacity(3);
        out.push(self.letter.as_ascii_upper());
        out.push_str(self.accidental.as_symbol());
        out
    }

    pub fn respell_for_key(self, key: KeySignature) -> Self {
        let target_semi = self.semitone();
        for note in key.scale_spellings() {
            if note.semitone() == target_semi {
                return note;
            }
        }
        Self::from_semitone(target_semi, key.prefer_flats)
    }

    pub fn transpose_by_interval(
        self,
        letter_steps: i8,
        semitones: i8,
    ) -> Result<Self, ChordSpecError> {
        let new_letter = PitchLetter::from_diatonic_index(
            i32::from(self.letter.diatonic_index()) + i32::from(letter_steps),
        );
        let target_semi = (i32::from(self.semitone()) + i32::from(semitones)).rem_euclid(12);
        let natural_semi = i32::from(new_letter.natural_semitone());
        let mut diff = target_semi - natural_semi;
        if diff > 6 {
            diff -= 12;
        } else if diff < -6 {
            diff += 12;
        }
        let accidental = Accidental::from_semitone_offset(diff as i8).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidTransposition,
                "转调后产生超出重升/重降范围的变音记号",
                0,
            )
        })?;
        Ok(Self::new(new_letter, accidental))
    }

    pub fn transpose_between_keys(
        self,
        source_key: KeySignature,
        target_key: KeySignature,
    ) -> Result<Self, ChordSpecError> {
        let letter_steps = i32::from(target_key.tonic.letter.diatonic_index())
            - i32::from(source_key.tonic.letter.diatonic_index());
        let semitones =
            i32::from(target_key.tonic.semitone()) - i32::from(source_key.tonic.semitone());
        let normalized_steps = letter_steps.rem_euclid(7) as i8;
        let normalized_semitones = semitones.rem_euclid(12) as i8;
        let candidate = self.transpose_by_interval(normalized_steps, normalized_semitones);
        match candidate {
            Ok(spelled) => Ok(spelled),
            Err(_) => Ok(Self::from_semitone(
                (i32::from(self.semitone()) + semitones).rem_euclid(12) as u8,
                target_key.prefer_flats,
            )),
        }
    }
}

impl fmt::Display for PitchClassSpelling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_ascii())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub fn intervals(self) -> [i8; 7] {
        match self {
            Self::Major => [0, 2, 4, 5, 7, 9, 11],
            Self::Minor => [0, 2, 3, 5, 7, 8, 10],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub tonic: PitchClassSpelling,
    pub mode: KeyMode,
    pub prefer_flats: bool,
}

impl KeySignature {
    pub fn new(tonic: PitchClassSpelling, mode: KeyMode) -> Result<Self, ChordSpecError> {
        let fifths = Self::compute_fifths(tonic, mode).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidKeySignature,
                format!(
                    "无法为调性 {} {} 建立标准五度圈调号",
                    tonic,
                    mode.label_zh()
                ),
                0,
            )
        })?;
        let prefer_flats = fifths < 0;
        Ok(Self {
            tonic,
            mode,
            prefer_flats,
        })
    }

    pub fn from_fifths(fifths: i8, mode: KeyMode) -> Result<Self, ChordSpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(ChordSpecError::new(
                ChordSpecErrorKind::InvalidKeySignature,
                "五度圈升降号数量必须在 -7 到 +7 之间",
                0,
            ));
        }
        let major_tonic = match fifths {
            -7 => PitchClassSpelling::new(PitchLetter::C, Accidental::Flat),
            -6 => PitchClassSpelling::new(PitchLetter::G, Accidental::Flat),
            -5 => PitchClassSpelling::new(PitchLetter::D, Accidental::Flat),
            -4 => PitchClassSpelling::new(PitchLetter::A, Accidental::Flat),
            -3 => PitchClassSpelling::new(PitchLetter::E, Accidental::Flat),
            -2 => PitchClassSpelling::new(PitchLetter::B, Accidental::Flat),
            -1 => PitchClassSpelling::new(PitchLetter::F, Accidental::Natural),
            0 => PitchClassSpelling::new(PitchLetter::C, Accidental::Natural),
            1 => PitchClassSpelling::new(PitchLetter::G, Accidental::Natural),
            2 => PitchClassSpelling::new(PitchLetter::D, Accidental::Natural),
            3 => PitchClassSpelling::new(PitchLetter::A, Accidental::Natural),
            4 => PitchClassSpelling::new(PitchLetter::E, Accidental::Natural),
            5 => PitchClassSpelling::new(PitchLetter::B, Accidental::Natural),
            6 => PitchClassSpelling::new(PitchLetter::F, Accidental::Sharp),
            _ => PitchClassSpelling::new(PitchLetter::C, Accidental::Sharp),
        };
        let tonic = match mode {
            KeyMode::Major => major_tonic,
            KeyMode::Minor => major_tonic.transpose_by_interval(-2, -3)?,
        };
        Ok(Self {
            tonic,
            mode,
            prefer_flats: fifths < 0,
        })
    }

    fn compute_fifths(tonic: PitchClassSpelling, mode: KeyMode) -> Option<i8> {
        let major_tonic = match mode {
            KeyMode::Major => tonic,
            KeyMode::Minor => tonic.transpose_by_interval(2, 3).ok()?,
        };
        let found = match (major_tonic.letter, major_tonic.accidental) {
            (PitchLetter::C, Accidental::Flat) => Some(-7),
            (PitchLetter::G, Accidental::Flat) => Some(-6),
            (PitchLetter::D, Accidental::Flat) => Some(-5),
            (PitchLetter::A, Accidental::Flat) => Some(-4),
            (PitchLetter::E, Accidental::Flat) => Some(-3),
            (PitchLetter::B, Accidental::Flat) => Some(-2),
            (PitchLetter::F, Accidental::Natural) => Some(-1),
            (PitchLetter::C, Accidental::Natural) => Some(0),
            (PitchLetter::G, Accidental::Natural) => Some(1),
            (PitchLetter::D, Accidental::Natural) => Some(2),
            (PitchLetter::A, Accidental::Natural) => Some(3),
            (PitchLetter::E, Accidental::Natural) => Some(4),
            (PitchLetter::B, Accidental::Natural) => Some(5),
            (PitchLetter::F, Accidental::Sharp) => Some(6),
            (PitchLetter::C, Accidental::Sharp) => Some(7),
            _ => None,
        };
        found
    }

    pub fn fifths(self) -> Option<i8> {
        Self::compute_fifths(self.tonic, self.mode)
    }

    pub fn scale_spellings(self) -> [PitchClassSpelling; 7] {
        let intervals = self.mode.intervals();
        let mut out = [self.tonic; 7];
        for (idx, interval) in intervals.iter().enumerate() {
            if let Ok(spelled) = self.tonic.transpose_by_interval(idx as i8, *interval) {
                out[idx] = spelled;
            }
        }
        out
    }

    pub fn format_label(self) -> String {
        format!("{} {}", self.tonic, self.mode.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordSpecErrorKind {
    EmptyInput,
    InvalidRoot,
    InvalidBass,
    InvalidQuality,
    InvalidExtension,
    InvalidAlteration,
    ConflictingAlteration,
    TrailingTokens,
    InvalidKeySignature,
    InvalidTransposition,
    InvalidRomanNumeral,
    InvalidNashvilleSymbol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSpecError {
    pub kind: ChordSpecErrorKind,
    pub message: String,
    pub byte_offset: usize,
}

impl ChordSpecError {
    pub fn new(kind: ChordSpecErrorKind, message: impl Into<String>, byte_offset: usize) -> Self {
        Self {
            kind,
            message: message.into(),
            byte_offset,
        }
    }
}

impl fmt::Display for ChordSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "第 {} 字节处错误：{}", self.byte_offset, self.message)
    }
}

impl std::error::Error for ChordSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant,
    Diminished,
    HalfDiminished,
    Augmented,
    Power,
    Major6,
    Minor6,
    Major7,
    Minor7,
    MinorMajor7,
    Diminished7,
    Augmented7,
    AugmentedMajor7,
}

impl ChordQuality {
    pub fn is_minor_family(self) -> bool {
        matches!(
            self,
            Self::Minor | Self::Minor6 | Self::Minor7 | Self::MinorMajor7
        )
    }

    pub fn is_dominant_family(self) -> bool {
        matches!(self, Self::Dominant | Self::Augmented7)
    }

    pub fn base_intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Dominant => &[0, 4, 7, 10],
            Self::Diminished => &[0, 3, 6],
            Self::HalfDiminished => &[0, 3, 6, 10],
            Self::Augmented => &[0, 4, 8],
            Self::Power => &[0, 7],
            Self::Major6 => &[0, 4, 7, 9],
            Self::Minor6 => &[0, 3, 7, 9],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::Augmented7 => &[0, 4, 8, 10],
            Self::AugmentedMajor7 => &[0, 4, 8, 11],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExtensionDegree {
    Ninth,
    Eleventh,
    Thirteenth,
}

impl ExtensionDegree {
    pub fn number(self) -> u8 {
        match self {
            Self::Ninth => 9,
            Self::Eleventh => 11,
            Self::Thirteenth => 13,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Suspension {
    Sus2,
    Sus4,
}

impl Suspension {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Alteration {
    pub degree: u8,
    pub accidental: Accidental,
}

impl Alteration {
    pub fn new(degree: u8, accidental: Accidental) -> Self {
        Self { degree, accidental }
    }

    pub fn format_ascii(self) -> String {
        format!("{}{}", self.accidental.as_symbol(), self.degree)
    }

    pub fn semitone_value(self) -> Option<u8> {
        let base = match self.degree {
            5 => 7_i32,
            9 => 2_i32,
            11 => 5_i32,
            13 => 9_i32,
            _ => return None,
        };
        let off = i32::from(self.accidental.semitone_offset());
        Some((base + off).rem_euclid(12) as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AddedTone {
    pub degree: u8,
    pub accidental: Accidental,
}

impl AddedTone {
    pub fn new(degree: u8, accidental: Accidental) -> Self {
        Self { degree, accidental }
    }

    pub fn format_ascii(self) -> String {
        format!("add{}{}", self.accidental.as_symbol(), self.degree)
    }

    pub fn semitone_value(self) -> Option<u8> {
        let base = match self.degree {
            2 | 9 => 2_i32,
            4 | 11 => 5_i32,
            6 | 13 => 9_i32,
            _ => return None,
        };
        let off = i32::from(self.accidental.semitone_offset());
        Some((base + off).rem_euclid(12) as u8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordSymbol {
    pub root: PitchClassSpelling,
    pub quality: ChordQuality,
    pub highest_extension: Option<ExtensionDegree>,
    pub suspension: Option<Suspension>,
    pub alterations: BTreeSet<Alteration>,
    pub added_tones: BTreeSet<AddedTone>,
    pub omissions: BTreeSet<u8>,
    pub bass: Option<PitchClassSpelling>,
}

impl ChordSymbol {
    pub fn new(root: PitchClassSpelling, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            highest_extension: None,
            suspension: None,
            alterations: BTreeSet::new(),
            added_tones: BTreeSet::new(),
            omissions: BTreeSet::new(),
            bass: None,
        }
    }

    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        let root_semi = i32::from(self.root.semitone());
        let mut intervals: BTreeSet<u8> = self.quality.base_intervals().iter().copied().collect();

        if let Some(sus) = self.suspension {
            intervals.remove(&3);
            intervals.remove(&4);
            match sus {
                Suspension::Sus2 => {
                    intervals.insert(2);
                }
                Suspension::Sus4 => {
                    intervals.insert(5);
                }
            }
        }

        if let Some(ext) = self.highest_extension {
            match ext {
                ExtensionDegree::Ninth => {
                    intervals.insert(2);
                }
                ExtensionDegree::Eleventh => {
                    intervals.insert(2);
                    intervals.insert(5);
                }
                ExtensionDegree::Thirteenth => {
                    intervals.insert(2);
                    intervals.insert(5);
                    intervals.insert(9);
                }
            }
        }

        for omit in &self.omissions {
            match omit {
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
                }
                9 => {
                    intervals.remove(&2);
                }
                11 => {
                    intervals.remove(&5);
                }
                13 => {
                    intervals.remove(&9);
                }
                _ => {}
            }
            if let Some(val) = alt.semitone_value() {
                intervals.insert(val);
            }
        }

        for added in &self.added_tones {
            if let Some(val) = added.semitone_value() {
                intervals.insert(val);
            }
        }

        let mut pcs = BTreeSet::new();
        for interval in intervals {
            pcs.insert((root_semi + i32::from(interval)).rem_euclid(12) as u8);
        }
        if let Some(bass) = self.bass {
            pcs.insert(bass.semitone());
        }
        pcs
    }

    pub fn format_suffix(&self) -> String {
        let mut s = String::new();
        match (self.quality, self.highest_extension) {
            (ChordQuality::Major, None) => {}
            (ChordQuality::Minor, None) => s.push('m'),
            (ChordQuality::Dominant, None) => s.push('7'),
            (ChordQuality::Dominant, Some(ext)) => s.push_str(&ext.number().to_string()),
            (ChordQuality::Major7, None) => s.push_str("maj7"),
            (ChordQuality::Major7, Some(ext)) => {
                s.push_str("maj");
                s.push_str(&ext.number().to_string());
            }
            (ChordQuality::Minor7, None) => s.push_str("m7"),
            (ChordQuality::Minor7, Some(ext)) => {
                s.push('m');
                s.push_str(&ext.number().to_string());
            }
            (ChordQuality::MinorMajor7, None) => s.push_str("mMaj7"),
            (ChordQuality::MinorMajor7, Some(ext)) => {
                s.push_str("mMaj");
                s.push_str(&ext.number().to_string());
            }
            (ChordQuality::Diminished, None) => s.push_str("dim"),
            (ChordQuality::Diminished7, None) => s.push_str("dim7"),
            (ChordQuality::HalfDiminished, None) => s.push_str("m7b5"),
            (ChordQuality::Augmented, None) => s.push_str("aug"),
            (ChordQuality::Augmented7, None) => s.push_str("aug7"),
            (ChordQuality::AugmentedMajor7, None) => s.push_str("augMaj7"),
            (ChordQuality::Power, None) => s.push('5'),
            (ChordQuality::Major6, None) => s.push('6'),
            (ChordQuality::Minor6, None) => s.push_str("m6"),
            (quality, Some(ext)) => {
                match quality {
                    ChordQuality::Major => s.push_str("maj"),
                    ChordQuality::Minor => s.push('m'),
                    ChordQuality::Diminished => s.push_str("dim"),
                    ChordQuality::Diminished7 => s.push_str("dim"),
                    ChordQuality::HalfDiminished => s.push_str("m7b5 "),
                    ChordQuality::Augmented => s.push_str("aug"),
                    ChordQuality::Augmented7 => s.push_str("aug"),
                    ChordQuality::AugmentedMajor7 => s.push_str("augMaj"),
                    ChordQuality::Power => s.push('5'),
                    ChordQuality::Major6 => s.push('6'),
                    ChordQuality::Minor6 => s.push_str("m6"),
                    _ => {}
                }
                s.push_str(&ext.number().to_string());
            }
        }

        if let Some(sus) = self.suspension {
            s.push_str(sus.as_str());
        }

        for alt in &self.alterations {
            s.push('(');
            s.push_str(&alt.format_ascii());
            s.push(')');
        }

        for added in &self.added_tones {
            s.push_str(&added.format_ascii());
        }

        for omit in &self.omissions {
            s.push_str(&format!("(no{omit})"));
        }

        s
    }

    pub fn format_canonical(&self) -> String {
        let mut s = self.root.format_ascii();
        s.push_str(&self.format_suffix());
        if let Some(bass) = self.bass {
            s.push('/');
            s.push_str(&bass.format_ascii());
        }
        s
    }

    pub fn transpose_between_keys(
        &self,
        source_key: KeySignature,
        target_key: KeySignature,
    ) -> Result<Self, ChordSpecError> {
        let new_root = self.root.transpose_between_keys(source_key, target_key)?;
        let new_bass = match self.bass {
            Some(bass) => Some(bass.transpose_between_keys(source_key, target_key)?),
            None => None,
        };
        Ok(Self {
            root: new_root,
            quality: self.quality,
            highest_extension: self.highest_extension,
            suspension: self.suspension,
            alterations: self.alterations.clone(),
            added_tones: self.added_tones.clone(),
            omissions: self.omissions.clone(),
            bass: new_bass,
        })
    }

    pub fn transpose_semitones(
        &self,
        semitones: i8,
        prefer_flats: bool,
    ) -> Result<Self, ChordSpecError> {
        let new_root = PitchClassSpelling::from_semitone(
            (i32::from(self.root.semitone()) + i32::from(semitones)).rem_euclid(12) as u8,
            prefer_flats,
        );
        let new_bass = self.bass.map(|bass| {
            PitchClassSpelling::from_semitone(
                (i32::from(bass.semitone()) + i32::from(semitones)).rem_euclid(12) as u8,
                prefer_flats,
            )
        });
        Ok(Self {
            root: new_root,
            quality: self.quality,
            highest_extension: self.highest_extension,
            suspension: self.suspension,
            alterations: self.alterations.clone(),
            added_tones: self.added_tones.clone(),
            omissions: self.omissions.clone(),
            bass: new_bass,
        })
    }
}

impl fmt::Display for ChordSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_canonical())
    }
}

fn parse_accidental_prefix(input: &str) -> (Accidental, usize) {
    if input.starts_with("##") {
        (Accidental::DoubleSharp, 2)
    } else if input.starts_with("bb") {
        (Accidental::DoubleFlat, 2)
    } else if input.starts_with('#') {
        (Accidental::Sharp, 1)
    } else if input.starts_with('♯') {
        (Accidental::Sharp, '♯'.len_utf8())
    } else if input.starts_with('b') {
        (Accidental::Flat, 1)
    } else if input.starts_with('♭') {
        (Accidental::Flat, '♭'.len_utf8())
    } else {
        (Accidental::Natural, 0)
    }
}

fn parse_pitch_spelling(
    input: &str,
    base_offset: usize,
    is_bass: bool,
) -> Result<(PitchClassSpelling, usize), ChordSpecError> {
    let mut chars = input.chars();
    let Some(first) = chars.next() else {
        let kind = if is_bass {
            ChordSpecErrorKind::InvalidBass
        } else {
            ChordSpecErrorKind::InvalidRoot
        };
        let msg = if is_bass {
            "斜杠低音不能为空"
        } else {
            "和弦根音不能为空"
        };
        return Err(ChordSpecError::new(kind, msg, base_offset));
    };
    let letter = PitchLetter::from_ascii_upper(first.to_ascii_uppercase()).ok_or_else(|| {
        let kind = if is_bass {
            ChordSpecErrorKind::InvalidBass
        } else {
            ChordSpecErrorKind::InvalidRoot
        };
        let msg = if is_bass {
            format!("无效的斜杠低音字母：{first}")
        } else {
            format!("无效的和弦根音字母：{first}")
        };
        ChordSpecError::new(kind, msg, base_offset)
    })?;
    let rest = &input[first.len_utf8()..];
    let (accidental, acc_len) = parse_accidental_prefix(rest);
    Ok((
        PitchClassSpelling::new(letter, accidental),
        first.len_utf8() + acc_len,
    ))
}

fn parse_number_prefix(input: &str) -> Option<(u8, usize)> {
    let mut end = 0;
    for ch in input.chars() {
        if ch.is_ascii_digit() {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    let val = input[..end].parse::<u8>().ok()?;
    Some((val, end))
}

fn insert_alteration(
    alterations: &mut BTreeSet<Alteration>,
    alt: Alteration,
    offset: usize,
) -> Result<(), ChordSpecError> {
    for existing in alterations.iter() {
        if existing.degree == alt.degree && existing.accidental != alt.accidental {
            return Err(ChordSpecError::new(
                ChordSpecErrorKind::ConflictingAlteration,
                format!(
                    "同一变化音级 {} 存在冲突变音：{} 与 {}",
                    alt.degree,
                    existing.format_ascii(),
                    alt.format_ascii()
                ),
                offset,
            ));
        }
    }
    alterations.insert(alt);
    Ok(())
}

fn upgrade_extension(current: &mut Option<ExtensionDegree>, degree: u8) {
    let incoming = match degree {
        9 => Some(ExtensionDegree::Ninth),
        11 => Some(ExtensionDegree::Eleventh),
        13 => Some(ExtensionDegree::Thirteenth),
        _ => None,
    };
    if let Some(ext) = incoming {
        match *current {
            Some(prev) if prev.number() >= ext.number() => {}
            _ => *current = Some(ext),
        }
    }
}

pub fn parse_chord_symbol(input: &str) -> Result<ChordSymbol, ChordSpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChordSpecError::new(
            ChordSpecErrorKind::EmptyInput,
            "和弦标记文本不能为空",
            0,
        ));
    }

    let leading_ws = input.len() - input.trim_start().len();
    let (body, bass_part, bass_offset) = match trimmed.find('/') {
        Some(idx) => {
            if trimmed[idx + 1..].contains('/') {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidBass,
                    "和弦标记最多允许一个斜杠低音分隔符",
                    leading_ws + idx,
                ));
            }
            (
                &trimmed[..idx],
                Some(&trimmed[idx + 1..]),
                leading_ws + idx + 1,
            )
        }
        None => (trimmed, None, 0),
    };

    let (root, root_len) = parse_pitch_spelling(body, leading_ws, false)?;
    let bass = match bass_part {
        Some(bp) => {
            let bp_trim = bp.trim();
            if bp_trim.is_empty() {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidBass,
                    "斜杠低音不能为空",
                    bass_offset,
                ));
            }
            let (bass_spelling, consumed) = parse_pitch_spelling(bp_trim, bass_offset, true)?;
            if consumed != bp_trim.len() {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidBass,
                    format!("斜杠低音包含多余字符：{}", &bp_trim[consumed..]),
                    bass_offset + consumed,
                ));
            }
            Some(bass_spelling)
        }
        None => None,
    };

    let mut quality = ChordQuality::Major;
    let mut highest_extension = None;
    let mut suspension = None;
    let mut alterations = BTreeSet::new();
    let mut added_tones = BTreeSet::new();
    let mut omissions = BTreeSet::new();

    let mut cursor = root_len;
    let rest = &body[cursor..];

    if let Some(after) = rest.strip_prefix("m7b5") {
        quality = ChordQuality::HalfDiminished;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest.strip_prefix("ø7") {
        quality = ChordQuality::HalfDiminished;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest.strip_prefix('ø') {
        quality = ChordQuality::HalfDiminished;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest
        .strip_prefix("minMaj")
        .or_else(|| rest.strip_prefix("mMaj"))
        .or_else(|| rest.strip_prefix("m(maj"))
    {
        quality = ChordQuality::MinorMajor7;
        cursor += rest.len() - after.len();
        if rest.starts_with("m(maj") {
            let inner = &body[cursor..];
            if let Some((num, nlen)) = parse_number_prefix(inner) {
                upgrade_extension(&mut highest_extension, num);
                cursor += nlen;
            }
            if body[cursor..].starts_with(')') {
                cursor += 1;
            }
        }
    } else if let Some(after) = rest
        .strip_prefix("augMaj")
        .or_else(|| rest.strip_prefix("augM"))
    {
        quality = ChordQuality::AugmentedMajor7;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest
        .strip_prefix("maj")
        .or_else(|| rest.strip_prefix('Δ'))
        .or_else(|| rest.strip_prefix('M'))
    {
        if let Some((num, nlen)) = parse_number_prefix(after) {
            if matches!(num, 7 | 9 | 11 | 13) {
                quality = ChordQuality::Major7;
                upgrade_extension(&mut highest_extension, num);
                cursor += rest.len() - after.len() + nlen;
            } else if num == 6 {
                quality = ChordQuality::Major6;
                cursor += rest.len() - after.len() + nlen;
            } else {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidExtension,
                    format!("不支持的大和弦延伸音级：{num}"),
                    leading_ws + cursor,
                ));
            }
        } else {
            quality = ChordQuality::Major7;
            cursor += rest.len() - after.len();
        }
    } else if let Some(after) = rest
        .strip_prefix("dim7")
        .or_else(|| rest.strip_prefix("°7"))
    {
        quality = ChordQuality::Diminished7;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest.strip_prefix("dim").or_else(|| rest.strip_prefix('°')) {
        quality = ChordQuality::Diminished;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest
        .strip_prefix("aug7")
        .or_else(|| rest.strip_prefix("+7"))
    {
        quality = ChordQuality::Augmented7;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest.strip_prefix("aug").or_else(|| rest.strip_prefix('+')) {
        quality = ChordQuality::Augmented;
        cursor += rest.len() - after.len();
    } else if let Some(after) = rest
        .strip_prefix("min")
        .or_else(|| rest.strip_prefix('m'))
        .or_else(|| rest.strip_prefix('-'))
    {
        quality = ChordQuality::Minor;
        cursor += rest.len() - after.len();
        if let Some((num, nlen)) = parse_number_prefix(&body[cursor..]) {
            match num {
                6 => {
                    quality = ChordQuality::Minor6;
                    cursor += nlen;
                }
                7 => {
                    quality = ChordQuality::Minor7;
                    cursor += nlen;
                }
                9 | 11 | 13 => {
                    quality = ChordQuality::Minor7;
                    upgrade_extension(&mut highest_extension, num);
                    cursor += nlen;
                }
                _ => {
                    return Err(ChordSpecError::new(
                        ChordSpecErrorKind::InvalidExtension,
                        format!("不支持的小和弦延伸音级：{num}"),
                        leading_ws + cursor,
                    ));
                }
            }
        }
    } else if let Some((num, nlen)) = parse_number_prefix(rest) {
        match num {
            5 => {
                quality = ChordQuality::Power;
                cursor += nlen;
            }
            6 => {
                quality = ChordQuality::Major6;
                cursor += nlen;
            }
            7 => {
                quality = ChordQuality::Dominant;
                cursor += nlen;
            }
            9 | 11 | 13 => {
                quality = ChordQuality::Dominant;
                upgrade_extension(&mut highest_extension, num);
                cursor += nlen;
            }
            _ => {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidExtension,
                    format!("不支持的和弦数字音级：{num}"),
                    leading_ws + cursor,
                ));
            }
        }
    }

    while cursor < body.len() {
        let slice = &body[cursor..];
        let abs_offset = leading_ws + cursor;

        if slice.starts_with(' ') || slice.starts_with('\t') {
            cursor += 1;
            continue;
        }

        let (token, consumed_outer) = if slice.starts_with('(') {
            let Some(close_idx) = slice.find(')') else {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidAlteration,
                    "未闭合的括号变化音标记",
                    abs_offset,
                ));
            };
            (&slice[1..close_idx], close_idx + 1)
        } else {
            (slice, 0)
        };

        if consumed_outer > 0 {
            let mut inner_cursor = 0;
            while inner_cursor < token.len() {
                let inner = &token[inner_cursor..];
                if inner.starts_with(',') || inner.starts_with(' ') {
                    inner_cursor += 1;
                    continue;
                }
                let used = parse_modifier(
                    inner,
                    abs_offset + 1 + inner_cursor,
                    &mut highest_extension,
                    &mut suspension,
                    &mut alterations,
                    &mut added_tones,
                    &mut omissions,
                )?;
                inner_cursor += used;
            }
            cursor += consumed_outer;
        } else {
            let used = parse_modifier(
                token,
                abs_offset,
                &mut highest_extension,
                &mut suspension,
                &mut alterations,
                &mut added_tones,
                &mut omissions,
            )?;
            cursor += used;
        }
    }

    Ok(ChordSymbol {
        root,
        quality,
        highest_extension,
        suspension,
        alterations,
        added_tones,
        omissions,
        bass,
    })
}

fn parse_modifier(
    input: &str,
    abs_offset: usize,
    highest_extension: &mut Option<ExtensionDegree>,
    suspension: &mut Option<Suspension>,
    alterations: &mut BTreeSet<Alteration>,
    added_tones: &mut BTreeSet<AddedTone>,
    omissions: &mut BTreeSet<u8>,
) -> Result<usize, ChordSpecError> {
    if let Some(after) = input.strip_prefix("sus2") {
        *suspension = Some(Suspension::Sus2);
        return Ok(input.len() - after.len());
    }
    if let Some(after) = input.strip_prefix("sus4") {
        *suspension = Some(Suspension::Sus4);
        return Ok(input.len() - after.len());
    }
    if let Some(after) = input.strip_prefix("sus") {
        *suspension = Some(Suspension::Sus4);
        return Ok(input.len() - after.len());
    }
    if let Some(after) = input.strip_prefix("add") {
        let (acc, acc_len) = parse_accidental_prefix(after);
        let num_slice = &after[acc_len..];
        let (degree, num_len) = parse_number_prefix(num_slice).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidExtension,
                "add 后必须跟随有效音级数字",
                abs_offset,
            )
        })?;
        if !matches!(degree, 2 | 4 | 6 | 9 | 11 | 13) {
            return Err(ChordSpecError::new(
                ChordSpecErrorKind::InvalidExtension,
                format!("不支持的 add 音级：{degree}"),
                abs_offset,
            ));
        }
        added_tones.insert(AddedTone::new(degree, acc));
        return Ok(3 + acc_len + num_len);
    }
    if let Some(after) = input.strip_prefix("no") {
        let (degree, num_len) = parse_number_prefix(after).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidExtension,
                "no 后必须跟随省略音级数字",
                abs_offset,
            )
        })?;
        if !matches!(degree, 3 | 5) {
            return Err(ChordSpecError::new(
                ChordSpecErrorKind::InvalidExtension,
                format!("仅支持省略 3 音或 5 音，收到：{degree}"),
                abs_offset,
            ));
        }
        omissions.insert(degree);
        return Ok(2 + num_len);
    }
    if let Some(after) = input.strip_prefix("alt") {
        insert_alteration(
            alterations,
            Alteration::new(5, Accidental::Flat),
            abs_offset,
        )?;
        insert_alteration(
            alterations,
            Alteration::new(9, Accidental::Flat),
            abs_offset,
        )?;
        return Ok(input.len() - after.len());
    }

    let (acc, acc_len) = parse_accidental_prefix(input);
    if acc != Accidental::Natural {
        let num_slice = &input[acc_len..];
        let (degree, num_len) = parse_number_prefix(num_slice).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidAlteration,
                "变音记号后必须跟随音级数字",
                abs_offset,
            )
        })?;
        if !matches!(degree, 5 | 9 | 11 | 13) {
            return Err(ChordSpecError::new(
                ChordSpecErrorKind::InvalidAlteration,
                format!("不支持的变化音级：{degree}"),
                abs_offset,
            ));
        }
        insert_alteration(alterations, Alteration::new(degree, acc), abs_offset)?;
        return Ok(acc_len + num_len);
    }

    if let Some((num, num_len)) = parse_number_prefix(input) {
        if matches!(num, 9 | 11 | 13) {
            upgrade_extension(highest_extension, num);
            return Ok(num_len);
        }
        if num == 7 {
            return Ok(num_len);
        }
        return Err(ChordSpecError::new(
            ChordSpecErrorKind::InvalidExtension,
            format!("不支持的延伸音级：{num}"),
            abs_offset,
        ));
    }

    Err(ChordSpecError::new(
        ChordSpecErrorKind::TrailingTokens,
        format!("无法识别的和弦后缀片段：{input}"),
        abs_offset,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RomanDegree {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
}

impl RomanDegree {
    pub fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Five => 5,
            Self::Six => 6,
            Self::Seven => 7,
        }
    }

    pub fn from_number(num: u8) -> Option<Self> {
        match num {
            1 => Some(Self::One),
            2 => Some(Self::Two),
            3 => Some(Self::Three),
            4 => Some(Self::Four),
            5 => Some(Self::Five),
            6 => Some(Self::Six),
            7 => Some(Self::Seven),
            _ => None,
        }
    }

    pub fn as_upper_roman(self) -> &'static str {
        match self {
            Self::One => "I",
            Self::Two => "II",
            Self::Three => "III",
            Self::Four => "IV",
            Self::Five => "V",
            Self::Six => "VI",
            Self::Seven => "VII",
        }
    }

    pub fn as_lower_roman(self) -> &'static str {
        match self {
            Self::One => "i",
            Self::Two => "ii",
            Self::Three => "iii",
            Self::Four => "iv",
            Self::Five => "v",
            Self::Six => "vi",
            Self::Seven => "vii",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomanAnalysis {
    pub accidental: Accidental,
    pub degree: RomanDegree,
    pub is_lowercase: bool,
    pub quality_suffix: String,
    pub secondary_target: Option<RomanDegree>,
    pub bass_degree: Option<(RomanDegree, Accidental)>,
}

impl RomanAnalysis {
    pub fn format_canonical(&self) -> String {
        let mut s = String::new();
        s.push_str(self.accidental.as_symbol());
        if self.is_lowercase {
            s.push_str(self.degree.as_lower_roman());
        } else {
            s.push_str(self.degree.as_upper_roman());
        }
        s.push_str(&self.quality_suffix);
        if let Some(target) = self.secondary_target {
            s.push('/');
            if matches!(
                target,
                RomanDegree::Two | RomanDegree::Three | RomanDegree::Six
            ) {
                s.push_str(target.as_lower_roman());
            } else {
                s.push_str(target.as_upper_roman());
            }
        } else if let Some((bass_deg, bass_acc)) = self.bass_degree {
            s.push('/');
            s.push_str(bass_acc.as_symbol());
            s.push_str(bass_deg.as_upper_roman());
        }
        s
    }
}

impl fmt::Display for RomanAnalysis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_canonical())
    }
}

fn degree_and_accidental_in_key(
    pitch: PitchClassSpelling,
    key: KeySignature,
) -> (RomanDegree, Accidental) {
    let scale = key.scale_spellings();
    let target_letter_idx = pitch.letter.diatonic_index();
    for (idx, scale_note) in scale.iter().enumerate() {
        if scale_note.letter.diatonic_index() == target_letter_idx {
            let diff = i32::from(pitch.accidental.semitone_offset())
                - i32::from(scale_note.accidental.semitone_offset());
            let acc = Accidental::from_semitone_offset(diff as i8).unwrap_or(Accidental::Natural);
            let deg = RomanDegree::from_number((idx + 1) as u8).unwrap_or(RomanDegree::One);
            return (deg, acc);
        }
    }
    let rel_semi =
        (i32::from(pitch.semitone()) - i32::from(key.tonic.semitone())).rem_euclid(12) as u8;
    let intervals = key.mode.intervals();
    for (idx, interval) in intervals.iter().enumerate() {
        if *interval as u8 == rel_semi {
            let deg = RomanDegree::from_number((idx + 1) as u8).unwrap_or(RomanDegree::One);
            return (deg, Accidental::Natural);
        }
    }
    match rel_semi {
        1 => (RomanDegree::Two, Accidental::Flat),
        3 => (RomanDegree::Three, Accidental::Flat),
        6 => (RomanDegree::Four, Accidental::Sharp),
        8 => (RomanDegree::Six, Accidental::Flat),
        10 => (RomanDegree::Seven, Accidental::Flat),
        _ => (RomanDegree::One, Accidental::Natural),
    }
}

fn quality_to_roman_case_and_suffix(chord: &ChordSymbol) -> (bool, String) {
    let mut is_lower = false;
    let mut suffix = String::new();
    match (chord.quality, chord.highest_extension) {
        (ChordQuality::Major, None) => {}
        (ChordQuality::Minor, None) => is_lower = true,
        (ChordQuality::Dominant, None) => suffix.push('7'),
        (ChordQuality::Dominant, Some(ext)) => suffix.push_str(&ext.number().to_string()),
        (ChordQuality::Major7, None) => suffix.push_str("maj7"),
        (ChordQuality::Major7, Some(ext)) => {
            suffix.push_str("maj");
            suffix.push_str(&ext.number().to_string());
        }
        (ChordQuality::Minor7, None) => {
            is_lower = true;
            suffix.push('7');
        }
        (ChordQuality::Minor7, Some(ext)) => {
            is_lower = true;
            suffix.push_str(&ext.number().to_string());
        }
        (ChordQuality::MinorMajor7, None) => {
            is_lower = true;
            suffix.push_str("maj7");
        }
        (ChordQuality::MinorMajor7, Some(ext)) => {
            is_lower = true;
            suffix.push_str("maj");
            suffix.push_str(&ext.number().to_string());
        }
        (ChordQuality::Diminished, None) => {
            is_lower = true;
            suffix.push('°');
        }
        (ChordQuality::Diminished7, None) => {
            is_lower = true;
            suffix.push_str("°7");
        }
        (ChordQuality::HalfDiminished, None) => {
            is_lower = true;
            suffix.push_str("ø7");
        }
        (ChordQuality::Augmented, None) => suffix.push('+'),
        (ChordQuality::Augmented7, None) => suffix.push_str("+7"),
        (ChordQuality::AugmentedMajor7, None) => suffix.push_str("+maj7"),
        (ChordQuality::Power, None) => suffix.push('5'),
        (ChordQuality::Major6, None) => suffix.push('6'),
        (ChordQuality::Minor6, None) => {
            is_lower = true;
            suffix.push('6');
        }
        (_, Some(ext)) => suffix.push_str(&ext.number().to_string()),
    }

    if let Some(sus) = chord.suspension {
        suffix.push_str(sus.as_str());
    }
    for alt in &chord.alterations {
        suffix.push('(');
        suffix.push_str(&alt.format_ascii());
        suffix.push(')');
    }
    for added in &chord.added_tones {
        suffix.push_str(&added.format_ascii());
    }
    for omit in &chord.omissions {
        suffix.push_str(&format!("(no{omit})"));
    }
    (is_lower, suffix)
}

fn detect_secondary_dominant(chord: &ChordSymbol, key: KeySignature) -> Option<RomanDegree> {
    if !matches!(chord.quality, ChordQuality::Dominant | ChordQuality::Major) {
        return None;
    }
    let scale = key.scale_spellings();
    let root_semi = chord.root.semitone();
    let rel_from_tonic =
        (i32::from(root_semi) - i32::from(key.tonic.semitone())).rem_euclid(12) as u8;
    if rel_from_tonic == 7 {
        return None;
    }
    if chord.quality == ChordQuality::Major && matches!(rel_from_tonic, 0 | 5) {
        return None;
    }
    for (idx, scale_note) in scale.iter().enumerate() {
        let deg_num = (idx + 1) as u8;
        if deg_num == 1 {
            continue;
        }
        let target_semi = scale_note.semitone();
        let fifth_above = (i32::from(target_semi) + 7).rem_euclid(12) as u8;
        if root_semi == fifth_above {
            return RomanDegree::from_number(deg_num);
        }
    }
    None
}

pub fn analyze_roman_numeral(
    chord: &ChordSymbol,
    key: KeySignature,
) -> Result<RomanAnalysis, ChordSpecError> {
    if let Some(target_deg) = detect_secondary_dominant(chord, key) {
        let (_, suffix) = quality_to_roman_case_and_suffix(chord);
        return Ok(RomanAnalysis {
            accidental: Accidental::Natural,
            degree: RomanDegree::Five,
            is_lowercase: false,
            quality_suffix: suffix,
            secondary_target: Some(target_deg),
            bass_degree: None,
        });
    }

    let (degree, accidental) = degree_and_accidental_in_key(chord.root, key);
    let (is_lowercase, quality_suffix) = quality_to_roman_case_and_suffix(chord);
    let bass_degree = chord
        .bass
        .map(|bass| degree_and_accidental_in_key(bass, key));

    Ok(RomanAnalysis {
        accidental,
        degree,
        is_lowercase,
        quality_suffix,
        secondary_target: None,
        bass_degree,
    })
}

fn parse_roman_token(
    input: &str,
) -> Result<(Accidental, RomanDegree, bool, usize), ChordSpecError> {
    let (acc, acc_len) = parse_accidental_prefix(input);
    let rest = &input[acc_len..];
    let candidates: &[(&str, RomanDegree, bool)] = &[
        ("VII", RomanDegree::Seven, false),
        ("vii", RomanDegree::Seven, true),
        ("III", RomanDegree::Three, false),
        ("iii", RomanDegree::Three, true),
        ("VI", RomanDegree::Six, false),
        ("vi", RomanDegree::Six, true),
        ("IV", RomanDegree::Four, false),
        ("iv", RomanDegree::Four, true),
        ("II", RomanDegree::Two, false),
        ("ii", RomanDegree::Two, true),
        ("V", RomanDegree::Five, false),
        ("v", RomanDegree::Five, true),
        ("I", RomanDegree::One, false),
        ("i", RomanDegree::One, true),
    ];
    for (pat, deg, lower) in candidates {
        if rest.starts_with(pat) {
            return Ok((acc, *deg, *lower, acc_len + pat.len()));
        }
    }
    Err(ChordSpecError::new(
        ChordSpecErrorKind::InvalidRomanNumeral,
        format!("无法解析罗马数字级数：{input}"),
        0,
    ))
}

pub fn parse_roman_numeral(input: &str) -> Result<RomanAnalysis, ChordSpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChordSpecError::new(
            ChordSpecErrorKind::EmptyInput,
            "罗马数字标记不能为空",
            0,
        ));
    }
    let (main_part, slash_part) = match trimmed.split_once('/') {
        Some((l, r)) => (l, Some(r)),
        None => (trimmed, None),
    };
    let (accidental, degree, is_lowercase, consumed) = parse_roman_token(main_part)?;
    let quality_suffix = main_part[consumed..].to_string();

    let (secondary_target, bass_degree) = match slash_part {
        Some(sp) => {
            let (s_acc, s_deg, _, s_len) = parse_roman_token(sp)?;
            if s_len != sp.len() {
                return Err(ChordSpecError::new(
                    ChordSpecErrorKind::InvalidRomanNumeral,
                    format!("罗马数字斜杠部分包含多余字符：{}", &sp[s_len..]),
                    main_part.len() + 1 + s_len,
                ));
            }
            if degree == RomanDegree::Five
                && s_acc == Accidental::Natural
                && s_deg != RomanDegree::One
            {
                (Some(s_deg), None)
            } else {
                (None, Some((s_deg, s_acc)))
            }
        }
        None => (None, None),
    };

    Ok(RomanAnalysis {
        accidental,
        degree,
        is_lowercase,
        quality_suffix,
        secondary_target,
        bass_degree,
    })
}

pub fn roman_to_chord(
    roman: &RomanAnalysis,
    key: KeySignature,
) -> Result<ChordSymbol, ChordSpecError> {
    let scale = key.scale_spellings();
    let root = if let Some(target_deg) = roman.secondary_target {
        let target_note = scale[(target_deg.number() - 1) as usize];
        target_note.transpose_by_interval(4, 7)?
    } else {
        let base_note = scale[(roman.degree.number() - 1) as usize];
        let base_off = base_note.accidental.semitone_offset();
        let adj_off = base_off + roman.accidental.semitone_offset();
        let acc = Accidental::from_semitone_offset(adj_off).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidTransposition,
                "罗马数字变音超出标准重升/重降范围",
                0,
            )
        })?;
        PitchClassSpelling::new(base_note.letter, acc)
    };

    let bass = match roman.bass_degree {
        Some((b_deg, b_acc)) => {
            let base_note = scale[(b_deg.number() - 1) as usize];
            let adj_off = base_note.accidental.semitone_offset() + b_acc.semitone_offset();
            let acc = Accidental::from_semitone_offset(adj_off).ok_or_else(|| {
                ChordSpecError::new(
                    ChordSpecErrorKind::InvalidTransposition,
                    "罗马数字低音变音超出标准范围",
                    0,
                )
            })?;
            Some(PitchClassSpelling::new(base_note.letter, acc))
        }
        None => None,
    };

    let mut suffix = String::new();
    let q = roman.quality_suffix.as_str();
    if roman.is_lowercase {
        if q.starts_with("°7") {
            suffix.push_str("dim7");
            suffix.push_str(&q["°7".len()..]);
        } else if q.starts_with('°') {
            suffix.push_str("dim");
            suffix.push_str(&q['°'.len_utf8()..]);
        } else if q.starts_with("ø7") {
            suffix.push_str("m7b5");
            suffix.push_str(&q["ø7".len()..]);
        } else if q.starts_with("maj") {
            suffix.push_str("mMaj");
            suffix.push_str(&q["maj".len()..]);
        } else {
            suffix.push('m');
            suffix.push_str(q);
        }
    } else if q.starts_with("+7") {
        suffix.push_str("aug7");
        suffix.push_str(&q["+7".len()..]);
    } else if q.starts_with("+maj") {
        suffix.push_str("augMaj");
        suffix.push_str(&q["+maj".len()..]);
    } else if q.starts_with('+') {
        suffix.push_str("aug");
        suffix.push_str(&q[1..]);
    } else {
        suffix.push_str(q);
    }

    let mut chord_str = root.format_ascii();
    chord_str.push_str(&suffix);
    if let Some(bass_note) = bass {
        chord_str.push('/');
        chord_str.push_str(&bass_note.format_ascii());
    }
    parse_chord_symbol(&chord_str)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NashvilleSymbol {
    pub accidental: Accidental,
    pub degree: u8,
    pub is_minor: bool,
    pub quality_suffix: String,
    pub secondary_target: Option<u8>,
    pub bass_degree: Option<(u8, Accidental)>,
}

impl NashvilleSymbol {
    pub fn format_canonical(&self) -> String {
        let mut s = String::new();
        s.push_str(self.accidental.as_symbol());
        s.push_str(&self.degree.to_string());
        if self.is_minor
            && !self.quality_suffix.starts_with('°')
            && !self.quality_suffix.starts_with('ø')
        {
            s.push('m');
        }
        s.push_str(&self.quality_suffix);
        if let Some(target) = self.secondary_target {
            s.push('/');
            s.push_str(&target.to_string());
        } else if let Some((b_deg, b_acc)) = self.bass_degree {
            s.push('/');
            s.push_str(b_acc.as_symbol());
            s.push_str(&b_deg.to_string());
        }
        s
    }
}

impl fmt::Display for NashvilleSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_canonical())
    }
}

pub fn roman_to_nashville(roman: &RomanAnalysis) -> NashvilleSymbol {
    NashvilleSymbol {
        accidental: roman.accidental,
        degree: roman.degree.number(),
        is_minor: roman.is_lowercase,
        quality_suffix: roman.quality_suffix.clone(),
        secondary_target: roman.secondary_target.map(RomanDegree::number),
        bass_degree: roman.bass_degree.map(|(d, a)| (d.number(), a)),
    }
}

pub fn nashville_to_roman(nns: &NashvilleSymbol) -> Result<RomanAnalysis, ChordSpecError> {
    let degree = RomanDegree::from_number(nns.degree).ok_or_else(|| {
        ChordSpecError::new(
            ChordSpecErrorKind::InvalidNashvilleSymbol,
            format!("纳什维尔音级必须在 1..=7 之间，收到：{}", nns.degree),
            0,
        )
    })?;
    let secondary_target = match nns.secondary_target {
        Some(t) => Some(RomanDegree::from_number(t).ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidNashvilleSymbol,
                format!("副属目标音级必须在 1..=7 之间，收到：{t}"),
                0,
            )
        })?),
        None => None,
    };
    let bass_degree = match nns.bass_degree {
        Some((d, a)) => {
            let deg = RomanDegree::from_number(d).ok_or_else(|| {
                ChordSpecError::new(
                    ChordSpecErrorKind::InvalidNashvilleSymbol,
                    format!("纳什维尔低音级数必须在 1..=7 之间，收到：{d}"),
                    0,
                )
            })?;
            Some((deg, a))
        }
        None => None,
    };
    Ok(RomanAnalysis {
        accidental: nns.accidental,
        degree,
        is_lowercase: nns.is_minor,
        quality_suffix: nns.quality_suffix.clone(),
        secondary_target,
        bass_degree,
    })
}

pub fn chord_to_nashville(
    chord: &ChordSymbol,
    key: KeySignature,
) -> Result<NashvilleSymbol, ChordSpecError> {
    let roman = analyze_roman_numeral(chord, key)?;
    Ok(roman_to_nashville(&roman))
}

pub fn nashville_to_chord(
    nns: &NashvilleSymbol,
    key: KeySignature,
) -> Result<ChordSymbol, ChordSpecError> {
    let roman = nashville_to_roman(nns)?;
    roman_to_chord(&roman, key)
}

pub fn parse_nashville(input: &str) -> Result<NashvilleSymbol, ChordSpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChordSpecError::new(
            ChordSpecErrorKind::EmptyInput,
            "纳什维尔数字标记不能为空",
            0,
        ));
    }
    let (main_part, slash_part) = match trimmed.split_once('/') {
        Some((l, r)) => (l, Some(r)),
        None => (trimmed, None),
    };
    let (accidental, acc_len) = parse_accidental_prefix(main_part);
    let after_acc = &main_part[acc_len..];
    let mut chars = after_acc.chars();
    let Some(deg_ch) = chars.next() else {
        return Err(ChordSpecError::new(
            ChordSpecErrorKind::InvalidNashvilleSymbol,
            "纳什维尔数字缺少音级数字 1-7",
            acc_len,
        ));
    };
    let degree = deg_ch
        .to_digit(10)
        .filter(|d| (1..=7).contains(d))
        .ok_or_else(|| {
            ChordSpecError::new(
                ChordSpecErrorKind::InvalidNashvilleSymbol,
                format!("纳什维尔音级必须为 1-7，收到：{deg_ch}"),
                acc_len,
            )
        })? as u8;
    let rest = &after_acc[deg_ch.len_utf8()..];
    let (is_minor, quality_suffix) = if let Some(after_m) = rest.strip_prefix('m') {
        if after_m.starts_with("aj") {
            (false, rest.to_string())
        } else {
            (true, after_m.to_string())
        }
    } else if let Some(after_dash) = rest.strip_prefix('-') {
        (true, after_dash.to_string())
    } else if rest.starts_with('°') || rest.starts_with('ø') {
        (true, rest.to_string())
    } else {
        (false, rest.to_string())
    };

    let (secondary_target, bass_degree) = match slash_part {
        Some(sp) => {
            let (s_acc, s_acc_len) = parse_accidental_prefix(sp);
            let s_rest = &sp[s_acc_len..];
            let s_deg = s_rest
                .parse::<u8>()
                .ok()
                .filter(|d| (1..=7).contains(d))
                .ok_or_else(|| {
                    ChordSpecError::new(
                        ChordSpecErrorKind::InvalidNashvilleSymbol,
                        format!("无效的纳什维尔斜杠音级：{sp}"),
                        main_part.len() + 1,
                    )
                })?;
            if degree == 5
                && !is_minor
                && s_acc == Accidental::Natural
                && s_deg != 1
                && !quality_suffix.is_empty()
            {
                (Some(s_deg), None)
            } else {
                (None, Some((s_deg, s_acc)))
            }
        }
        None => (None, None),
    };

    Ok(NashvilleSymbol {
        accidental,
        degree,
        is_minor,
        quality_suffix,
        secondary_target,
        bass_degree,
    })
}

pub fn transpose_progression(
    chords: &[&str],
    source_key: KeySignature,
    target_key: KeySignature,
) -> Result<Vec<ChordSymbol>, ChordSpecError> {
    let mut out = Vec::with_capacity(chords.len());
    for raw in chords {
        let parsed = parse_chord_symbol(raw)?;
        out.push(parsed.transpose_between_keys(source_key, target_key)?);
    }
    Ok(out)
}

pub fn analyze_progression(
    chords: &[&str],
    key: KeySignature,
) -> Result<Vec<(ChordSymbol, RomanAnalysis, NashvilleSymbol)>, ChordSpecError> {
    let mut out = Vec::with_capacity(chords.len());
    for raw in chords {
        let parsed = parse_chord_symbol(raw)?;
        let roman = analyze_roman_numeral(&parsed, key)?;
        let nns = roman_to_nashville(&roman);
        out.push((parsed, roman, nns));
    }
    Ok(out)
}

pub fn build_chord_inventory(chords: &[ChordSymbol]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for chord in chords {
        let label = chord.format_canonical();
        *counts.entry(label).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests;
