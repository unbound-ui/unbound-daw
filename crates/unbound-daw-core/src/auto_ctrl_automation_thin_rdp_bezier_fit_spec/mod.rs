use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
}

impl AutomationPoint {
    pub fn new(tick: u64, value: f64) -> Result<Self, ThinFitError> {
        if !value.is_finite() {
            return Err(ThinFitError::NonFiniteValue { tick });
        }
        Ok(Self { tick, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ErrorBudgetSpec {
    pub max_vertical_error: f64,
    pub max_area_error: f64,
    pub max_slope_error: f64,
    pub max_chord_deviation: f64,
    pub max_points: usize,
    pub min_tick_gap: u64,
    pub preserve_extremes: bool,
    pub preserve_endpoints: bool,
}

impl ErrorBudgetSpec {
    pub fn default_budget() -> Self {
        Self {
            max_vertical_error: 0.005,
            max_area_error: 50.0,
            max_slope_error: 0.5,
            max_chord_deviation: 0.01,
            max_points: 256,
            min_tick_gap: 1,
            preserve_extremes: true,
            preserve_endpoints: true,
        }
    }

    pub fn strict_mixing_budget() -> Self {
        Self {
            max_vertical_error: 0.001,
            max_area_error: 10.0,
            max_slope_error: 0.1,
            max_chord_deviation: 0.002,
            max_points: 512,
            min_tick_gap: 1,
            preserve_extremes: true,
            preserve_endpoints: true,
        }
    }

    pub fn compact_ui_budget() -> Self {
        Self {
            max_vertical_error: 0.02,
            max_area_error: 200.0,
            max_slope_error: 1.5,
            max_chord_deviation: 0.04,
            max_points: 64,
            min_tick_gap: 4,
            preserve_extremes: true,
            preserve_endpoints: true,
        }
    }

    pub fn validate(&self) -> Result<(), ThinFitError> {
        if !self.max_vertical_error.is_finite() || self.max_vertical_error < 0.0 {
            return Err(ThinFitError::InvalidBudget {
                field: "max_vertical_error",
                reason: "必须为非负有限浮点数",
            });
        }
        if !self.max_area_error.is_finite() || self.max_area_error < 0.0 {
            return Err(ThinFitError::InvalidBudget {
                field: "max_area_error",
                reason: "必须为非负有限浮点数",
            });
        }
        if !self.max_slope_error.is_finite() || self.max_slope_error < 0.0 {
            return Err(ThinFitError::InvalidBudget {
                field: "max_slope_error",
                reason: "必须为非负有限浮点数",
            });
        }
        if !self.max_chord_deviation.is_finite() || self.max_chord_deviation < 0.0 {
            return Err(ThinFitError::InvalidBudget {
                field: "max_chord_deviation",
                reason: "必须为非负有限浮点数",
            });
        }
        if self.max_points < 2 {
            return Err(ThinFitError::InvalidBudget {
                field: "max_points",
                reason: "输出点上限至少为 2",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThinFitError {
    EmptyPoints,
    InsufficientPoints {
        count: usize,
    },
    NonFiniteValue {
        tick: u64,
    },
    NonMonotonicTick {
        prev_tick: u64,
        next_tick: u64,
    },
    InvalidBudget {
        field: &'static str,
        reason: &'static str,
    },
    InvalidParameter {
        reason: &'static str,
    },
    TickOutOfRange {
        tick: u64,
        start: u64,
        end: u64,
    },
    NonMonotonicSegment {
        start: u64,
        end: u64,
    },
    EmptySegments,
}

impl fmt::Display for ThinFitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPoints => write!(f, "自动化曲线点集不能为空"),
            Self::InsufficientPoints { count } => {
                write!(f, "自动化曲线点数不足：当前 {count} 个，至少需要 2 个")
            }
            Self::NonFiniteValue { tick } => {
                write!(f, "时间刻 {tick} 处存在非有限数值")
            }
            Self::NonMonotonicTick {
                prev_tick,
                next_tick,
            } => {
                write!(f, "时间刻未保持单调递增：{next_tick} 小于 {prev_tick}")
            }
            Self::InvalidBudget { field, reason } => {
                write!(f, "误差预算参数 {field} 无效：{reason}")
            }
            Self::InvalidParameter { reason } => {
                write!(f, "拟合参数无效：{reason}")
            }
            Self::TickOutOfRange { tick, start, end } => {
                write!(f, "查询时间刻 {tick} 超出曲线范围 [{start}, {end}]")
            }
            Self::NonMonotonicSegment { start, end } => {
                write!(f, "贝塞尔段 [{start}, {end}] 在时间轴上非单调")
            }
            Self::EmptySegments => write!(f, "贝塞尔拟合段集合不能为空"),
        }
    }
}

impl std::error::Error for ThinFitError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RdpConfig {
    pub epsilon: f64,
    pub min_tick_gap: u64,
    pub preserve_extremes: bool,
    pub max_output_points: usize,
}

impl RdpConfig {
    pub fn from_budget(budget: &ErrorBudgetSpec) -> Result<Self, ThinFitError> {
        budget.validate()?;
        Ok(Self {
            epsilon: budget.max_chord_deviation,
            min_tick_gap: budget.min_tick_gap,
            preserve_extremes: budget.preserve_extremes,
            max_output_points: budget.max_points,
        })
    }

    pub fn validate(&self) -> Result<(), ThinFitError> {
        if !self.epsilon.is_finite() || self.epsilon < 0.0 {
            return Err(ThinFitError::InvalidParameter {
                reason: "抽稀阈值必须为非负有限浮点数",
            });
        }
        if self.max_output_points < 2 {
            return Err(ThinFitError::InvalidParameter {
                reason: "抽稀输出点数上限至少为 2",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RdpResult {
    pub kept_indices: Vec<usize>,
    pub points: Vec<AutomationPoint>,
    pub max_vertical_error: f64,
    pub max_perpendicular_error: f64,
    pub compression_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: AutomationPoint,
    pub c1_tick: f64,
    pub c1_value: f64,
    pub c2_tick: f64,
    pub c2_value: f64,
    pub p3: AutomationPoint,
}

impl CubicBezierSegment {
    pub fn is_monotonic_in_tick(&self) -> bool {
        let start = self.p0.tick as f64;
        let end = self.p3.tick as f64;
        if end < start {
            return false;
        }
        if !self.c1_tick.is_finite()
            || !self.c2_tick.is_finite()
            || !self.c1_value.is_finite()
            || !self.c2_value.is_finite()
        {
            return false;
        }
        self.c1_tick >= start
            && self.c1_tick <= end
            && self.c2_tick >= start
            && self.c2_tick <= end
            && self.c1_tick <= self.c2_tick + (end - start) * 0.5
    }

    pub fn evaluate(&self, u: f64) -> (f64, f64) {
        let t = u.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        let b0 = inv * inv * inv;
        let b1 = 3.0 * inv * inv * t;
        let b2 = 3.0 * inv * t * t;
        let b3 = t * t * t;
        let tick = b0 * (self.p0.tick as f64)
            + b1 * self.c1_tick
            + b2 * self.c2_tick
            + b3 * (self.p3.tick as f64);
        let value =
            b0 * self.p0.value + b1 * self.c1_value + b2 * self.c2_value + b3 * self.p3.value;
        (tick, value)
    }

    pub fn evaluate_derivative(&self, u: f64) -> (f64, f64) {
        let t = u.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        let dt0 = self.c1_tick - (self.p0.tick as f64);
        let dt1 = self.c2_tick - self.c1_tick;
        let dt2 = (self.p3.tick as f64) - self.c2_tick;
        let dv0 = self.c1_value - self.p0.value;
        let dv1 = self.c2_value - self.c1_value;
        let dv2 = self.p3.value - self.c2_value;
        let d_tick = 3.0 * (inv * inv * dt0 + 2.0 * inv * t * dt1 + t * t * dt2);
        let d_val = 3.0 * (inv * inv * dv0 + 2.0 * inv * t * dv1 + t * t * dv2);
        (d_tick, d_val)
    }

    pub fn solve_u_for_tick(&self, target_tick: f64) -> Result<f64, ThinFitError> {
        let start = self.p0.tick as f64;
        let end = self.p3.tick as f64;
        if target_tick < start || target_tick > end {
            return Err(ThinFitError::TickOutOfRange {
                tick: target_tick.max(0.0) as u64,
                start: self.p0.tick,
                end: self.p3.tick,
            });
        }
        if (end - start).abs() <= f64::EPSILON {
            return Ok(0.0);
        }
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut mid = (target_tick - start) / (end - start);
        for _ in 0..48 {
            let (t_val, _) = self.evaluate(mid);
            let err = t_val - target_tick;
            if err.abs() <= 1e-9 {
                return Ok(mid);
            }
            if err < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
            mid = 0.5 * (lo + hi);
        }
        Ok(mid)
    }

    pub fn sample_at_tick(&self, tick: f64) -> Result<f64, ThinFitError> {
        if !self.is_monotonic_in_tick() {
            return Err(ThinFitError::NonMonotonicSegment {
                start: self.p0.tick,
                end: self.p3.tick,
            });
        }
        let u = self.solve_u_for_tick(tick)?;
        let (_, val) = self.evaluate(u);
        Ok(val)
    }

    pub fn slope_at_tick(&self, tick: f64) -> Result<f64, ThinFitError> {
        let u = self.solve_u_for_tick(tick)?;
        let (dt, dv) = self.evaluate_derivative(u);
        if dt.abs() <= 1e-12 {
            return Ok(0.0);
        }
        Ok(dv / dt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitErrorMetrics {
    pub max_vertical_error: f64,
    pub rms_vertical_error: f64,
    pub max_slope_error: f64,
    pub integral_area_error: f64,
    pub worst_tick: u64,
    pub segment_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetAuditReport {
    pub within_budget: bool,
    pub metrics: FitErrorMetrics,
    pub violations: Vec<String>,
    pub segment_errors: BTreeMap<usize, f64>,
    pub preserved_extreme_indices: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BezierFitResult {
    pub segments: Vec<CubicBezierSegment>,
    pub metrics: FitErrorMetrics,
    pub audit: BudgetAuditReport,
    pub compression_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchLaneSummary {
    pub source_points: usize,
    pub segment_count: usize,
    pub max_vertical_error: f64,
    pub within_budget: bool,
    pub compression_ratio: f64,
}

pub fn validate_points(points: &[AutomationPoint]) -> Result<(), ThinFitError> {
    if points.is_empty() {
        return Err(ThinFitError::EmptyPoints);
    }
    if points.len() < 2 {
        return Err(ThinFitError::InsufficientPoints {
            count: points.len(),
        });
    }
    for (idx, pt) in points.iter().enumerate() {
        if !pt.value.is_finite() {
            return Err(ThinFitError::NonFiniteValue { tick: pt.tick });
        }
        if idx > 0 {
            let prev = points[idx - 1];
            if pt.tick < prev.tick {
                return Err(ThinFitError::NonMonotonicTick {
                    prev_tick: prev.tick,
                    next_tick: pt.tick,
                });
            }
        }
    }
    Ok(())
}

pub fn find_local_extremes(points: &[AutomationPoint]) -> BTreeSet<usize> {
    let mut extremes = BTreeSet::new();
    if points.len() < 3 {
        return extremes;
    }
    for i in 1..(points.len() - 1) {
        let prev = points[i - 1].value;
        let curr = points[i].value;
        let next = points[i + 1].value;
        let is_peak = curr > prev && curr >= next;
        let is_valley = curr < prev && curr <= next;
        if is_peak || is_valley {
            extremes.insert(i);
        }
    }
    extremes
}

fn vertical_distance_to_segment(
    pt: AutomationPoint,
    a: AutomationPoint,
    b: AutomationPoint,
) -> f64 {
    let dt = (b.tick as f64) - (a.tick as f64);
    if dt.abs() <= f64::EPSILON {
        return (pt.value - a.value).abs();
    }
    let ratio = (((pt.tick as f64) - (a.tick as f64)) / dt).clamp(0.0, 1.0);
    let interp = a.value + (b.value - a.value) * ratio;
    (pt.value - interp).abs()
}

fn perpendicular_distance_to_segment(
    pt: AutomationPoint,
    a: AutomationPoint,
    b: AutomationPoint,
    tick_scale: f64,
) -> f64 {
    let ax = (a.tick as f64) * tick_scale;
    let ay = a.value;
    let bx = (b.tick as f64) * tick_scale;
    let by = b.value;
    let px = (pt.tick as f64) * tick_scale;
    let py = pt.value;
    let dx = bx - ax;
    let dy = by - ay;
    let denom_sq = dx * dx + dy * dy;
    if denom_sq <= f64::EPSILON {
        let ex = px - ax;
        let ey = py - ay;
        return (ex * ex + ey * ey).sqrt();
    }
    let cross = (dx * (py - ay) - dy * (px - ax)).abs();
    cross / denom_sq.sqrt()
}

pub fn rdp_simplify(
    points: &[AutomationPoint],
    config: &RdpConfig,
) -> Result<RdpResult, ThinFitError> {
    validate_points(points)?;
    config.validate()?;
    let n = points.len();
    let total_ticks = (points[n - 1].tick.saturating_sub(points[0].tick)).max(1) as f64;
    let tick_scale = 1.0 / total_ticks;

    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;

    if config.preserve_extremes {
        for idx in find_local_extremes(points) {
            keep[idx] = true;
        }
    }

    let mut stack: Vec<(usize, usize)> = vec![(0, n - 1)];
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let mut best_idx = start;
        let mut best_dist = -1.0_f64;
        for (idx, pt) in points.iter().enumerate().take(end).skip(start + 1) {
            let gap_ok = pt.tick.saturating_sub(points[start].tick) >= config.min_tick_gap
                && points[end].tick.saturating_sub(pt.tick) >= config.min_tick_gap;
            if !gap_ok && !keep[idx] {
                continue;
            }
            let d = perpendicular_distance_to_segment(*pt, points[start], points[end], tick_scale);
            let v = vertical_distance_to_segment(*pt, points[start], points[end]);
            let score = d.max(v);
            if score > best_dist {
                best_dist = score;
                best_idx = idx;
            }
        }
        if best_idx > start && best_idx < end && best_dist > config.epsilon {
            keep[best_idx] = true;
            stack.push((start, best_idx));
            stack.push((best_idx, end));
        }
    }

    let mut kept_indices: Vec<usize> = keep
        .iter()
        .enumerate()
        .filter_map(|(i, &flag)| if flag { Some(i) } else { None })
        .collect();

    while kept_indices.len() > config.max_output_points {
        let mut drop_pos = 1_usize;
        let mut min_err = f64::INFINITY;
        for pos in 1..(kept_indices.len() - 1) {
            let prev = points[kept_indices[pos - 1]];
            let curr = points[kept_indices[pos]];
            let next = points[kept_indices[pos + 1]];
            let err = vertical_distance_to_segment(curr, prev, next);
            if err < min_err {
                min_err = err;
                drop_pos = pos;
            }
        }
        kept_indices.remove(drop_pos);
    }

    let out_points: Vec<AutomationPoint> = kept_indices.iter().map(|&i| points[i]).collect();

    let mut max_v = 0.0_f64;
    let mut max_p = 0.0_f64;
    for w in kept_indices.windows(2) {
        let a = w[0];
        let b = w[1];
        for pt in points.iter().take(b).skip(a + 1) {
            let v = vertical_distance_to_segment(*pt, points[a], points[b]);
            let p = perpendicular_distance_to_segment(*pt, points[a], points[b], tick_scale);
            if v > max_v {
                max_v = v;
            }
            if p > max_p {
                max_p = p;
            }
        }
    }

    let compression_ratio = (out_points.len() as f64) / (n as f64);
    Ok(RdpResult {
        kept_indices,
        points: out_points,
        max_vertical_error: max_v,
        max_perpendicular_error: max_p,
        compression_ratio,
    })
}

fn fit_single_segment(slice: &[AutomationPoint]) -> CubicBezierSegment {
    let p0 = slice[0];
    let p3 = slice[slice.len() - 1];
    let dt = (p3.tick as f64) - (p0.tick as f64);
    let c1_tick = (p0.tick as f64) + dt / 3.0;
    let c2_tick = (p3.tick as f64) - dt / 3.0;

    if slice.len() <= 2 || dt.abs() <= f64::EPSILON {
        let dv = p3.value - p0.value;
        return CubicBezierSegment {
            p0,
            c1_tick,
            c1_value: p0.value + dv / 3.0,
            c2_tick,
            c2_value: p0.value + (2.0 * dv) / 3.0,
            p3,
        };
    }

    let mut a11 = 0.0_f64;
    let mut a12 = 0.0_f64;
    let mut a22 = 0.0_f64;
    let mut rhs1 = 0.0_f64;
    let mut rhs2 = 0.0_f64;

    for pt in slice.iter().take(slice.len() - 1).skip(1) {
        let u = (((pt.tick as f64) - (p0.tick as f64)) / dt).clamp(0.0, 1.0);
        let inv = 1.0 - u;
        let b0 = inv * inv * inv;
        let b1 = 3.0 * inv * inv * u;
        let b2 = 3.0 * inv * u * u;
        let b3 = u * u * u;
        let residual = pt.value - (b0 * p0.value + b3 * p3.value);
        a11 += b1 * b1;
        a12 += b1 * b2;
        a22 += b2 * b2;
        rhs1 += b1 * residual;
        rhs2 += b2 * residual;
    }

    let det = a11 * a22 - a12 * a12;
    let (mut c1_val, mut c2_val) = if det.abs() > 1e-12 {
        let x1 = (a22 * rhs1 - a12 * rhs2) / det;
        let x2 = (a11 * rhs2 - a12 * rhs1) / det;
        (x1, x2)
    } else {
        let dv = p3.value - p0.value;
        (p0.value + dv / 3.0, p0.value + (2.0 * dv) / 3.0)
    };

    let mut min_v = p0.value.min(p3.value);
    let mut max_v = p0.value.max(p3.value);
    for pt in slice {
        if pt.value < min_v {
            min_v = pt.value;
        }
        if pt.value > max_v {
            max_v = pt.value;
        }
    }
    let span = (max_v - min_v).max(1e-6);
    let pad = span * 0.5;
    c1_val = c1_val.clamp(min_v - pad, max_v + pad);
    c2_val = c2_val.clamp(min_v - pad, max_v + pad);

    CubicBezierSegment {
        p0,
        c1_tick,
        c1_value: c1_val,
        c2_tick,
        c2_value: c2_val,
        p3,
    }
}

fn segment_worst_error(
    seg: &CubicBezierSegment,
    points: &[AutomationPoint],
    start: usize,
    end: usize,
) -> (usize, f64) {
    let mut worst_idx = start;
    let mut worst_err = 0.0_f64;
    for (idx, pt) in points.iter().enumerate().take(end + 1).skip(start) {
        if let Ok(fitted) = seg.sample_at_tick(pt.tick as f64) {
            let err = (pt.value - fitted).abs();
            if err > worst_err {
                worst_err = err;
                worst_idx = idx;
            }
        }
    }
    (worst_idx, worst_err)
}

pub fn evaluate_fitted_curve(
    segments: &[CubicBezierSegment],
    tick: u64,
) -> Result<f64, ThinFitError> {
    let first = segments.first().ok_or(ThinFitError::EmptySegments)?;
    let last = segments.last().ok_or(ThinFitError::EmptySegments)?;
    if tick < first.p0.tick || tick > last.p3.tick {
        return Err(ThinFitError::TickOutOfRange {
            tick,
            start: first.p0.tick,
            end: last.p3.tick,
        });
    }
    for seg in segments {
        if tick >= seg.p0.tick && tick <= seg.p3.tick {
            return seg.sample_at_tick(tick as f64);
        }
    }
    Err(ThinFitError::TickOutOfRange {
        tick,
        start: first.p0.tick,
        end: last.p3.tick,
    })
}

pub fn fit_automation_curve(
    points: &[AutomationPoint],
    budget: &ErrorBudgetSpec,
) -> Result<BezierFitResult, ThinFitError> {
    validate_points(points)?;
    budget.validate()?;

    let preserved_extremes = if budget.preserve_extremes {
        find_local_extremes(points)
    } else {
        BTreeSet::new()
    };

    let rdp_cfg = RdpConfig::from_budget(budget)?;
    let rdp = rdp_simplify(points, &rdp_cfg)?;
    let mut anchors = rdp.kept_indices;
    if anchors.is_empty() {
        anchors.push(0);
        anchors.push(points.len() - 1);
    }

    let max_segments = budget.max_points.saturating_sub(1).max(1);
    let mut idx = 0_usize;
    while idx + 1 < anchors.len() && (anchors.len() - 1) < max_segments {
        let s = anchors[idx];
        let e = anchors[idx + 1];
        if e <= s + 1 {
            idx += 1;
            continue;
        }
        let seg = fit_single_segment(&points[s..=e]);
        let (worst_idx, worst_err) = segment_worst_error(&seg, points, s, e);
        if worst_err > budget.max_vertical_error && worst_idx > s && worst_idx < e {
            anchors.insert(idx + 1, worst_idx);
        } else {
            idx += 1;
        }
    }

    let mut segments = Vec::with_capacity(anchors.len().saturating_sub(1));
    let mut segment_errors = BTreeMap::new();
    let mut max_vertical = 0.0_f64;
    let mut sum_sq_vertical = 0.0_f64;
    let mut sample_count = 0_usize;
    let mut max_slope = 0.0_f64;
    let mut area_error = 0.0_f64;
    let mut worst_tick = points[0].tick;

    for (seg_idx, w) in anchors.windows(2).enumerate() {
        let s = w[0];
        let e = w[1];
        let seg = fit_single_segment(&points[s..=e]);
        let mut seg_max_err = 0.0_f64;

        for i in s..=e {
            let pt = points[i];
            let fitted = seg.sample_at_tick(pt.tick as f64)?;
            let err = (pt.value - fitted).abs();
            if err > seg_max_err {
                seg_max_err = err;
            }
            if err > max_vertical {
                max_vertical = err;
                worst_tick = pt.tick;
            }
            sum_sq_vertical += err * err;
            sample_count += 1;

            if i > s {
                let prev = points[i - 1];
                let dt = (pt.tick as f64) - (prev.tick as f64);
                if dt > f64::EPSILON {
                    let prev_fitted = seg.sample_at_tick(prev.tick as f64)?;
                    let e0 = (prev.value - prev_fitted).abs();
                    area_error += 0.5 * (e0 + err) * dt;
                    let orig_slope = (pt.value - prev.value) / dt;
                    let fit_slope = seg.slope_at_tick(0.5 * ((prev.tick + pt.tick) as f64))?;
                    let slope_err = (orig_slope - fit_slope).abs();
                    if slope_err > max_slope {
                        max_slope = slope_err;
                    }
                }
            }
        }
        segment_errors.insert(seg_idx, seg_max_err);
        segments.push(seg);
    }

    let rms_vertical = if sample_count > 0 {
        (sum_sq_vertical / (sample_count as f64)).sqrt()
    } else {
        0.0
    };

    let metrics = FitErrorMetrics {
        max_vertical_error: max_vertical,
        rms_vertical_error: rms_vertical,
        max_slope_error: max_slope,
        integral_area_error: area_error,
        worst_tick,
        segment_count: segments.len(),
    };

    let mut violations = Vec::new();
    if metrics.max_vertical_error > budget.max_vertical_error {
        violations.push(format!(
            "最大垂直误差 {:.6} 超出预算 {:.6}",
            metrics.max_vertical_error, budget.max_vertical_error
        ));
    }
    if metrics.integral_area_error > budget.max_area_error {
        violations.push(format!(
            "积分面积误差 {:.6} 超出预算 {:.6}",
            metrics.integral_area_error, budget.max_area_error
        ));
    }
    if metrics.max_slope_error > budget.max_slope_error {
        violations.push(format!(
            "最大斜率误差 {:.6} 超出预算 {:.6}",
            metrics.max_slope_error, budget.max_slope_error
        ));
    }
    if anchors.len() > budget.max_points {
        violations.push(format!(
            "锚点总数 {} 超出上限 {}",
            anchors.len(),
            budget.max_points
        ));
    }

    let audit = BudgetAuditReport {
        within_budget: violations.is_empty(),
        metrics,
        violations,
        segment_errors,
        preserved_extreme_indices: preserved_extremes,
    };

    let compression_ratio = (anchors.len() as f64) / (points.len() as f64);
    Ok(BezierFitResult {
        segments,
        metrics,
        audit,
        compression_ratio,
    })
}

pub fn compress_batch_lanes(
    lanes: &BTreeMap<String, Vec<AutomationPoint>>,
    budget: &ErrorBudgetSpec,
) -> Result<BTreeMap<String, BezierFitResult>, ThinFitError> {
    budget.validate()?;
    let mut output = BTreeMap::new();
    for (name, points) in lanes {
        let res = fit_automation_curve(points, budget)?;
        output.insert(name.clone(), res);
    }
    Ok(output)
}

pub fn summarize_batch_lanes(
    lanes: &BTreeMap<String, Vec<AutomationPoint>>,
    results: &BTreeMap<String, BezierFitResult>,
) -> BTreeMap<String, BatchLaneSummary> {
    let mut summaries = BTreeMap::new();
    for (name, res) in results {
        let source_points = lanes.get(name).map_or(0, Vec::len);
        summaries.insert(
            name.clone(),
            BatchLaneSummary {
                source_points,
                segment_count: res.segments.len(),
                max_vertical_error: res.metrics.max_vertical_error,
                within_budget: res.audit.within_budget,
                compression_ratio: res.compression_ratio,
            },
        );
    }
    summaries
}

#[cfg(test)]
mod tests;
