use std::error::Error;
use std::fmt;

const CC11_MIN: u8 = 0;
const CC11_MAX: u8 = 127;
const VELOCITY_MIN: u8 = 1;
const VELOCITY_MAX: u8 = 127;
const MIN_HAIRPIN_DURATION_TICKS: u64 = 120;
const DEFAULT_PPQ: u64 = 960;
const MIN_SLUR_SPAN_SP: f64 = 0.75;
const MAX_SLUR_SPAN_SP: f64 = 180.0;
const MIN_SLUR_HEIGHT_SP: f64 = 0.55;
const MAX_SLUR_HEIGHT_SP: f64 = 1.80;
const BASE_SLUR_HEIGHT_SP: f64 = 0.45;
const SLUR_HEIGHT_SPAN_FACTOR: f64 = 0.08;
const SLUR_COLLISION_LIFT_SP: f64 = 0.35;
const MAX_SLUR_LIFT_ITERATIONS: u8 = 3;
const SYSTEM_BREAK_LEAD_OUT_SP: f64 = 0.60;
const SYSTEM_BREAK_LEAD_IN_SP: f64 = 0.50;
const NOTEHEAD_CLEARANCE_SP: f64 = 0.35;
const DOT_CLEARANCE_SP: f64 = 0.25;
const CONTROL_HANDLE_RATIO_X: f64 = 0.28;
const MAX_CURVE_CONTROL_OFFSET_SP: f64 = 4.50;
const MIN_DYNAMIC_GAP_SP: f64 = 0.40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicMark {
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
}

impl DynamicMark {
    pub fn as_symbol(self) -> &'static str {
        match self {
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
        }
    }

    pub fn cc11_value(self) -> u8 {
        match self {
            Self::Pp => 28,
            Self::P => 44,
            Self::Mp => 62,
            Self::Mf => 80,
            Self::F => 98,
            Self::Ff => 114,
            Self::Fff => 127,
        }
    }

    pub fn velocity_value(self) -> u8 {
        match self {
            Self::Pp => 34,
            Self::P => 50,
            Self::Mp => 66,
            Self::Mf => 82,
            Self::F => 98,
            Self::Ff => 112,
            Self::Fff => 127,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Pp => 0,
            Self::P => 1,
            Self::Mp => 2,
            Self::Mf => 3,
            Self::F => 4,
            Self::Ff => 5,
            Self::Fff => 6,
        }
    }

    pub fn default_expression_point(self) -> DynamicExpressionPoint {
        DynamicExpressionPoint {
            mark: self,
            cc11: self.cc11_value(),
            velocity: self.velocity_value(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicExpressionPoint {
    pub mark: DynamicMark,
    pub cc11: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairpinKind {
    Crescendo,
    Diminuendo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HairpinSpanSpec {
    pub kind: HairpinKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_mark: DynamicMark,
    pub end_mark: DynamicMark,
    pub system_index_start: u32,
    pub system_index_end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlurDirection {
    Above,
    Below,
}

impl SlurDirection {
    pub fn y_sign(self) -> f64 {
        match self {
            Self::Above => -1.0,
            Self::Below => 1.0,
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierCurve {
    pub p0: CurvePoint,
    pub p1: CurvePoint,
    pub p2: CurvePoint,
    pub p3: CurvePoint,
}

impl CubicBezierCurve {
    pub fn is_finite(&self) -> bool {
        self.p0.x_sp.is_finite()
            && self.p0.y_sp.is_finite()
            && self.p1.x_sp.is_finite()
            && self.p1.y_sp.is_finite()
            && self.p2.x_sp.is_finite()
            && self.p2.y_sp.is_finite()
            && self.p3.x_sp.is_finite()
            && self.p3.y_sp.is_finite()
    }

    pub fn eval(&self, t: f64) -> Result<CurvePoint, DynamicsSlurSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(DynamicsSlurSpecError::InvalidCurveParameter { t });
        }
        if !self.is_finite() {
            return Err(DynamicsSlurSpecError::NonFiniteCoordinate);
        }
        let u = 1.0 - t;
        let b0 = u * u * u;
        let b1 = 3.0 * u * u * t;
        let b2 = 3.0 * u * t * t;
        let b3 = t * t * t;
        Ok(CurvePoint {
            x_sp: b0 * self.p0.x_sp + b1 * self.p1.x_sp + b2 * self.p2.x_sp + b3 * self.p3.x_sp,
            y_sp: b0 * self.p0.y_sp + b1 * self.p1.y_sp + b2 * self.p2.y_sp + b3 * self.p3.y_sp,
        })
    }

    pub fn midpoint(&self) -> Result<CurvePoint, DynamicsSlurSpecError> {
        self.eval(0.5)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurEndpointSpec {
    pub system_index: u32,
    pub anchor_x_sp: f64,
    pub anchor_y_sp: f64,
    pub has_dot: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurCurveSpec {
    pub start: SlurEndpointSpec,
    pub end: SlurEndpointSpec,
    pub direction: SlurDirection,
    pub stem_up: bool,
    pub lift_iterations: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlurSplitResult {
    Single(CubicBezierCurve),
    CrossSystem {
        leading: CubicBezierCurve,
        trailing: CubicBezierCurve,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum DynamicsSlurSpecError {
    InvalidCc11Value {
        value: u8,
    },
    InvalidVelocityValue {
        value: u8,
    },
    InsufficientDynamicGap {
        gap_sp: f64,
        min_gap_sp: f64,
    },
    InvalidHairpinTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    HairpinTooShort {
        duration_ticks: u64,
        min_ticks: u64,
    },
    InvalidHairpinSystemOrder {
        start_system: u32,
        end_system: u32,
    },
    CrescendoNotIncreasing {
        start_mark: DynamicMark,
        end_mark: DynamicMark,
    },
    DiminuendoNotDecreasing {
        start_mark: DynamicMark,
        end_mark: DynamicMark,
    },
    TickOutsideHairpin {
        tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    NonFiniteCoordinate,
    InvalidCurveParameter {
        t: f64,
    },
    InvalidSlurSpan {
        span_sp: f64,
        min_sp: f64,
        max_sp: f64,
    },
    InvalidSlurSystemOrder {
        start_system: u32,
        end_system: u32,
    },
    UnsupportedMultiSystemSlur {
        start_system: u32,
        end_system: u32,
    },
    LiftIterationsExceeded {
        iterations: u8,
        max_iterations: u8,
    },
    InvalidControlPointX {
        control_x_sp: f64,
        start_x_sp: f64,
        end_x_sp: f64,
    },
    ControlOffsetExceeded {
        offset_sp: f64,
        max_offset_sp: f64,
    },
    ArcDirectionMismatch {
        direction: SlurDirection,
    },
    InvalidSingleSystemXOrder {
        start_x_sp: f64,
        end_x_sp: f64,
    },
}

impl fmt::Display for DynamicsSlurSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCc11Value { value } => {
                write!(
                    f,
                    "表情控制器数值超出有效范围：{value}，允许范围为 {CC11_MIN} 至 {CC11_MAX}"
                )
            }
            Self::InvalidVelocityValue { value } => {
                write!(
                    f,
                    "音符力度数值超出有效范围：{value}，允许范围为 {VELOCITY_MIN} 至 {VELOCITY_MAX}"
                )
            }
            Self::InsufficientDynamicGap { gap_sp, min_gap_sp } => {
                write!(
                    f,
                    "力度记号间距过小：{gap_sp:.2} 谱间单位，最小要求 {min_gap_sp:.2} 谱间单位"
                )
            }
            Self::InvalidHairpinTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "渐强渐弱起止时刻非法：结束时刻 {end_tick} 必须大于起始时刻 {start_tick}"
                )
            }
            Self::HairpinTooShort {
                duration_ticks,
                min_ticks,
            } => {
                write!(
                    f,
                    "渐强渐弱跨度过短：{duration_ticks} 滴答，最小要求 {min_ticks} 滴答"
                )
            }
            Self::InvalidHairpinSystemOrder {
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "渐强渐弱谱行顺序非法：结束谱行 {end_system} 小于起始谱行 {start_system}"
                )
            }
            Self::CrescendoNotIncreasing {
                start_mark,
                end_mark,
            } => {
                write!(
                    f,
                    "渐强记号终点力度必须高于起点：当前为 {} 到 {}",
                    start_mark.as_symbol(),
                    end_mark.as_symbol()
                )
            }
            Self::DiminuendoNotDecreasing {
                start_mark,
                end_mark,
            } => {
                write!(
                    f,
                    "渐弱记号终点力度必须低于起点：当前为 {} 到 {}",
                    start_mark.as_symbol(),
                    end_mark.as_symbol()
                )
            }
            Self::TickOutsideHairpin {
                tick,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "插值时刻 {tick} 超出渐强渐弱区间 {start_tick} 至 {end_tick}"
                )
            }
            Self::NonFiniteCoordinate => write!(f, "连音线几何坐标包含非有限数值"),
            Self::InvalidCurveParameter { t } => {
                write!(
                    f,
                    "贝塞尔曲线参数超出有效范围：{t:.4}，允许范围为 0.0 至 1.0"
                )
            }
            Self::InvalidSlurSpan {
                span_sp,
                min_sp,
                max_sp,
            } => {
                write!(
                    f,
                    "连音线水平跨度超出范围：{span_sp:.2} 谱间单位，允许范围为 {min_sp:.2} 至 {max_sp:.2}"
                )
            }
            Self::InvalidSlurSystemOrder {
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "连音线谱行顺序非法：结束谱行 {end_system} 小于起始谱行 {start_system}"
                )
            }
            Self::UnsupportedMultiSystemSlur {
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "跨行连音线当前仅支持相邻两行拆分：起始谱行 {start_system}，结束谱行 {end_system}"
                )
            }
            Self::LiftIterationsExceeded {
                iterations,
                max_iterations,
            } => {
                write!(
                    f,
                    "连音线避让抬升次数超出上限：{iterations}，最大允许 {max_iterations} 次"
                )
            }
            Self::InvalidControlPointX {
                control_x_sp,
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "贝塞尔控制点横坐标 {control_x_sp:.2} 超出端点区间 {start_x_sp:.2} 至 {end_x_sp:.2}"
                )
            }
            Self::ControlOffsetExceeded {
                offset_sp,
                max_offset_sp,
            } => {
                write!(
                    f,
                    "贝塞尔控制点纵向偏移超出上限：{offset_sp:.2} 谱间单位，最大允许 {max_offset_sp:.2}"
                )
            }
            Self::ArcDirectionMismatch { direction } => match direction {
                SlurDirection::Above => write!(f, "上弧连音线控制点未位于端点连线上方"),
                SlurDirection::Below => write!(f, "下弧连音线控制点未位于端点连线下方"),
            },
            Self::InvalidSingleSystemXOrder {
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "同行连音线终点横坐标 {end_x_sp:.2} 必须大于起点横坐标 {start_x_sp:.2}"
                )
            }
        }
    }
}

impl Error for DynamicsSlurSpecError {}

pub fn default_ppq_ticks() -> u64 {
    DEFAULT_PPQ
}

pub fn default_slur_direction(stem_up: bool) -> SlurDirection {
    if stem_up {
        SlurDirection::Below
    } else {
        SlurDirection::Above
    }
}

pub fn validate_dynamic_placement(
    cc11: u8,
    velocity: u8,
    gap_sp: f64,
) -> Result<(), DynamicsSlurSpecError> {
    if cc11 > CC11_MAX {
        return Err(DynamicsSlurSpecError::InvalidCc11Value { value: cc11 });
    }
    if !(VELOCITY_MIN..=VELOCITY_MAX).contains(&velocity) {
        return Err(DynamicsSlurSpecError::InvalidVelocityValue { value: velocity });
    }
    if !gap_sp.is_finite() {
        return Err(DynamicsSlurSpecError::NonFiniteCoordinate);
    }
    if gap_sp < MIN_DYNAMIC_GAP_SP {
        return Err(DynamicsSlurSpecError::InsufficientDynamicGap {
            gap_sp,
            min_gap_sp: MIN_DYNAMIC_GAP_SP,
        });
    }
    Ok(())
}

pub fn validate_hairpin_span(spec: &HairpinSpanSpec) -> Result<(), DynamicsSlurSpecError> {
    if spec.end_tick <= spec.start_tick {
        return Err(DynamicsSlurSpecError::InvalidHairpinTickRange {
            start_tick: spec.start_tick,
            end_tick: spec.end_tick,
        });
    }
    let duration = spec.end_tick - spec.start_tick;
    if duration < MIN_HAIRPIN_DURATION_TICKS {
        return Err(DynamicsSlurSpecError::HairpinTooShort {
            duration_ticks: duration,
            min_ticks: MIN_HAIRPIN_DURATION_TICKS,
        });
    }
    if spec.system_index_end < spec.system_index_start {
        return Err(DynamicsSlurSpecError::InvalidHairpinSystemOrder {
            start_system: spec.system_index_start,
            end_system: spec.system_index_end,
        });
    }
    match spec.kind {
        HairpinKind::Crescendo => {
            if spec.end_mark.rank() <= spec.start_mark.rank() {
                return Err(DynamicsSlurSpecError::CrescendoNotIncreasing {
                    start_mark: spec.start_mark,
                    end_mark: spec.end_mark,
                });
            }
        }
        HairpinKind::Diminuendo => {
            if spec.end_mark.rank() >= spec.start_mark.rank() {
                return Err(DynamicsSlurSpecError::DiminuendoNotDecreasing {
                    start_mark: spec.start_mark,
                    end_mark: spec.end_mark,
                });
            }
        }
    }
    Ok(())
}

pub fn interpolate_hairpin_cc11(
    spec: &HairpinSpanSpec,
    tick: u64,
) -> Result<u8, DynamicsSlurSpecError> {
    validate_hairpin_span(spec)?;
    if tick < spec.start_tick || tick > spec.end_tick {
        return Err(DynamicsSlurSpecError::TickOutsideHairpin {
            tick,
            start_tick: spec.start_tick,
            end_tick: spec.end_tick,
        });
    }
    let start_val = f64::from(spec.start_mark.cc11_value());
    let end_val = f64::from(spec.end_mark.cc11_value());
    let ratio = (tick - spec.start_tick) as f64 / (spec.end_tick - spec.start_tick) as f64;
    let raw = (start_val + (end_val - start_val) * ratio).round();
    let clamped = raw.clamp(f64::from(CC11_MIN), f64::from(CC11_MAX));
    Ok(clamped as u8)
}

pub fn interpolate_hairpin_velocity(
    spec: &HairpinSpanSpec,
    tick: u64,
) -> Result<u8, DynamicsSlurSpecError> {
    validate_hairpin_span(spec)?;
    if tick < spec.start_tick || tick > spec.end_tick {
        return Err(DynamicsSlurSpecError::TickOutsideHairpin {
            tick,
            start_tick: spec.start_tick,
            end_tick: spec.end_tick,
        });
    }
    let start_val = f64::from(spec.start_mark.velocity_value());
    let end_val = f64::from(spec.end_mark.velocity_value());
    let ratio = (tick - spec.start_tick) as f64 / (spec.end_tick - spec.start_tick) as f64;
    let raw = (start_val + (end_val - start_val) * ratio).round();
    let clamped = raw.clamp(f64::from(VELOCITY_MIN), f64::from(VELOCITY_MAX));
    Ok(clamped as u8)
}

pub fn compute_slur_height_sp(
    span_sp: f64,
    lift_iterations: u8,
) -> Result<f64, DynamicsSlurSpecError> {
    if !span_sp.is_finite() {
        return Err(DynamicsSlurSpecError::NonFiniteCoordinate);
    }
    if !(MIN_SLUR_SPAN_SP..=MAX_SLUR_SPAN_SP).contains(&span_sp) {
        return Err(DynamicsSlurSpecError::InvalidSlurSpan {
            span_sp,
            min_sp: MIN_SLUR_SPAN_SP,
            max_sp: MAX_SLUR_SPAN_SP,
        });
    }
    if lift_iterations > MAX_SLUR_LIFT_ITERATIONS {
        return Err(DynamicsSlurSpecError::LiftIterationsExceeded {
            iterations: lift_iterations,
            max_iterations: MAX_SLUR_LIFT_ITERATIONS,
        });
    }
    let base = (BASE_SLUR_HEIGHT_SP + SLUR_HEIGHT_SPAN_FACTOR * span_sp)
        .clamp(MIN_SLUR_HEIGHT_SP, MAX_SLUR_HEIGHT_SP);
    let lifted = (base + f64::from(lift_iterations) * SLUR_COLLISION_LIFT_SP)
        .min(MAX_CURVE_CONTROL_OFFSET_SP);
    Ok(lifted)
}

fn build_segment(
    start: CurvePoint,
    end: CurvePoint,
    direction: SlurDirection,
    lift_iterations: u8,
) -> Result<CubicBezierCurve, DynamicsSlurSpecError> {
    if !start.x_sp.is_finite()
        || !start.y_sp.is_finite()
        || !end.x_sp.is_finite()
        || !end.y_sp.is_finite()
    {
        return Err(DynamicsSlurSpecError::NonFiniteCoordinate);
    }
    let span_sp = end.x_sp - start.x_sp;
    let height_sp = compute_slur_height_sp(span_sp, lift_iterations)?;
    let handle_dx = span_sp * CONTROL_HANDLE_RATIO_X;
    let signed_h = direction.y_sign() * height_sp;
    let curve = CubicBezierCurve {
        p0: start,
        p1: CurvePoint {
            x_sp: start.x_sp + handle_dx,
            y_sp: start.y_sp + signed_h,
        },
        p2: CurvePoint {
            x_sp: end.x_sp - handle_dx,
            y_sp: end.y_sp + signed_h,
        },
        p3: end,
    };
    validate_bezier_geometry(&curve, direction)?;
    Ok(curve)
}

pub fn validate_bezier_geometry(
    curve: &CubicBezierCurve,
    direction: SlurDirection,
) -> Result<(), DynamicsSlurSpecError> {
    if !curve.is_finite() {
        return Err(DynamicsSlurSpecError::NonFiniteCoordinate);
    }
    if curve.p3.x_sp <= curve.p0.x_sp {
        return Err(DynamicsSlurSpecError::InvalidSingleSystemXOrder {
            start_x_sp: curve.p0.x_sp,
            end_x_sp: curve.p3.x_sp,
        });
    }
    let span_sp = curve.p3.x_sp - curve.p0.x_sp;
    if !(MIN_SLUR_SPAN_SP..=MAX_SLUR_SPAN_SP).contains(&span_sp) {
        return Err(DynamicsSlurSpecError::InvalidSlurSpan {
            span_sp,
            min_sp: MIN_SLUR_SPAN_SP,
            max_sp: MAX_SLUR_SPAN_SP,
        });
    }
    if curve.p1.x_sp < curve.p0.x_sp || curve.p1.x_sp > curve.p3.x_sp {
        return Err(DynamicsSlurSpecError::InvalidControlPointX {
            control_x_sp: curve.p1.x_sp,
            start_x_sp: curve.p0.x_sp,
            end_x_sp: curve.p3.x_sp,
        });
    }
    if curve.p2.x_sp < curve.p0.x_sp || curve.p2.x_sp > curve.p3.x_sp {
        return Err(DynamicsSlurSpecError::InvalidControlPointX {
            control_x_sp: curve.p2.x_sp,
            start_x_sp: curve.p0.x_sp,
            end_x_sp: curve.p3.x_sp,
        });
    }
    let off1 = (curve.p1.y_sp - curve.p0.y_sp).abs();
    let off2 = (curve.p2.y_sp - curve.p3.y_sp).abs();
    if off1 > MAX_CURVE_CONTROL_OFFSET_SP {
        return Err(DynamicsSlurSpecError::ControlOffsetExceeded {
            offset_sp: off1,
            max_offset_sp: MAX_CURVE_CONTROL_OFFSET_SP,
        });
    }
    if off2 > MAX_CURVE_CONTROL_OFFSET_SP {
        return Err(DynamicsSlurSpecError::ControlOffsetExceeded {
            offset_sp: off2,
            max_offset_sp: MAX_CURVE_CONTROL_OFFSET_SP,
        });
    }
    let avg_ctrl_y = (curve.p1.y_sp + curve.p2.y_sp) * 0.5;
    let avg_end_y = (curve.p0.y_sp + curve.p3.y_sp) * 0.5;
    match direction {
        SlurDirection::Above => {
            if avg_ctrl_y >= avg_end_y {
                return Err(DynamicsSlurSpecError::ArcDirectionMismatch { direction });
            }
        }
        SlurDirection::Below => {
            if avg_ctrl_y <= avg_end_y {
                return Err(DynamicsSlurSpecError::ArcDirectionMismatch { direction });
            }
        }
    }
    Ok(())
}

pub fn build_slur_curve(
    spec: &SlurCurveSpec,
    system_right_barline_sp: f64,
    next_system_after_clef_sp: f64,
) -> Result<SlurSplitResult, DynamicsSlurSpecError> {
    if !spec.start.anchor_x_sp.is_finite()
        || !spec.start.anchor_y_sp.is_finite()
        || !spec.end.anchor_x_sp.is_finite()
        || !spec.end.anchor_y_sp.is_finite()
        || !system_right_barline_sp.is_finite()
        || !next_system_after_clef_sp.is_finite()
    {
        return Err(DynamicsSlurSpecError::NonFiniteCoordinate);
    }
    if spec.lift_iterations > MAX_SLUR_LIFT_ITERATIONS {
        return Err(DynamicsSlurSpecError::LiftIterationsExceeded {
            iterations: spec.lift_iterations,
            max_iterations: MAX_SLUR_LIFT_ITERATIONS,
        });
    }
    if spec.end.system_index < spec.start.system_index {
        return Err(DynamicsSlurSpecError::InvalidSlurSystemOrder {
            start_system: spec.start.system_index,
            end_system: spec.end.system_index,
        });
    }
    let y_shift = spec.direction.y_sign() * NOTEHEAD_CLEARANCE_SP;
    let start_dot_pad = if spec.start.has_dot {
        DOT_CLEARANCE_SP
    } else {
        0.0
    };
    let end_dot_pad = if spec.end.has_dot {
        DOT_CLEARANCE_SP
    } else {
        0.0
    };
    let start_pt = CurvePoint {
        x_sp: spec.start.anchor_x_sp + start_dot_pad,
        y_sp: spec.start.anchor_y_sp + y_shift,
    };
    let end_pt = CurvePoint {
        x_sp: spec.end.anchor_x_sp - end_dot_pad,
        y_sp: spec.end.anchor_y_sp + y_shift,
    };
    if spec.start.system_index == spec.end.system_index {
        if end_pt.x_sp <= start_pt.x_sp {
            return Err(DynamicsSlurSpecError::InvalidSingleSystemXOrder {
                start_x_sp: start_pt.x_sp,
                end_x_sp: end_pt.x_sp,
            });
        }
        let curve = build_segment(start_pt, end_pt, spec.direction, spec.lift_iterations)?;
        return Ok(SlurSplitResult::Single(curve));
    }
    if spec.end.system_index - spec.start.system_index > 1 {
        return Err(DynamicsSlurSpecError::UnsupportedMultiSystemSlur {
            start_system: spec.start.system_index,
            end_system: spec.end.system_index,
        });
    }
    let leading_end = CurvePoint {
        x_sp: system_right_barline_sp + SYSTEM_BREAK_LEAD_OUT_SP,
        y_sp: start_pt.y_sp,
    };
    let trailing_start = CurvePoint {
        x_sp: next_system_after_clef_sp - SYSTEM_BREAK_LEAD_IN_SP,
        y_sp: end_pt.y_sp,
    };
    let leading = build_segment(start_pt, leading_end, spec.direction, spec.lift_iterations)?;
    let trailing = build_segment(trailing_start, end_pt, spec.direction, spec.lift_iterations)?;
    Ok(SlurSplitResult::CrossSystem { leading, trailing })
}

#[cfg(test)]
mod tests;
