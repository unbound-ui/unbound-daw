use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CurveKind {
    Slur,
    Tie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Placement {
    Above,
    Below,
}

impl Placement {
    pub fn direction_sign(self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Accidental,
    StaffLine,
}

impl ObstacleKind {
    pub fn default_clearance_scale(self) -> f64 {
        match self {
            Self::Notehead => 1.0,
            Self::Stem => 0.9,
            Self::Accidental => 1.15,
            Self::StaffLine => 0.45,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头",
            Self::Stem => "符干",
            Self::Accidental => "临时记号",
            Self::StaffLine => "谱线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AestheticGrade {
    Excellent,
    Good,
    Acceptable,
    NeedsReview,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn distance(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl RectBounds {
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn is_valid(self) -> bool {
        self.min_x.is_finite()
            && self.min_y.is_finite()
            && self.max_x.is_finite()
            && self.max_y.is_finite()
            && self.min_x <= self.max_x
            && self.min_y <= self.max_y
    }

    pub fn penetration(self, point: Point2D, clearance: f64) -> f64 {
        let ex_min_x = self.min_x - clearance;
        let ex_max_x = self.max_x + clearance;
        let ex_min_y = self.min_y - clearance;
        let ex_max_y = self.max_y + clearance;
        if point.x < ex_min_x || point.x > ex_max_x || point.y < ex_min_y || point.y > ex_max_y {
            return 0.0;
        }
        let pen_left = point.x - ex_min_x;
        let pen_right = ex_max_x - point.x;
        let pen_bottom = point.y - ex_min_y;
        let pen_top = ex_max_y - point.y;
        pen_left.min(pen_right).min(pen_bottom).min(pen_top)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezier {
    pub fn evaluate(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let u2 = u * u;
        let t2 = t * t;
        let b0 = u2 * u;
        let b1 = 3.0 * u2 * t;
        let b2 = 3.0 * u * t2;
        let b3 = t2 * t;
        Point2D {
            x: b0 * self.p0.x + b1 * self.p1.x + b2 * self.p2.x + b3 * self.p3.x,
            y: b0 * self.p0.y + b1 * self.p1.y + b2 * self.p2.y + b3 * self.p3.y,
        }
    }

    pub fn tangent(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let c0 = 3.0 * u * u;
        let c1 = 6.0 * u * t;
        let c2 = 3.0 * t * t;
        Point2D {
            x: c0 * (self.p1.x - self.p0.x)
                + c1 * (self.p2.x - self.p1.x)
                + c2 * (self.p3.x - self.p2.x),
            y: c0 * (self.p1.y - self.p0.y)
                + c1 * (self.p2.y - self.p1.y)
                + c2 * (self.p3.y - self.p2.y),
        }
    }

    pub fn second_derivative(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let a = 6.0 * u;
        let b = 6.0 * t;
        Point2D {
            x: a * (self.p2.x - 2.0 * self.p1.x + self.p0.x)
                + b * (self.p3.x - 2.0 * self.p2.x + self.p1.x),
            y: a * (self.p2.y - 2.0 * self.p1.y + self.p0.y)
                + b * (self.p3.y - 2.0 * self.p2.y + self.p1.y),
        }
    }

    pub fn curvature(self, t: f64) -> f64 {
        let d1 = self.tangent(t);
        let d2 = self.second_derivative(t);
        let denom = (d1.x * d1.x + d1.y * d1.y).powf(1.5);
        if denom <= 1e-12 {
            return 0.0;
        }
        (d1.x * d2.y - d1.y * d2.x).abs() / denom
    }

    pub fn sample_points(self, sample_count: usize) -> Vec<Point2D> {
        let steps = sample_count.max(2);
        let mut points = Vec::with_capacity(steps);
        let last = (steps - 1) as f64;
        for i in 0..steps {
            let t = i as f64 / last;
            points.push(self.evaluate(t));
        }
        points
    }

    pub fn approx_arc_length(self, sample_count: usize) -> f64 {
        let points = self.sample_points(sample_count);
        let mut length = 0.0;
        for pair in points.windows(2) {
            length += pair[0].distance(pair[1]);
        }
        length
    }

    pub fn lifted(self, placement: Placement, delta_y: f64) -> Self {
        let offset = placement.direction_sign() * delta_y;
        Self {
            p0: self.p0,
            p1: Point2D::new(self.p1.x, self.p1.y + offset),
            p2: Point2D::new(self.p2.x, self.p2.y + offset),
            p3: self.p3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BezierSpecConfig {
    pub min_arch_height: f64,
    pub max_arch_height: f64,
    pub slur_height_ratio: f64,
    pub tie_height_ratio: f64,
    pub slur_shoulder_ratio: f64,
    pub tie_shoulder_ratio: f64,
    pub sample_count: usize,
    pub min_clearance: f64,
    pub lift_step_size: f64,
    pub max_lift_steps: usize,
    pub max_total_lift: f64,
    pub min_segment_width: f64,
    pub measure_gap_padding: f64,
}

impl Default for BezierSpecConfig {
    fn default() -> Self {
        Self {
            min_arch_height: 0.75,
            max_arch_height: 5.5,
            slur_height_ratio: 0.24,
            tie_height_ratio: 0.17,
            slur_shoulder_ratio: 0.26,
            tie_shoulder_ratio: 0.30,
            sample_count: 25,
            min_clearance: 0.35,
            lift_step_size: 0.25,
            max_lift_steps: 24,
            max_total_lift: 6.0,
            min_segment_width: 0.6,
            measure_gap_padding: 0.15,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveSpanInput {
    pub id: String,
    pub kind: CurveKind,
    pub placement: Placement,
    pub start: Point2D,
    pub end: Point2D,
    pub start_measure: u32,
    pub end_measure: u32,
    pub system_index: u32,
    pub extra_arch_height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureBoundary {
    pub measure_index: u32,
    pub system_index: u32,
    pub start_x: f64,
    pub end_x: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionObstacle {
    pub id: String,
    pub kind: ObstacleKind,
    pub measure_index: u32,
    pub system_index: u32,
    pub bounds: RectBounds,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionHit {
    pub obstacle_id: String,
    pub kind: ObstacleKind,
    pub sample_index: usize,
    pub sample_point: Point2D,
    pub penetration: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurvatureQualityReport {
    pub peak_curvature: f64,
    pub mean_curvature: f64,
    pub curvature_variance: f64,
    pub symmetry_score: f64,
    pub arch_ratio_score: f64,
    pub smoothness_score: f64,
    pub collision_penalty: f64,
    pub total_score: f64,
    pub grade: AestheticGrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveSegment {
    pub parent_id: String,
    pub segment_index: usize,
    pub total_segments: usize,
    pub kind: CurveKind,
    pub placement: Placement,
    pub measure_index: u32,
    pub system_index: u32,
    pub continuation_from_prev: bool,
    pub continuation_to_next: bool,
    pub bezier: CubicBezier,
    pub collisions_before: usize,
    pub collisions_after: usize,
    pub iterations_used: usize,
    pub total_lift: f64,
    pub quality: CurvatureQualityReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutReport {
    pub segments: Vec<CurveSegment>,
    pub total_collisions_before: usize,
    pub total_collisions_after: usize,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BezierSpecError {
    InvalidConfig(String),
    EmptyId(String),
    DuplicateSpanId(String),
    DuplicateObstacleId(String),
    InvalidPoint(String),
    InvalidSpanOrder(String),
    InvalidMeasureRange(String),
    MissingMeasureBoundary(u32),
    InvalidMeasureBoundary(u32),
    InvalidObstacleBounds(String),
    InvalidObstacleWeight(String),
    SegmentTooNarrow { span_id: String, measure_index: u32 },
}

impl fmt::Display for BezierSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "贝塞尔避让配置无效：{msg}"),
            Self::EmptyId(kind) => write!(f, "{kind}标识不能为空"),
            Self::DuplicateSpanId(id) => write!(f, "检测到重复的曲线标识：{id}"),
            Self::DuplicateObstacleId(id) => write!(f, "检测到重复的障碍物标识：{id}"),
            Self::InvalidPoint(id) => write!(f, "曲线端点坐标不是有限数值：{id}"),
            Self::InvalidSpanOrder(id) => write!(f, "曲线终点横坐标必须大于起点横坐标：{id}"),
            Self::InvalidMeasureRange(id) => write!(f, "曲线小节范围无效：{id}"),
            Self::MissingMeasureBoundary(m) => write!(f, "缺少小节边界定义：第 {m} 小节"),
            Self::InvalidMeasureBoundary(m) => write!(f, "小节边界区间无效：第 {m} 小节"),
            Self::InvalidObstacleBounds(id) => write!(f, "障碍物包围盒无效：{id}"),
            Self::InvalidObstacleWeight(id) => write!(f, "障碍物权重必须为有限非负数：{id}"),
            Self::SegmentTooNarrow {
                span_id,
                measure_index,
            } => write!(
                f,
                "跨小节分段宽度低于最小阈值：曲线 {span_id} 第 {measure_index} 小节"
            ),
        }
    }
}

impl Error for BezierSpecError {}

pub fn validate_config(config: &BezierSpecConfig) -> Result<(), BezierSpecError> {
    if !config.min_arch_height.is_finite()
        || !config.max_arch_height.is_finite()
        || config.min_arch_height <= 0.0
        || config.max_arch_height < config.min_arch_height
    {
        return Err(BezierSpecError::InvalidConfig(
            "拱高上下限必须为正有限数且上限不小于下限".to_string(),
        ));
    }
    if !config.slur_height_ratio.is_finite()
        || !config.tie_height_ratio.is_finite()
        || config.slur_height_ratio <= 0.0
        || config.tie_height_ratio <= 0.0
    {
        return Err(BezierSpecError::InvalidConfig(
            "弧高比例必须为正有限数".to_string(),
        ));
    }
    if !config.slur_shoulder_ratio.is_finite()
        || !config.tie_shoulder_ratio.is_finite()
        || !(0.05..=0.45).contains(&config.slur_shoulder_ratio)
        || !(0.05..=0.45).contains(&config.tie_shoulder_ratio)
    {
        return Err(BezierSpecError::InvalidConfig(
            "控制点肩部比例必须在 0.05 到 0.45 之间".to_string(),
        ));
    }
    if config.sample_count < 5 {
        return Err(BezierSpecError::InvalidConfig(
            "采样点数量不得少于 5".to_string(),
        ));
    }
    if !config.min_clearance.is_finite() || config.min_clearance < 0.0 {
        return Err(BezierSpecError::InvalidConfig(
            "最小净空必须为有限非负数".to_string(),
        ));
    }
    if !config.lift_step_size.is_finite() || config.lift_step_size <= 0.0 {
        return Err(BezierSpecError::InvalidConfig(
            "抬高步长必须为正有限数".to_string(),
        ));
    }
    if !config.max_total_lift.is_finite() || config.max_total_lift < 0.0 {
        return Err(BezierSpecError::InvalidConfig(
            "最大总抬高量必须为有限非负数".to_string(),
        ));
    }
    if !config.min_segment_width.is_finite() || config.min_segment_width <= 0.0 {
        return Err(BezierSpecError::InvalidConfig(
            "最小分段宽度必须为正有限数".to_string(),
        ));
    }
    if !config.measure_gap_padding.is_finite() || config.measure_gap_padding < 0.0 {
        return Err(BezierSpecError::InvalidConfig(
            "跨小节留白必须为有限非负数".to_string(),
        ));
    }
    Ok(())
}

pub fn build_cubic_bezier(
    span: &CurveSpanInput,
    config: &BezierSpecConfig,
) -> Result<CubicBezier, BezierSpecError> {
    validate_config(config)?;
    if span.id.trim().is_empty() {
        return Err(BezierSpecError::EmptyId("曲线".to_string()));
    }
    if !span.start.is_finite() || !span.end.is_finite() || !span.extra_arch_height.is_finite() {
        return Err(BezierSpecError::InvalidPoint(span.id.clone()));
    }
    if span.end.x <= span.start.x {
        return Err(BezierSpecError::InvalidSpanOrder(span.id.clone()));
    }
    if span.end_measure < span.start_measure {
        return Err(BezierSpecError::InvalidMeasureRange(span.id.clone()));
    }
    let dx = span.end.x - span.start.x;
    let dy = span.end.y - span.start.y;
    let ratio = match span.kind {
        CurveKind::Slur => config.slur_height_ratio,
        CurveKind::Tie => config.tie_height_ratio,
    };
    let shoulder = match span.kind {
        CurveKind::Slur => config.slur_shoulder_ratio,
        CurveKind::Tie => config.tie_shoulder_ratio,
    };
    let raw_arch = (dx * ratio + span.extra_arch_height.max(0.0))
        .clamp(config.min_arch_height, config.max_arch_height);
    let sign = span.placement.direction_sign();
    let p0 = span.start;
    let p3 = span.end;
    let p1 = Point2D::new(p0.x + dx * shoulder, p0.y + dy * shoulder + sign * raw_arch);
    let p2 = Point2D::new(p3.x - dx * shoulder, p3.y - dy * shoulder + sign * raw_arch);
    Ok(CubicBezier { p0, p1, p2, p3 })
}

pub fn split_span_across_measures(
    span: &CurveSpanInput,
    boundaries: &[MeasureBoundary],
    config: &BezierSpecConfig,
) -> Result<Vec<(u32, u32, bool, bool, CubicBezier)>, BezierSpecError> {
    validate_config(config)?;
    if span.id.trim().is_empty() {
        return Err(BezierSpecError::EmptyId("曲线".to_string()));
    }
    if !span.start.is_finite() || !span.end.is_finite() || !span.extra_arch_height.is_finite() {
        return Err(BezierSpecError::InvalidPoint(span.id.clone()));
    }
    if span.end.x <= span.start.x && span.start_measure == span.end_measure {
        return Err(BezierSpecError::InvalidSpanOrder(span.id.clone()));
    }
    if span.end_measure < span.start_measure {
        return Err(BezierSpecError::InvalidMeasureRange(span.id.clone()));
    }
    if span.start_measure == span.end_measure {
        let bezier = build_cubic_bezier(span, config)?;
        return Ok(vec![(
            span.start_measure,
            span.system_index,
            false,
            false,
            bezier,
        )]);
    }

    let mut by_measure: BTreeMap<u32, &MeasureBoundary> = BTreeMap::new();
    for b in boundaries {
        if !b.start_x.is_finite() || !b.end_x.is_finite() || b.end_x <= b.start_x {
            return Err(BezierSpecError::InvalidMeasureBoundary(b.measure_index));
        }
        by_measure.insert(b.measure_index, b);
    }

    let total_measures = (span.end_measure - span.start_measure + 1) as usize;
    let mut segments = Vec::with_capacity(total_measures);
    let dy_total = span.end.y - span.start.y;
    let denom = (total_measures.saturating_sub(1)).max(1) as f64;

    for (idx, m) in (span.start_measure..=span.end_measure).enumerate() {
        let boundary = by_measure
            .get(&m)
            .ok_or(BezierSpecError::MissingMeasureBoundary(m))?;
        let is_first = idx == 0;
        let is_last = idx + 1 == total_measures;
        let seg_start_x = if is_first {
            span.start.x.max(boundary.start_x)
        } else {
            boundary.start_x + config.measure_gap_padding
        };
        let seg_end_x = if is_last {
            span.end.x.min(boundary.end_x)
        } else {
            boundary.end_x - config.measure_gap_padding
        };
        if seg_end_x - seg_start_x < config.min_segment_width {
            return Err(BezierSpecError::SegmentTooNarrow {
                span_id: span.id.clone(),
                measure_index: m,
            });
        }
        let y_start = if is_first {
            span.start.y
        } else {
            span.start.y + dy_total * (idx as f64 / denom)
        };
        let y_end = if is_last {
            span.end.y
        } else {
            span.start.y + dy_total * ((idx as f64 + 0.85) / denom)
        };
        let seg_span = CurveSpanInput {
            id: format!("{}#{}", span.id, idx),
            kind: span.kind,
            placement: span.placement,
            start: Point2D::new(seg_start_x, y_start),
            end: Point2D::new(seg_end_x, y_end),
            start_measure: m,
            end_measure: m,
            system_index: boundary.system_index,
            extra_arch_height: span.extra_arch_height * 0.65,
        };
        let bezier = build_cubic_bezier(&seg_span, config)?;
        segments.push((m, boundary.system_index, !is_first, !is_last, bezier));
    }
    Ok(segments)
}

pub fn detect_collisions(
    bezier: CubicBezier,
    obstacles: &[CollisionObstacle],
    base_clearance: f64,
    sample_count: usize,
) -> Vec<CollisionHit> {
    let samples = bezier.sample_points(sample_count);
    let mut ordered: Vec<&CollisionObstacle> = obstacles.iter().collect();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    let mut hits = Vec::new();
    for obs in ordered {
        let clearance = base_clearance * obs.kind.default_clearance_scale();
        for (sample_index, &sample_point) in samples.iter().enumerate() {
            if sample_index == 0 || sample_index + 1 == samples.len() {
                continue;
            }
            let pen = obs.bounds.penetration(sample_point, clearance);
            if pen > 0.0 {
                hits.push(CollisionHit {
                    obstacle_id: obs.id.clone(),
                    kind: obs.kind,
                    sample_index,
                    sample_point,
                    penetration: pen,
                });
            }
        }
    }
    hits.sort_by(|a, b| {
        a.obstacle_id
            .cmp(&b.obstacle_id)
            .then_with(|| a.sample_index.cmp(&b.sample_index))
    });
    hits
}

pub fn resolve_bezier_collisions(
    initial: CubicBezier,
    placement: Placement,
    obstacles: &[CollisionObstacle],
    config: &BezierSpecConfig,
) -> (CubicBezier, usize, usize, usize, f64) {
    let initial_hits = detect_collisions(
        initial,
        obstacles,
        config.min_clearance,
        config.sample_count,
    );
    let collisions_before = initial_hits.len();
    if collisions_before == 0 {
        return (initial, 0, 0, 0, 0.0);
    }

    let mut best_bezier = initial;
    let mut best_hits = collisions_before;
    let mut best_lift = 0.0;
    let mut iterations_used = 0;

    for step in 1..=config.max_lift_steps {
        let lift = (step as f64 * config.lift_step_size).min(config.max_total_lift);
        iterations_used = step;
        let candidate = initial.lifted(placement, lift);
        let hits = detect_collisions(
            candidate,
            obstacles,
            config.min_clearance,
            config.sample_count,
        );
        if hits.len() < best_hits {
            best_bezier = candidate;
            best_hits = hits.len();
            best_lift = lift;
        }
        if hits.is_empty() || lift >= config.max_total_lift {
            break;
        }
    }

    (
        best_bezier,
        collisions_before,
        best_hits,
        iterations_used,
        best_lift,
    )
}

pub fn score_bezier_quality(
    bezier: CubicBezier,
    kind: CurveKind,
    residual_collisions: usize,
    config: &BezierSpecConfig,
) -> CurvatureQualityReport {
    let count = config.sample_count.max(5);
    let mut curvatures = Vec::with_capacity(count);
    let mut peak = 0.0_f64;
    let mut sum = 0.0_f64;
    let denom = (count - 1) as f64;
    for i in 0..count {
        let t = i as f64 / denom;
        let k = bezier.curvature(t);
        peak = peak.max(k);
        sum += k;
        curvatures.push(k);
    }
    let mean = sum / count as f64;
    let variance = curvatures
        .iter()
        .map(|&k| {
            let diff = k - mean;
            diff * diff
        })
        .sum::<f64>()
        / count as f64;

    let mut sym_diff = 0.0;
    let half = count / 2;
    for i in 0..half {
        sym_diff += (curvatures[i] - curvatures[count - 1 - i]).abs();
    }
    let norm_sym = if peak > 1e-9 && half > 0 {
        sym_diff / (half as f64 * peak)
    } else {
        0.0
    };
    let symmetry_score = (1.0 - norm_sym).clamp(0.0, 1.0) * 100.0;

    let span_len = (bezier.p3.x - bezier.p0.x).abs().max(1e-6);
    let mid = bezier.evaluate(0.5);
    let chord_mid_y = 0.5 * (bezier.p0.y + bezier.p3.y);
    let arch_height = (mid.y - chord_mid_y).abs();
    let arch_ratio = arch_height / span_len;
    let ideal_ratio = match kind {
        CurveKind::Slur => 0.18,
        CurveKind::Tie => 0.13,
    };
    let arch_ratio_score = (1.0 - (arch_ratio - ideal_ratio).abs() / 0.25).clamp(0.0, 1.0) * 100.0;

    let cv = if mean > 1e-9 {
        variance.sqrt() / mean
    } else {
        0.0
    };
    let smoothness_score = (1.0 - (cv / 1.8).clamp(0.0, 1.0)) * 100.0;
    let collision_penalty = (residual_collisions as f64 * 18.0).min(60.0);

    let weighted = 0.35 * symmetry_score + 0.35 * arch_ratio_score + 0.30 * smoothness_score;
    let total_score = (weighted - collision_penalty).clamp(0.0, 100.0);

    let grade = if residual_collisions == 0 && total_score >= 82.0 {
        AestheticGrade::Excellent
    } else if residual_collisions == 0 && total_score >= 65.0 {
        AestheticGrade::Good
    } else if total_score >= 45.0 {
        AestheticGrade::Acceptable
    } else {
        AestheticGrade::NeedsReview
    };

    CurvatureQualityReport {
        peak_curvature: peak,
        mean_curvature: mean,
        curvature_variance: variance,
        symmetry_score,
        arch_ratio_score,
        smoothness_score,
        collision_penalty,
        total_score,
        grade,
    }
}

pub fn plan_slur_tie_layout(
    spans: &[CurveSpanInput],
    boundaries: &[MeasureBoundary],
    obstacles: &[CollisionObstacle],
    config: &BezierSpecConfig,
) -> Result<LayoutReport, BezierSpecError> {
    validate_config(config)?;

    let mut span_ids = BTreeSet::new();
    for span in spans {
        if span.id.trim().is_empty() {
            return Err(BezierSpecError::EmptyId("曲线".to_string()));
        }
        if !span_ids.insert(span.id.clone()) {
            return Err(BezierSpecError::DuplicateSpanId(span.id.clone()));
        }
    }

    let mut obs_ids = BTreeSet::new();
    for obs in obstacles {
        if obs.id.trim().is_empty() {
            return Err(BezierSpecError::EmptyId("障碍物".to_string()));
        }
        if !obs_ids.insert(obs.id.clone()) {
            return Err(BezierSpecError::DuplicateObstacleId(obs.id.clone()));
        }
        if !obs.bounds.is_valid() {
            return Err(BezierSpecError::InvalidObstacleBounds(obs.id.clone()));
        }
        if !obs.weight.is_finite() || obs.weight < 0.0 {
            return Err(BezierSpecError::InvalidObstacleWeight(obs.id.clone()));
        }
    }

    let mut sorted_spans: Vec<&CurveSpanInput> = spans.iter().collect();
    sorted_spans.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.start_measure.cmp(&b.start_measure))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut obs_by_measure: BTreeMap<(u32, u32), Vec<CollisionObstacle>> = BTreeMap::new();
    for obs in obstacles {
        obs_by_measure
            .entry((obs.system_index, obs.measure_index))
            .or_default()
            .push(obs.clone());
    }

    let mut all_segments = Vec::new();
    let mut total_collisions_before = 0;
    let mut total_collisions_after = 0;

    for span in sorted_spans {
        let raw_parts = split_span_across_measures(span, boundaries, config)?;
        let total_parts = raw_parts.len();
        for (segment_index, (measure_index, system_index, from_prev, to_next, initial)) in
            raw_parts.into_iter().enumerate()
        {
            let local_obstacles = obs_by_measure
                .get(&(system_index, measure_index))
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let (bezier, before, after, iterations_used, total_lift) =
                resolve_bezier_collisions(initial, span.placement, local_obstacles, config);
            let quality = score_bezier_quality(bezier, span.kind, after, config);
            total_collisions_before += before;
            total_collisions_after += after;
            all_segments.push(CurveSegment {
                parent_id: span.id.clone(),
                segment_index,
                total_segments: total_parts,
                kind: span.kind,
                placement: span.placement,
                measure_index,
                system_index,
                continuation_from_prev: from_prev,
                continuation_to_next: to_next,
                bezier,
                collisions_before: before,
                collisions_after: after,
                iterations_used,
                total_lift,
                quality,
            });
        }
    }

    let digest_fnv1a64 = compute_layout_digest(&all_segments);
    Ok(LayoutReport {
        segments: all_segments,
        total_collisions_before,
        total_collisions_after,
        digest_fnv1a64,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

fn compute_layout_digest(segments: &[CurveSegment]) -> u64 {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    for seg in segments {
        fnv1a_update(&mut hash, seg.parent_id.as_bytes());
        fnv1a_update(&mut hash, &(seg.segment_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &seg.measure_index.to_le_bytes());
        fnv1a_update(&mut hash, &seg.system_index.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &[
                match seg.kind {
                    CurveKind::Slur => 1,
                    CurveKind::Tie => 2,
                },
                match seg.placement {
                    Placement::Above => 1,
                    Placement::Below => 2,
                },
                u8::from(seg.continuation_from_prev),
                u8::from(seg.continuation_to_next),
            ],
        );
        for val in [
            seg.bezier.p0.x,
            seg.bezier.p0.y,
            seg.bezier.p1.x,
            seg.bezier.p1.y,
            seg.bezier.p2.x,
            seg.bezier.p2.y,
            seg.bezier.p3.x,
            seg.bezier.p3.y,
            seg.quality.total_score,
        ] {
            fnv1a_update(&mut hash, &val.to_bits().to_le_bytes());
        }
        fnv1a_update(&mut hash, &(seg.collisions_after as u64).to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
