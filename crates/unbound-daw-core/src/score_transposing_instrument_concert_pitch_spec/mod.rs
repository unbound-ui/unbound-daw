use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MIDI_NOTE: i16 = 0;
const MAX_MIDI_NOTE: i16 = 127;
const MIN_KEY_FIFTHS: i8 = -7;
const MAX_KEY_FIFTHS: i8 = 7;
const MIN_ACCIDENTAL: i8 = -2;
const MAX_ACCIDENTAL: i8 = 2;
const MAX_CUSTOM_SEMITONES: i8 = 36;
const MAX_CUSTOM_DIATONIC_STEPS: i8 = 21;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentFamily {
    Woodwind,
    Brass,
    Strings,
    Keyboard,
    Plucked,
    Percussion,
    Custom,
}

impl InstrumentFamily {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Woodwind => "木管组",
            Self::Brass => "铜管组",
            Self::Strings => "弦乐组",
            Self::Keyboard => "键盘组",
            Self::Plucked => "弹拨组",
            Self::Percussion => "打击乐组",
            Self::Custom => "自定义乐器组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransposingInstrumentPreset {
    ConcertC,
    Piccolo,
    Contrabass,
    ClassicalGuitar,
    BbClarinet,
    AClarinet,
    EbClarinet,
    BbBassClarinetTreble,
    BbBassClarinetBass,
    BbSopranoSax,
    EbAltoSax,
    BbTenorSax,
    EbBaritoneSax,
    FHorn,
    FEnglishHorn,
    BbTrumpet,
    DTrumpet,
    AltoFluteG,
    BbEuphoniumTreble,
    Custom,
}

impl TransposingInstrumentPreset {
    pub fn all_builtin() -> [Self; 19] {
        [
            Self::ConcertC,
            Self::Piccolo,
            Self::Contrabass,
            Self::ClassicalGuitar,
            Self::BbClarinet,
            Self::AClarinet,
            Self::EbClarinet,
            Self::BbBassClarinetTreble,
            Self::BbBassClarinetBass,
            Self::BbSopranoSax,
            Self::EbAltoSax,
            Self::BbTenorSax,
            Self::EbBaritoneSax,
            Self::FHorn,
            Self::FEnglishHorn,
            Self::BbTrumpet,
            Self::DTrumpet,
            Self::AltoFluteG,
            Self::BbEuphoniumTreble,
        ]
    }

    pub fn spec(self) -> InstrumentTranspositionSpec {
        match self {
            Self::ConcertC => InstrumentTranspositionSpec {
                preset: self,
                display_name: "C调实音乐器".to_string(),
                short_label: "C".to_string(),
                family: InstrumentFamily::Keyboard,
                interval: TranspositionInterval::from_parts(0, 0, 0),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(21, 108, 36, 96),
                octave_only: false,
            },
            Self::Piccolo => InstrumentTranspositionSpec {
                preset: self,
                display_name: "短笛（高八度实音）".to_string(),
                short_label: "Picc.".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(-12, -7, 0),
                concert_clef: ClefKind::TrebleOctaveUp,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(74, 108, 76, 103),
                octave_only: true,
            },
            Self::Contrabass => InstrumentTranspositionSpec {
                preset: self,
                display_name: "低音提琴（低八度实音）".to_string(),
                short_label: "Cb.".to_string(),
                family: InstrumentFamily::Strings,
                interval: TranspositionInterval::from_parts(12, 7, 0),
                concert_clef: ClefKind::BassOctaveDown,
                written_clef: ClefKind::Bass,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(28, 67, 28, 60),
                octave_only: true,
            },
            Self::ClassicalGuitar => InstrumentTranspositionSpec {
                preset: self,
                display_name: "古典吉他（低八度实音）".to_string(),
                short_label: "Gtr.".to_string(),
                family: InstrumentFamily::Plucked,
                interval: TranspositionInterval::from_parts(12, 7, 0),
                concert_clef: ClefKind::Bass,
                written_clef: ClefKind::TrebleOctaveDown,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(40, 84, 40, 76),
                octave_only: true,
            },
            Self::BbClarinet => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调单簧管".to_string(),
                short_label: "Cl. (Bb)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(2, 1, 2),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(50, 94, 52, 86),
                octave_only: false,
            },
            Self::AClarinet => InstrumentTranspositionSpec {
                preset: self,
                display_name: "A调单簧管".to_string(),
                short_label: "Cl. (A)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(3, 2, -3),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(49, 93, 51, 85),
                octave_only: false,
            },
            Self::EbClarinet => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降E调高音单簧管".to_string(),
                short_label: "Cl. (Eb)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(-3, -2, 3),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(55, 96, 57, 91),
                octave_only: false,
            },
            Self::BbBassClarinetTreble => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调低音单簧管（高音谱表法式记谱）".to_string(),
                short_label: "B.Cl. (Bb/G)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(14, 8, 2),
                concert_clef: ClefKind::Bass,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(34, 77, 36, 70),
                octave_only: false,
            },
            Self::BbBassClarinetBass => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调低音单簧管（低音谱表德式记谱）".to_string(),
                short_label: "B.Cl. (Bb/F)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(2, 1, 2),
                concert_clef: ClefKind::Bass,
                written_clef: ClefKind::Bass,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(34, 77, 36, 70),
                octave_only: false,
            },
            Self::BbSopranoSax => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调高音萨克斯".to_string(),
                short_label: "S.Sax. (Bb)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(2, 1, 2),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(56, 87, 58, 84),
                octave_only: false,
            },
            Self::EbAltoSax => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降E调中音萨克斯".to_string(),
                short_label: "A.Sax. (Eb)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(9, 5, 3),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(49, 81, 51, 77),
                octave_only: false,
            },
            Self::BbTenorSax => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调次中音萨克斯".to_string(),
                short_label: "T.Sax. (Bb)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(14, 8, 2),
                concert_clef: ClefKind::Bass,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(44, 75, 46, 72),
                octave_only: false,
            },
            Self::EbBaritoneSax => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降E调上低音萨克斯".to_string(),
                short_label: "B.Sax. (Eb)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(21, 12, 3),
                concert_clef: ClefKind::Bass,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(36, 69, 39, 65),
                octave_only: false,
            },
            Self::FHorn => InstrumentTranspositionSpec {
                preset: self,
                display_name: "F调圆号".to_string(),
                short_label: "Hn. (F)".to_string(),
                family: InstrumentFamily::Brass,
                interval: TranspositionInterval::from_parts(7, 4, 1),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::KeylessHornTraditional,
                playable_range: PlayableRangeSpec::new(35, 77, 41, 72),
                octave_only: false,
            },
            Self::FEnglishHorn => InstrumentTranspositionSpec {
                preset: self,
                display_name: "F调英国管".to_string(),
                short_label: "E.Hn. (F)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(7, 4, 1),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(52, 81, 55, 77),
                octave_only: false,
            },
            Self::BbTrumpet => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调小号".to_string(),
                short_label: "Tpt. (Bb)".to_string(),
                family: InstrumentFamily::Brass,
                interval: TranspositionInterval::from_parts(2, 1, 2),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(52, 84, 55, 80),
                octave_only: false,
            },
            Self::DTrumpet => InstrumentTranspositionSpec {
                preset: self,
                display_name: "D调小号".to_string(),
                short_label: "Tpt. (D)".to_string(),
                family: InstrumentFamily::Brass,
                interval: TranspositionInterval::from_parts(-2, -1, -2),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(56, 88, 59, 84),
                octave_only: false,
            },
            Self::AltoFluteG => InstrumentTranspositionSpec {
                preset: self,
                display_name: "G调中音长笛".to_string(),
                short_label: "A.Fl. (G)".to_string(),
                family: InstrumentFamily::Woodwind,
                interval: TranspositionInterval::from_parts(5, 3, -1),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(55, 91, 57, 86),
                octave_only: false,
            },
            Self::BbEuphoniumTreble => InstrumentTranspositionSpec {
                preset: self,
                display_name: "降B调次中音号（高音谱表记谱）".to_string(),
                short_label: "Euph. (Bb)".to_string(),
                family: InstrumentFamily::Brass,
                interval: TranspositionInterval::from_parts(14, 8, 2),
                concert_clef: ClefKind::Bass,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(34, 72, 41, 67),
                octave_only: false,
            },
            Self::Custom => InstrumentTranspositionSpec {
                preset: self,
                display_name: "自定义移调乐器".to_string(),
                short_label: "Custom".to_string(),
                family: InstrumentFamily::Custom,
                interval: TranspositionInterval::from_parts(0, 0, 0),
                concert_clef: ClefKind::Treble,
                written_clef: ClefKind::Treble,
                default_key_policy: KeySignaturePolicy::StandardAutoTranspose,
                playable_range: PlayableRangeSpec::new(21, 108, 36, 96),
                octave_only: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    TrebleOctaveUp,
    TrebleOctaveDown,
    Alto,
    Tenor,
    Bass,
    BassOctaveDown,
    Percussion,
}

impl ClefKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::TrebleOctaveUp => "高八度高音谱号",
            Self::TrebleOctaveDown => "低八度高音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Bass => "低音谱号",
            Self::BassOctaveDown => "低八度低音谱号",
            Self::Percussion => "打击乐谱号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScoreDisplayMode {
    ConcertPitchScore,
    TransposedScore,
    ExtractedTransposedPart,
}

impl ScoreDisplayMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ConcertPitchScore => "总谱实音视图",
            Self::TransposedScore => "总谱移调视图",
            Self::ExtractedTransposedPart => "分谱自动移调视图",
        }
    }

    pub fn applies_transposition(
        self,
        octave_only: bool,
        preserve_octave_in_concert: bool,
    ) -> bool {
        match self {
            Self::ConcertPitchScore => octave_only && preserve_octave_in_concert,
            Self::TransposedScore | Self::ExtractedTransposedPart => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySignatureMode {
    Major,
    Minor,
}

impl KeySignatureMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySignaturePolicy {
    StandardAutoTranspose,
    EnharmonicSimplifyAtSixAccidentals,
    KeylessHornTraditional,
    SuppressKeySignature,
}

impl KeySignaturePolicy {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::StandardAutoTranspose => "标准自动换调（超过7升降号时等音简化）",
            Self::EnharmonicSimplifyAtSixAccidentals => "优先等音简化（达到6升降号即简化）",
            Self::KeylessHornTraditional => "传统无调号圆号记谱（隐藏调号并保留临时记号）",
            Self::SuppressKeySignature => "无调号抑制（适用于无调性或打击乐声部）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnharmonicPreference {
    FollowTargetKey,
    PreferSharps,
    PreferFlats,
}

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
    pub fn diatonic_index(self) -> i32 {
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

    pub fn semitone_offset(self) -> i16 {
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

    pub fn fifths_position(self) -> i16 {
        match self {
            Self::F => -1,
            Self::C => 0,
            Self::G => 1,
            Self::D => 2,
            Self::A => 3,
            Self::E => 4,
            Self::B => 5,
        }
    }

    pub fn symbol(self) -> &'static str {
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
    pub letter: PitchLetter,
    pub accidental: i8,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(
        letter: PitchLetter,
        accidental: i8,
        octave: i8,
    ) -> Result<Self, TranspositionSpecError> {
        if !(MIN_ACCIDENTAL..=MAX_ACCIDENTAL).contains(&accidental) {
            return Err(TranspositionSpecError::AccidentalOutOfRange { accidental });
        }
        let pitch = Self {
            letter,
            accidental,
            octave,
        };
        let midi = pitch.raw_midi();
        if !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&midi) {
            return Err(TranspositionSpecError::MidiOutOfRange { midi });
        }
        Ok(pitch)
    }

    pub fn raw_midi(self) -> i16 {
        (i16::from(self.octave) + 1) * 12
            + self.letter.semitone_offset()
            + i16::from(self.accidental)
    }

    pub fn midi_note(self) -> Result<u8, TranspositionSpecError> {
        let midi = self.raw_midi();
        if !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&midi) {
            return Err(TranspositionSpecError::MidiOutOfRange { midi });
        }
        Ok(midi as u8)
    }

    pub fn diatonic_step_number(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.diatonic_index()
    }

    pub fn fifths_coordinate(self) -> i16 {
        self.letter.fifths_position() + i16::from(self.accidental) * 7
    }

    pub fn from_midi_for_key(
        midi: u8,
        key: KeySignature,
        preference: EnharmonicPreference,
    ) -> Result<Self, TranspositionSpecError> {
        if i16::from(midi) > MAX_MIDI_NOTE {
            return Err(TranspositionSpecError::MidiOutOfRange {
                midi: i16::from(midi),
            });
        }
        let use_flats = match preference {
            EnharmonicPreference::PreferSharps => false,
            EnharmonicPreference::PreferFlats => true,
            EnharmonicPreference::FollowTargetKey => key.fifths < 0,
        };
        let pitch_class = midi % 12;
        let base_octave = (i16::from(midi) / 12) - 1;
        let (letter, accidental, octave_adjust) = match (pitch_class, use_flats) {
            (0, true) if key.fifths <= -6 => (PitchLetter::C, 0, 0),
            (0, false) if key.fifths >= 7 => (PitchLetter::B, 1, -1),
            (0, _) => (PitchLetter::C, 0, 0),
            (1, true) => (PitchLetter::D, -1, 0),
            (1, false) => (PitchLetter::C, 1, 0),
            (2, _) => (PitchLetter::D, 0, 0),
            (3, true) => (PitchLetter::E, -1, 0),
            (3, false) => (PitchLetter::D, 1, 0),
            (4, true) if key.fifths <= -7 => (PitchLetter::F, -1, 0),
            (4, _) => (PitchLetter::E, 0, 0),
            (5, false) if key.fifths >= 6 => (PitchLetter::E, 1, 0),
            (5, _) => (PitchLetter::F, 0, 0),
            (6, true) => (PitchLetter::G, -1, 0),
            (6, false) => (PitchLetter::F, 1, 0),
            (7, _) => (PitchLetter::G, 0, 0),
            (8, true) => (PitchLetter::A, -1, 0),
            (8, false) => (PitchLetter::G, 1, 0),
            (9, _) => (PitchLetter::A, 0, 0),
            (10, true) => (PitchLetter::B, -1, 0),
            (10, false) => (PitchLetter::A, 1, 0),
            (11, true) if key.fifths <= -6 => (PitchLetter::C, -1, 1),
            (11, _) => (PitchLetter::B, 0, 0),
            _ => (PitchLetter::C, 0, 0),
        };
        let octave = (base_octave + octave_adjust) as i8;
        Self::new(letter, accidental, octave)
    }

    pub fn format_label(self) -> String {
        let acc = match self.accidental {
            -2 => "bb",
            -1 => "b",
            0 => "",
            1 => "#",
            2 => "##",
            _ => "?",
        };
        format!("{}{}{}", self.letter.symbol(), acc, self.octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeySignatureMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeySignatureMode) -> Result<Self, TranspositionSpecError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(TranspositionSpecError::KeySignatureOutOfRange { fifths });
        }
        Ok(Self { fifths, mode })
    }

    pub fn display_name(self) -> &'static str {
        match (self.mode, self.fifths) {
            (KeySignatureMode::Major, -7) => "降C大调（7降）",
            (KeySignatureMode::Major, -6) => "降G大调（6降）",
            (KeySignatureMode::Major, -5) => "降D大调（5降）",
            (KeySignatureMode::Major, -4) => "降A大调（4降）",
            (KeySignatureMode::Major, -3) => "降E大调（3降）",
            (KeySignatureMode::Major, -2) => "降B大调（2降）",
            (KeySignatureMode::Major, -1) => "F大调（1降）",
            (KeySignatureMode::Major, 0) => "C大调（无升降号）",
            (KeySignatureMode::Major, 1) => "G大调（1升）",
            (KeySignatureMode::Major, 2) => "D大调（2升）",
            (KeySignatureMode::Major, 3) => "A大调（3升）",
            (KeySignatureMode::Major, 4) => "E大调（4升）",
            (KeySignatureMode::Major, 5) => "B大调（5升）",
            (KeySignatureMode::Major, 6) => "升F大调（6升）",
            (KeySignatureMode::Major, 7) => "升C大调（7升）",
            (KeySignatureMode::Minor, -7) => "降a小调（7降）",
            (KeySignatureMode::Minor, -6) => "降e小调（6降）",
            (KeySignatureMode::Minor, -5) => "降b小调（5降）",
            (KeySignatureMode::Minor, -4) => "f小调（4降）",
            (KeySignatureMode::Minor, -3) => "c小调（3降）",
            (KeySignatureMode::Minor, -2) => "g小调（2降）",
            (KeySignatureMode::Minor, -1) => "d小调（1降）",
            (KeySignatureMode::Minor, 0) => "a小调（无升降号）",
            (KeySignatureMode::Minor, 1) => "e小调（1升）",
            (KeySignatureMode::Minor, 2) => "b小调（2升）",
            (KeySignatureMode::Minor, 3) => "升f小调（3升）",
            (KeySignatureMode::Minor, 4) => "升c小调（4升）",
            (KeySignatureMode::Minor, 5) => "升g小调（5升）",
            (KeySignatureMode::Minor, 6) => "升d小调（6升）",
            (KeySignatureMode::Minor, 7) => "升a小调（7升）",
            _ => "未知调号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TranspositionInterval {
    pub written_minus_sounding_semitones: i8,
    pub written_minus_sounding_diatonic: i8,
    pub key_fifths_delta: i8,
}

impl TranspositionInterval {
    pub fn from_parts(
        written_minus_sounding_semitones: i8,
        written_minus_sounding_diatonic: i8,
        key_fifths_delta: i8,
    ) -> Self {
        Self {
            written_minus_sounding_semitones,
            written_minus_sounding_diatonic,
            key_fifths_delta,
        }
    }

    pub fn validate(self) -> Result<(), TranspositionSpecError> {
        if self.written_minus_sounding_semitones.abs() > MAX_CUSTOM_SEMITONES {
            return Err(TranspositionSpecError::InvalidTranspositionInterval {
                reason: format!(
                    "移调半音偏移 {} 超出允许范围（-{} 至 +{}）",
                    self.written_minus_sounding_semitones,
                    MAX_CUSTOM_SEMITONES,
                    MAX_CUSTOM_SEMITONES
                ),
            });
        }
        if self.written_minus_sounding_diatonic.abs() > MAX_CUSTOM_DIATONIC_STEPS {
            return Err(TranspositionSpecError::InvalidTranspositionInterval {
                reason: format!(
                    "移调自然音级偏移 {} 超出允许范围（-{} 至 +{}）",
                    self.written_minus_sounding_diatonic,
                    MAX_CUSTOM_DIATONIC_STEPS,
                    MAX_CUSTOM_DIATONIC_STEPS
                ),
            });
        }
        if !(-6..=6).contains(&self.key_fifths_delta) {
            return Err(TranspositionSpecError::InvalidTranspositionInterval {
                reason: format!(
                    "五度圈调号偏移 {} 超出标准范围（-6 至 +6）",
                    self.key_fifths_delta
                ),
            });
        }
        let c4 = SpelledPitch {
            letter: PitchLetter::C,
            accidental: 0,
            octave: 4,
        };
        let shifted = apply_interval_exact(c4, self)?;
        let target_fifths = i16::from(self.key_fifths_delta);
        let actual_fifths = shifted.fifths_coordinate();
        if actual_fifths != target_fifths {
            return Err(TranspositionSpecError::InvalidTranspositionInterval {
                reason: format!(
                    "半音偏移({})、自然音级偏移({})与五度圈调号偏移({})不一致：实音C4移调后落于五度坐标 {}，而非 {}",
                    self.written_minus_sounding_semitones,
                    self.written_minus_sounding_diatonic,
                    self.key_fifths_delta,
                    actual_fifths,
                    target_fifths
                ),
            });
        }
        Ok(())
    }

    pub fn musicxml_transpose(self) -> MusicXmlTransposeDirective {
        let sounding_minus_written_chromatic = -i16::from(self.written_minus_sounding_semitones);
        let sounding_minus_written_diatonic = -i16::from(self.written_minus_sounding_diatonic);
        let octave_change = (sounding_minus_written_chromatic / 12) as i8;
        let chromatic = (sounding_minus_written_chromatic - i16::from(octave_change) * 12) as i8;
        let diatonic = (sounding_minus_written_diatonic - i16::from(octave_change) * 7) as i8;
        MusicXmlTransposeDirective {
            diatonic,
            chromatic,
            octave_change,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicXmlTransposeDirective {
    pub diatonic: i8,
    pub chromatic: i8,
    pub octave_change: i8,
}

impl MusicXmlTransposeDirective {
    pub fn total_sounding_minus_written_semitones(self) -> i16 {
        i16::from(self.chromatic) + i16::from(self.octave_change) * 12
    }

    pub fn total_sounding_minus_written_diatonic(self) -> i16 {
        i16::from(self.diatonic) + i16::from(self.octave_change) * 7
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayableRangeSpec {
    pub min_sounding_midi: u8,
    pub max_sounding_midi: u8,
    pub comfortable_min_sounding_midi: u8,
    pub comfortable_max_sounding_midi: u8,
}

impl PlayableRangeSpec {
    pub fn new(
        min_sounding_midi: u8,
        max_sounding_midi: u8,
        comfortable_min_sounding_midi: u8,
        comfortable_max_sounding_midi: u8,
    ) -> Self {
        Self {
            min_sounding_midi,
            max_sounding_midi,
            comfortable_min_sounding_midi,
            comfortable_max_sounding_midi,
        }
    }

    pub fn validate(self) -> Result<(), TranspositionSpecError> {
        if i16::from(self.max_sounding_midi) > MAX_MIDI_NOTE
            || self.min_sounding_midi > self.max_sounding_midi
            || self.comfortable_min_sounding_midi < self.min_sounding_midi
            || self.comfortable_max_sounding_midi > self.max_sounding_midi
            || self.comfortable_min_sounding_midi > self.comfortable_max_sounding_midi
        {
            return Err(TranspositionSpecError::InvalidPlayableRange {
                min_midi: self.min_sounding_midi,
                max_midi: self.max_sounding_midi,
                comfortable_min: self.comfortable_min_sounding_midi,
                comfortable_max: self.comfortable_max_sounding_midi,
            });
        }
        Ok(())
    }

    pub fn assess(self, sounding_midi: u8) -> RangeAssessment {
        if sounding_midi < self.min_sounding_midi {
            RangeAssessment::BelowPlayableLimit {
                semitones_out: self.min_sounding_midi - sounding_midi,
            }
        } else if sounding_midi > self.max_sounding_midi {
            RangeAssessment::AbovePlayableLimit {
                semitones_out: sounding_midi - self.max_sounding_midi,
            }
        } else if sounding_midi < self.comfortable_min_sounding_midi
            || sounding_midi > self.comfortable_max_sounding_midi
        {
            RangeAssessment::ExtremePlayableRegister
        } else {
            RangeAssessment::Comfortable
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RangeAssessment {
    Comfortable,
    ExtremePlayableRegister,
    BelowPlayableLimit { semitones_out: u8 },
    AbovePlayableLimit { semitones_out: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentTranspositionSpec {
    pub preset: TransposingInstrumentPreset,
    pub display_name: String,
    pub short_label: String,
    pub family: InstrumentFamily,
    pub interval: TranspositionInterval,
    pub concert_clef: ClefKind,
    pub written_clef: ClefKind,
    pub default_key_policy: KeySignaturePolicy,
    pub playable_range: PlayableRangeSpec,
    pub octave_only: bool,
}

impl InstrumentTranspositionSpec {
    pub fn custom(
        display_name: impl Into<String>,
        short_label: impl Into<String>,
        family: InstrumentFamily,
        interval: TranspositionInterval,
        concert_clef: ClefKind,
        written_clef: ClefKind,
        default_key_policy: KeySignaturePolicy,
        playable_range: PlayableRangeSpec,
    ) -> Result<Self, TranspositionSpecError> {
        let name = display_name.into();
        if name.trim().is_empty() {
            return Err(TranspositionSpecError::EmptyInstrumentName);
        }
        interval.validate()?;
        playable_range.validate()?;
        let octave_only =
            interval.key_fifths_delta == 0 && interval.written_minus_sounding_semitones % 12 == 0;
        Ok(Self {
            preset: TransposingInstrumentPreset::Custom,
            display_name: name,
            short_label: short_label.into(),
            family,
            interval,
            concert_clef,
            written_clef,
            default_key_policy,
            playable_range,
            octave_only,
        })
    }

    pub fn validate(&self) -> Result<(), TranspositionSpecError> {
        if self.display_name.trim().is_empty() {
            return Err(TranspositionSpecError::EmptyInstrumentName);
        }
        self.interval.validate()?;
        self.playable_range.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposedKeySignatureResult {
    pub concert_key: KeySignature,
    pub written_key: Option<KeySignature>,
    pub raw_fifths: i16,
    pub enharmonic_shift_fifths: i8,
    pub key_signature_visible: bool,
    pub applied_policy: KeySignaturePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreTranspositionConfig {
    pub display_mode: ScoreDisplayMode,
    pub preserve_octave_transposition_in_concert_score: bool,
    pub simplify_extreme_accidentals: bool,
    pub override_key_policy: Option<KeySignaturePolicy>,
    pub enharmonic_preference: EnharmonicPreference,
}

impl Default for ScoreTranspositionConfig {
    fn default() -> Self {
        Self {
            display_mode: ScoreDisplayMode::ExtractedTransposedPart,
            preserve_octave_transposition_in_concert_score: true,
            simplify_extreme_accidentals: true,
            override_key_policy: None,
            enharmonic_preference: EnharmonicPreference::FollowTargetKey,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartTransposeRequest {
    pub part_id: String,
    pub instrument: InstrumentTranspositionSpec,
    pub concert_key: KeySignature,
    pub sounding_pitches: Vec<SpelledPitch>,
    pub override_key_policy: Option<KeySignaturePolicy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposedNoteRecord {
    pub note_index: usize,
    pub sounding_pitch: SpelledPitch,
    pub written_pitch: SpelledPitch,
    pub sounding_midi: u8,
    pub written_midi: u8,
    pub enharmonically_respelled: bool,
    pub range_assessment: RangeAssessment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspositionDiagnostic {
    pub part_id: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartTranspositionResult {
    pub part_id: String,
    pub instrument_name: String,
    pub family: InstrumentFamily,
    pub active_clef: ClefKind,
    pub transposition_applied: bool,
    pub key_signature: TransposedKeySignatureResult,
    pub musicxml_transpose: Option<MusicXmlTransposeDirective>,
    pub notes: Vec<TransposedNoteRecord>,
    pub comfortable_note_count: usize,
    pub extreme_register_note_count: usize,
    pub out_of_range_note_count: usize,
    pub enharmonic_respelled_note_count: usize,
    pub diagnostics: Vec<TranspositionDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreTranspositionPlan {
    pub display_mode: ScoreDisplayMode,
    pub parts: BTreeMap<String, PartTranspositionResult>,
    pub family_part_counts: BTreeMap<InstrumentFamily, usize>,
    pub active_clefs: BTreeSet<ClefKind>,
    pub total_notes: usize,
    pub total_out_of_range_notes: usize,
    pub total_enharmonic_respelled_notes: usize,
    pub diagnostics: Vec<TranspositionDiagnostic>,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranspositionSpecError {
    EmptyInstrumentName,
    EmptyPartId,
    DuplicatePartId {
        part_id: String,
    },
    MidiOutOfRange {
        midi: i16,
    },
    AccidentalOutOfRange {
        accidental: i8,
    },
    KeySignatureOutOfRange {
        fifths: i8,
    },
    InvalidTranspositionInterval {
        reason: String,
    },
    InvalidPlayableRange {
        min_midi: u8,
        max_midi: u8,
        comfortable_min: u8,
        comfortable_max: u8,
    },
    WrittenPitchOutOfMidiBounds {
        sounding_label: String,
        target_midi: i16,
    },
    UnspellableAccidentalOverflow {
        sounding_label: String,
        computed_accidental: i16,
    },
}

impl fmt::Display for TranspositionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInstrumentName => write!(f, "乐器名称不能为空"),
            Self::EmptyPartId => write!(f, "声部标识符不能为空"),
            Self::DuplicatePartId { part_id } => {
                write!(f, "总谱中存在重复的声部标识符：{}", part_id)
            }
            Self::MidiOutOfRange { midi } => {
                write!(f, "MIDI音高值 {} 超出有效范围（0 至 127）", midi)
            }
            Self::AccidentalOutOfRange { accidental } => {
                write!(f, "变音记号值 {} 超出允许范围（-2 至 +2）", accidental)
            }
            Self::KeySignatureOutOfRange { fifths } => {
                write!(f, "调号五度圈值 {} 超出有效范围（-7 至 +7）", fifths)
            }
            Self::InvalidTranspositionInterval { reason } => {
                write!(f, "移调音程定义无效：{}", reason)
            }
            Self::InvalidPlayableRange {
                min_midi,
                max_midi,
                comfortable_min,
                comfortable_max,
            } => write!(
                f,
                "乐器音域范围无效：极限音域[{}..={}]，舒适音域[{}..={}]",
                min_midi, max_midi, comfortable_min, comfortable_max
            ),
            Self::WrittenPitchOutOfMidiBounds {
                sounding_label,
                target_midi,
            } => write!(
                f,
                "实音 {} 移调后的记谱MIDI音高 {} 超出有效范围（0 至 127）",
                sounding_label, target_midi
            ),
            Self::UnspellableAccidentalOverflow {
                sounding_label,
                computed_accidental,
            } => write!(
                f,
                "实音 {} 移调后产生超出重升/重降范围的变音记号（{}）且无法等音简化",
                sounding_label, computed_accidental
            ),
        }
    }
}

impl Error for TranspositionSpecError {}

fn apply_interval_exact(
    pitch: SpelledPitch,
    interval: TranspositionInterval,
) -> Result<SpelledPitch, TranspositionSpecError> {
    let target_midi = pitch.raw_midi() + i16::from(interval.written_minus_sounding_semitones);
    if !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&target_midi) {
        return Err(TranspositionSpecError::WrittenPitchOutOfMidiBounds {
            sounding_label: pitch.format_label(),
            target_midi,
        });
    }
    let target_diatonic =
        pitch.diatonic_step_number() + i32::from(interval.written_minus_sounding_diatonic);
    let target_octave = target_diatonic.div_euclid(7) as i8;
    let target_letter = PitchLetter::from_diatonic_index(target_diatonic.rem_euclid(7));
    let base_midi = (i16::from(target_octave) + 1) * 12 + target_letter.semitone_offset();
    let computed_accidental = target_midi - base_midi;
    if !(i16::from(MIN_ACCIDENTAL)..=i16::from(MAX_ACCIDENTAL)).contains(&computed_accidental) {
        return Err(TranspositionSpecError::UnspellableAccidentalOverflow {
            sounding_label: pitch.format_label(),
            computed_accidental,
        });
    }
    Ok(SpelledPitch {
        letter: target_letter,
        accidental: computed_accidental as i8,
        octave: target_octave,
    })
}

fn shift_enharmonic_by_twelve_fifths(
    pitch: SpelledPitch,
    enharmonic_shift_fifths: i8,
) -> Result<SpelledPitch, TranspositionSpecError> {
    if enharmonic_shift_fifths == 0 {
        return Ok(pitch);
    }
    let diatonic_delta = -i32::from(enharmonic_shift_fifths / 12);
    let target_midi = pitch.raw_midi();
    let target_diatonic = pitch.diatonic_step_number() + diatonic_delta;
    let target_octave = target_diatonic.div_euclid(7) as i8;
    let target_letter = PitchLetter::from_diatonic_index(target_diatonic.rem_euclid(7));
    let base_midi = (i16::from(target_octave) + 1) * 12 + target_letter.semitone_offset();
    let computed_accidental = target_midi - base_midi;
    if !(i16::from(MIN_ACCIDENTAL)..=i16::from(MAX_ACCIDENTAL)).contains(&computed_accidental) {
        return Err(TranspositionSpecError::UnspellableAccidentalOverflow {
            sounding_label: pitch.format_label(),
            computed_accidental,
        });
    }
    Ok(SpelledPitch {
        letter: target_letter,
        accidental: computed_accidental as i8,
        octave: target_octave,
    })
}

pub fn transpose_key_signature(
    concert_key: KeySignature,
    interval: TranspositionInterval,
    policy: KeySignaturePolicy,
) -> Result<TransposedKeySignatureResult, TranspositionSpecError> {
    KeySignature::new(concert_key.fifths, concert_key.mode)?;
    interval.validate()?;

    let raw_fifths = i16::from(concert_key.fifths) + i16::from(interval.key_fifths_delta);
    let threshold = match policy {
        KeySignaturePolicy::EnharmonicSimplifyAtSixAccidentals => 5,
        KeySignaturePolicy::StandardAutoTranspose
        | KeySignaturePolicy::KeylessHornTraditional
        | KeySignaturePolicy::SuppressKeySignature => 7,
    };

    let (normalized_fifths, enharmonic_shift_fifths) = if raw_fifths > threshold {
        ((raw_fifths - 12) as i8, -12)
    } else if raw_fifths < -threshold {
        ((raw_fifths + 12) as i8, 12)
    } else {
        (raw_fifths as i8, 0)
    };

    let written_key_value = KeySignature::new(normalized_fifths, concert_key.mode)?;
    let key_signature_visible = !matches!(
        policy,
        KeySignaturePolicy::KeylessHornTraditional | KeySignaturePolicy::SuppressKeySignature
    );
    let written_key = if key_signature_visible {
        Some(written_key_value)
    } else {
        None
    };

    Ok(TransposedKeySignatureResult {
        concert_key,
        written_key,
        raw_fifths,
        enharmonic_shift_fifths,
        key_signature_visible,
        applied_policy: policy,
    })
}

pub fn sounding_to_written_pitch(
    sounding: SpelledPitch,
    interval: TranspositionInterval,
    enharmonic_shift_fifths: i8,
    simplify_extreme_accidentals: bool,
    target_key_hint: KeySignature,
    preference: EnharmonicPreference,
) -> Result<(SpelledPitch, bool), TranspositionSpecError> {
    SpelledPitch::new(sounding.letter, sounding.accidental, sounding.octave)?;
    interval.validate()?;

    let exact_attempt = apply_interval_exact(sounding, interval);
    let shifted_attempt = match exact_attempt {
        Ok(exact) => {
            if enharmonic_shift_fifths != 0 {
                shift_enharmonic_by_twelve_fifths(exact, enharmonic_shift_fifths).map(|p| (p, true))
            } else {
                Ok((exact, false))
            }
        }
        Err(err) => Err(err),
    };

    match shifted_attempt {
        Ok((pitch, mut respelled)) => {
            if simplify_extreme_accidentals && pitch.accidental.abs() >= 2 {
                let midi = pitch.midi_note()?;
                let simplified =
                    SpelledPitch::from_midi_for_key(midi, target_key_hint, preference)?;
                if simplified != pitch {
                    respelled = true;
                }
                Ok((simplified, respelled))
            } else {
                Ok((pitch, respelled))
            }
        }
        Err(TranspositionSpecError::UnspellableAccidentalOverflow { .. })
            if simplify_extreme_accidentals =>
        {
            let target_midi =
                sounding.raw_midi() + i16::from(interval.written_minus_sounding_semitones);
            if !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&target_midi) {
                return Err(TranspositionSpecError::WrittenPitchOutOfMidiBounds {
                    sounding_label: sounding.format_label(),
                    target_midi,
                });
            }
            let simplified =
                SpelledPitch::from_midi_for_key(target_midi as u8, target_key_hint, preference)?;
            Ok((simplified, true))
        }
        Err(err) => Err(err),
    }
}

pub fn written_to_sounding_pitch(
    written: SpelledPitch,
    interval: TranspositionInterval,
    enharmonic_shift_fifths: i8,
    simplify_extreme_accidentals: bool,
    concert_key_hint: KeySignature,
    preference: EnharmonicPreference,
) -> Result<(SpelledPitch, bool), TranspositionSpecError> {
    let inverse = TranspositionInterval::from_parts(
        -interval.written_minus_sounding_semitones,
        -interval.written_minus_sounding_diatonic,
        -interval.key_fifths_delta,
    );
    sounding_to_written_pitch(
        written,
        inverse,
        -enharmonic_shift_fifths,
        simplify_extreme_accidentals,
        concert_key_hint,
        preference,
    )
}

pub fn evaluate_part_transposition(
    request: &PartTransposeRequest,
    config: ScoreTranspositionConfig,
) -> Result<PartTranspositionResult, TranspositionSpecError> {
    if request.part_id.trim().is_empty() {
        return Err(TranspositionSpecError::EmptyPartId);
    }
    request.instrument.validate()?;
    KeySignature::new(request.concert_key.fifths, request.concert_key.mode)?;

    let apply_transposition = config.display_mode.applies_transposition(
        request.instrument.octave_only,
        config.preserve_octave_transposition_in_concert_score,
    );

    let effective_policy = match request.override_key_policy.or(config.override_key_policy) {
        Some(policy) => policy,
        None => request.instrument.default_key_policy,
    };

    let effective_interval = if apply_transposition {
        request.instrument.interval
    } else {
        TranspositionInterval::from_parts(0, 0, 0)
    };

    let key_result = if apply_transposition {
        transpose_key_signature(request.concert_key, effective_interval, effective_policy)?
    } else {
        TransposedKeySignatureResult {
            concert_key: request.concert_key,
            written_key: Some(request.concert_key),
            raw_fifths: i16::from(request.concert_key.fifths),
            enharmonic_shift_fifths: 0,
            key_signature_visible: true,
            applied_policy: KeySignaturePolicy::StandardAutoTranspose,
        }
    };

    let active_clef = if apply_transposition {
        request.instrument.written_clef
    } else {
        request.instrument.concert_clef
    };

    let musicxml_transpose = if apply_transposition
        && (effective_interval.written_minus_sounding_semitones != 0
            || effective_interval.written_minus_sounding_diatonic != 0)
    {
        Some(effective_interval.musicxml_transpose())
    } else {
        None
    };

    let target_key_hint = match key_result.written_key {
        Some(key) => key,
        None => request.concert_key,
    };
    let mut diagnostics = Vec::new();

    if apply_transposition && key_result.enharmonic_shift_fifths != 0 {
        diagnostics.push(TranspositionDiagnostic {
            part_id: request.part_id.clone(),
            severity: DiagnosticSeverity::Info,
            message: format!(
                "声部「{}」（{}）自动换调原始五度圈值为 {}，已执行等音简化至 {}",
                request.part_id,
                request.instrument.display_name,
                key_result.raw_fifths,
                target_key_hint.display_name()
            ),
        });
    }

    if apply_transposition && !key_result.key_signature_visible {
        diagnostics.push(TranspositionDiagnostic {
            part_id: request.part_id.clone(),
            severity: DiagnosticSeverity::Info,
            message: format!(
                "声部「{}」（{}）按「{}」隐藏调号，所有升降记号将作为临时记号记写",
                request.part_id,
                request.instrument.display_name,
                key_result.applied_policy.display_name()
            ),
        });
    }

    let mut notes = Vec::with_capacity(request.sounding_pitches.len());
    let mut comfortable_note_count = 0usize;
    let mut extreme_register_note_count = 0usize;
    let mut out_of_range_note_count = 0usize;
    let mut enharmonic_respelled_note_count = 0usize;

    for (note_index, &sounding_pitch) in request.sounding_pitches.iter().enumerate() {
        let sounding_midi = sounding_pitch.midi_note()?;
        let (written_pitch, enharmonically_respelled) = if apply_transposition {
            sounding_to_written_pitch(
                sounding_pitch,
                effective_interval,
                key_result.enharmonic_shift_fifths,
                config.simplify_extreme_accidentals,
                target_key_hint,
                config.enharmonic_preference,
            )?
        } else {
            (sounding_pitch, false)
        };
        let written_midi = written_pitch.midi_note()?;
        let range_assessment = request.instrument.playable_range.assess(sounding_midi);
        match range_assessment {
            RangeAssessment::Comfortable => comfortable_note_count += 1,
            RangeAssessment::ExtremePlayableRegister => extreme_register_note_count += 1,
            RangeAssessment::BelowPlayableLimit { semitones_out } => {
                out_of_range_note_count += 1;
                diagnostics.push(TranspositionDiagnostic {
                    part_id: request.part_id.clone(),
                    severity: DiagnosticSeverity::Warning,
                    message: format!(
                        "声部「{}」第 {} 个音符实音 {} 低于 {} 最低可演奏音域 {} 个半音",
                        request.part_id,
                        note_index + 1,
                        sounding_pitch.format_label(),
                        request.instrument.display_name,
                        semitones_out
                    ),
                });
            }
            RangeAssessment::AbovePlayableLimit { semitones_out } => {
                out_of_range_note_count += 1;
                diagnostics.push(TranspositionDiagnostic {
                    part_id: request.part_id.clone(),
                    severity: DiagnosticSeverity::Warning,
                    message: format!(
                        "声部「{}」第 {} 个音符实音 {} 高于 {} 最高可演奏音域 {} 个半音",
                        request.part_id,
                        note_index + 1,
                        sounding_pitch.format_label(),
                        request.instrument.display_name,
                        semitones_out
                    ),
                });
            }
        }
        if enharmonically_respelled {
            enharmonic_respelled_note_count += 1;
        }
        notes.push(TransposedNoteRecord {
            note_index,
            sounding_pitch,
            written_pitch,
            sounding_midi,
            written_midi,
            enharmonically_respelled,
            range_assessment,
        });
    }

    Ok(PartTranspositionResult {
        part_id: request.part_id.clone(),
        instrument_name: request.instrument.display_name.clone(),
        family: request.instrument.family,
        active_clef,
        transposition_applied: apply_transposition,
        key_signature: key_result,
        musicxml_transpose,
        notes,
        comfortable_note_count,
        extreme_register_note_count,
        out_of_range_note_count,
        enharmonic_respelled_note_count,
        diagnostics,
    })
}

pub fn build_score_transposition_plan(
    requests: &[PartTransposeRequest],
    config: ScoreTranspositionConfig,
) -> Result<ScoreTranspositionPlan, TranspositionSpecError> {
    let mut parts = BTreeMap::new();
    let mut family_part_counts = BTreeMap::new();
    let mut active_clefs = BTreeSet::new();
    let mut total_notes = 0usize;
    let mut total_out_of_range_notes = 0usize;
    let mut total_enharmonic_respelled_notes = 0usize;
    let mut diagnostics = Vec::new();

    for req in requests {
        if parts.contains_key(&req.part_id) {
            return Err(TranspositionSpecError::DuplicatePartId {
                part_id: req.part_id.clone(),
            });
        }
        let result = evaluate_part_transposition(req, config)?;
        *family_part_counts.entry(result.family).or_insert(0) += 1;
        active_clefs.insert(result.active_clef);
        total_notes += result.notes.len();
        total_out_of_range_notes += result.out_of_range_note_count;
        total_enharmonic_respelled_notes += result.enharmonic_respelled_note_count;
        diagnostics.extend(result.diagnostics.iter().cloned());
        parts.insert(result.part_id.clone(), result);
    }

    let deterministic_fingerprint = compute_plan_fingerprint(config.display_mode, &parts);

    Ok(ScoreTranspositionPlan {
        display_mode: config.display_mode,
        parts,
        family_part_counts,
        active_clefs,
        total_notes,
        total_out_of_range_notes,
        total_enharmonic_respelled_notes,
        diagnostics,
        deterministic_fingerprint,
    })
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_plan_fingerprint(
    display_mode: ScoreDisplayMode,
    parts: &BTreeMap<String, PartTranspositionResult>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    let mode_tag = match display_mode {
        ScoreDisplayMode::ConcertPitchScore => 1u8,
        ScoreDisplayMode::TransposedScore => 2u8,
        ScoreDisplayMode::ExtractedTransposedPart => 3u8,
    };
    hash = fnv1a_update(hash, &[mode_tag]);
    for (part_id, part) in parts {
        hash = fnv1a_update(hash, part_id.as_bytes());
        hash = fnv1a_update(hash, &[0xff]);
        hash = fnv1a_update(hash, &[u8::from(part.transposition_applied)]);
        hash = fnv1a_update(
            hash,
            &[
                part.key_signature.concert_key.fifths as u8,
                part.key_signature
                    .written_key
                    .map_or(0x7f, |k| k.fifths as u8),
                part.key_signature.enharmonic_shift_fifths as u8,
            ],
        );
        for note in &part.notes {
            hash = fnv1a_update(
                hash,
                &[
                    note.sounding_midi,
                    note.written_midi,
                    note.written_pitch.letter.diatonic_index() as u8,
                    note.written_pitch.accidental as u8,
                    note.written_pitch.octave as u8,
                    u8::from(note.enharmonically_respelled),
                ],
            );
        }
    }
    hash
}

#[cfg(test)]
mod tests;
