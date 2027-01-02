use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_SOLVER_TOLERANCE: f64 = 1.0e-9;
const DEFAULT_MAX_SOLVER_ITERATIONS: usize = 64;
const DEFAULT_MAX_SAMPLES: usize = 4096;
const MIN_HANDLE_X: f64 = 0.0;
const MAX_HANDLE_X: f64 = 1.0;
const MIN_TENSION: f64 = -1.0;
const MAX_TENSION: f64 = 1.0;
const EPSILON: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BezierCurveError {
    NonFiniteValue(String),
    InvalidBounds {
        min_repr: String,
        max_repr: String,
    },
    InvalidTension(String),
    InvalidHandleX(String),
    InvalidKeyframes(String),
    NonMonotonicX(String),
    NonMonotonicY(String),
    OvershootViolation {
        value_repr: String,
        lower_repr: String,
        upper_repr: String,
    },
    InvalidSampleCount(usize),
    SampleLimitExceeded {
        requested: usize,
        limit: usize,
    },
    InvalidOvershootTolerance(String),
    InvalidSolverConfig(String),
    DuplicateKeyframe(u64),
    KeyframeNotFound(u64),
    EmptyCurve,
}

impl fmt::Display for BezierCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue(field) => {
                write!(f, "字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidBounds { min_repr, max_repr } => {
                write!(f, "数值边界无效：下界 {min_repr} 必须小于上界 {max_repr}")
            }
            Self::InvalidTension(val) => {
                write!(f, "张力参数超出允许范围 [-1.0, 1.0]：{val}")
            }
            Self::InvalidHandleX(val) => {
                write!(f, "控制柄水平偏移超出范围 [0.0, 1.0]：{val}")
            }
            Self::InvalidKeyframes(msg) => {
                write!(f, "关键帧配置无效：{msg}")
            }
            Self::NonMonotonicX(msg) => {
                write!(f, "贝塞尔曲线时间轴不满足单调性约束：{msg}")
            }
            Self::NonMonotonicY(msg) => {
                write!(f, "贝塞尔曲线数值轴不满足单调性约束：{msg}")
            }
            Self::OvershootViolation {
                value_repr,
                lower_repr,
                upper_repr,
            } => {
                write!(
                    f,
                    "曲线发生过冲：采样值 {value_repr} 超出允许包络 [{lower_repr}, {upper_repr}]"
                )
            }
            Self::InvalidSampleCount(count) => {
                write!(f, "采样点数量无效：{count}，至少需要 2 个采样点")
            }
            Self::SampleLimitExceeded { requested, limit } => {
                write!(f, "采样点数量 {requested} 超过上限 {limit}")
            }
            Self::InvalidOvershootTolerance(val) => {
                write!(f, "过冲容差必须为非负有限数：{val}")
            }
            Self::InvalidSolverConfig(msg) => {
                write!(f, "求根求解器配置无效：{msg}")
            }
            Self::DuplicateKeyframe(tick) => {
                write!(f, "关键帧位置重复：tick={tick}")
            }
            Self::KeyframeNotFound(tick) => {
                write!(f, "未找到指定关键帧：tick={tick}")
            }
            Self::EmptyCurve => {
                write!(f, "自动化曲线为空，无法执行求值")
            }
        }
    }
}

impl Error for BezierCurveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Linear,
    CubicBezier,
    Tension,
    StepHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OvershootMode {
    ClampToEnvelope,
    ClampToSegmentBounds,
    RejectOvershoot,
    AllowUnbounded,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueBounds {
    pub min: f64,
    pub max: f64,
}

impl ValueBounds {
    pub fn new(min: f64, max: f64) -> Result<Self, BezierCurveError> {
        ensure_finite("ValueBounds.min", min)?;
        ensure_finite("ValueBounds.max", max)?;
        if !(min < max) {
            return Err(BezierCurveError::InvalidBounds {
                min_repr: format!("{min:.6}"),
                max_repr: format!("{max:.6}"),
            });
        }
        Ok(Self { min, max })
    }

    pub fn unit() -> Self {
        Self { min: 0.0, max: 1.0 }
    }

    pub fn clamp(self, value: f64) -> f64 {
        if value < self.min {
            self.min
        } else if value > self.max {
            self.max
        } else {
            value
        }
    }

    pub fn contains_with_tolerance(self, value: f64, tolerance: f64) -> bool {
        value >= self.min - tolerance && value <= self.max + tolerance
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierHandle {
    pub dx: f64,
    pub dy: f64,
}

impl BezierHandle {
    pub fn new(dx: f64, dy: f64) -> Result<Self, BezierCurveError> {
        ensure_finite("BezierHandle.dx", dx)?;
        ensure_finite("BezierHandle.dy", dy)?;
        Ok(Self { dx, dy })
    }

    pub fn default_out() -> Self {
        Self {
            dx: 1.0 / 3.0,
            dy: 0.0,
        }
    }

    pub fn default_in() -> Self {
        Self {
            dx: 1.0 / 3.0,
            dy: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyframePoint {
    pub tick: u64,
    pub value: f64,
    pub curve: CurveKind,
    pub in_handle: BezierHandle,
    pub out_handle: BezierHandle,
    pub tension: f64,
}

impl KeyframePoint {
    pub fn linear(tick: u64, value: f64) -> Result<Self, BezierCurveError> {
        ensure_finite("KeyframePoint.value", value)?;
        Ok(Self {
            tick,
            value,
            curve: CurveKind::Linear,
            in_handle: BezierHandle::default_in(),
            out_handle: BezierHandle::default_out(),
            tension: 0.0,
        })
    }

    pub fn bezier(
        tick: u64,
        value: f64,
        in_handle: BezierHandle,
        out_handle: BezierHandle,
    ) -> Result<Self, BezierCurveError> {
        ensure_finite("KeyframePoint.value", value)?;
        ensure_finite("KeyframePoint.in_handle.dx", in_handle.dx)?;
        ensure_finite("KeyframePoint.in_handle.dy", in_handle.dy)?;
        ensure_finite("KeyframePoint.out_handle.dx", out_handle.dx)?;
        ensure_finite("KeyframePoint.out_handle.dy", out_handle.dy)?;
        Ok(Self {
            tick,
            value,
            curve: CurveKind::CubicBezier,
            in_handle,
            out_handle,
            tension: 0.0,
        })
    }

    pub fn with_tension(tick: u64, value: f64, tension: f64) -> Result<Self, BezierCurveError> {
        ensure_finite("KeyframePoint.value", value)?;
        validate_tension(tension)?;
        Ok(Self {
            tick,
            value,
            curve: CurveKind::Tension,
            in_handle: BezierHandle::default_in(),
            out_handle: BezierHandle::default_out(),
            tension,
        })
    }

    pub fn step_hold(tick: u64, value: f64) -> Result<Self, BezierCurveError> {
        ensure_finite("KeyframePoint.value", value)?;
        Ok(Self {
            tick,
            value,
            curve: CurveKind::StepHold,
            in_handle: BezierHandle::default_in(),
            out_handle: BezierHandle::default_out(),
            tension: 0.0,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicControlPoints {
    pub p0_x: f64,
    pub p0_y: f64,
    pub p1_x: f64,
    pub p1_y: f64,
    pub p2_x: f64,
    pub p2_y: f64,
    pub p3_x: f64,
    pub p3_y: f64,
}

impl CubicControlPoints {
    pub fn eval_x(self, t: f64) -> f64 {
        eval_cubic(self.p0_x, self.p1_x, self.p2_x, self.p3_x, t)
    }

    pub fn eval_y(self, t: f64) -> f64 {
        eval_cubic(self.p0_y, self.p1_y, self.p2_y, self.p3_y, t)
    }

    pub fn deriv_x(self, t: f64) -> f64 {
        eval_cubic_deriv(self.p0_x, self.p1_x, self.p2_x, self.p3_x, t)
    }

    pub fn deriv_y(self, t: f64) -> f64 {
        eval_cubic_deriv(self.p0_y, self.p1_y, self.p2_y, self.p3_y, t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvaluationConfig {
    pub bounds: ValueBounds,
    pub overshoot_mode: OvershootMode,
    pub overshoot_tolerance: f64,
    pub enforce_x_monotonicity: bool,
    pub enforce_y_monotonicity: bool,
    pub solver_tolerance: f64,
    pub max_solver_iterations: usize,
    pub max_samples: usize,
}

impl EvaluationConfig {
    pub fn default_with_bounds(bounds: ValueBounds) -> Self {
        Self {
            bounds,
            overshoot_mode: OvershootMode::ClampToEnvelope,
            overshoot_tolerance: 1.0e-6,
            enforce_x_monotonicity: true,
            enforce_y_monotonicity: false,
            solver_tolerance: DEFAULT_SOLVER_TOLERANCE,
            max_solver_iterations: DEFAULT_MAX_SOLVER_ITERATIONS,
            max_samples: DEFAULT_MAX_SAMPLES,
        }
    }

    pub fn validate(&self) -> Result<(), BezierCurveError> {
        let _ = ValueBounds::new(self.bounds.min, self.bounds.max)?;
        ensure_finite(
            "EvaluationConfig.overshoot_tolerance",
            self.overshoot_tolerance,
        )?;
        if self.overshoot_tolerance < 0.0 {
            return Err(BezierCurveError::InvalidOvershootTolerance(format!(
                "{:.6}",
                self.overshoot_tolerance
            )));
        }
        ensure_finite("EvaluationConfig.solver_tolerance", self.solver_tolerance)?;
        if self.solver_tolerance <= 0.0 {
            return Err(BezierCurveError::InvalidSolverConfig(
                "求解容差必须大于 0".to_string(),
            ));
        }
        if self.max_solver_iterations == 0 {
            return Err(BezierCurveError::InvalidSolverConfig(
                "最大迭代次数必须大于 0".to_string(),
            ));
        }
        if self.max_samples < 2 {
            return Err(BezierCurveError::InvalidSampleCount(self.max_samples));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonotonicityReport {
    pub x_monotonic: bool,
    pub y_monotonic: bool,
    pub adjusted_handles: bool,
    pub min_dx_slope: f64,
    pub min_dy_slope: f64,
    pub max_dy_slope: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OvershootReport {
    pub detected: bool,
    pub raw_min: f64,
    pub raw_max: f64,
    pub clamped_min: f64,
    pub clamped_max: f64,
    pub max_excess: f64,
    pub clamped_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSegmentSpec {
    pub start_tick: u64,
    pub end_tick: u64,
    pub curve: CurveKind,
    pub tension: f64,
    pub controls: CubicControlPoints,
    pub monotonicity: MonotonicityReport,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSample {
    pub tick: u64,
    pub normalized_x: f64,
    pub raw_value: f64,
    pub value: f64,
    pub overshot: bool,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveEvaluationResult {
    pub samples: Vec<CurveSample>,
    pub monotonicity: MonotonicityReport,
    pub overshoot: OvershootReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationCurveSpec {
    keyframes: BTreeMap<u64, KeyframePoint>,
    anchors: BTreeSet<u64>,
    config: EvaluationConfig,
}

impl AutomationCurveSpec {
    pub fn new(config: EvaluationConfig) -> Result<Self, BezierCurveError> {
        config.validate()?;
        Ok(Self {
            keyframes: BTreeMap::new(),
            anchors: BTreeSet::new(),
            config,
        })
    }

    pub fn config(&self) -> &EvaluationConfig {
        &self.config
    }

    pub fn keyframe_count(&self) -> usize {
        self.keyframes.len()
    }

    pub fn anchor_ticks(&self) -> &BTreeSet<u64> {
        &self.anchors
    }

    pub fn insert_keyframe(&mut self, point: KeyframePoint) -> Result<(), BezierCurveError> {
        ensure_finite("KeyframePoint.value", point.value)?;
        validate_tension(point.tension)?;
        ensure_finite("KeyframePoint.in_handle.dx", point.in_handle.dx)?;
        ensure_finite("KeyframePoint.in_handle.dy", point.in_handle.dy)?;
        ensure_finite("KeyframePoint.out_handle.dx", point.out_handle.dx)?;
        ensure_finite("KeyframePoint.out_handle.dy", point.out_handle.dy)?;
        if self.keyframes.contains_key(&point.tick) {
            return Err(BezierCurveError::DuplicateKeyframe(point.tick));
        }
        self.keyframes.insert(point.tick, point);
        self.anchors.insert(point.tick);
        Ok(())
    }

    pub fn replace_keyframe(&mut self, point: KeyframePoint) -> Result<(), BezierCurveError> {
        ensure_finite("KeyframePoint.value", point.value)?;
        validate_tension(point.tension)?;
        ensure_finite("KeyframePoint.in_handle.dx", point.in_handle.dx)?;
        ensure_finite("KeyframePoint.in_handle.dy", point.in_handle.dy)?;
        ensure_finite("KeyframePoint.out_handle.dx", point.out_handle.dx)?;
        ensure_finite("KeyframePoint.out_handle.dy", point.out_handle.dy)?;
        if !self.keyframes.contains_key(&point.tick) {
            return Err(BezierCurveError::KeyframeNotFound(point.tick));
        }
        self.keyframes.insert(point.tick, point);
        Ok(())
    }

    pub fn remove_keyframe(&mut self, tick: u64) -> Result<KeyframePoint, BezierCurveError> {
        let removed = self
            .keyframes
            .remove(&tick)
            .ok_or(BezierCurveError::KeyframeNotFound(tick))?;
        self.anchors.remove(&tick);
        Ok(removed)
    }

    pub fn get_keyframe(&self, tick: u64) -> Option<&KeyframePoint> {
        self.keyframes.get(&tick)
    }

    pub fn build_segments(&self) -> Result<Vec<CurveSegmentSpec>, BezierCurveError> {
        if self.keyframes.is_empty() {
            return Err(BezierCurveError::EmptyCurve);
        }
        let mut iter = self.keyframes.values();
        let Some(mut prev) = iter.next().copied() else {
            return Err(BezierCurveError::EmptyCurve);
        };
        let mut segments = Vec::new();
        for next in iter.copied() {
            let segment = build_segment_spec(prev, next, &self.config)?;
            segments.push(segment);
            prev = next;
        }
        Ok(segments)
    }

    pub fn evaluate_tick(&self, tick: u64) -> Result<CurveSample, BezierCurveError> {
        if self.keyframes.is_empty() {
            return Err(BezierCurveError::EmptyCurve);
        }
        if let Some(exact) = self.keyframes.get(&tick) {
            return apply_overshoot_to_sample(
                tick,
                0.0,
                exact.value,
                exact.value,
                exact.value,
                &self.config,
            );
        }
        let prev = self.keyframes.range(..tick).next_back().map(|(_, v)| *v);
        let next = self.keyframes.range((tick + 1)..).next().map(|(_, v)| *v);
        match (prev, next) {
            (None, Some(first)) => apply_overshoot_to_sample(
                tick,
                0.0,
                first.value,
                first.value,
                first.value,
                &self.config,
            ),
            (Some(last), None) => apply_overshoot_to_sample(
                tick,
                1.0,
                last.value,
                last.value,
                last.value,
                &self.config,
            ),
            (Some(left), Some(right)) => {
                let segment = build_segment_spec(left, right, &self.config)?;
                let span = (right.tick - left.tick) as f64;
                let nx = ((tick - left.tick) as f64 / span).clamp(0.0, 1.0);
                let raw_value = evaluate_segment_raw(&segment, nx, &self.config)?;
                apply_overshoot_to_sample(
                    tick,
                    nx,
                    raw_value,
                    left.value,
                    right.value,
                    &self.config,
                )
            }
            (None, None) => Err(BezierCurveError::EmptyCurve),
        }
    }

    pub fn sample_uniform(
        &self,
        sample_count: usize,
    ) -> Result<CurveEvaluationResult, BezierCurveError> {
        if sample_count < 2 {
            return Err(BezierCurveError::InvalidSampleCount(sample_count));
        }
        if sample_count > self.config.max_samples {
            return Err(BezierCurveError::SampleLimitExceeded {
                requested: sample_count,
                limit: self.config.max_samples,
            });
        }
        let Some((&first_tick, _)) = self.keyframes.first_key_value() else {
            return Err(BezierCurveError::EmptyCurve);
        };
        let Some((&last_tick, _)) = self.keyframes.last_key_value() else {
            return Err(BezierCurveError::EmptyCurve);
        };

        let segments = self.build_segments()?;
        let mut agg_mono = MonotonicityReport {
            x_monotonic: true,
            y_monotonic: true,
            adjusted_handles: false,
            min_dx_slope: f64::INFINITY,
            min_dy_slope: f64::INFINITY,
            max_dy_slope: f64::NEG_INFINITY,
        };
        for seg in &segments {
            agg_mono.x_monotonic &= seg.monotonicity.x_monotonic;
            agg_mono.y_monotonic &= seg.monotonicity.y_monotonic;
            agg_mono.adjusted_handles |= seg.monotonicity.adjusted_handles;
            if seg.monotonicity.min_dx_slope < agg_mono.min_dx_slope {
                agg_mono.min_dx_slope = seg.monotonicity.min_dx_slope;
            }
            if seg.monotonicity.min_dy_slope < agg_mono.min_dy_slope {
                agg_mono.min_dy_slope = seg.monotonicity.min_dy_slope;
            }
            if seg.monotonicity.max_dy_slope > agg_mono.max_dy_slope {
                agg_mono.max_dy_slope = seg.monotonicity.max_dy_slope;
            }
        }
        if !agg_mono.min_dx_slope.is_finite() {
            agg_mono.min_dx_slope = 0.0;
        }
        if !agg_mono.min_dy_slope.is_finite() {
            agg_mono.min_dy_slope = 0.0;
        }
        if !agg_mono.max_dy_slope.is_finite() {
            agg_mono.max_dy_slope = 0.0;
        }

        let mut samples = Vec::with_capacity(sample_count);
        let mut raw_min = f64::INFINITY;
        let mut raw_max = f64::NEG_INFINITY;
        let mut clamped_min = f64::INFINITY;
        let mut clamped_max = f64::NEG_INFINITY;
        let mut max_excess = 0.0_f64;
        let mut clamped_count = 0usize;
        let mut detected = false;

        let span = last_tick.saturating_sub(first_tick);
        for i in 0..sample_count {
            let ratio = i as f64 / (sample_count - 1) as f64;
            let tick = first_tick + (ratio * span as f64).round() as u64;
            let sample = self.evaluate_tick(tick)?;
            if sample.raw_value < raw_min {
                raw_min = sample.raw_value;
            }
            if sample.raw_value > raw_max {
                raw_max = sample.raw_value;
            }
            if sample.value < clamped_min {
                clamped_min = sample.value;
            }
            if sample.value > clamped_max {
                clamped_max = sample.value;
            }
            if sample.overshot {
                detected = true;
                let excess = (sample.raw_value - sample.value).abs();
                if excess > max_excess {
                    max_excess = excess;
                }
            }
            if sample.clamped {
                clamped_count += 1;
            }
            samples.push(sample);
        }

        Ok(CurveEvaluationResult {
            samples,
            monotonicity: agg_mono,
            overshoot: OvershootReport {
                detected,
                raw_min,
                raw_max,
                clamped_min,
                clamped_max,
                max_excess,
                clamped_count,
            },
        })
    }
}

pub fn build_segment_spec(
    start: KeyframePoint,
    end: KeyframePoint,
    config: &EvaluationConfig,
) -> Result<CurveSegmentSpec, BezierCurveError> {
    config.validate()?;
    ensure_finite("start.value", start.value)?;
    ensure_finite("end.value", end.value)?;
    validate_tension(start.tension)?;
    if end.tick <= start.tick {
        return Err(BezierCurveError::InvalidKeyframes(format!(
            "终止位置 {} 必须大于起始位置 {}",
            end.tick, start.tick
        )));
    }

    let mut controls = match start.curve {
        CurveKind::Linear | CurveKind::StepHold => CubicControlPoints {
            p0_x: 0.0,
            p0_y: start.value,
            p1_x: 1.0 / 3.0,
            p1_y: start.value + (end.value - start.value) / 3.0,
            p2_x: 2.0 / 3.0,
            p2_y: start.value + 2.0 * (end.value - start.value) / 3.0,
            p3_x: 1.0,
            p3_y: end.value,
        },
        CurveKind::Tension => tension_to_cubic(start.value, end.value, start.tension),
        CurveKind::CubicBezier => {
            let p1_x = start.out_handle.dx;
            let p2_x = 1.0 - end.in_handle.dx;
            let p1_y = start.value + start.out_handle.dy;
            let p2_y = end.value + end.in_handle.dy;
            ensure_finite("CubicControlPoints.p1_x", p1_x)?;
            ensure_finite("CubicControlPoints.p2_x", p2_x)?;
            ensure_finite("CubicControlPoints.p1_y", p1_y)?;
            ensure_finite("CubicControlPoints.p2_y", p2_y)?;
            CubicControlPoints {
                p0_x: 0.0,
                p0_y: start.value,
                p1_x,
                p1_y,
                p2_x,
                p2_y,
                p3_x: 1.0,
                p3_y: end.value,
            }
        }
    };

    let mut adjusted_handles = false;
    if start.curve == CurveKind::CubicBezier {
        let out_of_range = controls.p1_x < MIN_HANDLE_X
            || controls.p1_x > MAX_HANDLE_X
            || controls.p2_x < MIN_HANDLE_X
            || controls.p2_x > MAX_HANDLE_X;
        if out_of_range {
            if config.enforce_x_monotonicity {
                controls.p1_x = controls.p1_x.clamp(MIN_HANDLE_X, MAX_HANDLE_X);
                controls.p2_x = controls.p2_x.clamp(MIN_HANDLE_X, MAX_HANDLE_X);
                adjusted_handles = true;
            } else {
                return Err(BezierCurveError::InvalidHandleX(format!(
                    "p1_x={:.6}, p2_x={:.6}",
                    controls.p1_x, controls.p2_x
                )));
            }
        }

        if controls.p1_x > controls.p2_x && config.enforce_x_monotonicity {
            let (adj_p1, adj_p2) = clamp_x_monotonic_handles(controls.p1_x, controls.p2_x);
            if (adj_p1 - controls.p1_x).abs() > EPSILON || (adj_p2 - controls.p2_x).abs() > EPSILON
            {
                controls.p1_x = adj_p1;
                controls.p2_x = adj_p2;
                adjusted_handles = true;
            }
        }
    }

    let mut mono = analyze_monotonicity(controls, adjusted_handles);
    if !mono.x_monotonic && !config.enforce_x_monotonicity {
        return Err(BezierCurveError::NonMonotonicX(format!(
            "最小时间导数 {:.6} 小于 0",
            mono.min_dx_slope
        )));
    }

    if config.enforce_y_monotonicity && !mono.y_monotonic && start.curve == CurveKind::CubicBezier {
        controls = clamp_y_monotonic_handles(controls);
        adjusted_handles = true;
        mono = analyze_monotonicity(controls, adjusted_handles);
    } else if config.enforce_y_monotonicity && !mono.y_monotonic {
        return Err(BezierCurveError::NonMonotonicY(format!(
            "数值导数范围 [{:.6}, {:.6}] 存在反转",
            mono.min_dy_slope, mono.max_dy_slope
        )));
    }

    Ok(CurveSegmentSpec {
        start_tick: start.tick,
        end_tick: end.tick,
        curve: start.curve,
        tension: start.tension,
        controls,
        monotonicity: mono,
    })
}

pub fn tension_to_cubic(y0: f64, y1: f64, tension: f64) -> CubicControlPoints {
    let t = tension.clamp(MIN_TENSION, MAX_TENSION);
    let dy = y1 - y0;
    let linear_p1_y = y0 + dy / 3.0;
    let linear_p2_y = y0 + 2.0 * dy / 3.0;

    let (p1_y, p2_y) = if t >= 0.0 {
        let ease = t;
        (
            linear_p1_y + ease * (y1 - linear_p1_y),
            linear_p2_y + ease * (y1 - linear_p2_y),
        )
    } else {
        let ease = -t;
        (
            linear_p1_y + ease * (y0 - linear_p1_y),
            linear_p2_y + ease * (y0 - linear_p2_y),
        )
    };

    CubicControlPoints {
        p0_x: 0.0,
        p0_y: y0,
        p1_x: 1.0 / 3.0,
        p1_y,
        p2_x: 2.0 / 3.0,
        p2_y,
        p3_x: 1.0,
        p3_y: y1,
    }
}

pub fn solve_parameter_for_x(
    controls: CubicControlPoints,
    target_x: f64,
    tolerance: f64,
    max_iterations: usize,
) -> Result<f64, BezierCurveError> {
    ensure_finite("target_x", target_x)?;
    if target_x <= 0.0 {
        return Ok(0.0);
    }
    if target_x >= 1.0 {
        return Ok(1.0);
    }
    if tolerance <= 0.0 || !tolerance.is_finite() {
        return Err(BezierCurveError::InvalidSolverConfig(
            "求解容差必须为正有限数".to_string(),
        ));
    }
    if max_iterations == 0 {
        return Err(BezierCurveError::InvalidSolverConfig(
            "最大迭代次数必须大于 0".to_string(),
        ));
    }

    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    let mut t = target_x;

    for _ in 0..max_iterations {
        let x = controls.eval_x(t);
        let err = x - target_x;
        if err.abs() <= tolerance {
            return Ok(t.clamp(0.0, 1.0));
        }
        if err < 0.0 {
            low = t;
        } else {
            high = t;
        }

        let dx = controls.deriv_x(t);
        let next = if dx.abs() > EPSILON {
            let candidate = t - err / dx;
            if candidate > low && candidate < high {
                candidate
            } else {
                0.5 * (low + high)
            }
        } else {
            0.5 * (low + high)
        };
        if (next - t).abs() <= tolerance * 0.1 {
            return Ok(next.clamp(0.0, 1.0));
        }
        t = next;
    }

    Ok((0.5 * (low + high)).clamp(0.0, 1.0))
}

pub fn evaluate_segment_raw(
    segment: &CurveSegmentSpec,
    normalized_x: f64,
    config: &EvaluationConfig,
) -> Result<f64, BezierCurveError> {
    ensure_finite("normalized_x", normalized_x)?;
    let x = normalized_x.clamp(0.0, 1.0);
    match segment.curve {
        CurveKind::StepHold => {
            if x >= 1.0 {
                Ok(segment.controls.p3_y)
            } else {
                Ok(segment.controls.p0_y)
            }
        }
        CurveKind::Linear => {
            Ok(segment.controls.p0_y + (segment.controls.p3_y - segment.controls.p0_y) * x)
        }
        CurveKind::Tension | CurveKind::CubicBezier => {
            let t = solve_parameter_for_x(
                segment.controls,
                x,
                config.solver_tolerance,
                config.max_solver_iterations,
            )?;
            Ok(segment.controls.eval_y(t))
        }
    }
}

pub fn compute_segment_extrema(controls: CubicControlPoints) -> (f64, f64) {
    let mut min_y = controls.p0_y.min(controls.p3_y);
    let mut max_y = controls.p0_y.max(controls.p3_y);

    let a = -controls.p0_y + 3.0 * controls.p1_y - 3.0 * controls.p2_y + controls.p3_y;
    let b = 2.0 * (controls.p0_y - 2.0 * controls.p1_y + controls.p2_y);
    let c = controls.p1_y - controls.p0_y;

    if a.abs() > EPSILON {
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let sqrt_disc = disc.sqrt();
            for root in [(-b - sqrt_disc) / (2.0 * a), (-b + sqrt_disc) / (2.0 * a)] {
                if root > 0.0 && root < 1.0 {
                    let y = controls.eval_y(root);
                    if y < min_y {
                        min_y = y;
                    }
                    if y > max_y {
                        max_y = y;
                    }
                }
            }
        }
    } else if b.abs() > EPSILON {
        let root = -c / b;
        if root > 0.0 && root < 1.0 {
            let y = controls.eval_y(root);
            if y < min_y {
                min_y = y;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }

    (min_y, max_y)
}

pub fn audit_segment_overshoot(
    controls: CubicControlPoints,
    bounds: ValueBounds,
    mode: OvershootMode,
    tolerance: f64,
) -> OvershootReport {
    let (raw_min, raw_max) = compute_segment_extrema(controls);
    let (lower, upper) = match mode {
        OvershootMode::ClampToEnvelope | OvershootMode::RejectOvershoot => (bounds.min, bounds.max),
        OvershootMode::ClampToSegmentBounds => (
            controls.p0_y.min(controls.p3_y),
            controls.p0_y.max(controls.p3_y),
        ),
        OvershootMode::AllowUnbounded => {
            return OvershootReport {
                detected: false,
                raw_min,
                raw_max,
                clamped_min: raw_min,
                clamped_max: raw_max,
                max_excess: 0.0,
                clamped_count: 0,
            };
        }
    };

    let low_excess = (lower - raw_min).max(0.0);
    let high_excess = (raw_max - upper).max(0.0);
    let max_excess = low_excess.max(high_excess);
    let detected = max_excess > tolerance;
    let clamped_min = raw_min.clamp(lower, upper);
    let clamped_max = raw_max.clamp(lower, upper);
    let mut clamped_count = 0usize;
    if low_excess > tolerance {
        clamped_count += 1;
    }
    if high_excess > tolerance {
        clamped_count += 1;
    }

    OvershootReport {
        detected,
        raw_min,
        raw_max,
        clamped_min,
        clamped_max,
        max_excess,
        clamped_count,
    }
}

fn apply_overshoot_to_sample(
    tick: u64,
    normalized_x: f64,
    raw_value: f64,
    seg_start_y: f64,
    seg_end_y: f64,
    config: &EvaluationConfig,
) -> Result<CurveSample, BezierCurveError> {
    ensure_finite("raw_value", raw_value)?;
    let (lower, upper) = match config.overshoot_mode {
        OvershootMode::ClampToEnvelope | OvershootMode::RejectOvershoot => {
            (config.bounds.min, config.bounds.max)
        }
        OvershootMode::ClampToSegmentBounds => {
            (seg_start_y.min(seg_end_y), seg_start_y.max(seg_end_y))
        }
        OvershootMode::AllowUnbounded => {
            return Ok(CurveSample {
                tick,
                normalized_x,
                raw_value,
                value: raw_value,
                overshot: false,
                clamped: false,
            });
        }
    };

    let overshot = raw_value < lower - config.overshoot_tolerance
        || raw_value > upper + config.overshoot_tolerance;

    match config.overshoot_mode {
        OvershootMode::RejectOvershoot if overshot => Err(BezierCurveError::OvershootViolation {
            value_repr: format!("{raw_value:.6}"),
            lower_repr: format!("{lower:.6}"),
            upper_repr: format!("{upper:.6}"),
        }),
        OvershootMode::ClampToEnvelope | OvershootMode::ClampToSegmentBounds => {
            let clamped_value = raw_value.clamp(lower, upper);
            let clamped = (clamped_value - raw_value).abs() > EPSILON;
            Ok(CurveSample {
                tick,
                normalized_x,
                raw_value,
                value: clamped_value,
                overshot,
                clamped,
            })
        }
        _ => Ok(CurveSample {
            tick,
            normalized_x,
            raw_value,
            value: raw_value,
            overshot,
            clamped: false,
        }),
    }
}

fn clamp_x_monotonic_handles(p1_x: f64, p2_x: f64) -> (f64, f64) {
    let mid = 0.5 * (p1_x + p2_x);
    let safe_mid = mid.clamp(MIN_HANDLE_X, MAX_HANDLE_X);
    (safe_mid, safe_mid)
}

fn clamp_y_monotonic_handles(mut controls: CubicControlPoints) -> CubicControlPoints {
    let low = controls.p0_y.min(controls.p3_y);
    let high = controls.p0_y.max(controls.p3_y);
    controls.p1_y = controls.p1_y.clamp(low, high);
    controls.p2_y = controls.p2_y.clamp(low, high);
    if controls.p3_y >= controls.p0_y && controls.p1_y > controls.p2_y {
        let mid = 0.5 * (controls.p1_y + controls.p2_y);
        controls.p1_y = mid;
        controls.p2_y = mid;
    } else if controls.p3_y < controls.p0_y && controls.p1_y < controls.p2_y {
        let mid = 0.5 * (controls.p1_y + controls.p2_y);
        controls.p1_y = mid;
        controls.p2_y = mid;
    }
    controls
}

fn analyze_monotonicity(
    controls: CubicControlPoints,
    adjusted_handles: bool,
) -> MonotonicityReport {
    let probe_steps = 64usize;
    let mut min_dx_slope = f64::INFINITY;
    let mut min_dy_slope = f64::INFINITY;
    let mut max_dy_slope = f64::NEG_INFINITY;

    for i in 0..=probe_steps {
        let t = i as f64 / probe_steps as f64;
        let dx = controls.deriv_x(t);
        let dy = controls.deriv_y(t);
        if dx < min_dx_slope {
            min_dx_slope = dx;
        }
        if dy < min_dy_slope {
            min_dy_slope = dy;
        }
        if dy > max_dy_slope {
            max_dy_slope = dy;
        }
    }

    let x_monotonic = min_dx_slope >= -1.0e-7;
    let y_monotonic = if controls.p3_y >= controls.p0_y {
        min_dy_slope >= -1.0e-7
    } else {
        max_dy_slope <= 1.0e-7
    };

    MonotonicityReport {
        x_monotonic,
        y_monotonic,
        adjusted_handles,
        min_dx_slope,
        min_dy_slope,
        max_dy_slope,
    }
}

fn eval_cubic(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    let uu = u * u;
    let uuu = uu * u;
    let tt = t * t;
    let ttt = tt * t;
    uuu * p0 + 3.0 * uu * t * p1 + 3.0 * u * tt * p2 + ttt * p3
}

fn eval_cubic_deriv(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * (p1 - p0) + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (p3 - p2)
}

fn ensure_finite(field: &str, value: f64) -> Result<(), BezierCurveError> {
    if !value.is_finite() {
        return Err(BezierCurveError::NonFiniteValue(field.to_string()));
    }
    Ok(())
}

fn validate_tension(tension: f64) -> Result<(), BezierCurveError> {
    ensure_finite("tension", tension)?;
    if tension < MIN_TENSION || tension > MAX_TENSION {
        return Err(BezierCurveError::InvalidTension(format!("{tension:.6}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
