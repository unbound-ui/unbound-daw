use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Slur,
    Tie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurvePlacement {
    Above,
    Below,
}

impl CurvePlacement {
    pub fn sign(self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlacementPreference {
    Auto,
    ForceAbove,
    ForceBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    Stemless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceLayer {
    Single,
    Upper,
    Lower,
    Inner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Accidental,
    Articulation,
    Beam,
    LedgerLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SegmentRole {
    SingleSpan,
    LeadingOpen,
    MiddleSpan,
    TrailingOpen,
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

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Aabb {
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Result<Self, SlurTieSpecError> {
        if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: "包围盒边界",
            });
        }
        if min_x > max_x || min_y > max_y {
            return Err(SlurTieSpecError::InvalidAabb {
                min_x,
                min_y,
                max_x,
                max_y,
            });
        }
        Ok(Self {
            min_x,
            min_y,
            max_x,
            max_y,
        })
    }

    pub fn validate(self) -> Result<(), SlurTieSpecError> {
        let _ = Self::new(self.min_x, self.min_y, self.max_x, self.max_y)?;
        Ok(())
    }

    pub fn expanded(self, margin: f64) -> Self {
        Self {
            min_x: self.min_x - margin,
            min_y: self.min_y - margin,
            max_x: self.max_x + margin,
            max_y: self.max_y + margin,
        }
    }

    pub fn contains_point(self, point: Point2D) -> bool {
        point.x >= self.min_x
            && point.x <= self.max_x
            && point.y >= self.min_y
            && point.y <= self.max_y
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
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
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let uu = u * u;
        let uuu = uu * u;
        let tt = clamped * clamped;
        let ttt = tt * clamped;
        let x = uuu * self.p0.x
            + 3.0 * uu * clamped * self.p1.x
            + 3.0 * u * tt * self.p2.x
            + ttt * self.p3.x;
        let y = uuu * self.p0.y
            + 3.0 * uu * clamped * self.p1.y
            + 3.0 * u * tt * self.p2.y
            + ttt * self.p3.y;
        Point2D::new(x, y)
    }

    pub fn tangent(self, t: f64) -> Point2D {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let dx = 3.0 * u * u * (self.p1.x - self.p0.x)
            + 6.0 * u * clamped * (self.p2.x - self.p1.x)
            + 3.0 * clamped * clamped * (self.p3.x - self.p2.x);
        let dy = 3.0 * u * u * (self.p1.y - self.p0.y)
            + 6.0 * u * clamped * (self.p2.y - self.p1.y)
            + 3.0 * clamped * clamped * (self.p3.y - self.p2.y);
        Point2D::new(dx, dy)
    }

    pub fn normal_towards(self, t: f64, placement: CurvePlacement) -> Point2D {
        let tan = self.tangent(t);
        let len = (tan.x * tan.x + tan.y * tan.y).sqrt();
        if len <= 1e-9 {
            return Point2D::new(0.0, placement.sign());
        }
        let nx = -tan.y / len;
        let ny = tan.x / len;
        if ny * placement.sign() >= 0.0 {
            Point2D::new(nx, ny)
        } else {
            Point2D::new(-nx, -ny)
        }
    }

    pub fn bounding_box(self, samples: usize) -> Aabb {
        let steps = samples.max(4);
        let mut min_x = self.p0.x;
        let mut max_x = self.p0.x;
        let mut min_y = self.p0.y;
        let mut max_y = self.p0.y;
        for idx in 1..=steps {
            let t = (idx as f64) / (steps as f64);
            let pt = self.evaluate(t);
            if pt.x < min_x {
                min_x = pt.x;
            }
            if pt.x > max_x {
                max_x = pt.x;
            }
            if pt.y < min_y {
                min_y = pt.y;
            }
            if pt.y > max_y {
                max_y = pt.y;
            }
        }
        Aabb {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThicknessProfile {
    pub tip_thickness_sp: f64,
    pub mid_thickness_sp: f64,
    pub shoulder_ratio: f64,
}

impl ThicknessProfile {
    pub fn default_for(kind: CurveKind) -> Self {
        match kind {
            CurveKind::Slur => Self {
                tip_thickness_sp: 0.08,
                mid_thickness_sp: 0.24,
                shoulder_ratio: 0.28,
            },
            CurveKind::Tie => Self {
                tip_thickness_sp: 0.09,
                mid_thickness_sp: 0.22,
                shoulder_ratio: 0.30,
            },
        }
    }

    pub fn validate(self) -> Result<(), SlurTieSpecError> {
        if !self.tip_thickness_sp.is_finite()
            || !self.mid_thickness_sp.is_finite()
            || !self.shoulder_ratio.is_finite()
        {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: "线宽轮廓参数",
            });
        }
        if self.tip_thickness_sp <= 0.0 || self.mid_thickness_sp < self.tip_thickness_sp {
            return Err(SlurTieSpecError::InvalidConfig {
                detail: "端点厚度必须为正且中段厚度不得小于端点厚度",
            });
        }
        if self.shoulder_ratio <= 0.05 || self.shoulder_ratio >= 0.48 {
            return Err(SlurTieSpecError::InvalidConfig {
                detail: "肩部控制点比例必须位于 0.05 与 0.48 之间",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveContour {
    pub centerline: CubicBezier,
    pub outer_curve: CubicBezier,
    pub inner_curve: CubicBezier,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndpointAnchor {
    pub position: Point2D,
    pub stem_direction: StemDirection,
    pub staff_line_offset: f64,
    pub pitch_step: i32,
    pub system_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreObstacle {
    pub id: u32,
    pub kind: ObstacleKind,
    pub bounds: Aabb,
    pub system_index: usize,
    pub extra_clearance_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBreakBounds {
    pub system_index: usize,
    pub content_start_x: f64,
    pub content_end_x: f64,
    pub continuation_left_x: f64,
    pub baseline_y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurTieLayoutConfig {
    pub thickness: ThicknessProfile,
    pub base_clearance_sp: f64,
    pub min_arch_height_sp: f64,
    pub max_arch_height_sp: f64,
    pub lift_step_sp: f64,
    pub max_lift_sp: f64,
    pub max_iterations: usize,
    pub sample_count: usize,
    pub endpoint_lift_ratio: f64,
    pub system_break_hang_sp: f64,
}

impl SlurTieLayoutConfig {
    pub fn default_for(kind: CurveKind) -> Self {
        match kind {
            CurveKind::Slur => Self {
                thickness: ThicknessProfile::default_for(CurveKind::Slur),
                base_clearance_sp: 0.25,
                min_arch_height_sp: 0.85,
                max_arch_height_sp: 3.40,
                lift_step_sp: 0.35,
                max_lift_sp: 4.20,
                max_iterations: 16,
                sample_count: 32,
                endpoint_lift_ratio: 0.25,
                system_break_hang_sp: 0.75,
            },
            CurveKind::Tie => Self {
                thickness: ThicknessProfile::default_for(CurveKind::Tie),
                base_clearance_sp: 0.18,
                min_arch_height_sp: 0.55,
                max_arch_height_sp: 1.85,
                lift_step_sp: 0.25,
                max_lift_sp: 2.20,
                max_iterations: 12,
                sample_count: 24,
                endpoint_lift_ratio: 0.15,
                system_break_hang_sp: 0.65,
            },
        }
    }

    pub fn validate(self) -> Result<(), SlurTieSpecError> {
        self.thickness.validate()?;
        let scalars = [
            self.base_clearance_sp,
            self.min_arch_height_sp,
            self.max_arch_height_sp,
            self.lift_step_sp,
            self.max_lift_sp,
            self.endpoint_lift_ratio,
            self.system_break_hang_sp,
        ];
        if scalars.iter().any(|v| !v.is_finite()) {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: "排版配置参数",
            });
        }
        if self.base_clearance_sp < 0.0
            || self.min_arch_height_sp <= 0.0
            || self.max_arch_height_sp < self.min_arch_height_sp
        {
            return Err(SlurTieSpecError::InvalidConfig {
                detail: "弧高范围与基础安全间隙参数非法",
            });
        }
        if self.lift_step_sp <= 0.0 || self.max_lift_sp < 0.0 || self.sample_count < 8 {
            return Err(SlurTieSpecError::InvalidConfig {
                detail: "避障抬升步长、最大抬升量或采样数非法",
            });
        }
        if self.endpoint_lift_ratio < 0.0
            || self.endpoint_lift_ratio > 0.6
            || self.system_break_hang_sp < 0.0
        {
            return Err(SlurTieSpecError::InvalidConfig {
                detail: "端点联动抬升比例或跨行悬伸长度非法",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieRequest {
    pub kind: CurveKind,
    pub start: EndpointAnchor,
    pub end: EndpointAnchor,
    pub voice_layer: VoiceLayer,
    pub placement_preference: PlacementPreference,
    pub obstacles: Vec<ScoreObstacle>,
    pub system_bounds: BTreeMap<usize, SystemBreakBounds>,
    pub config: SlurTieLayoutConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionSummary {
    pub colliding_ids: BTreeSet<u32>,
    pub kind_counts: BTreeMap<ObstacleKind, usize>,
    pub max_penetration_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AestheticScore {
    pub total_score: f64,
    pub flatness_score: f64,
    pub clearance_score: f64,
    pub symmetry_score: f64,
    pub slope_score: f64,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveSegmentLayout {
    pub system_index: usize,
    pub role: SegmentRole,
    pub placement: CurvePlacement,
    pub contour: CurveContour,
    pub bounds: Aabb,
    pub iterations_used: usize,
    pub total_lift_sp: f64,
    pub resolved: bool,
    pub residual_collisions: CollisionSummary,
    pub aesthetic: AestheticScore,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieLayoutResult {
    pub kind: CurveKind,
    pub placement: CurvePlacement,
    pub is_split_across_systems: bool,
    pub segments: Vec<CurveSegmentLayout>,
    pub overall_aesthetic_score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordTiePair {
    pub id: u32,
    pub start: EndpointAnchor,
    pub end: EndpointAnchor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordTieLayerItem {
    pub id: u32,
    pub pitch_step: i32,
    pub layer_rank: usize,
    pub placement: CurvePlacement,
    pub layout: SlurTieLayoutResult,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlurTieSpecError {
    NonFiniteCoordinate {
        field: &'static str,
    },
    InvalidHorizontalSpan {
        start_x: f64,
        end_x: f64,
    },
    InvalidSystemOrder {
        start_system: usize,
        end_system: usize,
    },
    MissingSystemBounds {
        system_index: usize,
    },
    InvalidSystemBounds {
        system_index: usize,
    },
    InvalidAabb {
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
    },
    InvalidConfig {
        detail: &'static str,
    },
    EmptyChordTieList,
    DuplicateChordTieId {
        id: u32,
    },
}

impl fmt::Display for SlurTieSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteCoordinate { field } => {
                write!(f, "字段「{}」包含非有限浮点数值", field)
            }
            Self::InvalidHorizontalSpan { start_x, end_x } => {
                write!(
                    f,
                    "同一谱表行内终点横坐标 {:.3} 必须严格大于起点横坐标 {:.3}",
                    end_x, start_x
                )
            }
            Self::InvalidSystemOrder {
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "终点谱表行索引 {} 小于起点谱表行索引 {}",
                    end_system, start_system
                )
            }
            Self::MissingSystemBounds { system_index } => {
                write!(f, "跨谱表行拆分缺少第 {} 行的边界配置", system_index)
            }
            Self::InvalidSystemBounds { system_index } => {
                write!(f, "第 {} 行的谱表边界配置非法", system_index)
            }
            Self::InvalidAabb {
                min_x,
                min_y,
                max_x,
                max_y,
            } => {
                write!(
                    f,
                    "包围盒范围非法：({:.3}, {:.3}) 至 ({:.3}, {:.3})",
                    min_x, min_y, max_x, max_y
                )
            }
            Self::InvalidConfig { detail } => {
                write!(f, "排版配置校验失败：{}", detail)
            }
            Self::EmptyChordTieList => {
                write!(f, "和弦延音线列表不能为空")
            }
            Self::DuplicateChordTieId { id } => {
                write!(f, "和弦延音线存在重复编号 {}", id)
            }
        }
    }
}

impl std::error::Error for SlurTieSpecError {}

pub fn resolve_curve_placement(
    kind: CurveKind,
    start: EndpointAnchor,
    end: EndpointAnchor,
    voice_layer: VoiceLayer,
    preference: PlacementPreference,
) -> CurvePlacement {
    match preference {
        PlacementPreference::ForceAbove => return CurvePlacement::Above,
        PlacementPreference::ForceBelow => return CurvePlacement::Below,
        PlacementPreference::Auto => {}
    }

    match voice_layer {
        VoiceLayer::Upper => return CurvePlacement::Above,
        VoiceLayer::Lower => return CurvePlacement::Below,
        VoiceLayer::Single | VoiceLayer::Inner => {}
    }

    match (start.stem_direction, end.stem_direction) {
        (StemDirection::Up, StemDirection::Up) => CurvePlacement::Below,
        (StemDirection::Down, StemDirection::Down) => CurvePlacement::Above,
        (StemDirection::Up, StemDirection::Down) | (StemDirection::Down, StemDirection::Up) => {
            CurvePlacement::Above
        }
        (StemDirection::Up, StemDirection::Stemless)
        | (StemDirection::Stemless, StemDirection::Up) => CurvePlacement::Below,
        (StemDirection::Down, StemDirection::Stemless)
        | (StemDirection::Stemless, StemDirection::Down) => CurvePlacement::Above,
        (StemDirection::Stemless, StemDirection::Stemless) => {
            let avg_staff = 0.5 * (start.staff_line_offset + end.staff_line_offset);
            match kind {
                CurveKind::Tie => {
                    if avg_staff >= 0.0 {
                        CurvePlacement::Above
                    } else {
                        CurvePlacement::Below
                    }
                }
                CurveKind::Slur => {
                    if avg_staff > 0.0 {
                        CurvePlacement::Above
                    } else {
                        CurvePlacement::Below
                    }
                }
            }
        }
    }
}

pub fn build_curve_contour(
    centerline: CubicBezier,
    placement: CurvePlacement,
    profile: ThicknessProfile,
) -> CurveContour {
    let half_tip = 0.5 * profile.tip_thickness_sp;
    let half_mid = 0.5 * profile.mid_thickness_sp;
    let n0 = centerline.normal_towards(0.0, placement);
    let n1 = centerline.normal_towards(0.33, placement);
    let n2 = centerline.normal_towards(0.67, placement);
    let n3 = centerline.normal_towards(1.0, placement);

    let outer_curve = CubicBezier {
        p0: Point2D::new(
            centerline.p0.x + n0.x * half_tip,
            centerline.p0.y + n0.y * half_tip,
        ),
        p1: Point2D::new(
            centerline.p1.x + n1.x * half_mid,
            centerline.p1.y + n1.y * half_mid,
        ),
        p2: Point2D::new(
            centerline.p2.x + n2.x * half_mid,
            centerline.p2.y + n2.y * half_mid,
        ),
        p3: Point2D::new(
            centerline.p3.x + n3.x * half_tip,
            centerline.p3.y + n3.y * half_tip,
        ),
    };

    let inner_curve = CubicBezier {
        p0: Point2D::new(
            centerline.p0.x - n0.x * half_tip,
            centerline.p0.y - n0.y * half_tip,
        ),
        p1: Point2D::new(
            centerline.p1.x - n1.x * half_mid,
            centerline.p1.y - n1.y * half_mid,
        ),
        p2: Point2D::new(
            centerline.p2.x - n2.x * half_mid,
            centerline.p2.y - n2.y * half_mid,
        ),
        p3: Point2D::new(
            centerline.p3.x - n3.x * half_tip,
            centerline.p3.y - n3.y * half_tip,
        ),
    };

    CurveContour {
        centerline,
        outer_curve,
        inner_curve,
    }
}

pub fn detect_curve_collisions(
    contour: CurveContour,
    system_index: usize,
    placement: CurvePlacement,
    obstacles: &[ScoreObstacle],
    base_clearance_sp: f64,
    sample_count: usize,
) -> CollisionSummary {
    let steps = sample_count.max(8);
    let mut colliding_ids = BTreeSet::new();
    let mut kind_counts: BTreeMap<ObstacleKind, usize> = BTreeMap::new();
    let mut max_penetration_sp = 0.0_f64;

    let curve_box = contour.outer_curve.bounding_box(steps);
    let inner_box = contour.inner_curve.bounding_box(steps);
    let union_box = Aabb {
        min_x: curve_box.min_x.min(inner_box.min_x),
        min_y: curve_box.min_y.min(inner_box.min_y),
        max_x: curve_box.max_x.max(inner_box.max_x),
        max_y: curve_box.max_y.max(inner_box.max_y),
    };

    for obstacle in obstacles {
        if obstacle.system_index != system_index {
            continue;
        }
        let margin = base_clearance_sp + obstacle.extra_clearance_sp.max(0.0);
        let inflated = obstacle.bounds.expanded(margin);
        if !union_box.intersects(inflated) {
            continue;
        }

        let mut hit = false;
        for idx in 0..=steps {
            let t = (idx as f64) / (steps as f64);
            let pts = [
                contour.centerline.evaluate(t),
                contour.outer_curve.evaluate(t),
                contour.inner_curve.evaluate(t),
            ];
            for pt in pts {
                if inflated.contains_point(pt) {
                    hit = true;
                    let penetration = match placement {
                        CurvePlacement::Above => (inflated.max_y - pt.y).max(0.0),
                        CurvePlacement::Below => (pt.y - inflated.min_y).max(0.0),
                    };
                    if penetration > max_penetration_sp {
                        max_penetration_sp = penetration;
                    }
                }
            }
        }

        if hit && colliding_ids.insert(obstacle.id) {
            let count = kind_counts.entry(obstacle.kind).or_insert(0);
            *count += 1;
        }
    }

    CollisionSummary {
        colliding_ids,
        kind_counts,
        max_penetration_sp,
    }
}

pub fn layout_slur_or_tie(
    request: &SlurTieRequest,
) -> Result<SlurTieLayoutResult, SlurTieSpecError> {
    validate_request(request)?;

    let placement = resolve_curve_placement(
        request.kind,
        request.start,
        request.end,
        request.voice_layer,
        request.placement_preference,
    );

    let is_split = request.end.system_index > request.start.system_index;
    let mut segments = Vec::new();

    if !is_split {
        let seg = layout_single_segment(
            request.kind,
            request.start.system_index,
            SegmentRole::SingleSpan,
            request.start.position,
            request.end.position,
            placement,
            &request.obstacles,
            request.config,
            0.0,
        );
        segments.push(seg);
    } else {
        for sys in request.start.system_index..=request.end.system_index {
            let bounds = match request.system_bounds.get(&sys) {
                Some(b) => *b,
                None => {
                    return Err(SlurTieSpecError::MissingSystemBounds { system_index: sys });
                }
            };
            validate_system_bounds(bounds)?;

            let (role, seg_start, seg_end) = if sys == request.start.system_index {
                let end_x = (bounds.content_end_x + request.config.system_break_hang_sp)
                    .max(request.start.position.x + 0.5);
                let end_y = request.start.position.y + 0.15 * placement.sign();
                (
                    SegmentRole::LeadingOpen,
                    request.start.position,
                    Point2D::new(end_x, end_y),
                )
            } else if sys == request.end.system_index {
                let start_x = bounds.continuation_left_x.min(request.end.position.x - 0.5);
                let start_y = request.end.position.y + 0.15 * placement.sign();
                (
                    SegmentRole::TrailingOpen,
                    Point2D::new(start_x, start_y),
                    request.end.position,
                )
            } else {
                let start_x = bounds.continuation_left_x;
                let end_x = bounds.content_end_x + request.config.system_break_hang_sp;
                let y = bounds.baseline_y + 0.35 * placement.sign();
                (
                    SegmentRole::MiddleSpan,
                    Point2D::new(start_x, y),
                    Point2D::new(end_x, y),
                )
            };

            let seg = layout_single_segment(
                request.kind,
                sys,
                role,
                seg_start,
                seg_end,
                placement,
                &request.obstacles,
                request.config,
                0.0,
            );
            segments.push(seg);
        }
    }

    let sum: f64 = segments.iter().map(|s| s.aesthetic.total_score).sum();
    let overall_aesthetic_score = if segments.is_empty() {
        0.0
    } else {
        sum / (segments.len() as f64)
    };

    Ok(SlurTieLayoutResult {
        kind: request.kind,
        placement,
        is_split_across_systems: is_split,
        segments,
        overall_aesthetic_score,
    })
}

pub fn layout_chord_ties(
    pairs: &[ChordTiePair],
    obstacles: &[ScoreObstacle],
    system_bounds: &BTreeMap<usize, SystemBreakBounds>,
    config: SlurTieLayoutConfig,
) -> Result<Vec<ChordTieLayerItem>, SlurTieSpecError> {
    if pairs.is_empty() {
        return Err(SlurTieSpecError::EmptyChordTieList);
    }
    config.validate()?;

    let mut seen_ids = BTreeSet::new();
    for pair in pairs {
        if !seen_ids.insert(pair.id) {
            return Err(SlurTieSpecError::DuplicateChordTieId { id: pair.id });
        }
        validate_anchor(pair.start, "和弦延音线起点")?;
        validate_anchor(pair.end, "和弦延音线终点")?;
        validate_span_order(pair.start, pair.end)?;
    }
    for obs in obstacles {
        obs.bounds.validate()?;
    }

    let mut sorted: Vec<ChordTiePair> = pairs.to_vec();
    sorted.sort_by(|a, b| {
        a.start
            .pitch_step
            .cmp(&b.start.pitch_step)
            .then_with(|| a.id.cmp(&b.id))
    });

    let total = sorted.len();
    let mid_index = total / 2;
    let mut results = Vec::with_capacity(total);

    for (rank, pair) in sorted.iter().enumerate() {
        let placement = if total == 1 {
            resolve_curve_placement(
                CurveKind::Tie,
                pair.start,
                pair.end,
                VoiceLayer::Single,
                PlacementPreference::Auto,
            )
        } else if rank >= mid_index {
            CurvePlacement::Above
        } else {
            CurvePlacement::Below
        };

        let dist_from_center = if rank >= mid_index {
            (rank - mid_index) as f64
        } else {
            (mid_index - 1 - rank) as f64
        };
        let stagger_arch = dist_from_center * 0.22;

        let mut adjusted_start = pair.start;
        let mut adjusted_end = pair.end;
        let y_offset = (0.12 + dist_from_center * 0.08) * placement.sign();
        adjusted_start.position.y += y_offset;
        adjusted_end.position.y += y_offset;

        let mut seg_config = config;
        seg_config.min_arch_height_sp += stagger_arch;
        seg_config.max_arch_height_sp += stagger_arch;

        let req = SlurTieRequest {
            kind: CurveKind::Tie,
            start: adjusted_start,
            end: adjusted_end,
            voice_layer: VoiceLayer::Single,
            placement_preference: match placement {
                CurvePlacement::Above => PlacementPreference::ForceAbove,
                CurvePlacement::Below => PlacementPreference::ForceBelow,
            },
            obstacles: obstacles.to_vec(),
            system_bounds: system_bounds.clone(),
            config: seg_config,
        };

        let layout = layout_slur_or_tie(&req)?;
        results.push(ChordTieLayerItem {
            id: pair.id,
            pitch_step: pair.start.pitch_step,
            layer_rank: rank,
            placement,
            layout,
        });
    }

    Ok(results)
}

fn validate_request(request: &SlurTieRequest) -> Result<(), SlurTieSpecError> {
    request.config.validate()?;
    validate_anchor(request.start, "起点锚点")?;
    validate_anchor(request.end, "终点锚点")?;
    validate_span_order(request.start, request.end)?;

    for obstacle in &request.obstacles {
        obstacle.bounds.validate()?;
        if !obstacle.extra_clearance_sp.is_finite() || obstacle.extra_clearance_sp < 0.0 {
            return Err(SlurTieSpecError::InvalidConfig {
                detail: "障碍物附加安全间隙必须为非负有限值",
            });
        }
    }
    Ok(())
}

fn validate_anchor(anchor: EndpointAnchor, field: &'static str) -> Result<(), SlurTieSpecError> {
    if !anchor.position.is_finite() || !anchor.staff_line_offset.is_finite() {
        return Err(SlurTieSpecError::NonFiniteCoordinate { field });
    }
    Ok(())
}

fn validate_span_order(start: EndpointAnchor, end: EndpointAnchor) -> Result<(), SlurTieSpecError> {
    if end.system_index < start.system_index {
        return Err(SlurTieSpecError::InvalidSystemOrder {
            start_system: start.system_index,
            end_system: end.system_index,
        });
    }
    if end.system_index == start.system_index && end.position.x <= start.position.x {
        return Err(SlurTieSpecError::InvalidHorizontalSpan {
            start_x: start.position.x,
            end_x: end.position.x,
        });
    }
    Ok(())
}

fn validate_system_bounds(bounds: SystemBreakBounds) -> Result<(), SlurTieSpecError> {
    if !bounds.content_start_x.is_finite()
        || !bounds.content_end_x.is_finite()
        || !bounds.continuation_left_x.is_finite()
        || !bounds.baseline_y.is_finite()
    {
        return Err(SlurTieSpecError::NonFiniteCoordinate {
            field: "谱表行边界坐标",
        });
    }
    if bounds.content_end_x <= bounds.content_start_x
        || bounds.content_end_x <= bounds.continuation_left_x
    {
        return Err(SlurTieSpecError::InvalidSystemBounds {
            system_index: bounds.system_index,
        });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn layout_single_segment(
    kind: CurveKind,
    system_index: usize,
    role: SegmentRole,
    start: Point2D,
    end: Point2D,
    placement: CurvePlacement,
    obstacles: &[ScoreObstacle],
    config: SlurTieLayoutConfig,
    extra_arch_sp: f64,
) -> CurveSegmentLayout {
    let span = (end.x - start.x).max(0.25);
    let base_ratio = match kind {
        CurveKind::Slur => 0.16,
        CurveKind::Tie => 0.14,
    };
    let initial_arch = (span * base_ratio + extra_arch_sp)
        .clamp(config.min_arch_height_sp, config.max_arch_height_sp);
    let dir = placement.sign();
    let ratio = config.thickness.shoulder_ratio;

    let mut p0 = start;
    let mut p3 = end;
    let mut p1 = Point2D::new(
        start.x + span * ratio,
        start.y + (end.y - start.y) * ratio + initial_arch * dir,
    );
    let mut p2 = Point2D::new(
        start.x + span * (1.0 - ratio),
        start.y + (end.y - start.y) * (1.0 - ratio) + initial_arch * dir,
    );

    let mut contour =
        build_curve_contour(CubicBezier { p0, p1, p2, p3 }, placement, config.thickness);
    let mut collisions = detect_curve_collisions(
        contour,
        system_index,
        placement,
        obstacles,
        config.base_clearance_sp,
        config.sample_count,
    );

    let mut iterations_used = 0usize;
    let mut total_lift_sp = 0.0_f64;

    while !collisions.colliding_ids.is_empty()
        && iterations_used < config.max_iterations
        && total_lift_sp + 1e-6 < config.max_lift_sp
    {
        let desired_step =
            (collisions.max_penetration_sp + config.lift_step_sp).max(config.lift_step_sp);
        let remaining_budget = (config.max_lift_sp - total_lift_sp).max(0.0);
        let applied = desired_step.min(remaining_budget);
        if applied <= 1e-6 {
            break;
        }

        let endpoint_shift = applied * config.endpoint_lift_ratio * dir;
        let control_shift = applied * dir;
        p0.y += endpoint_shift;
        p3.y += endpoint_shift;
        p1.y += control_shift;
        p2.y += control_shift;

        total_lift_sp += applied;
        iterations_used += 1;

        contour = build_curve_contour(CubicBezier { p0, p1, p2, p3 }, placement, config.thickness);
        collisions = detect_curve_collisions(
            contour,
            system_index,
            placement,
            obstacles,
            config.base_clearance_sp,
            config.sample_count,
        );
    }

    let resolved = collisions.colliding_ids.is_empty();
    let bounds = contour.outer_curve.bounding_box(config.sample_count);
    let aesthetic = evaluate_aesthetic(contour.centerline, &collisions, total_lift_sp, placement);

    CurveSegmentLayout {
        system_index,
        role,
        placement,
        contour,
        bounds,
        iterations_used,
        total_lift_sp,
        resolved,
        residual_collisions: collisions,
        aesthetic,
    }
}

fn evaluate_aesthetic(
    curve: CubicBezier,
    collisions: &CollisionSummary,
    total_lift_sp: f64,
    placement: CurvePlacement,
) -> AestheticScore {
    let span = (curve.p3.x - curve.p0.x).abs().max(0.25);
    let chord_mid_y = 0.5 * (curve.p0.y + curve.p3.y);
    let apex = curve.evaluate(0.5);
    let arch_height = ((apex.y - chord_mid_y) * placement.sign()).max(0.0);
    let height_ratio = arch_height / span;

    let mut diagnostics = Vec::new();

    let flatness_score = if (0.08..=0.32).contains(&height_ratio) {
        100.0
    } else if height_ratio < 0.08 {
        diagnostics.push("弧线偏扁平，视觉曲率不足".to_string());
        (100.0 - (0.08 - height_ratio) * 500.0).clamp(20.0, 100.0)
    } else {
        diagnostics.push("弧线拱起偏高，建议适度压平曲率".to_string());
        (100.0 - (height_ratio - 0.32) * 140.0).clamp(15.0, 100.0)
    };

    let clearance_score = if collisions.colliding_ids.is_empty() {
        (100.0 - total_lift_sp * 4.5).clamp(60.0, 100.0)
    } else {
        diagnostics.push(format!(
            "仍存在 {} 处未消除碰撞，最大穿透 {:.2} 谱线间距",
            collisions.colliding_ids.len(),
            collisions.max_penetration_sp
        ));
        (45.0
            - (collisions.colliding_ids.len() as f64) * 12.0
            - collisions.max_penetration_sp * 20.0)
            .clamp(0.0, 45.0)
    };

    let left_len = curve.p0.distance_to(curve.p1);
    let right_len = curve.p2.distance_to(curve.p3);
    let denom = left_len.max(right_len).max(1e-6);
    let asymmetry = (left_len - right_len).abs() / denom;
    let symmetry_score = (100.0 - asymmetry * 120.0).clamp(20.0, 100.0);
    if asymmetry > 0.25 {
        diagnostics.push("左右控制臂长度差异偏大，曲线对称性下降".to_string());
    }

    let slope = (curve.p3.y - curve.p0.y).abs() / span;
    let slope_score = if slope <= 0.45 {
        100.0
    } else {
        diagnostics.push("起止端点斜率偏陡，可能影响连贯可读性".to_string());
        (100.0 - (slope - 0.45) * 90.0).clamp(20.0, 100.0)
    };

    if diagnostics.is_empty() {
        diagnostics.push("弧线避障与比例均衡，符合出版级乐谱排版标准".to_string());
    }

    let total_score =
        0.35 * clearance_score + 0.25 * flatness_score + 0.20 * symmetry_score + 0.20 * slope_score;

    AestheticScore {
        total_score,
        flatness_score,
        clearance_score,
        symmetry_score,
        slope_score,
        diagnostics,
    }
}
