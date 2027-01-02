use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl ClefKind {
    pub fn all() -> [ClefKind; 4] {
        [
            ClefKind::Treble,
            ClefKind::Bass,
            ClefKind::Alto,
            ClefKind::Tenor,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            ClefKind::Treble => "treble",
            ClefKind::Bass => "bass",
            ClefKind::Alto => "alto",
            ClefKind::Tenor => "tenor",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            ClefKind::Treble => "高音谱号",
            ClefKind::Bass => "低音谱号",
            ClefKind::Alto => "中音谱号",
            ClefKind::Tenor => "次中音谱号",
        }
    }

    pub fn anchor_line(self) -> u8 {
        match self {
            ClefKind::Treble => 2,
            ClefKind::Bass => 4,
            ClefKind::Alto => 3,
            ClefKind::Tenor => 4,
        }
    }

    pub fn anchor_diatonic_step(self) -> i32 {
        match self {
            ClefKind::Treble => 32,
            ClefKind::Bass => 24,
            ClefKind::Alto => 28,
            ClefKind::Tenor => 28,
        }
    }

    pub fn bottom_line_diatonic_step(self) -> i32 {
        match self {
            ClefKind::Treble => 30,
            ClefKind::Bass => 18,
            ClefKind::Alto => 24,
            ClefKind::Tenor => 22,
        }
    }

    pub fn middle_line_midi(self) -> i16 {
        match self {
            ClefKind::Treble => 71,
            ClefKind::Bass => 50,
            ClefKind::Alto => 60,
            ClefKind::Tenor => 57,
        }
    }

    pub fn staff_position(self, diatonic_step: i32) -> i32 {
        diatonic_step - self.bottom_line_diatonic_step()
    }

    pub fn ledger_line_count(self, diatonic_step: i32) -> u8 {
        let pos = self.staff_position(diatonic_step);
        if pos < 0 {
            let below = (-pos) / 2;
            u8::try_from(below).unwrap_or(u8::MAX)
        } else if pos > 8 {
            let above = (pos - 8) / 2;
            u8::try_from(above).unwrap_or(u8::MAX)
        } else {
            0
        }
    }

    pub fn anchor_distance(self, diatonic_step: i32) -> i32 {
        (diatonic_step - self.anchor_diatonic_step()).abs()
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
    pub fn index(self) -> i32 {
        match self {
            DiatonicLetter::C => 0,
            DiatonicLetter::D => 1,
            DiatonicLetter::E => 2,
            DiatonicLetter::F => 3,
            DiatonicLetter::G => 4,
            DiatonicLetter::A => 5,
            DiatonicLetter::B => 6,
        }
    }

    pub fn semitone(self) -> i16 {
        match self {
            DiatonicLetter::C => 0,
            DiatonicLetter::D => 2,
            DiatonicLetter::E => 4,
            DiatonicLetter::F => 5,
            DiatonicLetter::G => 7,
            DiatonicLetter::A => 9,
            DiatonicLetter::B => 11,
        }
    }

    pub fn from_index(index: i32) -> Result<Self, SpecError> {
        match index {
            0 => Ok(DiatonicLetter::C),
            1 => Ok(DiatonicLetter::D),
            2 => Ok(DiatonicLetter::E),
            3 => Ok(DiatonicLetter::F),
            4 => Ok(DiatonicLetter::G),
            5 => Ok(DiatonicLetter::A),
            6 => Ok(DiatonicLetter::B),
            _ => Err(SpecError::InvalidDiatonicIndex { index }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DiatonicLetter::C => "C",
            DiatonicLetter::D => "D",
            DiatonicLetter::E => "E",
            DiatonicLetter::F => "F",
            DiatonicLetter::G => "G",
            DiatonicLetter::A => "A",
            DiatonicLetter::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrittenPitch {
    pub letter: DiatonicLetter,
    pub accidental: i8,
    pub octave: i8,
}

impl WrittenPitch {
    pub fn new(letter: DiatonicLetter, accidental: i8, octave: i8) -> Self {
        Self {
            letter,
            accidental,
            octave,
        }
    }

    pub fn diatonic_step(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.index()
    }

    pub fn from_step_and_midi(step: i32, midi: i16) -> Result<Self, SpecError> {
        let octave_i32 = step.div_euclid(7);
        let letter_idx = step.rem_euclid(7);
        let octave = i8::try_from(octave_i32).map_err(|_| SpecError::InvalidOctave {
            octave: if octave_i32 < 0 { i8::MIN } else { i8::MAX },
        })?;
        let letter = DiatonicLetter::from_index(letter_idx)?;
        let natural_midi = (i16::from(octave) + 1) * 12 + letter.semitone();
        let diff = midi - natural_midi;
        let accidental = i8::try_from(diff).map_err(|_| SpecError::InvalidAccidental {
            accidental: if diff < 0 { i8::MIN } else { i8::MAX },
            max_allowed: 2,
        })?;
        Ok(Self {
            letter,
            accidental,
            octave,
        })
    }

    pub fn to_midi(self, policy: &ValidationPolicy) -> Result<i16, SpecError> {
        if self.accidental.unsigned_abs() > policy.max_abs_accidental.unsigned_abs() {
            return Err(SpecError::InvalidAccidental {
                accidental: self.accidental,
                max_allowed: policy.max_abs_accidental,
            });
        }
        if !(-1..=9).contains(&self.octave) {
            return Err(SpecError::InvalidOctave {
                octave: self.octave,
            });
        }
        let midi =
            (i16::from(self.octave) + 1) * 12 + self.letter.semitone() + i16::from(self.accidental);
        if midi < policy.min_midi || midi > policy.max_midi {
            return Err(SpecError::MidiOutOfRange {
                label: "记谱音高",
                midi,
                min: policy.min_midi,
                max: policy.max_midi,
            });
        }
        Ok(midi)
    }

    pub fn display_name(self) -> String {
        let acc = match self.accidental {
            -2 => "bb",
            -1 => "b",
            0 => "",
            1 => "#",
            2 => "##",
            _ => "?",
        };
        format!("{}{}{}", self.letter.label(), acc, self.octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransposingKey {
    ConcertC,
    BbMajorSecond,
    BbMajorNinth,
    EbMajorSixth,
    EbMinorThirdUp,
    FPerfectFifth,
}

impl TransposingKey {
    pub fn all() -> [TransposingKey; 6] {
        [
            TransposingKey::ConcertC,
            TransposingKey::BbMajorSecond,
            TransposingKey::BbMajorNinth,
            TransposingKey::EbMajorSixth,
            TransposingKey::EbMinorThirdUp,
            TransposingKey::FPerfectFifth,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            TransposingKey::ConcertC => "C",
            TransposingKey::BbMajorSecond => "Bb_M2",
            TransposingKey::BbMajorNinth => "Bb_M9",
            TransposingKey::EbMajorSixth => "Eb_M6",
            TransposingKey::EbMinorThirdUp => "Eb_m3_up",
            TransposingKey::FPerfectFifth => "F_P5",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            TransposingKey::ConcertC => "C调实音",
            TransposingKey::BbMajorSecond => "降B调（低大二度）",
            TransposingKey::BbMajorNinth => "降B调（低大九度）",
            TransposingKey::EbMajorSixth => "降E调（低大六度）",
            TransposingKey::EbMinorThirdUp => "降E调（高小三度）",
            TransposingKey::FPerfectFifth => "F调（低纯五度）",
        }
    }

    pub fn semitone_offset(self) -> i16 {
        match self {
            TransposingKey::ConcertC => 0,
            TransposingKey::BbMajorSecond => -2,
            TransposingKey::BbMajorNinth => -14,
            TransposingKey::EbMajorSixth => -9,
            TransposingKey::EbMinorThirdUp => 3,
            TransposingKey::FPerfectFifth => -7,
        }
    }

    pub fn diatonic_step_offset(self) -> i32 {
        match self {
            TransposingKey::ConcertC => 0,
            TransposingKey::BbMajorSecond => -1,
            TransposingKey::BbMajorNinth => -8,
            TransposingKey::EbMajorSixth => -5,
            TransposingKey::EbMinorThirdUp => 2,
            TransposingKey::FPerfectFifth => -4,
        }
    }

    pub fn default_clef(self) -> ClefKind {
        match self {
            TransposingKey::ConcertC
            | TransposingKey::BbMajorSecond
            | TransposingKey::BbMajorNinth
            | TransposingKey::EbMajorSixth
            | TransposingKey::EbMinorThirdUp
            | TransposingKey::FPerfectFifth => ClefKind::Treble,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentProfile {
    pub id: String,
    pub label_zh: String,
    pub clef: ClefKind,
    pub key: TransposingKey,
    pub written_min_midi: i16,
    pub written_max_midi: i16,
    pub concert_min_midi: i16,
    pub concert_max_midi: i16,
}

impl InstrumentProfile {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.written_min_midi > self.written_max_midi {
            return Err(SpecError::InvalidRangeBounds {
                min: self.written_min_midi,
                max: self.written_max_midi,
            });
        }
        if self.concert_min_midi > self.concert_max_midi {
            return Err(SpecError::InvalidRangeBounds {
                min: self.concert_min_midi,
                max: self.concert_max_midi,
            });
        }
        Ok(())
    }
}

pub fn default_instrument_profiles() -> BTreeMap<String, InstrumentProfile> {
    let entries = [
        InstrumentProfile {
            id: String::from("flute_c"),
            label_zh: String::from("长笛（C调）"),
            clef: ClefKind::Treble,
            key: TransposingKey::ConcertC,
            written_min_midi: 60,
            written_max_midi: 96,
            concert_min_midi: 60,
            concert_max_midi: 96,
        },
        InstrumentProfile {
            id: String::from("cello_bass"),
            label_zh: String::from("大提琴（低音谱号）"),
            clef: ClefKind::Bass,
            key: TransposingKey::ConcertC,
            written_min_midi: 36,
            written_max_midi: 76,
            concert_min_midi: 36,
            concert_max_midi: 76,
        },
        InstrumentProfile {
            id: String::from("viola_alto"),
            label_zh: String::from("中提琴（中音谱号）"),
            clef: ClefKind::Alto,
            key: TransposingKey::ConcertC,
            written_min_midi: 48,
            written_max_midi: 84,
            concert_min_midi: 48,
            concert_max_midi: 84,
        },
        InstrumentProfile {
            id: String::from("trombone_tenor"),
            label_zh: String::from("长号（次中音谱号）"),
            clef: ClefKind::Tenor,
            key: TransposingKey::ConcertC,
            written_min_midi: 40,
            written_max_midi: 72,
            concert_min_midi: 40,
            concert_max_midi: 72,
        },
        InstrumentProfile {
            id: String::from("clarinet_bb"),
            label_zh: String::from("降B调单簧管"),
            clef: ClefKind::Treble,
            key: TransposingKey::BbMajorSecond,
            written_min_midi: 52,
            written_max_midi: 94,
            concert_min_midi: 50,
            concert_max_midi: 92,
        },
        InstrumentProfile {
            id: String::from("trumpet_bb"),
            label_zh: String::from("降B调小号"),
            clef: ClefKind::Treble,
            key: TransposingKey::BbMajorSecond,
            written_min_midi: 54,
            written_max_midi: 86,
            concert_min_midi: 52,
            concert_max_midi: 84,
        },
        InstrumentProfile {
            id: String::from("tenor_sax_bb"),
            label_zh: String::from("降B调次中音萨克斯"),
            clef: ClefKind::Treble,
            key: TransposingKey::BbMajorNinth,
            written_min_midi: 58,
            written_max_midi: 90,
            concert_min_midi: 44,
            concert_max_midi: 76,
        },
        InstrumentProfile {
            id: String::from("alto_sax_eb"),
            label_zh: String::from("降E调中音萨克斯"),
            clef: ClefKind::Treble,
            key: TransposingKey::EbMajorSixth,
            written_min_midi: 58,
            written_max_midi: 90,
            concert_min_midi: 49,
            concert_max_midi: 81,
        },
        InstrumentProfile {
            id: String::from("clarinet_eb"),
            label_zh: String::from("降E调高音单簧管"),
            clef: ClefKind::Treble,
            key: TransposingKey::EbMinorThirdUp,
            written_min_midi: 52,
            written_max_midi: 91,
            concert_min_midi: 55,
            concert_max_midi: 94,
        },
        InstrumentProfile {
            id: String::from("horn_f"),
            label_zh: String::from("F调圆号"),
            clef: ClefKind::Treble,
            key: TransposingKey::FPerfectFifth,
            written_min_midi: 48,
            written_max_midi: 84,
            concert_min_midi: 41,
            concert_max_midi: 77,
        },
    ];
    let mut map = BTreeMap::new();
    for item in entries {
        map.insert(item.id.clone(), item);
    }
    map
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub min_midi: i16,
    pub max_midi: i16,
    pub max_abs_accidental: i8,
    pub max_ledger_lines: u8,
    pub enforce_instrument_range: bool,
    pub strict_clef_match: bool,
    pub strict_key_match: bool,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            min_midi: 0,
            max_midi: 127,
            max_abs_accidental: 2,
            max_ledger_lines: 6,
            enforce_instrument_range: true,
            strict_clef_match: true,
            strict_key_match: true,
        }
    }
}

impl ValidationPolicy {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.min_midi < 0 || self.max_midi > 127 || self.min_midi > self.max_midi {
            return Err(SpecError::InvalidPolicy {
                message: format!(
                    "MIDI 范围策略非法：min={} max={}",
                    self.min_midi, self.max_midi
                ),
            });
        }
        if self.max_abs_accidental < 0 || self.max_abs_accidental > 2 {
            return Err(SpecError::InvalidPolicy {
                message: format!("变音记号上限非法：{}", self.max_abs_accidental),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionRequest {
    pub instrument_id: String,
    pub clef: ClefKind,
    pub key: TransposingKey,
    pub written: WrittenPitch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionResult {
    pub instrument_id: String,
    pub written_midi: i16,
    pub concert: WrittenPitch,
    pub concert_midi: i16,
    pub staff_position: i32,
    pub ledger_lines: u8,
    pub clef_anchor_distance: i32,
    pub in_instrument_range: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchReport {
    pub results: Vec<ConversionResult>,
    pub clef_counts: BTreeMap<ClefKind, usize>,
    pub key_counts: BTreeMap<TransposingKey, usize>,
    pub min_concert_midi: i16,
    pub max_concert_midi: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidDiatonicIndex {
        index: i32,
    },
    InvalidAccidental {
        accidental: i8,
        max_allowed: i8,
    },
    InvalidOctave {
        octave: i8,
    },
    MidiOutOfRange {
        label: &'static str,
        midi: i16,
        min: i16,
        max: i16,
    },
    ExcessiveLedgerLines {
        clef: &'static str,
        ledger_lines: u8,
        max_allowed: u8,
    },
    OutOfInstrumentRange {
        instrument_id: String,
        midi: i16,
        min: i16,
        max: i16,
    },
    UnknownInstrument {
        instrument_id: String,
    },
    ClefMismatch {
        instrument_id: String,
        expected: &'static str,
        actual: &'static str,
    },
    TranspositionKeyMismatch {
        instrument_id: String,
        expected: &'static str,
        actual: &'static str,
    },
    RoundTripMismatch {
        written_midi: i16,
        round_trip_midi: i16,
    },
    EmptyBatch,
    EmptyClefCandidateSet,
    InvalidRangeBounds {
        min: i16,
        max: i16,
    },
    InvalidPolicy {
        message: String,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpecError::InvalidDiatonicIndex { index } => {
                write!(f, "音级索引非法：{}（允许范围 0..=6）", index)
            }
            SpecError::InvalidAccidental {
                accidental,
                max_allowed,
            } => write!(
                f,
                "变音记号超出允许范围：{}（最大绝对值 {}）",
                accidental, max_allowed
            ),
            SpecError::InvalidOctave { octave } => {
                write!(f, "八度值超出允许范围：{}（允许范围 -1..=9）", octave)
            }
            SpecError::MidiOutOfRange {
                label,
                midi,
                min,
                max,
            } => write!(
                f,
                "{} MIDI 越界：{}（允许范围 {}..={}）",
                label, midi, min, max
            ),
            SpecError::ExcessiveLedgerLines {
                clef,
                ledger_lines,
                max_allowed,
            } => write!(
                f,
                "{}加线数量过多：{}（上限 {}）",
                clef, ledger_lines, max_allowed
            ),
            SpecError::OutOfInstrumentRange {
                instrument_id,
                midi,
                min,
                max,
            } => write!(
                f,
                "乐器 {} 音域越界：MIDI {}（允许范围 {}..={}）",
                instrument_id, midi, min, max
            ),
            SpecError::UnknownInstrument { instrument_id } => {
                write!(f, "未注册的乐器配置：{}", instrument_id)
            }
            SpecError::ClefMismatch {
                instrument_id,
                expected,
                actual,
            } => write!(
                f,
                "乐器 {} 谱号不匹配：期望 {}，实际 {}",
                instrument_id, expected, actual
            ),
            SpecError::TranspositionKeyMismatch {
                instrument_id,
                expected,
                actual,
            } => write!(
                f,
                "乐器 {} 移调调性不匹配：期望 {}，实际 {}",
                instrument_id, expected, actual
            ),
            SpecError::RoundTripMismatch {
                written_midi,
                round_trip_midi,
            } => write!(
                f,
                "记谱与实音往返换算不一致：原始 MIDI {}，往返 MIDI {}",
                written_midi, round_trip_midi
            ),
            SpecError::EmptyBatch => write!(f, "批量换算请求列表不能为空"),
            SpecError::EmptyClefCandidateSet => write!(f, "候选谱号集合不能为空"),
            SpecError::InvalidRangeBounds { min, max } => {
                write!(f, "音域上下界非法：min={} > max={}", min, max)
            }
            SpecError::InvalidPolicy { message } => write!(f, "校验策略非法：{}", message),
        }
    }
}

impl std::error::Error for SpecError {}

pub fn transpose_written_to_concert(
    written: WrittenPitch,
    key: TransposingKey,
    policy: &ValidationPolicy,
) -> Result<WrittenPitch, SpecError> {
    policy.validate()?;
    let written_midi = written.to_midi(policy)?;
    let concert_midi = written_midi + key.semitone_offset();
    if concert_midi < policy.min_midi || concert_midi > policy.max_midi {
        return Err(SpecError::MidiOutOfRange {
            label: "实音音高",
            midi: concert_midi,
            min: policy.min_midi,
            max: policy.max_midi,
        });
    }
    let concert_step = written.diatonic_step() + key.diatonic_step_offset();
    let concert = WrittenPitch::from_step_and_midi(concert_step, concert_midi)?;
    if concert.accidental.unsigned_abs() > policy.max_abs_accidental.unsigned_abs() {
        return Err(SpecError::InvalidAccidental {
            accidental: concert.accidental,
            max_allowed: policy.max_abs_accidental,
        });
    }
    Ok(concert)
}

pub fn transpose_concert_to_written(
    concert: WrittenPitch,
    key: TransposingKey,
    policy: &ValidationPolicy,
) -> Result<WrittenPitch, SpecError> {
    policy.validate()?;
    let concert_midi = concert.to_midi(policy)?;
    let written_midi = concert_midi - key.semitone_offset();
    if written_midi < policy.min_midi || written_midi > policy.max_midi {
        return Err(SpecError::MidiOutOfRange {
            label: "记谱音高",
            midi: written_midi,
            min: policy.min_midi,
            max: policy.max_midi,
        });
    }
    let written_step = concert.diatonic_step() - key.diatonic_step_offset();
    let written = WrittenPitch::from_step_and_midi(written_step, written_midi)?;
    if written.accidental.unsigned_abs() > policy.max_abs_accidental.unsigned_abs() {
        return Err(SpecError::InvalidAccidental {
            accidental: written.accidental,
            max_allowed: policy.max_abs_accidental,
        });
    }
    Ok(written)
}

pub fn verify_round_trip(
    written: WrittenPitch,
    key: TransposingKey,
    policy: &ValidationPolicy,
) -> Result<(WrittenPitch, WrittenPitch), SpecError> {
    let written_midi = written.to_midi(policy)?;
    let concert = transpose_written_to_concert(written, key, policy)?;
    let round_trip = transpose_concert_to_written(concert, key, policy)?;
    let round_trip_midi = round_trip.to_midi(policy)?;
    if round_trip_midi != written_midi {
        return Err(SpecError::RoundTripMismatch {
            written_midi,
            round_trip_midi,
        });
    }
    Ok((concert, round_trip))
}

pub fn written_to_concert(
    req: &ConversionRequest,
    policy: &ValidationPolicy,
    profiles: &BTreeMap<String, InstrumentProfile>,
) -> Result<ConversionResult, SpecError> {
    policy.validate()?;
    let profile = profiles
        .get(&req.instrument_id)
        .ok_or_else(|| SpecError::UnknownInstrument {
            instrument_id: req.instrument_id.clone(),
        })?;
    profile.validate()?;
    if policy.strict_clef_match && req.clef != profile.clef {
        return Err(SpecError::ClefMismatch {
            instrument_id: req.instrument_id.clone(),
            expected: profile.clef.label_zh(),
            actual: req.clef.label_zh(),
        });
    }
    if policy.strict_key_match && req.key != profile.key {
        return Err(SpecError::TranspositionKeyMismatch {
            instrument_id: req.instrument_id.clone(),
            expected: profile.key.label_zh(),
            actual: req.key.label_zh(),
        });
    }
    let written_midi = req.written.to_midi(policy)?;
    let written_step = req.written.diatonic_step();
    let ledger_lines = req.clef.ledger_line_count(written_step);
    if ledger_lines > policy.max_ledger_lines {
        return Err(SpecError::ExcessiveLedgerLines {
            clef: req.clef.label_zh(),
            ledger_lines,
            max_allowed: policy.max_ledger_lines,
        });
    }
    let concert = transpose_written_to_concert(req.written, req.key, policy)?;
    let concert_midi = concert.to_midi(policy)?;
    let in_written =
        written_midi >= profile.written_min_midi && written_midi <= profile.written_max_midi;
    let in_concert =
        concert_midi >= profile.concert_min_midi && concert_midi <= profile.concert_max_midi;
    let in_instrument_range = in_written && in_concert;
    if policy.enforce_instrument_range && !in_instrument_range {
        if !in_written {
            return Err(SpecError::OutOfInstrumentRange {
                instrument_id: req.instrument_id.clone(),
                midi: written_midi,
                min: profile.written_min_midi,
                max: profile.written_max_midi,
            });
        }
        return Err(SpecError::OutOfInstrumentRange {
            instrument_id: req.instrument_id.clone(),
            midi: concert_midi,
            min: profile.concert_min_midi,
            max: profile.concert_max_midi,
        });
    }
    Ok(ConversionResult {
        instrument_id: req.instrument_id.clone(),
        written_midi,
        concert,
        concert_midi,
        staff_position: req.clef.staff_position(written_step),
        ledger_lines,
        clef_anchor_distance: req.clef.anchor_distance(written_step),
        in_instrument_range,
    })
}

pub fn convert_batch(
    requests: &[ConversionRequest],
    policy: &ValidationPolicy,
    profiles: &BTreeMap<String, InstrumentProfile>,
) -> Result<BatchReport, SpecError> {
    if requests.is_empty() {
        return Err(SpecError::EmptyBatch);
    }
    let mut results = Vec::with_capacity(requests.len());
    let mut clef_counts = BTreeMap::new();
    let mut key_counts = BTreeMap::new();
    let mut min_concert_midi = i16::MAX;
    let mut max_concert_midi = i16::MIN;
    for req in requests {
        let converted = written_to_concert(req, policy, profiles)?;
        if converted.concert_midi < min_concert_midi {
            min_concert_midi = converted.concert_midi;
        }
        if converted.concert_midi > max_concert_midi {
            max_concert_midi = converted.concert_midi;
        }
        *clef_counts.entry(req.clef).or_insert(0) += 1;
        *key_counts.entry(req.key).or_insert(0) += 1;
        results.push(converted);
    }
    Ok(BatchReport {
        results,
        clef_counts,
        key_counts,
        min_concert_midi,
        max_concert_midi,
    })
}

pub fn suggest_clef_for_pitch(
    diatonic_step: i32,
    midi: i16,
    allowed: &BTreeSet<ClefKind>,
) -> Result<ClefKind, SpecError> {
    if allowed.is_empty() {
        return Err(SpecError::EmptyClefCandidateSet);
    }
    let mut best_clef: Option<ClefKind> = None;
    let mut best_score = (u8::MAX, i16::MAX);
    for clef in allowed {
        let ledger = clef.ledger_line_count(diatonic_step);
        let dist = (midi - clef.middle_line_midi()).abs();
        let score = (ledger, dist);
        if score < best_score {
            best_score = score;
            best_clef = Some(*clef);
        }
    }
    best_clef.ok_or(SpecError::EmptyClefCandidateSet)
}

#[cfg(test)]
mod tests;
