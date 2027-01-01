use std::error::Error;
use std::fmt;

const DEFAULT_ARC_LUT_STEPS: usize = 64;
const MIN_ARC_LUT_STEPS: usize = 8;
const MAX_ARC_LUT_STEPS: usize = 1024;
const DEFAULT_SAMPLE_COUNT: usize = 32;
const MIN_SAMPLE_COUNT: usize = 2;
const MAX_SAMPLE_COUNT: usize = 4096;
const MIN_TENSION: f64 = 0.0;
const MAX_TENSION: f64 = 1.0;
const MIN_SPAN_X: f64 = 1e-9;
const MONOTONIC_EPS: f64 = 1e-9;
const DEFAULT_VALUE_MIN: f64 = 0.0;
const DEFAULT_VALUE_MAX: f64 = 1.0;
const BISECT_MAX_ITERS: usize = 48;
const BISECT_TOL: f64 = 1e-9;
const MAX_CONSTRAIN_ITERS: usize = 16;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum BezierCurveError {
    NonFiniteInput {
        field: &'static str,
        value: f64,
    },
    TensionOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidXSpan {
        start_x: f64,
        end_x: f64,
    },
    InvalidValueBounds {
        min_value: f64,
        max_value: f64,
    },
    ControlPointOutOfXBounds {
        field: &'static str,
        x: f64,
        min_x: f64,
        max_x: f64,
    },
    ControlPointOutOfYBounds {
        field: &'static str,
        y: f64,
        min_y: f64,
        max_y: f64,
    },
    NonMonotonicCurve {
        t: f64,
        dx: f64,
    },
    InvalidSampleCount {
        count: usize,
        min: usize,
        max: usize,
    },
    InvalidLutSteps {
        steps: usize,
        min: usize,
        max: usize,
    },
    TargetXOutOfRange {
        x: f64,
        start_x: f64,
        end_x: f64,
    },
    DegenerateCurve,
}

impl BezierCurveError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput { field, value } => {
                format!("字段 {field} 存在非有限数值：{value}")
            }
            Self::TensionOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                format!("张力参数 {field} 超出合法范围 [{min}, {max}]：{value}")
            }
            Self::InvalidXSpan { start_x, end_x } => {
                format!("时间轴跨度无效：起点 {start_x} 必须小于终点 {end_x}")
            }
            Self::InvalidValueBounds {
                min_value,
                max_value,
            } => {
                format!("参数值边界无效：下界 {min_value} 必须小于上界 {max_value}")
            }
            Self::ControlPointOutOfXBounds {
                field,
                x,
                min_x,
                max_x,
            } => {
                format!("控制点 {field} 横坐标 {x} 超出时间区间 [{min_x}, {max_x}]")
            }
            Self::ControlPointOutOfYBounds {
                field,
                y,
                min_y,
                max_y,
            } => {
                format!("控制点 {field} 纵坐标 {y} 超出边界 [{min_y}, {max_y}]")
            }
            Self::NonMonotonicCurve { t, dx } => {
                format!("曲线在参数 t={t} 处出现回折，导数 dx/dt={dx}")
            }
            Self::InvalidSampleCount { count, min, max } => {
                format!("采样点数 {count} 超出合法范围 [{min}, {max}]")
            }
            Self::InvalidLutSteps { steps, min, max } => {
                format!("弧长查找表步数 {steps} 超出合法范围 [{min}, {max}]")
            }
            Self::TargetXOutOfRange { x, start_x, end_x } => {
                format!("目标时间坐标 {x} 超出曲线区间 [{start_x}, {end_x}]")
            }
            Self::DegenerateCurve => "曲线退化，弧长为零，无法执行均匀弧长采样".to_string(),
        }
    }
}

impl fmt::Display for BezierCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BezierCurveError {}

fn ensure_finite(field: &'static str, value: f64) -> Result<f64, BezierCurveError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(BezierCurveError::NonFiniteInput { field, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn new(x: f64, y: f64) -> Result<Self, BezierCurveError> {
        let vx = ensure_finite("x", x)?;
        let vy = ensure_finite("y", y)?;
        Ok(Self { x: vx, y: vy })
    }

    pub fn clamp_y(self, bounds: ValueBounds) -> Self {
        Self {
            x: self.x,
            y: bounds.clamp(self.y),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueBounds {
    pub min: f64,
    pub max: f64,
}

impl Default for ValueBounds {
    fn default() -> Self {
        Self {
            min: DEFAULT_VALUE_MIN,
            max: DEFAULT_VALUE_MAX,
        }
    }
}

impl ValueBounds {
    pub fn new(min: f64, max: f64) -> Result<Self, BezierCurveError> {
        let lo = ensure_finite("bounds.min", min)?;
        let hi = ensure_finite("bounds.max", max)?;
        if lo >= hi {
            return Err(BezierCurveError::InvalidValueBounds {
                min_value: lo,
                max_value: hi,
            });
        }
        Ok(Self { min: lo, max: hi })
    }

    pub fn clamp(self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.min;
        }
        value.clamp(self.min, self.max)
    }

    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TensionParams {
    pub out_tension: f64,
    pub in_tension: f64,
    pub out_slope: f64,
    pub in_slope: f64,
}

impl Default for TensionParams {
    fn default() -> Self {
        Self {
            out_tension: 0.33,
            in_tension: 0.33,
            out_slope: 0.0,
            in_slope: 0.0,
        }
    }
}

impl TensionParams {
    pub fn new(
        out_tension: f64,
        in_tension: f64,
        out_slope: f64,
        in_slope: f64,
    ) -> Result<Self, BezierCurveError> {
        let params = Self {
            out_tension,
            in_tension,
            out_slope,
            in_slope,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn ease_in_out() -> Self {
        Self {
            out_tension: 0.42,
            in_tension: 0.42,
            out_slope: 0.0,
            in_slope: 0.0,
        }
    }

    pub fn linear() -> Self {
        Self {
            out_tension: 1.0 / 3.0,
            in_tension: 1.0 / 3.0,
            out_slope: 0.0,
            in_slope: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), BezierCurveError> {
        let out_t = ensure_finite("out_tension", self.out_tension)?;
        let in_t = ensure_finite("in_tension", self.in_tension)?;
        ensure_finite("out_slope", self.out_slope)?;
        ensure_finite("in_slope", self.in_slope)?;
        if !(MIN_TENSION..=MAX_TENSION).contains(&out_t) {
            return Err(BezierCurveError::TensionOutOfRange {
                field: "out_tension",
                value: out_t,
                min: MIN_TENSION,
                max: MAX_TENSION,
            });
        }
        if !(MIN_TENSION..=MAX_TENSION).contains(&in_t) {
            return Err(BezierCurveError::TensionOutOfRange {
                field: "in_tension",
                value: in_t,
                min: MIN_TENSION,
                max: MAX_TENSION,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryClampMode {
    ClampToBounds,
    RejectOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplingConfig {
    pub sample_count: usize,
    pub lut_steps: usize,
    pub bounds: ValueBounds,
    pub clamp_mode: BoundaryClampMode,
}

impl Default for SamplingConfig {
    fn default() -> Self {
        Self {
            sample_count: DEFAULT_SAMPLE_COUNT,
            lut_steps: DEFAULT_ARC_LUT_STEPS,
            bounds: ValueBounds::default(),
            clamp_mode: BoundaryClampMode::ClampToBounds,
        }
    }
}

impl SamplingConfig {
    pub fn new(
        sample_count: usize,
        lut_steps: usize,
        bounds: ValueBounds,
        clamp_mode: BoundaryClampMode,
    ) -> Result<Self, BezierCurveError> {
        let cfg = Self {
            sample_count,
            lut_steps,
            bounds,
            clamp_mode,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BezierCurveError> {
        if !(MIN_SAMPLE_COUNT..=MAX_SAMPLE_COUNT).contains(&self.sample_count) {
            return Err(BezierCurveError::InvalidSampleCount {
                count: self.sample_count,
                min: MIN_SAMPLE_COUNT,
                max: MAX_SAMPLE_COUNT,
            });
        }
        if !(MIN_ARC_LUT_STEPS..=MAX_ARC_LUT_STEPS).contains(&self.lut_steps) {
            return Err(BezierCurveError::InvalidLutSteps {
                steps: self.lut_steps,
                min: MIN_ARC_LUT_STEPS,
                max: MAX_ARC_LUT_STEPS,
            });
        }
        ValueBounds::new(self.bounds.min, self.bounds.max)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezierSegment {
    pub fn new(
        p0: Point2D,
        p1: Point2D,
        p2: Point2D,
        p3: Point2D,
    ) -> Result<Self, BezierCurveError> {
        ensure_finite("p0.x", p0.x)?;
        ensure_finite("p0.y", p0.y)?;
        ensure_finite("p1.x", p1.x)?;
        ensure_finite("p1.y", p1.y)?;
        ensure_finite("p2.x", p2.x)?;
        ensure_finite("p2.y", p2.y)?;
        ensure_finite("p3.x", p3.x)?;
        ensure_finite("p3.y", p3.y)?;
        if p3.x - p0.x <= MIN_SPAN_X {
            return Err(BezierCurveError::InvalidXSpan {
                start_x: p0.x,
                end_x: p3.x,
            });
        }
        if p1.x < p0.x - MONOTONIC_EPS || p1.x > p3.x + MONOTONIC_EPS {
            return Err(BezierCurveError::ControlPointOutOfXBounds {
                field: "p1",
                x: p1.x,
                min_x: p0.x,
                max_x: p3.x,
            });
        }
        if p2.x < p0.x - MONOTONIC_EPS || p2.x > p3.x + MONOTONIC_EPS {
            return Err(BezierCurveError::ControlPointOutOfXBounds {
                field: "p2",
                x: p2.x,
                min_x: p0.x,
                max_x: p3.x,
            });
        }
        let seg = Self { p0, p1, p2, p3 };
        seg.check_monotonic_x()?;
        Ok(seg)
    }

    pub fn from_tension(
        start: Point2D,
        end: Point2D,
        tension: TensionParams,
        bounds: ValueBounds,
        clamp_mode: BoundaryClampMode,
    ) -> Result<Self, BezierCurveError> {
        let valid_bounds = ValueBounds::new(bounds.min, bounds.max)?;
        tension.validate()?;
        ensure_finite("start.x", start.x)?;
        ensure_finite("start.y", start.y)?;
        ensure_finite("end.x", end.x)?;
        ensure_finite("end.y", end.y)?;
        let span_x = end.x - start.x;
        if span_x <= MIN_SPAN_X {
            return Err(BezierCurveError::InvalidXSpan {
                start_x: start.x,
                end_x: end.x,
            });
        }
        let p0 = apply_y_policy(start, "p0", valid_bounds, clamp_mode)?;
        let p3 = apply_y_policy(end, "p3", valid_bounds, clamp_mode)?;
        let raw_p1 = Point2D::new(
            p0.x + span_x * tension.out_tension,
            p0.y + span_x * tension.out_slope * tension.out_tension,
        )?;
        let raw_p2 = Point2D::new(
            p3.x - span_x * tension.in_tension,
            p3.y - span_x * tension.in_slope * tension.in_tension,
        )?;
        let p1 = apply_y_policy(raw_p1, "p1", valid_bounds, clamp_mode)?;
        let p2 = apply_y_policy(raw_p2, "p2", valid_bounds, clamp_mode)?;
        Self::new(p0, p1, p2, p3)
    }

    pub fn constrain_monotonic_x(&self) -> Result<Self, BezierCurveError> {
        ensure_finite("p0.x", self.p0.x)?;
        ensure_finite("p0.y", self.p0.y)?;
        ensure_finite("p1.x", self.p1.x)?;
        ensure_finite("p1.y", self.p1.y)?;
        ensure_finite("p2.x", self.p2.x)?;
        ensure_finite("p2.y", self.p2.y)?;
        ensure_finite("p3.x", self.p3.x)?;
        ensure_finite("p3.y", self.p3.y)?;
        if self.p3.x - self.p0.x <= MIN_SPAN_X {
            return Err(BezierCurveError::InvalidXSpan {
                start_x: self.p0.x,
                end_x: self.p3.x,
            });
        }
        let mut p1x = self.p1.x.clamp(self.p0.x, self.p3.x);
        let mut p2x = self.p2.x.clamp(self.p0.x, self.p3.x);
        let mut candidate = Self {
            p0: self.p0,
            p1: Point2D {
                x: p1x,
                y: self.p1.y,
            },
            p2: Point2D {
                x: p2x,
                y: self.p2.y,
            },
            p3: self.p3,
        };
        if candidate.check_monotonic_x().is_ok() {
            return Ok(candidate);
        }
        if p1x > p2x {
            let mid = 0.5 * (p1x + p2x);
            p1x = mid;
            p2x = mid;
            candidate.p1.x = p1x;
            candidate.p2.x = p2x;
            if candidate.check_monotonic_x().is_ok() {
                return Ok(candidate);
            }
        }
        let out_span = p1x - self.p0.x;
        let in_span = self.p3.x - p2x;
        let mut scale = 0.9;
        for _ in 0..MAX_CONSTRAIN_ITERS {
            candidate.p1.x = self.p0.x + out_span * scale;
            candidate.p2.x = self.p3.x - in_span * scale;
            if candidate.check_monotonic_x().is_ok() {
                return Ok(candidate);
            }
            scale *= 0.85;
        }
        let span = self.p3.x - self.p0.x;
        candidate.p1.x = self.p0.x + span / 3.0;
        candidate.p2.x = self.p0.x + (2.0 * span) / 3.0;
        candidate.check_monotonic_x()?;
        Ok(candidate)
    }

    pub fn eval(&self, t: f64) -> Point2D {
        let u = t.clamp(0.0, 1.0);
        let inv = 1.0 - u;
        let inv2 = inv * inv;
        let inv3 = inv2 * inv;
        let u2 = u * u;
        let u3 = u2 * u;
        let b0 = inv3;
        let b1 = 3.0 * inv2 * u;
        let b2 = 3.0 * inv * u2;
        let b3 = u3;
        Point2D {
            x: b0 * self.p0.x + b1 * self.p1.x + b2 * self.p2.x + b3 * self.p3.x,
            y: b0 * self.p0.y + b1 * self.p1.y + b2 * self.p2.y + b3 * self.p3.y,
        }
    }

    pub fn eval_clamped(&self, t: f64, bounds: ValueBounds) -> Point2D {
        self.eval(t).clamp_y(bounds)
    }

    pub fn derivative(&self, t: f64) -> Point2D {
        let u = t.clamp(0.0, 1.0);
        let inv = 1.0 - u;
        let c0 = 3.0 * inv * inv;
        let c1 = 6.0 * inv * u;
        let c2 = 3.0 * u * u;
        Point2D {
            x: c0 * (self.p1.x - self.p0.x)
                + c1 * (self.p2.x - self.p1.x)
                + c2 * (self.p3.x - self.p2.x),
            y: c0 * (self.p1.y - self.p0.y)
                + c1 * (self.p2.y - self.p1.y)
                + c2 * (self.p3.y - self.p2.y),
        }
    }

    pub fn second_derivative(&self, t: f64) -> Point2D {
        let u = t.clamp(0.0, 1.0);
        let inv = 1.0 - u;
        let d0 = 6.0 * inv;
        let d1 = 6.0 * u;
        Point2D {
            x: d0 * (self.p2.x - 2.0 * self.p1.x + self.p0.x)
                + d1 * (self.p3.x - 2.0 * self.p2.x + self.p1.x),
            y: d0 * (self.p2.y - 2.0 * self.p1.y + self.p0.y)
                + d1 * (self.p3.y - 2.0 * self.p2.y + self.p1.y),
        }
    }

    pub fn curvature(&self, t: f64) -> f64 {
        let d1 = self.derivative(t);
        let d2 = self.second_derivative(t);
        let denom = (d1.x * d1.x + d1.y * d1.y).powf(1.5);
        if denom <= MIN_SPAN_X {
            return 0.0;
        }
        (d1.x * d2.y - d1.y * d2.x) / denom
    }

    pub fn check_monotonic_x(&self) -> Result<(), BezierCurveError> {
        let a = -self.p0.x + 3.0 * self.p1.x - 3.0 * self.p2.x + self.p3.x;
        let b = 2.0 * (self.p0.x - 2.0 * self.p1.x + self.p2.x);
        let mut critical_t = [0.0_f64, 1.0_f64, 0.5_f64];
        let mut count = 2usize;
        if a.abs() > MONOTONIC_EPS {
            let vertex = -b / (2.0 * a);
            if vertex > 0.0 && vertex < 1.0 {
                critical_t[count] = vertex;
                count += 1;
            }
        }
        for &t in &critical_t[..count] {
            let dx = self.derivative(t).x;
            if dx < -MONOTONIC_EPS {
                return Err(BezierCurveError::NonMonotonicCurve { t, dx });
            }
        }
        Ok(())
    }

    pub fn eval_y_at_x(&self, target_x: f64, bounds: ValueBounds) -> Result<f64, BezierCurveError> {
        let tx = ensure_finite("target_x", target_x)?;
        let valid_bounds = ValueBounds::new(bounds.min, bounds.max)?;
        if tx < self.p0.x - MONOTONIC_EPS || tx > self.p3.x + MONOTONIC_EPS {
            return Err(BezierCurveError::TargetXOutOfRange {
                x: tx,
                start_x: self.p0.x,
                end_x: self.p3.x,
            });
        }
        let clamped_x = tx.clamp(self.p0.x, self.p3.x);
        if (clamped_x - self.p0.x).abs() <= BISECT_TOL {
            return Ok(valid_bounds.clamp(self.p0.y));
        }
        if (clamped_x - self.p3.x).abs() <= BISECT_TOL {
            return Ok(valid_bounds.clamp(self.p3.y));
        }
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut mid = 0.5_f64;
        for _ in 0..BISECT_MAX_ITERS {
            mid = 0.5 * (lo + hi);
            let x = self.eval(mid).x;
            let err = x - clamped_x;
            if err.abs() <= BISECT_TOL {
                break;
            }
            if err < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(valid_bounds.clamp(self.eval(mid).y))
    }
}

fn apply_y_policy(
    point: Point2D,
    field: &'static str,
    bounds: ValueBounds,
    mode: BoundaryClampMode,
) -> Result<Point2D, BezierCurveError> {
    match mode {
        BoundaryClampMode::ClampToBounds => Ok(point.clamp_y(bounds)),
        BoundaryClampMode::RejectOutOfBounds => {
            if bounds.contains(point.y) {
                Ok(point)
            } else {
                Err(BezierCurveError::ControlPointOutOfYBounds {
                    field,
                    y: point.y,
                    min_y: bounds.min,
                    max_y: bounds.max,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcLengthEntry {
    pub t: f64,
    pub length: f64,
    pub point: Point2D,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArcLengthTable {
    total_length: f64,
    entries: Vec<ArcLengthEntry>,
}

impl ArcLengthTable {
    pub fn build(segment: &CubicBezierSegment, lut_steps: usize) -> Result<Self, BezierCurveError> {
        if !(MIN_ARC_LUT_STEPS..=MAX_ARC_LUT_STEPS).contains(&lut_steps) {
            return Err(BezierCurveError::InvalidLutSteps {
                steps: lut_steps,
                min: MIN_ARC_LUT_STEPS,
                max: MAX_ARC_LUT_STEPS,
            });
        }
        segment.check_monotonic_x()?;
        let mut entries = Vec::with_capacity(lut_steps + 1);
        let mut acc = 0.0_f64;
        let mut prev = segment.eval(0.0);
        entries.push(ArcLengthEntry {
            t: 0.0,
            length: 0.0,
            point: prev,
        });
        for i in 1..=lut_steps {
            let t = i as f64 / lut_steps as f64;
            let curr = segment.eval(t);
            let dx = curr.x - prev.x;
            let dy = curr.y - prev.y;
            acc += dx.hypot(dy);
            entries.push(ArcLengthEntry {
                t,
                length: acc,
                point: curr,
            });
            prev = curr;
        }
        if acc <= MIN_SPAN_X || !acc.is_finite() {
            return Err(BezierCurveError::DegenerateCurve);
        }
        Ok(Self {
            total_length: acc,
            entries,
        })
    }

    pub fn total_length(&self) -> f64 {
        self.total_length
    }

    pub fn entries(&self) -> &[ArcLengthEntry] {
        &self.entries
    }

    pub fn t_at_length(&self, target_length: f64) -> f64 {
        if !target_length.is_finite() || target_length <= 0.0 {
            return 0.0;
        }
        if target_length >= self.total_length {
            return 1.0;
        }
        let mut lo = 0usize;
        let mut hi = self.entries.len().saturating_sub(1);
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.entries[mid].length < target_length {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let e0 = self.entries[lo];
        let e1 = self.entries[hi];
        let seg_len = e1.length - e0.length;
        if seg_len <= MIN_SPAN_X {
            return e0.t;
        }
        let alpha = ((target_length - e0.length) / seg_len).clamp(0.0, 1.0);
        e0.t + alpha * (e1.t - e0.t)
    }

    pub fn point_at_length(
        &self,
        segment: &CubicBezierSegment,
        target_length: f64,
        bounds: ValueBounds,
    ) -> Point2D {
        let t = self.t_at_length(target_length);
        segment.eval_clamped(t, bounds)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSample {
    pub index: usize,
    pub t: f64,
    pub arc_length: f64,
    pub normalized_arc: f64,
    pub point: Point2D,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SamplingReport {
    pub total_length: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub max_spacing_error: f64,
    pub is_monotonic_x: bool,
    pub samples: Vec<CurveSample>,
    pub digest: u64,
}

pub fn clamp_segment_values(
    segment: &CubicBezierSegment,
    bounds: ValueBounds,
) -> Result<CubicBezierSegment, BezierCurveError> {
    let valid_bounds = ValueBounds::new(bounds.min, bounds.max)?;
    CubicBezierSegment::new(
        segment.p0.clamp_y(valid_bounds),
        segment.p1.clamp_y(valid_bounds),
        segment.p2.clamp_y(valid_bounds),
        segment.p3.clamp_y(valid_bounds),
    )
}

pub fn sample_uniform_arc_length(
    segment: &CubicBezierSegment,
    config: SamplingConfig,
) -> Result<SamplingReport, BezierCurveError> {
    config.validate()?;
    let active_segment = match config.clamp_mode {
        BoundaryClampMode::ClampToBounds => clamp_segment_values(segment, config.bounds)?,
        BoundaryClampMode::RejectOutOfBounds => {
            apply_y_policy(segment.p0, "p0", config.bounds, config.clamp_mode)?;
            apply_y_policy(segment.p1, "p1", config.bounds, config.clamp_mode)?;
            apply_y_policy(segment.p2, "p2", config.bounds, config.clamp_mode)?;
            apply_y_policy(segment.p3, "p3", config.bounds, config.clamp_mode)?;
            *segment
        }
    };
    let table = ArcLengthTable::build(&active_segment, config.lut_steps)?;
    let total = table.total_length();
    let count = config.sample_count;
    let ideal_step = total / (count - 1) as f64;
    let mut samples = Vec::with_capacity(count);
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut max_spacing_error = 0.0_f64;
    let mut prev_point = active_segment.eval_clamped(0.0, config.bounds);

    for i in 0..count {
        let normalized_arc = i as f64 / (count - 1) as f64;
        let arc_length = normalized_arc * total;
        let t = table.t_at_length(arc_length);
        let point = active_segment.eval_clamped(t, config.bounds);
        if point.y < min_y {
            min_y = point.y;
        }
        if point.y > max_y {
            max_y = point.y;
        }
        if i > 0 {
            let chord = (point.x - prev_point.x).hypot(point.y - prev_point.y);
            let err = (chord - ideal_step).abs();
            if err > max_spacing_error {
                max_spacing_error = err;
            }
        }
        prev_point = point;
        samples.push(CurveSample {
            index: i,
            t,
            arc_length,
            normalized_arc,
            point,
        });
    }

    let digest = compute_samples_digest(&samples);
    Ok(SamplingReport {
        total_length: total,
        min_y,
        max_y,
        max_spacing_error,
        is_monotonic_x: active_segment.check_monotonic_x().is_ok(),
        samples,
        digest,
    })
}

pub fn compute_samples_digest(samples: &[CurveSample]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for s in samples {
        for b in s.index.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for val in [s.t, s.arc_length, s.normalized_arc, s.point.x, s.point.y] {
            for b in val.to_bits().to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
    }
    hash
}

#[cfg(test)]
mod tests;
