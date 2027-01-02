use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_VALUE: f64 = 0.0;
const DEFAULT_MAX_VALUE: f64 = 1.0;
const DEFAULT_MAX_SEGMENTS: usize = 4096;
const DEFAULT_FIT_ITERATIONS: usize = 4;
const EPS_DENOM: f64 = 1e-12;
const BISECTION_STEPS: usize = 32;
const MIN_TANGENT_NORM: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
    pub pinned: bool,
}

impl AutomationPoint {
    pub fn new(tick: u64, value: f64) -> Self {
        Self {
            tick,
            value,
            pinned: false,
        }
    }

    pub fn pinned(tick: u64, value: f64) -> Self {
        Self {
            tick,
            value,
            pinned: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningPreset {
    Lossless,
    Balanced,
    Compact,
    Aggressive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningConfig {
    pub rdp_epsilon: f64,
    pub bezier_max_error: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub preserve_extrema: bool,
    pub preserve_pinned: bool,
    pub max_segments: usize,
    pub max_fit_iterations: usize,
    pub clamp_to_range: bool,
    pub use_vertical_distance: bool,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self::for_preset(ThinningPreset::Balanced)
    }
}

impl ThinningConfig {
    pub fn for_preset(preset: ThinningPreset) -> Self {
        let (rdp_epsilon, bezier_max_error) = match preset {
            ThinningPreset::Lossless => (0.0, 0.0005),
            ThinningPreset::Balanced => (0.005, 0.008),
            ThinningPreset::Compact => (0.015, 0.02),
            ThinningPreset::Aggressive => (0.04, 0.05),
        };
        Self {
            rdp_epsilon,
            bezier_max_error,
            min_value: DEFAULT_MIN_VALUE,
            max_value: DEFAULT_MAX_VALUE,
            preserve_extrema: true,
            preserve_pinned: true,
            max_segments: DEFAULT_MAX_SEGMENTS,
            max_fit_iterations: DEFAULT_FIT_ITERATIONS,
            clamp_to_range: true,
            use_vertical_distance: true,
        }
    }

    pub fn validate(&self) -> Result<(), ThinningError> {
        if !self.rdp_epsilon.is_finite() || self.rdp_epsilon < 0.0 {
            return Err(ThinningError::InvalidTolerance {
                tolerance: self.rdp_epsilon,
            });
        }
        if !self.bezier_max_error.is_finite() || self.bezier_max_error < 0.0 {
            return Err(ThinningError::InvalidTolerance {
                tolerance: self.bezier_max_error,
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.max_value <= self.min_value
        {
            return Err(ThinningError::InvalidValueRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if self.max_segments == 0 {
            return Err(ThinningError::InvalidMaxSegments {
                max_segments: self.max_segments,
            });
        }
        if self.max_fit_iterations == 0 {
            return Err(ThinningError::InvalidBezierIterationLimit {
                max_iterations: self.max_fit_iterations,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningError {
    EmptyInput,
    InsufficientPoints {
        count: usize,
    },
    NonMonotonicTick {
        index: usize,
        previous: u64,
        current: u64,
    },
    NonFiniteValue {
        index: usize,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    InvalidValueRange {
        min_value: f64,
        max_value: f64,
    },
    InvalidMaxSegments {
        max_segments: usize,
    },
    InvalidBezierIterationLimit {
        max_iterations: usize,
    },
    InvalidContinuityTolerance {
        tolerance: f64,
    },
    SegmentOutOfRange {
        segment_index: usize,
        value: f64,
    },
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "自动化曲线输入点序列为空"),
            Self::InsufficientPoints { count } => {
                write!(f, "自动化曲线控制点数量不足：当前为 {count}，至少需要 2 个")
            }
            Self::NonMonotonicTick {
                index,
                previous,
                current,
            } => write!(
                f,
                "第 {index} 个点的时间刻度未严格递增：前值为 {previous}，当前值为 {current}"
            ),
            Self::NonFiniteValue { index } => {
                write!(f, "第 {index} 个点的参数值不是有限数值")
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "抽稀或拟合误差容差无效：{tolerance}，必须为非负有限数值")
            }
            Self::InvalidValueRange {
                min_value,
                max_value,
            } => write!(
                f,
                "参数值域无效：最小值 {min_value}，最大值 {max_value}，必须有限且上限大于下限"
            ),
            Self::InvalidMaxSegments { max_segments } => {
                write!(f, "最大贝塞尔分段数无效：{max_segments}，必须大于 0")
            }
            Self::InvalidBezierIterationLimit { max_iterations } => {
                write!(
                    f,
                    "贝塞尔重参数化迭代上限无效：{max_iterations}，必须大于 0"
                )
            }
            Self::InvalidContinuityTolerance { tolerance } => {
                write!(f, "切线连续性容差无效：{tolerance}，必须为非负有限数值")
            }
            Self::SegmentOutOfRange {
                segment_index,
                value,
            } => write!(f, "第 {segment_index} 段曲线采样值超出允许值域：{value}"),
        }
    }
}

impl Error for ThinningError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: AutomationPoint,
    pub c1_tick: f64,
    pub c1_value: f64,
    pub c2_tick: f64,
    pub c2_value: f64,
    pub p3: AutomationPoint,
    pub max_error: f64,
    pub source_start_index: usize,
    pub source_end_index: usize,
}

impl CubicBezierSegment {
    pub fn evaluate(&self, t: f64) -> (f64, f64) {
        let clamped_t = t.clamp(0.0, 1.0);
        let mt = 1.0 - clamped_t;
        let b0 = mt * mt * mt;
        let b1 = 3.0 * mt * mt * clamped_t;
        let b2 = 3.0 * mt * clamped_t * clamped_t;
        let b3 = clamped_t * clamped_t * clamped_t;
        let tick = b0 * (self.p0.tick as f64)
            + b1 * self.c1_tick
            + b2 * self.c2_tick
            + b3 * (self.p3.tick as f64);
        let value =
            b0 * self.p0.value + b1 * self.c1_value + b2 * self.c2_value + b3 * self.p3.value;
        (tick, value)
    }

    pub fn evaluate_derivative(&self, t: f64) -> (f64, f64) {
        let clamped_t = t.clamp(0.0, 1.0);
        let mt = 1.0 - clamped_t;
        let p0x = self.p0.tick as f64;
        let p3x = self.p3.tick as f64;
        let dx = 3.0 * mt * mt * (self.c1_tick - p0x)
            + 6.0 * mt * clamped_t * (self.c2_tick - self.c1_tick)
            + 3.0 * clamped_t * clamped_t * (p3x - self.c2_tick);
        let dy = 3.0 * mt * mt * (self.c1_value - self.p0.value)
            + 6.0 * mt * clamped_t * (self.c2_value - self.c1_value)
            + 3.0 * clamped_t * clamped_t * (self.p3.value - self.c2_value);
        (dx, dy)
    }

    pub fn is_tick_monotonic(&self, samples: usize) -> bool {
        let steps = samples.max(4);
        let mut prev_x = self.p0.tick as f64;
        for step in 1..=steps {
            let t = (step as f64) / (steps as f64);
            let (curr_x, _) = self.evaluate(t);
            if curr_x + 1e-9 < prev_x {
                return false;
            }
            prev_x = curr_x;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningStats {
    pub original_point_count: usize,
    pub retained_anchor_count: usize,
    pub segment_count: usize,
    pub compression_ratio: f64,
    pub max_rdp_error: f64,
    pub max_bezier_error: f64,
    pub rms_error: f64,
    pub preserved_extrema_count: usize,
    pub preserved_pinned_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningResult {
    pub anchors: Vec<AutomationPoint>,
    pub retained_indices: BTreeSet<usize>,
    pub segments: Vec<CubicBezierSegment>,
    pub anchor_roles: BTreeMap<u64, String>,
    pub stats: ThinningStats,
}

pub fn validate_curve(
    points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<(), ThinningError> {
    config.validate()?;
    if points.is_empty() {
        return Err(ThinningError::EmptyInput);
    }
    if points.len() < 2 {
        return Err(ThinningError::InsufficientPoints {
            count: points.len(),
        });
    }
    for (index, point) in points.iter().enumerate() {
        if !point.value.is_finite() {
            return Err(ThinningError::NonFiniteValue { index });
        }
        if index > 0 && point.tick <= points[index - 1].tick {
            return Err(ThinningError::NonMonotonicTick {
                index,
                previous: points[index - 1].tick,
                current: point.tick,
            });
        }
    }
    Ok(())
}

pub fn point_to_segment_distance(
    point: &AutomationPoint,
    start: &AutomationPoint,
    end: &AutomationPoint,
    time_scale: f64,
    value_scale: f64,
    use_vertical: bool,
) -> f64 {
    let dt = (end.tick.saturating_sub(start.tick)) as f64;
    if dt <= EPS_DENOM {
        return (point.value - start.value).abs() / value_scale.max(EPS_DENOM);
    }
    let ratio = ((point.tick.saturating_sub(start.tick)) as f64) / dt;
    if use_vertical {
        let interp = start.value + ratio * (end.value - start.value);
        return (point.value - interp).abs() / value_scale.max(EPS_DENOM);
    }
    let sx = (start.tick as f64) / time_scale.max(EPS_DENOM);
    let sy = start.value / value_scale.max(EPS_DENOM);
    let ex = (end.tick as f64) / time_scale.max(EPS_DENOM);
    let ey = end.value / value_scale.max(EPS_DENOM);
    let px = (point.tick as f64) / time_scale.max(EPS_DENOM);
    let py = point.value / value_scale.max(EPS_DENOM);
    let dx = ex - sx;
    let dy = ey - sy;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= EPS_DENOM {
        let vx = px - sx;
        let vy = py - sy;
        return (vx * vx + vy * vy).sqrt();
    }
    let proj = (((px - sx) * dx + (py - sy) * dy) / len_sq).clamp(0.0, 1.0);
    let closest_x = sx + proj * dx;
    let closest_y = sy + proj * dy;
    let ex_d = px - closest_x;
    let ey_d = py - closest_y;
    (ex_d * ex_d + ey_d * ey_d).sqrt()
}

pub fn detect_extrema_indices(points: &[AutomationPoint]) -> BTreeSet<usize> {
    let mut extrema = BTreeSet::new();
    if points.len() < 3 {
        return extrema;
    }
    for i in 1..(points.len() - 1) {
        let prev = points[i - 1].value;
        let curr = points[i].value;
        let next = points[i + 1].value;
        let is_peak = curr > prev && curr >= next;
        let is_trough = curr < prev && curr <= next;
        if is_peak || is_trough {
            extrema.insert(i);
        }
    }
    extrema
}

pub fn rdp_thin_indices(
    points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<BTreeSet<usize>, ThinningError> {
    validate_curve(points, config)?;
    let last_idx = points.len() - 1;
    let time_scale = (points[last_idx].tick.saturating_sub(points[0].tick)).max(1) as f64;
    let value_scale = (config.max_value - config.min_value).max(EPS_DENOM);

    let mut mandatory = BTreeSet::new();
    mandatory.insert(0usize);
    mandatory.insert(last_idx);
    if config.preserve_pinned {
        for (i, point) in points.iter().enumerate() {
            if point.pinned {
                mandatory.insert(i);
            }
        }
    }
    if config.preserve_extrema {
        for idx in detect_extrema_indices(points) {
            mandatory.insert(idx);
        }
    }

    let ordered_mandatory: Vec<usize> = mandatory.iter().copied().collect();
    let mut retained = mandatory;
    let mut stack = Vec::new();
    for pair in ordered_mandatory.windows(2) {
        if pair[1] > pair[0] + 1 {
            stack.push((pair[0], pair[1]));
        }
    }

    while let Some((start_idx, end_idx)) = stack.pop() {
        let mut max_dist = -1.0f64;
        let mut split_idx = start_idx;
        let start_pt = &points[start_idx];
        let end_pt = &points[end_idx];
        for (idx, pt) in points.iter().enumerate().take(end_idx).skip(start_idx + 1) {
            let dist = point_to_segment_distance(
                pt,
                start_pt,
                end_pt,
                time_scale,
                value_scale,
                config.use_vertical_distance,
            );
            if dist > max_dist {
                max_dist = dist;
                split_idx = idx;
            }
        }
        if max_dist > config.rdp_epsilon && split_idx > start_idx && split_idx < end_idx {
            retained.insert(split_idx);
            if split_idx > start_idx + 1 {
                stack.push((start_idx, split_idx));
            }
            if end_idx > split_idx + 1 {
                stack.push((split_idx, end_idx));
            }
        }
    }

    Ok(retained)
}

fn chord_length_parameters(
    slice: &[AutomationPoint],
    time_scale: f64,
    value_scale: f64,
) -> Vec<f64> {
    let mut params = vec![0.0; slice.len()];
    if slice.len() <= 1 {
        return params;
    }
    for i in 1..slice.len() {
        let dt =
            (slice[i].tick.saturating_sub(slice[i - 1].tick) as f64) / time_scale.max(EPS_DENOM);
        let dv = (slice[i].value - slice[i - 1].value) / value_scale.max(EPS_DENOM);
        params[i] = params[i - 1] + (dt * dt + dv * dv).sqrt();
    }
    let total = params[slice.len() - 1];
    if total > EPS_DENOM {
        for value in &mut params {
            *value /= total;
        }
    } else {
        let denom = (slice.len() - 1) as f64;
        for (i, value) in params.iter_mut().enumerate() {
            *value = (i as f64) / denom;
        }
    }
    params
}

fn clamp_segment_handles(
    segment: &mut CubicBezierSegment,
    min_value: f64,
    max_value: f64,
    clamp_to_range: bool,
) {
    let min_x = segment.p0.tick as f64;
    let max_x = segment.p3.tick as f64;
    segment.c1_tick = segment.c1_tick.clamp(min_x, max_x);
    segment.c2_tick = segment.c2_tick.clamp(min_x, max_x);
    if segment.c1_tick > segment.c2_tick {
        let mid = 0.5 * (segment.c1_tick + segment.c2_tick);
        segment.c1_tick = mid;
        segment.c2_tick = mid;
    }
    if clamp_to_range {
        segment.c1_value = segment.c1_value.clamp(min_value, max_value);
        segment.c2_value = segment.c2_value.clamp(min_value, max_value);
    }
}

fn linear_handles(p0: AutomationPoint, p3: AutomationPoint) -> (f64, f64, f64, f64) {
    let p0x = p0.tick as f64;
    let p3x = p3.tick as f64;
    let c1x = p0x + (p3x - p0x) / 3.0;
    let c2x = p0x + 2.0 * (p3x - p0x) / 3.0;
    let c1y = p0.value + (p3.value - p0.value) / 3.0;
    let c2y = p0.value + 2.0 * (p3.value - p0.value) / 3.0;
    (c1x, c1y, c2x, c2y)
}

fn compute_segment_max_error(
    segment: &CubicBezierSegment,
    slice: &[AutomationPoint],
    value_scale: f64,
) -> (f64, usize) {
    let mut max_err = 0.0f64;
    let mut worst_offset = 0usize;
    for (offset, point) in slice.iter().enumerate() {
        let predicted = evaluate_at_tick(segment, point.tick);
        let err = (predicted - point.value).abs() / value_scale.max(EPS_DENOM);
        if err > max_err {
            max_err = err;
            worst_offset = offset;
        }
    }
    (max_err, worst_offset)
}

fn evaluate_at_tick(segment: &CubicBezierSegment, tick: u64) -> f64 {
    if tick <= segment.p0.tick {
        return segment.p0.value;
    }
    if tick >= segment.p3.tick {
        return segment.p3.value;
    }
    let target_x = tick as f64;
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    for _ in 0..BISECTION_STEPS {
        let mid = 0.5 * (lo + hi);
        let (x, _) = segment.evaluate(mid);
        if x < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (_, value) = segment.evaluate(0.5 * (lo + hi));
    value
}

fn normalized_unit_tangent(
    a: &AutomationPoint,
    b: &AutomationPoint,
    time_scale: f64,
    value_scale: f64,
) -> (f64, f64) {
    let dx = ((b.tick as f64) - (a.tick as f64)) / time_scale.max(EPS_DENOM);
    let dy = (b.value - a.value) / value_scale.max(EPS_DENOM);
    let len = (dx * dx + dy * dy).sqrt();
    if len <= MIN_TANGENT_NORM {
        return (1.0, 0.0);
    }
    (dx / len, dy / len)
}

pub fn fit_cubic_bezier_segment(
    points: &[AutomationPoint],
    start_idx: usize,
    end_idx: usize,
    config: &ThinningConfig,
) -> CubicBezierSegment {
    let p0 = points[start_idx];
    let p3 = points[end_idx];
    let slice = &points[start_idx..=end_idx];
    let value_scale = (config.max_value - config.min_value).max(EPS_DENOM);
    if slice.len() <= 2 {
        let (c1x, c1y, c2x, c2y) = linear_handles(p0, p3);
        let mut seg = CubicBezierSegment {
            p0,
            c1_tick: c1x,
            c1_value: c1y,
            c2_tick: c2x,
            c2_value: c2y,
            p3,
            max_error: 0.0,
            source_start_index: start_idx,
            source_end_index: end_idx,
        };
        clamp_segment_handles(
            &mut seg,
            config.min_value,
            config.max_value,
            config.clamp_to_range,
        );
        return seg;
    }

    let time_scale = (p3.tick.saturating_sub(p0.tick)).max(1) as f64;
    let t_left = normalized_unit_tangent(&slice[0], &slice[1], time_scale, value_scale);
    let t_right = normalized_unit_tangent(
        &slice[slice.len() - 1],
        &slice[slice.len() - 2],
        time_scale,
        value_scale,
    );
    let mut u = chord_length_parameters(slice, time_scale, value_scale);
    let p0x = 0.0f64;
    let p0y = p0.value / value_scale;
    let p3x = 1.0f64;
    let p3y = p3.value / value_scale;

    let mut best_seg = {
        let (c1x, c1y, c2x, c2y) = linear_handles(p0, p3);
        let mut seg = CubicBezierSegment {
            p0,
            c1_tick: c1x,
            c1_value: c1y,
            c2_tick: c2x,
            c2_value: c2y,
            p3,
            max_error: f64::INFINITY,
            source_start_index: start_idx,
            source_end_index: end_idx,
        };
        clamp_segment_handles(
            &mut seg,
            config.min_value,
            config.max_value,
            config.clamp_to_range,
        );
        let (err, _) = compute_segment_max_error(&seg, slice, value_scale);
        seg.max_error = err;
        seg
    };

    for _ in 0..config.max_fit_iterations {
        let mut c00 = 0.0f64;
        let mut c01 = 0.0f64;
        let mut c11 = 0.0f64;
        let mut x0 = 0.0f64;
        let mut x1 = 0.0f64;

        for (i, pt) in slice.iter().enumerate() {
            let ui = u[i];
            let mt = 1.0 - ui;
            let b0 = mt * mt * mt;
            let b1 = 3.0 * mt * mt * ui;
            let b2 = 3.0 * mt * ui * ui;
            let b3 = ui * ui * ui;
            let a0x = t_left.0 * b1;
            let a0y = t_left.1 * b1;
            let a1x = t_right.0 * b2;
            let a1y = t_right.1 * b2;

            c00 += a0x * a0x + a0y * a0y;
            c01 += a0x * a1x + a0y * a1y;
            c11 += a1x * a1x + a1y * a1y;

            let px = (pt.tick.saturating_sub(p0.tick) as f64) / time_scale;
            let py = pt.value / value_scale;
            let base_x = (b0 + b1) * p0x + (b2 + b3) * p3x;
            let base_y = (b0 + b1) * p0y + (b2 + b3) * p3y;
            let rx = px - base_x;
            let ry = py - base_y;

            x0 += a0x * rx + a0y * ry;
            x1 += a1x * rx + a1y * ry;
        }

        let det = c00 * c11 - c01 * c01;
        let (alpha_l, alpha_r) = if det.abs() > EPS_DENOM {
            let al = (x0 * c11 - x1 * c01) / det;
            let ar = (c00 * x1 - c01 * x0) / det;
            (al, ar)
        } else {
            (-1.0, -1.0)
        };

        let (cand_c1x, cand_c1y, cand_c2x, cand_c2y) = if alpha_l <= 0.0 || alpha_r <= 0.0 {
            linear_handles(p0, p3)
        } else {
            (
                (p0.tick as f64) + t_left.0 * alpha_l * time_scale,
                p0.value + t_left.1 * alpha_l * value_scale,
                (p3.tick as f64) + t_right.0 * alpha_r * time_scale,
                p3.value + t_right.1 * alpha_r * value_scale,
            )
        };

        let mut candidate = CubicBezierSegment {
            p0,
            c1_tick: cand_c1x,
            c1_value: cand_c1y,
            c2_tick: cand_c2x,
            c2_value: cand_c2y,
            p3,
            max_error: 0.0,
            source_start_index: start_idx,
            source_end_index: end_idx,
        };
        clamp_segment_handles(
            &mut candidate,
            config.min_value,
            config.max_value,
            config.clamp_to_range,
        );
        let (err, _) = compute_segment_max_error(&candidate, slice, value_scale);
        candidate.max_error = err;
        if candidate.max_error < best_seg.max_error {
            best_seg = candidate;
        }

        for (i, pt) in slice.iter().enumerate() {
            let ui = u[i];
            let (bx, by) = best_seg.evaluate(ui);
            let (dx, dy) = best_seg.evaluate_derivative(ui);
            let rx = (bx - pt.tick as f64) / time_scale;
            let ry = (by - pt.value) / value_scale;
            let ndx = dx / time_scale;
            let ndy = dy / value_scale;
            let denom = ndx * ndx + ndy * ndy;
            if denom > EPS_DENOM {
                let numer = rx * ndx + ry * ndy;
                u[i] = (ui - numer / denom).clamp(0.0, 1.0);
            }
        }
    }

    best_seg
}

pub fn thin_and_fit_automation(
    points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<ThinningResult, ThinningError> {
    validate_curve(points, config)?;
    let extrema_indices = detect_extrema_indices(points);
    let mut retained_indices = rdp_thin_indices(points, config)?;
    let last_idx = points.len() - 1;
    let time_scale = (points[last_idx].tick.saturating_sub(points[0].tick)).max(1) as f64;
    let value_scale = (config.max_value - config.min_value).max(EPS_DENOM);

    let mut max_rdp_error = 0.0f64;
    let ordered_rdp: Vec<usize> = retained_indices.iter().copied().collect();
    for pair in ordered_rdp.windows(2) {
        let start_pt = &points[pair[0]];
        let end_pt = &points[pair[1]];
        for pt in &points[(pair[0] + 1)..pair[1]] {
            let dist = point_to_segment_distance(
                pt,
                start_pt,
                end_pt,
                time_scale,
                value_scale,
                config.use_vertical_distance,
            );
            if dist > max_rdp_error {
                max_rdp_error = dist;
            }
        }
    }

    let mut pending_spans: Vec<(usize, usize)> =
        ordered_rdp.windows(2).map(|w| (w[0], w[1])).collect();
    let mut fitted_spans: BTreeMap<usize, CubicBezierSegment> = BTreeMap::new();

    while let Some((start_idx, end_idx)) = pending_spans.pop() {
        let seg = fit_cubic_bezier_segment(points, start_idx, end_idx, config);
        let can_split = end_idx > start_idx + 1
            && (fitted_spans.len() + pending_spans.len() + 1) < config.max_segments;
        if seg.max_error > config.bezier_max_error && can_split {
            let slice = &points[start_idx..=end_idx];
            let (_, worst_offset) = compute_segment_max_error(&seg, slice, value_scale);
            let split_idx = if worst_offset > 0 && worst_offset < slice.len() - 1 {
                start_idx + worst_offset
            } else {
                (start_idx + end_idx) / 2
            };
            retained_indices.insert(split_idx);
            pending_spans.push((split_idx, end_idx));
            pending_spans.push((start_idx, split_idx));
        } else {
            fitted_spans.insert(start_idx, seg);
        }
    }

    let segments: Vec<CubicBezierSegment> = fitted_spans.into_values().collect();
    let anchors: Vec<AutomationPoint> = retained_indices.iter().map(|&i| points[i]).collect();

    let mut anchor_roles = BTreeMap::new();
    let mut preserved_extrema_count = 0usize;
    let mut preserved_pinned_count = 0usize;
    for &idx in &retained_indices {
        let pt = &points[idx];
        let role = if idx == 0 {
            "起点"
        } else if idx == last_idx {
            "终点"
        } else if pt.pinned {
            preserved_pinned_count += 1;
            "锁定"
        } else if extrema_indices.contains(&idx) {
            preserved_extrema_count += 1;
            "极值"
        } else {
            "特征点"
        };
        anchor_roles.insert(pt.tick, role.to_string());
    }

    let mut max_bezier_error = 0.0f64;
    let mut sq_error_sum = 0.0f64;
    for seg in &segments {
        if seg.max_error > max_bezier_error {
            max_bezier_error = seg.max_error;
        }
        for pt in &points[seg.source_start_index..=seg.source_end_index] {
            let predicted = evaluate_at_tick(seg, pt.tick);
            let norm_err = (predicted - pt.value) / value_scale;
            sq_error_sum += norm_err * norm_err;
        }
    }
    let rms_error = (sq_error_sum / (points.len() as f64)).sqrt();
    let compression_ratio = 1.0 - (anchors.len() as f64) / (points.len() as f64);

    let stats = ThinningStats {
        original_point_count: points.len(),
        retained_anchor_count: anchors.len(),
        segment_count: segments.len(),
        compression_ratio,
        max_rdp_error,
        max_bezier_error,
        rms_error,
        preserved_extrema_count,
        preserved_pinned_count,
    };

    Ok(ThinningResult {
        anchors,
        retained_indices,
        segments,
        anchor_roles,
        stats,
    })
}

pub fn sample_fitted_curve(result: &ThinningResult, tick: u64) -> Option<f64> {
    let first = result.segments.first()?;
    if tick <= first.p0.tick {
        return Some(first.p0.value);
    }
    let last = result.segments.last()?;
    if tick >= last.p3.tick {
        return Some(last.p3.value);
    }
    let idx = result
        .segments
        .binary_search_by(|seg| {
            if seg.p3.tick < tick {
                std::cmp::Ordering::Less
            } else if seg.p0.tick > tick {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .ok()?;
    Some(evaluate_at_tick(&result.segments[idx], tick))
}

pub fn enforce_c1_continuity(
    segments: &mut [CubicBezierSegment],
    tangent_tolerance: f64,
    min_value: f64,
    max_value: f64,
    clamp_to_range: bool,
) -> Result<usize, ThinningError> {
    if !tangent_tolerance.is_finite() || tangent_tolerance < 0.0 {
        return Err(ThinningError::InvalidContinuityTolerance {
            tolerance: tangent_tolerance,
        });
    }
    if segments.len() < 2 {
        return Ok(0);
    }
    let mut adjusted = 0usize;
    for i in 0..(segments.len() - 1) {
        let left_dx = segments[i].p3.tick as f64 - segments[i].c2_tick;
        let left_dy = segments[i].p3.value - segments[i].c2_value;
        let right_dx = segments[i + 1].c1_tick - segments[i + 1].p0.tick as f64;
        let right_dy = segments[i + 1].c1_value - segments[i + 1].p0.value;

        if left_dx <= EPS_DENOM || right_dx <= EPS_DENOM {
            continue;
        }
        let left_slope = left_dy / left_dx;
        let right_slope = right_dy / right_dx;
        if (left_slope - right_slope).abs() <= tangent_tolerance {
            continue;
        }
        let avg_slope = 0.5 * (left_slope + right_slope);
        let new_c2_value = segments[i].p3.value - avg_slope * left_dx;
        let new_c1_value = segments[i + 1].p0.value + avg_slope * right_dx;
        segments[i].c2_value = if clamp_to_range {
            new_c2_value.clamp(min_value, max_value)
        } else {
            new_c2_value
        };
        segments[i + 1].c1_value = if clamp_to_range {
            new_c1_value.clamp(min_value, max_value)
        } else {
            new_c1_value
        };
        adjusted += 1;
    }
    Ok(adjusted)
}

pub fn format_thinning_summary(result: &ThinningResult) -> String {
    format!(
        "原始点数：{}，保留锚点：{}，贝塞尔分段：{}，压缩率：{:.1}%，最大抽稀误差：{:.5}，最大拟合误差：{:.5}，均方根误差：{:.5}，保留极值：{}，保留锁定：{}",
        result.stats.original_point_count,
        result.stats.retained_anchor_count,
        result.stats.segment_count,
        result.stats.compression_ratio * 100.0,
        result.stats.max_rdp_error,
        result.stats.max_bezier_error,
        result.stats.rms_error,
        result.stats.preserved_extrema_count,
        result.stats.preserved_pinned_count
    )
}

#[cfg(test)]
mod tests;
