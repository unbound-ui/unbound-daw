use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_EPSILON_ZERO: f64 = 1e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum CurveSimplifyError {
    EmptyPointCloud,
    NonFinitePoint {
        index: usize,
    },
    NonMonotonicTime {
        index: usize,
        prev_tick: f64,
        curr_tick: f64,
    },
    InvalidConfig {
        field: &'static str,
        reason: String,
    },
    TickOutOfSegmentRange {
        tick: f64,
        start_tick: f64,
        end_tick: f64,
    },
    DegenerateSegment,
}

impl fmt::Display for CurveSimplifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPointCloud => write!(f, "自动化手绘点云为空，无法执行抽稀与贝塞尔拟合"),
            Self::NonFinitePoint { index } => {
                write!(f, "索引 {} 处的采样点包含非有限数值", index)
            }
            Self::NonMonotonicTime {
                index,
                prev_tick,
                curr_tick,
            } => write!(
                f,
                "索引 {} 处的时间戳非单调递增：前一时刻 {}，当前时刻 {}",
                index, prev_tick, curr_tick
            ),
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置字段 {} 无效：{}", field, reason)
            }
            Self::TickOutOfSegmentRange {
                tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "查询时刻 {} 超出贝塞尔段范围 [{}, {}]",
                tick, start_tick, end_tick
            ),
            Self::DegenerateSegment => write!(f, "退化贝塞尔段无法计算有效拟合结果"),
        }
    }
}

impl std::error::Error for CurveSimplifyError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub time_tick: f64,
    pub value: f64,
}

impl CurvePoint {
    pub fn new(time_tick: f64, value: f64) -> Self {
        Self { time_tick, value }
    }

    pub fn is_finite(self) -> bool {
        self.time_tick.is_finite() && self.value.is_finite()
    }

    fn normalized(self, time_scale: f64, value_scale: f64) -> (f64, f64) {
        (self.time_tick / time_scale, self.value / value_scale)
    }

    fn sub(self, other: Self) -> (f64, f64) {
        (self.time_tick - other.time_tick, self.value - other.value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMetric {
    Perpendicular2d,
    VerticalValueOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TangentContinuity {
    AutoSmooth,
    CornerBreak,
    FlatExtrema,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimplifyConfig {
    pub rdp_epsilon: f64,
    pub bezier_max_error: f64,
    pub time_scale: f64,
    pub value_scale: f64,
    pub value_min: f64,
    pub value_max: f64,
    pub max_split_depth: usize,
    pub max_fit_iterations: usize,
    pub preserve_extrema: bool,
    pub preserve_corner_angle_rad: f64,
    pub enforce_time_monotonic: bool,
    pub max_output_segments: Option<usize>,
    pub metric_mode: DistanceMetric,
    pub tangent_mode: TangentContinuity,
}

impl SimplifyConfig {
    pub fn balanced_recording() -> Self {
        Self {
            rdp_epsilon: 0.015,
            bezier_max_error: 0.02,
            time_scale: 480.0,
            value_scale: 1.0,
            value_min: 0.0,
            value_max: 1.0,
            max_split_depth: 10,
            max_fit_iterations: 6,
            preserve_extrema: true,
            preserve_corner_angle_rad: 0.65,
            enforce_time_monotonic: true,
            max_output_segments: None,
            metric_mode: DistanceMetric::Perpendicular2d,
            tangent_mode: TangentContinuity::AutoSmooth,
        }
    }

    pub fn high_precision_vocal() -> Self {
        Self {
            rdp_epsilon: 0.005,
            bezier_max_error: 0.008,
            time_scale: 240.0,
            value_scale: 1.0,
            value_min: 0.0,
            value_max: 1.0,
            max_split_depth: 12,
            max_fit_iterations: 8,
            preserve_extrema: true,
            preserve_corner_angle_rad: 0.5,
            enforce_time_monotonic: true,
            max_output_segments: None,
            metric_mode: DistanceMetric::VerticalValueOnly,
            tangent_mode: TangentContinuity::FlatExtrema,
        }
    }

    pub fn aggressive_pad_sweep() -> Self {
        Self {
            rdp_epsilon: 0.04,
            bezier_max_error: 0.05,
            time_scale: 960.0,
            value_scale: 1.0,
            value_min: 0.0,
            value_max: 1.0,
            max_split_depth: 8,
            max_fit_iterations: 5,
            preserve_extrema: false,
            preserve_corner_angle_rad: 1.1,
            enforce_time_monotonic: true,
            max_output_segments: Some(32),
            metric_mode: DistanceMetric::Perpendicular2d,
            tangent_mode: TangentContinuity::AutoSmooth,
        }
    }

    pub fn stepped_preserve_corners() -> Self {
        Self {
            rdp_epsilon: 0.01,
            bezier_max_error: 0.015,
            time_scale: 480.0,
            value_scale: 1.0,
            value_min: 0.0,
            value_max: 1.0,
            max_split_depth: 10,
            max_fit_iterations: 6,
            preserve_extrema: true,
            preserve_corner_angle_rad: 0.35,
            enforce_time_monotonic: true,
            max_output_segments: None,
            metric_mode: DistanceMetric::VerticalValueOnly,
            tangent_mode: TangentContinuity::CornerBreak,
        }
    }

    pub fn validate(&self) -> Result<(), CurveSimplifyError> {
        if !self.rdp_epsilon.is_finite() || self.rdp_epsilon < 0.0 {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "rdp_epsilon",
                reason: "抽稀容差必须为非负有限数值".to_string(),
            });
        }
        if !self.bezier_max_error.is_finite() || self.bezier_max_error < 0.0 {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "bezier_max_error",
                reason: "贝塞尔拟合容差必须为非负有限数值".to_string(),
            });
        }
        if !self.time_scale.is_finite() || self.time_scale <= 0.0 {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "time_scale",
                reason: "时间归一化尺度必须为正有限数值".to_string(),
            });
        }
        if !self.value_scale.is_finite() || self.value_scale <= 0.0 {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "value_scale",
                reason: "数值归一化尺度必须为正有限数值".to_string(),
            });
        }
        if !self.value_min.is_finite()
            || !self.value_max.is_finite()
            || self.value_min >= self.value_max
        {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "value_bounds",
                reason: "参数上下界必须有限且下界严格小于上界".to_string(),
            });
        }
        if self.max_split_depth == 0 || self.max_split_depth > 16 {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "max_split_depth",
                reason: "最大递归细分深度必须在 1 到 16 之间".to_string(),
            });
        }
        if self.max_fit_iterations == 0 || self.max_fit_iterations > 16 {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "max_fit_iterations",
                reason: "重参数化最大迭代次数必须在 1 到 16 之间".to_string(),
            });
        }
        if !self.preserve_corner_angle_rad.is_finite()
            || self.preserve_corner_angle_rad <= 0.0
            || self.preserve_corner_angle_rad >= std::f64::consts::PI
        {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "preserve_corner_angle_rad",
                reason: "拐角保护阈值必须位于开区间 (0, π) 内".to_string(),
            });
        }
        if let Some(limit) = self.max_output_segments
            && limit == 0
        {
            return Err(CurveSimplifyError::InvalidConfig {
                field: "max_output_segments",
                reason: "输出段数上限若已指定则必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: CurvePoint,
    pub p1: CurvePoint,
    pub p2: CurvePoint,
    pub p3: CurvePoint,
}

impl CubicBezierSegment {
    pub fn linear(p0: CurvePoint, p3: CurvePoint) -> Self {
        let p1 = CurvePoint::new(
            p0.time_tick + (p3.time_tick - p0.time_tick) / 3.0,
            p0.value + (p3.value - p0.value) / 3.0,
        );
        let p2 = CurvePoint::new(
            p0.time_tick + (p3.time_tick - p0.time_tick) * 2.0 / 3.0,
            p0.value + (p3.value - p0.value) * 2.0 / 3.0,
        );
        Self { p0, p1, p2, p3 }
    }

    pub fn evaluate(&self, t: f64) -> CurvePoint {
        let u = t.clamp(0.0, 1.0);
        let mt = 1.0 - u;
        let mt2 = mt * mt;
        let u2 = u * u;
        let w0 = mt2 * mt;
        let w1 = 3.0 * mt2 * u;
        let w2 = 3.0 * mt * u2;
        let w3 = u2 * u;
        CurvePoint {
            time_tick: w0 * self.p0.time_tick
                + w1 * self.p1.time_tick
                + w2 * self.p2.time_tick
                + w3 * self.p3.time_tick,
            value: w0 * self.p0.value
                + w1 * self.p1.value
                + w2 * self.p2.value
                + w3 * self.p3.value,
        }
    }

    pub fn evaluate_derivative(&self, t: f64) -> (f64, f64) {
        let u = t.clamp(0.0, 1.0);
        let mt = 1.0 - u;
        let c0 = 3.0 * mt * mt;
        let c1 = 6.0 * mt * u;
        let c2 = 3.0 * u * u;
        let dx = c0 * (self.p1.time_tick - self.p0.time_tick)
            + c1 * (self.p2.time_tick - self.p1.time_tick)
            + c2 * (self.p3.time_tick - self.p2.time_tick);
        let dy = c0 * (self.p1.value - self.p0.value)
            + c1 * (self.p2.value - self.p1.value)
            + c2 * (self.p3.value - self.p2.value);
        (dx, dy)
    }

    fn evaluate_second_derivative(&self, t: f64) -> (f64, f64) {
        let u = t.clamp(0.0, 1.0);
        let mt = 1.0 - u;
        let d0x = self.p2.time_tick - 2.0 * self.p1.time_tick + self.p0.time_tick;
        let d0y = self.p2.value - 2.0 * self.p1.value + self.p0.value;
        let d1x = self.p3.time_tick - 2.0 * self.p2.time_tick + self.p1.time_tick;
        let d1y = self.p3.value - 2.0 * self.p2.value + self.p1.value;
        (6.0 * (mt * d0x + u * d1x), 6.0 * (mt * d0y + u * d1y))
    }

    pub fn is_time_monotonic(&self) -> bool {
        let start = self.p0.time_tick;
        let end = self.p3.time_tick;
        if end < start {
            return false;
        }
        self.p1.time_tick >= start
            && self.p1.time_tick <= end
            && self.p2.time_tick >= start
            && self.p2.time_tick <= end
    }

    pub fn sample_value_at_tick(&self, tick: f64) -> Result<f64, CurveSimplifyError> {
        if !tick.is_finite() {
            return Err(CurveSimplifyError::DegenerateSegment);
        }
        let start = self.p0.time_tick;
        let end = self.p3.time_tick;
        if tick < start - DEFAULT_EPSILON_ZERO || tick > end + DEFAULT_EPSILON_ZERO {
            return Err(CurveSimplifyError::TickOutOfSegmentRange {
                tick,
                start_tick: start,
                end_tick: end,
            });
        }
        if (end - start).abs() <= DEFAULT_EPSILON_ZERO {
            return Ok(self.p3.value);
        }
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        for _ in 0..48 {
            let mid = 0.5 * (lo + hi);
            let x = self.evaluate(mid).time_tick;
            if x < tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(self.evaluate(0.5 * (lo + hi)).value)
    }

    fn clamp_to_config(&mut self, config: &SimplifyConfig) {
        if config.enforce_time_monotonic {
            let t0 = self.p0.time_tick;
            let t3 = self.p3.time_tick;
            let (lo, hi) = if t0 <= t3 { (t0, t3) } else { (t3, t0) };
            self.p1.time_tick = self.p1.time_tick.clamp(lo, hi);
            self.p2.time_tick = self.p2.time_tick.clamp(lo, hi);
            if self.p1.time_tick > self.p2.time_tick {
                let mid = 0.5 * (self.p1.time_tick + self.p2.time_tick);
                self.p1.time_tick = mid;
                self.p2.time_tick = mid;
            }
        }
        self.p0.value = self.p0.value.clamp(config.value_min, config.value_max);
        self.p1.value = self.p1.value.clamp(config.value_min, config.value_max);
        self.p2.value = self.p2.value.clamp(config.value_min, config.value_max);
        self.p3.value = self.p3.value.clamp(config.value_min, config.value_max);
    }

    fn to_normalized(&self, config: &SimplifyConfig) -> Self {
        Self {
            p0: CurvePoint::new(
                self.p0.time_tick / config.time_scale,
                self.p0.value / config.value_scale,
            ),
            p1: CurvePoint::new(
                self.p1.time_tick / config.time_scale,
                self.p1.value / config.value_scale,
            ),
            p2: CurvePoint::new(
                self.p2.time_tick / config.time_scale,
                self.p2.value / config.value_scale,
            ),
            p3: CurvePoint::new(
                self.p3.time_tick / config.time_scale,
                self.p3.value / config.value_scale,
            ),
        }
    }

    fn from_normalized(&self, config: &SimplifyConfig) -> Self {
        Self {
            p0: CurvePoint::new(
                self.p0.time_tick * config.time_scale,
                self.p0.value * config.value_scale,
            ),
            p1: CurvePoint::new(
                self.p1.time_tick * config.time_scale,
                self.p1.value * config.value_scale,
            ),
            p2: CurvePoint::new(
                self.p2.time_tick * config.time_scale,
                self.p2.value * config.value_scale,
            ),
            p3: CurvePoint::new(
                self.p3.time_tick * config.time_scale,
                self.p3.value * config.value_scale,
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RdpThinningResult {
    pub kept_indices: Vec<usize>,
    pub kept_points: Vec<CurvePoint>,
    pub locked_anchors: BTreeSet<usize>,
    pub max_removed_error: f64,
    pub rms_error: f64,
    pub compression_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimplifyAuditReport {
    pub input_point_count: usize,
    pub after_dedup_count: usize,
    pub after_rdp_count: usize,
    pub output_segment_count: usize,
    pub locked_anchor_count: usize,
    pub max_rdp_error: f64,
    pub max_bezier_error: f64,
    pub rms_bezier_error: f64,
    pub compression_ratio: f64,
    pub point_reduction_percent: f64,
    pub monotonic_segment_count: usize,
    pub budget_exceeded: bool,
    pub fingerprint_fnv1a64: u64,
    pub diagnostics: Vec<String>,
    pub stage_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimplifyOutput {
    pub rdp_points: Vec<CurvePoint>,
    pub segments: Vec<CubicBezierSegment>,
    pub report: SimplifyAuditReport,
}

pub fn deduplicate_and_validate_points(
    points: &[CurvePoint],
    config: &SimplifyConfig,
) -> Result<Vec<CurvePoint>, CurveSimplifyError> {
    config.validate()?;
    if points.is_empty() {
        return Err(CurveSimplifyError::EmptyPointCloud);
    }
    let mut prev_tick = points[0].time_tick;
    for (idx, pt) in points.iter().enumerate() {
        if !pt.is_finite() {
            return Err(CurveSimplifyError::NonFinitePoint { index: idx });
        }
        if idx > 0 && pt.time_tick < prev_tick - DEFAULT_EPSILON_ZERO {
            return Err(CurveSimplifyError::NonMonotonicTime {
                index: idx,
                prev_tick,
                curr_tick: pt.time_tick,
            });
        }
        prev_tick = pt.time_tick;
    }

    let mut out: Vec<CurvePoint> = Vec::with_capacity(points.len());
    let mut idx = 0;
    while idx < points.len() {
        let base_tick = points[idx].time_tick;
        let mut sum_val = points[idx].value;
        let mut count = 1usize;
        let mut j = idx + 1;
        while j < points.len() && (points[j].time_tick - base_tick).abs() <= DEFAULT_EPSILON_ZERO {
            sum_val += points[j].value;
            count += 1;
            j += 1;
        }
        let merged_val = (sum_val / (count as f64)).clamp(config.value_min, config.value_max);
        out.push(CurvePoint::new(base_tick, merged_val));
        idx = j;
    }
    Ok(out)
}

pub fn detect_locked_anchors(points: &[CurvePoint], config: &SimplifyConfig) -> BTreeSet<usize> {
    let mut anchors = BTreeSet::new();
    if points.is_empty() {
        return anchors;
    }
    anchors.insert(0);
    if points.len() == 1 {
        return anchors;
    }
    anchors.insert(points.len() - 1);
    if points.len() < 3 {
        return anchors;
    }

    for i in 1..(points.len() - 1) {
        let prev = points[i - 1];
        let curr = points[i];
        let next = points[i + 1];

        if config.preserve_extrema {
            let d1 = curr.value - prev.value;
            let d2 = next.value - curr.value;
            let is_peak = d1 > DEFAULT_EPSILON_ZERO && d2 < -DEFAULT_EPSILON_ZERO;
            let is_trough = d1 < -DEFAULT_EPSILON_ZERO && d2 > DEFAULT_EPSILON_ZERO;
            if is_peak || is_trough {
                anchors.insert(i);
            }
        }

        let (px, py) = prev.normalized(config.time_scale, config.value_scale);
        let (cx, cy) = curr.normalized(config.time_scale, config.value_scale);
        let (nx, ny) = next.normalized(config.time_scale, config.value_scale);
        let v1x = cx - px;
        let v1y = cy - py;
        let v2x = nx - cx;
        let v2y = ny - cy;
        let len1 = (v1x * v1x + v1y * v1y).sqrt();
        let len2 = (v2x * v2x + v2y * v2y).sqrt();
        if len1 > DEFAULT_EPSILON_ZERO && len2 > DEFAULT_EPSILON_ZERO {
            let dot = ((v1x * v2x + v1y * v2y) / (len1 * len2)).clamp(-1.0, 1.0);
            let angle = dot.acos();
            if angle >= config.preserve_corner_angle_rad {
                anchors.insert(i);
            }
        }
    }
    anchors
}

pub fn point_to_segment_distance(
    point: CurvePoint,
    start: CurvePoint,
    end: CurvePoint,
    config: &SimplifyConfig,
) -> f64 {
    match config.metric_mode {
        DistanceMetric::VerticalValueOnly => {
            let dt = end.time_tick - start.time_tick;
            if dt.abs() <= DEFAULT_EPSILON_ZERO {
                return (point.value - start.value).abs() / config.value_scale;
            }
            let ratio = ((point.time_tick - start.time_tick) / dt).clamp(0.0, 1.0);
            let interp = start.value + (end.value - start.value) * ratio;
            (point.value - interp).abs() / config.value_scale
        }
        DistanceMetric::Perpendicular2d => {
            let (px, py) = point.normalized(config.time_scale, config.value_scale);
            let (sx, sy) = start.normalized(config.time_scale, config.value_scale);
            let (ex, ey) = end.normalized(config.time_scale, config.value_scale);
            let dx = ex - sx;
            let dy = ey - sy;
            let len_sq = dx * dx + dy * dy;
            if len_sq <= DEFAULT_EPSILON_ZERO {
                let dpx = px - sx;
                let dpy = py - sy;
                return (dpx * dpx + dpy * dpy).sqrt();
            }
            let t = (((px - sx) * dx + (py - sy) * dy) / len_sq).clamp(0.0, 1.0);
            let proj_x = sx + t * dx;
            let proj_y = sy + t * dy;
            let rx = px - proj_x;
            let ry = py - proj_y;
            (rx * rx + ry * ry).sqrt()
        }
    }
}

pub fn rdp_thin_points(
    points: &[CurvePoint],
    config: &SimplifyConfig,
) -> Result<RdpThinningResult, CurveSimplifyError> {
    config.validate()?;
    if points.is_empty() {
        return Err(CurveSimplifyError::EmptyPointCloud);
    }
    let locked_anchors = detect_locked_anchors(points, config);
    if points.len() <= 2 {
        let kept_indices: Vec<usize> = (0..points.len()).collect();
        let kept_points = points.to_vec();
        return Ok(RdpThinningResult {
            kept_indices,
            kept_points,
            locked_anchors,
            max_removed_error: 0.0,
            rms_error: 0.0,
            compression_ratio: 1.0,
        });
    }

    let anchor_list: Vec<usize> = locked_anchors.iter().copied().collect();
    let mut keep_flags = vec![false; points.len()];
    for &idx in &anchor_list {
        keep_flags[idx] = true;
    }

    let mut stack: Vec<(usize, usize)> = Vec::new();
    for pair in anchor_list.windows(2) {
        if pair[1] > pair[0] + 1 {
            stack.push((pair[0], pair[1]));
        }
    }

    while let Some((start_idx, end_idx)) = stack.pop() {
        let mut max_dist = -1.0_f64;
        let mut split_idx = start_idx;
        for idx in (start_idx + 1)..end_idx {
            let d =
                point_to_segment_distance(points[idx], points[start_idx], points[end_idx], config);
            if d > max_dist {
                max_dist = d;
                split_idx = idx;
            }
        }
        if max_dist > config.rdp_epsilon && split_idx > start_idx && split_idx < end_idx {
            keep_flags[split_idx] = true;
            if split_idx > start_idx + 1 {
                stack.push((start_idx, split_idx));
            }
            if end_idx > split_idx + 1 {
                stack.push((split_idx, end_idx));
            }
        }
    }

    let mut kept_indices = Vec::new();
    let mut kept_points = Vec::new();
    for (idx, &flag) in keep_flags.iter().enumerate() {
        if flag {
            kept_indices.push(idx);
            kept_points.push(points[idx]);
        }
    }

    let mut max_removed_error = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for seg in kept_indices.windows(2) {
        let a = seg[0];
        let b = seg[1];
        for idx in (a + 1)..b {
            let d = point_to_segment_distance(points[idx], points[a], points[b], config);
            if d > max_removed_error {
                max_removed_error = d;
            }
            sum_sq += d * d;
        }
    }
    let rms_error = (sum_sq / (points.len() as f64)).sqrt();
    let compression_ratio = (points.len() as f64) / (kept_points.len().max(1) as f64);

    Ok(RdpThinningResult {
        kept_indices,
        kept_points,
        locked_anchors,
        max_removed_error,
        rms_error,
        compression_ratio,
    })
}

fn chord_length_parameterize(pts: &[CurvePoint]) -> Vec<f64> {
    let mut u = Vec::with_capacity(pts.len());
    u.push(0.0);
    for i in 1..pts.len() {
        let (dx, dy) = pts[i].sub(pts[i - 1]);
        let dist = (dx * dx + dy * dy).sqrt();
        u.push(u[i - 1] + dist);
    }
    let total = u[pts.len() - 1];
    if total <= DEFAULT_EPSILON_ZERO {
        let denom = (pts.len() - 1).max(1) as f64;
        for (i, val) in u.iter_mut().enumerate() {
            *val = (i as f64) / denom;
        }
    } else {
        for val in &mut u {
            *val /= total;
        }
        u[pts.len() - 1] = 1.0;
    }
    u
}

fn normalize_vec(dx: f64, dy: f64) -> (f64, f64) {
    let len = (dx * dx + dy * dy).sqrt();
    if len <= DEFAULT_EPSILON_ZERO {
        (1.0, 0.0)
    } else {
        (dx / len, dy / len)
    }
}

fn b0(u: f64) -> f64 {
    let t = 1.0 - u;
    t * t * t
}

fn b1(u: f64) -> f64 {
    let t = 1.0 - u;
    3.0 * u * t * t
}

fn b2(u: f64) -> f64 {
    let t = 1.0 - u;
    3.0 * u * u * t
}

fn b3(u: f64) -> f64 {
    u * u * u
}

fn fit_single_bezier_least_squares(
    pts: &[CurvePoint],
    u: &[f64],
    left_tan: (f64, f64),
    right_tan: (f64, f64),
) -> CubicBezierSegment {
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let mut c00 = 0.0_f64;
    let mut c01 = 0.0_f64;
    let mut c11 = 0.0_f64;
    let mut x0 = 0.0_f64;
    let mut x1 = 0.0_f64;

    for (pt, &ui) in pts.iter().zip(u.iter()) {
        let b1u = b1(ui);
        let b2u = b2(ui);
        let a0x = left_tan.0 * b1u;
        let a0y = left_tan.1 * b1u;
        let a1x = right_tan.0 * b2u;
        let a1y = right_tan.1 * b2u;
        c00 += a0x * a0x + a0y * a0y;
        c01 += a0x * a1x + a0y * a1y;
        c11 += a1x * a1x + a1y * a1y;

        let b03 = b0(ui) + b1u;
        let b23 = b2u + b3(ui);
        let tmp_x = pt.time_tick - (first.time_tick * b03 + last.time_tick * b23);
        let tmp_y = pt.value - (first.value * b03 + last.value * b23);
        x0 += a0x * tmp_x + a0y * tmp_y;
        x1 += a1x * tmp_x + a1y * tmp_y;
    }

    let det_c0_c1 = c00 * c11 - c01 * c01;
    let det_c0_x = c00 * x1 - c01 * x0;
    let det_x_c1 = x0 * c11 - x1 * c01;

    let (dx_seg, dy_seg) = last.sub(first);
    let chord = (dx_seg * dx_seg + dy_seg * dy_seg).sqrt();
    let heuristic = chord / 3.0;

    let (alpha_l, alpha_r) = if det_c0_c1.abs() <= DEFAULT_EPSILON_ZERO {
        (heuristic, heuristic)
    } else {
        let al = det_x_c1 / det_c0_c1;
        let ar = det_c0_x / det_c0_c1;
        if al <= DEFAULT_EPSILON_ZERO
            || ar <= DEFAULT_EPSILON_ZERO
            || al > chord * 2.0
            || ar > chord * 2.0
        {
            (heuristic, heuristic)
        } else {
            (al, ar)
        }
    };

    let p1 = CurvePoint::new(
        first.time_tick + left_tan.0 * alpha_l,
        first.value + left_tan.1 * alpha_l,
    );
    let p2 = CurvePoint::new(
        last.time_tick + right_tan.0 * alpha_r,
        last.value + right_tan.1 * alpha_r,
    );
    CubicBezierSegment {
        p0: first,
        p1,
        p2,
        p3: last,
    }
}

fn newton_raphson_reparam(seg: &CubicBezierSegment, pt: CurvePoint, u: f64) -> f64 {
    let q = seg.evaluate(u);
    let d1 = seg.evaluate_derivative(u);
    let d2 = seg.evaluate_second_derivative(u);
    let diff_x = q.time_tick - pt.time_tick;
    let diff_y = q.value - pt.value;
    let numer = diff_x * d1.0 + diff_y * d1.1;
    let denom = d1.0 * d1.0 + d1.1 * d1.1 + diff_x * d2.0 + diff_y * d2.1;
    if denom.abs() <= DEFAULT_EPSILON_ZERO {
        return u;
    }
    (u - numer / denom).clamp(0.0, 1.0)
}

fn compute_max_fit_error(
    pts: &[CurvePoint],
    seg: &CubicBezierSegment,
    u: &[f64],
    metric: DistanceMetric,
) -> (f64, usize) {
    let mut max_err = 0.0_f64;
    let mut split_idx = pts.len() / 2;
    for (idx, (&pt, &ui)) in pts.iter().zip(u.iter()).enumerate() {
        if idx == 0 || idx + 1 == pts.len() {
            continue;
        }
        let err = match metric {
            DistanceMetric::Perpendicular2d => {
                let q = seg.evaluate(ui);
                let dx = q.time_tick - pt.time_tick;
                let dy = q.value - pt.value;
                (dx * dx + dy * dy).sqrt()
            }
            DistanceMetric::VerticalValueOnly => {
                let val = seg
                    .sample_value_at_tick(pt.time_tick)
                    .unwrap_or_else(|_| seg.evaluate(ui).value);
                (val - pt.value).abs()
            }
        };
        if err > max_err {
            max_err = err;
            split_idx = idx;
        }
    }
    (max_err, split_idx)
}

fn estimate_end_tangents(
    pts: &[CurvePoint],
    tangent_mode: TangentContinuity,
) -> ((f64, f64), (f64, f64)) {
    let n = pts.len();
    if n < 2 {
        return ((1.0, 0.0), (-1.0, 0.0));
    }
    let left_raw = pts[1].sub(pts[0]);
    let right_raw = pts[n - 2].sub(pts[n - 1]);
    match tangent_mode {
        TangentContinuity::FlatExtrema => {
            let left = if n >= 3 && (pts[1].value - pts[0].value).abs() <= DEFAULT_EPSILON_ZERO {
                (1.0, 0.0)
            } else {
                normalize_vec(left_raw.0, left_raw.1)
            };
            let right =
                if n >= 3 && (pts[n - 1].value - pts[n - 2].value).abs() <= DEFAULT_EPSILON_ZERO {
                    (-1.0, 0.0)
                } else {
                    normalize_vec(right_raw.0, right_raw.1)
                };
            (left, right)
        }
        TangentContinuity::AutoSmooth | TangentContinuity::CornerBreak => (
            normalize_vec(left_raw.0, left_raw.1),
            normalize_vec(right_raw.0, right_raw.1),
        ),
    }
}

pub fn fit_cubic_beziers(
    points: &[CurvePoint],
    config: &SimplifyConfig,
) -> Result<Vec<CubicBezierSegment>, CurveSimplifyError> {
    config.validate()?;
    if points.is_empty() {
        return Err(CurveSimplifyError::EmptyPointCloud);
    }
    if points.len() == 1 {
        let p = CurvePoint::new(
            points[0].time_tick,
            points[0].value.clamp(config.value_min, config.value_max),
        );
        return Ok(vec![CubicBezierSegment {
            p0: p,
            p1: p,
            p2: p,
            p3: p,
        }]);
    }
    if points.len() == 2 {
        let mut seg = CubicBezierSegment::linear(points[0], points[1]);
        seg.clamp_to_config(config);
        return Ok(vec![seg]);
    }

    let norm_pts: Vec<CurvePoint> = points
        .iter()
        .map(|p| {
            let (nx, ny) = p.normalized(config.time_scale, config.value_scale);
            CurvePoint::new(nx, ny)
        })
        .collect();

    let mut anchors: BTreeSet<usize> = BTreeSet::new();
    anchors.insert(0);
    anchors.insert(points.len() - 1);
    if matches!(
        config.tangent_mode,
        TangentContinuity::CornerBreak | TangentContinuity::FlatExtrema
    ) {
        let detected = detect_locked_anchors(points, config);
        for idx in detected {
            anchors.insert(idx);
        }
    }
    let anchor_list: Vec<usize> = anchors.into_iter().collect();

    let mut result_segments: Vec<CubicBezierSegment> = Vec::new();
    for pair in anchor_list.windows(2) {
        let mut work_stack: Vec<(usize, usize, usize)> = vec![(pair[0], pair[1], 0)];
        let mut span_segments: Vec<(usize, CubicBezierSegment)> = Vec::new();

        while let Some((lo, hi, depth)) = work_stack.pop() {
            let slice = &norm_pts[lo..=hi];
            if slice.len() == 2 {
                let mut seg =
                    CubicBezierSegment::linear(slice[0], slice[1]).from_normalized(config);
                seg.clamp_to_config(config);
                span_segments.push((lo, seg));
                continue;
            }

            let (left_tan, right_tan) = estimate_end_tangents(slice, config.tangent_mode);
            let mut u = chord_length_parameterize(slice);
            let mut best_seg = fit_single_bezier_least_squares(slice, &u, left_tan, right_tan);
            let mut clamped_world = best_seg.from_normalized(config);
            clamped_world.clamp_to_config(config);
            best_seg = clamped_world.to_normalized(config);

            let (mut best_err, mut best_split) =
                compute_max_fit_error(slice, &best_seg, &u, config.metric_mode);

            if best_err > config.bezier_max_error {
                for _ in 0..config.max_fit_iterations {
                    for (idx, ui) in u.iter_mut().enumerate() {
                        if idx > 0 && idx + 1 < slice.len() {
                            *ui = newton_raphson_reparam(&best_seg, slice[idx], *ui);
                        }
                    }
                    let mut candidate =
                        fit_single_bezier_least_squares(slice, &u, left_tan, right_tan);
                    let mut world_cand = candidate.from_normalized(config);
                    world_cand.clamp_to_config(config);
                    candidate = world_cand.to_normalized(config);
                    let (err, split) =
                        compute_max_fit_error(slice, &candidate, &u, config.metric_mode);
                    if err < best_err {
                        best_err = err;
                        best_split = split;
                        best_seg = candidate;
                    }
                    if best_err <= config.bezier_max_error {
                        break;
                    }
                }
            }

            if best_err <= config.bezier_max_error || depth >= config.max_split_depth {
                let mut seg_out = best_seg.from_normalized(config);
                seg_out.clamp_to_config(config);
                span_segments.push((lo, seg_out));
            } else {
                let global_split = (lo + best_split).clamp(lo + 1, hi - 1);
                work_stack.push((global_split, hi, depth + 1));
                work_stack.push((lo, global_split, depth + 1));
            }
        }

        span_segments.sort_by_key(|(start_idx, _)| *start_idx);
        for (_, seg) in span_segments {
            result_segments.push(seg);
        }
    }

    Ok(result_segments)
}

fn compute_curve_error_against_segments(
    points: &[CurvePoint],
    segments: &[CubicBezierSegment],
    config: &SimplifyConfig,
) -> (f64, f64) {
    if points.is_empty() || segments.is_empty() {
        return (0.0, 0.0);
    }
    let mut max_err = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut seg_idx = 0usize;

    for pt in points {
        while seg_idx + 1 < segments.len()
            && pt.time_tick > segments[seg_idx].p3.time_tick + DEFAULT_EPSILON_ZERO
        {
            seg_idx += 1;
        }
        let seg = &segments[seg_idx];
        let val = seg
            .sample_value_at_tick(pt.time_tick)
            .unwrap_or(seg.p3.value);
        let err = (val - pt.value).abs() / config.value_scale;
        if err > max_err {
            max_err = err;
        }
        sum_sq += err * err;
    }

    let rms = (sum_sq / (points.len() as f64)).sqrt();
    (max_err, rms)
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *state ^= u64::from(b);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

pub fn fingerprint_segments_fnv1a64(segments: &[CubicBezierSegment]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, segments.len() as u64);
    for seg in segments {
        for coord in [
            seg.p0.time_tick,
            seg.p0.value,
            seg.p1.time_tick,
            seg.p1.value,
            seg.p2.time_tick,
            seg.p2.value,
            seg.p3.time_tick,
            seg.p3.value,
        ] {
            let normalized_bits = if coord == 0.0 {
                0.0_f64.to_bits()
            } else {
                coord.to_bits()
            };
            fnv1a_update_u64(&mut hash, normalized_bits);
        }
    }
    hash
}

pub fn simplify_automation_curve(
    points: &[CurvePoint],
    config: &SimplifyConfig,
) -> Result<SimplifyOutput, CurveSimplifyError> {
    let dedup = deduplicate_and_validate_points(points, config)?;
    let rdp = rdp_thin_points(&dedup, config)?;
    let segments = fit_cubic_beziers(&rdp.kept_points, config)?;
    let (max_bezier_error, rms_bezier_error) =
        compute_curve_error_against_segments(&dedup, &segments, config);
    let monotonic_segment_count = segments.iter().filter(|s| s.is_time_monotonic()).count();
    let budget_exceeded = config
        .max_output_segments
        .is_some_and(|limit| segments.len() > limit);
    let input_point_count = points.len();
    let after_dedup_count = dedup.len();
    let after_rdp_count = rdp.kept_points.len();
    let output_segment_count = segments.len();
    let compression_ratio = (input_point_count as f64) / (output_segment_count.max(1) as f64);
    let point_reduction_percent = if input_point_count == 0 {
        0.0
    } else {
        (1.0 - (after_rdp_count as f64) / (input_point_count as f64)) * 100.0
    };
    let fingerprint = fingerprint_segments_fnv1a64(&segments);

    let mut stage_counts = BTreeMap::new();
    stage_counts.insert("原始采样点".to_string(), input_point_count);
    stage_counts.insert("去重后点数".to_string(), after_dedup_count);
    stage_counts.insert("抽稀保留点".to_string(), after_rdp_count);
    stage_counts.insert("锁定锚点数".to_string(), rdp.locked_anchors.len());
    stage_counts.insert("贝塞尔段数".to_string(), output_segment_count);

    let mut diagnostics = Vec::new();
    diagnostics.push(format!(
        "已完成自动化曲线抽稀与拟合：输入 {} 点，去重后 {} 点，保留 {} 点，输出 {} 段三次贝塞尔曲线",
        input_point_count, after_dedup_count, after_rdp_count, output_segment_count
    ));
    if budget_exceeded {
        diagnostics.push(format!(
            "警告：输出贝塞尔段数 {} 超出配置上限 {:?}",
            output_segment_count, config.max_output_segments
        ));
    }
    if monotonic_segment_count < output_segment_count {
        diagnostics.push(format!(
            "警告：存在 {} 段非时间单调贝塞尔控制点，请检查配置",
            output_segment_count - monotonic_segment_count
        ));
    }
    if max_bezier_error > config.bezier_max_error {
        diagnostics.push(format!(
            "提示：全局最大垂直拟合误差 {:.5} 高于单段容差 {:.5}",
            max_bezier_error, config.bezier_max_error
        ));
    }

    let report = SimplifyAuditReport {
        input_point_count,
        after_dedup_count,
        after_rdp_count,
        output_segment_count,
        locked_anchor_count: rdp.locked_anchors.len(),
        max_rdp_error: rdp.max_removed_error,
        max_bezier_error,
        rms_bezier_error,
        compression_ratio,
        point_reduction_percent,
        monotonic_segment_count,
        budget_exceeded,
        fingerprint_fnv1a64: fingerprint,
        diagnostics,
        stage_counts,
    };

    Ok(SimplifyOutput {
        rdp_points: rdp.kept_points,
        segments,
        report,
    })
}

pub fn format_audit_summary_zh(report: &SimplifyAuditReport) -> String {
    format!(
        "曲线压缩审计摘要：原始={}点，保留={}点（精简率 {:.1}%），贝塞尔={}段，最大抽稀误差={:.5}，最大拟合误差={:.5}，均方根误差={:.5}，单调段={}/{}，指纹={:#018x}",
        report.input_point_count,
        report.after_rdp_count,
        report.point_reduction_percent,
        report.output_segment_count,
        report.max_rdp_error,
        report.max_bezier_error,
        report.rms_bezier_error,
        report.monotonic_segment_count,
        report.output_segment_count,
        report.fingerprint_fnv1a64
    )
}

#[cfg(test)]
mod tests;
