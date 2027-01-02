use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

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

    pub fn from_index(index: u8) -> Result<Self, TranspositionError> {
        match index {
            0 => Ok(Self::C),
            1 => Ok(Self::D),
            2 => Ok(Self::E),
            3 => Ok(Self::F),
            4 => Ok(Self::G),
            5 => Ok(Self::A),
            6 => Ok(Self::B),
            _ => Err(TranspositionError::InvalidDiatonicLetterIndex { index }),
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

    pub fn from_semitone_offset(offset: i32) -> Result<Self, TranspositionError> {
        match offset {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            _ => Err(TranspositionError::AccidentalOutOfRange { offset }),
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchSpelling {
    pub letter: PitchLetter,
    pub accidental: Accidental,
    pub octave: i8,
}

impl PitchSpelling {
    pub fn new(
        letter: PitchLetter,
        accidental: Accidental,
        octave: i8,
    ) -> Result<Self, TranspositionError> {
        if !(-1..=9).contains(&octave) {
            return Err(TranspositionError::OctaveOutOfRange {
                octave: i32::from(octave),
            });
        }
        Ok(Self {
            letter,
            accidental,
            octave,
        })
    }

    pub fn diatonic_index(self) -> i32 {
        (i32::from(self.octave) + 1) * 7 + i32::from(self.letter.index())
    }

    pub fn midi_semitone(self) -> i32 {
        (i32::from(self.octave) + 1) * 12
            + i32::from(self.letter.natural_semitone())
            + i32::from(self.accidental.semitone_offset())
    }

    pub fn from_diatonic_and_midi(
        diatonic_index: i32,
        target_midi: i32,
    ) -> Result<Self, TranspositionError> {
        let raw_octave = diatonic_index.div_euclid(7) - 1;
        if !(-1..=9).contains(&raw_octave) {
            return Err(TranspositionError::OctaveOutOfRange { octave: raw_octave });
        }
        let letter_index = diatonic_index.rem_euclid(7) as u8;
        let letter = PitchLetter::from_index(letter_index)?;
        let natural_midi = (raw_octave + 1) * 12 + i32::from(letter.natural_semitone());
        let alter = target_midi - natural_midi;
        let accidental = Accidental::from_semitone_offset(alter)?;
        Ok(Self {
            letter,
            accidental,
            octave: raw_octave as i8,
        })
    }

    pub fn format_name(self) -> String {
        format!(
            "{}{}{}",
            self.letter.label(),
            self.accidental.symbol(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, TranspositionError> {
        if !(-7..=7).contains(&fifths) {
            return Err(TranspositionError::KeySignatureFifthsOutOfRange {
                fifths: i16::from(fifths),
            });
        }
        Ok(Self { fifths, mode })
    }

    pub fn accidental_for_letter(self, letter: PitchLetter) -> Accidental {
        let sharp_order = [
            PitchLetter::F,
            PitchLetter::C,
            PitchLetter::G,
            PitchLetter::D,
            PitchLetter::A,
            PitchLetter::E,
            PitchLetter::B,
        ];
        let flat_order = [
            PitchLetter::B,
            PitchLetter::E,
            PitchLetter::A,
            PitchLetter::D,
            PitchLetter::G,
            PitchLetter::C,
            PitchLetter::F,
        ];
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if sharp_order[..count].contains(&letter) {
                return Accidental::Sharp;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if flat_order[..count].contains(&letter) {
                return Accidental::Flat;
            }
        }
        Accidental::Natural
    }

    pub fn display_name_zh(self) -> &'static str {
        let idx = (self.fifths + 7) as usize;
        match self.mode {
            KeyMode::Major => {
                let names = [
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
                names[idx]
            }
            KeyMode::Minor => {
                let names = [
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
                names[idx]
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TranspositionInterval {
    pub written_to_concert_diatonic: i16,
    pub written_to_concert_semitones: i16,
}

impl TranspositionInterval {
    pub fn new(
        written_to_concert_diatonic: i16,
        written_to_concert_semitones: i16,
    ) -> Result<Self, TranspositionError> {
        if written_to_concert_diatonic.abs() > 28 || written_to_concert_semitones.abs() > 48 {
            return Err(TranspositionError::InvalidTranspositionInterval {
                diatonic_steps: written_to_concert_diatonic,
                semitones: written_to_concert_semitones,
            });
        }
        let fifths_delta =
            7 * (-written_to_concert_semitones) - 12 * (-written_to_concert_diatonic);
        if fifths_delta.abs() > 12 {
            return Err(TranspositionError::InvalidTranspositionInterval {
                diatonic_steps: written_to_concert_diatonic,
                semitones: written_to_concert_semitones,
            });
        }
        Ok(Self {
            written_to_concert_diatonic,
            written_to_concert_semitones,
        })
    }

    pub fn concert_to_written_diatonic(self) -> i16 {
        -self.written_to_concert_diatonic
    }

    pub fn concert_to_written_semitones(self) -> i16 {
        -self.written_to_concert_semitones
    }

    pub fn concert_to_written_fifths_delta(self) -> i16 {
        7 * self.concert_to_written_semitones() - 12 * self.concert_to_written_diatonic()
    }

    pub fn written_to_concert_fifths_delta(self) -> i16 {
        -self.concert_to_written_fifths_delta()
    }

    pub fn is_octave_only(self) -> bool {
        self.concert_to_written_fifths_delta() == 0 && self.written_to_concert_semitones != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySimplificationPolicy {
    StrictSevenLimit,
    SimplifySevenAccidentals,
    PreferFlatsAtSix,
    PreferSharpsAtSix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySignatureNotationMode {
    StandardTransposedKey,
    KeylessAccidentalOnly,
    ConcertScoreDisplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentPresetId {
    Piccolo,
    FluteConcert,
    AltoFluteInG,
    EnglishHornInF,
    ClarinetInBb,
    ClarinetInA,
    BassClarinetInBb,
    AltoSaxophoneInEb,
    TenorSaxophoneInBb,
    BaritoneSaxophoneInEb,
    HornInF,
    TrumpetInBb,
    Timpani,
    DoubleBass,
    Glockenspiel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransposingInstrumentSpec {
    pub preset_id: InstrumentPresetId,
    pub display_name_zh: &'static str,
    pub tuning_label_zh: &'static str,
    pub transposition: TranspositionInterval,
    pub default_key_notation_mode: KeySignatureNotationMode,
    pub default_simplification_policy: KeySimplificationPolicy,
    pub concert_range_min: PitchSpelling,
    pub concert_range_max: PitchSpelling,
}

impl TransposingInstrumentSpec {
    pub fn check_concert_range(&self, concert_pitch: PitchSpelling) -> Option<String> {
        let midi = concert_pitch.midi_semitone();
        let min_midi = self.concert_range_min.midi_semitone();
        let max_midi = self.concert_range_max.midi_semitone();
        if midi < min_midi {
            return Some(format!(
                "{}实音 {} 低于最低演奏音域 {}",
                self.display_name_zh,
                concert_pitch.format_name(),
                self.concert_range_min.format_name()
            ));
        }
        if midi > max_midi {
            return Some(format!(
                "{}实音 {} 高于最高演奏音域 {}",
                self.display_name_zh,
                concert_pitch.format_name(),
                self.concert_range_max.format_name()
            ));
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySignatureMappingResult {
    pub concert_key: KeySignature,
    pub raw_written_fifths: i16,
    pub implied_written_key: KeySignature,
    pub displayed_written_key: KeySignature,
    pub notation_mode: KeySignatureNotationMode,
    pub enharmonic_cycles: i8,
    pub enharmonic_diatonic_shift: i16,
    pub was_enharmonically_simplified: bool,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExplicitAccidentalDisplay {
    HiddenByKeyOrBar,
    ShowDoubleFlat,
    ShowFlat,
    ShowNatural,
    ShowSharp,
    ShowDoubleSharp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedNoteEntry {
    pub concert_pitch: PitchSpelling,
    pub written_pitch: PitchSpelling,
    pub displayed_accidental: ExplicitAccidentalDisplay,
    pub range_warning_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassageConversionReport {
    pub key_mapping: KeySignatureMappingResult,
    pub notes: Vec<ConvertedNoteEntry>,
    pub out_of_range_count: usize,
    pub round_trip_verified: bool,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BidirectionalVerificationReport {
    pub concert_input: PitchSpelling,
    pub written_output: PitchSpelling,
    pub restored_concert: PitchSpelling,
    pub enharmonic_diatonic_shift: i16,
    pub exact_match: bool,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranspositionError {
    InvalidDiatonicLetterIndex {
        index: u8,
    },
    AccidentalOutOfRange {
        offset: i32,
    },
    OctaveOutOfRange {
        octave: i32,
    },
    KeySignatureFifthsOutOfRange {
        fifths: i16,
    },
    InvalidTranspositionInterval {
        diatonic_steps: i16,
        semitones: i16,
    },
    EnharmonicSimplificationFailed {
        raw_fifths: i16,
    },
    UnknownPreset {
        preset_key: String,
    },
    RoundTripMismatch {
        target_pitch: String,
        actual: String,
    },
}

impl fmt::Display for TranspositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDiatonicLetterIndex { index } => {
                write!(f, "自然音级索引无效：{}，有效范围为 0 至 6", index)
            }
            Self::AccidentalOutOfRange { offset } => {
                write!(
                    f,
                    "变音记号半音偏移超出重降至重升范围：{}，允许范围为 -2 至 +2",
                    offset
                )
            }
            Self::OctaveOutOfRange { octave } => {
                write!(f, "八度编号超出有效范围：{}，允许范围为 -1 至 9", octave)
            }
            Self::KeySignatureFifthsOutOfRange { fifths } => {
                write!(
                    f,
                    "调号五度圈索引超出有效范围：{}，允许范围为 -7 至 +7",
                    fifths
                )
            }
            Self::InvalidTranspositionInterval {
                diatonic_steps,
                semitones,
            } => {
                write!(
                    f,
                    "移调音程参数无效：自然音阶步数 {} 与半音偏移 {} 不构成合法音程",
                    diatonic_steps, semitones
                )
            }
            Self::EnharmonicSimplificationFailed { raw_fifths } => {
                write!(f, "无法对原始五度圈调号索引 {} 执行等音简化", raw_fifths)
            }
            Self::UnknownPreset { preset_key } => {
                write!(f, "未找到指定的移调乐器预设：{}", preset_key)
            }
            Self::RoundTripMismatch {
                target_pitch,
                actual,
            } => {
                write!(
                    f,
                    "实音与记谱音双向换算可逆校验失败：期望 {}，实际得到 {}",
                    target_pitch, actual
                )
            }
        }
    }
}

impl std::error::Error for TranspositionError {}

fn build_pitch(letter: PitchLetter, accidental: Accidental, octave: i8) -> PitchSpelling {
    PitchSpelling {
        letter,
        accidental,
        octave,
    }
}

fn build_interval(diatonic: i16, semitones: i16) -> TranspositionInterval {
    TranspositionInterval {
        written_to_concert_diatonic: diatonic,
        written_to_concert_semitones: semitones,
    }
}

pub fn orchestral_instrument_presets() -> BTreeMap<InstrumentPresetId, TransposingInstrumentSpec> {
    let mut map = BTreeMap::new();
    let specs = [
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::Piccolo,
            display_name_zh: "短笛",
            tuning_label_zh: "C 调高八度移调",
            transposition: build_interval(7, 12),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::D, Accidental::Natural, 5),
            concert_range_max: build_pitch(PitchLetter::C, Accidental::Natural, 8),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::FluteConcert,
            display_name_zh: "长笛",
            tuning_label_zh: "C 调实音",
            transposition: build_interval(0, 0),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::StrictSevenLimit,
            concert_range_min: build_pitch(PitchLetter::C, Accidental::Natural, 4),
            concert_range_max: build_pitch(PitchLetter::D, Accidental::Natural, 7),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::AltoFluteInG,
            display_name_zh: "G 调中音长笛",
            tuning_label_zh: "G 调纯四度下移",
            transposition: build_interval(-3, -5),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::G, Accidental::Natural, 3),
            concert_range_max: build_pitch(PitchLetter::G, Accidental::Natural, 6),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::EnglishHornInF,
            display_name_zh: "F 调英国管",
            tuning_label_zh: "F 调纯五度下移",
            transposition: build_interval(-4, -7),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::E, Accidental::Natural, 3),
            concert_range_max: build_pitch(PitchLetter::A, Accidental::Natural, 5),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::ClarinetInBb,
            display_name_zh: "Bb 调单簧管",
            tuning_label_zh: "Bb 调大二度下移",
            transposition: build_interval(-1, -2),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::D, Accidental::Natural, 3),
            concert_range_max: build_pitch(PitchLetter::B, Accidental::Flat, 6),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::ClarinetInA,
            display_name_zh: "A 调单簧管",
            tuning_label_zh: "A 调小三度下移",
            transposition: build_interval(-2, -3),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::C, Accidental::Sharp, 3),
            concert_range_max: build_pitch(PitchLetter::A, Accidental::Natural, 6),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::BassClarinetInBb,
            display_name_zh: "Bb 调低音单簧管",
            tuning_label_zh: "Bb 调大九度下移",
            transposition: build_interval(-8, -14),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::B, Accidental::Flat, 1),
            concert_range_max: build_pitch(PitchLetter::F, Accidental::Natural, 5),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::AltoSaxophoneInEb,
            display_name_zh: "Eb 调中音萨克斯",
            tuning_label_zh: "Eb 调大六度下移",
            transposition: build_interval(-5, -9),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::D, Accidental::Flat, 3),
            concert_range_max: build_pitch(PitchLetter::A, Accidental::Flat, 5),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::TenorSaxophoneInBb,
            display_name_zh: "Bb 调次中音萨克斯",
            tuning_label_zh: "Bb 调大九度下移",
            transposition: build_interval(-8, -14),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::A, Accidental::Flat, 2),
            concert_range_max: build_pitch(PitchLetter::E, Accidental::Flat, 5),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::BaritoneSaxophoneInEb,
            display_name_zh: "Eb 调上低音萨克斯",
            tuning_label_zh: "Eb 调大十三度下移",
            transposition: build_interval(-12, -21),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::C, Accidental::Natural, 2),
            concert_range_max: build_pitch(PitchLetter::A, Accidental::Flat, 4),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::HornInF,
            display_name_zh: "F 调圆号",
            tuning_label_zh: "F 调纯五度下移（无调号传统记谱）",
            transposition: build_interval(-4, -7),
            default_key_notation_mode: KeySignatureNotationMode::KeylessAccidentalOnly,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::B, Accidental::Natural, 1),
            concert_range_max: build_pitch(PitchLetter::F, Accidental::Natural, 5),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::TrumpetInBb,
            display_name_zh: "Bb 调小号",
            tuning_label_zh: "Bb 调大二度下移",
            transposition: build_interval(-1, -2),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::E, Accidental::Natural, 3),
            concert_range_max: build_pitch(PitchLetter::C, Accidental::Natural, 6),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::Timpani,
            display_name_zh: "定音鼓",
            tuning_label_zh: "C 调实音（无调号传统记谱）",
            transposition: build_interval(0, 0),
            default_key_notation_mode: KeySignatureNotationMode::KeylessAccidentalOnly,
            default_simplification_policy: KeySimplificationPolicy::StrictSevenLimit,
            concert_range_min: build_pitch(PitchLetter::D, Accidental::Natural, 2),
            concert_range_max: build_pitch(PitchLetter::C, Accidental::Natural, 4),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::DoubleBass,
            display_name_zh: "低音提琴",
            tuning_label_zh: "C 调低八度移调",
            transposition: build_interval(-7, -12),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::E, Accidental::Natural, 1),
            concert_range_max: build_pitch(PitchLetter::G, Accidental::Natural, 4),
        },
        TransposingInstrumentSpec {
            preset_id: InstrumentPresetId::Glockenspiel,
            display_name_zh: "钟琴",
            tuning_label_zh: "C 调高两个八度移调",
            transposition: build_interval(14, 24),
            default_key_notation_mode: KeySignatureNotationMode::StandardTransposedKey,
            default_simplification_policy: KeySimplificationPolicy::SimplifySevenAccidentals,
            concert_range_min: build_pitch(PitchLetter::G, Accidental::Natural, 5),
            concert_range_max: build_pitch(PitchLetter::C, Accidental::Natural, 8),
        },
    ];
    for spec in specs {
        map.insert(spec.preset_id, spec);
    }
    map
}

pub fn lookup_preset_by_code(code: &str) -> Result<TransposingInstrumentSpec, TranspositionError> {
    let preset_id = match code {
        "piccolo" => InstrumentPresetId::Piccolo,
        "flute" => InstrumentPresetId::FluteConcert,
        "alto_flute_g" => InstrumentPresetId::AltoFluteInG,
        "english_horn_f" => InstrumentPresetId::EnglishHornInF,
        "clarinet_bb" => InstrumentPresetId::ClarinetInBb,
        "clarinet_a" => InstrumentPresetId::ClarinetInA,
        "bass_clarinet_bb" => InstrumentPresetId::BassClarinetInBb,
        "alto_sax_eb" => InstrumentPresetId::AltoSaxophoneInEb,
        "tenor_sax_bb" => InstrumentPresetId::TenorSaxophoneInBb,
        "baritone_sax_eb" => InstrumentPresetId::BaritoneSaxophoneInEb,
        "horn_f" => InstrumentPresetId::HornInF,
        "trumpet_bb" => InstrumentPresetId::TrumpetInBb,
        "timpani" => InstrumentPresetId::Timpani,
        "double_bass" => InstrumentPresetId::DoubleBass,
        "glockenspiel" => InstrumentPresetId::Glockenspiel,
        _ => {
            return Err(TranspositionError::UnknownPreset {
                preset_key: code.to_string(),
            });
        }
    };
    let presets = orchestral_instrument_presets();
    match presets.get(&preset_id) {
        Some(spec) => Ok(spec.clone()),
        None => Err(TranspositionError::UnknownPreset {
            preset_key: code.to_string(),
        }),
    }
}

pub fn list_keyless_preset_ids() -> BTreeSet<InstrumentPresetId> {
    orchestral_instrument_presets()
        .into_iter()
        .filter_map(|(id, spec)| {
            if spec.default_key_notation_mode == KeySignatureNotationMode::KeylessAccidentalOnly {
                Some(id)
            } else {
                None
            }
        })
        .collect()
}

pub fn simplify_fifths_for_policy(
    raw_fifths: i16,
    policy: KeySimplificationPolicy,
) -> Result<(i8, i8), TranspositionError> {
    if raw_fifths.abs() > 24 {
        return Err(TranspositionError::EnharmonicSimplificationFailed { raw_fifths });
    }
    let mut current = raw_fifths;
    let mut cycles: i8 = 0;
    while current > 7 {
        current -= 12;
        cycles -= 1;
    }
    while current < -7 {
        current += 12;
        cycles += 1;
    }
    match policy {
        KeySimplificationPolicy::StrictSevenLimit => {}
        KeySimplificationPolicy::SimplifySevenAccidentals => {
            if current == 7 {
                current -= 12;
                cycles -= 1;
            } else if current == -7 {
                current += 12;
                cycles += 1;
            }
        }
        KeySimplificationPolicy::PreferFlatsAtSix => {
            if current >= 6 {
                current -= 12;
                cycles -= 1;
            } else if current == -7 {
                current += 12;
                cycles += 1;
            }
        }
        KeySimplificationPolicy::PreferSharpsAtSix => {
            if current <= -6 {
                current += 12;
                cycles += 1;
            } else if current == 7 {
                current -= 12;
                cycles -= 1;
            }
        }
    }
    if !(-7..=7).contains(&current) {
        return Err(TranspositionError::EnharmonicSimplificationFailed { raw_fifths });
    }
    Ok((current as i8, cycles))
}

pub fn map_concert_key_to_written(
    concert_key: KeySignature,
    spec: &TransposingInstrumentSpec,
    notation_mode_override: Option<KeySignatureNotationMode>,
    policy_override: Option<KeySimplificationPolicy>,
) -> Result<KeySignatureMappingResult, TranspositionError> {
    let notation_mode = match notation_mode_override {
        Some(mode) => mode,
        None => spec.default_key_notation_mode,
    };
    let policy = match policy_override {
        Some(p) => p,
        None => spec.default_simplification_policy,
    };

    if notation_mode == KeySignatureNotationMode::ConcertScoreDisplay {
        return Ok(KeySignatureMappingResult {
            concert_key,
            raw_written_fifths: i16::from(concert_key.fifths),
            implied_written_key: concert_key,
            displayed_written_key: concert_key,
            notation_mode,
            enharmonic_cycles: 0,
            enharmonic_diatonic_shift: 0,
            was_enharmonically_simplified: false,
            diagnostic_zh: format!(
                "总谱实音视图模式：保持实音调号 {}",
                concert_key.display_name_zh()
            ),
        });
    }

    let raw_written_fifths =
        i16::from(concert_key.fifths) + spec.transposition.concert_to_written_fifths_delta();
    let (resolved_fifths, enharmonic_cycles) =
        simplify_fifths_for_policy(raw_written_fifths, policy)?;
    let implied_written_key = KeySignature::new(resolved_fifths, concert_key.mode)?;
    let enharmonic_diatonic_shift = -i16::from(enharmonic_cycles);
    let was_enharmonically_simplified = enharmonic_cycles != 0;

    let displayed_written_key = match notation_mode {
        KeySignatureNotationMode::KeylessAccidentalOnly => KeySignature::new(0, concert_key.mode)?,
        KeySignatureNotationMode::StandardTransposedKey => implied_written_key,
        KeySignatureNotationMode::ConcertScoreDisplay => concert_key,
    };

    let diagnostic_zh = match notation_mode {
        KeySignatureNotationMode::KeylessAccidentalOnly => {
            if was_enharmonically_simplified {
                format!(
                    "{}启用无调号全临时记号记谱：实音 {} 映射原始五度圈 {}，等音简化为 {}，谱面调号固定为无升降号",
                    spec.display_name_zh,
                    concert_key.display_name_zh(),
                    raw_written_fifths,
                    implied_written_key.display_name_zh()
                )
            } else {
                format!(
                    "{}启用无调号全临时记号记谱：实音 {} 对应隐含记谱调 {}，谱面调号固定为无升降号",
                    spec.display_name_zh,
                    concert_key.display_name_zh(),
                    implied_written_key.display_name_zh()
                )
            }
        }
        KeySignatureNotationMode::StandardTransposedKey => {
            if was_enharmonically_simplified {
                format!(
                    "{}调号自动等音简化：实音 {} 经移调得到原始五度圈 {}，已化简为 {}",
                    spec.display_name_zh,
                    concert_key.display_name_zh(),
                    raw_written_fifths,
                    displayed_written_key.display_name_zh()
                )
            } else {
                format!(
                    "{}标准移调调号映射：实音 {} 映射为记谱调号 {}",
                    spec.display_name_zh,
                    concert_key.display_name_zh(),
                    displayed_written_key.display_name_zh()
                )
            }
        }
        KeySignatureNotationMode::ConcertScoreDisplay => {
            format!("总谱实音视图模式：{}", concert_key.display_name_zh())
        }
    };

    Ok(KeySignatureMappingResult {
        concert_key,
        raw_written_fifths,
        implied_written_key,
        displayed_written_key,
        notation_mode,
        enharmonic_cycles,
        enharmonic_diatonic_shift,
        was_enharmonically_simplified,
        diagnostic_zh,
    })
}

pub fn concert_to_written_pitch(
    concert_pitch: PitchSpelling,
    interval: TranspositionInterval,
    enharmonic_diatonic_shift: i16,
) -> Result<PitchSpelling, TranspositionError> {
    let written_diatonic = concert_pitch.diatonic_index()
        + i32::from(interval.concert_to_written_diatonic())
        + i32::from(enharmonic_diatonic_shift);
    let written_midi =
        concert_pitch.midi_semitone() + i32::from(interval.concert_to_written_semitones());
    PitchSpelling::from_diatonic_and_midi(written_diatonic, written_midi)
}

pub fn written_to_concert_pitch(
    written_pitch: PitchSpelling,
    interval: TranspositionInterval,
    enharmonic_diatonic_shift: i16,
) -> Result<PitchSpelling, TranspositionError> {
    let concert_diatonic = written_pitch.diatonic_index()
        + i32::from(interval.written_to_concert_diatonic)
        - i32::from(enharmonic_diatonic_shift);
    let concert_midi =
        written_pitch.midi_semitone() + i32::from(interval.written_to_concert_semitones);
    PitchSpelling::from_diatonic_and_midi(concert_diatonic, concert_midi)
}

pub fn verify_pitch_bidirectional(
    concert_pitch: PitchSpelling,
    spec: &TransposingInstrumentSpec,
    concert_key: KeySignature,
    notation_mode_override: Option<KeySignatureNotationMode>,
    policy_override: Option<KeySimplificationPolicy>,
) -> Result<BidirectionalVerificationReport, TranspositionError> {
    let mapping =
        map_concert_key_to_written(concert_key, spec, notation_mode_override, policy_override)?;
    let (written_output, restored_concert) =
        if mapping.notation_mode == KeySignatureNotationMode::ConcertScoreDisplay {
            (concert_pitch, concert_pitch)
        } else {
            let written = concert_to_written_pitch(
                concert_pitch,
                spec.transposition,
                mapping.enharmonic_diatonic_shift,
            )?;
            let restored = written_to_concert_pitch(
                written,
                spec.transposition,
                mapping.enharmonic_diatonic_shift,
            )?;
            (written, restored)
        };

    if restored_concert != concert_pitch {
        return Err(TranspositionError::RoundTripMismatch {
            target_pitch: concert_pitch.format_name(),
            actual: restored_concert.format_name(),
        });
    }

    Ok(BidirectionalVerificationReport {
        concert_input: concert_pitch,
        written_output,
        restored_concert,
        enharmonic_diatonic_shift: mapping.enharmonic_diatonic_shift,
        exact_match: true,
        diagnostic_zh: format!(
            "{}双向可逆校验通过：实音 {} -> 记谱音 {} -> 还原实音 {}",
            spec.display_name_zh,
            concert_pitch.format_name(),
            written_output.format_name(),
            restored_concert.format_name()
        ),
    })
}

pub fn verify_key_round_trip(
    concert_key: KeySignature,
    spec: &TransposingInstrumentSpec,
    policy_override: Option<KeySimplificationPolicy>,
) -> Result<bool, TranspositionError> {
    let mapping = map_concert_key_to_written(
        concert_key,
        spec,
        Some(KeySignatureNotationMode::StandardTransposedKey),
        policy_override,
    )?;
    let restored_raw = i16::from(mapping.implied_written_key.fifths)
        + spec.transposition.written_to_concert_fifths_delta()
        - 12 * i16::from(mapping.enharmonic_cycles);
    Ok(restored_raw == i16::from(concert_key.fifths))
}

fn accidental_to_display(accidental: Accidental) -> ExplicitAccidentalDisplay {
    match accidental {
        Accidental::DoubleFlat => ExplicitAccidentalDisplay::ShowDoubleFlat,
        Accidental::Flat => ExplicitAccidentalDisplay::ShowFlat,
        Accidental::Natural => ExplicitAccidentalDisplay::ShowNatural,
        Accidental::Sharp => ExplicitAccidentalDisplay::ShowSharp,
        Accidental::DoubleSharp => ExplicitAccidentalDisplay::ShowDoubleSharp,
    }
}

pub fn convert_measure_concert_to_written(
    concert_notes: &[PitchSpelling],
    spec: &TransposingInstrumentSpec,
    concert_key: KeySignature,
    notation_mode_override: Option<KeySignatureNotationMode>,
    policy_override: Option<KeySimplificationPolicy>,
) -> Result<PassageConversionReport, TranspositionError> {
    let key_mapping =
        map_concert_key_to_written(concert_key, spec, notation_mode_override, policy_override)?;
    let mut bar_accidentals: BTreeMap<(PitchLetter, i8), Accidental> = BTreeMap::new();
    let mut notes = Vec::with_capacity(concert_notes.len());
    let mut out_of_range_count = 0usize;

    for &concert_pitch in concert_notes {
        let written_pitch =
            if key_mapping.notation_mode == KeySignatureNotationMode::ConcertScoreDisplay {
                concert_pitch
            } else {
                concert_to_written_pitch(
                    concert_pitch,
                    spec.transposition,
                    key_mapping.enharmonic_diatonic_shift,
                )?
            };

        let restored = if key_mapping.notation_mode == KeySignatureNotationMode::ConcertScoreDisplay
        {
            written_pitch
        } else {
            written_to_concert_pitch(
                written_pitch,
                spec.transposition,
                key_mapping.enharmonic_diatonic_shift,
            )?
        };
        if restored != concert_pitch {
            return Err(TranspositionError::RoundTripMismatch {
                target_pitch: concert_pitch.format_name(),
                actual: restored.format_name(),
            });
        }

        let active_accidental =
            match bar_accidentals.get(&(written_pitch.letter, written_pitch.octave)) {
                Some(&acc) => acc,
                None => key_mapping
                    .displayed_written_key
                    .accidental_for_letter(written_pitch.letter),
            };

        let displayed_accidental = if written_pitch.accidental == active_accidental {
            ExplicitAccidentalDisplay::HiddenByKeyOrBar
        } else {
            bar_accidentals.insert(
                (written_pitch.letter, written_pitch.octave),
                written_pitch.accidental,
            );
            accidental_to_display(written_pitch.accidental)
        };

        let range_warning_zh = spec.check_concert_range(concert_pitch);
        if range_warning_zh.is_some() {
            out_of_range_count += 1;
        }

        notes.push(ConvertedNoteEntry {
            concert_pitch,
            written_pitch,
            displayed_accidental,
            range_warning_zh,
        });
    }

    let diagnostic_zh = if out_of_range_count == 0 {
        format!(
            "{}单小节换算完成：共 {} 个音符，全部通过音域检查与双向可逆校验",
            spec.display_name_zh,
            notes.len()
        )
    } else {
        format!(
            "{}单小节换算完成：共 {} 个音符，其中 {} 个超出常规演奏音域，全部通过双向可逆校验",
            spec.display_name_zh,
            notes.len(),
            out_of_range_count
        )
    };

    Ok(PassageConversionReport {
        key_mapping,
        notes,
        out_of_range_count,
        round_trip_verified: true,
        diagnostic_zh,
    })
}
