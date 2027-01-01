use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_DB: f64 = -60.0;
const MAX_DB: f64 = 12.0;
const MIN_APERTURE_SP: f64 = 0.4;
const MAX_APERTURE_SP: f64 = 3.0;
const MIN_CURVE_EXP: f64 = 0.25;
const MAX_CURVE_EXP: f64 = 4.0;
const MIN_NIENTE_RADIUS_SP: f64 = 0.15;
const MAX_NIENTE_RADIUS_SP: f64 = 0.60;
const MIN_OPEN_GAP_SP: f64 = 0.10;
const MAX_OPEN_GAP_SP: f64 = 1.20;
const MIN_CLEARANCE_SP: f64 = 0.25;
const DEFAULT_STAFF_LINES: u8 = 5;
const DEFAULT_LINE_THICKNESS_SP: f64 = 0.16;
const DEFAULT_MIN_SPAN_WIDTH_SP: f64 = 1.80;
const DEFAULT_MAX_LIFT_SP: f64 = 3.00;
const DEFAULT_LIFT_STEP_SP: f64 = 0.35;
const DEFAULT_MAX_LIFT_ROUNDS: u8 = 8;
const DEFAULT_ANCHOR_PAD_SP: f64 = 0.45;
const DEFAULT_BREAK_TAIL_EXTEND_SP: f64 = 0.60;
const DEFAULT_BREAK_LEAD_IN_SP: f64 = 0.50;
const DEFAULT_VERTICAL_GAP_SP: f64 = 0.90;
const MIN_LINEAR_GAIN_DB_FLOOR: f64 = 1.0e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum DynamicHairpinError {
    InvalidStaffSpace(f64),
    InvalidOpeningAperture(f64),
    InvalidSpanTicks { start_tick: u64, end_tick: u64 },
    InvalidSpanX { start_x_sp: f64, end_x_sp: f64 },
    InvalidTickQuery { tick: u64 },
    InvalidLevelDb(f64),
    InvalidCurveExponent(f64),
    InvalidMidiValue(u8),
    InvalidTipParameter(f64),
    InvalidObstacleRect,
    EmptySystemBreaks,
    DuplicateSpanId(u64),
    NonMonotonicBreak { prev_tick: u64, next_tick: u64 },
    InvalidDynamicSymbol(String),
    InvalidCrescendoRange { start_db: f64, end_db: f64 },
    InvalidDiminuendoRange { start_db: f64, end_db: f64 },
    InvalidStaffLineCount(u8),
    InvalidAnchorClearance(f64),
    InvalidGainEnvelopePoints,
    InvalidStepTicks(u64),
    InvalidLinearGain(f64),
    MismatchedStaffOrVoice,
    InvalidLiftConfig,
}

impl fmt::Display for DynamicHairpinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStaffSpace(v) => write!(f, "无效的谱线间距数值：{v}"),
            Self::InvalidOpeningAperture(v) => {
                write!(f, "楔形线开口高度超出允许范围（0.4..=3.0 sp）：{v}")
            }
            Self::InvalidSpanTicks {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "跨度起止时刻非法：起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::InvalidSpanX {
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "跨度水平坐标非法：起点 {start_x_sp} 必须小于终点 {end_x_sp}"
                )
            }
            Self::InvalidTickQuery { tick } => write!(f, "查询时刻超出有效范围：{tick}"),
            Self::InvalidLevelDb(db) => write!(f, "力度分贝值超出范围（-60.0..=12.0 dB）：{db}"),
            Self::InvalidCurveExponent(exp) => {
                write!(f, "包络曲线指数超出范围（0.25..=4.0）：{exp}")
            }
            Self::InvalidMidiValue(v) => write!(f, "MIDI 力度或表情值超出范围（0..=127）：{v}"),
            Self::InvalidTipParameter(v) => write!(f, "楔形线端点参数非法：{v}"),
            Self::InvalidObstacleRect => write!(f, "避让障碍矩形坐标非法或存在非有限数值"),
            Self::EmptySystemBreaks => write!(f, "跨行切分列表不能为空"),
            Self::DuplicateSpanId(id) => write!(f, "存在重复的楔形线跨度编号：{id}"),
            Self::NonMonotonicBreak {
                prev_tick,
                next_tick,
            } => {
                write!(
                    f,
                    "谱行切分时刻未单调递增：前序 {prev_tick} 晚于后续 {next_tick}"
                )
            }
            Self::InvalidDynamicSymbol(sym) => write!(f, "无法识别的力度记号：{sym}"),
            Self::InvalidCrescendoRange { start_db, end_db } => {
                write!(
                    f,
                    "渐强区间分贝值必须不递减：起始 {start_db} dB，结束 {end_db} dB"
                )
            }
            Self::InvalidDiminuendoRange { start_db, end_db } => {
                write!(
                    f,
                    "渐弱区间分贝值必须不递增：起始 {start_db} dB，结束 {end_db} dB"
                )
            }
            Self::InvalidStaffLineCount(n) => write!(f, "五线谱线数非法（须在 1..=8）：{n}"),
            Self::InvalidAnchorClearance(v) => {
                write!(f, "力度记号避让间距非法（须不小于 0.25 sp）：{v}")
            }
            Self::InvalidGainEnvelopePoints => write!(f, "回放增益包络采样点为空或未按时刻递增"),
            Self::InvalidStepTicks(step) => write!(f, "包络采样步长必须大于 0：{step}"),
            Self::InvalidLinearGain(g) => write!(f, "线性增益值必须为有限非负数：{g}"),
            Self::MismatchedStaffOrVoice => write!(f, "力度记号与楔形线的谱表或声部不一致"),
            Self::InvalidLiftConfig => write!(f, "避让抬升参数非法，请检查步长与上限配置"),
        }
    }
}

impl Error for DynamicHairpinError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicLevel {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Fp,
    Sfz,
    Rfz,
    SubitoP,
    SubitoF,
}

impl DynamicLevel {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Fp => "fp",
            Self::Sfz => "sfz",
            Self::Rfz => "rfz",
            Self::SubitoP => "sub. p",
            Self::SubitoF => "sub. f",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ppp => "极弱",
            Self::Pp => "很弱",
            Self::P => "弱",
            Self::Mp => "中弱",
            Self::Mf => "中强",
            Self::F => "强",
            Self::Ff => "很强",
            Self::Fff => "极强",
            Self::Fp => "强后即弱",
            Self::Sfz => "突强",
            Self::Rfz => "渐强突击",
            Self::SubitoP => "突然转弱",
            Self::SubitoF => "突然转强",
        }
    }

    pub fn parse_symbol(raw: &str) -> Result<Self, DynamicHairpinError> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "ppp" => Ok(Self::Ppp),
            "pp" => Ok(Self::Pp),
            "p" => Ok(Self::P),
            "mp" => Ok(Self::Mp),
            "mf" => Ok(Self::Mf),
            "f" => Ok(Self::F),
            "ff" => Ok(Self::Ff),
            "fff" => Ok(Self::Fff),
            "fp" => Ok(Self::Fp),
            "sfz" => Ok(Self::Sfz),
            "rfz" => Ok(Self::Rfz),
            "sub. p" | "sub.p" | "subitop" => Ok(Self::SubitoP),
            "sub. f" | "sub.f" | "subitof" => Ok(Self::SubitoF),
            _ => Err(DynamicHairpinError::InvalidDynamicSymbol(raw.to_string())),
        }
    }

    pub fn default_db(self) -> f64 {
        match self {
            Self::Ppp => -30.0,
            Self::Pp => -24.0,
            Self::P => -18.0,
            Self::Mp => -12.0,
            Self::Mf => -6.0,
            Self::F => -2.0,
            Self::Ff => 1.5,
            Self::Fff => 4.5,
            Self::Fp => -18.0,
            Self::Sfz => 3.0,
            Self::Rfz => 1.0,
            Self::SubitoP => -18.0,
            Self::SubitoF => -2.0,
        }
    }

    pub fn default_velocity(self) -> u8 {
        match self {
            Self::Ppp => 16,
            Self::Pp => 32,
            Self::P => 48,
            Self::Mp => 64,
            Self::Mf => 80,
            Self::F => 96,
            Self::Ff => 112,
            Self::Fff => 124,
            Self::Fp => 104,
            Self::Sfz => 120,
            Self::Rfz => 110,
            Self::SubitoP => 42,
            Self::SubitoF => 102,
        }
    }

    pub fn default_midi_cc11(self) -> u8 {
        match self {
            Self::Ppp => 18,
            Self::Pp => 34,
            Self::P => 52,
            Self::Mp => 68,
            Self::Mf => 84,
            Self::F => 100,
            Self::Ff => 115,
            Self::Fff => 127,
            Self::Fp => 52,
            Self::Sfz => 120,
            Self::Rfz => 112,
            Self::SubitoP => 50,
            Self::SubitoF => 100,
        }
    }

    pub fn base_width_sp(self) -> f64 {
        match self {
            Self::P | Self::F => 1.15,
            Self::Pp | Self::Mp | Self::Mf | Self::Ff | Self::Fp => 1.85,
            Self::Ppp | Self::Fff | Self::Sfz | Self::Rfz => 2.45,
            Self::SubitoP | Self::SubitoF => 3.60,
        }
    }

    pub fn is_instant_accent(self) -> bool {
        matches!(self, Self::Fp | Self::Sfz | Self::Rfz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicMarking {
    pub id: u64,
    pub tick: u64,
    pub x_sp: f64,
    pub staff_index: u16,
    pub voice_index: u8,
    pub level: DynamicLevel,
    pub custom_db: Option<f64>,
    pub custom_cc11: Option<u8>,
    pub above_staff: bool,
}

impl DynamicMarking {
    pub fn validate(&self) -> Result<(), DynamicHairpinError> {
        if !self.x_sp.is_finite() {
            return Err(DynamicHairpinError::InvalidStaffSpace(self.x_sp));
        }
        if let Some(db) = self.custom_db {
            validate_db(db)?;
        }
        if let Some(cc11) = self.custom_cc11
            && cc11 > 127
        {
            return Err(DynamicHairpinError::InvalidMidiValue(cc11));
        }
        Ok(())
    }

    pub fn effective_db(&self) -> Result<f64, DynamicHairpinError> {
        self.validate()?;
        Ok(self.custom_db.unwrap_or_else(|| self.level.default_db()))
    }

    pub fn effective_cc11(&self) -> Result<u8, DynamicHairpinError> {
        self.validate()?;
        if let Some(cc) = self.custom_cc11 {
            return Ok(cc);
        }
        if let Some(db) = self.custom_db {
            return db_to_midi_cc11(db);
        }
        Ok(self.level.default_midi_cc11())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairpinKind {
    Crescendo,
    Diminuendo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HairpinCurve {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { exponent: f64 },
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HairpinTip {
    Closed,
    NienteCircle { radius_sp: f64 },
    OpenGap { gap_sp: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinSpanSpec {
    pub id: u64,
    pub staff_index: u16,
    pub voice_index: u8,
    pub kind: HairpinKind,
    pub curve: HairpinCurve,
    pub start_tip: HairpinTip,
    pub end_tip: HairpinTip,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_db: f64,
    pub end_db: f64,
    pub opening_aperture_sp: f64,
    pub above_staff: bool,
    pub base_clearance_sp: f64,
}

impl HairpinSpanSpec {
    pub fn validate(&self) -> Result<(), DynamicHairpinError> {
        if self.start_tick >= self.end_tick {
            return Err(DynamicHairpinError::InvalidSpanTicks {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if !self.start_x_sp.is_finite()
            || !self.end_x_sp.is_finite()
            || self.start_x_sp >= self.end_x_sp
        {
            return Err(DynamicHairpinError::InvalidSpanX {
                start_x_sp: self.start_x_sp,
                end_x_sp: self.end_x_sp,
            });
        }
        if !self.opening_aperture_sp.is_finite()
            || !(MIN_APERTURE_SP..=MAX_APERTURE_SP).contains(&self.opening_aperture_sp)
        {
            return Err(DynamicHairpinError::InvalidOpeningAperture(
                self.opening_aperture_sp,
            ));
        }
        if !self.base_clearance_sp.is_finite() || self.base_clearance_sp < MIN_CLEARANCE_SP {
            return Err(DynamicHairpinError::InvalidAnchorClearance(
                self.base_clearance_sp,
            ));
        }
        validate_db(self.start_db)?;
        validate_db(self.end_db)?;
        match self.kind {
            HairpinKind::Crescendo if self.end_db < self.start_db => {
                return Err(DynamicHairpinError::InvalidCrescendoRange {
                    start_db: self.start_db,
                    end_db: self.end_db,
                });
            }
            HairpinKind::Diminuendo if self.end_db > self.start_db => {
                return Err(DynamicHairpinError::InvalidDiminuendoRange {
                    start_db: self.start_db,
                    end_db: self.end_db,
                });
            }
            _ => {}
        }
        validate_curve(self.curve)?;
        validate_tip(self.start_tip)?;
        validate_tip(self.end_tip)?;
        Ok(())
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn width_sp(&self) -> f64 {
        self.end_x_sp - self.start_x_sp
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinEngravingConfig {
    pub staff_line_count: u8,
    pub line_thickness_sp: f64,
    pub min_span_width_sp: f64,
    pub max_lift_sp: f64,
    pub lift_step_sp: f64,
    pub max_lift_rounds: u8,
    pub anchor_pad_sp: f64,
    pub break_tail_extend_sp: f64,
    pub break_lead_in_sp: f64,
    pub vertical_gap_sp: f64,
}

impl Default for HairpinEngravingConfig {
    fn default() -> Self {
        Self {
            staff_line_count: DEFAULT_STAFF_LINES,
            line_thickness_sp: DEFAULT_LINE_THICKNESS_SP,
            min_span_width_sp: DEFAULT_MIN_SPAN_WIDTH_SP,
            max_lift_sp: DEFAULT_MAX_LIFT_SP,
            lift_step_sp: DEFAULT_LIFT_STEP_SP,
            max_lift_rounds: DEFAULT_MAX_LIFT_ROUNDS,
            anchor_pad_sp: DEFAULT_ANCHOR_PAD_SP,
            break_tail_extend_sp: DEFAULT_BREAK_TAIL_EXTEND_SP,
            break_lead_in_sp: DEFAULT_BREAK_LEAD_IN_SP,
            vertical_gap_sp: DEFAULT_VERTICAL_GAP_SP,
        }
    }
}

impl HairpinEngravingConfig {
    pub fn validate(&self) -> Result<(), DynamicHairpinError> {
        if !(1..=8).contains(&self.staff_line_count) {
            return Err(DynamicHairpinError::InvalidStaffLineCount(
                self.staff_line_count,
            ));
        }
        if !self.line_thickness_sp.is_finite() || self.line_thickness_sp <= 0.0 {
            return Err(DynamicHairpinError::InvalidStaffSpace(
                self.line_thickness_sp,
            ));
        }
        if !self.min_span_width_sp.is_finite() || self.min_span_width_sp <= 0.0 {
            return Err(DynamicHairpinError::InvalidStaffSpace(
                self.min_span_width_sp,
            ));
        }
        if !self.max_lift_sp.is_finite()
            || self.max_lift_sp < 0.0
            || !self.lift_step_sp.is_finite()
            || self.lift_step_sp <= 0.0
        {
            return Err(DynamicHairpinError::InvalidLiftConfig);
        }
        if !self.anchor_pad_sp.is_finite() || self.anchor_pad_sp < 0.0 {
            return Err(DynamicHairpinError::InvalidAnchorClearance(
                self.anchor_pad_sp,
            ));
        }
        if !self.break_tail_extend_sp.is_finite()
            || self.break_tail_extend_sp < 0.0
            || !self.break_lead_in_sp.is_finite()
            || self.break_lead_in_sp < 0.0
            || !self.vertical_gap_sp.is_finite()
            || self.vertical_gap_sp < 0.0
        {
            return Err(DynamicHairpinError::InvalidStaffSpace(self.vertical_gap_sp));
        }
        Ok(())
    }

    pub fn staff_height_sp(&self) -> f64 {
        f64::from(self.staff_line_count.saturating_sub(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleRect {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl ObstacleRect {
    pub fn validate(&self) -> Result<(), DynamicHairpinError> {
        if !self.min_x_sp.is_finite()
            || !self.min_y_sp.is_finite()
            || !self.max_x_sp.is_finite()
            || !self.max_y_sp.is_finite()
            || self.min_x_sp > self.max_x_sp
            || self.min_y_sp > self.max_y_sp
        {
            return Err(DynamicHairpinError::InvalidObstacleRect);
        }
        Ok(())
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.min_x_sp < other.max_x_sp
            && self.max_x_sp > other.min_x_sp
            && self.min_y_sp < other.max_y_sp
            && self.max_y_sp > other.min_y_sp
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinLineSegment {
    pub x1_sp: f64,
    pub y1_sp: f64,
    pub x2_sp: f64,
    pub y2_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinGeometry {
    pub span_id: u64,
    pub upper_line: HairpinLineSegment,
    pub lower_line: HairpinLineSegment,
    pub baseline_y_sp: f64,
    pub lift_applied_sp: f64,
    pub niente_center: Option<(f64, f64, f64)>,
    pub collided_after_lift: bool,
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBreakSpec {
    pub system_index: u16,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinBreakSegment {
    pub span_id: u64,
    pub system_index: u16,
    pub part_index: u16,
    pub total_parts: u16,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_aperture_sp: f64,
    pub end_aperture_sp: f64,
    pub continues_from_prev: bool,
    pub continues_to_next: bool,
    pub start_db: f64,
    pub end_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainEnvelopePoint {
    pub tick: u64,
    pub db: f64,
    pub linear_gain: f64,
    pub midi_cc11: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainEnvelope {
    pub points: Vec<GainEnvelopePoint>,
}

fn validate_db(db: f64) -> Result<(), DynamicHairpinError> {
    if !db.is_finite() || !(MIN_DB..=MAX_DB).contains(&db) {
        return Err(DynamicHairpinError::InvalidLevelDb(db));
    }
    Ok(())
}

fn validate_curve(curve: HairpinCurve) -> Result<(), DynamicHairpinError> {
    match curve {
        HairpinCurve::Linear | HairpinCurve::SCurve => Ok(()),
        HairpinCurve::Exponential { exponent } | HairpinCurve::Logarithmic { exponent } => {
            if !exponent.is_finite() || !(MIN_CURVE_EXP..=MAX_CURVE_EXP).contains(&exponent) {
                return Err(DynamicHairpinError::InvalidCurveExponent(exponent));
            }
            Ok(())
        }
    }
}

fn validate_tip(tip: HairpinTip) -> Result<(), DynamicHairpinError> {
    match tip {
        HairpinTip::Closed => Ok(()),
        HairpinTip::NienteCircle { radius_sp } => {
            if !radius_sp.is_finite()
                || !(MIN_NIENTE_RADIUS_SP..=MAX_NIENTE_RADIUS_SP).contains(&radius_sp)
            {
                return Err(DynamicHairpinError::InvalidTipParameter(radius_sp));
            }
            Ok(())
        }
        HairpinTip::OpenGap { gap_sp } => {
            if !gap_sp.is_finite() || !(MIN_OPEN_GAP_SP..=MAX_OPEN_GAP_SP).contains(&gap_sp) {
                return Err(DynamicHairpinError::InvalidTipParameter(gap_sp));
            }
            Ok(())
        }
    }
}

fn tip_half_gap(tip: HairpinTip) -> f64 {
    match tip {
        HairpinTip::Closed | HairpinTip::NienteCircle { .. } => 0.0,
        HairpinTip::OpenGap { gap_sp } => gap_sp * 0.5,
    }
}

pub fn sample_hairpin_curve(curve: HairpinCurve, t: f64) -> Result<f64, DynamicHairpinError> {
    validate_curve(curve)?;
    if !t.is_finite() {
        return Err(DynamicHairpinError::InvalidStaffSpace(t));
    }
    let u = t.clamp(0.0, 1.0);
    let y = match curve {
        HairpinCurve::Linear => u,
        HairpinCurve::Exponential { exponent } => u.powf(exponent),
        HairpinCurve::Logarithmic { exponent } => 1.0 - (1.0 - u).powf(exponent),
        HairpinCurve::SCurve => u * u * (3.0 - 2.0 * u),
    };
    Ok(y.clamp(0.0, 1.0))
}

pub fn db_to_linear_gain(db: f64) -> Result<f64, DynamicHairpinError> {
    validate_db(db)?;
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_gain_to_db(gain: f64) -> Result<f64, DynamicHairpinError> {
    if !gain.is_finite() || gain < 0.0 {
        return Err(DynamicHairpinError::InvalidLinearGain(gain));
    }
    let safe = gain.max(MIN_LINEAR_GAIN_DB_FLOOR);
    Ok((20.0 * safe.log10()).clamp(MIN_DB, MAX_DB))
}

pub fn db_to_midi_cc11(db: f64) -> Result<u8, DynamicHairpinError> {
    validate_db(db)?;
    let ratio = ((db - MIN_DB) / (MAX_DB - MIN_DB)).clamp(0.0, 1.0);
    let val = (ratio * 127.0).round();
    Ok(val.clamp(0.0, 127.0) as u8)
}

pub fn evaluate_hairpin_db_at(
    spec: &HairpinSpanSpec,
    tick: u64,
) -> Result<f64, DynamicHairpinError> {
    spec.validate()?;
    let duration = spec.duration_ticks() as f64;
    let t = if tick <= spec.start_tick {
        0.0
    } else if tick >= spec.end_tick {
        1.0
    } else {
        (tick - spec.start_tick) as f64 / duration
    };
    let shaped = sample_hairpin_curve(spec.curve, t)?;
    Ok(spec.start_db + (spec.end_db - spec.start_db) * shaped)
}

pub fn evaluate_hairpin_gain_at(
    spec: &HairpinSpanSpec,
    tick: u64,
) -> Result<f64, DynamicHairpinError> {
    let db = evaluate_hairpin_db_at(spec, tick)?;
    db_to_linear_gain(db)
}

pub fn evaluate_hairpin_cc11_at(
    spec: &HairpinSpanSpec,
    tick: u64,
) -> Result<u8, DynamicHairpinError> {
    let db = evaluate_hairpin_db_at(spec, tick)?;
    db_to_midi_cc11(db)
}

pub fn align_hairpin_with_dynamics(
    spec: &HairpinSpanSpec,
    start_marking: Option<&DynamicMarking>,
    end_marking: Option<&DynamicMarking>,
    cfg: &HairpinEngravingConfig,
) -> Result<HairpinSpanSpec, DynamicHairpinError> {
    spec.validate()?;
    cfg.validate()?;
    let mut aligned = spec.clone();
    if let Some(start) = start_marking {
        start.validate()?;
        if start.staff_index != spec.staff_index || start.voice_index != spec.voice_index {
            return Err(DynamicHairpinError::MismatchedStaffOrVoice);
        }
        let half_w = start.level.base_width_sp() * 0.5;
        let shifted = start.x_sp + half_w + cfg.anchor_pad_sp;
        if shifted > aligned.start_x_sp {
            aligned.start_x_sp = shifted;
        }
    }
    if let Some(end) = end_marking {
        end.validate()?;
        if end.staff_index != spec.staff_index || end.voice_index != spec.voice_index {
            return Err(DynamicHairpinError::MismatchedStaffOrVoice);
        }
        let half_w = end.level.base_width_sp() * 0.5;
        let shifted = end.x_sp - half_w - cfg.anchor_pad_sp;
        if shifted < aligned.end_x_sp {
            aligned.end_x_sp = shifted;
        }
    }
    if aligned.end_x_sp - aligned.start_x_sp < cfg.min_span_width_sp {
        return Err(DynamicHairpinError::InvalidSpanX {
            start_x_sp: aligned.start_x_sp,
            end_x_sp: aligned.end_x_sp,
        });
    }
    aligned.validate()?;
    Ok(aligned)
}

pub fn layout_hairpin_geometry(
    spec: &HairpinSpanSpec,
    obstacles: &[ObstacleRect],
    cfg: &HairpinEngravingConfig,
) -> Result<HairpinGeometry, DynamicHairpinError> {
    spec.validate()?;
    cfg.validate()?;
    for rect in obstacles {
        rect.validate()?;
    }

    let half_open = spec.opening_aperture_sp * 0.5;
    let half_thick = cfg.line_thickness_sp * 0.5;
    let (start_half, end_half) = match spec.kind {
        HairpinKind::Crescendo => (tip_half_gap(spec.start_tip), half_open),
        HairpinKind::Diminuendo => (half_open, tip_half_gap(spec.end_tip)),
    };

    let base_y = if spec.above_staff {
        -(spec.base_clearance_sp + cfg.vertical_gap_sp + half_open)
    } else {
        cfg.staff_height_sp() + spec.base_clearance_sp + cfg.vertical_gap_sp + half_open
    };

    let dir = if spec.above_staff { -1.0 } else { 1.0 };
    let mut lift = 0.0;
    let mut collided = false;

    for round in 0..=cfg.max_lift_rounds {
        let current_y = base_y + dir * lift;
        let min_y = current_y - start_half.max(end_half) - half_thick;
        let max_y = current_y + start_half.max(end_half) + half_thick;
        let candidate = ObstacleRect {
            min_x_sp: spec.start_x_sp,
            min_y_sp: min_y,
            max_x_sp: spec.end_x_sp,
            max_y_sp: max_y,
        };
        let has_hit = obstacles.iter().any(|r| candidate.intersects(r));
        if !has_hit {
            collided = false;
            break;
        }
        collided = true;
        if round == cfg.max_lift_rounds || lift >= cfg.max_lift_sp {
            break;
        }
        lift = (lift + cfg.lift_step_sp).min(cfg.max_lift_sp);
    }

    let baseline_y_sp = base_y + dir * lift;
    let upper_line = HairpinLineSegment {
        x1_sp: spec.start_x_sp,
        y1_sp: baseline_y_sp - start_half,
        x2_sp: spec.end_x_sp,
        y2_sp: baseline_y_sp - end_half,
    };
    let lower_line = HairpinLineSegment {
        x1_sp: spec.start_x_sp,
        y1_sp: baseline_y_sp + start_half,
        x2_sp: spec.end_x_sp,
        y2_sp: baseline_y_sp + end_half,
    };

    let niente_center = match (spec.kind, spec.start_tip, spec.end_tip) {
        (HairpinKind::Crescendo, HairpinTip::NienteCircle { radius_sp }, _) => {
            Some((spec.start_x_sp, baseline_y_sp, radius_sp))
        }
        (HairpinKind::Diminuendo, _, HairpinTip::NienteCircle { radius_sp }) => {
            Some((spec.end_x_sp, baseline_y_sp, radius_sp))
        }
        _ => None,
    };

    let max_half = start_half.max(end_half);
    let min_x_sp = match niente_center {
        Some((cx, _, r)) => spec.start_x_sp.min(cx - r),
        None => spec.start_x_sp,
    };
    let max_x_sp = match niente_center {
        Some((cx, _, r)) => spec.end_x_sp.max(cx + r),
        None => spec.end_x_sp,
    };
    let extra_r = niente_center.map(|(_, _, r)| r).unwrap_or(0.0);
    let min_y_sp = baseline_y_sp - max_half.max(extra_r) - half_thick;
    let max_y_sp = baseline_y_sp + max_half.max(extra_r) + half_thick;

    Ok(HairpinGeometry {
        span_id: spec.id,
        upper_line,
        lower_line,
        baseline_y_sp,
        lift_applied_sp: lift,
        niente_center,
        collided_after_lift: collided,
        min_x_sp,
        min_y_sp,
        max_x_sp,
        max_y_sp,
    })
}

pub fn split_hairpin_across_systems(
    spec: &HairpinSpanSpec,
    systems: &[SystemBreakSpec],
    cfg: &HairpinEngravingConfig,
) -> Result<Vec<HairpinBreakSegment>, DynamicHairpinError> {
    spec.validate()?;
    cfg.validate()?;
    if systems.is_empty() {
        return Err(DynamicHairpinError::EmptySystemBreaks);
    }

    let mut prev_end_tick: Option<u64> = None;
    for sys in systems {
        if sys.start_tick >= sys.end_tick {
            return Err(DynamicHairpinError::InvalidSpanTicks {
                start_tick: sys.start_tick,
                end_tick: sys.end_tick,
            });
        }
        if !sys.start_x_sp.is_finite()
            || !sys.end_x_sp.is_finite()
            || sys.start_x_sp >= sys.end_x_sp
        {
            return Err(DynamicHairpinError::InvalidSpanX {
                start_x_sp: sys.start_x_sp,
                end_x_sp: sys.end_x_sp,
            });
        }
        if let Some(prev) = prev_end_tick
            && sys.start_tick < prev
        {
            return Err(DynamicHairpinError::NonMonotonicBreak {
                prev_tick: prev,
                next_tick: sys.start_tick,
            });
        }
        prev_end_tick = Some(sys.end_tick);
    }

    let mut matched = Vec::new();
    for sys in systems {
        let overlap_start = spec.start_tick.max(sys.start_tick);
        let overlap_end = spec.end_tick.min(sys.end_tick);
        if overlap_start < overlap_end {
            matched.push((sys, overlap_start, overlap_end));
        }
    }

    if matched.is_empty() {
        return Ok(Vec::new());
    }

    let total_parts = matched.len() as u16;
    let total_dur = spec.duration_ticks() as f64;
    let mut parts = Vec::with_capacity(matched.len());

    for (idx, (sys, seg_start_tick, seg_end_tick)) in matched.into_iter().enumerate() {
        let continues_from_prev = idx > 0;
        let continues_to_next = idx + 1 < total_parts as usize;

        let t0 = (seg_start_tick - spec.start_tick) as f64 / total_dur;
        let t1 = (seg_end_tick - spec.start_tick) as f64 / total_dur;

        let start_aperture_sp = match spec.kind {
            HairpinKind::Crescendo => spec.opening_aperture_sp * t0,
            HairpinKind::Diminuendo => spec.opening_aperture_sp * (1.0 - t0),
        };
        let end_aperture_sp = match spec.kind {
            HairpinKind::Crescendo => spec.opening_aperture_sp * t1,
            HairpinKind::Diminuendo => spec.opening_aperture_sp * (1.0 - t1),
        };

        let sys_dur = (sys.end_tick - sys.start_tick) as f64;
        let sys_w = sys.end_x_sp - sys.start_x_sp;
        let local_x0 =
            sys.start_x_sp + ((seg_start_tick - sys.start_tick) as f64 / sys_dur) * sys_w;
        let local_x1 = sys.start_x_sp + ((seg_end_tick - sys.start_tick) as f64 / sys_dur) * sys_w;

        let start_x_sp = if continues_from_prev {
            sys.start_x_sp - cfg.break_lead_in_sp
        } else {
            local_x0
        };
        let end_x_sp = if continues_to_next {
            sys.end_x_sp + cfg.break_tail_extend_sp
        } else {
            local_x1
        };

        let start_db = evaluate_hairpin_db_at(spec, seg_start_tick)?;
        let end_db = evaluate_hairpin_db_at(spec, seg_end_tick)?;

        parts.push(HairpinBreakSegment {
            span_id: spec.id,
            system_index: sys.system_index,
            part_index: idx as u16,
            total_parts,
            start_tick: seg_start_tick,
            end_tick: seg_end_tick,
            start_x_sp,
            end_x_sp,
            start_aperture_sp,
            end_aperture_sp,
            continues_from_prev,
            continues_to_next,
            start_db,
            end_db,
        });
    }

    Ok(parts)
}

pub fn build_gain_envelope(
    spec: &HairpinSpanSpec,
    step_ticks: u64,
) -> Result<GainEnvelope, DynamicHairpinError> {
    spec.validate()?;
    if step_ticks == 0 {
        return Err(DynamicHairpinError::InvalidStepTicks(step_ticks));
    }

    let mut points = Vec::new();
    let mut tick = spec.start_tick;
    while tick < spec.end_tick {
        let db = evaluate_hairpin_db_at(spec, tick)?;
        let linear_gain = db_to_linear_gain(db)?;
        let midi_cc11 = db_to_midi_cc11(db)?;
        points.push(GainEnvelopePoint {
            tick,
            db,
            linear_gain,
            midi_cc11,
        });
        tick = match tick.checked_add(step_ticks) {
            Some(next) => next,
            None => spec.end_tick,
        };
    }

    let end_db = evaluate_hairpin_db_at(spec, spec.end_tick)?;
    points.push(GainEnvelopePoint {
        tick: spec.end_tick,
        db: end_db,
        linear_gain: db_to_linear_gain(end_db)?,
        midi_cc11: db_to_midi_cc11(end_db)?,
    });

    Ok(GainEnvelope { points })
}

pub fn sample_gain_envelope(
    envelope: &GainEnvelope,
    tick: u64,
) -> Result<f64, DynamicHairpinError> {
    if envelope.points.is_empty() {
        return Err(DynamicHairpinError::InvalidGainEnvelopePoints);
    }
    let mut prev_tick: Option<u64> = None;
    for pt in &envelope.points {
        if let Some(prev) = prev_tick
            && pt.tick <= prev
        {
            return Err(DynamicHairpinError::InvalidGainEnvelopePoints);
        }
        prev_tick = Some(pt.tick);
    }

    let first = envelope.points[0];
    if tick <= first.tick {
        return Ok(first.linear_gain);
    }
    let last = envelope.points[envelope.points.len() - 1];
    if tick >= last.tick {
        return Ok(last.linear_gain);
    }

    for pair in envelope.points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if tick >= a.tick && tick <= b.tick {
            let span = (b.tick - a.tick) as f64;
            let ratio = (tick - a.tick) as f64 / span;
            let db = a.db + (b.db - a.db) * ratio;
            return db_to_linear_gain(db);
        }
    }

    Ok(last.linear_gain)
}

pub fn build_dynamic_timeline_envelope(
    markings: &[DynamicMarking],
    hairpins: &[HairpinSpanSpec],
    step_ticks: u64,
) -> Result<GainEnvelope, DynamicHairpinError> {
    if step_ticks == 0 {
        return Err(DynamicHairpinError::InvalidStepTicks(step_ticks));
    }

    let mut seen_ids = BTreeSet::new();
    let mut timeline: BTreeMap<u64, f64> = BTreeMap::new();

    for m in markings {
        let db = m.effective_db()?;
        timeline.insert(m.tick, db);
    }

    for h in hairpins {
        h.validate()?;
        if !seen_ids.insert(h.id) {
            return Err(DynamicHairpinError::DuplicateSpanId(h.id));
        }
        let env = build_gain_envelope(h, step_ticks)?;
        for pt in env.points {
            timeline.insert(pt.tick, pt.db);
        }
    }

    if timeline.is_empty() {
        return Err(DynamicHairpinError::InvalidGainEnvelopePoints);
    }

    let mut points = Vec::with_capacity(timeline.len());
    for (tick, db) in timeline {
        points.push(GainEnvelopePoint {
            tick,
            db,
            linear_gain: db_to_linear_gain(db)?,
            midi_cc11: db_to_midi_cc11(db)?,
        });
    }

    Ok(GainEnvelope { points })
}

pub fn validate_unique_hairpin_ids(
    hairpins: &[HairpinSpanSpec],
) -> Result<(), DynamicHairpinError> {
    let mut seen = BTreeSet::new();
    for h in hairpins {
        h.validate()?;
        if !seen.insert(h.id) {
            return Err(DynamicHairpinError::DuplicateSpanId(h.id));
        }
    }
    Ok(())
}
