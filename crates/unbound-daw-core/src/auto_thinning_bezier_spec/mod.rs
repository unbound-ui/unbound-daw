use std::error::Error;
use std::fmt;

const MAX_POINTS: usize = 65_536;
const MAX_SAMPLES: usize = 131_072;
const MIN_TENSION: f64 = 0.0;
const MAX_TENSION: f64 = 1.0;
const DEFAULT_TENSION: f64 = 0.5;
const MIN_HANDLE_WEIGHT: f64 = 0.05;
const MAX_HANDLE_WEIGHT: f64 = 0.95;
const DEFAULT_HANDLE_WEIGHT: f64 = 1.0 / 3.0;
const TIME_EPS: f64 = 1e-12;
const BISECT_ITERS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum AutoCurveError {
    EmptyInput,
    TooManyPoints { count: usize, max: usize },
    NonFinitePoint { index: usize },
    NonMonotonicTime { index: usize, prev: f64, curr: f64 },
    InvalidTolerance { value: f64 },
    InvalidMinTimeInterval { value: f64 },
    InvalidTension { value: f64 },
    InvalidHandleWeight { value: f64 },
    InvalidValueRange { min: f64, max: f64 },
    InvalidSampleCount { count: usize, max: usize },
    InvalidSampleRange { start: f64, end: f64 },
    InvalidSegmentEndpoints { t0: f64, t1: f64 },
    InvalidCurveParameter { u: f64 },
    QueryTimeOutOfRange { time: f64, start: f64, end: f64 },
}

impl fmt::Display for AutoCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "自动化曲线控制点序列不能为空"),
            Self::TooManyPoints { count, max } => {
                write!(f, "自动化控制点数量 {count} 超出上限 {max}")
            }
            Self::NonFinitePoint { index } => {
                write!(f, "第 {index} 个自动化控制点包含非有限数值")
            }
            Self::NonMonotonicTime { index, prev, curr } => {
                write!(
                    f,
                    "第 {index} 个控制点时间未严格递增：前值 {prev}，当前值 {curr}"
                )
            }
            Self::InvalidTolerance { value } => {
                write!(f, "抽稀容差无效：{value}（必须为非负有限数值）")
            }
            Self::InvalidMinTimeInterval { value } => {
                write!(f, "最小时间间隔无效：{value}（必须为非负有限数值）")
            }
            Self::InvalidTension { value } => {
                write!(
                    f,
                    "贝塞尔张力参数无效：{value}（必须在 [{MIN_TENSION}, {MAX_TENSION}] 范围内）"
                )
            }
            Self::InvalidHandleWeight { value } => {
                write!(
                    f,
                    "贝塞尔控制柄权重无效：{value}（必须在 [{MIN_HANDLE_WEIGHT}, {MAX_HANDLE_WEIGHT}] 范围内）"
                )
            }
            Self::InvalidValueRange { min, max } => {
                write!(
                    f,
                    "自动化参数值上下界无效：[{min}, {max}]，最小值必须小于最大值且均为有限数值"
                )
            }
            Self::InvalidSampleCount { count, max } => {
                write!(f, "采样点数 {count} 无效（必须在 [2, {max}] 范围内）")
            }
            Self::InvalidSampleRange { start, end } => {
                write!(f, "采样时间范围无效：[{start}, {end}]")
            }
            Self::InvalidSegmentEndpoints { t0, t1 } => {
                write!(
                    f,
                    "贝塞尔曲线段端点时间无效：起点 {t0}，终点 {t1}（必须严格递增）"
                )
            }
            Self::InvalidCurveParameter { u } => {
                write!(f, "贝塞尔曲线参数 u 无效：{u}（必须在 [0.0, 1.0] 范围内）")
            }
            Self::QueryTimeOutOfRange { time, start, end } => {
                write!(f, "查询时间 {time} 超出曲线范围 [{start}, {end}]")
            }
        }
    }
}

impl Error for AutoCurveError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub time: f64,
    pub value: f64,
}

impl AutomationPoint {
    pub fn new(time: f64, value: f64) -> Self {
        Self { time, value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveSegmentMode {
    Hold,
    Linear,
    CubicBezier,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningPolicy {
    pub epsilon: f64,
    pub use_vertical_deviation: bool,
    pub preserve_extrema: bool,
    pub min_time_interval: f64,
}

impl Default for ThinningPolicy {
    fn default() -> Self {
        Self {
            epsilon: 0.005,
            use_vertical_deviation: true,
            preserve_extrema: true,
            min_time_interval: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningStats {
    pub original_count: usize,
    pub retained_count: usize,
    pub removed_count: usize,
    pub reduction_ratio: f64,
    pub max_deviation: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningResult {
    pub points: Vec<AutomationPoint>,
    pub stats: ThinningStats,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: AutomationPoint,
    pub p1: AutomationPoint,
    pub p2: AutomationPoint,
    pub p3: AutomationPoint,
    pub mode: CurveSegmentMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TensionBezierPolicy {
    pub tension: f64,
    pub handle_weight: f64,
    pub mode: CurveSegmentMode,
    pub clamp_min: Option<f64>,
    pub clamp_max: Option<f64>,
}

impl Default for TensionBezierPolicy {
    fn default() -> Self {
        Self {
            tension: DEFAULT_TENSION,
            handle_weight: DEFAULT_HANDLE_WEIGHT,
            mode: CurveSegmentMode::CubicBezier,
            clamp_min: None,
            clamp_max: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplineTrack {
    pub segments: Vec<CubicBezierSegment>,
    pub start_time: f64,
    pub end_time: f64,
    pub clamp_min: Option<f64>,
    pub clamp_max: Option<f64>,
}

pub fn validate_points(points: &[AutomationPoint]) -> Result<(), AutoCurveError> {
    if points.is_empty() {
        return Err(AutoCurveError::EmptyInput);
    }
    if points.len() > MAX_POINTS {
        return Err(AutoCurveError::TooManyPoints {
            count: points.len(),
            max: MAX_POINTS,
        });
    }
    for (index, pt) in points.iter().enumerate() {
        if !pt.time.is_finite() || !pt.value.is_finite() {
            return Err(AutoCurveError::NonFinitePoint { index });
        }
        if index > 0 {
            let prev = points[index - 1].time;
            if pt.time <= prev {
                return Err(AutoCurveError::NonMonotonicTime {
                    index,
                    prev,
                    curr: pt.time,
                });
            }
        }
    }
    Ok(())
}

fn validate_thinning_policy(policy: &ThinningPolicy) -> Result<(), AutoCurveError> {
    if !policy.epsilon.is_finite() || policy.epsilon < 0.0 {
        return Err(AutoCurveError::InvalidTolerance {
            value: policy.epsilon,
        });
    }
    if !policy.min_time_interval.is_finite() || policy.min_time_interval < 0.0 {
        return Err(AutoCurveError::InvalidMinTimeInterval {
            value: policy.min_time_interval,
        });
    }
    Ok(())
}

fn validate_bezier_policy(policy: &TensionBezierPolicy) -> Result<(), AutoCurveError> {
    if !policy.tension.is_finite() || policy.tension < MIN_TENSION || policy.tension > MAX_TENSION {
        return Err(AutoCurveError::InvalidTension {
            value: policy.tension,
        });
    }
    if !policy.handle_weight.is_finite()
        || policy.handle_weight < MIN_HANDLE_WEIGHT
        || policy.handle_weight > MAX_HANDLE_WEIGHT
    {
        return Err(AutoCurveError::InvalidHandleWeight {
            value: policy.handle_weight,
        });
    }
    validate_clamp_bounds(policy.clamp_min, policy.clamp_max)
}

fn validate_clamp_bounds(
    clamp_min: Option<f64>,
    clamp_max: Option<f64>,
) -> Result<(), AutoCurveError> {
    if let (Some(lo), Some(hi)) = (clamp_min, clamp_max)
        && (!lo.is_finite() || !hi.is_finite() || lo >= hi)
    {
        return Err(AutoCurveError::InvalidValueRange { min: lo, max: hi });
    }
    if let Some(lo) = clamp_min
        && !lo.is_finite()
    {
        return Err(AutoCurveError::InvalidValueRange {
            min: lo,
            max: f64::INFINITY,
        });
    }
    if let Some(hi) = clamp_max
        && !hi.is_finite()
    {
        return Err(AutoCurveError::InvalidValueRange {
            min: f64::NEG_INFINITY,
            max: hi,
        });
    }
    Ok(())
}

pub fn perpendicular_distance(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
) -> f64 {
    let dx = end.time - start.time;
    let dy = end.value - start.value;
    let norm = dx.hypot(dy);
    if norm <= TIME_EPS {
        return (point.time - start.time).hypot(point.value - start.value);
    }
    ((dy * point.time) - (dx * point.value) + (end.time * start.value) - (end.value * start.time))
        .abs()
        / norm
}

pub fn vertical_deviation(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
) -> f64 {
    let dx = end.time - start.time;
    if dx.abs() <= TIME_EPS {
        return (point.value - start.value).abs();
    }
    let ratio = (point.time - start.time) / dx;
    let interpolated = start.value + ratio * (end.value - start.value);
    (point.value - interpolated).abs()
}

fn measure_deviation(
    point: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
    use_vertical: bool,
) -> f64 {
    if use_vertical {
        vertical_deviation(point, start, end)
    } else {
        perpendicular_distance(point, start, end)
    }
}

fn is_local_extremum(points: &[AutomationPoint], index: usize) -> bool {
    if index == 0 || index + 1 >= points.len() {
        return false;
    }
    let prev = points[index - 1].value;
    let curr = points[index].value;
    let next = points[index + 1].value;
    (curr > prev && curr >= next)
        || (curr >= prev && curr > next)
        || (curr < prev && curr <= next)
        || (curr <= prev && curr < next)
}

fn apply_min_interval(
    points: &[AutomationPoint],
    keep: &mut [bool],
    min_time_interval: f64,
    use_vertical: bool,
) {
    if min_time_interval <= 0.0 || points.len() <= 2 {
        return;
    }
    let mut last_kept = 0usize;
    let last_index = points.len() - 1;
    for i in 1..last_index {
        if !keep[i] {
            continue;
        }
        if points[i].time - points[last_kept].time < min_time_interval {
            let mut next_kept = last_index;
            for (j, &flag) in keep.iter().enumerate().take(last_index + 1).skip(i + 1) {
                if flag {
                    next_kept = j;
                    break;
                }
            }
            let dev_i = measure_deviation(
                points[i],
                points[last_kept],
                points[next_kept],
                use_vertical,
            );
            let dev_prev = if last_kept > 0 {
                measure_deviation(
                    points[last_kept],
                    points[0],
                    points[next_kept],
                    use_vertical,
                )
            } else {
                f64::INFINITY
            };
            if dev_i > dev_prev && last_kept > 0 {
                keep[last_kept] = false;
                last_kept = i;
            } else {
                keep[i] = false;
            }
        } else {
            last_kept = i;
        }
    }
    for i in (1..last_index).rev() {
        if !keep[i] {
            continue;
        }
        if points[last_index].time - points[i].time < min_time_interval {
            keep[i] = false;
        } else {
            break;
        }
    }
}

pub fn ramer_douglas_peucker(
    points: &[AutomationPoint],
    policy: &ThinningPolicy,
) -> Result<ThinningResult, AutoCurveError> {
    validate_points(points)?;
    validate_thinning_policy(policy)?;

    let len = points.len();
    if len <= 2 {
        return Ok(ThinningResult {
            points: points.to_vec(),
            stats: ThinningStats {
                original_count: len,
                retained_count: len,
                removed_count: 0,
                reduction_ratio: 0.0,
                max_deviation: 0.0,
            },
        });
    }

    let mut keep = vec![false; len];
    keep[0] = true;
    keep[len - 1] = true;

    let mut stack = vec![(0usize, len - 1)];
    while let Some((start_idx, end_idx)) = stack.pop() {
        if end_idx <= start_idx + 1 {
            continue;
        }
        let start_pt = points[start_idx];
        let end_pt = points[end_idx];
        let mut max_dist = -1.0_f64;
        let mut split_idx = start_idx;
        for (i, &pt) in points.iter().enumerate().take(end_idx).skip(start_idx + 1) {
            let dist = measure_deviation(pt, start_pt, end_pt, policy.use_vertical_deviation);
            if dist > max_dist {
                max_dist = dist;
                split_idx = i;
            }
        }
        if max_dist > policy.epsilon {
            keep[split_idx] = true;
            stack.push((start_idx, split_idx));
            stack.push((split_idx, end_idx));
        }
    }

    if policy.preserve_extrema {
        for i in 1..(len - 1) {
            if is_local_extremum(points, i) {
                keep[i] = true;
            }
        }
    }

    apply_min_interval(
        points,
        &mut keep,
        policy.min_time_interval,
        policy.use_vertical_deviation,
    );

    let mut retained = Vec::new();
    let mut kept_indices = Vec::new();
    for (i, &is_kept) in keep.iter().enumerate() {
        if is_kept {
            retained.push(points[i]);
            kept_indices.push(i);
        }
    }

    let mut max_deviation = 0.0_f64;
    for pair in kept_indices.windows(2) {
        let a = pair[0];
        let b = pair[1];
        for &pt in points.iter().take(b).skip(a + 1) {
            let dev = measure_deviation(pt, points[a], points[b], policy.use_vertical_deviation);
            if dev > max_deviation {
                max_deviation = dev;
            }
        }
    }

    let retained_count = retained.len();
    let removed_count = len - retained_count;
    let reduction_ratio = removed_count as f64 / len as f64;

    Ok(ThinningResult {
        points: retained,
        stats: ThinningStats {
            original_count: len,
            retained_count,
            removed_count,
            reduction_ratio,
            max_deviation,
        },
    })
}

fn clamp_value(value: f64, clamp_min: Option<f64>, clamp_max: Option<f64>) -> f64 {
    let mut v = value;
    if let Some(lo) = clamp_min
        && v < lo
    {
        v = lo;
    }
    if let Some(hi) = clamp_max
        && v > hi
    {
        v = hi;
    }
    v
}

fn estimate_tangent_slope(
    prev: Option<AutomationPoint>,
    curr: AutomationPoint,
    next: Option<AutomationPoint>,
    tension: f64,
) -> f64 {
    let scale = 1.0 - tension;
    match (prev, next) {
        (Some(p), Some(n)) => {
            let dt = n.time - p.time;
            if dt.abs() <= TIME_EPS {
                0.0
            } else {
                scale * ((n.value - p.value) / dt)
            }
        }
        (None, Some(n)) => {
            let dt = n.time - curr.time;
            if dt.abs() <= TIME_EPS {
                0.0
            } else {
                scale * ((n.value - curr.value) / dt)
            }
        }
        (Some(p), None) => {
            let dt = curr.time - p.time;
            if dt.abs() <= TIME_EPS {
                0.0
            } else {
                scale * ((curr.value - p.value) / dt)
            }
        }
        (None, None) => 0.0,
    }
}

pub fn build_cubic_bezier_segment(
    p0: AutomationPoint,
    p3: AutomationPoint,
    left_neighbor: Option<AutomationPoint>,
    right_neighbor: Option<AutomationPoint>,
    policy: &TensionBezierPolicy,
) -> Result<CubicBezierSegment, AutoCurveError> {
    validate_bezier_policy(policy)?;
    if !p0.time.is_finite() || !p0.value.is_finite() {
        return Err(AutoCurveError::NonFinitePoint { index: 0 });
    }
    if !p3.time.is_finite() || !p3.value.is_finite() {
        return Err(AutoCurveError::NonFinitePoint { index: 1 });
    }
    if p3.time <= p0.time {
        return Err(AutoCurveError::InvalidSegmentEndpoints {
            t0: p0.time,
            t1: p3.time,
        });
    }

    let dt = p3.time - p0.time;
    let (p1, p2) = match policy.mode {
        CurveSegmentMode::Hold => (
            AutomationPoint::new(p0.time + dt * policy.handle_weight, p0.value),
            AutomationPoint::new(p3.time - dt * policy.handle_weight, p0.value),
        ),
        CurveSegmentMode::Linear => (
            AutomationPoint::new(
                p0.time + dt * policy.handle_weight,
                p0.value + (p3.value - p0.value) * policy.handle_weight,
            ),
            AutomationPoint::new(
                p3.time - dt * policy.handle_weight,
                p3.value - (p3.value - p0.value) * policy.handle_weight,
            ),
        ),
        CurveSegmentMode::CubicBezier => {
            let m0 = estimate_tangent_slope(left_neighbor, p0, Some(p3), policy.tension);
            let m1 = estimate_tangent_slope(Some(p0), p3, right_neighbor, policy.tension);
            let handle_dt = dt * policy.handle_weight;
            let v1 = clamp_value(
                p0.value + m0 * handle_dt,
                policy.clamp_min,
                policy.clamp_max,
            );
            let v2 = clamp_value(
                p3.value - m1 * handle_dt,
                policy.clamp_min,
                policy.clamp_max,
            );
            (
                AutomationPoint::new(p0.time + handle_dt, v1),
                AutomationPoint::new(p3.time - handle_dt, v2),
            )
        }
    };

    Ok(CubicBezierSegment {
        p0,
        p1,
        p2,
        p3,
        mode: policy.mode,
    })
}

pub fn build_spline_track(
    points: &[AutomationPoint],
    policy: &TensionBezierPolicy,
) -> Result<SplineTrack, AutoCurveError> {
    validate_points(points)?;
    validate_bezier_policy(policy)?;

    let len = points.len();
    let start_time = points[0].time;
    let end_time = points[len - 1].time;
    let mut segments = Vec::with_capacity(len.saturating_sub(1));

    for i in 0..len.saturating_sub(1) {
        let left = if i > 0 { Some(points[i - 1]) } else { None };
        let right = if i + 2 < len {
            Some(points[i + 2])
        } else {
            None
        };
        let seg = build_cubic_bezier_segment(points[i], points[i + 1], left, right, policy)?;
        segments.push(seg);
    }

    Ok(SplineTrack {
        segments,
        start_time,
        end_time,
        clamp_min: policy.clamp_min,
        clamp_max: policy.clamp_max,
    })
}

pub fn evaluate_segment_at_u(
    segment: &CubicBezierSegment,
    u: f64,
) -> Result<AutomationPoint, AutoCurveError> {
    if !u.is_finite() || !(0.0..=1.0).contains(&u) {
        return Err(AutoCurveError::InvalidCurveParameter { u });
    }
    let inv = 1.0 - u;
    let w0 = inv * inv * inv;
    let w1 = 3.0 * inv * inv * u;
    let w2 = 3.0 * inv * u * u;
    let w3 = u * u * u;
    let time =
        w0 * segment.p0.time + w1 * segment.p1.time + w2 * segment.p2.time + w3 * segment.p3.time;
    let value = w0 * segment.p0.value
        + w1 * segment.p1.value
        + w2 * segment.p2.value
        + w3 * segment.p3.value;
    Ok(AutomationPoint::new(time, value))
}

pub fn evaluate_segment_derivative_u(
    segment: &CubicBezierSegment,
    u: f64,
) -> Result<AutomationPoint, AutoCurveError> {
    if !u.is_finite() || !(0.0..=1.0).contains(&u) {
        return Err(AutoCurveError::InvalidCurveParameter { u });
    }
    let inv = 1.0 - u;
    let c0 = 3.0 * inv * inv;
    let c1 = 6.0 * inv * u;
    let c2 = 3.0 * u * u;
    let dt = c0 * (segment.p1.time - segment.p0.time)
        + c1 * (segment.p2.time - segment.p1.time)
        + c2 * (segment.p3.time - segment.p2.time);
    let dv = c0 * (segment.p1.value - segment.p0.value)
        + c1 * (segment.p2.value - segment.p1.value)
        + c2 * (segment.p3.value - segment.p2.value);
    Ok(AutomationPoint::new(dt, dv))
}

pub fn evaluate_segment_at_time(
    segment: &CubicBezierSegment,
    time: f64,
) -> Result<f64, AutoCurveError> {
    if !time.is_finite() || time < segment.p0.time || time > segment.p3.time {
        return Err(AutoCurveError::QueryTimeOutOfRange {
            time,
            start: segment.p0.time,
            end: segment.p3.time,
        });
    }
    if segment.p3.time <= segment.p0.time {
        return Err(AutoCurveError::InvalidSegmentEndpoints {
            t0: segment.p0.time,
            t1: segment.p3.time,
        });
    }
    match segment.mode {
        CurveSegmentMode::Hold => {
            if (time - segment.p3.time).abs() <= TIME_EPS {
                Ok(segment.p3.value)
            } else {
                Ok(segment.p0.value)
            }
        }
        CurveSegmentMode::Linear => {
            let ratio = (time - segment.p0.time) / (segment.p3.time - segment.p0.time);
            Ok(segment.p0.value + ratio * (segment.p3.value - segment.p0.value))
        }
        CurveSegmentMode::CubicBezier => {
            if (time - segment.p0.time).abs() <= TIME_EPS {
                return Ok(segment.p0.value);
            }
            if (time - segment.p3.time).abs() <= TIME_EPS {
                return Ok(segment.p3.value);
            }
            let mut lo = 0.0_f64;
            let mut hi = 1.0_f64;
            let mut mid = 0.5_f64;
            for _ in 0..BISECT_ITERS {
                mid = 0.5 * (lo + hi);
                let pt = evaluate_segment_at_u(segment, mid)?;
                if (pt.time - time).abs() <= TIME_EPS {
                    return Ok(pt.value);
                }
                if pt.time < time {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let pt = evaluate_segment_at_u(segment, mid)?;
            Ok(pt.value)
        }
    }
}

pub fn evaluate_track_at_time(track: &SplineTrack, time: f64) -> Result<f64, AutoCurveError> {
    if track.segments.is_empty() {
        return Err(AutoCurveError::EmptyInput);
    }
    if !time.is_finite() || time < track.start_time || time > track.end_time {
        return Err(AutoCurveError::QueryTimeOutOfRange {
            time,
            start: track.start_time,
            end: track.end_time,
        });
    }
    let idx = track
        .segments
        .partition_point(|seg| seg.p3.time < time)
        .min(track.segments.len() - 1);
    let value = evaluate_segment_at_time(&track.segments[idx], time)?;
    Ok(clamp_value(value, track.clamp_min, track.clamp_max))
}

pub fn sample_track(
    track: &SplineTrack,
    start_time: f64,
    end_time: f64,
    sample_count: usize,
) -> Result<Vec<AutomationPoint>, AutoCurveError> {
    if track.segments.is_empty() {
        return Err(AutoCurveError::EmptyInput);
    }
    if sample_count < 2 || sample_count > MAX_SAMPLES {
        return Err(AutoCurveError::InvalidSampleCount {
            count: sample_count,
            max: MAX_SAMPLES,
        });
    }
    if !start_time.is_finite() || !end_time.is_finite() || start_time >= end_time {
        return Err(AutoCurveError::InvalidSampleRange {
            start: start_time,
            end: end_time,
        });
    }
    if start_time < track.start_time || end_time > track.end_time {
        return Err(AutoCurveError::QueryTimeOutOfRange {
            time: if start_time < track.start_time {
                start_time
            } else {
                end_time
            },
            start: track.start_time,
            end: track.end_time,
        });
    }

    let denom = (sample_count - 1) as f64;
    let span = end_time - start_time;
    let mut out = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let t = if i + 1 == sample_count {
            end_time
        } else {
            start_time + span * (i as f64 / denom)
        };
        let v = evaluate_track_at_time(track, t)?;
        out.push(AutomationPoint::new(t, v));
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
