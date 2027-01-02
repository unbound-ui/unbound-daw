use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSp {
    pub x: f64,
    pub y: f64,
}

impl PointSp {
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

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }

    pub fn offset(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl RectSp {
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Result<Self, SlurTieLayoutError> {
        let rect = Self {
            min_x,
            min_y,
            max_x,
            max_y,
        };
        rect.validate()?;
        Ok(rect)
    }

    pub fn from_point(point: PointSp) -> Self {
        Self {
            min_x: point.x,
            min_y: point.y,
            max_x: point.x,
            max_y: point.y,
        }
    }

    pub fn validate(self) -> Result<(), SlurTieLayoutError> {
        if !self.min_x.is_finite()
            || !self.min_y.is_finite()
            || !self.max_x.is_finite()
            || !self.max_y.is_finite()
        {
            return Err(SlurTieLayoutError::NonFiniteGeometry {
                context: "包围盒坐标".to_string(),
            });
        }
        if self.min_x > self.max_x || self.min_y > self.max_y {
            return Err(SlurTieLayoutError::InvalidBoundingBox);
        }
        Ok(())
    }

    pub fn width(self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn center(self) -> PointSp {
        PointSp::new(
            (self.min_x + self.max_x) * 0.5,
            (self.min_y + self.max_y) * 0.5,
        )
    }

    pub fn include_point(&mut self, point: PointSp) {
        if point.x < self.min_x {
            self.min_x = point.x;
        }
        if point.y < self.min_y {
            self.min_y = point.y;
        }
        if point.x > self.max_x {
            self.max_x = point.x;
        }
        if point.y > self.max_y {
            self.max_y = point.y;
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    pub fn inflate(self, margin: f64) -> Self {
        Self {
            min_x: self.min_x - margin,
            min_y: self.min_y - margin,
            max_x: self.max_x + margin,
            max_y: self.max_y + margin,
        }
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub fn overlap_area(self, other: Self) -> f64 {
        let ox = (self.max_x.min(other.max_x) - self.min_x.max(other.min_x)).max(0.0);
        let oy = (self.max_y.min(other.max_y) - self.min_y.max(other.min_y)).max(0.0);
        ox * oy
    }

    pub fn signed_distance_to_point(self, point: PointSp) -> f64 {
        let dx_out = (self.min_x - point.x).max(0.0).max(point.x - self.max_x);
        let dy_out = (self.min_y - point.y).max(0.0).max(point.y - self.max_y);
        if dx_out > 0.0 || dy_out > 0.0 {
            return (dx_out * dx_out + dy_out * dy_out).sqrt();
        }
        let dx_in = (point.x - self.min_x).min(self.max_x - point.x);
        let dy_in = (point.y - self.min_y).min(self.max_y - point.y);
        -dx_in.min(dy_in)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSp {
    pub p0: PointSp,
    pub p1: PointSp,
    pub p2: PointSp,
    pub p3: PointSp,
}

impl CubicBezierSp {
    pub fn new(
        p0: PointSp,
        p1: PointSp,
        p2: PointSp,
        p3: PointSp,
    ) -> Result<Self, SlurTieLayoutError> {
        let curve = Self { p0, p1, p2, p3 };
        if !curve.is_finite() {
            return Err(SlurTieLayoutError::NonFiniteGeometry {
                context: "三次贝塞尔控制点".to_string(),
            });
        }
        Ok(curve)
    }

    pub fn is_finite(self) -> bool {
        self.p0.is_finite() && self.p1.is_finite() && self.p2.is_finite() && self.p3.is_finite()
    }

    pub fn eval(self, t: f64) -> PointSp {
        let u = 1.0 - t;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = t * t;
        let t3 = t2 * t;
        PointSp::new(
            u3 * self.p0.x + 3.0 * u2 * t * self.p1.x + 3.0 * u * t2 * self.p2.x + t3 * self.p3.x,
            u3 * self.p0.y + 3.0 * u2 * t * self.p1.y + 3.0 * u * t2 * self.p2.y + t3 * self.p3.y,
        )
    }

    pub fn tangent(self, t: f64) -> PointSp {
        let u = 1.0 - t;
        PointSp::new(
            3.0 * u * u * (self.p1.x - self.p0.x)
                + 6.0 * u * t * (self.p2.x - self.p1.x)
                + 3.0 * t * t * (self.p3.x - self.p2.x),
            3.0 * u * u * (self.p1.y - self.p0.y)
                + 6.0 * u * t * (self.p2.y - self.p1.y)
                + 3.0 * t * t * (self.p3.y - self.p2.y),
        )
    }

    pub fn second_derivative(self, t: f64) -> PointSp {
        let u = 1.0 - t;
        PointSp::new(
            6.0 * u * (self.p2.x - 2.0 * self.p1.x + self.p0.x)
                + 6.0 * t * (self.p3.x - 2.0 * self.p2.x + self.p1.x),
            6.0 * u * (self.p2.y - 2.0 * self.p1.y + self.p0.y)
                + 6.0 * t * (self.p3.y - 2.0 * self.p2.y + self.p1.y),
        )
    }

    pub fn split(self, t: f64) -> (Self, Self) {
        let a = self.p0.lerp(self.p1, t);
        let b = self.p1.lerp(self.p2, t);
        let c = self.p2.lerp(self.p3, t);
        let d = a.lerp(b, t);
        let e = b.lerp(c, t);
        let f = d.lerp(e, t);
        (
            Self {
                p0: self.p0,
                p1: a,
                p2: d,
                p3: f,
            },
            Self {
                p0: f,
                p1: e,
                p2: c,
                p3: self.p3,
            },
        )
    }

    pub fn sample_points(self, segments: usize) -> Vec<PointSp> {
        let count = segments.max(1);
        let mut points = Vec::with_capacity(count + 1);
        for index in 0..=count {
            let t = index as f64 / count as f64;
            points.push(self.eval(t));
        }
        points
    }

    pub fn approx_length(self, segments: usize) -> f64 {
        let pts = self.sample_points(segments);
        let mut total = 0.0;
        for pair in pts.windows(2) {
            total += pair[0].distance_to(pair[1]);
        }
        total
    }

    pub fn bounding_box(self, segments: usize) -> RectSp {
        let pts = self.sample_points(segments);
        let mut rect = RectSp::from_point(self.p0);
        for point in pts {
            rect.include_point(point);
        }
        rect
    }

    pub fn control_box(self) -> RectSp {
        let mut rect = RectSp::from_point(self.p0);
        rect.include_point(self.p1);
        rect.include_point(self.p2);
        rect.include_point(self.p3);
        rect
    }

    pub fn lift_control_points(self, signed_delta_y: f64) -> Self {
        Self {
            p0: self.p0,
            p1: self.p1.offset(0.0, signed_delta_y),
            p2: self.p2.offset(0.0, signed_delta_y),
            p3: self.p3,
        }
    }

    pub fn shift_vertical(self, signed_delta_y: f64) -> Self {
        Self {
            p0: self.p0.offset(0.0, signed_delta_y),
            p1: self.p1.offset(0.0, signed_delta_y),
            p2: self.p2.offset(0.0, signed_delta_y),
            p3: self.p3.offset(0.0, signed_delta_y),
        }
    }

    pub fn half_thickness_at(t: f64, tip_thickness_sp: f64, mid_thickness_sp: f64) -> f64 {
        let weight = 4.0 * t * (1.0 - t);
        let thickness = tip_thickness_sp + (mid_thickness_sp - tip_thickness_sp) * weight;
        (thickness * 0.5).max(0.0)
    }

    pub fn envelope_box(
        self,
        segments: usize,
        tip_thickness_sp: f64,
        mid_thickness_sp: f64,
    ) -> RectSp {
        let margin = mid_thickness_sp.max(tip_thickness_sp) * 0.5;
        self.bounding_box(segments).inflate(margin)
    }

    pub fn to_svg_path_d(self) -> String {
        format!(
            "M {:.3} {:.3} C {:.3} {:.3}, {:.3} {:.3}, {:.3} {:.3}",
            self.p0.x, self.p0.y, self.p1.x, self.p1.y, self.p2.x, self.p2.y, self.p3.x, self.p3.y
        )
    }

    pub fn to_pdf_cubic_commands(self) -> String {
        format!(
            "{:.3} {:.3} m {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c",
            self.p0.x, self.p0.y, self.p1.x, self.p1.y, self.p2.x, self.p2.y, self.p3.x, self.p3.y
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Tie,
    Slur,
    PhrasingSlur,
    LetRingTie,
    GraceSlur,
}

impl CurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Tie => "延音线",
            Self::Slur => "连音线",
            Self::PhrasingSlur => "乐句连线",
            Self::LetRingTie => "余音延留线",
            Self::GraceSlur => "倚音连线",
        }
    }

    pub fn nesting_rank(self) -> u8 {
        match self {
            Self::GraceSlur => 0,
            Self::Tie => 1,
            Self::LetRingTie => 2,
            Self::Slur => 3,
            Self::PhrasingSlur => 4,
        }
    }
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

    pub fn flipped(self) -> Self {
        match self {
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Above => "上方",
            Self::Below => "下方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlacementPolicy {
    AutoOppositeStem,
    AutoMinimumCollision,
    ForceAbove,
    ForceBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SegmentRole {
    Single,
    FirstOpenRight,
    MiddleSpan,
    LastOpenLeft,
}

impl SegmentRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Single => "单行完整",
            Self::FirstOpenRight => "跨行首段（右开口）",
            Self::MiddleSpan => "跨行中段",
            Self::LastOpenLeft => "跨行尾段（左开口）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Beam,
    Accidental,
    Dot,
    LedgerLine,
    StaffLine,
    Articulation,
    Clef,
    TimeSignature,
    KeySignature,
    Barline,
    Lyric,
    ChordSymbol,
    OtherCurve,
}

impl ObstacleKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头",
            Self::Stem => "符杆",
            Self::Beam => "符杠",
            Self::Accidental => "临时变音记号",
            Self::Dot => "附点",
            Self::LedgerLine => "加线",
            Self::StaffLine => "五线谱线",
            Self::Articulation => "奏法记号",
            Self::Clef => "谱号",
            Self::TimeSignature => "拍号",
            Self::KeySignature => "调号",
            Self::Barline => "小节线",
            Self::Lyric => "歌词",
            Self::ChordSymbol => "和弦标记",
            Self::OtherCurve => "其他连线",
        }
    }

    pub fn default_weight(self) -> u32 {
        match self {
            Self::Accidental => 120,
            Self::Notehead => 110,
            Self::Dot => 100,
            Self::Beam => 95,
            Self::Stem => 85,
            Self::Articulation => 80,
            Self::Clef | Self::TimeSignature | Self::KeySignature => 90,
            Self::Lyric | Self::ChordSymbol => 85,
            Self::LedgerLine => 60,
            Self::OtherCurve => 75,
            Self::Barline => 40,
            Self::StaffLine => 25,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleSp {
    pub id: u64,
    pub kind: ObstacleKind,
    pub bounds: RectSp,
    pub priority: u32,
    pub system_index: u32,
    pub measure_index: u32,
    pub staff_index: u16,
    pub owner_note_id: Option<u64>,
}

impl ObstacleSp {
    pub fn validate(&self) -> Result<(), SlurTieLayoutError> {
        if self.id == 0 {
            return Err(SlurTieLayoutError::InvalidIdentifier {
                entity: "障碍物".to_string(),
            });
        }
        self.bounds.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveEndpointAnchor {
    pub system_index: u32,
    pub measure_index: u32,
    pub staff_index: u16,
    pub voice_index: u8,
    pub note_id: u64,
    pub x_sp: f64,
    pub y_sp: f64,
    pub notehead_radius_x_sp: f64,
    pub notehead_radius_y_sp: f64,
    pub stem_direction: StemDirection,
    pub has_dot: bool,
    pub dot_clearance_sp: f64,
    pub barline_x_sp: Option<f64>,
    pub post_clef_x_sp: Option<f64>,
}

impl CurveEndpointAnchor {
    pub fn validate(&self, role: &str) -> Result<(), SlurTieLayoutError> {
        if !self.x_sp.is_finite()
            || !self.y_sp.is_finite()
            || !self.notehead_radius_x_sp.is_finite()
            || !self.notehead_radius_y_sp.is_finite()
            || !self.dot_clearance_sp.is_finite()
        {
            return Err(SlurTieLayoutError::NonFiniteGeometry {
                context: format!("{}端点坐标", role),
            });
        }
        if self.notehead_radius_x_sp < 0.0 || self.notehead_radius_y_sp < 0.0 {
            return Err(SlurTieLayoutError::NegativeDimension {
                name: format!("{}端点符头半径", role),
            });
        }
        if self.dot_clearance_sp < 0.0 {
            return Err(SlurTieLayoutError::NegativeDimension {
                name: format!("{}端点附点避让距离", role),
            });
        }
        if let Some(bx) = self.barline_x_sp
            && !bx.is_finite()
        {
            return Err(SlurTieLayoutError::NonFiniteGeometry {
                context: format!("{}端点小节线坐标", role),
            });
        }
        if let Some(px) = self.post_clef_x_sp
            && !px.is_finite()
        {
            return Err(SlurTieLayoutError::NonFiniteGeometry {
                context: format!("{}端点谱号后起始坐标", role),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveRequest {
    pub id: u64,
    pub kind: CurveKind,
    pub placement_policy: PlacementPolicy,
    pub start: CurveEndpointAnchor,
    pub end: CurveEndpointAnchor,
    pub chord_layer: u8,
    pub cross_system_allowed: bool,
    pub preferred_arch_scale: f64,
    pub custom_min_height_sp: Option<f64>,
    pub custom_max_height_sp: Option<f64>,
}

impl CurveRequest {
    pub fn validate(&self) -> Result<(), SlurTieLayoutError> {
        if self.id == 0 {
            return Err(SlurTieLayoutError::InvalidIdentifier {
                entity: "连线请求".to_string(),
            });
        }
        self.start.validate("起点")?;
        self.end.validate("终点")?;
        if self.start.staff_index != self.end.staff_index {
            return Err(SlurTieLayoutError::CrossStaffUnsupported {
                curve_id: self.id,
                start_staff: self.start.staff_index,
                end_staff: self.end.staff_index,
            });
        }
        if self.end.system_index < self.start.system_index {
            return Err(SlurTieLayoutError::ReversedEndpoints { curve_id: self.id });
        }
        if self.end.system_index == self.start.system_index && self.end.x_sp <= self.start.x_sp {
            return Err(SlurTieLayoutError::ReversedEndpoints { curve_id: self.id });
        }
        if self.end.system_index > self.start.system_index && !self.cross_system_allowed {
            return Err(SlurTieLayoutError::CrossSystemDisallowed { curve_id: self.id });
        }
        if !self.preferred_arch_scale.is_finite() || self.preferred_arch_scale <= 0.0 {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "首选弧高缩放系数".to_string(),
                detail: "必须为大于零的有限浮点数".to_string(),
            });
        }
        if let (Some(min_h), Some(max_h)) = (self.custom_min_height_sp, self.custom_max_height_sp)
            && (!min_h.is_finite() || !max_h.is_finite() || min_h <= 0.0 || min_h > max_h)
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "自定义弧高范围".to_string(),
                detail: "必须满足 0 < 最小弧高 <= 最大弧高 且均为有限值".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieLayoutConfig {
    pub mm_per_staff_space: f64,
    pub endpoint_head_clearance_sp: f64,
    pub endpoint_dot_clearance_sp: f64,
    pub tie_base_height_sp: f64,
    pub tie_span_slope: f64,
    pub tie_min_height_sp: f64,
    pub tie_max_height_sp: f64,
    pub slur_base_height_sp: f64,
    pub slur_span_slope: f64,
    pub slur_min_height_sp: f64,
    pub slur_max_height_sp: f64,
    pub control_handle_ratio: f64,
    pub lift_step_sp: f64,
    pub max_lift_iterations: u8,
    pub min_obstacle_margin_sp: f64,
    pub sample_segments: usize,
    pub tip_thickness_sp: f64,
    pub mid_thickness_sp: f64,
    pub system_break_right_extend_sp: f64,
    pub system_break_left_reentry_sp: f64,
    pub allow_auto_flip_on_collision: bool,
    pub avoid_staff_lines: bool,
    pub nested_curve_gap_sp: f64,
    pub default_system_right_x_sp: f64,
    pub default_system_left_x_sp: f64,
}

impl Default for SlurTieLayoutConfig {
    fn default() -> Self {
        Self {
            mm_per_staff_space: 1.75,
            endpoint_head_clearance_sp: 0.35,
            endpoint_dot_clearance_sp: 0.25,
            tie_base_height_sp: 0.45,
            tie_span_slope: 0.08,
            tie_min_height_sp: 0.55,
            tie_max_height_sp: 1.80,
            slur_base_height_sp: 0.65,
            slur_span_slope: 0.10,
            slur_min_height_sp: 0.75,
            slur_max_height_sp: 3.60,
            control_handle_ratio: 0.28,
            lift_step_sp: 0.35,
            max_lift_iterations: 3,
            min_obstacle_margin_sp: 0.12,
            sample_segments: 24,
            tip_thickness_sp: 0.06,
            mid_thickness_sp: 0.18,
            system_break_right_extend_sp: 0.60,
            system_break_left_reentry_sp: 0.50,
            allow_auto_flip_on_collision: true,
            avoid_staff_lines: true,
            nested_curve_gap_sp: 0.35,
            default_system_right_x_sp: 96.0,
            default_system_left_x_sp: 8.0,
        }
    }
}

impl SlurTieLayoutConfig {
    pub fn validate(&self) -> Result<(), SlurTieLayoutError> {
        if !self.mm_per_staff_space.is_finite()
            || self.mm_per_staff_space < 0.8
            || self.mm_per_staff_space > 3.5
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "线距毫米换算系数".to_string(),
                detail: "必须在 0.8 至 3.5 mm/sp 范围内".to_string(),
            });
        }
        if !self.endpoint_head_clearance_sp.is_finite() || self.endpoint_head_clearance_sp < 0.0 {
            return Err(SlurTieLayoutError::NegativeDimension {
                name: "端点符头避让间距".to_string(),
            });
        }
        if !self.endpoint_dot_clearance_sp.is_finite() || self.endpoint_dot_clearance_sp < 0.0 {
            return Err(SlurTieLayoutError::NegativeDimension {
                name: "端点附点避让间距".to_string(),
            });
        }
        if !self.tie_min_height_sp.is_finite()
            || !self.tie_max_height_sp.is_finite()
            || self.tie_min_height_sp <= 0.0
            || self.tie_min_height_sp > self.tie_max_height_sp
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "延音线弧高上下限".to_string(),
                detail: "必须满足 0 < 最小弧高 <= 最大弧高".to_string(),
            });
        }
        if !self.slur_min_height_sp.is_finite()
            || !self.slur_max_height_sp.is_finite()
            || self.slur_min_height_sp <= 0.0
            || self.slur_min_height_sp > self.slur_max_height_sp
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "连音线弧高上下限".to_string(),
                detail: "必须满足 0 < 最小弧高 <= 最大弧高".to_string(),
            });
        }
        if !self.control_handle_ratio.is_finite()
            || self.control_handle_ratio < 0.1
            || self.control_handle_ratio > 0.48
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "控制柄水平比例".to_string(),
                detail: "必须在 0.10 至 0.48 范围内".to_string(),
            });
        }
        if !self.lift_step_sp.is_finite() || self.lift_step_sp <= 0.0 {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "迭代抬升步长".to_string(),
                detail: "必须大于零".to_string(),
            });
        }
        if self.sample_segments < 4 || self.sample_segments > 256 {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "贝塞尔采样分段数".to_string(),
                detail: "必须在 4 至 256 之间".to_string(),
            });
        }
        if !self.tip_thickness_sp.is_finite()
            || !self.mid_thickness_sp.is_finite()
            || self.tip_thickness_sp < 0.0
            || self.mid_thickness_sp < self.tip_thickness_sp
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "曲线线宽参数".to_string(),
                detail: "必须满足 0 <= 端点线宽 <= 中部线宽".to_string(),
            });
        }
        if !self.nested_curve_gap_sp.is_finite() || self.nested_curve_gap_sp < 0.0 {
            return Err(SlurTieLayoutError::NegativeDimension {
                name: "嵌套连线最小间距".to_string(),
            });
        }
        if !self.default_system_left_x_sp.is_finite()
            || !self.default_system_right_x_sp.is_finite()
            || self.default_system_right_x_sp <= self.default_system_left_x_sp
        {
            return Err(SlurTieLayoutError::InvalidConfigValue {
                name: "默认谱行左右边界".to_string(),
                detail: "右边界必须大于左边界".to_string(),
            });
        }
        Ok(())
    }

    pub fn sp_to_mm(&self, sp: f64) -> f64 {
        sp * self.mm_per_staff_space
    }

    pub fn dynamic_arch_height(&self, kind: CurveKind, span_x: f64, scale: f64) -> f64 {
        let clamped_span = span_x.max(0.0);
        let raw = match kind {
            CurveKind::Tie | CurveKind::LetRingTie => (self.tie_base_height_sp
                + self.tie_span_slope * clamped_span)
                .clamp(self.tie_min_height_sp, self.tie_max_height_sp),
            CurveKind::GraceSlur => (self.tie_base_height_sp + 0.06 * clamped_span)
                .clamp(self.tie_min_height_sp * 0.85, self.tie_max_height_sp * 0.9),
            CurveKind::Slur => (self.slur_base_height_sp + self.slur_span_slope * clamped_span)
                .clamp(self.slur_min_height_sp, self.slur_max_height_sp),
            CurveKind::PhrasingSlur => (self.slur_base_height_sp * 1.25
                + self.slur_span_slope * 1.15 * clamped_span)
                .clamp(
                    self.slur_min_height_sp * 1.1,
                    self.slur_max_height_sp * 1.35,
                ),
        };
        raw * scale
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionDetail {
    pub obstacle_id: u64,
    pub obstacle_kind: ObstacleKind,
    pub weighted_penalty: f64,
    pub penetration_sp: f64,
    pub min_clearance_sp: f64,
    pub sample_t: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedCurveSegment {
    pub curve_id: u64,
    pub segment_index: u32,
    pub role: SegmentRole,
    pub kind: CurveKind,
    pub system_index: u32,
    pub staff_index: u16,
    pub placement: CurvePlacement,
    pub flipped_from_initial: bool,
    pub lift_iterations_used: u8,
    pub total_lift_sp: f64,
    pub nested_shift_sp: f64,
    pub arch_height_sp: f64,
    pub bezier: CubicBezierSp,
    pub bounds: RectSp,
    pub approx_length_sp: f64,
    pub collisions: Vec<CollisionDetail>,
    pub total_collision_penalty: f64,
    pub max_penetration_sp: f64,
    pub start_note_id: Option<u64>,
    pub end_note_id: Option<u64>,
}

impl PlacedCurveSegment {
    pub fn is_collision_free(&self) -> bool {
        self.collisions.is_empty()
    }

    pub fn svg_path_d(&self) -> String {
        self.bezier.to_svg_path_d()
    }

    pub fn pdf_cubic_commands(&self) -> String {
        self.bezier.to_pdf_cubic_commands()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutAuditReport {
    pub total_requests: usize,
    pub total_segments: usize,
    pub cross_system_split_requests: usize,
    pub collision_free_segments: usize,
    pub flipped_segments: usize,
    pub lifted_segments: usize,
    pub nested_adjusted_segments: usize,
    pub max_lift_iterations_used: u8,
    pub max_penetration_sp: f64,
    pub compliance_score_bps: u32,
    pub checksum_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutSnapshot {
    pub segments: BTreeMap<(u64, u32), PlacedCurveSegment>,
    pub audit: LayoutAuditReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutSnapshotDiff {
    pub added_segments: BTreeSet<(u64, u32)>,
    pub removed_segments: BTreeSet<(u64, u32)>,
    pub modified_segments: BTreeSet<(u64, u32)>,
    pub placement_changed: usize,
    pub collision_delta: i64,
    pub score_delta_bps: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlurTieLayoutError {
    InvalidIdentifier {
        entity: String,
    },
    DuplicateIdentifier {
        entity: String,
        id: u64,
    },
    CurveNotFound {
        curve_id: u64,
    },
    ObstacleNotFound {
        obstacle_id: u64,
    },
    NonFiniteGeometry {
        context: String,
    },
    NegativeDimension {
        name: String,
    },
    InvalidBoundingBox,
    CrossStaffUnsupported {
        curve_id: u64,
        start_staff: u16,
        end_staff: u16,
    },
    ReversedEndpoints {
        curve_id: u64,
    },
    CrossSystemDisallowed {
        curve_id: u64,
    },
    InvalidConfigValue {
        name: String,
        detail: String,
    },
    EmptyLayoutRequestSet,
}

impl SlurTieLayoutError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidIdentifier { entity } => {
                format!("{}标识符无效：编号必须大于零。", entity)
            }
            Self::DuplicateIdentifier { entity, id } => {
                format!("{}标识符重复：编号 {} 已存在。", entity, id)
            }
            Self::CurveNotFound { curve_id } => {
                format!("未找到编号为 {} 的连线请求。", curve_id)
            }
            Self::ObstacleNotFound { obstacle_id } => {
                format!("未找到编号为 {} 的障碍物。", obstacle_id)
            }
            Self::NonFiniteGeometry { context } => {
                format!("{}包含非有限数值（NaN 或无穷大）。", context)
            }
            Self::NegativeDimension { name } => {
                format!("{}不能为负数。", name)
            }
            Self::InvalidBoundingBox => "包围盒边界无效：最小坐标不能大于最大坐标。".to_string(),
            Self::CrossStaffUnsupported {
                curve_id,
                start_staff,
                end_staff,
            } => {
                format!(
                    "连线请求 {} 不支持跨谱表连接（起始谱表 {}，结束谱表 {}）。",
                    curve_id, start_staff, end_staff
                )
            }
            Self::ReversedEndpoints { curve_id } => {
                format!(
                    "连线请求 {} 的端点顺序无效：终点必须位于起点之后。",
                    curve_id
                )
            }
            Self::CrossSystemDisallowed { curve_id } => {
                format!(
                    "连线请求 {} 跨越多个谱行，但当前请求未允许跨行切分。",
                    curve_id
                )
            }
            Self::InvalidConfigValue { name, detail } => {
                format!("布局配置项「{}」无效：{}。", name, detail)
            }
            Self::EmptyLayoutRequestSet => "当前没有可布局的连线请求。".to_string(),
        }
    }
}

impl fmt::Display for SlurTieLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

struct DraftSegment {
    curve_id: u64,
    segment_index: u32,
    role: SegmentRole,
    kind: CurveKind,
    system_index: u32,
    staff_index: u16,
    start_point: PointSp,
    end_point: PointSp,
    start_stem: StemDirection,
    end_stem: StemDirection,
    placement_policy: PlacementPolicy,
    preferred_arch_scale: f64,
    custom_min_height_sp: Option<f64>,
    custom_max_height_sp: Option<f64>,
    start_note_id: Option<u64>,
    end_note_id: Option<u64>,
    start_head_pad_sp: f64,
    end_head_pad_sp: f64,
    start_dot_pad_sp: f64,
    end_dot_pad_sp: f64,
}

#[derive(Debug, Clone)]
pub struct SlurTieLayoutEngine {
    config: SlurTieLayoutConfig,
    obstacles: BTreeMap<u64, ObstacleSp>,
    requests: BTreeMap<u64, CurveRequest>,
}

impl SlurTieLayoutEngine {
    pub fn new(config: SlurTieLayoutConfig) -> Result<Self, SlurTieLayoutError> {
        config.validate()?;
        Ok(Self {
            config,
            obstacles: BTreeMap::new(),
            requests: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &SlurTieLayoutConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: SlurTieLayoutConfig) -> Result<(), SlurTieLayoutError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn register_obstacle(&mut self, obstacle: ObstacleSp) -> Result<(), SlurTieLayoutError> {
        obstacle.validate()?;
        if self.obstacles.contains_key(&obstacle.id) {
            return Err(SlurTieLayoutError::DuplicateIdentifier {
                entity: "障碍物".to_string(),
                id: obstacle.id,
            });
        }
        self.obstacles.insert(obstacle.id, obstacle);
        Ok(())
    }

    pub fn upsert_obstacle(&mut self, obstacle: ObstacleSp) -> Result<(), SlurTieLayoutError> {
        obstacle.validate()?;
        self.obstacles.insert(obstacle.id, obstacle);
        Ok(())
    }

    pub fn remove_obstacle(&mut self, obstacle_id: u64) -> Result<ObstacleSp, SlurTieLayoutError> {
        self.obstacles
            .remove(&obstacle_id)
            .ok_or(SlurTieLayoutError::ObstacleNotFound { obstacle_id })
    }

    pub fn register_curve(&mut self, request: CurveRequest) -> Result<(), SlurTieLayoutError> {
        request.validate()?;
        if self.requests.contains_key(&request.id) {
            return Err(SlurTieLayoutError::DuplicateIdentifier {
                entity: "连线请求".to_string(),
                id: request.id,
            });
        }
        self.requests.insert(request.id, request);
        Ok(())
    }

    pub fn remove_curve(&mut self, curve_id: u64) -> Result<CurveRequest, SlurTieLayoutError> {
        self.requests
            .remove(&curve_id)
            .ok_or(SlurTieLayoutError::CurveNotFound { curve_id })
    }

    pub fn obstacle_count(&self) -> usize {
        self.obstacles.len()
    }

    pub fn curve_count(&self) -> usize {
        self.requests.len()
    }

    pub fn compute_layout(&self) -> Result<LayoutSnapshot, SlurTieLayoutError> {
        if self.requests.is_empty() {
            return Err(SlurTieLayoutError::EmptyLayoutRequestSet);
        }

        let mut segments = BTreeMap::new();
        let mut cross_system_split_requests = 0usize;

        for request in self.requests.values() {
            let drafts = self.split_request_into_drafts(request);
            if drafts.len() > 1 {
                cross_system_split_requests += 1;
            }
            for draft in drafts {
                let placed = self.solve_draft_segment(&draft)?;
                segments.insert((placed.curve_id, placed.segment_index), placed);
            }
        }

        let nested_adjusted_segments = self.resolve_nested_stacking(&mut segments);
        let audit = build_audit_report(
            self.requests.len(),
            cross_system_split_requests,
            nested_adjusted_segments,
            &segments,
        );

        Ok(LayoutSnapshot { segments, audit })
    }

    fn split_request_into_drafts(&self, request: &CurveRequest) -> Vec<DraftSegment> {
        let start_sys = request.start.system_index;
        let end_sys = request.end.system_index;
        let start_dot_pad = if request.start.has_dot {
            self.config
                .endpoint_dot_clearance_sp
                .max(request.start.dot_clearance_sp)
        } else {
            0.0
        };
        let end_dot_pad = if request.end.has_dot {
            self.config
                .endpoint_dot_clearance_sp
                .max(request.end.dot_clearance_sp)
        } else {
            0.0
        };

        if start_sys == end_sys {
            return vec![DraftSegment {
                curve_id: request.id,
                segment_index: 0,
                role: SegmentRole::Single,
                kind: request.kind,
                system_index: start_sys,
                staff_index: request.start.staff_index,
                start_point: PointSp::new(request.start.x_sp, request.start.y_sp),
                end_point: PointSp::new(request.end.x_sp, request.end.y_sp),
                start_stem: request.start.stem_direction,
                end_stem: request.end.stem_direction,
                placement_policy: request.placement_policy,
                preferred_arch_scale: request.preferred_arch_scale,
                custom_min_height_sp: request.custom_min_height_sp,
                custom_max_height_sp: request.custom_max_height_sp,
                start_note_id: Some(request.start.note_id),
                end_note_id: Some(request.end.note_id),
                start_head_pad_sp: self.config.endpoint_head_clearance_sp
                    + request.start.notehead_radius_y_sp * 0.5,
                end_head_pad_sp: self.config.endpoint_head_clearance_sp
                    + request.end.notehead_radius_y_sp * 0.5,
                start_dot_pad_sp: start_dot_pad,
                end_dot_pad_sp: end_dot_pad,
            }];
        }

        let mut drafts = Vec::new();
        let first_right_x = request
            .start
            .barline_x_sp
            .unwrap_or(self.config.default_system_right_x_sp)
            + self.config.system_break_right_extend_sp;
        let clamped_first_right_x = first_right_x.max(request.start.x_sp + 2.0);

        drafts.push(DraftSegment {
            curve_id: request.id,
            segment_index: 0,
            role: SegmentRole::FirstOpenRight,
            kind: request.kind,
            system_index: start_sys,
            staff_index: request.start.staff_index,
            start_point: PointSp::new(request.start.x_sp, request.start.y_sp),
            end_point: PointSp::new(clamped_first_right_x, request.start.y_sp),
            start_stem: request.start.stem_direction,
            end_stem: request.start.stem_direction,
            placement_policy: request.placement_policy,
            preferred_arch_scale: request.preferred_arch_scale,
            custom_min_height_sp: request.custom_min_height_sp,
            custom_max_height_sp: request.custom_max_height_sp,
            start_note_id: Some(request.start.note_id),
            end_note_id: None,
            start_head_pad_sp: self.config.endpoint_head_clearance_sp
                + request.start.notehead_radius_y_sp * 0.5,
            end_head_pad_sp: self.config.endpoint_head_clearance_sp * 0.5,
            start_dot_pad_sp: start_dot_pad,
            end_dot_pad_sp: 0.0,
        });

        let mut seg_idx = 1u32;
        if end_sys > start_sys + 1 {
            for mid_sys in (start_sys + 1)..end_sys {
                let mid_y = (request.start.y_sp + request.end.y_sp) * 0.5;
                drafts.push(DraftSegment {
                    curve_id: request.id,
                    segment_index: seg_idx,
                    role: SegmentRole::MiddleSpan,
                    kind: request.kind,
                    system_index: mid_sys,
                    staff_index: request.start.staff_index,
                    start_point: PointSp::new(
                        self.config.default_system_left_x_sp
                            - self.config.system_break_left_reentry_sp,
                        mid_y,
                    ),
                    end_point: PointSp::new(
                        self.config.default_system_right_x_sp
                            + self.config.system_break_right_extend_sp,
                        mid_y,
                    ),
                    start_stem: request.start.stem_direction,
                    end_stem: request.end.stem_direction,
                    placement_policy: request.placement_policy,
                    preferred_arch_scale: request.preferred_arch_scale,
                    custom_min_height_sp: request.custom_min_height_sp,
                    custom_max_height_sp: request.custom_max_height_sp,
                    start_note_id: None,
                    end_note_id: None,
                    start_head_pad_sp: self.config.endpoint_head_clearance_sp * 0.5,
                    end_head_pad_sp: self.config.endpoint_head_clearance_sp * 0.5,
                    start_dot_pad_sp: 0.0,
                    end_dot_pad_sp: 0.0,
                });
                seg_idx += 1;
            }
        }

        let last_left_x = request
            .end
            .post_clef_x_sp
            .unwrap_or(self.config.default_system_left_x_sp)
            - self.config.system_break_left_reentry_sp;
        let clamped_last_left_x = last_left_x.min(request.end.x_sp - 2.0);

        drafts.push(DraftSegment {
            curve_id: request.id,
            segment_index: seg_idx,
            role: SegmentRole::LastOpenLeft,
            kind: request.kind,
            system_index: end_sys,
            staff_index: request.end.staff_index,
            start_point: PointSp::new(clamped_last_left_x, request.end.y_sp),
            end_point: PointSp::new(request.end.x_sp, request.end.y_sp),
            start_stem: request.end.stem_direction,
            end_stem: request.end.stem_direction,
            placement_policy: request.placement_policy,
            preferred_arch_scale: request.preferred_arch_scale,
            custom_min_height_sp: request.custom_min_height_sp,
            custom_max_height_sp: request.custom_max_height_sp,
            start_note_id: None,
            end_note_id: Some(request.end.note_id),
            start_head_pad_sp: self.config.endpoint_head_clearance_sp * 0.5,
            end_head_pad_sp: self.config.endpoint_head_clearance_sp
                + request.end.notehead_radius_y_sp * 0.5,
            start_dot_pad_sp: 0.0,
            end_dot_pad_sp: end_dot_pad,
        });

        drafts
    }

    fn choose_initial_placement(&self, draft: &DraftSegment) -> CurvePlacement {
        match draft.placement_policy {
            PlacementPolicy::ForceAbove => CurvePlacement::Above,
            PlacementPolicy::ForceBelow => CurvePlacement::Below,
            PlacementPolicy::AutoOppositeStem | PlacementPolicy::AutoMinimumCollision => {
                match (draft.start_stem, draft.end_stem) {
                    (StemDirection::Up, StemDirection::Up) => CurvePlacement::Below,
                    (StemDirection::Down, StemDirection::Down) => CurvePlacement::Above,
                    (StemDirection::Up, StemDirection::Down)
                    | (StemDirection::Down, StemDirection::Up) => CurvePlacement::Above,
                    (StemDirection::Up, StemDirection::None)
                    | (StemDirection::None, StemDirection::Up) => CurvePlacement::Below,
                    (StemDirection::Down, StemDirection::None)
                    | (StemDirection::None, StemDirection::Down) => CurvePlacement::Above,
                    (StemDirection::None, StemDirection::None) => CurvePlacement::Below,
                }
            }
        }
    }

    fn build_base_bezier(
        &self,
        draft: &DraftSegment,
        placement: CurvePlacement,
    ) -> (CubicBezierSp, f64) {
        let sign = placement.sign();
        let p0 = draft.start_point.offset(
            0.0,
            sign * (draft.start_head_pad_sp + draft.start_dot_pad_sp),
        );
        let p3 = draft
            .end_point
            .offset(0.0, sign * (draft.end_head_pad_sp + draft.end_dot_pad_sp));
        let span_x = (p3.x - p0.x).abs();
        let mut arch_height =
            self.config
                .dynamic_arch_height(draft.kind, span_x, draft.preferred_arch_scale);
        if let Some(min_h) = draft.custom_min_height_sp
            && arch_height < min_h
        {
            arch_height = min_h;
        }
        if let Some(max_h) = draft.custom_max_height_sp
            && arch_height > max_h
        {
            arch_height = max_h;
        }
        let handle_dx = span_x * self.config.control_handle_ratio;
        let chord_dy = p3.y - p0.y;
        let p1 = PointSp::new(
            p0.x + handle_dx,
            p0.y + chord_dy * 0.25 + sign * arch_height,
        );
        let p2 = PointSp::new(
            p3.x - handle_dx,
            p3.y - chord_dy * 0.25 + sign * arch_height,
        );
        (CubicBezierSp { p0, p1, p2, p3 }, arch_height)
    }

    fn evaluate_collisions(
        &self,
        draft: &DraftSegment,
        bezier: CubicBezierSp,
    ) -> (Vec<CollisionDetail>, f64, f64) {
        let samples = self.config.sample_segments.max(4);
        let curve_box = bezier.envelope_box(
            samples,
            self.config.tip_thickness_sp,
            self.config.mid_thickness_sp,
        );
        let mut details = Vec::new();
        let mut total_penalty = 0.0;
        let mut max_penetration = 0.0;

        for obstacle in self.obstacles.values() {
            if obstacle.system_index != draft.system_index
                || obstacle.staff_index != draft.staff_index
            {
                continue;
            }
            if obstacle.kind == ObstacleKind::StaffLine && !self.config.avoid_staff_lines {
                continue;
            }
            if let Some(owner_id) = obstacle.owner_note_id
                && (Some(owner_id) == draft.start_note_id || Some(owner_id) == draft.end_note_id)
                && matches!(obstacle.kind, ObstacleKind::Notehead | ObstacleKind::Dot)
            {
                continue;
            }
            let inflated = obstacle.bounds.inflate(self.config.min_obstacle_margin_sp);
            if !curve_box.intersects(inflated) {
                continue;
            }

            let mut worst_penetration = 0.0;
            let mut min_clearance = f64::INFINITY;
            let mut worst_t = 0.5;

            for index in 1..samples {
                let t = index as f64 / samples as f64;
                let pt = bezier.eval(t);
                let half_thick = CubicBezierSp::half_thickness_at(
                    t,
                    self.config.tip_thickness_sp,
                    self.config.mid_thickness_sp,
                );
                let clearance = inflated.signed_distance_to_point(pt) - half_thick;
                if clearance < min_clearance {
                    min_clearance = clearance;
                }
                if clearance < 0.0 {
                    let pen = -clearance;
                    if pen > worst_penetration {
                        worst_penetration = pen;
                        worst_t = t;
                    }
                }
            }

            if worst_penetration > 0.0 {
                let weight = if obstacle.priority == 0 {
                    obstacle.kind.default_weight()
                } else {
                    obstacle.priority
                };
                let penalty = worst_penetration * weight as f64;
                total_penalty += penalty;
                if worst_penetration > max_penetration {
                    max_penetration = worst_penetration;
                }
                details.push(CollisionDetail {
                    obstacle_id: obstacle.id,
                    obstacle_kind: obstacle.kind,
                    weighted_penalty: penalty,
                    penetration_sp: worst_penetration,
                    min_clearance_sp: min_clearance,
                    sample_t: worst_t,
                });
            }
        }

        (details, total_penalty, max_penetration)
    }

    fn try_placement_with_lifts(
        &self,
        draft: &DraftSegment,
        placement: CurvePlacement,
        flipped: bool,
    ) -> PlacedCurveSegment {
        let (base_bezier, base_arch) = self.build_base_bezier(draft, placement);
        let sign = placement.sign();
        let mut best_bezier = base_bezier;
        let mut best_iter = 0u8;
        let mut best_lift = 0.0;
        let (mut best_collisions, mut best_penalty, mut best_max_pen) =
            self.evaluate_collisions(draft, base_bezier);

        if !best_collisions.is_empty() {
            for iter in 1..=self.config.max_lift_iterations {
                let lift_mag = self.config.lift_step_sp * iter as f64;
                let candidate = base_bezier.lift_control_points(sign * lift_mag);
                let (collisions, penalty, max_pen) = self.evaluate_collisions(draft, candidate);
                if collisions.is_empty() || penalty + 1e-9 < best_penalty {
                    best_bezier = candidate;
                    best_iter = iter;
                    best_lift = lift_mag;
                    best_collisions = collisions;
                    best_penalty = penalty;
                    best_max_pen = max_pen;
                    if best_collisions.is_empty() {
                        break;
                    }
                }
            }
        }

        let bounds = best_bezier.envelope_box(
            self.config.sample_segments,
            self.config.tip_thickness_sp,
            self.config.mid_thickness_sp,
        );
        let approx_length_sp = best_bezier.approx_length(self.config.sample_segments);

        PlacedCurveSegment {
            curve_id: draft.curve_id,
            segment_index: draft.segment_index,
            role: draft.role,
            kind: draft.kind,
            system_index: draft.system_index,
            staff_index: draft.staff_index,
            placement,
            flipped_from_initial: flipped,
            lift_iterations_used: best_iter,
            total_lift_sp: best_lift,
            nested_shift_sp: 0.0,
            arch_height_sp: base_arch + best_lift,
            bezier: best_bezier,
            bounds,
            approx_length_sp,
            collisions: best_collisions,
            total_collision_penalty: best_penalty,
            max_penetration_sp: best_max_pen,
            start_note_id: draft.start_note_id,
            end_note_id: draft.end_note_id,
        }
    }

    fn solve_draft_segment(
        &self,
        draft: &DraftSegment,
    ) -> Result<PlacedCurveSegment, SlurTieLayoutError> {
        let initial = self.choose_initial_placement(draft);
        let primary = self.try_placement_with_lifts(draft, initial, false);

        let can_flip = match draft.placement_policy {
            PlacementPolicy::ForceAbove | PlacementPolicy::ForceBelow => false,
            PlacementPolicy::AutoMinimumCollision => true,
            PlacementPolicy::AutoOppositeStem => {
                self.config.allow_auto_flip_on_collision && !primary.is_collision_free()
            }
        };

        if !can_flip {
            return Ok(primary);
        }

        let alternate = self.try_placement_with_lifts(draft, initial.flipped(), true);
        let prefer_alternate = (alternate.is_collision_free() && !primary.is_collision_free())
            || (alternate.total_collision_penalty + 1e-6 < primary.total_collision_penalty)
            || ((alternate.total_collision_penalty - primary.total_collision_penalty).abs()
                <= 1e-6
                && alternate.total_lift_sp + 1e-6 < primary.total_lift_sp);

        if prefer_alternate {
            Ok(alternate)
        } else {
            Ok(primary)
        }
    }

    fn resolve_nested_stacking(
        &self,
        segments: &mut BTreeMap<(u64, u32), PlacedCurveSegment>,
    ) -> usize {
        if self.config.nested_curve_gap_sp <= 0.0 {
            return 0;
        }

        let mut groups: BTreeMap<(u32, u16, CurvePlacement), Vec<(u64, u32)>> = BTreeMap::new();
        for (key, seg) in segments.iter() {
            groups
                .entry((seg.system_index, seg.staff_index, seg.placement))
                .or_default()
                .push(*key);
        }

        let mut adjusted_count = 0usize;
        let gap = self.config.nested_curve_gap_sp;

        for ((_, _, placement), mut keys) in groups {
            if keys.len() < 2 {
                continue;
            }
            let sign = placement.sign();
            keys.sort_by(|a, b| {
                let sa = &segments[a];
                let sb = &segments[b];
                let rank_cmp = sa.kind.nesting_rank().cmp(&sb.kind.nesting_rank());
                if rank_cmp != core::cmp::Ordering::Equal {
                    return rank_cmp;
                }
                let wa = sa.bounds.width();
                let wb = sb.bounds.width();
                wa.partial_cmp(&wb)
                    .unwrap_or(core::cmp::Ordering::Equal)
                    .then_with(|| a.cmp(b))
            });

            let mut placed_bounds: Vec<RectSp> = Vec::with_capacity(keys.len());
            for key in keys {
                let mut current_bounds = segments[&key].bounds;
                let mut total_shift = 0.0;

                for prev_bounds in &placed_bounds {
                    let x_overlap = current_bounds.min_x <= prev_bounds.max_x
                        && current_bounds.max_x >= prev_bounds.min_x;
                    if !x_overlap {
                        continue;
                    }
                    let y_conflict = current_bounds.inflate(gap * 0.5).intersects(*prev_bounds);
                    if !y_conflict {
                        continue;
                    }
                    let needed = match placement {
                        CurvePlacement::Above => (prev_bounds.max_y + gap) - current_bounds.max_y,
                        CurvePlacement::Below => current_bounds.min_y - (prev_bounds.min_y - gap),
                    };
                    if needed > 0.0 {
                        total_shift += needed;
                        current_bounds = RectSp {
                            min_x: current_bounds.min_x,
                            max_x: current_bounds.max_x,
                            min_y: current_bounds.min_y + sign * needed,
                            max_y: current_bounds.max_y + sign * needed,
                        };
                    }
                }

                if total_shift > 0.0 {
                    if let Some(seg) = segments.get_mut(&key) {
                        seg.bezier = seg.bezier.lift_control_points(sign * total_shift);
                        seg.nested_shift_sp = total_shift;
                        seg.arch_height_sp += total_shift;
                        seg.bounds = seg.bezier.envelope_box(
                            self.config.sample_segments,
                            self.config.tip_thickness_sp,
                            self.config.mid_thickness_sp,
                        );
                        seg.approx_length_sp =
                            seg.bezier.approx_length(self.config.sample_segments);
                        adjusted_count += 1;
                        placed_bounds.push(seg.bounds);
                    }
                } else {
                    placed_bounds.push(current_bounds);
                }
            }
        }

        adjusted_count
    }
}

fn build_audit_report(
    total_requests: usize,
    cross_system_split_requests: usize,
    nested_adjusted_segments: usize,
    segments: &BTreeMap<(u64, u32), PlacedCurveSegment>,
) -> LayoutAuditReport {
    let total_segments = segments.len();
    let mut collision_free_segments = 0usize;
    let mut flipped_segments = 0usize;
    let mut lifted_segments = 0usize;
    let mut max_lift_iterations_used = 0u8;
    let mut max_penetration_sp = 0.0f64;

    let mut hash: u64 = 0xcbf29ce484222325;
    for ((curve_id, seg_idx), seg) in segments {
        if seg.is_collision_free() {
            collision_free_segments += 1;
        }
        if seg.flipped_from_initial {
            flipped_segments += 1;
        }
        if seg.lift_iterations_used > 0 {
            lifted_segments += 1;
        }
        if seg.lift_iterations_used > max_lift_iterations_used {
            max_lift_iterations_used = seg.lift_iterations_used;
        }
        if seg.max_penetration_sp > max_penetration_sp {
            max_penetration_sp = seg.max_penetration_sp;
        }

        fnv_update_u64(&mut hash, *curve_id);
        fnv_update_u64(&mut hash, *seg_idx as u64);
        fnv_update_u64(&mut hash, seg.placement.sign().to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p0.x.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p0.y.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p1.x.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p1.y.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p2.x.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p2.y.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p3.x.to_bits());
        fnv_update_u64(&mut hash, seg.bezier.p3.y.to_bits());
    }

    let compliance_score_bps = if total_segments == 0 {
        10_000
    } else {
        ((collision_free_segments as u64 * 10_000) / total_segments as u64) as u32
    };

    let summary_zh = format!(
        "共处理 {} 条连线请求，生成 {} 段三次贝塞尔弧线（跨行切分 {} 条，无碰撞 {} 段，自动翻面 {} 段，迭代抬升 {} 段，嵌套错层 {} 段，合规评分 {} bps）",
        total_requests,
        total_segments,
        cross_system_split_requests,
        collision_free_segments,
        flipped_segments,
        lifted_segments,
        nested_adjusted_segments,
        compliance_score_bps
    );

    LayoutAuditReport {
        total_requests,
        total_segments,
        cross_system_split_requests,
        collision_free_segments,
        flipped_segments,
        lifted_segments,
        nested_adjusted_segments,
        max_lift_iterations_used,
        max_penetration_sp,
        compliance_score_bps,
        checksum_fnv1a64: hash,
        summary_zh,
    }
}

fn fnv_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= byte as u64;
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

pub fn diff_layout_snapshots(
    before: &LayoutSnapshot,
    after: &LayoutSnapshot,
) -> LayoutSnapshotDiff {
    let mut added_segments = BTreeSet::new();
    let mut removed_segments = BTreeSet::new();
    let mut modified_segments = BTreeSet::new();
    let mut placement_changed = 0usize;

    for key in before.segments.keys() {
        if !after.segments.contains_key(key) {
            removed_segments.insert(*key);
        }
    }

    for (key, after_seg) in &after.segments {
        match before.segments.get(key) {
            None => {
                added_segments.insert(*key);
            }
            Some(before_seg) => {
                if before_seg.placement != after_seg.placement {
                    placement_changed += 1;
                }
                if before_seg.bezier != after_seg.bezier
                    || before_seg.placement != after_seg.placement
                    || before_seg.collisions.len() != after_seg.collisions.len()
                {
                    modified_segments.insert(*key);
                }
            }
        }
    }

    let before_collisions: usize = before.segments.values().map(|s| s.collisions.len()).sum();
    let after_collisions: usize = after.segments.values().map(|s| s.collisions.len()).sum();

    LayoutSnapshotDiff {
        added_segments,
        removed_segments,
        modified_segments,
        placement_changed,
        collision_delta: after_collisions as i64 - before_collisions as i64,
        score_delta_bps: after.audit.compliance_score_bps as i64
            - before.audit.compliance_score_bps as i64,
    }
}

#[cfg(test)]
mod tests;
