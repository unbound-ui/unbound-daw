use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_EDO_DIVISIONS: u16 = 1200;
const MAX_LATTICE_GRID_NODES: usize = 4096;
const CENTS_PER_OCTAVE: f64 = 1200.0;
const CENTS_PER_SEMITONE: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub enum MicrotonalError {
    InvalidEdoDivisions {
        divisions: u16,
    },
    InvalidFrequencyHz {
        frequency_hz: f64,
    },
    InvalidCentsValue {
        cents: f64,
    },
    InvalidRatio {
        numerator: u128,
        denominator: u128,
    },
    RatioOverflow,
    InvalidLatticeRange {
        axis: &'static str,
        min: i32,
        max: i32,
    },
    LatticeGridTooLarge {
        requested: usize,
        max_allowed: usize,
    },
    EmptyTuningTable,
    InvalidMidiNote {
        note: u8,
    },
    EmptyEdoComparisonList,
    EmptyIntervalList,
    InvalidKbmMapping {
        message: String,
    },
}

impl fmt::Display for MicrotonalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEdoDivisions { divisions } => {
                write!(
                    f,
                    "无效的等分八度数：{divisions}，允许范围为 1 至 {MAX_EDO_DIVISIONS}"
                )
            }
            Self::InvalidFrequencyHz { frequency_hz } => {
                write!(f, "无效的参考频率：{frequency_hz} 赫兹，必须为有限正数")
            }
            Self::InvalidCentsValue { cents } => {
                write!(f, "无效的音分数值：{cents}，必须为有限数值")
            }
            Self::InvalidRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的纯律比率：{numerator}/{denominator}，分子与分母均必须大于零"
                )
            }
            Self::RatioOverflow => write!(f, "纯律晶格比率计算发生整数溢出"),
            Self::InvalidLatticeRange { axis, min, max } => {
                write!(f, "无效的晶格坐标范围（{axis}）：下界 {min} 大于上界 {max}")
            }
            Self::LatticeGridTooLarge {
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "晶格网格规模过大：请求 {requested} 个节点，超过上限 {max_allowed}"
                )
            }
            Self::EmptyTuningTable => write!(f, "调律表不能为空，至少需要包含一个音级条目"),
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音符编号：{note}，有效范围为 0 至 127")
            }
            Self::EmptyEdoComparisonList => write!(f, "用于对比的 EDO 列表不能为空"),
            Self::EmptyIntervalList => write!(f, "用于评估的纯律音程列表不能为空"),
            Self::InvalidKbmMapping { message } => {
                write!(f, "无效的键盘映射配置：{message}")
            }
        }
    }
}

impl std::error::Error for MicrotonalError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferencePitch {
    pub midi_note: u8,
    pub frequency_hz: f64,
}

impl ReferencePitch {
    pub fn a440() -> Self {
        Self {
            midi_note: 69,
            frequency_hz: 440.0,
        }
    }

    pub fn new(midi_note: u8, frequency_hz: f64) -> Result<Self, MicrotonalError> {
        if midi_note > 127 {
            return Err(MicrotonalError::InvalidMidiNote { note: midi_note });
        }
        if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
            return Err(MicrotonalError::InvalidFrequencyHz { frequency_hz });
        }
        Ok(Self {
            midi_note,
            frequency_hz,
        })
    }

    pub fn c4_frequency_hz(&self) -> f64 {
        let semitone_diff = 60.0 - f64::from(self.midi_note);
        self.frequency_hz * 2.0_f64.powf(semitone_diff / 12.0)
    }

    pub fn c0_frequency_hz(&self) -> f64 {
        let semitone_diff = 12.0 - f64::from(self.midi_note);
        self.frequency_hz * 2.0_f64.powf(semitone_diff / 12.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EdoSystem {
    divisions: u16,
}

impl EdoSystem {
    pub fn new(divisions: u16) -> Result<Self, MicrotonalError> {
        if divisions == 0 || divisions > MAX_EDO_DIVISIONS {
            return Err(MicrotonalError::InvalidEdoDivisions { divisions });
        }
        Ok(Self { divisions })
    }

    pub fn edo_12() -> Self {
        Self { divisions: 12 }
    }

    pub fn edo_19() -> Self {
        Self { divisions: 19 }
    }

    pub fn edo_24() -> Self {
        Self { divisions: 24 }
    }

    pub fn edo_31() -> Self {
        Self { divisions: 31 }
    }

    pub fn edo_53() -> Self {
        Self { divisions: 53 }
    }

    pub fn edo_72() -> Self {
        Self { divisions: 72 }
    }

    pub fn divisions(&self) -> u16 {
        self.divisions
    }

    pub fn step_size_cents(&self) -> f64 {
        CENTS_PER_OCTAVE / f64::from(self.divisions)
    }

    pub fn step_to_cents(&self, step: i32) -> f64 {
        f64::from(step) * self.step_size_cents()
    }

    pub fn step_to_ratio(&self, step: i32) -> f64 {
        2.0_f64.powf(f64::from(step) / f64::from(self.divisions))
    }

    pub fn step_to_frequency_hz(
        &self,
        step_from_reference: i32,
        reference: ReferencePitch,
    ) -> Result<f64, MicrotonalError> {
        if !reference.frequency_hz.is_finite() || reference.frequency_hz <= 0.0 {
            return Err(MicrotonalError::InvalidFrequencyHz {
                frequency_hz: reference.frequency_hz,
            });
        }
        Ok(reference.frequency_hz * self.step_to_ratio(step_from_reference))
    }

    pub fn cents_to_nearest_step(&self, cents: f64) -> Result<i32, MicrotonalError> {
        if !cents.is_finite() {
            return Err(MicrotonalError::InvalidCentsValue { cents });
        }
        let raw = (cents / self.step_size_cents()).round();
        if raw < f64::from(i32::MIN) || raw > f64::from(i32::MAX) {
            return Err(MicrotonalError::InvalidCentsValue { cents });
        }
        Ok(raw as i32)
    }

    pub fn frequency_hz_to_nearest_step(
        &self,
        frequency_hz: f64,
        reference: ReferencePitch,
    ) -> Result<EdoApproximation, MicrotonalError> {
        if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
            return Err(MicrotonalError::InvalidFrequencyHz { frequency_hz });
        }
        if !reference.frequency_hz.is_finite() || reference.frequency_hz <= 0.0 {
            return Err(MicrotonalError::InvalidFrequencyHz {
                frequency_hz: reference.frequency_hz,
            });
        }
        let target_cents = CENTS_PER_OCTAVE * (frequency_hz / reference.frequency_hz).log2();
        self.approximate_cents(target_cents)
    }

    pub fn reduce_step_to_octave(&self, step: i32) -> u16 {
        step.rem_euclid(i32::from(self.divisions)) as u16
    }

    pub fn octave_and_degree(&self, step: i32) -> (i32, u16) {
        let div = i32::from(self.divisions);
        (step.div_euclid(div), step.rem_euclid(div) as u16)
    }

    pub fn interval_steps(&self, from_step: i32, to_step: i32) -> i32 {
        to_step.saturating_sub(from_step)
    }

    pub fn approximate_cents(
        &self,
        target_cents: f64,
    ) -> Result<EdoApproximation, MicrotonalError> {
        let step = self.cents_to_nearest_step(target_cents)?;
        let edo_cents = self.step_to_cents(step);
        let error_cents = edo_cents - target_cents;
        Ok(EdoApproximation {
            divisions: self.divisions,
            step,
            target_cents,
            edo_cents,
            error_cents,
            abs_error_cents: error_cents.abs(),
        })
    }

    pub fn approximate_ratio(&self, ratio: JustRatio) -> Result<EdoApproximation, MicrotonalError> {
        self.approximate_cents(ratio.to_cents())
    }

    pub fn approximate_ji_coord(
        &self,
        coord: JiLatticeCoord,
    ) -> Result<EdoApproximation, MicrotonalError> {
        self.approximate_cents(coord.to_cents())
    }

    pub fn prime_mapping(&self) -> EdoPrimeMapping {
        let octave_steps = i32::from(self.divisions);
        let fifth_cents = CENTS_PER_OCTAVE * 1.5_f64.log2();
        let third_cents = CENTS_PER_OCTAVE * 1.25_f64.log2();
        let seventh_cents = CENTS_PER_OCTAVE * 1.75_f64.log2();

        let fifth_steps = (fifth_cents / self.step_size_cents()).round() as i32;
        let major_third_steps = (third_cents / self.step_size_cents()).round() as i32;
        let harmonic_seventh_steps = (seventh_cents / self.step_size_cents()).round() as i32;

        let fifth_error_cents = self.step_to_cents(fifth_steps) - fifth_cents;
        let major_third_error_cents = self.step_to_cents(major_third_steps) - third_cents;
        let harmonic_seventh_error_cents =
            self.step_to_cents(harmonic_seventh_steps) - seventh_cents;

        let rms_error_cents = ((fifth_error_cents * fifth_error_cents
            + major_third_error_cents * major_third_error_cents
            + harmonic_seventh_error_cents * harmonic_seventh_error_cents)
            / 3.0)
            .sqrt();

        EdoPrimeMapping {
            divisions: self.divisions,
            octave_steps,
            fifth_steps,
            fifth_error_cents,
            major_third_steps,
            major_third_error_cents,
            harmonic_seventh_steps,
            harmonic_seventh_error_cents,
            rms_error_cents,
        }
    }

    pub fn comma_vanishes(&self, comma: JiLatticeCoord) -> bool {
        let p2 = i32::from(self.divisions);
        let p3 = (CENTS_PER_OCTAVE * 3.0_f64.log2() / self.step_size_cents()).round() as i32;
        let p5 = (CENTS_PER_OCTAVE * 5.0_f64.log2() / self.step_size_cents()).round() as i32;
        let p7 = (CENTS_PER_OCTAVE * 7.0_f64.log2() / self.step_size_cents()).round() as i32;

        let total = i64::from(comma.octaves) * i64::from(p2)
            + i64::from(comma.fifths) * i64::from(p3)
            + i64::from(comma.thirds) * i64::from(p5)
            + i64::from(comma.sevenths) * i64::from(p7);
        total == 0
    }

    pub fn build_lattice_error_grid(
        &self,
        fifth_range: (i32, i32),
        third_range: (i32, i32),
        seventh_range: (i32, i32),
    ) -> Result<BTreeMap<JiLatticeCoord, EdoApproximation>, MicrotonalError> {
        if fifth_range.0 > fifth_range.1 {
            return Err(MicrotonalError::InvalidLatticeRange {
                axis: "五度轴",
                min: fifth_range.0,
                max: fifth_range.1,
            });
        }
        if third_range.0 > third_range.1 {
            return Err(MicrotonalError::InvalidLatticeRange {
                axis: "三度轴",
                min: third_range.0,
                max: third_range.1,
            });
        }
        if seventh_range.0 > seventh_range.1 {
            return Err(MicrotonalError::InvalidLatticeRange {
                axis: "七度轴",
                min: seventh_range.0,
                max: seventh_range.1,
            });
        }

        let fifth_span = (i64::from(fifth_range.1) - i64::from(fifth_range.0) + 1) as usize;
        let third_span = (i64::from(third_range.1) - i64::from(third_range.0) + 1) as usize;
        let seventh_span = (i64::from(seventh_range.1) - i64::from(seventh_range.0) + 1) as usize;
        let total = fifth_span
            .saturating_mul(third_span)
            .saturating_mul(seventh_span);

        if total > MAX_LATTICE_GRID_NODES {
            return Err(MicrotonalError::LatticeGridTooLarge {
                requested: total,
                max_allowed: MAX_LATTICE_GRID_NODES,
            });
        }

        let mut grid = BTreeMap::new();
        for f in fifth_range.0..=fifth_range.1 {
            for t in third_range.0..=third_range.1 {
                for s in seventh_range.0..=seventh_range.1 {
                    let coord = JiLatticeCoord::octave_reduced(f, t, s);
                    let approx = self.approximate_ji_coord(coord)?;
                    grid.insert(coord, approx);
                }
            }
        }
        Ok(grid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    pub fn base_cents(&self) -> f64 {
        match self {
            Self::C => 0.0,
            Self::D => 200.0,
            Self::E => 400.0,
            Self::F => 500.0,
            Self::G => 700.0,
            Self::A => 900.0,
            Self::B => 1100.0,
        }
    }

    pub fn label(&self) -> &'static str {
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

    pub fn all() -> [DiatonicLetter; 7] {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalSystem {
    QuarterTone,
    EighthTone,
    SagittalSpartan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuarterToneAccidental {
    DoubleFlat,
    ThreeQuarterFlat,
    Flat,
    QuarterFlat,
    Natural,
    QuarterSharp,
    Sharp,
    ThreeQuarterSharp,
    DoubleSharp,
}

impl QuarterToneAccidental {
    pub fn cents(&self) -> f64 {
        match self {
            Self::DoubleFlat => -200.0,
            Self::ThreeQuarterFlat => -150.0,
            Self::Flat => -100.0,
            Self::QuarterFlat => -50.0,
            Self::Natural => 0.0,
            Self::QuarterSharp => 50.0,
            Self::Sharp => 100.0,
            Self::ThreeQuarterSharp => 150.0,
            Self::DoubleSharp => 200.0,
        }
    }

    pub fn ascii_symbol(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::ThreeQuarterFlat => "db",
            Self::Flat => "b",
            Self::QuarterFlat => "d",
            Self::Natural => "",
            Self::QuarterSharp => "+",
            Self::Sharp => "#",
            Self::ThreeQuarterSharp => "#+",
            Self::DoubleSharp => "##",
        }
    }

    pub fn chinese_name(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::ThreeQuarterFlat => "降四分之三音",
            Self::Flat => "降",
            Self::QuarterFlat => "降四分音",
            Self::Natural => "还原",
            Self::QuarterSharp => "升四分音",
            Self::Sharp => "升",
            Self::ThreeQuarterSharp => "升四分之三音",
            Self::DoubleSharp => "重升",
        }
    }

    pub fn from_cents_nearest(cents: f64) -> Self {
        let step = (cents / 50.0).round() as i32;
        match step {
            i32::MIN..=-4 => Self::DoubleFlat,
            -3 => Self::ThreeQuarterFlat,
            -2 => Self::Flat,
            -1 => Self::QuarterFlat,
            0 => Self::Natural,
            1 => Self::QuarterSharp,
            2 => Self::Sharp,
            3 => Self::ThreeQuarterSharp,
            4..=i32::MAX => Self::DoubleSharp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EighthToneAccidental {
    DoubleFlat,
    SevenEighthsFlat,
    ThreeQuarterFlat,
    FiveEighthsFlat,
    Flat,
    ThreeEighthsFlat,
    QuarterFlat,
    EighthFlat,
    Natural,
    EighthSharp,
    QuarterSharp,
    ThreeEighthsSharp,
    Sharp,
    FiveEighthsSharp,
    ThreeQuarterSharp,
    SevenEighthsSharp,
    DoubleSharp,
}

impl EighthToneAccidental {
    pub fn cents(&self) -> f64 {
        match self {
            Self::DoubleFlat => -200.0,
            Self::SevenEighthsFlat => -175.0,
            Self::ThreeQuarterFlat => -150.0,
            Self::FiveEighthsFlat => -125.0,
            Self::Flat => -100.0,
            Self::ThreeEighthsFlat => -75.0,
            Self::QuarterFlat => -50.0,
            Self::EighthFlat => -25.0,
            Self::Natural => 0.0,
            Self::EighthSharp => 25.0,
            Self::QuarterSharp => 50.0,
            Self::ThreeEighthsSharp => 75.0,
            Self::Sharp => 100.0,
            Self::FiveEighthsSharp => 125.0,
            Self::ThreeQuarterSharp => 150.0,
            Self::SevenEighthsSharp => 175.0,
            Self::DoubleSharp => 200.0,
        }
    }

    pub fn ascii_symbol(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::SevenEighthsFlat => "b-3/4",
            Self::ThreeQuarterFlat => "db",
            Self::FiveEighthsFlat => "b-1/4",
            Self::Flat => "b",
            Self::ThreeEighthsFlat => "-3/8",
            Self::QuarterFlat => "d",
            Self::EighthFlat => "-1/8",
            Self::Natural => "",
            Self::EighthSharp => "+1/8",
            Self::QuarterSharp => "+",
            Self::ThreeEighthsSharp => "+3/8",
            Self::Sharp => "#",
            Self::FiveEighthsSharp => "#+1/4",
            Self::ThreeQuarterSharp => "#+",
            Self::SevenEighthsSharp => "#+3/4",
            Self::DoubleSharp => "##",
        }
    }

    pub fn chinese_name(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::SevenEighthsFlat => "降八分之七音",
            Self::ThreeQuarterFlat => "降四分之三音",
            Self::FiveEighthsFlat => "降八分之五音",
            Self::Flat => "降",
            Self::ThreeEighthsFlat => "降八分之三音",
            Self::QuarterFlat => "降四分音",
            Self::EighthFlat => "降八分音",
            Self::Natural => "还原",
            Self::EighthSharp => "升八分音",
            Self::QuarterSharp => "升四分音",
            Self::ThreeEighthsSharp => "升八分之三音",
            Self::Sharp => "升",
            Self::FiveEighthsSharp => "升八分之五音",
            Self::ThreeQuarterSharp => "升四分之三音",
            Self::SevenEighthsSharp => "升八分之七音",
            Self::DoubleSharp => "重升",
        }
    }

    pub fn from_cents_nearest(cents: f64) -> Self {
        let step = (cents / 25.0).round() as i32;
        match step {
            i32::MIN..=-8 => Self::DoubleFlat,
            -7 => Self::SevenEighthsFlat,
            -6 => Self::ThreeQuarterFlat,
            -5 => Self::FiveEighthsFlat,
            -4 => Self::Flat,
            -3 => Self::ThreeEighthsFlat,
            -2 => Self::QuarterFlat,
            -1 => Self::EighthFlat,
            0 => Self::Natural,
            1 => Self::EighthSharp,
            2 => Self::QuarterSharp,
            3 => Self::ThreeEighthsSharp,
            4 => Self::Sharp,
            5 => Self::FiveEighthsSharp,
            6 => Self::ThreeQuarterSharp,
            7 => Self::SevenEighthsSharp,
            8..=i32::MAX => Self::DoubleSharp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SagittalAccidental {
    DoubleFlat,
    FlatDownComma,
    Flat,
    FlatUpComma,
    DownHalfFlat,
    DownSmallDiesis,
    DownComma,
    Natural,
    UpComma,
    UpSmallDiesis,
    UpHalfSharp,
    SharpDownComma,
    Sharp,
    SharpUpComma,
    DoubleSharp,
}

impl SagittalAccidental {
    pub fn all() -> [SagittalAccidental; 15] {
        [
            Self::DoubleFlat,
            Self::FlatDownComma,
            Self::Flat,
            Self::FlatUpComma,
            Self::DownHalfFlat,
            Self::DownSmallDiesis,
            Self::DownComma,
            Self::Natural,
            Self::UpComma,
            Self::UpSmallDiesis,
            Self::UpHalfSharp,
            Self::SharpDownComma,
            Self::Sharp,
            Self::SharpUpComma,
            Self::DoubleSharp,
        ]
    }

    pub fn cents(&self) -> f64 {
        match self {
            Self::DoubleFlat => -200.0,
            Self::FlatDownComma => -121.5,
            Self::Flat => -100.0,
            Self::FlatUpComma => -78.5,
            Self::DownHalfFlat => -50.0,
            Self::DownSmallDiesis => -35.5,
            Self::DownComma => -21.5,
            Self::Natural => 0.0,
            Self::UpComma => 21.5,
            Self::UpSmallDiesis => 35.5,
            Self::UpHalfSharp => 50.0,
            Self::SharpDownComma => 78.5,
            Self::Sharp => 100.0,
            Self::SharpUpComma => 121.5,
            Self::DoubleSharp => 200.0,
        }
    }

    pub fn ascii_symbol(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::FlatDownComma => "b\\!",
            Self::Flat => "b",
            Self::FlatUpComma => "b/|",
            Self::DownHalfFlat => "\\~",
            Self::DownSmallDiesis => "\\!\\",
            Self::DownComma => "\\!",
            Self::Natural => "",
            Self::UpComma => "/|",
            Self::UpSmallDiesis => "/|\\",
            Self::UpHalfSharp => "/~",
            Self::SharpDownComma => "#\\!",
            Self::Sharp => "#",
            Self::SharpUpComma => "#/|",
            Self::DoubleSharp => "##",
        }
    }

    pub fn chinese_name(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::FlatDownComma => "降并下音差",
            Self::Flat => "降",
            Self::FlatUpComma => "降并上音差",
            Self::DownHalfFlat => "半降（Sagittal）",
            Self::DownSmallDiesis => "下小微音（Sagittal）",
            Self::DownComma => "下音差（Sagittal）",
            Self::Natural => "还原",
            Self::UpComma => "上音差（Sagittal）",
            Self::UpSmallDiesis => "上小微音（Sagittal）",
            Self::UpHalfSharp => "半升（Sagittal）",
            Self::SharpDownComma => "升并下音差",
            Self::Sharp => "升",
            Self::SharpUpComma => "升并上音差",
            Self::DoubleSharp => "重升",
        }
    }

    pub fn from_cents_nearest(cents: f64) -> Self {
        let mut best = Self::Natural;
        let mut best_err = f64::INFINITY;
        for candidate in Self::all() {
            let err = (candidate.cents() - cents).abs();
            if err < best_err
                || ((err - best_err).abs() < 1e-9 && candidate.cents().abs() < best.cents().abs())
            {
                best = candidate;
                best_err = err;
            }
        }
        best
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MicrotonalAccidental {
    QuarterTone(QuarterToneAccidental),
    EighthTone(EighthToneAccidental),
    Sagittal(SagittalAccidental),
}

impl MicrotonalAccidental {
    pub fn cents(&self) -> f64 {
        match self {
            Self::QuarterTone(a) => a.cents(),
            Self::EighthTone(a) => a.cents(),
            Self::Sagittal(a) => a.cents(),
        }
    }

    pub fn ascii_symbol(&self) -> &'static str {
        match self {
            Self::QuarterTone(a) => a.ascii_symbol(),
            Self::EighthTone(a) => a.ascii_symbol(),
            Self::Sagittal(a) => a.ascii_symbol(),
        }
    }

    pub fn chinese_name(&self) -> &'static str {
        match self {
            Self::QuarterTone(a) => a.chinese_name(),
            Self::EighthTone(a) => a.chinese_name(),
            Self::Sagittal(a) => a.chinese_name(),
        }
    }

    pub fn from_cents_nearest(cents: f64, system: AccidentalSystem) -> Self {
        match system {
            AccidentalSystem::QuarterTone => {
                Self::QuarterTone(QuarterToneAccidental::from_cents_nearest(cents))
            }
            AccidentalSystem::EighthTone => {
                Self::EighthTone(EighthToneAccidental::from_cents_nearest(cents))
            }
            AccidentalSystem::SagittalSpartan => {
                Self::Sagittal(SagittalAccidental::from_cents_nearest(cents))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicrotonalPitchSpelling {
    pub letter: DiatonicLetter,
    pub accidental: MicrotonalAccidental,
    pub octave: i32,
    pub residual_cents: f64,
}

impl MicrotonalPitchSpelling {
    pub fn format_label(&self) -> String {
        let base = format!(
            "{}{}{}",
            self.letter.label(),
            self.accidental.ascii_symbol(),
            self.octave
        );
        if self.residual_cents.abs() >= 0.05 {
            format!("{base} ({:+.1}c)", self.residual_cents)
        } else {
            base
        }
    }
}

pub fn spell_cents(
    cents_from_c0: f64,
    system: AccidentalSystem,
) -> Result<MicrotonalPitchSpelling, MicrotonalError> {
    if !cents_from_c0.is_finite() {
        return Err(MicrotonalError::InvalidCentsValue {
            cents: cents_from_c0,
        });
    }

    let base_octave = (cents_from_c0 / CENTS_PER_OCTAVE).floor() as i32;
    let mut best_spelling: Option<MicrotonalPitchSpelling> = None;
    let mut best_abs_residual = f64::INFINITY;
    let mut best_abs_accidental = f64::INFINITY;

    for octave_shift in -1..=1 {
        let octave = base_octave + octave_shift;
        for letter in DiatonicLetter::all() {
            let letter_cents = f64::from(octave) * CENTS_PER_OCTAVE + letter.base_cents();
            let offset = cents_from_c0 - letter_cents;
            if offset.abs() > 150.0 {
                continue;
            }
            let accidental = MicrotonalAccidental::from_cents_nearest(offset, system);
            let residual = offset - accidental.cents();
            let abs_res = residual.abs();
            let abs_acc = accidental.cents().abs();
            let is_better = abs_res + 1e-9 < best_abs_residual
                || ((abs_res - best_abs_residual).abs() <= 1e-9
                    && abs_acc + 1e-9 < best_abs_accidental);
            if is_better {
                best_abs_residual = abs_res;
                best_abs_accidental = abs_acc;
                best_spelling = Some(MicrotonalPitchSpelling {
                    letter,
                    accidental,
                    octave,
                    residual_cents: residual,
                });
            }
        }
    }

    match best_spelling {
        Some(spelling) => Ok(spelling),
        None => Err(MicrotonalError::InvalidCentsValue {
            cents: cents_from_c0,
        }),
    }
}

pub fn spell_edo_step(
    edo: EdoSystem,
    step_from_c0: i32,
    system: AccidentalSystem,
) -> Result<MicrotonalPitchSpelling, MicrotonalError> {
    spell_cents(edo.step_to_cents(step_from_c0), system)
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn checked_pow_u128(base: u128, exp: u32) -> Result<u128, MicrotonalError> {
    let mut acc: u128 = 1;
    let mut b = base;
    let mut e = exp;
    while e > 0 {
        if e & 1 == 1 {
            acc = match acc.checked_mul(b) {
                Some(v) => v,
                None => return Err(MicrotonalError::RatioOverflow),
            };
        }
        e >>= 1;
        if e > 0 {
            b = match b.checked_mul(b) {
                Some(v) => v,
                None => return Err(MicrotonalError::RatioOverflow),
            };
        }
    }
    Ok(acc)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct JustRatio {
    numerator: u128,
    denominator: u128,
}

impl JustRatio {
    pub fn new(numerator: u128, denominator: u128) -> Result<Self, MicrotonalError> {
        if numerator == 0 || denominator == 0 {
            return Err(MicrotonalError::InvalidRatio {
                numerator,
                denominator,
            });
        }
        let g = gcd_u128(numerator, denominator);
        Ok(Self {
            numerator: numerator / g,
            denominator: denominator / g,
        })
    }

    pub fn numerator(&self) -> u128 {
        self.numerator
    }

    pub fn denominator(&self) -> u128 {
        self.denominator
    }

    pub fn to_f64(&self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    pub fn to_cents(&self) -> f64 {
        CENTS_PER_OCTAVE * self.to_f64().log2()
    }

    pub fn octave_reduced(&self) -> Result<Self, MicrotonalError> {
        let mut num = self.numerator;
        let mut den = self.denominator;
        while num < den {
            num = match num.checked_mul(2) {
                Some(v) => v,
                None => return Err(MicrotonalError::RatioOverflow),
            };
        }
        while num >= den.saturating_mul(2) {
            if num.is_multiple_of(2) {
                num /= 2;
            } else {
                den = match den.checked_mul(2) {
                    Some(v) => v,
                    None => return Err(MicrotonalError::RatioOverflow),
                };
            }
        }
        Self::new(num, den)
    }

    pub fn multiply(&self, other: Self) -> Result<Self, MicrotonalError> {
        let g1 = gcd_u128(self.numerator, other.denominator);
        let g2 = gcd_u128(other.numerator, self.denominator);
        let num = match (self.numerator / g1).checked_mul(other.numerator / g2) {
            Some(v) => v,
            None => return Err(MicrotonalError::RatioOverflow),
        };
        let den = match (self.denominator / g2).checked_mul(other.denominator / g1) {
            Some(v) => v,
            None => return Err(MicrotonalError::RatioOverflow),
        };
        Self::new(num, den)
    }

    pub fn divide(&self, other: Self) -> Result<Self, MicrotonalError> {
        let inv = Self {
            numerator: other.denominator,
            denominator: other.numerator,
        };
        self.multiply(inv)
    }

    pub fn tenney_height(&self) -> f64 {
        (self.numerator as f64).log2() + (self.denominator as f64).log2()
    }

    pub fn benedetti_height(&self) -> Result<u128, MicrotonalError> {
        match self.numerator.checked_mul(self.denominator) {
            Some(v) => Ok(v),
            None => Err(MicrotonalError::RatioOverflow),
        }
    }
}

impl fmt::Display for JustRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct JiLatticeCoord {
    pub octaves: i32,
    pub fifths: i32,
    pub thirds: i32,
    pub sevenths: i32,
}

impl JiLatticeCoord {
    pub fn new(octaves: i32, fifths: i32, thirds: i32, sevenths: i32) -> Self {
        Self {
            octaves,
            fifths,
            thirds,
            sevenths,
        }
    }

    pub fn octave_reduced(fifths: i32, thirds: i32, sevenths: i32) -> Self {
        let log2_val = f64::from(fifths) * 3.0_f64.log2()
            + f64::from(thirds) * 5.0_f64.log2()
            + f64::from(sevenths) * 7.0_f64.log2();
        let octaves = -(log2_val.floor() as i32);
        Self {
            octaves,
            fifths,
            thirds,
            sevenths,
        }
    }

    pub fn unison() -> Self {
        Self::new(0, 0, 0, 0)
    }

    pub fn perfect_fifth() -> Self {
        Self::new(-1, 1, 0, 0)
    }

    pub fn perfect_fourth() -> Self {
        Self::new(2, -1, 0, 0)
    }

    pub fn major_third() -> Self {
        Self::new(-2, 0, 1, 0)
    }

    pub fn minor_third() -> Self {
        Self::new(1, 1, -1, 0)
    }

    pub fn harmonic_seventh() -> Self {
        Self::new(-2, 0, 0, 1)
    }

    pub fn septimal_tritone() -> Self {
        Self::new(0, 0, -1, 1)
    }

    pub fn syntonic_comma() -> Self {
        Self::new(-4, 4, -1, 0)
    }

    pub fn septimal_comma() -> Self {
        Self::new(6, -2, 0, -1)
    }

    pub fn pythagorean_comma() -> Self {
        Self::new(-19, 12, 0, 0)
    }

    pub fn lesser_diesis() -> Self {
        Self::new(7, 0, -3, 0)
    }

    pub fn octave() -> Self {
        Self::new(1, 0, 0, 0)
    }

    pub fn to_ratio(&self) -> Result<JustRatio, MicrotonalError> {
        let primes = [
            (2_u128, self.octaves),
            (3_u128, self.fifths),
            (5_u128, self.thirds),
            (7_u128, self.sevenths),
        ];
        let mut num: u128 = 1;
        let mut den: u128 = 1;
        for (prime, exp) in primes {
            if exp > 0 {
                let factor = checked_pow_u128(prime, exp as u32)?;
                num = match num.checked_mul(factor) {
                    Some(v) => v,
                    None => return Err(MicrotonalError::RatioOverflow),
                };
            } else if exp < 0 {
                let factor = checked_pow_u128(prime, exp.unsigned_abs())?;
                den = match den.checked_mul(factor) {
                    Some(v) => v,
                    None => return Err(MicrotonalError::RatioOverflow),
                };
            }
        }
        JustRatio::new(num, den)
    }

    pub fn to_cents(&self) -> f64 {
        CENTS_PER_OCTAVE
            * (f64::from(self.octaves)
                + f64::from(self.fifths) * 3.0_f64.log2()
                + f64::from(self.thirds) * 5.0_f64.log2()
                + f64::from(self.sevenths) * 7.0_f64.log2())
    }

    pub fn octave_reduced_cents(&self) -> f64 {
        let raw = self.to_cents().rem_euclid(CENTS_PER_OCTAVE);
        if (raw - CENTS_PER_OCTAVE).abs() < 1e-12 {
            0.0
        } else {
            raw
        }
    }

    pub fn add(&self, other: Self) -> Self {
        Self {
            octaves: self.octaves.saturating_add(other.octaves),
            fifths: self.fifths.saturating_add(other.fifths),
            thirds: self.thirds.saturating_add(other.thirds),
            sevenths: self.sevenths.saturating_add(other.sevenths),
        }
    }

    pub fn sub(&self, other: Self) -> Self {
        Self {
            octaves: self.octaves.saturating_sub(other.octaves),
            fifths: self.fifths.saturating_sub(other.fifths),
            thirds: self.thirds.saturating_sub(other.thirds),
            sevenths: self.sevenths.saturating_sub(other.sevenths),
        }
    }

    pub fn negate(&self) -> Self {
        Self {
            octaves: self.octaves.saturating_neg(),
            fifths: self.fifths.saturating_neg(),
            thirds: self.thirds.saturating_neg(),
            sevenths: self.sevenths.saturating_neg(),
        }
    }

    pub fn scale(&self, factor: i32) -> Self {
        Self {
            octaves: self.octaves.saturating_mul(factor),
            fifths: self.fifths.saturating_mul(factor),
            thirds: self.thirds.saturating_mul(factor),
            sevenths: self.sevenths.saturating_mul(factor),
        }
    }

    pub fn manhattan_distance(&self, other: Self) -> u32 {
        self.octaves
            .abs_diff(other.octaves)
            .saturating_add(self.fifths.abs_diff(other.fifths))
            .saturating_add(self.thirds.abs_diff(other.thirds))
            .saturating_add(self.sevenths.abs_diff(other.sevenths))
    }

    pub fn prime_limit(&self) -> u8 {
        if self.sevenths != 0 {
            7
        } else if self.thirds != 0 {
            5
        } else if self.fifths != 0 {
            3
        } else if self.octaves != 0 {
            2
        } else {
            1
        }
    }

    pub fn format_monzo(&self) -> String {
        format!(
            "|{} {} {} {}>",
            self.octaves, self.fifths, self.thirds, self.sevenths
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdoApproximation {
    pub divisions: u16,
    pub step: i32,
    pub target_cents: f64,
    pub edo_cents: f64,
    pub error_cents: f64,
    pub abs_error_cents: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdoPrimeMapping {
    pub divisions: u16,
    pub octave_steps: i32,
    pub fifth_steps: i32,
    pub fifth_error_cents: f64,
    pub major_third_steps: i32,
    pub major_third_error_cents: f64,
    pub harmonic_seventh_steps: i32,
    pub harmonic_seventh_error_cents: f64,
    pub rms_error_cents: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdoTemperamentSummary {
    pub divisions: u16,
    pub max_abs_error_cents: f64,
    pub mean_abs_error_cents: f64,
    pub rms_error_cents: f64,
    pub approximations: Vec<EdoApproximation>,
}

pub fn compare_edos_for_intervals(
    edo_divisions: &[u16],
    intervals: &[JiLatticeCoord],
) -> Result<BTreeMap<u16, EdoTemperamentSummary>, MicrotonalError> {
    if edo_divisions.is_empty() {
        return Err(MicrotonalError::EmptyEdoComparisonList);
    }
    if intervals.is_empty() {
        return Err(MicrotonalError::EmptyIntervalList);
    }

    let mut result = BTreeMap::new();
    for &div in edo_divisions {
        let edo = EdoSystem::new(div)?;
        let mut approximations = Vec::with_capacity(intervals.len());
        let mut max_abs = 0.0_f64;
        let mut sum_abs = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        for &coord in intervals {
            let approx = edo.approximate_ji_coord(coord)?;
            if approx.abs_error_cents > max_abs {
                max_abs = approx.abs_error_cents;
            }
            sum_abs += approx.abs_error_cents;
            sum_sq += approx.error_cents * approx.error_cents;
            approximations.push(approx);
        }
        let count = intervals.len() as f64;
        result.insert(
            div,
            EdoTemperamentSummary {
                divisions: div,
                max_abs_error_cents: max_abs,
                mean_abs_error_cents: sum_abs / count,
                rms_error_cents: (sum_sq / count).sqrt(),
                approximations,
            },
        );
    }
    Ok(result)
}

pub fn find_best_edo(
    edo_divisions: &[u16],
    intervals: &[JiLatticeCoord],
) -> Result<u16, MicrotonalError> {
    let summaries = compare_edos_for_intervals(edo_divisions, intervals)?;
    let mut best_div: Option<u16> = None;
    let mut best_rms = f64::INFINITY;
    for (div, summary) in summaries {
        if summary.rms_error_cents < best_rms {
            best_rms = summary.rms_error_cents;
            best_div = Some(div);
        }
    }
    match best_div {
        Some(div) => Ok(div),
        None => Err(MicrotonalError::EmptyEdoComparisonList),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningTableEntry {
    pub degree: u16,
    pub cents: f64,
    pub ratio: f64,
    pub frequency_hz: f64,
    pub spelling: MicrotonalPitchSpelling,
    pub ji_reference: Option<JiLatticeCoord>,
    pub ji_error_cents: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardMappingSpec {
    pub map_size: u16,
    pub first_midi_note: u8,
    pub last_midi_note: u8,
    pub middle_note: u8,
    pub reference_note: u8,
    pub reference_frequency_hz: f64,
    pub formal_octave_degree: u16,
}

impl KeyboardMappingSpec {
    pub fn linear_default(
        scale_size: u16,
        reference: ReferencePitch,
    ) -> Result<Self, MicrotonalError> {
        if scale_size == 0 {
            return Err(MicrotonalError::InvalidKbmMapping {
                message: String::from("音阶规模必须大于零"),
            });
        }
        if reference.midi_note > 127 {
            return Err(MicrotonalError::InvalidMidiNote {
                note: reference.midi_note,
            });
        }
        if !reference.frequency_hz.is_finite() || reference.frequency_hz <= 0.0 {
            return Err(MicrotonalError::InvalidFrequencyHz {
                frequency_hz: reference.frequency_hz,
            });
        }
        Ok(Self {
            map_size: scale_size,
            first_midi_note: 0,
            last_midi_note: 127,
            middle_note: 60,
            reference_note: reference.midi_note,
            reference_frequency_hz: reference.frequency_hz,
            formal_octave_degree: scale_size,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiTuningEntry {
    pub midi_note: u8,
    pub scale_degree: u16,
    pub octave_offset: i32,
    pub frequency_hz: f64,
    pub cents_from_c0: f64,
    pub mts_bytes: [u8; 3],
}

fn frequency_to_mts_bytes(frequency_hz: f64) -> [u8; 3] {
    let midi_float = 69.0 + 12.0 * (frequency_hz / 440.0).log2();
    let clamped = midi_float.clamp(0.0, 127.9999);
    let semitone = clamped.floor() as u8;
    let frac = clamped - f64::from(semitone);
    let ticks = (frac * 16384.0).round().clamp(0.0, 16383.0) as u16;
    let msb = ((ticks >> 7) & 0x7F) as u8;
    let lsb = (ticks & 0x7F) as u8;
    [semitone, msb, lsb]
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningTable {
    pub name: String,
    pub description: String,
    pub divisions_per_octave: Option<u16>,
    pub reference_pitch: ReferencePitch,
    pub entries: Vec<TuningTableEntry>,
    pub metadata: BTreeMap<String, String>,
}

impl TuningTable {
    pub fn from_edo(
        edo: EdoSystem,
        reference: ReferencePitch,
        accidental_system: AccidentalSystem,
    ) -> Result<Self, MicrotonalError> {
        let c4_hz = reference.c4_frequency_hz();
        let mut entries = Vec::with_capacity(usize::from(edo.divisions()) + 1);
        for degree in 0..=edo.divisions() {
            let cents = edo.step_to_cents(i32::from(degree));
            let ratio = edo.step_to_ratio(i32::from(degree));
            let frequency_hz = c4_hz * ratio;
            let spelling = spell_cents(4800.0 + cents, accidental_system)?;
            entries.push(TuningTableEntry {
                degree,
                cents,
                ratio,
                frequency_hz,
                spelling,
                ji_reference: None,
                ji_error_cents: None,
            });
        }
        let mut metadata = BTreeMap::new();
        metadata.insert(String::from("体系"), format!("{}-EDO", edo.divisions()));
        metadata.insert(
            String::from("步长音分"),
            format!("{:.4}", edo.step_size_cents()),
        );
        Ok(Self {
            name: format!("edo_{}", edo.divisions()),
            description: format!("{} 等分八度调律表", edo.divisions()),
            divisions_per_octave: Some(edo.divisions()),
            reference_pitch: reference,
            entries,
            metadata,
        })
    }

    pub fn from_ji_coords(
        name: impl Into<String>,
        description: impl Into<String>,
        coords: &[JiLatticeCoord],
        reference: ReferencePitch,
        accidental_system: AccidentalSystem,
    ) -> Result<Self, MicrotonalError> {
        if coords.is_empty() {
            return Err(MicrotonalError::EmptyTuningTable);
        }
        let c4_hz = reference.c4_frequency_hz();
        let mut sorted: Vec<(f64, JiLatticeCoord)> = coords
            .iter()
            .copied()
            .map(|c| (c.octave_reduced_cents(), c))
            .collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut entries = Vec::with_capacity(sorted.len() + 1);
        for (idx, (cents, coord)) in sorted.into_iter().enumerate() {
            let ratio = 2.0_f64.powf(cents / CENTS_PER_OCTAVE);
            let frequency_hz = c4_hz * ratio;
            let spelling = spell_cents(4800.0 + cents, accidental_system)?;
            entries.push(TuningTableEntry {
                degree: idx as u16,
                cents,
                ratio,
                frequency_hz,
                spelling,
                ji_reference: Some(coord),
                ji_error_cents: Some(0.0),
            });
        }
        let octave_degree = entries.len() as u16;
        let octave_spelling = spell_cents(6000.0, accidental_system)?;
        entries.push(TuningTableEntry {
            degree: octave_degree,
            cents: CENTS_PER_OCTAVE,
            ratio: 2.0,
            frequency_hz: c4_hz * 2.0,
            spelling: octave_spelling,
            ji_reference: Some(JiLatticeCoord::octave()),
            ji_error_cents: Some(0.0),
        });

        let mut metadata = BTreeMap::new();
        metadata.insert(String::from("体系"), String::from("纯律晶格"));
        metadata.insert(String::from("音级数"), octave_degree.to_string());

        Ok(Self {
            name: name.into(),
            description: description.into(),
            divisions_per_octave: None,
            reference_pitch: reference,
            entries,
            metadata,
        })
    }

    pub fn distinct_pitch_classes(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for entry in &self.entries {
            set.insert(format!(
                "{}{}",
                entry.spelling.letter.label(),
                entry.spelling.accidental.ascii_symbol()
            ));
        }
        set
    }

    pub fn export_scala_scl(&self) -> Result<String, MicrotonalError> {
        let non_zero: Vec<&TuningTableEntry> =
            self.entries.iter().filter(|e| e.cents > 0.0).collect();
        if non_zero.is_empty() {
            return Err(MicrotonalError::EmptyTuningTable);
        }
        let mut out = String::new();
        out.push_str(&format!("! {}.scl\n", self.name));
        out.push_str(&format!("{}\n", self.description));
        out.push_str(&format!(" {}\n", non_zero.len()));
        out.push_str("!\n");
        for entry in non_zero {
            out.push_str(&format!(" {:.6}\n", entry.cents));
        }
        Ok(out)
    }

    pub fn export_scala_kbm(
        &self,
        mapping: &KeyboardMappingSpec,
    ) -> Result<String, MicrotonalError> {
        if mapping.map_size == 0 {
            return Err(MicrotonalError::InvalidKbmMapping {
                message: String::from("映射表大小不能为零"),
            });
        }
        if mapping.first_midi_note > mapping.last_midi_note || mapping.last_midi_note > 127 {
            return Err(MicrotonalError::InvalidKbmMapping {
                message: String::from("MIDI 起止音符范围不合法"),
            });
        }
        if mapping.middle_note > 127 || mapping.reference_note > 127 {
            return Err(MicrotonalError::InvalidKbmMapping {
                message: String::from("基准音符或参考音符超出 MIDI 0 至 127 范围"),
            });
        }
        if !mapping.reference_frequency_hz.is_finite() || mapping.reference_frequency_hz <= 0.0 {
            return Err(MicrotonalError::InvalidFrequencyHz {
                frequency_hz: mapping.reference_frequency_hz,
            });
        }

        let mut out = String::new();
        out.push_str(&format!("! {}.kbm\n", self.name));
        out.push_str(&format!("{}\n", mapping.map_size));
        out.push_str(&format!("{}\n", mapping.first_midi_note));
        out.push_str(&format!("{}\n", mapping.last_midi_note));
        out.push_str(&format!("{}\n", mapping.middle_note));
        out.push_str(&format!("{}\n", mapping.reference_note));
        out.push_str(&format!("{:.6}\n", mapping.reference_frequency_hz));
        out.push_str(&format!("{}\n", mapping.formal_octave_degree));
        for deg in 0..mapping.map_size {
            out.push_str(&format!("{deg}\n"));
        }
        Ok(out)
    }

    pub fn export_midi_128_table(
        &self,
        root_midi_note: u8,
    ) -> Result<BTreeMap<u8, MidiTuningEntry>, MicrotonalError> {
        if root_midi_note > 127 {
            return Err(MicrotonalError::InvalidMidiNote {
                note: root_midi_note,
            });
        }
        let scale_degrees: Vec<&TuningTableEntry> = self
            .entries
            .iter()
            .filter(|e| e.cents < CENTS_PER_OCTAVE - 1e-9)
            .collect();
        if scale_degrees.is_empty() {
            return Err(MicrotonalError::EmptyTuningTable);
        }

        let period_cents = self.entries.last().map_or(CENTS_PER_OCTAVE, |e| {
            if e.cents > 0.0 {
                e.cents
            } else {
                CENTS_PER_OCTAVE
            }
        });
        let period_len = scale_degrees.len() as i32;
        let root_c_cents =
            f64::from(root_midi_note).saturating_sub_f64_compat(12.0) * CENTS_PER_SEMITONE;
        let root_hz =
            self.reference_pitch.c0_frequency_hz() * 2.0_f64.powf(root_c_cents / CENTS_PER_OCTAVE);

        let mut table = BTreeMap::new();
        for midi_note in 0_u8..=127_u8 {
            let rel = i32::from(midi_note) - i32::from(root_midi_note);
            let octave_offset = rel.div_euclid(period_len);
            let deg_idx = rel.rem_euclid(period_len) as usize;
            let deg_cents = scale_degrees[deg_idx].cents;
            let total_cents = f64::from(octave_offset) * period_cents + deg_cents;
            let frequency_hz = root_hz * 2.0_f64.powf(total_cents / CENTS_PER_OCTAVE);
            let cents_from_c0 = root_c_cents + total_cents;
            table.insert(
                midi_note,
                MidiTuningEntry {
                    midi_note,
                    scale_degree: deg_idx as u16,
                    octave_offset,
                    frequency_hz,
                    cents_from_c0,
                    mts_bytes: frequency_to_mts_bytes(frequency_hz),
                },
            );
        }
        Ok(table)
    }

    pub fn export_tsv(&self) -> String {
        let mut out = String::from(
            "degree\tcents\tratio\tfrequency_hz\tspelling\tji_monzo\tji_error_cents\n",
        );
        for entry in &self.entries {
            let monzo = match entry.ji_reference {
                Some(coord) => coord.format_monzo(),
                None => String::from("-"),
            };
            let err_str = match entry.ji_error_cents {
                Some(e) => format!("{e:+.4}"),
                None => String::from("-"),
            };
            out.push_str(&format!(
                "{}\t{:.4}\t{:.6}\t{:.4}\t{}\t{}\t{}\n",
                entry.degree,
                entry.cents,
                entry.ratio,
                entry.frequency_hz,
                entry.spelling.format_label(),
                monzo,
                err_str
            ));
        }
        out
    }
}

trait SaturatingSubF64Compat {
    fn saturating_sub_f64_compat(self, rhs: f64) -> f64;
}

impl SaturatingSubF64Compat for f64 {
    fn saturating_sub_f64_compat(self, rhs: f64) -> f64 {
        self - rhs
    }
}

#[cfg(test)]
mod tests;
