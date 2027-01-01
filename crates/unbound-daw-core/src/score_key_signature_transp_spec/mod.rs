use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyTranspError {
    InvalidFifths(i8),
    InvalidAlter(i8),
    InvalidOctave(i8),
    InvalidMidiNote(i16),
    InvalidTransposition(i8),
    InvalidMeasure(u32),
    InvalidVoice(u8),
    EmptyInstrumentName,
    SpellingOverflow,
    EmptyPitchSequence,
    InvalidDiatonicStep(i32),
}

impl fmt::Display for KeyTranspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFifths(v) => write!(f, "调号五度圈索引超出有效范围 -7..=7：{v}"),
            Self::InvalidAlter(v) => write!(f, "变音记号半音偏移超出有效范围 -2..=2：{v}"),
            Self::InvalidOctave(v) => write!(f, "八度编号超出有效范围 -1..=9：{v}"),
            Self::InvalidMidiNote(v) => write!(f, "MIDI 音高超出有效范围 0..=127：{v}"),
            Self::InvalidTransposition(v) => write!(f, "移调跨度超出有效范围：{v}"),
            Self::InvalidMeasure(v) => write!(f, "小节编号必须大于零：{v}"),
            Self::InvalidVoice(v) => write!(f, "声部编号超出有效范围 0..=15：{v}"),
            Self::EmptyInstrumentName => write!(f, "移调乐器名称不能为空"),
            Self::SpellingOverflow => write!(f, "音高拼写超出双升或双降可表示范围"),
            Self::EmptyPitchSequence => write!(f, "音符序列不能为空"),
            Self::InvalidDiatonicStep(v) => write!(f, "音级步进超出有效范围：{v}"),
        }
    }
}

impl Error for KeyTranspError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicLetter {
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

    pub fn from_index(idx: i32) -> Self {
        match idx.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn natural_semitone(self) -> i32 {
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

    pub fn label(self) -> &'static str {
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

    pub fn all() -> [Self; 7] {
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

    pub fn step_by(self, steps: i32) -> (Self, i32) {
        let total = self.index() as i32 + steps;
        let carry = total.div_euclid(7);
        (Self::from_index(total), carry)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Alter {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Alter {
    pub fn from_semitones(v: i8) -> Result<Self, KeyTranspError> {
        match v {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            other => Err(KeyTranspError::InvalidAlter(other)),
        }
    }

    pub fn semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn ascii_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn unicode_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "𝄫",
            Self::Flat => "♭",
            Self::Natural => "",
            Self::Sharp => "♯",
            Self::DoubleSharp => "𝄪",
        }
    }

    pub fn explicit_unicode_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "𝄫",
            Self::Flat => "♭",
            Self::Natural => "♮",
            Self::Sharp => "♯",
            Self::DoubleSharp => "𝄪",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

pub fn normalize_fifths(raw: i32) -> i8 {
    let wrapped = (raw + 5).rem_euclid(12) - 5;
    wrapped as i8
}

fn fifths_to_major_tonic(fifths: i8) -> (DiatonicLetter, Alter) {
    match fifths {
        -7 => (DiatonicLetter::C, Alter::Flat),
        -6 => (DiatonicLetter::G, Alter::Flat),
        -5 => (DiatonicLetter::D, Alter::Flat),
        -4 => (DiatonicLetter::A, Alter::Flat),
        -3 => (DiatonicLetter::E, Alter::Flat),
        -2 => (DiatonicLetter::B, Alter::Flat),
        -1 => (DiatonicLetter::F, Alter::Natural),
        0 => (DiatonicLetter::C, Alter::Natural),
        1 => (DiatonicLetter::G, Alter::Natural),
        2 => (DiatonicLetter::D, Alter::Natural),
        3 => (DiatonicLetter::A, Alter::Natural),
        4 => (DiatonicLetter::E, Alter::Natural),
        5 => (DiatonicLetter::B, Alter::Natural),
        6 => (DiatonicLetter::F, Alter::Sharp),
        _ => (DiatonicLetter::C, Alter::Sharp),
    }
}

fn fifths_to_minor_tonic(fifths: i8) -> (DiatonicLetter, Alter) {
    match fifths {
        -7 => (DiatonicLetter::A, Alter::Flat),
        -6 => (DiatonicLetter::E, Alter::Flat),
        -5 => (DiatonicLetter::B, Alter::Flat),
        -4 => (DiatonicLetter::F, Alter::Natural),
        -3 => (DiatonicLetter::C, Alter::Natural),
        -2 => (DiatonicLetter::G, Alter::Natural),
        -1 => (DiatonicLetter::D, Alter::Natural),
        0 => (DiatonicLetter::A, Alter::Natural),
        1 => (DiatonicLetter::E, Alter::Natural),
        2 => (DiatonicLetter::B, Alter::Natural),
        3 => (DiatonicLetter::F, Alter::Sharp),
        4 => (DiatonicLetter::C, Alter::Sharp),
        5 => (DiatonicLetter::G, Alter::Sharp),
        6 => (DiatonicLetter::D, Alter::Sharp),
        _ => (DiatonicLetter::A, Alter::Sharp),
    }
}

fn sharp_order() -> [DiatonicLetter; 7] {
    [
        DiatonicLetter::F,
        DiatonicLetter::C,
        DiatonicLetter::G,
        DiatonicLetter::D,
        DiatonicLetter::A,
        DiatonicLetter::E,
        DiatonicLetter::B,
    ]
}

fn flat_order() -> [DiatonicLetter; 7] {
    [
        DiatonicLetter::B,
        DiatonicLetter::E,
        DiatonicLetter::A,
        DiatonicLetter::D,
        DiatonicLetter::G,
        DiatonicLetter::C,
        DiatonicLetter::F,
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, KeyTranspError> {
        if !(-7..=7).contains(&fifths) {
            return Err(KeyTranspError::InvalidFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Major,
        }
    }

    pub fn a_minor() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Minor,
        }
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn accidental_count(self) -> u8 {
        self.fifths.unsigned_abs()
    }

    pub fn is_sharp(self) -> bool {
        self.fifths > 0
    }

    pub fn is_flat(self) -> bool {
        self.fifths < 0
    }

    pub fn relative(self) -> Self {
        let mode = match self.mode {
            KeyMode::Major => KeyMode::Minor,
            KeyMode::Minor => KeyMode::Major,
        };
        Self {
            fifths: self.fifths,
            mode,
        }
    }

    pub fn parallel(self) -> Option<Self> {
        let target_fifths = match self.mode {
            KeyMode::Major => i32::from(self.fifths) - 3,
            KeyMode::Minor => i32::from(self.fifths) + 3,
        };
        if !(-7..=7).contains(&target_fifths) {
            return None;
        }
        let target_mode = match self.mode {
            KeyMode::Major => KeyMode::Minor,
            KeyMode::Minor => KeyMode::Major,
        };
        Some(Self {
            fifths: target_fifths as i8,
            mode: target_mode,
        })
    }

    pub fn letter_alter(self, letter: DiatonicLetter) -> Alter {
        if self.fifths > 0 {
            let count = self.fifths as usize;
            let order = sharp_order();
            for item in order.iter().take(count) {
                if *item == letter {
                    return Alter::Sharp;
                }
            }
            Alter::Natural
        } else if self.fifths < 0 {
            let count = self.fifths.unsigned_abs() as usize;
            let order = flat_order();
            for item in order.iter().take(count) {
                if *item == letter {
                    return Alter::Flat;
                }
            }
            Alter::Natural
        } else {
            Alter::Natural
        }
    }

    pub fn tonic_spelling(self) -> (DiatonicLetter, Alter) {
        match self.mode {
            KeyMode::Major => fifths_to_major_tonic(self.fifths),
            KeyMode::Minor => fifths_to_minor_tonic(self.fifths),
        }
    }

    pub fn display_name_zh(self) -> String {
        let (letter, alter) = self.tonic_spelling();
        format!(
            "{}{} {}",
            letter.label(),
            alter.unicode_symbol(),
            self.mode.label_zh()
        )
    }

    pub fn scale_spellings(self) -> [(DiatonicLetter, Alter); 7] {
        let (tonic, _) = self.tonic_spelling();
        let mut out = [(DiatonicLetter::C, Alter::Natural); 7];
        for (idx, slot) in out.iter_mut().enumerate() {
            let (letter, _) = tonic.step_by(idx as i32);
            *slot = (letter, self.letter_alter(letter));
        }
        out
    }

    pub fn transpose_by_fifths(self, delta_fifths: i8) -> Result<Self, KeyTranspError> {
        if !(-12..=12).contains(&delta_fifths) {
            return Err(KeyTranspError::InvalidTransposition(delta_fifths));
        }
        let raw = i32::from(self.fifths) + i32::from(delta_fifths);
        let wrapped = if (-7..=7).contains(&raw) {
            raw as i8
        } else {
            normalize_fifths(raw)
        };
        Self::new(wrapped, self.mode)
    }

    pub fn transpose_by_semitones(
        self,
        semitones: i8,
        prefer_flats: bool,
    ) -> Result<Self, KeyTranspError> {
        if !(-24..=24).contains(&semitones) {
            return Err(KeyTranspError::InvalidTransposition(semitones));
        }
        let delta_fifths = i32::from(semitones) * 7;
        let base = (i32::from(self.fifths) + delta_fifths).rem_euclid(12);
        let fifths = match (base, prefer_flats) {
            (0, _) => 0,
            (1, _) => 1,
            (2, _) => 2,
            (3, _) => 3,
            (4, _) => 4,
            (5, true) => -7,
            (5, false) => 5,
            (6, true) => -6,
            (6, false) => 6,
            (7, true) => -5,
            (7, false) => 7,
            (8, _) => -4,
            (9, _) => -3,
            (10, _) => -2,
            _ => -1,
        };
        Self::new(fifths, self.mode)
    }

    pub fn enharmonic_equivalent(self) -> Option<Self> {
        let eq_fifths = match self.fifths {
            5 => -7,
            6 => -6,
            7 => -5,
            -5 => 7,
            -6 => 6,
            -7 => 5,
            _ => return None,
        };
        Some(Self {
            fifths: eq_fifths,
            mode: self.mode,
        })
    }

    pub fn simplify_enharmonic(self) -> Self {
        match self.enharmonic_equivalent() {
            Some(eq) if eq.accidental_count() < self.accidental_count() => eq,
            _ => self,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: DiatonicLetter,
    pub alter: Alter,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(letter: DiatonicLetter, alter: Alter, octave: i8) -> Result<Self, KeyTranspError> {
        if !(-1..=9).contains(&octave) {
            return Err(KeyTranspError::InvalidOctave(octave));
        }
        let pitch = Self {
            letter,
            alter,
            octave,
        };
        let _ = pitch.to_midi()?;
        Ok(pitch)
    }

    pub fn to_midi(self) -> Result<u8, KeyTranspError> {
        let midi = (i32::from(self.octave) + 1) * 12
            + self.letter.natural_semitone()
            + i32::from(self.alter.semitones());
        if !(0..=127).contains(&midi) {
            return Err(KeyTranspError::InvalidMidiNote(midi as i16));
        }
        Ok(midi as u8)
    }

    pub fn from_midi_in_key(
        midi: u8,
        key: KeySignature,
        prefer_flats: bool,
    ) -> Result<Self, KeyTranspError> {
        if midi > 127 {
            return Err(KeyTranspError::InvalidMidiNote(i16::from(midi)));
        }
        let pc = i32::from(midi % 12);
        let base_octave = i32::from(midi / 12) - 1;
        for letter in DiatonicLetter::all() {
            let key_alter = key.letter_alter(letter);
            let letter_pc =
                (letter.natural_semitone() + i32::from(key_alter.semitones())).rem_euclid(12);
            if letter_pc == pc {
                let mut octave = base_octave;
                if letter == DiatonicLetter::B && key_alter == Alter::Sharp && pc == 0 {
                    octave -= 1;
                } else if letter == DiatonicLetter::C && key_alter == Alter::Flat && pc == 11 {
                    octave += 1;
                }
                return Self::new(letter, key_alter, octave as i8);
            }
        }
        let use_flat = if key.is_flat() {
            true
        } else if key.is_sharp() {
            false
        } else {
            prefer_flats
        };
        let (letter, alter) = match (pc, use_flat) {
            (0, _) => (DiatonicLetter::C, Alter::Natural),
            (1, false) => (DiatonicLetter::C, Alter::Sharp),
            (1, true) => (DiatonicLetter::D, Alter::Flat),
            (2, _) => (DiatonicLetter::D, Alter::Natural),
            (3, false) => (DiatonicLetter::D, Alter::Sharp),
            (3, true) => (DiatonicLetter::E, Alter::Flat),
            (4, _) => (DiatonicLetter::E, Alter::Natural),
            (5, _) => (DiatonicLetter::F, Alter::Natural),
            (6, false) => (DiatonicLetter::F, Alter::Sharp),
            (6, true) => (DiatonicLetter::G, Alter::Flat),
            (7, _) => (DiatonicLetter::G, Alter::Natural),
            (8, false) => (DiatonicLetter::G, Alter::Sharp),
            (8, true) => (DiatonicLetter::A, Alter::Flat),
            (9, _) => (DiatonicLetter::A, Alter::Natural),
            (10, false) => (DiatonicLetter::A, Alter::Sharp),
            (10, true) => (DiatonicLetter::B, Alter::Flat),
            _ => (DiatonicLetter::B, Alter::Natural),
        };
        Self::new(letter, alter, base_octave as i8)
    }

    pub fn is_enharmonic_with(self, other: Self) -> Result<bool, KeyTranspError> {
        Ok(self.to_midi()? == other.to_midi()?)
    }

    pub fn enharmonic_alternatives(self) -> Result<Vec<Self>, KeyTranspError> {
        let target_midi = i32::from(self.to_midi()?);
        let mut results = Vec::new();
        for octave in (self.octave - 1)..=(self.octave + 1) {
            if !(-1..=9).contains(&octave) {
                continue;
            }
            for letter in DiatonicLetter::all() {
                let nat = (i32::from(octave) + 1) * 12 + letter.natural_semitone();
                let diff = target_midi - nat;
                if (-2..=2).contains(&diff)
                    && let Ok(alter) = Alter::from_semitones(diff as i8)
                    && let Ok(candidate) = Self::new(letter, alter, octave)
                {
                    results.push(candidate);
                }
            }
        }
        Ok(results)
    }

    pub fn simplify_enharmonic(self, key: KeySignature) -> Result<Self, KeyTranspError> {
        let candidates = self.enharmonic_alternatives()?;
        let mut best = self;
        let mut best_score = enharmonic_cost(self, key);
        for candidate in candidates {
            let score = enharmonic_cost(candidate, key);
            if score < best_score {
                best = candidate;
                best_score = score;
            }
        }
        Ok(best)
    }

    pub fn transpose_diatonic(
        self,
        diatonic_steps: i32,
        chromatic_delta: i8,
    ) -> Result<Self, KeyTranspError> {
        if !(-28..=28).contains(&diatonic_steps) {
            return Err(KeyTranspError::InvalidDiatonicStep(diatonic_steps));
        }
        let target_midi = i32::from(self.to_midi()?) + i32::from(chromatic_delta);
        if !(0..=127).contains(&target_midi) {
            return Err(KeyTranspError::InvalidMidiNote(target_midi as i16));
        }
        let (new_letter, octave_carry) = self.letter.step_by(diatonic_steps);
        let new_octave = i32::from(self.octave) + octave_carry;
        if !(-1..=9).contains(&new_octave) {
            return Err(KeyTranspError::InvalidOctave(new_octave as i8));
        }
        let nat = (new_octave + 1) * 12 + new_letter.natural_semitone();
        let alter_val = target_midi - nat;
        if !(-2..=2).contains(&alter_val) {
            return Err(KeyTranspError::SpellingOverflow);
        }
        let new_alter = Alter::from_semitones(alter_val as i8)?;
        Self::new(new_letter, new_alter, new_octave as i8)
    }

    pub fn transpose_interval(self, interval: TransposeInterval) -> Result<Self, KeyTranspError> {
        self.transpose_diatonic(i32::from(interval.diatonic_steps), interval.semitones)
    }

    pub fn format_scientific(self) -> String {
        format!(
            "{}{}{}",
            self.letter.label(),
            self.alter.ascii_symbol(),
            self.octave
        )
    }
}

fn enharmonic_cost(pitch: SpelledPitch, key: KeySignature) -> (u8, u8, u8) {
    let key_match_penalty = if key.letter_alter(pitch.letter) == pitch.alter {
        0
    } else {
        1
    };
    let abs_alter = pitch.alter.semitones().unsigned_abs();
    let direction_penalty = if key.is_flat() && pitch.alter == Alter::Sharp {
        1
    } else if key.is_sharp() && pitch.alter == Alter::Flat {
        1
    } else {
        0
    };
    (abs_alter, key_match_penalty, direction_penalty)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransposeInterval {
    pub diatonic_steps: i8,
    pub semitones: i8,
}

impl TransposeInterval {
    pub fn new(diatonic_steps: i8, semitones: i8) -> Result<Self, KeyTranspError> {
        if !(-14..=14).contains(&diatonic_steps) {
            return Err(KeyTranspError::InvalidDiatonicStep(i32::from(
                diatonic_steps,
            )));
        }
        if !(-24..=24).contains(&semitones) {
            return Err(KeyTranspError::InvalidTransposition(semitones));
        }
        Ok(Self {
            diatonic_steps,
            semitones,
        })
    }

    pub fn from_semitones_fifths(
        semitones: i8,
        prefer_flats: bool,
    ) -> Result<Self, KeyTranspError> {
        if !(-24..=24).contains(&semitones) {
            return Err(KeyTranspError::InvalidTransposition(semitones));
        }
        let octaves = i32::from(semitones).div_euclid(12);
        let pc = i32::from(semitones).rem_euclid(12);
        let base_steps = match (pc, prefer_flats) {
            (0, _) => 0,
            (1, false) => 0,
            (1, true) => 1,
            (2, _) => 1,
            (3, false) => 1,
            (3, true) => 2,
            (4, _) => 2,
            (5, _) => 3,
            (6, false) => 3,
            (6, true) => 4,
            (7, _) => 4,
            (8, false) => 4,
            (8, true) => 5,
            (9, _) => 5,
            (10, false) => 5,
            (10, true) => 6,
            _ => 6,
        };
        let steps = octaves * 7 + base_steps;
        Self::new(steps as i8, semitones)
    }

    pub fn invert(self) -> Self {
        Self {
            diatonic_steps: -self.diatonic_steps,
            semitones: -self.semitones,
        }
    }

    pub fn fifth_shift(self) -> Result<i8, KeyTranspError> {
        let base_letter = DiatonicLetter::from_index(i32::from(self.diatonic_steps));
        let nat_pc = base_letter.natural_semitone();
        let target_pc = i32::from(self.semitones).rem_euclid(12);
        let mut diff = target_pc - nat_pc;
        if diff > 6 {
            diff -= 12;
        } else if diff < -6 {
            diff += 12;
        }
        if !(-2..=2).contains(&diff) {
            return Err(KeyTranspError::SpellingOverflow);
        }
        let step_fifths = match base_letter {
            DiatonicLetter::C => 0,
            DiatonicLetter::G => 1,
            DiatonicLetter::D => 2,
            DiatonicLetter::A => 3,
            DiatonicLetter::E => 4,
            DiatonicLetter::B => 5,
            DiatonicLetter::F => -1,
        };
        let shift = step_fifths + diff * 7;
        if !(-12..=12).contains(&shift) {
            return Err(KeyTranspError::InvalidTransposition(shift as i8));
        }
        Ok(shift as i8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransposingInstrument {
    pub name: String,
    pub written_to_concert_interval: TransposeInterval,
}

impl TransposingInstrument {
    pub fn new(
        name: &str,
        written_to_concert_interval: TransposeInterval,
    ) -> Result<Self, KeyTranspError> {
        if name.trim().is_empty() {
            return Err(KeyTranspError::EmptyInstrumentName);
        }
        Ok(Self {
            name: name.trim().to_string(),
            written_to_concert_interval,
        })
    }

    pub fn concert_c() -> Self {
        Self {
            name: "C 调音乐会乐器".to_string(),
            written_to_concert_interval: TransposeInterval {
                diatonic_steps: 0,
                semitones: 0,
            },
        }
    }

    pub fn bb_clarinet() -> Self {
        Self {
            name: "B♭ 调单簧管".to_string(),
            written_to_concert_interval: TransposeInterval {
                diatonic_steps: -1,
                semitones: -2,
            },
        }
    }

    pub fn bb_trumpet() -> Self {
        Self {
            name: "B♭ 调小号".to_string(),
            written_to_concert_interval: TransposeInterval {
                diatonic_steps: -1,
                semitones: -2,
            },
        }
    }

    pub fn f_horn() -> Self {
        Self {
            name: "F 调圆号".to_string(),
            written_to_concert_interval: TransposeInterval {
                diatonic_steps: -4,
                semitones: -7,
            },
        }
    }

    pub fn eb_alto_sax() -> Self {
        Self {
            name: "E♭ 调中音萨克斯".to_string(),
            written_to_concert_interval: TransposeInterval {
                diatonic_steps: -5,
                semitones: -9,
            },
        }
    }

    pub fn bb_tenor_sax() -> Self {
        Self {
            name: "B♭ 调次中音萨克斯".to_string(),
            written_to_concert_interval: TransposeInterval {
                diatonic_steps: -8,
                semitones: -14,
            },
        }
    }

    pub fn written_to_concert_pitch(
        &self,
        written: SpelledPitch,
    ) -> Result<SpelledPitch, KeyTranspError> {
        written.transpose_interval(self.written_to_concert_interval)
    }

    pub fn concert_to_written_pitch(
        &self,
        concert: SpelledPitch,
    ) -> Result<SpelledPitch, KeyTranspError> {
        concert.transpose_interval(self.written_to_concert_interval.invert())
    }

    pub fn written_to_concert_key(
        &self,
        written_key: KeySignature,
        prefer_flats: bool,
    ) -> Result<KeySignature, KeyTranspError> {
        written_key.transpose_by_semitones(self.written_to_concert_interval.semitones, prefer_flats)
    }

    pub fn concert_to_written_key(
        &self,
        concert_key: KeySignature,
        prefer_flats: bool,
    ) -> Result<KeySignature, KeyTranspError> {
        let semitones = self.written_to_concert_interval.invert().semitones;
        concert_key.transpose_by_semitones(semitones, prefer_flats)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalDisplay {
    Hidden,
    Explicit(Alter),
    Cautionary(Alter),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteSpellingInput {
    pub measure: u32,
    pub voice: u8,
    pub pitch: SpelledPitch,
    pub is_tied_from_prev: bool,
    pub force_cautionary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedNoteSpelling {
    pub measure: u32,
    pub voice: u8,
    pub pitch: SpelledPitch,
    pub midi: u8,
    pub display: AccidentalDisplay,
}

#[derive(Debug, Clone)]
pub struct AccidentalResolver {
    key: KeySignature,
    cross_measure_courtesy: bool,
    current_measure: Option<u32>,
    active_measure_alters: BTreeMap<(u8, DiatonicLetter, i8), Alter>,
    prev_measure_overrides: BTreeMap<(u8, DiatonicLetter, i8), Alter>,
}

impl AccidentalResolver {
    pub fn new(key: KeySignature, cross_measure_courtesy: bool) -> Self {
        Self {
            key,
            cross_measure_courtesy,
            current_measure: None,
            active_measure_alters: BTreeMap::new(),
            prev_measure_overrides: BTreeMap::new(),
        }
    }

    pub fn key(&self) -> KeySignature {
        self.key
    }

    pub fn set_key(&mut self, new_key: KeySignature) {
        self.key = new_key;
        self.active_measure_alters.clear();
        self.prev_measure_overrides.clear();
    }

    fn advance_measure(&mut self, measure: u32) {
        match self.current_measure {
            Some(prev) if prev == measure => {}
            Some(prev) if measure == prev + 1 => {
                self.prev_measure_overrides.clear();
                for (slot, alter) in &self.active_measure_alters {
                    if *alter != self.key.letter_alter(slot.1) {
                        self.prev_measure_overrides.insert(*slot, *alter);
                    }
                }
                self.active_measure_alters.clear();
                self.current_measure = Some(measure);
            }
            _ => {
                self.prev_measure_overrides.clear();
                self.active_measure_alters.clear();
                self.current_measure = Some(measure);
            }
        }
    }

    pub fn resolve_note(
        &mut self,
        input: &NoteSpellingInput,
    ) -> Result<ResolvedNoteSpelling, KeyTranspError> {
        if input.measure == 0 {
            return Err(KeyTranspError::InvalidMeasure(input.measure));
        }
        if input.voice > 15 {
            return Err(KeyTranspError::InvalidVoice(input.voice));
        }
        let midi = input.pitch.to_midi()?;
        self.advance_measure(input.measure);
        let slot = (input.voice, input.pitch.letter, input.pitch.octave);
        let key_alter = self.key.letter_alter(input.pitch.letter);
        let active_alter = self
            .active_measure_alters
            .get(&slot)
            .copied()
            .unwrap_or(key_alter);

        let had_prev_override = self.prev_measure_overrides.remove(&slot).is_some();
        let display = if input.is_tied_from_prev && !input.force_cautionary {
            AccidentalDisplay::Hidden
        } else if input.pitch.alter != active_alter {
            AccidentalDisplay::Explicit(input.pitch.alter)
        } else if input.force_cautionary
            || (self.cross_measure_courtesy && had_prev_override && input.pitch.alter == key_alter)
        {
            AccidentalDisplay::Cautionary(input.pitch.alter)
        } else {
            AccidentalDisplay::Hidden
        };

        self.active_measure_alters.insert(slot, input.pitch.alter);

        Ok(ResolvedNoteSpelling {
            measure: input.measure,
            voice: input.voice,
            pitch: input.pitch,
            midi,
            display,
        })
    }

    pub fn resolve_sequence(
        &mut self,
        inputs: &[NoteSpellingInput],
    ) -> Result<Vec<ResolvedNoteSpelling>, KeyTranspError> {
        if inputs.is_empty() {
            return Err(KeyTranspError::EmptyPitchSequence);
        }
        let mut out = Vec::with_capacity(inputs.len());
        for input in inputs {
            out.push(self.resolve_note(input)?);
        }
        Ok(out)
    }
}

pub fn key_signature_diff_letters(
    from: KeySignature,
    to: KeySignature,
) -> Vec<(DiatonicLetter, Alter, Alter)> {
    let mut diffs = Vec::new();
    for letter in DiatonicLetter::all() {
        let old_alter = from.letter_alter(letter);
        let new_alter = to.letter_alter(letter);
        if old_alter != new_alter {
            diffs.push((letter, old_alter, new_alter));
        }
    }
    diffs
}

pub fn transpose_measure_sequence(
    key: KeySignature,
    interval: TransposeInterval,
    inputs: &[NoteSpellingInput],
    prefer_flats: bool,
    cross_measure_courtesy: bool,
) -> Result<(KeySignature, Vec<ResolvedNoteSpelling>), KeyTranspError> {
    if inputs.is_empty() {
        return Err(KeyTranspError::EmptyPitchSequence);
    }
    let new_key = key.transpose_by_semitones(interval.semitones, prefer_flats)?;
    let mut transposed_inputs = Vec::with_capacity(inputs.len());
    for item in inputs {
        let next_pitch = item.pitch.transpose_interval(interval)?;
        transposed_inputs.push(NoteSpellingInput {
            measure: item.measure,
            voice: item.voice,
            pitch: next_pitch,
            is_tied_from_prev: item.is_tied_from_prev,
            force_cautionary: item.force_cautionary,
        });
    }
    let mut resolver = AccidentalResolver::new(new_key, cross_measure_courtesy);
    let resolved = resolver.resolve_sequence(&transposed_inputs)?;
    Ok((new_key, resolved))
}

#[cfg(test)]
mod tests;
