use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SAMPLES_PER_SEGMENT: usize = 16;
const DEFAULT_BEZIER_BISECTION_ITERS: usize = 24;
const DEFAULT_ENDPOINT_EPSILON: f64 = 1e-6;
const DEFAULT_MAX_POINTS: usize = 4096;
const DEFAULT_MAX_TENSION_ABS: f64 = 1.0;
const MIN_SAMPLES_PER_SEGMENT: usize = 2;
const MAX_SAMPLES_PER_SEGMENT: usize = 4096;
const MIN_BISECTION_ITERS: usize = 8;
const MAX_BISECTION_ITERS: usize = 64;
const DERIVATIVE_STEP: f64 = 1e-4;
const VALUE_TOLERANCE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveInterpolationKind {
    Linear,
    StepHold,
    TensionPower { tension: f64 },
    CubicBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
    SCurveSmooth,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvePoint {
    pub time_ticks: u64,
    pub normalized_value: f64,
    pub interpolation: CurveInterpolationKind,
}

impl CurvePoint {
    pub fn new(
        time_ticks: u64,
        normalized_value: f64,
        interpolation: CurveInterpolationKind,
    ) -> Self {
        Self {
            time_ticks,
            normalized_value,
            interpolation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveSegmentSpec {
    pub segment_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: f64,
    pub end_value: f64,
    pub interpolation: CurveInterpolationKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonotonicityPolicy {
    StrictNonDecreasingX,
    AllowControlOvershootY,
    ForbidControlOvershootY,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveEvalConfig {
    pub samples_per_segment: usize,
    pub bezier_bisection_iters: usize,
    pub endpoint_epsilon: f64,
    pub monotonicity_policy: MonotonicityPolicy,
    pub max_points: usize,
    pub max_tension_abs: f64,
}

impl Default for CurveEvalConfig {
    fn default() -> Self {
        Self {
            samples_per_segment: DEFAULT_SAMPLES_PER_SEGMENT,
            bezier_bisection_iters: DEFAULT_BEZIER_BISECTION_ITERS,
            endpoint_epsilon: DEFAULT_ENDPOINT_EPSILON,
            monotonicity_policy: MonotonicityPolicy::AllowControlOvershootY,
            max_points: DEFAULT_MAX_POINTS,
            max_tension_abs: DEFAULT_MAX_TENSION_ABS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveIssueCode {
    InsufficientPoints,
    TooManyPoints,
    NonFiniteValue,
    NormalizedValueOutOfRange,
    TimeNotStrictlyIncreasing,
    TensionOutOfRange,
    BezierControlXOutOfRange,
    BezierControlYOutOfRange,
    MonotonicityViolationX,
    EndpointDriftExceeded,
    EvaluationOutOfBounds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurveIssue {
    pub code: CurveIssueCode,
    pub segment_index: Option<usize>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CurveEvalError {
    InvalidConfig(String),
    EmptyCurve(String),
    InvalidSegment(String),
    QueryOutOfRange(String),
    EvaluationFailed(String),
}

impl fmt::Display for CurveEvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "曲线求值配置无效：{}", msg),
            Self::EmptyCurve(msg) => write!(f, "自动化包络曲线为空：{}", msg),
            Self::InvalidSegment(msg) => write!(f, "自动化包络分段无效：{}", msg),
            Self::QueryOutOfRange(msg) => write!(f, "采样查询超出有效范围：{}", msg),
            Self::EvaluationFailed(msg) => write!(f, "曲线求值失败：{}", msg),
        }
    }
}

impl std::error::Error for CurveEvalError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleEvaluation {
    pub tick: u64,
    pub segment_index: usize,
    pub local_u: f64,
    pub parameter_t: f64,
    pub raw_value: f64,
    pub clamped_value: f64,
    pub derivative_estimate: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentDiagnostics {
    pub segment_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_sampled_value: f64,
    pub max_sampled_value: f64,
    pub endpoint_error_start: f64,
    pub endpoint_error_end: f64,
    pub x_monotonic: bool,
    pub y_monotonic_with_endpoints: bool,
    pub overshoot_detected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurveValidationReport {
    pub is_valid: bool,
    pub segment_count: usize,
    pub total_duration_ticks: u64,
    pub total_samples_checked: usize,
    pub segment_diagnostics: Vec<SegmentDiagnostics>,
    pub issues: Vec<CurveIssue>,
    pub summary_by_code: BTreeMap<CurveIssueCode, usize>,
    pub flagged_segments: BTreeSet<usize>,
}

pub fn validate_config(config: &CurveEvalConfig) -> Result<(), CurveEvalError> {
    if config.samples_per_segment < MIN_SAMPLES_PER_SEGMENT
        || config.samples_per_segment > MAX_SAMPLES_PER_SEGMENT
    {
        return Err(CurveEvalError::InvalidConfig(format!(
            "每段采样点数必须在 {} 至 {} 之间，当前为 {}",
            MIN_SAMPLES_PER_SEGMENT, MAX_SAMPLES_PER_SEGMENT, config.samples_per_segment
        )));
    }
    if config.bezier_bisection_iters < MIN_BISECTION_ITERS
        || config.bezier_bisection_iters > MAX_BISECTION_ITERS
    {
        return Err(CurveEvalError::InvalidConfig(format!(
            "贝塞尔二分迭代次数必须在 {} 至 {} 之间，当前为 {}",
            MIN_BISECTION_ITERS, MAX_BISECTION_ITERS, config.bezier_bisection_iters
        )));
    }
    if !config.endpoint_epsilon.is_finite() || config.endpoint_epsilon <= 0.0 {
        return Err(CurveEvalError::InvalidConfig(
            "端点误差容限必须为有限正数".to_string(),
        ));
    }
    if config.max_points < 2 {
        return Err(CurveEvalError::InvalidConfig(
            "曲线最大控制点数量不能小于 2".to_string(),
        ));
    }
    if !config.max_tension_abs.is_finite() || config.max_tension_abs <= 0.0 {
        return Err(CurveEvalError::InvalidConfig(
            "张力绝对值上限必须为有限正数".to_string(),
        ));
    }
    Ok(())
}

pub fn bezier_1d(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let inv = 1.0 - t;
    let inv2 = inv * inv;
    let t2 = t * t;
    inv2 * inv * p0 + 3.0 * inv2 * t * p1 + 3.0 * inv * t2 * p2 + t2 * t * p3
}

pub fn bezier_1d_derivative(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let inv = 1.0 - t;
    3.0 * inv * inv * (p1 - p0) + 6.0 * inv * t * (p2 - p1) + 3.0 * t * t * (p3 - p2)
}

pub fn is_cubic_bezier_x_monotonic(x1: f64, x2: f64, probe_steps: usize) -> bool {
    if !x1.is_finite() || !x2.is_finite() {
        return false;
    }
    if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
        return false;
    }
    let steps = probe_steps.max(8);
    let mut prev_x = 0.0;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let x = bezier_1d(0.0, x1, x2, 1.0, t);
        let dx = bezier_1d_derivative(0.0, x1, x2, 1.0, t);
        if !x.is_finite() || !dx.is_finite() {
            return false;
        }
        if dx < -VALUE_TOLERANCE || x + VALUE_TOLERANCE < prev_x {
            return false;
        }
        prev_x = x;
    }
    true
}

pub fn solve_bezier_t_for_x(
    x1: f64,
    x2: f64,
    target_u: f64,
    iters: usize,
) -> Result<f64, CurveEvalError> {
    if !target_u.is_finite() || !x1.is_finite() || !x2.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "贝塞尔求参数时检测到非有限数值".to_string(),
        ));
    }
    if !(-VALUE_TOLERANCE..=1.0 + VALUE_TOLERANCE).contains(&target_u) {
        return Err(CurveEvalError::QueryOutOfRange(
            "归一化进度超出 0.0 至 1.0 范围".to_string(),
        ));
    }
    let u = target_u.clamp(0.0, 1.0);
    if u <= VALUE_TOLERANCE {
        return Ok(0.0);
    }
    if u >= 1.0 - VALUE_TOLERANCE {
        return Ok(1.0);
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for _ in 0..iters {
        let mid = 0.5 * (lo + hi);
        let x_mid = bezier_1d(0.0, x1, x2, 1.0, mid);
        if !x_mid.is_finite() {
            return Err(CurveEvalError::EvaluationFailed(
                "贝塞尔 X 轴求值出现非有限结果".to_string(),
            ));
        }
        if x_mid < u {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

pub fn evaluate_tension_progress(u: f64, tension: f64) -> Result<f64, CurveEvalError> {
    if !u.is_finite() || !tension.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "张力曲线求值输入包含非有限数值".to_string(),
        ));
    }
    let clamped_u = u.clamp(0.0, 1.0);
    if tension.abs() <= VALUE_TOLERANCE {
        return Ok(clamped_u);
    }
    let exponent = 1.0 + tension.abs() * 3.0;
    let progress = if tension > 0.0 {
        clamped_u.powf(exponent)
    } else {
        1.0 - (1.0 - clamped_u).powf(exponent)
    };
    if !progress.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "张力幂次求值出现非有限结果".to_string(),
        ));
    }
    Ok(progress)
}

pub fn evaluate_scurve_progress(u: f64) -> Result<f64, CurveEvalError> {
    if !u.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "平滑曲线求值输入包含非有限数值".to_string(),
        ));
    }
    let c = u.clamp(0.0, 1.0);
    Ok(c * c * (3.0 - 2.0 * c))
}

pub fn evaluate_normalized_progress(
    interpolation: CurveInterpolationKind,
    u: f64,
    config: &CurveEvalConfig,
) -> Result<(f64, f64), CurveEvalError> {
    if !u.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "归一化时间参数必须为有限数值".to_string(),
        ));
    }
    if !(-VALUE_TOLERANCE..=1.0 + VALUE_TOLERANCE).contains(&u) {
        return Err(CurveEvalError::QueryOutOfRange(
            "归一化时间参数超出 0.0 至 1.0 范围".to_string(),
        ));
    }
    let clamped_u = u.clamp(0.0, 1.0);
    match interpolation {
        CurveInterpolationKind::Linear => Ok((clamped_u, clamped_u)),
        CurveInterpolationKind::StepHold => {
            if clamped_u >= 1.0 - VALUE_TOLERANCE {
                Ok((1.0, 1.0))
            } else {
                Ok((clamped_u, 0.0))
            }
        }
        CurveInterpolationKind::TensionPower { tension } => {
            if !tension.is_finite() || tension.abs() > config.max_tension_abs + VALUE_TOLERANCE {
                return Err(CurveEvalError::InvalidSegment(
                    "张力参数超出允许范围".to_string(),
                ));
            }
            let p = evaluate_tension_progress(clamped_u, tension)?;
            Ok((clamped_u, p))
        }
        CurveInterpolationKind::CubicBezier { x1, y1, x2, y2 } => {
            if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
                return Err(CurveEvalError::InvalidSegment(
                    "贝塞尔控制点包含非有限数值".to_string(),
                ));
            }
            if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
                return Err(CurveEvalError::InvalidSegment(
                    "贝塞尔控制点 X 坐标超出 0.0 至 1.0 范围".to_string(),
                ));
            }
            let t = solve_bezier_t_for_x(x1, x2, clamped_u, config.bezier_bisection_iters)?;
            let y = bezier_1d(0.0, y1, y2, 1.0, t);
            if !y.is_finite() {
                return Err(CurveEvalError::EvaluationFailed(
                    "贝塞尔 Y 轴求值出现非有限结果".to_string(),
                ));
            }
            Ok((t, y))
        }
        CurveInterpolationKind::SCurveSmooth => {
            let p = evaluate_scurve_progress(clamped_u)?;
            Ok((clamped_u, p))
        }
    }
}

pub fn build_segments(points: &[CurvePoint]) -> Result<Vec<CurveSegmentSpec>, CurveEvalError> {
    if points.is_empty() {
        return Err(CurveEvalError::EmptyCurve("至少需要两个控制点".to_string()));
    }
    if points.len() < 2 {
        return Err(CurveEvalError::InvalidSegment(
            "控制点数量不足，无法构成曲线分段".to_string(),
        ));
    }
    let mut segments = Vec::with_capacity(points.len() - 1);
    for (idx, pair) in points.windows(2).enumerate() {
        let a = pair[0];
        let b = pair[1];
        if b.time_ticks <= a.time_ticks {
            return Err(CurveEvalError::InvalidSegment(format!(
                "分段 {} 时间戳未严格递增（起点 {}，终点 {}）",
                idx, a.time_ticks, b.time_ticks
            )));
        }
        segments.push(CurveSegmentSpec {
            segment_index: idx,
            start_tick: a.time_ticks,
            end_tick: b.time_ticks,
            start_value: a.normalized_value,
            end_value: b.normalized_value,
            interpolation: a.interpolation,
        });
    }
    Ok(segments)
}

pub fn evaluate_segment_at_u(
    segment: &CurveSegmentSpec,
    u: f64,
    config: &CurveEvalConfig,
) -> Result<SampleEvaluation, CurveEvalError> {
    validate_config(config)?;
    if segment.end_tick <= segment.start_tick {
        return Err(CurveEvalError::InvalidSegment(
            "分段终点时间必须大于起点时间".to_string(),
        ));
    }
    if !segment.start_value.is_finite() || !segment.end_value.is_finite() {
        return Err(CurveEvalError::InvalidSegment(
            "分段端点值必须为有限数值".to_string(),
        ));
    }
    let clamped_u = if u.is_finite() && (-VALUE_TOLERANCE..=1.0 + VALUE_TOLERANCE).contains(&u) {
        u.clamp(0.0, 1.0)
    } else {
        return Err(CurveEvalError::QueryOutOfRange(
            "分段局部进度超出 0.0 至 1.0 范围".to_string(),
        ));
    };
    let (parameter_t, progress) =
        evaluate_normalized_progress(segment.interpolation, clamped_u, config)?;
    let raw_value = segment.start_value + (segment.end_value - segment.start_value) * progress;
    if !raw_value.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "分段插值输出出现非有限数值".to_string(),
        ));
    }
    let clamped_value = raw_value.clamp(0.0, 1.0);
    let derivative_estimate = estimate_segment_derivative(segment, clamped_u, config)?;
    let span = segment.end_tick - segment.start_tick;
    let tick = segment.start_tick + ((span as f64) * clamped_u).round() as u64;
    Ok(SampleEvaluation {
        tick: tick.clamp(segment.start_tick, segment.end_tick),
        segment_index: segment.segment_index,
        local_u: clamped_u,
        parameter_t,
        raw_value,
        clamped_value,
        derivative_estimate,
    })
}

fn estimate_segment_derivative(
    segment: &CurveSegmentSpec,
    u: f64,
    config: &CurveEvalConfig,
) -> Result<f64, CurveEvalError> {
    if matches!(segment.interpolation, CurveInterpolationKind::StepHold) {
        return Ok(0.0);
    }
    let u0 = (u - DERIVATIVE_STEP).clamp(0.0, 1.0);
    let u1 = (u + DERIVATIVE_STEP).clamp(0.0, 1.0);
    let du = u1 - u0;
    if du <= VALUE_TOLERANCE {
        return Ok(0.0);
    }
    let (_, p0) = evaluate_normalized_progress(segment.interpolation, u0, config)?;
    let (_, p1) = evaluate_normalized_progress(segment.interpolation, u1, config)?;
    let v0 = segment.start_value + (segment.end_value - segment.start_value) * p0;
    let v1 = segment.start_value + (segment.end_value - segment.start_value) * p1;
    let slope = (v1 - v0) / du;
    if !slope.is_finite() {
        return Err(CurveEvalError::EvaluationFailed(
            "斜率估算出现非有限结果".to_string(),
        ));
    }
    Ok(slope)
}

pub fn evaluate_curve_at_tick(
    points: &[CurvePoint],
    tick: u64,
    config: &CurveEvalConfig,
) -> Result<SampleEvaluation, CurveEvalError> {
    validate_config(config)?;
    let segments = build_segments(points)?;
    let first = segments[0];
    let last = segments[segments.len() - 1];
    if tick < first.start_tick || tick > last.end_tick {
        return Err(CurveEvalError::QueryOutOfRange(format!(
            "查询时刻 {} 超出曲线区间 {} 至 {}",
            tick, first.start_tick, last.end_tick
        )));
    }
    for segment in &segments {
        if tick >= segment.start_tick && tick <= segment.end_tick {
            let span = (segment.end_tick - segment.start_tick) as f64;
            let u = (tick - segment.start_tick) as f64 / span;
            return evaluate_segment_at_u(segment, u, config);
        }
    }
    Err(CurveEvalError::EvaluationFailed(
        "未能定位目标时刻对应的曲线分段".to_string(),
    ))
}

pub fn sample_curve_uniform(
    points: &[CurvePoint],
    sample_count: usize,
    config: &CurveEvalConfig,
) -> Result<Vec<SampleEvaluation>, CurveEvalError> {
    validate_config(config)?;
    if sample_count < 2 {
        return Err(CurveEvalError::InvalidConfig(
            "均匀采样点数不能小于 2".to_string(),
        ));
    }
    let segments = build_segments(points)?;
    let start_tick = segments[0].start_tick;
    let end_tick = segments[segments.len() - 1].end_tick;
    let span = (end_tick - start_tick) as f64;
    let mut results = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let ratio = i as f64 / (sample_count - 1) as f64;
        let tick = start_tick + (span * ratio).round() as u64;
        results.push(evaluate_curve_at_tick(
            points,
            tick.clamp(start_tick, end_tick),
            config,
        )?);
    }
    Ok(results)
}

pub fn export_sampled_lookup_table(
    points: &[CurvePoint],
    config: &CurveEvalConfig,
) -> Result<BTreeMap<u64, f64>, CurveEvalError> {
    validate_config(config)?;
    let segments = build_segments(points)?;
    let mut table = BTreeMap::new();
    for segment in &segments {
        for i in 0..config.samples_per_segment {
            let u = i as f64 / (config.samples_per_segment - 1) as f64;
            let sample = evaluate_segment_at_u(segment, u, config)?;
            table.insert(sample.tick, sample.clamped_value);
        }
    }
    Ok(table)
}

fn push_issue(
    issues: &mut Vec<CurveIssue>,
    summary: &mut BTreeMap<CurveIssueCode, usize>,
    flagged: &mut BTreeSet<usize>,
    code: CurveIssueCode,
    segment_index: Option<usize>,
    message: String,
) {
    *summary.entry(code).or_insert(0) += 1;
    if let Some(idx) = segment_index {
        flagged.insert(idx);
    }
    issues.push(CurveIssue {
        code,
        segment_index,
        message,
    });
}

pub fn validate_curve(
    points: &[CurvePoint],
    config: &CurveEvalConfig,
) -> Result<CurveValidationReport, CurveEvalError> {
    validate_config(config)?;
    let mut issues = Vec::new();
    let mut summary_by_code = BTreeMap::new();
    let mut flagged_segments = BTreeSet::new();

    if points.len() < 2 {
        push_issue(
            &mut issues,
            &mut summary_by_code,
            &mut flagged_segments,
            CurveIssueCode::InsufficientPoints,
            None,
            "自动化包络控制点数量少于 2，无法校验分段".to_string(),
        );
        return Ok(CurveValidationReport {
            is_valid: false,
            segment_count: 0,
            total_duration_ticks: 0,
            total_samples_checked: 0,
            segment_diagnostics: Vec::new(),
            issues,
            summary_by_code,
            flagged_segments,
        });
    }

    if points.len() > config.max_points {
        push_issue(
            &mut issues,
            &mut summary_by_code,
            &mut flagged_segments,
            CurveIssueCode::TooManyPoints,
            None,
            format!(
                "控制点数量 {} 超过允许上限 {}",
                points.len(),
                config.max_points
            ),
        );
    }

    for (idx, pt) in points.iter().enumerate() {
        let seg_ref = if idx + 1 < points.len() {
            Some(idx)
        } else {
            Some(idx - 1)
        };
        if !pt.normalized_value.is_finite() {
            push_issue(
                &mut issues,
                &mut summary_by_code,
                &mut flagged_segments,
                CurveIssueCode::NonFiniteValue,
                seg_ref,
                format!("控制点 {} 的归一化数值非有限", idx),
            );
        } else if !(0.0..=1.0).contains(&pt.normalized_value) {
            push_issue(
                &mut issues,
                &mut summary_by_code,
                &mut flagged_segments,
                CurveIssueCode::NormalizedValueOutOfRange,
                seg_ref,
                format!(
                    "控制点 {} 的归一化数值 {:.4} 超出 0.0 至 1.0 范围",
                    idx, pt.normalized_value
                ),
            );
        }
    }

    let mut segment_diagnostics = Vec::with_capacity(points.len() - 1);
    let mut total_samples_checked = 0_usize;

    for (seg_idx, pair) in points.windows(2).enumerate() {
        let a = pair[0];
        let b = pair[1];
        if b.time_ticks <= a.time_ticks {
            push_issue(
                &mut issues,
                &mut summary_by_code,
                &mut flagged_segments,
                CurveIssueCode::TimeNotStrictlyIncreasing,
                Some(seg_idx),
                format!(
                    "分段 {} 时间未严格递增：起点 {}，终点 {}",
                    seg_idx, a.time_ticks, b.time_ticks
                ),
            );
            continue;
        }

        let mut x_monotonic = true;
        let mut can_eval = a.normalized_value.is_finite() && b.normalized_value.is_finite();

        match a.interpolation {
            CurveInterpolationKind::TensionPower { tension } => {
                if !tension.is_finite() {
                    can_eval = false;
                    push_issue(
                        &mut issues,
                        &mut summary_by_code,
                        &mut flagged_segments,
                        CurveIssueCode::NonFiniteValue,
                        Some(seg_idx),
                        format!("分段 {} 张力参数非有限", seg_idx),
                    );
                } else if tension.abs() > config.max_tension_abs + VALUE_TOLERANCE {
                    can_eval = false;
                    push_issue(
                        &mut issues,
                        &mut summary_by_code,
                        &mut flagged_segments,
                        CurveIssueCode::TensionOutOfRange,
                        Some(seg_idx),
                        format!(
                            "分段 {} 张力参数 {:.4} 超出绝对值上限 {:.4}",
                            seg_idx, tension, config.max_tension_abs
                        ),
                    );
                }
            }
            CurveInterpolationKind::CubicBezier { x1, y1, x2, y2 } => {
                if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
                    can_eval = false;
                    x_monotonic = false;
                    push_issue(
                        &mut issues,
                        &mut summary_by_code,
                        &mut flagged_segments,
                        CurveIssueCode::NonFiniteValue,
                        Some(seg_idx),
                        format!("分段 {} 贝塞尔控制点包含非有限数值", seg_idx),
                    );
                } else {
                    if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
                        can_eval = false;
                        x_monotonic = false;
                        push_issue(
                            &mut issues,
                            &mut summary_by_code,
                            &mut flagged_segments,
                            CurveIssueCode::BezierControlXOutOfRange,
                            Some(seg_idx),
                            format!(
                                "分段 {} 贝塞尔控制点横坐标 ({:.4}, {:.4}) 超出 0.0 至 1.0",
                                seg_idx, x1, x2
                            ),
                        );
                    } else if !is_cubic_bezier_x_monotonic(x1, x2, config.samples_per_segment) {
                        x_monotonic = false;
                        push_issue(
                            &mut issues,
                            &mut summary_by_code,
                            &mut flagged_segments,
                            CurveIssueCode::MonotonicityViolationX,
                            Some(seg_idx),
                            format!("分段 {} 贝塞尔横坐标曲线未满足单调非递减约束", seg_idx),
                        );
                    }
                    if config.monotonicity_policy == MonotonicityPolicy::ForbidControlOvershootY
                        && (!(0.0..=1.0).contains(&y1) || !(0.0..=1.0).contains(&y2))
                    {
                        push_issue(
                            &mut issues,
                            &mut summary_by_code,
                            &mut flagged_segments,
                            CurveIssueCode::BezierControlYOutOfRange,
                            Some(seg_idx),
                            format!(
                                "分段 {} 贝塞尔控制点纵坐标 ({:.4}, {:.4}) 超出禁止超调范围",
                                seg_idx, y1, y2
                            ),
                        );
                    }
                }
            }
            CurveInterpolationKind::Linear
            | CurveInterpolationKind::StepHold
            | CurveInterpolationKind::SCurveSmooth => {}
        }

        if !can_eval {
            continue;
        }

        let segment = CurveSegmentSpec {
            segment_index: seg_idx,
            start_tick: a.time_ticks,
            end_tick: b.time_ticks,
            start_value: a.normalized_value,
            end_value: b.normalized_value,
            interpolation: a.interpolation,
        };

        let mut min_val = f64::INFINITY;
        let mut max_val = f64::NEG_INFINITY;
        let mut prev_val: Option<f64> = None;
        let mut y_mono = true;
        let mut overshoot_detected = false;
        let mut start_err = 0.0;
        let mut end_err = 0.0;
        let rising = b.normalized_value >= a.normalized_value;

        for i in 0..config.samples_per_segment {
            let u = i as f64 / (config.samples_per_segment - 1) as f64;
            match evaluate_segment_at_u(&segment, u, config) {
                Ok(sample) => {
                    total_samples_checked += 1;
                    if sample.raw_value < min_val {
                        min_val = sample.raw_value;
                    }
                    if sample.raw_value > max_val {
                        max_val = sample.raw_value;
                    }
                    if sample.raw_value < -VALUE_TOLERANCE
                        || sample.raw_value > 1.0 + VALUE_TOLERANCE
                    {
                        overshoot_detected = true;
                    }
                    if let Some(prev) = prev_val {
                        if rising && sample.raw_value + VALUE_TOLERANCE < prev {
                            y_mono = false;
                        } else if !rising && sample.raw_value > prev + VALUE_TOLERANCE {
                            y_mono = false;
                        }
                    }
                    prev_val = Some(sample.raw_value);
                    if i == 0 {
                        start_err = (sample.raw_value - a.normalized_value).abs();
                    }
                    if i + 1 == config.samples_per_segment {
                        end_err = (sample.raw_value - b.normalized_value).abs();
                    }
                }
                Err(err) => {
                    push_issue(
                        &mut issues,
                        &mut summary_by_code,
                        &mut flagged_segments,
                        CurveIssueCode::EvaluationOutOfBounds,
                        Some(seg_idx),
                        err.to_string(),
                    );
                }
            }
        }

        if start_err > config.endpoint_epsilon || end_err > config.endpoint_epsilon {
            push_issue(
                &mut issues,
                &mut summary_by_code,
                &mut flagged_segments,
                CurveIssueCode::EndpointDriftExceeded,
                Some(seg_idx),
                format!(
                    "分段 {} 端点误差超出容限（起点误差 {:.8}，终点误差 {:.8}）",
                    seg_idx, start_err, end_err
                ),
            );
        }

        segment_diagnostics.push(SegmentDiagnostics {
            segment_index: seg_idx,
            start_tick: a.time_ticks,
            end_tick: b.time_ticks,
            min_sampled_value: if min_val.is_finite() { min_val } else { 0.0 },
            max_sampled_value: if max_val.is_finite() { max_val } else { 0.0 },
            endpoint_error_start: start_err,
            endpoint_error_end: end_err,
            x_monotonic,
            y_monotonic_with_endpoints: y_mono,
            overshoot_detected,
        });
    }

    let total_duration_ticks =
        if points.len() >= 2 && points[points.len() - 1].time_ticks > points[0].time_ticks {
            points[points.len() - 1].time_ticks - points[0].time_ticks
        } else {
            0
        };

    Ok(CurveValidationReport {
        is_valid: issues.is_empty(),
        segment_count: points.len() - 1,
        total_duration_ticks,
        total_samples_checked,
        segment_diagnostics,
        issues,
        summary_by_code,
        flagged_segments,
    })
}

#[cfg(test)]
mod tests;
