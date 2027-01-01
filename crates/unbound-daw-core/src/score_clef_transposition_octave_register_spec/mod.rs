use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClefRegisterError {
    InvalidOctaveShiftForPercussion,
    PitchMidiOutOfRange {
        midi: i32,
    },
    AccidentalOutOfRange {
        accidental: i32,
    },
    KeySignatureOutOfRange {
        fifths: i8,
    },
    KeyTranspositionOutOfRange {
        raw_fifths: i8,
    },
    InvalidTranspositionInterval {
        diatonic_delta: i16,
        semitone_delta: i16,
    },
    NonPitchedClefForPitchedCalculation,
    EmptyCandidateClefs,
    InvalidDwellMeasures,
    InvalidLookaheadMeasures,
    NonMonotonicMeasureIndex {
        previous: u32,
        current: u32,
    },
    InvalidGrandStaffClefs,
    InvalidGrandStaffSplitPoint {
        midi: u8,
    },
    InvalidMaxHandSpan {
        semitones: u8,
    },
}

impl fmt::Display for ClefRegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOctaveShiftForPercussion => {
                write!(f, "打击乐谱号不支持八度移调偏移")
            }
            Self::PitchMidiOutOfRange { midi } => {
                write!(f, "音高 MIDI 值 {} 超出允许范围（0 至 127）", midi)
            }
            Self::AccidentalOutOfRange { accidental } => {
                write!(
                    f,
                    "变音记号偏移 {} 超出允许范围（重降 -2 至重升 +2）",
                    accidental
                )
            }
            Self::KeySignatureOutOfRange { fifths } => {
                write!(f, "调号五度圈索引 {} 超出允许范围（-7 至 +7）", fifths)
            }
            Self::KeyTranspositionOutOfRange { raw_fifths } => {
                write!(
                    f,
                    "移调后调号五度圈索引 {} 超出允许范围（-7 至 +7），请启用等音归一化",
                    raw_fifths
                )
            }
            Self::InvalidTranspositionInterval {
                diatonic_delta,
                semitone_delta,
            } => {
                write!(
                    f,
                    "移调音程配置无效：自然音级偏移 {} 与半音偏移 {} 超出合理音域范围",
                    diatonic_delta, semitone_delta
                )
            }
            Self::NonPitchedClefForPitchedCalculation => {
                write!(f, "打击乐谱号无法用于有音高五线谱位置或加线代价计算")
            }
            Self::EmptyCandidateClefs => {
                write!(f, "自动谱号切换的候选谱号列表不能为空")
            }
            Self::InvalidDwellMeasures => {
                write!(f, "谱号切换最小停留小节数必须大于 0")
            }
            Self::InvalidLookaheadMeasures => {
                write!(f, "谱号切换前瞻窗口小节数必须大于 0")
            }
            Self::NonMonotonicMeasureIndex { previous, current } => {
                write!(
                    f,
                    "小节序号未按严格递增顺序排列：前一小节 {}，当前小节 {}",
                    previous, current
                )
            }
            Self::InvalidGrandStaffClefs => {
                write!(
                    f,
                    "大谱表上下谱号必须均为有音高谱号，且高音区谱号基准音高高于低音区谱号"
                )
            }
            Self::InvalidGrandStaffSplitPoint { midi } => {
                write!(
                    f,
                    "大谱表切分点 MIDI 音高 {} 超出允许范围（24 至 96）",
                    midi
                )
            }
            Self::InvalidMaxHandSpan { semitones } => {
                write!(
                    f,
                    "单手最大音程跨度 {} 超出允许范围（1 至 24 半音）",
                    semitones
                )
            }
        }
    }
}

impl Error for ClefRegisterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Soprano,
    MezzoSoprano,
    Baritone,
    Percussion,
}

impl ClefKind {
    pub fn reference_line(&self) -> u8 {
        match self {
            Self::Treble => 2,
            Self::Bass => 4,
            Self::Alto => 3,
            Self::Tenor => 4,
            Self::Soprano => 1,
            Self::MezzoSoprano => 2,
            Self::Baritone => 5,
            Self::Percussion => 3,
        }
    }

    pub fn reference_staff_step(&self) -> i16 {
        (i16::from(self.reference_line()) - 1) * 2
    }

    pub fn base_middle_c_staff_step(&self) -> Option<i16> {
        match self {
            Self::Treble => Some(-2),
            Self::Bass => Some(10),
            Self::Alto => Some(4),
            Self::Tenor => Some(6),
            Self::Soprano => Some(0),
            Self::MezzoSoprano => Some(2),
            Self::Baritone => Some(8),
            Self::Percussion => None,
        }
    }

    pub fn is_pitched(&self) -> bool {
        !matches!(self, Self::Percussion)
    }

    pub fn display_name_zh(&self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Soprano => "女高音谱号",
            Self::MezzoSoprano => "女中音谱号",
            Self::Baritone => "男中音谱号",
            Self::Percussion => "打击乐谱号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveShift {
    None,
    OctaveUp8va,
    OctaveDown8vb,
    TwoOctavesUp15ma,
    TwoOctavesDown15mb,
}

impl OctaveShift {
    pub fn octaves(&self) -> i8 {
        match self {
            Self::None => 0,
            Self::OctaveUp8va => 1,
            Self::OctaveDown8vb => -1,
            Self::TwoOctavesUp15ma => 2,
            Self::TwoOctavesDown15mb => -2,
        }
    }

    pub fn semitones(&self) -> i16 {
        i16::from(self.octaves()) * 12
    }

    pub fn diatonic_steps(&self) -> i16 {
        i16::from(self.octaves()) * 7
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "原位",
            Self::OctaveUp8va => "8va",
            Self::OctaveDown8vb => "8vb",
            Self::TwoOctavesUp15ma => "15ma",
            Self::TwoOctavesDown15mb => "15mb",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClefSpec {
    pub kind: ClefKind,
    pub octave_shift: OctaveShift,
}

impl ClefSpec {
    pub fn new(kind: ClefKind, octave_shift: OctaveShift) -> Result<Self, ClefRegisterError> {
        if matches!(kind, ClefKind::Percussion) && octave_shift != OctaveShift::None {
            return Err(ClefRegisterError::InvalidOctaveShiftForPercussion);
        }
        Ok(Self { kind, octave_shift })
    }

    pub fn treble() -> Self {
        Self {
            kind: ClefKind::Treble,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn treble_8vb() -> Self {
        Self {
            kind: ClefKind::Treble,
            octave_shift: OctaveShift::OctaveDown8vb,
        }
    }

    pub fn treble_8va() -> Self {
        Self {
            kind: ClefKind::Treble,
            octave_shift: OctaveShift::OctaveUp8va,
        }
    }

    pub fn bass() -> Self {
        Self {
            kind: ClefKind::Bass,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn bass_8vb() -> Self {
        Self {
            kind: ClefKind::Bass,
            octave_shift: OctaveShift::OctaveDown8vb,
        }
    }

    pub fn alto() -> Self {
        Self {
            kind: ClefKind::Alto,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn tenor() -> Self {
        Self {
            kind: ClefKind::Tenor,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn soprano() -> Self {
        Self {
            kind: ClefKind::Soprano,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn mezzo_soprano() -> Self {
        Self {
            kind: ClefKind::MezzoSoprano,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn baritone() -> Self {
        Self {
            kind: ClefKind::Baritone,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn percussion() -> Self {
        Self {
            kind: ClefKind::Percussion,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn reference_line(&self) -> u8 {
        self.kind.reference_line()
    }

    pub fn reference_staff_step(&self) -> i16 {
        self.kind.reference_staff_step()
    }

    pub fn middle_c_staff_step(&self) -> Result<i16, ClefRegisterError> {
        let Some(base) = self.kind.base_middle_c_staff_step() else {
            return Err(ClefRegisterError::NonPitchedClefForPitchedCalculation);
        };
        Ok(base - self.octave_shift.diatonic_steps())
    }

    pub fn staff_step_for_pitch(&self, pitch: SpelledPitch) -> Result<i16, ClefRegisterError> {
        let middle_c_step = self.middle_c_staff_step()?;
        let delta_from_c4 = pitch.diatonic_index() - 28;
        Ok(middle_c_step + delta_from_c4 as i16)
    }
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
    pub fn index(&self) -> i32 {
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

    pub fn natural_semitone(&self) -> i32 {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: PitchLetter,
    pub accidental: i8,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(letter: PitchLetter, accidental: i8, octave: i8) -> Result<Self, ClefRegisterError> {
        if !(-2..=2).contains(&accidental) {
            return Err(ClefRegisterError::AccidentalOutOfRange {
                accidental: i32::from(accidental),
            });
        }
        let midi = (i32::from(octave) + 1) * 12 + letter.natural_semitone() + i32::from(accidental);
        if !(0..=127).contains(&midi) {
            return Err(ClefRegisterError::PitchMidiOutOfRange { midi });
        }
        Ok(Self {
            letter,
            accidental,
            octave,
        })
    }

    pub fn diatonic_index(&self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.index()
    }

    pub fn midi_note(&self) -> u8 {
        let midi = (i32::from(self.octave) + 1) * 12
            + self.letter.natural_semitone()
            + i32::from(self.accidental);
        midi as u8
    }

    pub fn from_midi_prefer_flats(midi: u8, prefer_flats: bool) -> Result<Self, ClefRegisterError> {
        if midi > 127 {
            return Err(ClefRegisterError::PitchMidiOutOfRange {
                midi: i32::from(midi),
            });
        }
        let octave = (i32::from(midi) / 12) - 1;
        let pc = midi % 12;
        let (letter, accidental) = match (pc, prefer_flats) {
            (0, _) => (PitchLetter::C, 0),
            (1, false) => (PitchLetter::C, 1),
            (1, true) => (PitchLetter::D, -1),
            (2, _) => (PitchLetter::D, 0),
            (3, false) => (PitchLetter::D, 1),
            (3, true) => (PitchLetter::E, -1),
            (4, _) => (PitchLetter::E, 0),
            (5, _) => (PitchLetter::F, 0),
            (6, false) => (PitchLetter::F, 1),
            (6, true) => (PitchLetter::G, -1),
            (7, _) => (PitchLetter::G, 0),
            (8, false) => (PitchLetter::G, 1),
            (8, true) => (PitchLetter::A, -1),
            (9, _) => (PitchLetter::A, 0),
            (10, false) => (PitchLetter::A, 1),
            (10, true) => (PitchLetter::B, -1),
            (_, _) => (PitchLetter::B, 0),
        };
        Self::new(letter, accidental, octave as i8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, ClefRegisterError> {
        if !(-7..=7).contains(&fifths) {
            return Err(ClefRegisterError::KeySignatureOutOfRange { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn fifths(&self) -> i8 {
        self.fifths
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyTranspositionResult {
    pub key: KeySignature,
    pub raw_fifths: i8,
    pub enharmonically_normalized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransposingInstrumentPreset {
    ConcertC,
    PiccoloC8va,
    ContrabassC8vb,
    BbClarinet,
    BbTenorSax,
    EbAltoSax,
    EbSopranoClarinet,
    EbBaritoneSax,
    FHorn,
    AClarinet,
    GAltoFlute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TranspositionSpec {
    pub diatonic_delta: i16,
    pub semitone_delta: i16,
    pub fifths_delta: i8,
    pub octave_displacement: i8,
}

impl TranspositionSpec {
    pub fn from_preset(preset: TransposingInstrumentPreset) -> Self {
        match preset {
            TransposingInstrumentPreset::ConcertC => Self {
                diatonic_delta: 0,
                semitone_delta: 0,
                fifths_delta: 0,
                octave_displacement: 0,
            },
            TransposingInstrumentPreset::PiccoloC8va => Self {
                diatonic_delta: 7,
                semitone_delta: 12,
                fifths_delta: 0,
                octave_displacement: 1,
            },
            TransposingInstrumentPreset::ContrabassC8vb => Self {
                diatonic_delta: -7,
                semitone_delta: -12,
                fifths_delta: 0,
                octave_displacement: -1,
            },
            TransposingInstrumentPreset::BbClarinet => Self {
                diatonic_delta: -1,
                semitone_delta: -2,
                fifths_delta: -2,
                octave_displacement: 0,
            },
            TransposingInstrumentPreset::BbTenorSax => Self {
                diatonic_delta: -8,
                semitone_delta: -14,
                fifths_delta: -2,
                octave_displacement: -1,
            },
            TransposingInstrumentPreset::EbAltoSax => Self {
                diatonic_delta: -5,
                semitone_delta: -9,
                fifths_delta: -3,
                octave_displacement: 0,
            },
            TransposingInstrumentPreset::EbSopranoClarinet => Self {
                diatonic_delta: 2,
                semitone_delta: 3,
                fifths_delta: -3,
                octave_displacement: 0,
            },
            TransposingInstrumentPreset::EbBaritoneSax => Self {
                diatonic_delta: -12,
                semitone_delta: -21,
                fifths_delta: -3,
                octave_displacement: -1,
            },
            TransposingInstrumentPreset::FHorn => Self {
                diatonic_delta: -4,
                semitone_delta: -7,
                fifths_delta: -1,
                octave_displacement: 0,
            },
            TransposingInstrumentPreset::AClarinet => Self {
                diatonic_delta: -2,
                semitone_delta: -3,
                fifths_delta: 3,
                octave_displacement: 0,
            },
            TransposingInstrumentPreset::GAltoFlute => Self {
                diatonic_delta: -3,
                semitone_delta: -5,
                fifths_delta: 1,
                octave_displacement: 0,
            },
        }
    }

    pub fn new(
        diatonic_delta: i16,
        semitone_delta: i16,
        fifths_delta: i8,
        octave_displacement: i8,
    ) -> Result<Self, ClefRegisterError> {
        if !(-21..=21).contains(&diatonic_delta)
            || !(-36..=36).contains(&semitone_delta)
            || !(-6..=6).contains(&fifths_delta)
            || !(-3..=3).contains(&octave_displacement)
        {
            return Err(ClefRegisterError::InvalidTranspositionInterval {
                diatonic_delta,
                semitone_delta,
            });
        }
        Ok(Self {
            diatonic_delta,
            semitone_delta,
            fifths_delta,
            octave_displacement,
        })
    }

    pub fn written_to_concert(
        &self,
        written: SpelledPitch,
    ) -> Result<SpelledPitch, ClefRegisterError> {
        apply_pitch_interval(
            written,
            i32::from(self.diatonic_delta),
            i32::from(self.semitone_delta),
        )
    }

    pub fn concert_to_written(
        &self,
        concert: SpelledPitch,
    ) -> Result<SpelledPitch, ClefRegisterError> {
        apply_pitch_interval(
            concert,
            -i32::from(self.diatonic_delta),
            -i32::from(self.semitone_delta),
        )
    }

    pub fn written_to_concert_key(
        &self,
        written_key: KeySignature,
        normalize_enharmonic: bool,
    ) -> Result<KeyTranspositionResult, ClefRegisterError> {
        transpose_key_fifths(written_key, self.fifths_delta, normalize_enharmonic)
    }

    pub fn concert_to_written_key(
        &self,
        concert_key: KeySignature,
        normalize_enharmonic: bool,
    ) -> Result<KeyTranspositionResult, ClefRegisterError> {
        transpose_key_fifths(concert_key, -self.fifths_delta, normalize_enharmonic)
    }
}

fn apply_pitch_interval(
    pitch: SpelledPitch,
    diatonic_delta: i32,
    semitone_delta: i32,
) -> Result<SpelledPitch, ClefRegisterError> {
    let target_diatonic = pitch.diatonic_index() + diatonic_delta;
    let target_octave = target_diatonic.div_euclid(7);
    let target_letter = PitchLetter::from_index(target_diatonic.rem_euclid(7));
    let target_midi = i32::from(pitch.midi_note()) + semitone_delta;
    if !(0..=127).contains(&target_midi) {
        return Err(ClefRegisterError::PitchMidiOutOfRange { midi: target_midi });
    }
    let natural_midi = (target_octave + 1) * 12 + target_letter.natural_semitone();
    let target_accidental = target_midi - natural_midi;
    if !(-2..=2).contains(&target_accidental) {
        return Err(ClefRegisterError::AccidentalOutOfRange {
            accidental: target_accidental,
        });
    }
    SpelledPitch::new(target_letter, target_accidental as i8, target_octave as i8)
}

fn transpose_key_fifths(
    key: KeySignature,
    delta_fifths: i8,
    normalize_enharmonic: bool,
) -> Result<KeyTranspositionResult, ClefRegisterError> {
    let raw = key.fifths() + delta_fifths;
    if (-7..=7).contains(&raw) {
        return Ok(KeyTranspositionResult {
            key: KeySignature::new(raw)?,
            raw_fifths: raw,
            enharmonically_normalized: false,
        });
    }
    if !normalize_enharmonic {
        return Err(ClefRegisterError::KeyTranspositionOutOfRange { raw_fifths: raw });
    }
    let mut normalized = raw;
    while normalized > 7 {
        normalized -= 12;
    }
    while normalized < -7 {
        normalized += 12;
    }
    Ok(KeyTranspositionResult {
        key: KeySignature::new(normalized)?,
        raw_fifths: raw,
        enharmonically_normalized: true,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerLineMetrics {
    pub staff_step: i16,
    pub ledger_lines_above: u16,
    pub ledger_lines_below: u16,
    pub total_ledger_lines: u16,
    pub distance_from_center: u16,
}

pub fn evaluate_pitch_ledger_lines(
    clef: ClefSpec,
    pitch: SpelledPitch,
) -> Result<LedgerLineMetrics, ClefRegisterError> {
    let step = clef.staff_step_for_pitch(pitch)?;
    let above = if step > 8 { ((step - 8) / 2) as u16 } else { 0 };
    let below = if step < 0 { ((-step) / 2) as u16 } else { 0 };
    let distance = (step - 4).unsigned_abs();
    Ok(LedgerLineMetrics {
        staff_step: step,
        ledger_lines_above: above,
        ledger_lines_below: below,
        total_ledger_lines: above + below,
        distance_from_center: distance,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerCostConfig {
    pub per_ledger_line_weight: u32,
    pub excess_ledger_threshold: u16,
    pub excess_ledger_penalty: u32,
    pub off_center_step_weight: u32,
    pub octave_clef_penalty: u32,
}

impl LedgerCostConfig {
    pub fn default_balanced() -> Self {
        Self {
            per_ledger_line_weight: 25,
            excess_ledger_threshold: 2,
            excess_ledger_penalty: 40,
            off_center_step_weight: 2,
            octave_clef_penalty: 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassageClefCost {
    pub clef: ClefSpec,
    pub total_cost: u64,
    pub total_ledger_lines: u32,
    pub max_ledger_lines: u16,
    pub out_of_staff_notes: u32,
}

pub fn evaluate_passage_clef_cost(
    clef: ClefSpec,
    pitches: &[SpelledPitch],
    config: &LedgerCostConfig,
) -> Result<PassageClefCost, ClefRegisterError> {
    let _ = clef.middle_c_staff_step()?;
    let mut total_cost: u64 = 0;
    let mut total_ledger_lines: u32 = 0;
    let mut max_ledger_lines: u16 = 0;
    let mut out_of_staff_notes: u32 = 0;

    for &pitch in pitches {
        let metrics = evaluate_pitch_ledger_lines(clef, pitch)?;
        let ledger = metrics.total_ledger_lines;
        if ledger > 0 {
            out_of_staff_notes += 1;
        }
        if ledger > max_ledger_lines {
            max_ledger_lines = ledger;
        }
        total_ledger_lines += u32::from(ledger);

        let base_ledger_cost = u64::from(ledger) * u64::from(config.per_ledger_line_weight);
        let excess_lines = ledger.saturating_sub(config.excess_ledger_threshold);
        let excess_cost = u64::from(excess_lines)
            * u64::from(excess_lines)
            * u64::from(config.excess_ledger_penalty);
        let center_cost =
            u64::from(metrics.distance_from_center) * u64::from(config.off_center_step_weight);
        total_cost += base_ledger_cost + excess_cost + center_cost;
    }

    if !pitches.is_empty() && clef.octave_shift != OctaveShift::None {
        total_cost += u64::from(config.octave_clef_penalty);
    }

    Ok(PassageClefCost {
        clef,
        total_cost,
        total_ledger_lines,
        max_ledger_lines,
        out_of_staff_notes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasurePitchSpan {
    pub measure_index: u32,
    pub pitches: Vec<SpelledPitch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefSwitchAdvisorConfig {
    pub min_dwell_measures: usize,
    pub switch_cost_penalty: u32,
    pub min_improvement_margin: u32,
    pub lookahead_measures: usize,
    pub cost_config: LedgerCostConfig,
}

impl ClefSwitchAdvisorConfig {
    pub fn default_balanced() -> Self {
        Self {
            min_dwell_measures: 2,
            switch_cost_penalty: 80,
            min_improvement_margin: 40,
            lookahead_measures: 2,
            cost_config: LedgerCostConfig::default_balanced(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefChangeEvent {
    pub measure_index: u32,
    pub from_clef: ClefSpec,
    pub to_clef: ClefSpec,
    pub window_cost_before: u64,
    pub window_cost_after: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureClefAssignment {
    pub measure_index: u32,
    pub active_clef: ClefSpec,
    pub measure_cost: u64,
    pub max_ledger_lines: u16,
    pub hysteresis_suppressed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefSwitchPlan {
    pub assignments: Vec<MeasureClefAssignment>,
    pub changes: Vec<ClefChangeEvent>,
    pub baseline_total_cost: u64,
    pub optimized_total_cost: u64,
    pub suppressed_switch_count: usize,
}

pub fn advise_clef_switches(
    initial_clef: ClefSpec,
    candidates: &[ClefSpec],
    measures: &[MeasurePitchSpan],
    config: &ClefSwitchAdvisorConfig,
) -> Result<ClefSwitchPlan, ClefRegisterError> {
    if config.min_dwell_measures == 0 {
        return Err(ClefRegisterError::InvalidDwellMeasures);
    }
    if config.lookahead_measures == 0 {
        return Err(ClefRegisterError::InvalidLookaheadMeasures);
    }
    let _ = initial_clef.middle_c_staff_step()?;
    if candidates.is_empty() {
        return Err(ClefRegisterError::EmptyCandidateClefs);
    }

    let mut unique_candidates = BTreeSet::new();
    unique_candidates.insert(initial_clef);
    for &clef in candidates {
        let _ = clef.middle_c_staff_step()?;
        unique_candidates.insert(clef);
    }
    let candidate_list: Vec<ClefSpec> = unique_candidates.into_iter().collect();

    for window in measures.windows(2) {
        if window[1].measure_index <= window[0].measure_index {
            return Err(ClefRegisterError::NonMonotonicMeasureIndex {
                previous: window[0].measure_index,
                current: window[1].measure_index,
            });
        }
    }

    let mut baseline_total_cost: u64 = 0;
    for measure in measures {
        let baseline =
            evaluate_passage_clef_cost(initial_clef, &measure.pitches, &config.cost_config)?;
        baseline_total_cost += baseline.total_cost;
    }

    let mut current_clef = initial_clef;
    let mut measures_in_current_clef: usize = 0;
    let mut assignments = Vec::with_capacity(measures.len());
    let mut changes = Vec::new();
    let mut optimized_total_cost: u64 = 0;
    let mut suppressed_switch_count: usize = 0;

    let switch_threshold =
        u64::from(config.switch_cost_penalty) + u64::from(config.min_improvement_margin);

    for idx in 0..measures.len() {
        let measure = &measures[idx];
        let mut hysteresis_suppressed = false;

        if !measure.pitches.is_empty() {
            let window_end = (idx + config.lookahead_measures).min(measures.len());
            let current_window_cost = evaluate_window_cost(
                current_clef,
                &measures[idx..window_end],
                &config.cost_config,
            )?;

            let mut best_clef = current_clef;
            let mut best_window_cost = current_window_cost;
            for &candidate in &candidate_list {
                if candidate == current_clef {
                    continue;
                }
                let cand_cost = evaluate_window_cost(
                    candidate,
                    &measures[idx..window_end],
                    &config.cost_config,
                )?;
                if cand_cost < best_window_cost {
                    best_window_cost = cand_cost;
                    best_clef = candidate;
                }
            }

            let qualifies_by_cost = best_clef != current_clef
                && best_window_cost + switch_threshold <= current_window_cost;

            if qualifies_by_cost {
                if idx == 0 || measures_in_current_clef >= config.min_dwell_measures {
                    changes.push(ClefChangeEvent {
                        measure_index: measure.measure_index,
                        from_clef: current_clef,
                        to_clef: best_clef,
                        window_cost_before: current_window_cost,
                        window_cost_after: best_window_cost,
                    });
                    current_clef = best_clef;
                    measures_in_current_clef = 0;
                } else {
                    hysteresis_suppressed = true;
                    suppressed_switch_count += 1;
                }
            }
        }

        let eval = evaluate_passage_clef_cost(current_clef, &measure.pitches, &config.cost_config)?;
        optimized_total_cost += eval.total_cost;
        assignments.push(MeasureClefAssignment {
            measure_index: measure.measure_index,
            active_clef: current_clef,
            measure_cost: eval.total_cost,
            max_ledger_lines: eval.max_ledger_lines,
            hysteresis_suppressed,
        });
        measures_in_current_clef += 1;
    }

    Ok(ClefSwitchPlan {
        assignments,
        changes,
        baseline_total_cost,
        optimized_total_cost,
        suppressed_switch_count,
    })
}

fn evaluate_window_cost(
    clef: ClefSpec,
    window: &[MeasurePitchSpan],
    config: &LedgerCostConfig,
) -> Result<u64, ClefRegisterError> {
    let mut sum: u64 = 0;
    for measure in window {
        let eval = evaluate_passage_clef_cost(clef, &measure.pitches, config)?;
        sum += eval.total_cost;
    }
    Ok(sum)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GrandStaffHand {
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrandStaffNoteInput {
    pub note_id: u64,
    pub onset_tick: u64,
    pub voice_id: u16,
    pub pitch: SpelledPitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrandStaffSplitConfig {
    pub upper_clef: ClefSpec,
    pub lower_clef: ClefSpec,
    pub split_point_midi: u8,
    pub hysteresis_semitones: u8,
    pub max_hand_span_semitones: u8,
}

impl GrandStaffSplitConfig {
    pub fn default_piano() -> Self {
        Self {
            upper_clef: ClefSpec::treble(),
            lower_clef: ClefSpec::bass(),
            split_point_midi: 60,
            hysteresis_semitones: 2,
            max_hand_span_semitones: 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrandStaffNoteAssignment {
    pub note_id: u64,
    pub onset_tick: u64,
    pub voice_id: u16,
    pub pitch: SpelledPitch,
    pub hand: GrandStaffHand,
    pub staff_step: i16,
    pub ledger_lines: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrandStaffSplitPlan {
    pub assignments: Vec<GrandStaffNoteAssignment>,
    pub upper_note_count: usize,
    pub lower_note_count: usize,
    pub upper_max_ledger_lines: u16,
    pub lower_max_ledger_lines: u16,
    pub hand_span_split_adjustments: usize,
}

pub fn split_grand_staff_voices(
    notes: &[GrandStaffNoteInput],
    config: &GrandStaffSplitConfig,
) -> Result<GrandStaffSplitPlan, ClefRegisterError> {
    let upper_c4 = config.upper_clef.middle_c_staff_step()?;
    let lower_c4 = config.lower_clef.middle_c_staff_step()?;
    if upper_c4 >= lower_c4 {
        return Err(ClefRegisterError::InvalidGrandStaffClefs);
    }
    if !(24..=96).contains(&config.split_point_midi) {
        return Err(ClefRegisterError::InvalidGrandStaffSplitPoint {
            midi: config.split_point_midi,
        });
    }
    if !(1..=24).contains(&config.max_hand_span_semitones) {
        return Err(ClefRegisterError::InvalidMaxHandSpan {
            semitones: config.max_hand_span_semitones,
        });
    }

    let mut by_onset: BTreeMap<u64, Vec<GrandStaffNoteInput>> = BTreeMap::new();
    for &note in notes {
        by_onset.entry(note.onset_tick).or_default().push(note);
    }

    let mut voice_last_hand: BTreeMap<u16, GrandStaffHand> = BTreeMap::new();
    let mut assignments = Vec::with_capacity(notes.len());
    let mut upper_note_count: usize = 0;
    let mut lower_note_count: usize = 0;
    let mut upper_max_ledger_lines: u16 = 0;
    let mut lower_max_ledger_lines: u16 = 0;
    let mut hand_span_split_adjustments: usize = 0;

    let split_low = config
        .split_point_midi
        .saturating_sub(config.hysteresis_semitones);
    let split_high = config
        .split_point_midi
        .saturating_add(config.hysteresis_semitones);

    for (_onset, mut group) in by_onset {
        group.sort_by_key(|n| (n.pitch.midi_note(), n.voice_id, n.note_id));

        let mut tentative: Vec<(GrandStaffNoteInput, GrandStaffHand)> =
            Vec::with_capacity(group.len());
        for note in group {
            let midi = note.pitch.midi_note();
            let hand = if midi >= split_high {
                GrandStaffHand::Upper
            } else if midi < split_low {
                GrandStaffHand::Lower
            } else if let Some(&prev) = voice_last_hand.get(&note.voice_id) {
                prev
            } else if midi >= config.split_point_midi {
                GrandStaffHand::Upper
            } else {
                GrandStaffHand::Lower
            };
            tentative.push((note, hand));
        }

        if tentative.len() > 1 {
            let highest_upper = tentative
                .iter()
                .filter(|(_, h)| *h == GrandStaffHand::Upper)
                .map(|(n, _)| n.pitch.midi_note())
                .max();
            if let Some(high_u) = highest_upper {
                for (note, hand) in &mut tentative {
                    if *hand == GrandStaffHand::Upper
                        && high_u.saturating_sub(note.pitch.midi_note())
                            > config.max_hand_span_semitones
                    {
                        *hand = GrandStaffHand::Lower;
                        hand_span_split_adjustments += 1;
                    }
                }
            }

            let lowest_lower = tentative
                .iter()
                .filter(|(_, h)| *h == GrandStaffHand::Lower)
                .map(|(n, _)| n.pitch.midi_note())
                .min();
            if let Some(low_l) = lowest_lower {
                for (note, hand) in &mut tentative {
                    if *hand == GrandStaffHand::Lower
                        && note.pitch.midi_note().saturating_sub(low_l)
                            > config.max_hand_span_semitones
                    {
                        *hand = GrandStaffHand::Upper;
                        hand_span_split_adjustments += 1;
                    }
                }
            }
        }

        for (note, hand) in tentative {
            voice_last_hand.insert(note.voice_id, hand);
            let target_clef = match hand {
                GrandStaffHand::Upper => config.upper_clef,
                GrandStaffHand::Lower => config.lower_clef,
            };
            let metrics = evaluate_pitch_ledger_lines(target_clef, note.pitch)?;
            match hand {
                GrandStaffHand::Upper => {
                    upper_note_count += 1;
                    if metrics.total_ledger_lines > upper_max_ledger_lines {
                        upper_max_ledger_lines = metrics.total_ledger_lines;
                    }
                }
                GrandStaffHand::Lower => {
                    lower_note_count += 1;
                    if metrics.total_ledger_lines > lower_max_ledger_lines {
                        lower_max_ledger_lines = metrics.total_ledger_lines;
                    }
                }
            }
            assignments.push(GrandStaffNoteAssignment {
                note_id: note.note_id,
                onset_tick: note.onset_tick,
                voice_id: note.voice_id,
                pitch: note.pitch,
                hand,
                staff_step: metrics.staff_step,
                ledger_lines: metrics.total_ledger_lines,
            });
        }
    }

    Ok(GrandStaffSplitPlan {
        assignments,
        upper_note_count,
        lower_note_count,
        upper_max_ledger_lines,
        lower_max_ledger_lines,
        hand_span_split_adjustments,
    })
}

#[cfg(test)]
mod tests;
