use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

pub const SCORE_TRANSPOSITION_SPEC_KEY: &str = "score_transposition_spec_v1";
pub const SCORE_TRANSPOSITION_SPEC_VERSION: u32 = 1;
pub const MIN_KEY_FIFTHS: i8 = -7;
pub const MAX_KEY_FIFTHS: i8 = 7;
pub const MIN_MIDI_PITCH: u8 = 0;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MIN_DIATONIC_ALTER: i8 = -2;
pub const MAX_DIATONIC_ALTER: i8 = 2;

const SHARP_ORDER: [DiatonicLetter; 7] = [
    DiatonicLetter::F,
    DiatonicLetter::C,
    DiatonicLetter::G,
    DiatonicLetter::D,
    DiatonicLetter::A,
    DiatonicLetter::E,
    DiatonicLetter::B,
];

const FLAT_ORDER: [DiatonicLetter; 7] = [
    DiatonicLetter::B,
    DiatonicLetter::E,
    DiatonicLetter::A,
    DiatonicLetter::D,
    DiatonicLetter::G,
    DiatonicLetter::C,
    DiatonicLetter::F,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranspositionSpecError {
    InvalidMidiPitch(u8),
    InvalidKeyFifths(i8),
    TransposedPitchOutOfRange {
        source: u8,
        delta: i8,
    },
    InvalidDiatonicAlter(i8),
    EmptyScorePartList,
    DuplicatePartId(String),
    InvalidCustomInterval {
        name: String,
        written_minus_sounding_semitones: i8,
        written_minus_sounding_steps: i8,
    },
    EmptyPitchSequence,
}

impl fmt::Display for TranspositionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiPitch(pitch) => {
                write!(f, "音高超出有效 MIDI 范围（0..=127）：{pitch}")
            }
            Self::InvalidKeyFifths(fifths) => {
                write!(f, "调号升降号数量超出有效范围（-7..=7）：{fifths}")
            }
            Self::TransposedPitchOutOfRange { source, delta } => {
                write!(
                    f,
                    "移调后音高超出 MIDI 范围：源音高 {source}，半音偏移 {delta}"
                )
            }
            Self::InvalidDiatonicAlter(alter) => {
                write!(f, "变音记号偏移量无效（仅允许 -2..=2）：{alter}")
            }
            Self::EmptyScorePartList => write!(f, "分谱列表为空，无法执行移调转换"),
            Self::DuplicatePartId(part_id) => write!(f, "存在重复的分谱标识：{part_id}"),
            Self::InvalidCustomInterval {
                name,
                written_minus_sounding_semitones,
                written_minus_sounding_steps,
            } => write!(
                f,
                "自定义移调乐器规格无效（{name}）：半音偏移 {written_minus_sounding_semitones}，音级偏移 {written_minus_sounding_steps}"
            ),
            Self::EmptyPitchSequence => write!(f, "音高序列为空，无法评估推荐谱号"),
        }
    }
}

impl Error for TranspositionSpecError {}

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
    pub const fn step_index(self) -> i32 {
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

    pub const fn semitone_offset(self) -> i32 {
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

    pub const fn from_step_index(index: i32) -> Self {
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

    pub const fn as_char(self) -> char {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpelledPitch {
    pub letter: DiatonicLetter,
    pub alter: i8,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(
        letter: DiatonicLetter,
        alter: i8,
        octave: i8,
    ) -> Result<Self, TranspositionSpecError> {
        if !(MIN_DIATONIC_ALTER..=MAX_DIATONIC_ALTER).contains(&alter) {
            return Err(TranspositionSpecError::InvalidDiatonicAlter(alter));
        }
        let pitch = Self {
            letter,
            alter,
            octave,
        };
        let _ = pitch.to_midi()?;
        Ok(pitch)
    }

    pub const fn diatonic_step(self) -> i32 {
        (self.octave as i32) * 7 + self.letter.step_index()
    }

    pub fn to_midi(self) -> Result<u8, TranspositionSpecError> {
        let value = (i32::from(self.octave) + 1) * 12
            + self.letter.semitone_offset()
            + i32::from(self.alter);
        if !(i32::from(MIN_MIDI_PITCH)..=i32::from(MAX_MIDI_PITCH)).contains(&value) {
            let clamped = value.clamp(i32::from(MIN_MIDI_PITCH), 255) as u8;
            return Err(TranspositionSpecError::InvalidMidiPitch(clamped));
        }
        Ok(value as u8)
    }

    pub fn from_midi_with_key(midi: u8, key: KeySignature) -> Result<Self, TranspositionSpecError> {
        if midi > MAX_MIDI_PITCH {
            return Err(TranspositionSpecError::InvalidMidiPitch(midi));
        }
        let octave = (i32::from(midi) / 12) - 1;
        let pc = midi % 12;
        let use_flats = key.prefers_flats();
        let (letter, alter) = if use_flats {
            match pc {
                0 => (DiatonicLetter::C, 0),
                1 => (DiatonicLetter::D, -1),
                2 => (DiatonicLetter::D, 0),
                3 => (DiatonicLetter::E, -1),
                4 => (DiatonicLetter::E, 0),
                5 => (DiatonicLetter::F, 0),
                6 => (DiatonicLetter::G, -1),
                7 => (DiatonicLetter::G, 0),
                8 => (DiatonicLetter::A, -1),
                9 => (DiatonicLetter::A, 0),
                10 => (DiatonicLetter::B, -1),
                _ => (DiatonicLetter::B, 0),
            }
        } else {
            match pc {
                0 => (DiatonicLetter::C, 0),
                1 => (DiatonicLetter::C, 1),
                2 => (DiatonicLetter::D, 0),
                3 => (DiatonicLetter::D, 1),
                4 => (DiatonicLetter::E, 0),
                5 => (DiatonicLetter::F, 0),
                6 => (DiatonicLetter::F, 1),
                7 => (DiatonicLetter::G, 0),
                8 => (DiatonicLetter::G, 1),
                9 => (DiatonicLetter::A, 0),
                10 => (DiatonicLetter::A, 1),
                _ => (DiatonicLetter::B, 0),
            }
        };
        Ok(Self {
            letter,
            alter,
            octave: octave as i8,
        })
    }

    pub fn transpose_interval(
        self,
        semitone_delta: i8,
        diatonic_step_delta: i8,
    ) -> Result<Self, TranspositionSpecError> {
        let source_midi = self.to_midi()?;
        let target_midi_i16 = i16::from(source_midi) + i16::from(semitone_delta);
        if !(i16::from(MIN_MIDI_PITCH)..=i16::from(MAX_MIDI_PITCH)).contains(&target_midi_i16) {
            return Err(TranspositionSpecError::TransposedPitchOutOfRange {
                source: source_midi,
                delta: semitone_delta,
            });
        }
        let target_midi = target_midi_i16 as i32;
        let target_step = self.diatonic_step() + i32::from(diatonic_step_delta);
        let target_octave = target_step.div_euclid(7);
        let target_letter = DiatonicLetter::from_step_index(target_step.rem_euclid(7));
        let natural_midi = (target_octave + 1) * 12 + target_letter.semitone_offset();
        let alter_i32 = target_midi - natural_midi;
        if !(i32::from(MIN_DIATONIC_ALTER)..=i32::from(MAX_DIATONIC_ALTER)).contains(&alter_i32) {
            let prefer_flats = semitone_delta < 0;
            let fallback_key = if prefer_flats {
                KeySignature {
                    fifths: -1,
                    mode: KeyMode::Major,
                }
            } else {
                KeySignature {
                    fifths: 1,
                    mode: KeyMode::Major,
                }
            };
            return Self::from_midi_with_key(target_midi as u8, fallback_key);
        }
        Ok(Self {
            letter: target_letter,
            alter: alter_i32 as i8,
            octave: target_octave as i8,
        })
    }

    pub fn simplified_enharmonic(self, prefer_flats: bool) -> Result<Self, TranspositionSpecError> {
        let midi = self.to_midi()?;
        if self.alter.abs() <= 1 && !is_white_key_accidental(self.letter, self.alter) {
            return Ok(self);
        }
        let key = if prefer_flats {
            KeySignature {
                fifths: -1,
                mode: KeyMode::Major,
            }
        } else {
            KeySignature {
                fifths: 1,
                mode: KeyMode::Major,
            }
        };
        Self::from_midi_with_key(midi, key)
    }
}

const fn is_white_key_accidental(letter: DiatonicLetter, alter: i8) -> bool {
    matches!(
        (letter, alter),
        (DiatonicLetter::E, 1)
            | (DiatonicLetter::F, -1)
            | (DiatonicLetter::B, 1)
            | (DiatonicLetter::C, -1)
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, TranspositionSpecError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(TranspositionSpecError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub const fn accidental_count(self) -> u8 {
        self.fifths.unsigned_abs()
    }

    pub const fn prefers_flats(self) -> bool {
        self.fifths < 0
    }

    pub const fn enharmonic_equivalent(self) -> Option<Self> {
        let equivalent = match self.fifths {
            7 => Some(-5),
            6 => Some(-6),
            5 => Some(-7),
            -7 => Some(5),
            -6 => Some(6),
            -5 => Some(7),
            _ => None,
        };
        match equivalent {
            Some(fifths) => Some(Self {
                fifths,
                mode: self.mode,
            }),
            None => None,
        }
    }

    pub fn key_signature_alter_for_letter(self, letter: DiatonicLetter) -> i8 {
        if self.fifths > 0 {
            let count = (self.fifths as usize).min(SHARP_ORDER.len());
            if SHARP_ORDER[..count].contains(&letter) {
                return 1;
            }
        } else if self.fifths < 0 {
            let count = (self.fifths.unsigned_abs() as usize).min(FLAT_ORDER.len());
            if FLAT_ORDER[..count].contains(&letter) {
                return -1;
            }
        }
        0
    }

    pub const fn canonical_display_zh(self) -> &'static str {
        match (self.mode, self.fifths) {
            (KeyMode::Major, -7) => "降C 大调",
            (KeyMode::Major, -6) => "降G 大调",
            (KeyMode::Major, -5) => "降D 大调",
            (KeyMode::Major, -4) => "降A 大调",
            (KeyMode::Major, -3) => "降E 大调",
            (KeyMode::Major, -2) => "降B 大调",
            (KeyMode::Major, -1) => "F 大调",
            (KeyMode::Major, 0) => "C 大调",
            (KeyMode::Major, 1) => "G 大调",
            (KeyMode::Major, 2) => "D 大调",
            (KeyMode::Major, 3) => "A 大调",
            (KeyMode::Major, 4) => "E 大调",
            (KeyMode::Major, 5) => "B 大调",
            (KeyMode::Major, 6) => "升F 大调",
            (KeyMode::Major, 7) => "升C 大调",
            (KeyMode::Minor, -7) => "降a 小调",
            (KeyMode::Minor, -6) => "降e 小调",
            (KeyMode::Minor, -5) => "降b 小调",
            (KeyMode::Minor, -4) => "f 小调",
            (KeyMode::Minor, -3) => "c 小调",
            (KeyMode::Minor, -2) => "g 小调",
            (KeyMode::Minor, -1) => "d 小调",
            (KeyMode::Minor, 0) => "a 小调",
            (KeyMode::Minor, 1) => "e 小调",
            (KeyMode::Minor, 2) => "b 小调",
            (KeyMode::Minor, 3) => "升f 小调",
            (KeyMode::Minor, 4) => "升c 小调",
            (KeyMode::Minor, 5) => "升g 小调",
            (KeyMode::Minor, 6) => "升d 小调",
            (KeyMode::Minor, 7) => "升a 小调",
            (KeyMode::Major, _) => "未知大调",
            (KeyMode::Minor, _) => "未知小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefKind {
    Treble,
    Treble8vb,
    Treble8va,
    Alto,
    Tenor,
    Bass,
    Bass8vb,
    Percussion,
}

impl ClefKind {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Treble8vb => "低八度高音谱号",
            Self::Treble8va => "高八度高音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Bass => "低音谱号",
            Self::Bass8vb => "低八度低音谱号",
            Self::Percussion => "打击乐谱号",
        }
    }

    pub const fn center_line_diatonic_step(self) -> Option<i32> {
        match self {
            Self::Treble => Some(4 * 7 + 6),
            Self::Treble8vb => Some(3 * 7 + 6),
            Self::Treble8va => Some(5 * 7 + 6),
            Self::Alto => Some(4 * 7),
            Self::Tenor => Some(3 * 7 + 5),
            Self::Bass => Some(3 * 7 + 1),
            Self::Bass8vb => Some(2 * 7 + 1),
            Self::Percussion => None,
        }
    }

    pub const fn bottom_line_diatonic_step(self) -> Option<i32> {
        match self.center_line_diatonic_step() {
            Some(center) => Some(center - 4),
            None => None,
        }
    }

    pub const fn top_line_diatonic_step(self) -> Option<i32> {
        match self.center_line_diatonic_step() {
            Some(center) => Some(center + 4),
            None => None,
        }
    }

    pub const fn musicxml_sign_line_octave(self) -> (&'static str, u8, i8) {
        match self {
            Self::Treble => ("G", 2, 0),
            Self::Treble8vb => ("G", 2, -1),
            Self::Treble8va => ("G", 2, 1),
            Self::Alto => ("C", 3, 0),
            Self::Tenor => ("C", 4, 0),
            Self::Bass => ("F", 4, 0),
            Self::Bass8vb => ("F", 4, -1),
            Self::Percussion => ("percussion", 2, 0),
        }
    }

    pub const fn is_octave_clef(self) -> bool {
        matches!(self, Self::Treble8vb | Self::Treble8va | Self::Bass8vb)
    }

    pub const fn staff_position(self, spelled: SpelledPitch) -> Option<i32> {
        match self.bottom_line_diatonic_step() {
            Some(bottom) => Some(spelled.diatonic_step() - bottom),
            None => None,
        }
    }

    pub const fn ledger_line_count(self, spelled: SpelledPitch) -> Option<u16> {
        match self.staff_position(spelled) {
            Some(pos) if pos <= -2 => Some(((-pos) / 2) as u16),
            Some(pos) if pos >= 10 => Some(((pos - 8) / 2) as u16),
            Some(_) => Some(0),
            None => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentTranspositionPreset {
    ConcertC,
    PiccoloC,
    ClarinetBb,
    TrumpetBb,
    TenorSaxBb,
    BassClarinetBbTreble,
    ClarinetA,
    AltoSaxEb,
    BaritoneSaxEb,
    HornF,
    EnglishHornF,
    AltoFluteG,
    GuitarC,
    DoubleBassC,
    ContrabassoonC,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspositionInstrumentProfile {
    pub preset: Option<InstrumentTranspositionPreset>,
    pub display_name_zh: String,
    pub written_minus_sounding_semitones: i8,
    pub written_minus_sounding_steps: i8,
    pub key_fifths_delta: i8,
    pub default_clef: ClefKind,
    pub use_key_signature: bool,
    pub preferred_alt_clefs: Vec<ClefKind>,
}

impl TranspositionInstrumentProfile {
    pub fn for_preset(preset: InstrumentTranspositionPreset) -> Self {
        match preset {
            InstrumentTranspositionPreset::ConcertC => Self {
                preset: Some(preset),
                display_name_zh: String::from("C 调实音乐器"),
                written_minus_sounding_semitones: 0,
                written_minus_sounding_steps: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass, ClefKind::Alto, ClefKind::Tenor],
            },
            InstrumentTranspositionPreset::PiccoloC => Self {
                preset: Some(preset),
                display_name_zh: String::from("短笛（高八度实音）"),
                written_minus_sounding_semitones: -12,
                written_minus_sounding_steps: -7,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Treble8va],
            },
            InstrumentTranspositionPreset::ClarinetBb => Self {
                preset: Some(preset),
                display_name_zh: String::from("降B 调单簧管"),
                written_minus_sounding_semitones: 2,
                written_minus_sounding_steps: 1,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Treble8va],
            },
            InstrumentTranspositionPreset::TrumpetBb => Self {
                preset: Some(preset),
                display_name_zh: String::from("降B 调小号"),
                written_minus_sounding_semitones: 2,
                written_minus_sounding_steps: 1,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Treble8vb],
            },
            InstrumentTranspositionPreset::TenorSaxBb => Self {
                preset: Some(preset),
                display_name_zh: String::from("降B 调次中音萨克斯"),
                written_minus_sounding_semitones: 14,
                written_minus_sounding_steps: 8,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass],
            },
            InstrumentTranspositionPreset::BassClarinetBbTreble => Self {
                preset: Some(preset),
                display_name_zh: String::from("降B 调低音单簧管（高音谱表）"),
                written_minus_sounding_semitones: 14,
                written_minus_sounding_steps: 8,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass],
            },
            InstrumentTranspositionPreset::ClarinetA => Self {
                preset: Some(preset),
                display_name_zh: String::from("A 调单簧管"),
                written_minus_sounding_semitones: 3,
                written_minus_sounding_steps: 2,
                key_fifths_delta: -3,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Treble8va],
            },
            InstrumentTranspositionPreset::AltoSaxEb => Self {
                preset: Some(preset),
                display_name_zh: String::from("降E 调中音萨克斯"),
                written_minus_sounding_semitones: 9,
                written_minus_sounding_steps: 5,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Treble8vb],
            },
            InstrumentTranspositionPreset::BaritoneSaxEb => Self {
                preset: Some(preset),
                display_name_zh: String::from("降E 调上低音萨克斯"),
                written_minus_sounding_semitones: 21,
                written_minus_sounding_steps: 12,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass],
            },
            InstrumentTranspositionPreset::HornF => Self {
                preset: Some(preset),
                display_name_zh: String::from("F 调圆号"),
                written_minus_sounding_semitones: 7,
                written_minus_sounding_steps: 4,
                key_fifths_delta: 1,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass],
            },
            InstrumentTranspositionPreset::EnglishHornF => Self {
                preset: Some(preset),
                display_name_zh: String::from("F 调英国管"),
                written_minus_sounding_semitones: 7,
                written_minus_sounding_steps: 4,
                key_fifths_delta: 1,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Alto],
            },
            InstrumentTranspositionPreset::AltoFluteG => Self {
                preset: Some(preset),
                display_name_zh: String::from("G 调中音长笛"),
                written_minus_sounding_semitones: 5,
                written_minus_sounding_steps: 3,
                key_fifths_delta: -1,
                default_clef: ClefKind::Treble,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Alto],
            },
            InstrumentTranspositionPreset::GuitarC => Self {
                preset: Some(preset),
                display_name_zh: String::from("吉他（低八度实音）"),
                written_minus_sounding_semitones: 12,
                written_minus_sounding_steps: 7,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble8vb,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Treble, ClefKind::Bass],
            },
            InstrumentTranspositionPreset::DoubleBassC => Self {
                preset: Some(preset),
                display_name_zh: String::from("低音提琴（低八度实音）"),
                written_minus_sounding_semitones: 12,
                written_minus_sounding_steps: 7,
                key_fifths_delta: 0,
                default_clef: ClefKind::Bass8vb,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass, ClefKind::Tenor, ClefKind::Treble],
            },
            InstrumentTranspositionPreset::ContrabassoonC => Self {
                preset: Some(preset),
                display_name_zh: String::from("低音巴松（低八度实音）"),
                written_minus_sounding_semitones: 12,
                written_minus_sounding_steps: 7,
                key_fifths_delta: 0,
                default_clef: ClefKind::Bass,
                use_key_signature: true,
                preferred_alt_clefs: vec![ClefKind::Bass8vb, ClefKind::Tenor],
            },
        }
    }

    pub fn custom(
        display_name_zh: impl Into<String>,
        written_minus_sounding_semitones: i8,
        written_minus_sounding_steps: i8,
        key_fifths_delta: i8,
        default_clef: ClefKind,
        use_key_signature: bool,
        preferred_alt_clefs: Vec<ClefKind>,
    ) -> Result<Self, TranspositionSpecError> {
        let name = display_name_zh.into();
        if !(-36..=36).contains(&written_minus_sounding_semitones)
            || !(-21..=21).contains(&written_minus_sounding_steps)
            || !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&key_fifths_delta)
        {
            return Err(TranspositionSpecError::InvalidCustomInterval {
                name,
                written_minus_sounding_semitones,
                written_minus_sounding_steps,
            });
        }
        Ok(Self {
            preset: None,
            display_name_zh: name,
            written_minus_sounding_semitones,
            written_minus_sounding_steps,
            key_fifths_delta,
            default_clef,
            use_key_signature,
            preferred_alt_clefs,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTranspositionPolicy {
    PreferFewerAccidentals,
    StrictCircleOfFifths,
    ForceSharps,
    ForceFlats,
    KeylessAccidentalMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyConversionResult {
    pub concert_key: KeySignature,
    pub written_key: KeySignature,
    pub raw_fifths_before_wrap: i16,
    pub enharmonic_simplified: bool,
    pub used_keyless_mode: bool,
    pub display_summary_zh: String,
}

pub fn convert_key_signature(
    concert_key: KeySignature,
    profile: &TranspositionInstrumentProfile,
    policy: KeyTranspositionPolicy,
) -> Result<KeyConversionResult, TranspositionSpecError> {
    if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&concert_key.fifths) {
        return Err(TranspositionSpecError::InvalidKeyFifths(concert_key.fifths));
    }
    let raw_fifths = i16::from(concert_key.fifths) + i16::from(profile.key_fifths_delta);
    if matches!(policy, KeyTranspositionPolicy::KeylessAccidentalMode) || !profile.use_key_signature
    {
        let written_key = KeySignature {
            fifths: 0,
            mode: concert_key.mode,
        };
        let display_summary_zh = format!(
            "{} -> {}（无调号记谱模式）",
            concert_key.canonical_display_zh(),
            profile.display_name_zh
        );
        return Ok(KeyConversionResult {
            concert_key,
            written_key,
            raw_fifths_before_wrap: raw_fifths,
            enharmonic_simplified: false,
            used_keyless_mode: true,
            display_summary_zh,
        });
    }

    let mut wrapped = raw_fifths;
    let mut enharmonic_simplified = false;
    while wrapped > i16::from(MAX_KEY_FIFTHS) {
        wrapped -= 12;
        enharmonic_simplified = true;
    }
    while wrapped < i16::from(MIN_KEY_FIFTHS) {
        wrapped += 12;
        enharmonic_simplified = true;
    }

    let base_key = KeySignature {
        fifths: wrapped as i8,
        mode: concert_key.mode,
    };
    let written_key = match policy {
        KeyTranspositionPolicy::StrictCircleOfFifths => base_key,
        KeyTranspositionPolicy::PreferFewerAccidentals => {
            if let Some(alt) = base_key.enharmonic_equivalent() {
                if alt.accidental_count() < base_key.accidental_count() {
                    enharmonic_simplified = true;
                    alt
                } else {
                    base_key
                }
            } else {
                base_key
            }
        }
        KeyTranspositionPolicy::ForceSharps => {
            if base_key.fifths < 0 {
                if let Some(alt) = base_key.enharmonic_equivalent() {
                    enharmonic_simplified = true;
                    alt
                } else {
                    base_key
                }
            } else {
                base_key
            }
        }
        KeyTranspositionPolicy::ForceFlats => {
            if base_key.fifths > 0 {
                if let Some(alt) = base_key.enharmonic_equivalent() {
                    enharmonic_simplified = true;
                    alt
                } else {
                    base_key
                }
            } else {
                base_key
            }
        }
        KeyTranspositionPolicy::KeylessAccidentalMode => base_key,
    };

    let display_summary_zh = if enharmonic_simplified {
        format!(
            "{} -> {}（已等音简化）",
            concert_key.canonical_display_zh(),
            written_key.canonical_display_zh()
        )
    } else {
        format!(
            "{} -> {}",
            concert_key.canonical_display_zh(),
            written_key.canonical_display_zh()
        )
    };

    Ok(KeyConversionResult {
        concert_key,
        written_key,
        raw_fifths_before_wrap: raw_fifths,
        enharmonic_simplified,
        used_keyless_mode: false,
        display_summary_zh,
    })
}

pub fn convert_midi_sounding_to_written(
    sounding_midi: u8,
    profile: &TranspositionInstrumentProfile,
) -> Result<u8, TranspositionSpecError> {
    if sounding_midi > MAX_MIDI_PITCH {
        return Err(TranspositionSpecError::InvalidMidiPitch(sounding_midi));
    }
    let delta = profile.written_minus_sounding_semitones;
    let target = i16::from(sounding_midi) + i16::from(delta);
    if !(i16::from(MIN_MIDI_PITCH)..=i16::from(MAX_MIDI_PITCH)).contains(&target) {
        return Err(TranspositionSpecError::TransposedPitchOutOfRange {
            source: sounding_midi,
            delta,
        });
    }
    Ok(target as u8)
}

pub fn convert_midi_written_to_sounding(
    written_midi: u8,
    profile: &TranspositionInstrumentProfile,
) -> Result<u8, TranspositionSpecError> {
    if written_midi > MAX_MIDI_PITCH {
        return Err(TranspositionSpecError::InvalidMidiPitch(written_midi));
    }
    let delta = -profile.written_minus_sounding_semitones;
    let target = i16::from(written_midi) + i16::from(delta);
    if !(i16::from(MIN_MIDI_PITCH)..=i16::from(MAX_MIDI_PITCH)).contains(&target) {
        return Err(TranspositionSpecError::TransposedPitchOutOfRange {
            source: written_midi,
            delta,
        });
    }
    Ok(target as u8)
}

pub fn convert_sounding_to_written_pitch(
    sounding: SpelledPitch,
    profile: &TranspositionInstrumentProfile,
    written_key: KeySignature,
) -> Result<SpelledPitch, TranspositionSpecError> {
    let transposed = sounding.transpose_interval(
        profile.written_minus_sounding_semitones,
        profile.written_minus_sounding_steps,
    )?;
    transposed.simplified_enharmonic(written_key.prefers_flats())
}

pub fn convert_written_to_sounding_pitch(
    written: SpelledPitch,
    profile: &TranspositionInstrumentProfile,
    concert_key: KeySignature,
) -> Result<SpelledPitch, TranspositionSpecError> {
    let transposed = written.transpose_interval(
        -profile.written_minus_sounding_semitones,
        -profile.written_minus_sounding_steps,
    )?;
    transposed.simplified_enharmonic(concert_key.prefers_flats())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClefSwitchPolicy {
    KeepDefault,
    SmartMinimizeLedgerLines {
        max_mean_ledger_lines: f32,
        hysteresis_ledger_delta: f32,
    },
    AllowOctaveClefs,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefScoreCard {
    pub clef: ClefKind,
    pub total_ledger_lines: u32,
    pub mean_ledger_lines: f32,
    pub max_single_ledger_lines: u16,
    pub out_of_staff_ratio: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmartClefRecommendation {
    pub recommended_clef: ClefKind,
    pub default_clef: ClefKind,
    pub switched_from_default: bool,
    pub candidates: Vec<ClefScoreCard>,
}

fn evaluate_clef_for_pitches(clef: ClefKind, pitches: &[SpelledPitch]) -> ClefScoreCard {
    let mut total_ledger_lines: u32 = 0;
    let mut max_single_ledger_lines: u16 = 0;
    let mut out_of_staff_count: u32 = 0;
    for &pitch in pitches {
        let count = clef.ledger_line_count(pitch).unwrap_or(0);
        total_ledger_lines += u32::from(count);
        if count > max_single_ledger_lines {
            max_single_ledger_lines = count;
        }
        if count > 0 {
            out_of_staff_count += 1;
        }
    }
    let denom = pitches.len().max(1) as f32;
    ClefScoreCard {
        clef,
        total_ledger_lines,
        mean_ledger_lines: (total_ledger_lines as f32) / denom,
        max_single_ledger_lines,
        out_of_staff_ratio: (out_of_staff_count as f32) / denom,
    }
}

pub fn recommend_clef_for_pitches(
    pitches: &[SpelledPitch],
    profile: &TranspositionInstrumentProfile,
    policy: ClefSwitchPolicy,
) -> Result<SmartClefRecommendation, TranspositionSpecError> {
    if pitches.is_empty() {
        return Err(TranspositionSpecError::EmptyPitchSequence);
    }
    let default_clef = profile.default_clef;
    if default_clef == ClefKind::Percussion || matches!(policy, ClefSwitchPolicy::KeepDefault) {
        let card = evaluate_clef_for_pitches(default_clef, pitches);
        return Ok(SmartClefRecommendation {
            recommended_clef: default_clef,
            default_clef,
            switched_from_default: false,
            candidates: vec![card],
        });
    }

    let allow_octave = matches!(policy, ClefSwitchPolicy::AllowOctaveClefs);
    let mut candidate_clefs = vec![default_clef];
    for &alt in &profile.preferred_alt_clefs {
        if alt == ClefKind::Percussion {
            continue;
        }
        if !allow_octave && alt.is_octave_clef() {
            continue;
        }
        if !candidate_clefs.contains(&alt) {
            candidate_clefs.push(alt);
        }
    }

    let candidates: Vec<ClefScoreCard> = candidate_clefs
        .iter()
        .map(|&clef| evaluate_clef_for_pitches(clef, pitches))
        .collect();
    let default_card = &candidates[0];
    let mut best_card = default_card;
    for card in candidates.iter().skip(1) {
        if card.mean_ledger_lines < best_card.mean_ledger_lines {
            best_card = card;
        } else if (card.mean_ledger_lines - best_card.mean_ledger_lines).abs() <= 1e-6
            && card.max_single_ledger_lines < best_card.max_single_ledger_lines
        {
            best_card = card;
        }
    }

    let recommended_clef = match policy {
        ClefSwitchPolicy::KeepDefault => default_clef,
        ClefSwitchPolicy::SmartMinimizeLedgerLines {
            max_mean_ledger_lines,
            hysteresis_ledger_delta,
        } => {
            let threshold = max_mean_ledger_lines.max(0.0);
            let hysteresis = hysteresis_ledger_delta.max(0.0);
            if default_card.mean_ledger_lines > threshold
                && (default_card.mean_ledger_lines - best_card.mean_ledger_lines) >= hysteresis
            {
                best_card.clef
            } else {
                default_clef
            }
        }
        ClefSwitchPolicy::AllowOctaveClefs => best_card.clef,
    };

    Ok(SmartClefRecommendation {
        recommended_clef,
        default_clef,
        switched_from_default: recommended_clef != default_clef,
        candidates,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeEvent {
    pub bar_index: u32,
    pub from_clef: ClefKind,
    pub to_clef: ClefKind,
    pub reason_zh: String,
}

pub fn plan_clef_switches(
    bar_pitches: &[(u32, Vec<SpelledPitch>)],
    profile: &TranspositionInstrumentProfile,
    policy: ClefSwitchPolicy,
) -> Result<Vec<ClefChangeEvent>, TranspositionSpecError> {
    let mut current_clef = profile.default_clef;
    let mut events = Vec::new();
    if current_clef == ClefKind::Percussion || matches!(policy, ClefSwitchPolicy::KeepDefault) {
        return Ok(events);
    }

    let mut active_profile = profile.clone();
    for (bar_index, pitches) in bar_pitches {
        if pitches.is_empty() {
            continue;
        }
        active_profile.default_clef = current_clef;
        if !active_profile
            .preferred_alt_clefs
            .contains(&profile.default_clef)
            && profile.default_clef != current_clef
        {
            active_profile
                .preferred_alt_clefs
                .push(profile.default_clef);
        }
        let rec = recommend_clef_for_pitches(pitches, &active_profile, policy)?;
        if rec.recommended_clef != current_clef {
            let reason_zh = format!(
                "第 {} 小节由{}切换为{}以减少加线",
                bar_index + 1,
                current_clef.display_name_zh(),
                rec.recommended_clef.display_name_zh()
            );
            events.push(ClefChangeEvent {
                bar_index: *bar_index,
                from_clef: current_clef,
                to_clef: rec.recommended_clef,
                reason_zh,
            });
            current_clef = rec.recommended_clef;
        }
    }
    Ok(events)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartTranspositionRequest {
    pub part_id: String,
    pub profile: TranspositionInstrumentProfile,
    pub bar_sounding_pitches: Vec<(u32, Vec<SpelledPitch>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConvertedPartPlan {
    pub part_id: String,
    pub instrument_name_zh: String,
    pub key_conversion: KeyConversionResult,
    pub initial_clef: ClefKind,
    pub clef_changes: Vec<ClefChangeEvent>,
    pub written_bars: Vec<(u32, Vec<SpelledPitch>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreTranspositionBatchPlan {
    pub version: u32,
    pub concert_key: KeySignature,
    pub key_policy: KeyTranspositionPolicy,
    pub parts: Vec<ConvertedPartPlan>,
}

pub fn build_transposition_conversion_plan(
    concert_key: KeySignature,
    requests: &[PartTranspositionRequest],
    key_policy: KeyTranspositionPolicy,
    clef_policy: ClefSwitchPolicy,
) -> Result<ScoreTranspositionBatchPlan, TranspositionSpecError> {
    if requests.is_empty() {
        return Err(TranspositionSpecError::EmptyScorePartList);
    }
    let mut seen = BTreeSet::new();
    let mut parts = Vec::with_capacity(requests.len());

    for req in requests {
        if !seen.insert(req.part_id.as_str()) {
            return Err(TranspositionSpecError::DuplicatePartId(req.part_id.clone()));
        }
        let key_conversion = convert_key_signature(concert_key, &req.profile, key_policy)?;
        let mut written_bars = Vec::with_capacity(req.bar_sounding_pitches.len());
        let mut all_written = Vec::new();
        for (bar_index, sounding_list) in &req.bar_sounding_pitches {
            let mut written_list = Vec::with_capacity(sounding_list.len());
            for &sounding in sounding_list {
                let written = convert_sounding_to_written_pitch(
                    sounding,
                    &req.profile,
                    key_conversion.written_key,
                )?;
                written_list.push(written);
                all_written.push(written);
            }
            written_bars.push((*bar_index, written_list));
        }
        let initial_clef = if all_written.is_empty() {
            req.profile.default_clef
        } else {
            recommend_clef_for_pitches(&all_written, &req.profile, clef_policy)?.recommended_clef
        };
        let mut bar_profile = req.profile.clone();
        bar_profile.default_clef = initial_clef;
        let clef_changes = plan_clef_switches(&written_bars, &bar_profile, clef_policy)?;

        parts.push(ConvertedPartPlan {
            part_id: req.part_id.clone(),
            instrument_name_zh: req.profile.display_name_zh.clone(),
            key_conversion,
            initial_clef,
            clef_changes,
            written_bars,
        });
    }

    Ok(ScoreTranspositionBatchPlan {
        version: SCORE_TRANSPOSITION_SPEC_VERSION,
        concert_key,
        key_policy,
        parts,
    })
}

#[cfg(test)]
mod tests;
