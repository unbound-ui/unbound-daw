use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const MIN_KEY_FIFTHS: i8 = -7;
pub const MAX_KEY_FIFTHS: i8 = 7;
pub const MIN_MIDI_PITCH: u8 = 0;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MIN_ACCIDENTAL_ALTER: i8 = -2;
pub const MAX_ACCIDENTAL_ALTER: i8 = 2;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoreKeyClefError {
    KeyFifthsOutOfRange {
        raw_fifths: i16,
    },
    MidiPitchOutOfRange {
        midi_pitch: i16,
    },
    AccidentalAlterOutOfRange {
        alter: i8,
    },
    OctaveOutOfRange {
        octave: i8,
    },
    TransposedPitchOutOfRange {
        instrument: InstrumentTransposition,
        input_midi: u8,
        output_midi: i16,
    },
    EmptyPitchSequence,
    UnsupportedPercussionConversion,
}

impl Display for ScoreKeyClefError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyFifthsOutOfRange { raw_fifths } => {
                write!(
                    f,
                    "调号五度圈位置 {raw_fifths} 超出合法范围（须在 -7 至 +7 之间）"
                )
            }
            Self::MidiPitchOutOfRange { midi_pitch } => {
                write!(
                    f,
                    "音高编号 {midi_pitch} 超出合法范围（须在 0 至 127 之间）"
                )
            }
            Self::AccidentalAlterOutOfRange { alter } => {
                write!(
                    f,
                    "升降号偏移 {alter} 超出合法范围（仅支持重降 -2 至重升 +2）"
                )
            }
            Self::OctaveOutOfRange { octave } => {
                write!(f, "八度编号 {octave} 超出合法范围（须在 -1 至 9 之间）")
            }
            Self::TransposedPitchOutOfRange {
                instrument,
                input_midi,
                output_midi,
            } => {
                write!(
                    f,
                    "乐器“{}”移调后音高越界：输入音高 {input_midi} 映射为 {output_midi}（须在 0 至 127 之间）",
                    instrument.name_zh()
                )
            }
            Self::EmptyPitchSequence => {
                write!(f, "音高序列为空，无法推荐最优谱号")
            }
            Self::UnsupportedPercussionConversion => {
                write!(f, "打击乐谱号不参与有音高谱面互转")
            }
        }
    }
}

impl Error for ScoreKeyClefError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }
}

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
    pub const ALL: [Self; 7] = [
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::A,
        Self::B,
    ];

    pub const fn index(self) -> usize {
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

    pub const fn semitone(self) -> i16 {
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

    pub const fn symbol(self) -> &'static str {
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
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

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

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, ScoreKeyClefError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(ScoreKeyClefError::KeyFifthsOutOfRange {
                raw_fifths: i16::from(fifths),
            });
        }
        Ok(Self { fifths, mode })
    }

    pub fn implied_alter(self, letter: DiatonicLetter) -> i8 {
        if self.fifths > 0 {
            let count = usize::from(self.fifths.unsigned_abs()).min(7);
            for sharp_letter in &SHARP_ORDER[..count] {
                if *sharp_letter == letter {
                    return 1;
                }
            }
            0
        } else if self.fifths < 0 {
            let count = usize::from(self.fifths.unsigned_abs()).min(7);
            for flat_letter in &FLAT_ORDER[..count] {
                if *flat_letter == letter {
                    return -1;
                }
            }
            0
        } else {
            0
        }
    }

    pub fn name_zh(self) -> &'static str {
        match (self.fifths, self.mode) {
            (-7, KeyMode::Major) => "降 C 大调",
            (-6, KeyMode::Major) => "降 G 大调",
            (-5, KeyMode::Major) => "降 D 大调",
            (-4, KeyMode::Major) => "降 A 大调",
            (-3, KeyMode::Major) => "降 E 大调",
            (-2, KeyMode::Major) => "降 B 大调",
            (-1, KeyMode::Major) => "F 大调",
            (0, KeyMode::Major) => "C 大调",
            (1, KeyMode::Major) => "G 大调",
            (2, KeyMode::Major) => "D 大调",
            (3, KeyMode::Major) => "A 大调",
            (4, KeyMode::Major) => "E 大调",
            (5, KeyMode::Major) => "B 大调",
            (6, KeyMode::Major) => "升 F 大调",
            (7, KeyMode::Major) => "升 C 大调",
            (-7, KeyMode::Minor) => "降 a 小调",
            (-6, KeyMode::Minor) => "降 e 小调",
            (-5, KeyMode::Minor) => "降 b 小调",
            (-4, KeyMode::Minor) => "f 小调",
            (-3, KeyMode::Minor) => "c 小调",
            (-2, KeyMode::Minor) => "g 小调",
            (-1, KeyMode::Minor) => "d 小调",
            (0, KeyMode::Minor) => "a 小调",
            (1, KeyMode::Minor) => "e 小调",
            (2, KeyMode::Minor) => "b 小调",
            (3, KeyMode::Minor) => "升 f 小调",
            (4, KeyMode::Minor) => "升 c 小调",
            (5, KeyMode::Minor) => "升 g 小调",
            (6, KeyMode::Minor) => "升 d 小调",
            (7, KeyMode::Minor) => "升 a 小调",
            _ => "未知调号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyNormalizationPolicy {
    StrictClamp,
    EnharmonicWrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClampedKeyResult {
    pub raw_fifths: i16,
    pub key: KeySignature,
    pub was_adjusted: bool,
    pub enharmonic_shift_cycles: i8,
    pub policy: KeyNormalizationPolicy,
}

pub fn clamp_fifths_to_circle(raw_fifths: i16, mode: KeyMode) -> ClampedKeyResult {
    let min_v = i16::from(MIN_KEY_FIFTHS);
    let max_v = i16::from(MAX_KEY_FIFTHS);
    let clamped = raw_fifths.clamp(min_v, max_v) as i8;
    ClampedKeyResult {
        raw_fifths,
        key: KeySignature {
            fifths: clamped,
            mode,
        },
        was_adjusted: clamped as i16 != raw_fifths,
        enharmonic_shift_cycles: 0,
        policy: KeyNormalizationPolicy::StrictClamp,
    }
}

pub fn normalize_enharmonic_fifths(raw_fifths: i16, mode: KeyMode) -> ClampedKeyResult {
    let mut fifths = raw_fifths;
    let mut cycles: i8 = 0;
    while fifths > i16::from(MAX_KEY_FIFTHS) {
        fifths -= 12;
        cycles = cycles.saturating_sub(1);
    }
    while fifths < i16::from(MIN_KEY_FIFTHS) {
        fifths += 12;
        cycles = cycles.saturating_add(1);
    }
    if fifths == 7 {
        fifths = -5;
        cycles = cycles.saturating_sub(1);
    } else if fifths == -7 {
        fifths = 5;
        cycles = cycles.saturating_add(1);
    }
    ClampedKeyResult {
        raw_fifths,
        key: KeySignature {
            fifths: fifths as i8,
            mode,
        },
        was_adjusted: fifths != raw_fifths,
        enharmonic_shift_cycles: cycles,
        policy: KeyNormalizationPolicy::EnharmonicWrap,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    TrebleOctaveUp,
    TrebleOctaveDown,
    BassOctaveDown,
    Percussion,
}

impl ClefKind {
    pub const fn middle_line_diatonic_step(self) -> i16 {
        match self {
            Self::Treble => 34,
            Self::Bass => 22,
            Self::Alto => 28,
            Self::Tenor => 26,
            Self::TrebleOctaveUp => 41,
            Self::TrebleOctaveDown => 27,
            Self::BassOctaveDown => 15,
            Self::Percussion => 34,
        }
    }

    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::TrebleOctaveUp => "高八度高音谱号",
            Self::TrebleOctaveDown => "低八度高音谱号",
            Self::BassOctaveDown => "低八度低音谱号",
            Self::Percussion => "打击乐谱号",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Treble => "treble",
            Self::Bass => "bass",
            Self::Alto => "alto",
            Self::Tenor => "tenor",
            Self::TrebleOctaveUp => "treble_8va",
            Self::TrebleOctaveDown => "treble_8vb",
            Self::BassOctaveDown => "bass_8vb",
            Self::Percussion => "percussion",
        }
    }

    pub const fn is_pitched(self) -> bool {
        !matches!(self, Self::Percussion)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentFamily {
    ConcertWoodwind,
    ConcertString,
    BbWind,
    EbWind,
    FWind,
    AWind,
}

impl InstrumentFamily {
    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::ConcertWoodwind => "实音木管",
            Self::ConcertString => "弦乐",
            Self::BbWind => "降 B 调管乐",
            Self::EbWind => "降 E 调管乐",
            Self::FWind => "F 调管乐",
            Self::AWind => "A 调管乐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentTransposition {
    ConcertC,
    Flute,
    Piccolo,
    Oboe,
    Violin,
    Viola,
    Cello,
    DoubleBass,
    Bassoon,
    BbSoprano,
    BbTenor,
    EbSopranino,
    EbAlto,
    EbBaritone,
    FHorn,
    AClarinet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranspositionRule {
    pub instrument: InstrumentTransposition,
    pub family: InstrumentFamily,
    pub written_minus_sounding_semitones: i8,
    pub key_fifths_delta: i8,
    pub default_clef: ClefKind,
    pub alternate_clef: Option<ClefKind>,
}

impl InstrumentTransposition {
    pub const ALL: [Self; 16] = [
        Self::ConcertC,
        Self::Flute,
        Self::Piccolo,
        Self::Oboe,
        Self::Violin,
        Self::Viola,
        Self::Cello,
        Self::DoubleBass,
        Self::Bassoon,
        Self::BbSoprano,
        Self::BbTenor,
        Self::EbSopranino,
        Self::EbAlto,
        Self::EbBaritone,
        Self::FHorn,
        Self::AClarinet,
    ];

    pub const fn rule(self) -> TranspositionRule {
        match self {
            Self::ConcertC => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertWoodwind,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                alternate_clef: Some(ClefKind::Bass),
            },
            Self::Flute => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertWoodwind,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
            Self::Piccolo => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertWoodwind,
                written_minus_sounding_semitones: -12,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                alternate_clef: Some(ClefKind::TrebleOctaveUp),
            },
            Self::Oboe => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertWoodwind,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
            Self::Violin => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertString,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
            Self::Viola => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertString,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Alto,
                alternate_clef: Some(ClefKind::Treble),
            },
            Self::Cello => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertString,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Bass,
                alternate_clef: Some(ClefKind::Tenor),
            },
            Self::DoubleBass => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertString,
                written_minus_sounding_semitones: 12,
                key_fifths_delta: 0,
                default_clef: ClefKind::Bass,
                alternate_clef: Some(ClefKind::Tenor),
            },
            Self::Bassoon => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::ConcertWoodwind,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Bass,
                alternate_clef: Some(ClefKind::Tenor),
            },
            Self::BbSoprano => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::BbWind,
                written_minus_sounding_semitones: 2,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
            Self::BbTenor => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::BbWind,
                written_minus_sounding_semitones: 14,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                alternate_clef: Some(ClefKind::TrebleOctaveDown),
            },
            Self::EbSopranino => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::EbWind,
                written_minus_sounding_semitones: -3,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
            Self::EbAlto => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::EbWind,
                written_minus_sounding_semitones: 9,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
            Self::EbBaritone => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::EbWind,
                written_minus_sounding_semitones: 21,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                alternate_clef: Some(ClefKind::Bass),
            },
            Self::FHorn => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::FWind,
                written_minus_sounding_semitones: 7,
                key_fifths_delta: 1,
                default_clef: ClefKind::Treble,
                alternate_clef: Some(ClefKind::Bass),
            },
            Self::AClarinet => TranspositionRule {
                instrument: self,
                family: InstrumentFamily::AWind,
                written_minus_sounding_semitones: 3,
                key_fifths_delta: -3,
                default_clef: ClefKind::Treble,
                alternate_clef: None,
            },
        }
    }

    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::ConcertC => "实音 C 调",
            Self::Flute => "长笛",
            Self::Piccolo => "短笛",
            Self::Oboe => "双簧管",
            Self::Violin => "小提琴",
            Self::Viola => "中提琴",
            Self::Cello => "大提琴",
            Self::DoubleBass => "低音提琴",
            Self::Bassoon => "大管",
            Self::BbSoprano => "降 B 调高音管乐",
            Self::BbTenor => "降 B 调次中音管乐",
            Self::EbSopranino => "降 E 调超高音管乐",
            Self::EbAlto => "降 E 调中音管乐",
            Self::EbBaritone => "降 E 调上低音管乐",
            Self::FHorn => "F 调圆号",
            Self::AClarinet => "A 调单簧管",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::ConcertC => "concert_c",
            Self::Flute => "flute",
            Self::Piccolo => "piccolo",
            Self::Oboe => "oboe",
            Self::Violin => "violin",
            Self::Viola => "viola",
            Self::Cello => "cello",
            Self::DoubleBass => "double_bass",
            Self::Bassoon => "bassoon",
            Self::BbSoprano => "bb_soprano",
            Self::BbTenor => "bb_tenor",
            Self::EbSopranino => "eb_sopranino",
            Self::EbAlto => "eb_alto",
            Self::EbBaritone => "eb_baritone",
            Self::FHorn => "f_horn",
            Self::AClarinet => "a_clarinet",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: DiatonicLetter,
    pub alter: i8,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(letter: DiatonicLetter, alter: i8, octave: i8) -> Result<Self, ScoreKeyClefError> {
        if !(MIN_ACCIDENTAL_ALTER..=MAX_ACCIDENTAL_ALTER).contains(&alter) {
            return Err(ScoreKeyClefError::AccidentalAlterOutOfRange { alter });
        }
        if !(-1..=9).contains(&octave) {
            return Err(ScoreKeyClefError::OctaveOutOfRange { octave });
        }
        let pitch = Self {
            letter,
            alter,
            octave,
        };
        let _ = pitch.to_midi()?;
        Ok(pitch)
    }

    pub fn to_midi(self) -> Result<u8, ScoreKeyClefError> {
        if !(MIN_ACCIDENTAL_ALTER..=MAX_ACCIDENTAL_ALTER).contains(&self.alter) {
            return Err(ScoreKeyClefError::AccidentalAlterOutOfRange { alter: self.alter });
        }
        let midi =
            (i16::from(self.octave) + 1) * 12 + self.letter.semitone() + i16::from(self.alter);
        if !(i16::from(MIN_MIDI_PITCH)..=i16::from(MAX_MIDI_PITCH)).contains(&midi) {
            return Err(ScoreKeyClefError::MidiPitchOutOfRange { midi_pitch: midi });
        }
        Ok(midi as u8)
    }

    pub const fn diatonic_step(self) -> i16 {
        (self.octave as i16) * 7 + (self.letter.index() as i16)
    }

    pub fn format_label(self) -> String {
        let acc = match self.alter {
            -2 => "bb",
            -1 => "b",
            0 => "",
            1 => "#",
            2 => "##",
            _ => "?",
        };
        format!("{}{acc}{}", self.letter.symbol(), self.octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaffPlacement {
    pub clef: ClefKind,
    pub pitch: SpelledPitch,
    pub staff_position: i16,
    pub ledger_lines: u16,
}

pub fn place_pitch_on_clef(
    pitch: SpelledPitch,
    clef: ClefKind,
) -> Result<StaffPlacement, ScoreKeyClefError> {
    if !clef.is_pitched() {
        return Err(ScoreKeyClefError::UnsupportedPercussionConversion);
    }
    let _ = pitch.to_midi()?;
    let staff_position = pitch.diatonic_step() - clef.middle_line_diatonic_step();
    let abs_pos = staff_position.unsigned_abs();
    let ledger_lines = if abs_pos > 4 { (abs_pos - 4) / 2 } else { 0 };
    Ok(StaffPlacement {
        clef,
        pitch,
        staff_position,
        ledger_lines,
    })
}

pub fn convert_pitch_clef(
    placement: StaffPlacement,
    target_clef: ClefKind,
) -> Result<StaffPlacement, ScoreKeyClefError> {
    if !placement.clef.is_pitched() || !target_clef.is_pitched() {
        return Err(ScoreKeyClefError::UnsupportedPercussionConversion);
    }
    place_pitch_on_clef(placement.pitch, target_clef)
}

pub fn recommend_clef_for_pitches(
    pitches: &[SpelledPitch],
    candidates: &[ClefKind],
) -> Result<ClefKind, ScoreKeyClefError> {
    if pitches.is_empty() {
        return Err(ScoreKeyClefError::EmptyPitchSequence);
    }
    let mut best_clef: Option<ClefKind> = None;
    let mut best_cost: u64 = u64::MAX;
    for clef in candidates {
        if !clef.is_pitched() {
            continue;
        }
        let mut total_ledger: u64 = 0;
        let mut total_dist: u64 = 0;
        for pitch in pitches {
            let placed = place_pitch_on_clef(*pitch, *clef)?;
            total_ledger = total_ledger.saturating_add(u64::from(placed.ledger_lines));
            total_dist = total_dist.saturating_add(u64::from(placed.staff_position.unsigned_abs()));
        }
        let score = total_ledger.saturating_mul(100).saturating_add(total_dist);
        if score < best_cost {
            best_cost = score;
            best_clef = Some(*clef);
        }
    }
    best_clef.ok_or(ScoreKeyClefError::UnsupportedPercussionConversion)
}

pub fn sounding_to_written_midi(
    sounding_midi: u8,
    instrument: InstrumentTransposition,
) -> Result<u8, ScoreKeyClefError> {
    if sounding_midi > MAX_MIDI_PITCH {
        return Err(ScoreKeyClefError::MidiPitchOutOfRange {
            midi_pitch: i16::from(sounding_midi),
        });
    }
    let rule = instrument.rule();
    let written = i16::from(sounding_midi) + i16::from(rule.written_minus_sounding_semitones);
    if !(i16::from(MIN_MIDI_PITCH)..=i16::from(MAX_MIDI_PITCH)).contains(&written) {
        return Err(ScoreKeyClefError::TransposedPitchOutOfRange {
            instrument,
            input_midi: sounding_midi,
            output_midi: written,
        });
    }
    Ok(written as u8)
}

pub fn written_to_sounding_midi(
    written_midi: u8,
    instrument: InstrumentTransposition,
) -> Result<u8, ScoreKeyClefError> {
    if written_midi > MAX_MIDI_PITCH {
        return Err(ScoreKeyClefError::MidiPitchOutOfRange {
            midi_pitch: i16::from(written_midi),
        });
    }
    let rule = instrument.rule();
    let sounding = i16::from(written_midi) - i16::from(rule.written_minus_sounding_semitones);
    if !(i16::from(MIN_MIDI_PITCH)..=i16::from(MAX_MIDI_PITCH)).contains(&sounding) {
        return Err(ScoreKeyClefError::TransposedPitchOutOfRange {
            instrument,
            input_midi: written_midi,
            output_midi: sounding,
        });
    }
    Ok(sounding as u8)
}

pub fn sounding_to_written_key(
    sounding_key: KeySignature,
    instrument: InstrumentTransposition,
    policy: KeyNormalizationPolicy,
) -> Result<ClampedKeyResult, ScoreKeyClefError> {
    let _ = KeySignature::new(sounding_key.fifths, sounding_key.mode)?;
    let raw = i16::from(sounding_key.fifths) + i16::from(instrument.rule().key_fifths_delta);
    Ok(match policy {
        KeyNormalizationPolicy::StrictClamp => clamp_fifths_to_circle(raw, sounding_key.mode),
        KeyNormalizationPolicy::EnharmonicWrap => {
            normalize_enharmonic_fifths(raw, sounding_key.mode)
        }
    })
}

pub fn written_to_sounding_key(
    written_key: KeySignature,
    instrument: InstrumentTransposition,
    policy: KeyNormalizationPolicy,
) -> Result<ClampedKeyResult, ScoreKeyClefError> {
    let _ = KeySignature::new(written_key.fifths, written_key.mode)?;
    let raw = i16::from(written_key.fifths) - i16::from(instrument.rule().key_fifths_delta);
    Ok(match policy {
        KeyNormalizationPolicy::StrictClamp => clamp_fifths_to_circle(raw, written_key.mode),
        KeyNormalizationPolicy::EnharmonicWrap => {
            normalize_enharmonic_fifths(raw, written_key.mode)
        }
    })
}

pub fn accidental_spelling_cost(pitch: SpelledPitch, key: KeySignature) -> u8 {
    let key_alter = key.implied_alter(pitch.letter);
    let abs_alter = pitch.alter.unsigned_abs();
    let base_weight: u8 = if pitch.alter == key_alter {
        0
    } else if pitch.alter == 0 {
        2
    } else {
        3
    };
    let double_penalty: u8 = if abs_alter >= 2 { 6 } else { 0 };
    let bias_penalty: u8 = if pitch.alter != key_alter
        && pitch.alter != 0
        && ((key.fifths > 0 && pitch.alter < 0) || (key.fifths < 0 && pitch.alter > 0))
    {
        1
    } else {
        0
    };
    base_weight
        .saturating_add(double_penalty)
        .saturating_add(bias_penalty)
}

pub fn optimal_spelling_for_midi(
    midi_pitch: u8,
    key: KeySignature,
) -> Result<SpelledPitch, ScoreKeyClefError> {
    if midi_pitch > MAX_MIDI_PITCH {
        return Err(ScoreKeyClefError::MidiPitchOutOfRange {
            midi_pitch: i16::from(midi_pitch),
        });
    }
    let _ = KeySignature::new(key.fifths, key.mode)?;
    let target = i16::from(midi_pitch);
    let approx_octave = (target / 12) - 1;
    let mut best: Option<(u8, u8, SpelledPitch)> = None;
    for octave_offset in -1..=1 {
        let octave = approx_octave + octave_offset;
        if !(-1..=9).contains(&octave) {
            continue;
        }
        for letter in DiatonicLetter::ALL {
            let natural_midi = (octave + 1) * 12 + letter.semitone();
            let alter = target - natural_midi;
            if !(i16::from(MIN_ACCIDENTAL_ALTER)..=i16::from(MAX_ACCIDENTAL_ALTER)).contains(&alter)
            {
                continue;
            }
            let candidate = SpelledPitch {
                letter,
                alter: alter as i8,
                octave: octave as i8,
            };
            let cost = accidental_spelling_cost(candidate, key);
            let abs_alter = candidate.alter.unsigned_abs();
            match best {
                None => best = Some((cost, abs_alter, candidate)),
                Some((best_cost, best_abs, _)) => {
                    if (cost, abs_alter) < (best_cost, best_abs) {
                        best = Some((cost, abs_alter, candidate));
                    }
                }
            }
        }
    }
    best.map(|(_, _, pitch)| pitch)
        .ok_or(ScoreKeyClefError::MidiPitchOutOfRange { midi_pitch: target })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnharmonicVerification {
    pub input: SpelledPitch,
    pub suggested: SpelledPitch,
    pub key: KeySignature,
    pub actual_cost: u8,
    pub minimal_cost: u8,
    pub is_minimal: bool,
    pub reason_zh: String,
}

pub fn verify_minimal_enharmonic_spelling(
    pitch: SpelledPitch,
    key: KeySignature,
) -> Result<EnharmonicVerification, ScoreKeyClefError> {
    let midi = pitch.to_midi()?;
    let suggested = optimal_spelling_for_midi(midi, key)?;
    let actual_cost = accidental_spelling_cost(pitch, key);
    let minimal_cost = accidental_spelling_cost(suggested, key);
    let is_minimal = actual_cost <= minimal_cost;
    let reason_zh = if is_minimal {
        format!(
            "当前拼写 {} 在 {} 下已满足最小升降号要求",
            pitch.format_label(),
            key.name_zh()
        )
    } else {
        format!(
            "当前拼写 {} 在 {} 下并非最简（建议改写为 {}）",
            pitch.format_label(),
            key.name_zh(),
            suggested.format_label()
        )
    };
    Ok(EnharmonicVerification {
        input: pitch,
        suggested,
        key,
        actual_cost,
        minimal_cost,
        is_minimal,
        reason_zh,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransposedKeyClefSpec {
    pub instrument: InstrumentTransposition,
    pub sounding_key: KeySignature,
    pub written_key: ClampedKeyResult,
    pub default_clef: ClefKind,
    pub notes: Vec<EnharmonicVerification>,
    pub audit_hash_u64: u64,
    pub audit_hash_hex: String,
}

pub fn fnv1a_hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn compute_spec_audit_hash(
    instrument: InstrumentTransposition,
    sounding_key: KeySignature,
    written_key: ClampedKeyResult,
    default_clef: ClefKind,
    notes: &[EnharmonicVerification],
) -> (u64, String) {
    let mut canonical_fields: BTreeMap<String, String> = BTreeMap::new();
    let _ = canonical_fields.insert(String::from("instrument"), String::from(instrument.code()));
    let _ = canonical_fields.insert(
        String::from("sounding_key"),
        format!("{}:{}", sounding_key.fifths, sounding_key.mode.code()),
    );
    let _ = canonical_fields.insert(
        String::from("written_key"),
        format!(
            "{}:{}:adjusted={}:cycles={}",
            written_key.key.fifths,
            written_key.key.mode.code(),
            written_key.was_adjusted,
            written_key.enharmonic_shift_cycles
        ),
    );
    let _ = canonical_fields.insert(String::from("clef"), String::from(default_clef.code()));
    let note_tokens: Vec<String> = notes
        .iter()
        .map(|entry| {
            format!(
                "{}->{}:min={}",
                entry.input.format_label(),
                entry.suggested.format_label(),
                entry.is_minimal
            )
        })
        .collect();
    let _ = canonical_fields.insert(String::from("notes"), note_tokens.join(","));

    let mut payload = String::new();
    for (key, value) in canonical_fields {
        payload.push_str(&key);
        payload.push('=');
        payload.push_str(&value);
        payload.push('\n');
    }
    let hash = fnv1a_hash_bytes(payload.as_bytes());
    (hash, format!("{hash:016x}"))
}

pub fn build_transposed_part_spec(
    instrument: InstrumentTransposition,
    sounding_key: KeySignature,
    sounding_midis: &[u8],
    policy: KeyNormalizationPolicy,
) -> Result<TransposedKeyClefSpec, ScoreKeyClefError> {
    let written_key = sounding_to_written_key(sounding_key, instrument, policy)?;
    let rule = instrument.rule();
    let mut notes = Vec::with_capacity(sounding_midis.len());
    let mut written_pitches = Vec::with_capacity(sounding_midis.len());
    for sounding_midi in sounding_midis {
        let written_midi = sounding_to_written_midi(*sounding_midi, instrument)?;
        let written_pitch = optimal_spelling_for_midi(written_midi, written_key.key)?;
        written_pitches.push(written_pitch);
        notes.push(verify_minimal_enharmonic_spelling(
            written_pitch,
            written_key.key,
        )?);
    }
    let default_clef = if let Some(alt_clef) = rule.alternate_clef {
        if written_pitches.is_empty() {
            rule.default_clef
        } else {
            recommend_clef_for_pitches(&written_pitches, &[rule.default_clef, alt_clef])?
        }
    } else {
        rule.default_clef
    };
    let (audit_hash_u64, audit_hash_hex) =
        compute_spec_audit_hash(instrument, sounding_key, written_key, default_clef, &notes);
    Ok(TransposedKeyClefSpec {
        instrument,
        sounding_key,
        written_key,
        default_clef,
        notes,
        audit_hash_u64,
        audit_hash_hex,
    })
}

#[cfg(test)]
mod tests;
