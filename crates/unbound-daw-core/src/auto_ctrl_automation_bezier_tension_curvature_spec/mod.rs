use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_TENSION: f64 = -1.0;
const MAX_TENSION: f64 = 1.0;
const MIN_CURVATURE: f64 = 0.05;
const MAX_CURVATURE: f64 = 20.0;
const MIN_BIAS: f64 = -1.0;
const MAX_BIAS: f64 = 1.0;
const MIN_CONTINUITY: f64 = -1.0;
const MAX_CONTINUITY: f64 = 1.0;
const DEFAULT_TOLERANCE: f64 = 1e-10;
const MAX_SOLVER_ITERATIONS: usize = 64;
const LINEAR_ALPHA_EPS: f64 = 1e-6;
const TANGENT_BOUND_RATIO: f64 = 3.0;
const RADIAL_BOUND_SQ: f64 = 9.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BezierCurvatureError {
    InvalidDomain,
    NonFiniteParameter,
    TensionOutOfRange,
    CurvatureOutOfRange,
    ProgressOutOfRange,
    NonMonotonicSegment,
    UnsortedKeyframes,
    EmptyKeyframes,
    DuplicateKeyframeId,
    InvalidSampleCount,
    ToleranceOutOfRange,
    SolverDidNotConverge,
}

impl fmt::Display for BezierCurvatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidDomain => "参数域非法：输入区间必须为有限数值且满足起始值小于结束值",
            Self::NonFiniteParameter => "参数非法：检测到非有限浮点数值（NaN 或 Inf）",
            Self::TensionOutOfRange => "张力越界：张力系数必须位于 [-1.0, 1.0] 闭区间内",
            Self::CurvatureOutOfRange => "弧度越界：曲率幂指数必须位于 [0.05, 20.0] 闭区间内",
            Self::ProgressOutOfRange => "进度越界：归一化时间进度 t 必须位于 [0.0, 1.0] 闭区间内",
            Self::NonMonotonicSegment => "单调性违反：贝塞尔控制点或采样结果破坏了分段单调性约束",
            Self::UnsortedKeyframes => "关键帧未排序：关键帧时间戳必须严格递增",
            Self::EmptyKeyframes => "关键帧为空：至少需要两个关键帧才能构建自动化曲线",
            Self::DuplicateKeyframeId => "关键帧标识重复：检测到相同的关键帧编号",
            Self::InvalidSampleCount => "采样数量非法：采样点数必须至少为 2",
            Self::ToleranceOutOfRange => "容差非法：数值容差必须为有限正数",
            Self::SolverDidNotConverge => "求解未收敛：时间反演求解器超出最大迭代次数",
        };
        f.write_str(message)
    }
}

impl std::error::Error for BezierCurvatureError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveFamily {
    Linear,
    CubicBezier,
    SCurve,
    Logarithmic,
    Exponential,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonotonicityMode {
    Unconstrained,
    NonDecreasing,
    NonIncreasing,
    StrictAuto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TangentHandle {
    pub dt_ratio: f64,
    pub dv_ratio: f64,
}

impl TangentHandle {
    pub fn new(dt_ratio: f64, dv_ratio: f64) -> Result<Self, BezierCurvatureError> {
        if !dt_ratio.is_finite() || !dv_ratio.is_finite() {
            return Err(BezierCurvatureError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&dt_ratio) {
            return Err(BezierCurvatureError::ProgressOutOfRange);
        }
        Ok(Self { dt_ratio, dv_ratio })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TensionParams {
    pub tension: f64,
    pub curvature: f64,
    pub bias: f64,
    pub continuity: f64,
}

impl TensionParams {
    pub fn new(
        tension: f64,
        curvature: f64,
        bias: f64,
        continuity: f64,
    ) -> Result<Self, BezierCurvatureError> {
        if !tension.is_finite()
            || !curvature.is_finite()
            || !bias.is_finite()
            || !continuity.is_finite()
        {
            return Err(BezierCurvatureError::NonFiniteParameter);
        }
        if !(MIN_TENSION..=MAX_TENSION).contains(&tension) {
            return Err(BezierCurvatureError::TensionOutOfRange);
        }
        if !(MIN_CURVATURE..=MAX_CURVATURE).contains(&curvature) {
            return Err(BezierCurvatureError::CurvatureOutOfRange);
        }
        if !(MIN_BIAS..=MAX_BIAS).contains(&bias) {
            return Err(BezierCurvatureError::TensionOutOfRange);
        }
        if !(MIN_CONTINUITY..=MAX_CONTINUITY).contains(&continuity) {
            return Err(BezierCurvatureError::TensionOutOfRange);
        }
        Ok(Self {
            tension,
            curvature,
            bias,
            continuity,
        })
    }

    pub fn neutral() -> Self {
        Self {
            tension: 0.0,
            curvature: 1.0,
            bias: 0.0,
            continuity: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), BezierCurvatureError> {
        let _ = Self::new(self.tension, self.curvature, self.bias, self.continuity)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub t0: f64,
    pub v0: f64,
    pub t1: f64,
    pub v1: f64,
    pub c1_t: f64,
    pub c1_v: f64,
    pub c2_t: f64,
    pub c2_v: f64,
    pub family: CurveFamily,
    pub tension: TensionParams,
    pub monotonicity: MonotonicityMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierKeyframe {
    pub id: u64,
    pub time: f64,
    pub value: f64,
    pub family: CurveFamily,
    pub tension: TensionParams,
    pub monotonicity: MonotonicityMode,
    pub out_handle: Option<TangentHandle>,
    pub in_handle: Option<TangentHandle>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvaluationResult {
    pub time: f64,
    pub normalized_t: f64,
    pub bezier_u: f64,
    pub value: f64,
    pub slope: f64,
    pub second_derivative: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotonicityReport {
    pub is_monotonic: bool,
    pub expected_mode: MonotonicityMode,
    pub max_violation: f64,
    pub first_violation_index: Option<usize>,
    pub sample_count: usize,
    pub min_slope: f64,
    pub max_slope: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurvatureAuditReport {
    pub segment_count: usize,
    pub total_duration: f64,
    pub clamped_segment_ids: BTreeSet<u64>,
    pub family_counts: BTreeMap<CurveFamily, usize>,
    pub worst_violation: f64,
    pub all_monotonic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationCurveSpec {
    keyframes: Vec<BezierKeyframe>,
    segments: Vec<CubicBezierSegment>,
    clamped_segment_ids: BTreeSet<u64>,
    segment_index_by_id: BTreeMap<u64, usize>,
}

fn ensure_finite(value: f64) -> Result<f64, BezierCurvatureError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(BezierCurvatureError::NonFiniteParameter)
    }
}

fn eval_cubic(p0: f64, p1: f64, p2: f64, p3: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    let inv2 = inv * inv;
    let u2 = u * u;
    inv2 * inv * p0 + 3.0 * inv2 * u * p1 + 3.0 * inv * u2 * p2 + u2 * u * p3
}

fn eval_cubic_d1(p0: f64, p1: f64, p2: f64, p3: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * (p1 - p0) + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (p3 - p2)
}

fn eval_cubic_d2(p0: f64, p1: f64, p2: f64, p3: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    6.0 * inv * (p2 - 2.0 * p1 + p0) + 6.0 * u * (p3 - 2.0 * p2 + p1)
}

pub fn clamp_bezier_time_controls(
    t0: f64,
    t1: f64,
    c1_t: f64,
    c2_t: f64,
) -> Result<(f64, f64, bool), BezierCurvatureError> {
    let _ = ensure_finite(t0)?;
    let _ = ensure_finite(t1)?;
    let _ = ensure_finite(c1_t)?;
    let _ = ensure_finite(c2_t)?;
    if t1 <= t0 {
        return Err(BezierCurvatureError::InvalidDomain);
    }
    let span = t1 - t0;
    let min_t = t0;
    let max_t = t1;
    let mut clamped_c1 = c1_t.clamp(min_t, max_t);
    let mut clamped_c2 = c2_t.clamp(min_t, max_t);
    let mut was_clamped = (clamped_c1 - c1_t).abs() > 0.0 || (clamped_c2 - c2_t).abs() > 0.0;
    if clamped_c1 > clamped_c2 {
        let mid = 0.5 * (clamped_c1 + clamped_c2);
        clamped_c1 = mid.clamp(min_t, max_t);
        clamped_c2 = mid.clamp(min_t, max_t);
        was_clamped = true;
    }
    let max_offset = span;
    if (clamped_c1 - t0) > max_offset {
        clamped_c1 = t1;
        was_clamped = true;
    }
    if (t1 - clamped_c2) > max_offset {
        clamped_c2 = t0;
        was_clamped = true;
    }
    Ok((clamped_c1, clamped_c2, was_clamped))
}

pub fn enforce_value_monotonicity(
    v0: f64,
    v1: f64,
    c1_v: f64,
    c2_v: f64,
    mode: MonotonicityMode,
) -> Result<(f64, f64, bool), BezierCurvatureError> {
    let _ = ensure_finite(v0)?;
    let _ = ensure_finite(v1)?;
    let _ = ensure_finite(c1_v)?;
    let _ = ensure_finite(c2_v)?;
    let effective = match mode {
        MonotonicityMode::Unconstrained => return Ok((c1_v, c2_v, false)),
        MonotonicityMode::StrictAuto => {
            if v1 > v0 {
                MonotonicityMode::NonDecreasing
            } else if v1 < v0 {
                MonotonicityMode::NonIncreasing
            } else {
                return Ok((v0, v0, (c1_v - v0).abs() > 0.0 || (c2_v - v0).abs() > 0.0));
            }
        }
        other => other,
    };

    let dv = v1 - v0;
    match effective {
        MonotonicityMode::NonDecreasing => {
            if dv < 0.0 {
                return Err(BezierCurvatureError::NonMonotonicSegment);
            }
            if dv == 0.0 {
                let changed = (c1_v - v0).abs() > 0.0 || (c2_v - v0).abs() > 0.0;
                return Ok((v0, v0, changed));
            }
            let mut n1 = c1_v.clamp(v0, v1);
            let mut n2 = c2_v.clamp(v0, v1);
            let mut changed = (n1 - c1_v).abs() > 0.0 || (n2 - c2_v).abs() > 0.0;
            let alpha = TANGENT_BOUND_RATIO * (n1 - v0) / dv;
            let beta = TANGENT_BOUND_RATIO * (v1 - n2) / dv;
            let r_sq = alpha * alpha + beta * beta;
            if r_sq > RADIAL_BOUND_SQ {
                let scale = TANGENT_BOUND_RATIO / r_sq.sqrt();
                n1 = v0 + (alpha * scale / TANGENT_BOUND_RATIO) * dv;
                n2 = v1 - (beta * scale / TANGENT_BOUND_RATIO) * dv;
                changed = true;
            }
            Ok((n1, n2, changed))
        }
        MonotonicityMode::NonIncreasing => {
            if dv > 0.0 {
                return Err(BezierCurvatureError::NonMonotonicSegment);
            }
            if dv == 0.0 {
                let changed = (c1_v - v0).abs() > 0.0 || (c2_v - v0).abs() > 0.0;
                return Ok((v0, v0, changed));
            }
            let mut n1 = c1_v.clamp(v1, v0);
            let mut n2 = c2_v.clamp(v1, v0);
            let mut changed = (n1 - c1_v).abs() > 0.0 || (n2 - c2_v).abs() > 0.0;
            let alpha = TANGENT_BOUND_RATIO * (n1 - v0) / dv;
            let beta = TANGENT_BOUND_RATIO * (v1 - n2) / dv;
            let r_sq = alpha * alpha + beta * beta;
            if r_sq > RADIAL_BOUND_SQ {
                let scale = TANGENT_BOUND_RATIO / r_sq.sqrt();
                n1 = v0 + (alpha * scale / TANGENT_BOUND_RATIO) * dv;
                n2 = v1 - (beta * scale / TANGENT_BOUND_RATIO) * dv;
                changed = true;
            }
            Ok((n1, n2, changed))
        }
        _ => Ok((c1_v, c2_v, false)),
    }
}

pub fn eval_scurve_unit(t: f64, params: TensionParams) -> Result<f64, BezierCurvatureError> {
    let _ = ensure_finite(t)?;
    params.validate()?;
    if !(0.0..=1.0).contains(&t) {
        return Err(BezierCurvatureError::ProgressOutOfRange);
    }
    if t == 0.0 || t == 1.0 {
        return Ok(t);
    }
    let smooth = t * t * (3.0 - 2.0 * t);
    let sharp_exp = params.curvature.max(MIN_CURVATURE);
    let bias_shifted = if params.bias.abs() < LINEAR_ALPHA_EPS {
        t
    } else {
        let p = 2.0_f64.powf(-params.bias);
        t.powf(p)
    };
    let s_pow = {
        let a = bias_shifted.powf(sharp_exp);
        let b = (1.0 - bias_shifted).powf(sharp_exp);
        a / (a + b)
    };
    let blended = if params.tension >= 0.0 {
        smooth * (1.0 - params.tension) + s_pow * params.tension
    } else {
        let w = -params.tension;
        smooth * (1.0 - w) + t * w
    };
    Ok(blended.clamp(0.0, 1.0))
}

pub fn eval_logarithmic_unit(t: f64, curvature: f64) -> Result<f64, BezierCurvatureError> {
    let _ = ensure_finite(t)?;
    let _ = ensure_finite(curvature)?;
    if !(0.0..=1.0).contains(&t) {
        return Err(BezierCurvatureError::ProgressOutOfRange);
    }
    if !(MIN_CURVATURE..=MAX_CURVATURE).contains(&curvature) {
        return Err(BezierCurvatureError::CurvatureOutOfRange);
    }
    if t == 0.0 || t == 1.0 {
        return Ok(t);
    }
    let alpha = (curvature * 2.0).exp() - 1.0;
    if alpha.abs() < LINEAR_ALPHA_EPS {
        return Ok(t);
    }
    let num = (1.0 + alpha * t).ln();
    let den = (1.0 + alpha).ln();
    Ok((num / den).clamp(0.0, 1.0))
}

pub fn eval_exponential_unit(t: f64, curvature: f64) -> Result<f64, BezierCurvatureError> {
    let _ = ensure_finite(t)?;
    let _ = ensure_finite(curvature)?;
    if !(0.0..=1.0).contains(&t) {
        return Err(BezierCurvatureError::ProgressOutOfRange);
    }
    if !(MIN_CURVATURE..=MAX_CURVATURE).contains(&curvature) {
        return Err(BezierCurvatureError::CurvatureOutOfRange);
    }
    if t == 0.0 || t == 1.0 {
        return Ok(t);
    }
    let alpha = curvature * 2.0;
    if alpha.abs() < LINEAR_ALPHA_EPS {
        return Ok(t);
    }
    let num = (alpha * t).exp() - 1.0;
    let den = alpha.exp() - 1.0;
    Ok((num / den).clamp(0.0, 1.0))
}

pub fn solve_bezier_u_for_time(
    t0: f64,
    c1_t: f64,
    c2_t: f64,
    t1: f64,
    target_t: f64,
    tolerance: f64,
) -> Result<f64, BezierCurvatureError> {
    let _ = ensure_finite(t0)?;
    let _ = ensure_finite(c1_t)?;
    let _ = ensure_finite(c2_t)?;
    let _ = ensure_finite(t1)?;
    let _ = ensure_finite(target_t)?;
    let _ = ensure_finite(tolerance)?;
    if t1 <= t0 {
        return Err(BezierCurvatureError::InvalidDomain);
    }
    if tolerance <= 0.0 {
        return Err(BezierCurvatureError::ToleranceOutOfRange);
    }
    if target_t < t0 || target_t > t1 {
        return Err(BezierCurvatureError::ProgressOutOfRange);
    }
    if target_t == t0 {
        return Ok(0.0);
    }
    if target_t == t1 {
        return Ok(1.0);
    }

    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut u = (target_t - t0) / (t1 - t0);

    for _ in 0..MAX_SOLVER_ITERATIONS {
        let x = eval_cubic(t0, c1_t, c2_t, t1, u);
        let err = x - target_t;
        if err.abs() <= tolerance {
            return Ok(u.clamp(0.0, 1.0));
        }
        if err < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let dx = eval_cubic_d1(t0, c1_t, c2_t, t1, u);
        let candidate = if dx.abs() > 1e-12 {
            u - err / dx
        } else {
            0.5 * (lo + hi)
        };
        if candidate > lo && candidate < hi {
            u = candidate;
        } else {
            u = 0.5 * (lo + hi);
        }
        if (hi - lo) <= tolerance * 0.1 {
            return Ok(u.clamp(0.0, 1.0));
        }
    }

    Err(BezierCurvatureError::SolverDidNotConverge)
}

pub fn build_segment(
    start: &BezierKeyframe,
    end: &BezierKeyframe,
) -> Result<(CubicBezierSegment, bool), BezierCurvatureError> {
    let _ = ensure_finite(start.time)?;
    let _ = ensure_finite(start.value)?;
    let _ = ensure_finite(end.time)?;
    let _ = ensure_finite(end.value)?;
    start.tension.validate()?;
    if end.time <= start.time {
        return Err(BezierCurvatureError::UnsortedKeyframes);
    }
    let dt = end.time - start.time;
    let dv = end.value - start.value;

    let (raw_c1_t, raw_c1_v, raw_c2_t, raw_c2_v) = match start.family {
        CurveFamily::Linear | CurveFamily::Hold => (
            start.time + dt / 3.0,
            start.value + dv / 3.0,
            start.time + 2.0 * dt / 3.0,
            start.value + 2.0 * dv / 3.0,
        ),
        CurveFamily::SCurve => {
            let t_scale = 0.5 * (1.0 - 0.35 * start.tension.tension);
            let h1_dt = dt * (0.25 + 0.25 * (1.0 - t_scale));
            let h2_dt = dt * (0.25 + 0.25 * (1.0 - t_scale));
            (start.time + h1_dt, start.value, end.time - h2_dt, end.value)
        }
        CurveFamily::Logarithmic => {
            let factor = (start.tension.curvature / 4.0).clamp(0.08, 0.95);
            (
                start.time + dt * (0.32 * (1.0 - 0.5 * factor)),
                start.value + dv * (0.65 + 0.30 * factor),
                start.time + dt * 0.68,
                end.value,
            )
        }
        CurveFamily::Exponential => {
            let factor = (start.tension.curvature / 4.0).clamp(0.08, 0.95);
            (
                start.time + dt * 0.32,
                start.value,
                start.time + dt * (0.68 + 0.16 * factor),
                start.value + dv * (0.35 - 0.30 * factor),
            )
        }
        CurveFamily::CubicBezier => {
            let (out_dt, out_dv) = match start.out_handle {
                Some(h) => (h.dt_ratio, h.dv_ratio),
                None => (1.0 / 3.0, 1.0 / 3.0),
            };
            let (in_dt, in_dv) = match end.in_handle {
                Some(h) => (h.dt_ratio, h.dv_ratio),
                None => (1.0 / 3.0, 1.0 / 3.0),
            };
            let bias = 0.5 * start.tension.bias;
            let k = 1.0 - 0.5 * start.tension.tension;
            (
                start.time + dt * (out_dt * k * (1.0 + bias)),
                start.value + dv * out_dv,
                end.time - dt * (in_dt * k * (1.0 - bias)),
                end.value - dv * in_dv,
            )
        }
    };

    let (c1_t, c2_t, t_clamped) =
        clamp_bezier_time_controls(start.time, end.time, raw_c1_t, raw_c2_t)?;
    let (c1_v, c2_v, v_clamped) = enforce_value_monotonicity(
        start.value,
        end.value,
        raw_c1_v,
        raw_c2_v,
        start.monotonicity,
    )?;

    let segment = CubicBezierSegment {
        t0: start.time,
        v0: start.value,
        t1: end.time,
        v1: end.value,
        c1_t,
        c1_v,
        c2_t,
        c2_v,
        family: start.family,
        tension: start.tension,
        monotonicity: start.monotonicity,
    };
    Ok((segment, t_clamped || v_clamped))
}

pub fn evaluate_segment(
    segment: &CubicBezierSegment,
    time: f64,
) -> Result<EvaluationResult, BezierCurvatureError> {
    let _ = ensure_finite(time)?;
    if segment.t1 <= segment.t0 {
        return Err(BezierCurvatureError::InvalidDomain);
    }
    if time < segment.t0 || time > segment.t1 {
        return Err(BezierCurvatureError::ProgressOutOfRange);
    }
    let span = segment.t1 - segment.t0;
    let dv = segment.v1 - segment.v0;
    let normalized_t = ((time - segment.t0) / span).clamp(0.0, 1.0);

    match segment.family {
        CurveFamily::Hold => {
            let value = if time < segment.t1 {
                segment.v0
            } else {
                segment.v1
            };
            Ok(EvaluationResult {
                time,
                normalized_t,
                bezier_u: normalized_t,
                value,
                slope: 0.0,
                second_derivative: 0.0,
            })
        }
        CurveFamily::Linear => {
            let value = segment.v0 + dv * normalized_t;
            Ok(EvaluationResult {
                time,
                normalized_t,
                bezier_u: normalized_t,
                value,
                slope: dv / span,
                second_derivative: 0.0,
            })
        }
        CurveFamily::SCurve => {
            let unit = eval_scurve_unit(normalized_t, segment.tension)?;
            let eps = 1e-5_f64;
            let t_prev = (normalized_t - eps).max(0.0);
            let t_next = (normalized_t + eps).min(1.0);
            let y_prev = eval_scurve_unit(t_prev, segment.tension)?;
            let y_next = eval_scurve_unit(t_next, segment.tension)?;
            let slope = dv * ((y_next - y_prev) / ((t_next - t_prev) * span));
            let y_mid = unit;
            let second_derivative = if t_next > normalized_t && normalized_t > t_prev {
                let h = eps * span;
                dv * ((y_next - 2.0 * y_mid + y_prev) / (h * h))
            } else {
                0.0
            };
            Ok(EvaluationResult {
                time,
                normalized_t,
                bezier_u: normalized_t,
                value: segment.v0 + dv * unit,
                slope,
                second_derivative,
            })
        }
        CurveFamily::Logarithmic => {
            let unit = eval_logarithmic_unit(normalized_t, segment.tension.curvature)?;
            let alpha = (segment.tension.curvature * 2.0).exp() - 1.0;
            let (slope, second_derivative) = if alpha.abs() < LINEAR_ALPHA_EPS {
                (dv / span, 0.0)
            } else {
                let den = (1.0 + alpha).ln();
                let term = 1.0 + alpha * normalized_t;
                let d1 = dv * (alpha / (term * den * span));
                let d2 = dv * (-alpha * alpha / (term * term * den * span * span));
                (d1, d2)
            };
            Ok(EvaluationResult {
                time,
                normalized_t,
                bezier_u: normalized_t,
                value: segment.v0 + dv * unit,
                slope,
                second_derivative,
            })
        }
        CurveFamily::Exponential => {
            let unit = eval_exponential_unit(normalized_t, segment.tension.curvature)?;
            let alpha = segment.tension.curvature * 2.0;
            let (slope, second_derivative) = if alpha.abs() < LINEAR_ALPHA_EPS {
                (dv / span, 0.0)
            } else {
                let den = alpha.exp() - 1.0;
                let e = (alpha * normalized_t).exp();
                let d1 = dv * (alpha * e / (den * span));
                let d2 = dv * (alpha * alpha * e / (den * span * span));
                (d1, d2)
            };
            Ok(EvaluationResult {
                time,
                normalized_t,
                bezier_u: normalized_t,
                value: segment.v0 + dv * unit,
                slope,
                second_derivative,
            })
        }
        CurveFamily::CubicBezier => {
            let u = solve_bezier_u_for_time(
                segment.t0,
                segment.c1_t,
                segment.c2_t,
                segment.t1,
                time,
                DEFAULT_TOLERANCE,
            )?;
            let value = eval_cubic(segment.v0, segment.c1_v, segment.c2_v, segment.v1, u);
            let dx = eval_cubic_d1(segment.t0, segment.c1_t, segment.c2_t, segment.t1, u);
            let dy = eval_cubic_d1(segment.v0, segment.c1_v, segment.c2_v, segment.v1, u);
            let d2x = eval_cubic_d2(segment.t0, segment.c1_t, segment.c2_t, segment.t1, u);
            let d2y = eval_cubic_d2(segment.v0, segment.c1_v, segment.c2_v, segment.v1, u);
            let slope = if dx.abs() > 1e-12 { dy / dx } else { 0.0 };
            let second_derivative = if dx.abs() > 1e-12 {
                (d2y * dx - dy * d2x) / (dx * dx * dx)
            } else {
                0.0
            };
            Ok(EvaluationResult {
                time,
                normalized_t,
                bezier_u: u,
                value,
                slope,
                second_derivative,
            })
        }
    }
}

pub fn audit_segment_monotonicity(
    segment: &CubicBezierSegment,
    sample_count: usize,
    tolerance: f64,
) -> Result<MonotonicityReport, BezierCurvatureError> {
    if sample_count < 2 {
        return Err(BezierCurvatureError::InvalidSampleCount);
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(BezierCurvatureError::ToleranceOutOfRange);
    }
    let expected_mode = match segment.monotonicity {
        MonotonicityMode::StrictAuto => {
            if segment.v1 > segment.v0 {
                MonotonicityMode::NonDecreasing
            } else if segment.v1 < segment.v0 {
                MonotonicityMode::NonIncreasing
            } else {
                MonotonicityMode::Unconstrained
            }
        }
        other => other,
    };

    let span = segment.t1 - segment.t0;
    let denom = (sample_count - 1) as f64;
    let mut prev_val = evaluate_segment(segment, segment.t0)?.value;
    let mut max_violation = 0.0_f64;
    let mut first_violation_index = None;
    let mut min_slope = f64::INFINITY;
    let mut max_slope = f64::NEG_INFINITY;

    for idx in 1..sample_count {
        let frac = (idx as f64) / denom;
        let t = segment.t0 + span * frac;
        let eval = evaluate_segment(segment, t)?;
        let delta = eval.value - prev_val;
        if eval.slope < min_slope {
            min_slope = eval.slope;
        }
        if eval.slope > max_slope {
            max_slope = eval.slope;
        }
        let violation = match expected_mode {
            MonotonicityMode::NonDecreasing => {
                if delta < -tolerance {
                    -delta
                } else {
                    0.0
                }
            }
            MonotonicityMode::NonIncreasing => {
                if delta > tolerance {
                    delta
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        if violation > 0.0 {
            if first_violation_index.is_none() {
                first_violation_index = Some(idx);
            }
            if violation > max_violation {
                max_violation = violation;
            }
        }
        prev_val = eval.value;
    }

    Ok(MonotonicityReport {
        is_monotonic: first_violation_index.is_none(),
        expected_mode,
        max_violation,
        first_violation_index,
        sample_count,
        min_slope: if min_slope.is_finite() {
            min_slope
        } else {
            0.0
        },
        max_slope: if max_slope.is_finite() {
            max_slope
        } else {
            0.0
        },
    })
}

pub fn estimate_segment_arc_length(
    segment: &CubicBezierSegment,
    sample_count: usize,
) -> Result<f64, BezierCurvatureError> {
    if sample_count < 2 {
        return Err(BezierCurvatureError::InvalidSampleCount);
    }
    let span = segment.t1 - segment.t0;
    let denom = (sample_count - 1) as f64;
    let mut prev_t = segment.t0;
    let mut prev_v = evaluate_segment(segment, prev_t)?.value;
    let mut total = 0.0_f64;

    for idx in 1..sample_count {
        let t = segment.t0 + span * ((idx as f64) / denom);
        let v = evaluate_segment(segment, t)?.value;
        let dt = t - prev_t;
        let dv = v - prev_v;
        total += (dt * dt + dv * dv).sqrt();
        prev_t = t;
        prev_v = v;
    }
    Ok(total)
}

impl AutomationCurveSpec {
    pub fn from_keyframes(keyframes: Vec<BezierKeyframe>) -> Result<Self, BezierCurvatureError> {
        if keyframes.len() < 2 {
            return Err(BezierCurvatureError::EmptyKeyframes);
        }
        let mut seen_ids = BTreeSet::new();
        for (idx, kf) in keyframes.iter().enumerate() {
            let _ = ensure_finite(kf.time)?;
            let _ = ensure_finite(kf.value)?;
            kf.tension.validate()?;
            if !seen_ids.insert(kf.id) {
                return Err(BezierCurvatureError::DuplicateKeyframeId);
            }
            if idx > 0 && kf.time <= keyframes[idx - 1].time {
                return Err(BezierCurvatureError::UnsortedKeyframes);
            }
        }

        let mut segments = Vec::with_capacity(keyframes.len() - 1);
        let mut clamped_segment_ids = BTreeSet::new();
        let mut segment_index_by_id = BTreeMap::new();

        for idx in 0..(keyframes.len() - 1) {
            let start = &keyframes[idx];
            let end = &keyframes[idx + 1];
            let (segment, was_clamped) = build_segment(start, end)?;
            if was_clamped {
                let _ = clamped_segment_ids.insert(start.id);
            }
            let _ = segment_index_by_id.insert(start.id, idx);
            segments.push(segment);
        }

        Ok(Self {
            keyframes,
            segments,
            clamped_segment_ids,
            segment_index_by_id,
        })
    }

    pub fn keyframes(&self) -> &[BezierKeyframe] {
        &self.keyframes
    }

    pub fn segments(&self) -> &[CubicBezierSegment] {
        &self.segments
    }

    pub fn segment_by_start_id(&self, id: u64) -> Option<&CubicBezierSegment> {
        self.segment_index_by_id
            .get(&id)
            .and_then(|idx| self.segments.get(*idx))
    }

    pub fn clamped_segment_ids(&self) -> &BTreeSet<u64> {
        &self.clamped_segment_ids
    }

    pub fn evaluate_at(&self, time: f64) -> Result<EvaluationResult, BezierCurvatureError> {
        let _ = ensure_finite(time)?;
        let first = self
            .keyframes
            .first()
            .ok_or(BezierCurvatureError::EmptyKeyframes)?;
        let last = self
            .keyframes
            .last()
            .ok_or(BezierCurvatureError::EmptyKeyframes)?;
        if time <= first.time {
            return Ok(EvaluationResult {
                time,
                normalized_t: 0.0,
                bezier_u: 0.0,
                value: first.value,
                slope: 0.0,
                second_derivative: 0.0,
            });
        }
        if time >= last.time {
            return Ok(EvaluationResult {
                time,
                normalized_t: 1.0,
                bezier_u: 1.0,
                value: last.value,
                slope: 0.0,
                second_derivative: 0.0,
            });
        }
        let pos = self.keyframes.partition_point(|kf| kf.time <= time);
        let seg_idx = pos.saturating_sub(1).min(self.segments.len() - 1);
        evaluate_segment(&self.segments[seg_idx], time)
    }

    pub fn audit_curvature(
        &self,
        samples_per_segment: usize,
        tolerance: f64,
    ) -> Result<CurvatureAuditReport, BezierCurvatureError> {
        let mut family_counts = BTreeMap::new();
        let mut worst_violation = 0.0_f64;
        let mut all_monotonic = true;
        let mut total_duration = 0.0_f64;

        for seg in &self.segments {
            total_duration += seg.t1 - seg.t0;
            let count = family_counts.entry(seg.family).or_insert(0usize);
            *count += 1;
            let report = audit_segment_monotonicity(seg, samples_per_segment, tolerance)?;
            if !report.is_monotonic {
                all_monotonic = false;
            }
            if report.max_violation > worst_violation {
                worst_violation = report.max_violation;
            }
        }

        Ok(CurvatureAuditReport {
            segment_count: self.segments.len(),
            total_duration,
            clamped_segment_ids: self.clamped_segment_ids.clone(),
            family_counts,
            worst_violation,
            all_monotonic,
        })
    }
}

#[cfg(test)]
mod tests;
