use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const DEFAULT_STAFF_MIDDLE_LINE_Y_SP: f64 = 2.0;
const DEFAULT_MIN_NOTEHEAD_CLEARANCE_SP: f64 = 0.35;
const DEFAULT_MIN_DOT_CLEARANCE_SP: f64 = 0.25;
const DEFAULT_TIE_MID_THICKNESS_SP: f64 = 0.22;
const DEFAULT_SLUR_MID_THICKNESS_SP: f64 = 0.24;
const DEFAULT_TIP_THICKNESS_SP: f64 = 0.06;
const DEFAULT_AVOIDANCE_STEP_SP: f64 = 0.35;
const DEFAULT_MAX_AVOIDANCE_ROUNDS: u8 = 3;
const DEFAULT_COLLISION_SAMPLE_STEPS: usize = 24;
const DEFAULT_SYSTEM_BREAK_TAIL_EXTENSION_SP: f64 = 0.60;
const DEFAULT_SYSTEM_BREAK_HEAD_LEAD_IN_SP: f64 = 0.50;

const DEFAULT_NOTEHEAD_RADIUS_X_SP: f64 = 0.59;
const DEFAULT_NOTEHEAD_RADIUS_Y_SP: f64 = 0.50;
const DEFAULT_DOT_GAP_FROM_NOTEHEAD_SP: f64 = 0.35;
const DEFAULT_DOT_SPACING_SP: f64 = 0.45;
const DEFAULT_DOT_RADIUS_SP: f64 = 0.20;

const ARC_HEIGHT_BASE_SP: f64 = 0.45;
const ARC_HEIGHT_SPAN_SLOPE: f64 = 0.08;
const ARC_HEIGHT_MIN_SP: f64 = 0.55;
const ARC_HEIGHT_MAX_SP: f64 = 1.80;

const BEZIER_MIDPOINT_CONTROL_SCALE: f64 = 4.0 / 3.0;
const EPSILON_SP: f64 = 1e-9;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum TieSlurGeometryError {
    NonFiniteCoordinate,
    InvalidSpan { span_sp: f64 },
    InvalidAnchorOrder,
    InvalidBoundingBox,
    InvalidSampleCount { sample_count: usize },
    InvalidAvoidanceConfig,
    InvalidThicknessConfig,
    InvalidClearanceConfig,
    InvalidNoteheadMetrics,
    InvalidSystemOrder { start_system: u32, end_system: u32 },
    InvalidSystemBreakGeometry,
    InsufficientClearedSpan,
}

impl fmt::Display for TieSlurGeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteCoordinate => {
                write!(f, "几何坐标或参数包含非有限浮点数")
            }
            Self::InvalidSpan { span_sp } => {
                write!(f, "延音线或圆滑线的水平跨度必须大于零，当前值为 {span_sp}")
            }
            Self::InvalidAnchorOrder => {
                write!(f, "终点音符横坐标必须严格大于起点音符横坐标")
            }
            Self::InvalidBoundingBox => {
                write!(f, "包围盒最小坐标不得大于最大坐标")
            }
            Self::InvalidSampleCount { sample_count } => {
                write!(f, "曲线采样点数量不得少于两个，当前请求为 {sample_count}")
            }
            Self::InvalidAvoidanceConfig => {
                write!(f, "避让迭代轮数上限或单轮抬升步长配置无效")
            }
            Self::InvalidThicknessConfig => {
                write!(f, "包络厚度参数无效，中腹厚度必须大于等于端点厚度且大于零")
            }
            Self::InvalidClearanceConfig => {
                write!(f, "符头与附点避让间距参数必须为非负有限值")
            }
            Self::InvalidNoteheadMetrics => {
                write!(f, "音符符头尺寸或附点几何参数无效")
            }
            Self::InvalidSystemOrder {
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "跨行连线的结束谱行编号 {end_system} 不得小于起始谱行编号 {start_system}"
                )
            }
            Self::InvalidSystemBreakGeometry => {
                write!(f, "跨行拆分后的行尾延伸终点或行首切入起点横坐标无效")
            }
            Self::InsufficientClearedSpan => {
                write!(f, "扣除符头与附点避让偏移后剩余水平跨度不足")
            }
        }
    }
}

impl Error for TieSlurGeometryError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSp {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl PointSp {
    pub fn new(x_sp: f64, y_sp: f64) -> Result<Self, TieSlurGeometryError> {
        if !x_sp.is_finite() || !y_sp.is_finite() {
            return Err(TieSlurGeometryError::NonFiniteCoordinate);
        }
        Ok(Self { x_sp, y_sp })
    }

    pub fn is_finite(self) -> bool {
        self.x_sp.is_finite() && self.y_sp.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x_sp - other.x_sp;
        let dy = self.y_sp - other.y_sp;
        dx.hypot(dy)
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x_sp: self.x_sp + (other.x_sp - self.x_sp) * t,
            y_sp: self.y_sp + (other.y_sp - self.y_sp) * t,
        }
    }

    pub fn offset(self, dx_sp: f64, dy_sp: f64) -> Self {
        Self {
            x_sp: self.x_sp + dx_sp,
            y_sp: self.y_sp + dy_sp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBoxSp {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl BoundingBoxSp {
    pub fn new(
        min_x_sp: f64,
        min_y_sp: f64,
        max_x_sp: f64,
        max_y_sp: f64,
    ) -> Result<Self, TieSlurGeometryError> {
        if !min_x_sp.is_finite()
            || !min_y_sp.is_finite()
            || !max_x_sp.is_finite()
            || !max_y_sp.is_finite()
        {
            return Err(TieSlurGeometryError::NonFiniteCoordinate);
        }
        if min_x_sp > max_x_sp || min_y_sp > max_y_sp {
            return Err(TieSlurGeometryError::InvalidBoundingBox);
        }
        Ok(Self {
            min_x_sp,
            min_y_sp,
            max_x_sp,
            max_y_sp,
        })
    }

    pub fn width_sp(self) -> f64 {
        self.max_x_sp - self.min_x_sp
    }

    pub fn height_sp(self) -> f64 {
        self.max_y_sp - self.min_y_sp
    }

    pub fn center(self) -> PointSp {
        PointSp {
            x_sp: 0.5 * (self.min_x_sp + self.max_x_sp),
            y_sp: 0.5 * (self.min_y_sp + self.max_y_sp),
        }
    }

    pub fn contains_point(self, point: PointSp) -> bool {
        point.x_sp >= self.min_x_sp
            && point.x_sp <= self.max_x_sp
            && point.y_sp >= self.min_y_sp
            && point.y_sp <= self.max_y_sp
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x_sp <= other.max_x_sp
            && self.max_x_sp >= other.min_x_sp
            && self.min_y_sp <= other.max_y_sp
            && self.max_y_sp >= other.min_y_sp
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x_sp: self.min_x_sp.min(other.min_x_sp),
            min_y_sp: self.min_y_sp.min(other.min_y_sp),
            max_x_sp: self.max_x_sp.max(other.max_x_sp),
            max_y_sp: self.max_y_sp.max(other.max_y_sp),
        }
    }

    pub fn expanded(self, margin_sp: f64) -> Result<Self, TieSlurGeometryError> {
        if !margin_sp.is_finite() || margin_sp < 0.0 {
            return Err(TieSlurGeometryError::InvalidClearanceConfig);
        }
        Ok(Self {
            min_x_sp: self.min_x_sp - margin_sp,
            min_y_sp: self.min_y_sp - margin_sp,
            max_x_sp: self.max_x_sp + margin_sp,
            max_y_sp: self.max_y_sp + margin_sp,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Tie,
    Slur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArcDirection {
    Above,
    Below,
}

impl ArcDirection {
    pub fn sign_y(self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArcDirectionPolicy {
    Auto,
    ForceAbove,
    ForceBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    StaffLine,
    Accidental,
    Notehead,
    Stem,
    LedgerLine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleRectSp {
    pub id: u64,
    pub kind: ObstacleKind,
    pub bounds: BoundingBoxSp,
}

impl ObstacleRectSp {
    pub fn new(id: u64, kind: ObstacleKind, bounds: BoundingBoxSp) -> Self {
        Self { id, kind, bounds }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteAnchorSp {
    pub x_sp: f64,
    pub y_sp: f64,
    pub stem_direction: StemDirection,
    pub notehead_radius_x_sp: f64,
    pub notehead_radius_y_sp: f64,
    pub augmentation_dots: u8,
    pub dot_gap_from_notehead_sp: f64,
    pub dot_spacing_sp: f64,
    pub dot_radius_sp: f64,
}

impl NoteAnchorSp {
    pub fn new(
        x_sp: f64,
        y_sp: f64,
        stem_direction: StemDirection,
    ) -> Result<Self, TieSlurGeometryError> {
        if !x_sp.is_finite() || !y_sp.is_finite() {
            return Err(TieSlurGeometryError::NonFiniteCoordinate);
        }
        Ok(Self {
            x_sp,
            y_sp,
            stem_direction,
            notehead_radius_x_sp: DEFAULT_NOTEHEAD_RADIUS_X_SP,
            notehead_radius_y_sp: DEFAULT_NOTEHEAD_RADIUS_Y_SP,
            augmentation_dots: 0,
            dot_gap_from_notehead_sp: DEFAULT_DOT_GAP_FROM_NOTEHEAD_SP,
            dot_spacing_sp: DEFAULT_DOT_SPACING_SP,
            dot_radius_sp: DEFAULT_DOT_RADIUS_SP,
        })
    }

    pub fn with_augmentation_dots(mut self, dots: u8) -> Self {
        self.augmentation_dots = dots;
        self
    }

    pub fn validate(&self) -> Result<(), TieSlurGeometryError> {
        if !self.x_sp.is_finite()
            || !self.y_sp.is_finite()
            || !self.notehead_radius_x_sp.is_finite()
            || !self.notehead_radius_y_sp.is_finite()
            || !self.dot_gap_from_notehead_sp.is_finite()
            || !self.dot_spacing_sp.is_finite()
            || !self.dot_radius_sp.is_finite()
        {
            return Err(TieSlurGeometryError::NonFiniteCoordinate);
        }
        if self.notehead_radius_x_sp <= 0.0
            || self.notehead_radius_y_sp <= 0.0
            || self.dot_gap_from_notehead_sp < 0.0
            || self.dot_spacing_sp < 0.0
            || self.dot_radius_sp < 0.0
        {
            return Err(TieSlurGeometryError::InvalidNoteheadMetrics);
        }
        Ok(())
    }

    pub fn rightmost_dot_edge_x_sp(&self) -> Option<f64> {
        if self.augmentation_dots == 0 {
            return None;
        }
        let extra_dots = f64::from(self.augmentation_dots.saturating_sub(1));
        let last_dot_center = self.x_sp
            + self.notehead_radius_x_sp
            + self.dot_gap_from_notehead_sp
            + extra_dots * self.dot_spacing_sp;
        Some(last_dot_center + self.dot_radius_sp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TieSlurGeometryConfig {
    pub staff_middle_line_y_sp: f64,
    pub min_notehead_clearance_sp: f64,
    pub min_dot_clearance_sp: f64,
    pub tie_mid_thickness_sp: f64,
    pub slur_mid_thickness_sp: f64,
    pub tip_thickness_sp: f64,
    pub avoidance_step_sp: f64,
    pub max_avoidance_rounds: u8,
    pub collision_sample_steps: usize,
    pub system_break_tail_extension_sp: f64,
    pub system_break_head_lead_in_sp: f64,
}

impl Default for TieSlurGeometryConfig {
    fn default() -> Self {
        Self {
            staff_middle_line_y_sp: DEFAULT_STAFF_MIDDLE_LINE_Y_SP,
            min_notehead_clearance_sp: DEFAULT_MIN_NOTEHEAD_CLEARANCE_SP,
            min_dot_clearance_sp: DEFAULT_MIN_DOT_CLEARANCE_SP,
            tie_mid_thickness_sp: DEFAULT_TIE_MID_THICKNESS_SP,
            slur_mid_thickness_sp: DEFAULT_SLUR_MID_THICKNESS_SP,
            tip_thickness_sp: DEFAULT_TIP_THICKNESS_SP,
            avoidance_step_sp: DEFAULT_AVOIDANCE_STEP_SP,
            max_avoidance_rounds: DEFAULT_MAX_AVOIDANCE_ROUNDS,
            collision_sample_steps: DEFAULT_COLLISION_SAMPLE_STEPS,
            system_break_tail_extension_sp: DEFAULT_SYSTEM_BREAK_TAIL_EXTENSION_SP,
            system_break_head_lead_in_sp: DEFAULT_SYSTEM_BREAK_HEAD_LEAD_IN_SP,
        }
    }
}

impl TieSlurGeometryConfig {
    pub fn validate(&self) -> Result<(), TieSlurGeometryError> {
        let all_finite = self.staff_middle_line_y_sp.is_finite()
            && self.min_notehead_clearance_sp.is_finite()
            && self.min_dot_clearance_sp.is_finite()
            && self.tie_mid_thickness_sp.is_finite()
            && self.slur_mid_thickness_sp.is_finite()
            && self.tip_thickness_sp.is_finite()
            && self.avoidance_step_sp.is_finite()
            && self.system_break_tail_extension_sp.is_finite()
            && self.system_break_head_lead_in_sp.is_finite();
        if !all_finite {
            return Err(TieSlurGeometryError::NonFiniteCoordinate);
        }
        if self.min_notehead_clearance_sp < 0.0
            || self.min_dot_clearance_sp < 0.0
            || self.system_break_tail_extension_sp < 0.0
            || self.system_break_head_lead_in_sp < 0.0
        {
            return Err(TieSlurGeometryError::InvalidClearanceConfig);
        }
        if self.tip_thickness_sp <= 0.0
            || self.tie_mid_thickness_sp < self.tip_thickness_sp
            || self.slur_mid_thickness_sp < self.tip_thickness_sp
        {
            return Err(TieSlurGeometryError::InvalidThicknessConfig);
        }
        if self.max_avoidance_rounds == 0
            || self.max_avoidance_rounds > DEFAULT_MAX_AVOIDANCE_ROUNDS
            || self.avoidance_step_sp <= 0.0
        {
            return Err(TieSlurGeometryError::InvalidAvoidanceConfig);
        }
        if self.collision_sample_steps < 2 {
            return Err(TieSlurGeometryError::InvalidSampleCount {
                sample_count: self.collision_sample_steps,
            });
        }
        Ok(())
    }

    pub fn mid_thickness_for(&self, kind: CurveKind) -> f64 {
        match kind {
            CurveKind::Tie => self.tie_mid_thickness_sp,
            CurveKind::Slur => self.slur_mid_thickness_sp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierArc {
    pub p0: PointSp,
    pub p1: PointSp,
    pub p2: PointSp,
    pub p3: PointSp,
}

impl CubicBezierArc {
    pub fn new(
        p0: PointSp,
        p1: PointSp,
        p2: PointSp,
        p3: PointSp,
    ) -> Result<Self, TieSlurGeometryError> {
        if !p0.is_finite() || !p1.is_finite() || !p2.is_finite() || !p3.is_finite() {
            return Err(TieSlurGeometryError::NonFiniteCoordinate);
        }
        Ok(Self { p0, p1, p2, p3 })
    }

    pub fn evaluate(&self, t: f64) -> PointSp {
        let clamped_t = t.clamp(0.0, 1.0);
        let inv = 1.0 - clamped_t;
        let inv2 = inv * inv;
        let inv3 = inv2 * inv;
        let t2 = clamped_t * clamped_t;
        let t3 = t2 * clamped_t;

        let x_sp = inv3 * self.p0.x_sp
            + 3.0 * inv2 * clamped_t * self.p1.x_sp
            + 3.0 * inv * t2 * self.p2.x_sp
            + t3 * self.p3.x_sp;
        let y_sp = inv3 * self.p0.y_sp
            + 3.0 * inv2 * clamped_t * self.p1.y_sp
            + 3.0 * inv * t2 * self.p2.y_sp
            + t3 * self.p3.y_sp;
        PointSp { x_sp, y_sp }
    }

    pub fn derivative(&self, t: f64) -> PointSp {
        let clamped_t = t.clamp(0.0, 1.0);
        let inv = 1.0 - clamped_t;
        let x_sp = 3.0 * inv * inv * (self.p1.x_sp - self.p0.x_sp)
            + 6.0 * inv * clamped_t * (self.p2.x_sp - self.p1.x_sp)
            + 3.0 * clamped_t * clamped_t * (self.p3.x_sp - self.p2.x_sp);
        let y_sp = 3.0 * inv * inv * (self.p1.y_sp - self.p0.y_sp)
            + 6.0 * inv * clamped_t * (self.p2.y_sp - self.p1.y_sp)
            + 3.0 * clamped_t * clamped_t * (self.p3.y_sp - self.p2.y_sp);
        PointSp { x_sp, y_sp }
    }

    pub fn sample_points(&self, sample_count: usize) -> Result<Vec<PointSp>, TieSlurGeometryError> {
        if sample_count < 2 {
            return Err(TieSlurGeometryError::InvalidSampleCount { sample_count });
        }
        let mut points = Vec::with_capacity(sample_count);
        let denom = (sample_count - 1) as f64;
        for index in 0..sample_count {
            let point = if index == 0 {
                self.p0
            } else if index + 1 == sample_count {
                self.p3
            } else {
                let t = (index as f64) / denom;
                self.evaluate(t)
            };
            points.push(point);
        }
        Ok(points)
    }

    pub fn bounding_box(&self) -> BoundingBoxSp {
        let (min_x_sp, max_x_sp) =
            cubic_extrema_1d(self.p0.x_sp, self.p1.x_sp, self.p2.x_sp, self.p3.x_sp);
        let (min_y_sp, max_y_sp) =
            cubic_extrema_1d(self.p0.y_sp, self.p1.y_sp, self.p2.y_sp, self.p3.y_sp);
        BoundingBoxSp {
            min_x_sp,
            min_y_sp,
            max_x_sp,
            max_y_sp,
        }
    }

    pub fn approximate_arc_length_sp(&self, segments: usize) -> Result<f64, TieSlurGeometryError> {
        if segments == 0 {
            return Err(TieSlurGeometryError::InvalidSampleCount { sample_count: 1 });
        }
        let points = self.sample_points(segments + 1)?;
        let mut length = 0.0;
        for pair in points.windows(2) {
            length += pair[0].distance_to(pair[1]);
        }
        Ok(length)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TieSlurEnvelope {
    pub kind: CurveKind,
    pub direction: ArcDirection,
    pub outer_arc: CubicBezierArc,
    pub inner_arc: CubicBezierArc,
    pub center_arc: CubicBezierArc,
    pub start_endpoint: PointSp,
    pub end_endpoint: PointSp,
    pub span_sp: f64,
    pub base_arc_height_sp: f64,
    pub effective_arc_height_sp: f64,
    pub mid_thickness_sp: f64,
    pub tip_thickness_sp: f64,
    pub bounding_box: BoundingBoxSp,
}

impl TieSlurEnvelope {
    pub fn upper_envelope(&self) -> &CubicBezierArc {
        match self.direction {
            ArcDirection::Above => &self.outer_arc,
            ArcDirection::Below => &self.inner_arc,
        }
    }

    pub fn lower_envelope(&self) -> &CubicBezierArc {
        match self.direction {
            ArcDirection::Above => &self.inner_arc,
            ArcDirection::Below => &self.outer_arc,
        }
    }

    pub fn sample_envelope_contours(
        &self,
        sample_count: usize,
    ) -> Result<(Vec<PointSp>, Vec<PointSp>), TieSlurGeometryError> {
        let upper = self.upper_envelope().sample_points(sample_count)?;
        let lower = self.lower_envelope().sample_points(sample_count)?;
        Ok((upper, lower))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionCheckReport {
    pub colliding_obstacle_ids: Vec<u64>,
    pub collision_count: usize,
    pub max_penetration_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SingleSystemTieSlurRequest {
    pub kind: CurveKind,
    pub start_note: NoteAnchorSp,
    pub end_note: NoteAnchorSp,
    pub direction_policy: ArcDirectionPolicy,
    pub obstacles: Vec<ObstacleRectSp>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvoidanceResult {
    pub envelope: TieSlurEnvelope,
    pub avoidance_rounds_applied: u8,
    pub total_lift_sp: f64,
    pub collision_resolved: bool,
    pub initial_colliding_ids: Vec<u64>,
    pub remaining_colliding_ids: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SystemBreakSegmentKind {
    OutgoingSystemTail,
    IncomingSystemHead,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBreakContextSp {
    pub start_system_index: u32,
    pub end_system_index: u32,
    pub start_system_barline_x_sp: f64,
    pub end_system_post_clef_x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossSystemTieSlurRequest {
    pub kind: CurveKind,
    pub start_note: NoteAnchorSp,
    pub end_note: NoteAnchorSp,
    pub direction_policy: ArcDirectionPolicy,
    pub system_break: SystemBreakContextSp,
    pub start_system_obstacles: Vec<ObstacleRectSp>,
    pub end_system_obstacles: Vec<ObstacleRectSp>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitSegmentResult {
    pub segment_kind: SystemBreakSegmentKind,
    pub system_index: u32,
    pub avoidance: AvoidanceResult,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TieSlurLayoutResult {
    SingleSystem(AvoidanceResult),
    SplitAcrossSystems {
        outgoing: SplitSegmentResult,
        incoming: SplitSegmentResult,
    },
}

pub fn compute_dynamic_arc_height_sp(span_sp: f64) -> Result<f64, TieSlurGeometryError> {
    if !span_sp.is_finite() {
        return Err(TieSlurGeometryError::NonFiniteCoordinate);
    }
    if span_sp <= 0.0 {
        return Err(TieSlurGeometryError::InvalidSpan { span_sp });
    }
    Ok((ARC_HEIGHT_BASE_SP + ARC_HEIGHT_SPAN_SLOPE * span_sp)
        .clamp(ARC_HEIGHT_MIN_SP, ARC_HEIGHT_MAX_SP))
}

pub fn resolve_default_arc_direction(
    start_stem: StemDirection,
    end_stem: StemDirection,
    policy: ArcDirectionPolicy,
    average_y_sp: f64,
    staff_middle_line_y_sp: f64,
) -> ArcDirection {
    match policy {
        ArcDirectionPolicy::ForceAbove => ArcDirection::Above,
        ArcDirectionPolicy::ForceBelow => ArcDirection::Below,
        ArcDirectionPolicy::Auto => match (start_stem, end_stem) {
            (StemDirection::Up, StemDirection::Up)
            | (StemDirection::Up, StemDirection::None)
            | (StemDirection::None, StemDirection::Up) => ArcDirection::Below,
            (StemDirection::Down, StemDirection::Down)
            | (StemDirection::Down, StemDirection::None)
            | (StemDirection::None, StemDirection::Down) => ArcDirection::Above,
            (StemDirection::Up, StemDirection::Down) | (StemDirection::Down, StemDirection::Up) => {
                ArcDirection::Above
            }
            (StemDirection::None, StemDirection::None) => {
                if average_y_sp >= staff_middle_line_y_sp {
                    ArcDirection::Above
                } else {
                    ArcDirection::Below
                }
            }
        },
    }
}

pub fn compute_cleared_endpoints(
    kind: CurveKind,
    start_note: &NoteAnchorSp,
    end_note: &NoteAnchorSp,
    direction: ArcDirection,
    config: &TieSlurGeometryConfig,
) -> Result<(PointSp, PointSp), TieSlurGeometryError> {
    config.validate()?;
    start_note.validate()?;
    end_note.validate()?;
    if end_note.x_sp <= start_note.x_sp {
        return Err(TieSlurGeometryError::InvalidAnchorOrder);
    }

    let raw_span = end_note.x_sp - start_note.x_sp;
    let sign_y = direction.sign_y();

    let start_base_x_offset = config
        .min_notehead_clearance_sp
        .max(start_note.notehead_radius_x_sp * 0.65);
    let mut start_x_sp = start_note.x_sp + start_base_x_offset;

    if let Some(dot_right_edge) = start_note.rightmost_dot_edge_x_sp() {
        let dot_cleared_x = dot_right_edge + config.min_dot_clearance_sp;
        if dot_cleared_x > start_x_sp {
            start_x_sp = dot_cleared_x;
        }
    }

    let end_base_x_offset = config
        .min_notehead_clearance_sp
        .max(end_note.notehead_radius_x_sp * 0.65);
    let end_x_sp = end_note.x_sp - end_base_x_offset;

    let min_allowed_span = 0.20_f64.min(raw_span * 0.25);
    if end_x_sp - start_x_sp < min_allowed_span {
        return Err(TieSlurGeometryError::InsufficientClearedSpan);
    }

    let vertical_extra = match kind {
        CurveKind::Tie => 0.12,
        CurveKind::Slur => 0.22,
    };
    let start_y_offset =
        (start_note.notehead_radius_y_sp + vertical_extra).max(config.min_notehead_clearance_sp);
    let end_y_offset =
        (end_note.notehead_radius_y_sp + vertical_extra).max(config.min_notehead_clearance_sp);

    let start_pt = PointSp::new(start_x_sp, start_note.y_sp + sign_y * start_y_offset)?;
    let end_pt = PointSp::new(end_x_sp, end_note.y_sp + sign_y * end_y_offset)?;
    Ok((start_pt, end_pt))
}

#[allow(clippy::too_many_arguments)]
pub fn build_tie_slur_envelope(
    kind: CurveKind,
    start_endpoint: PointSp,
    end_endpoint: PointSp,
    direction: ArcDirection,
    lift_sp: f64,
    open_tail: bool,
    open_head: bool,
    config: &TieSlurGeometryConfig,
) -> Result<TieSlurEnvelope, TieSlurGeometryError> {
    config.validate()?;
    if !start_endpoint.is_finite() || !end_endpoint.is_finite() || !lift_sp.is_finite() {
        return Err(TieSlurGeometryError::NonFiniteCoordinate);
    }
    if lift_sp < 0.0 {
        return Err(TieSlurGeometryError::InvalidAvoidanceConfig);
    }
    let span_sp = end_endpoint.x_sp - start_endpoint.x_sp;
    let base_arc_height_sp = compute_dynamic_arc_height_sp(span_sp)?;
    let effective_arc_height_sp = base_arc_height_sp + lift_sp;
    let mid_thickness_sp = config.mid_thickness_for(kind);
    let tip_thickness_sp = config.tip_thickness_sp;

    let sign_y = direction.sign_y();
    let t1 = if open_head { 0.20 } else { 0.25 };
    let t2 = if open_tail { 0.80 } else { 0.75 };

    let chord_p1 = start_endpoint.lerp(end_endpoint, t1);
    let chord_p2 = start_endpoint.lerp(end_endpoint, t2);

    let center_ctrl_dy = sign_y * effective_arc_height_sp * BEZIER_MIDPOINT_CONTROL_SCALE;
    let tail_scale = if open_tail { 0.85 } else { 1.0 };
    let head_scale = if open_head { 0.85 } else { 1.0 };

    let center_arc = CubicBezierArc::new(
        start_endpoint,
        chord_p1.offset(0.0, center_ctrl_dy * head_scale),
        chord_p2.offset(0.0, center_ctrl_dy * tail_scale),
        end_endpoint,
    )?;

    let half_tip = 0.5 * tip_thickness_sp;
    let half_mid_ctrl_delta =
        (0.5 * mid_thickness_sp - 0.25 * half_tip) * BEZIER_MIDPOINT_CONTROL_SCALE;

    let outer_arc = CubicBezierArc::new(
        start_endpoint.offset(0.0, sign_y * half_tip),
        center_arc.p1.offset(0.0, sign_y * half_mid_ctrl_delta),
        center_arc.p2.offset(0.0, sign_y * half_mid_ctrl_delta),
        end_endpoint.offset(0.0, sign_y * half_tip),
    )?;

    let inner_arc = CubicBezierArc::new(
        start_endpoint.offset(0.0, -sign_y * half_tip),
        center_arc.p1.offset(0.0, -sign_y * half_mid_ctrl_delta),
        center_arc.p2.offset(0.0, -sign_y * half_mid_ctrl_delta),
        end_endpoint.offset(0.0, -sign_y * half_tip),
    )?;

    let bounding_box = outer_arc.bounding_box().union(inner_arc.bounding_box());

    Ok(TieSlurEnvelope {
        kind,
        direction,
        outer_arc,
        inner_arc,
        center_arc,
        start_endpoint,
        end_endpoint,
        span_sp,
        base_arc_height_sp,
        effective_arc_height_sp,
        mid_thickness_sp,
        tip_thickness_sp,
        bounding_box,
    })
}

pub fn detect_envelope_collisions(
    envelope: &TieSlurEnvelope,
    obstacles: &[ObstacleRectSp],
    sample_steps: usize,
) -> Result<CollisionCheckReport, TieSlurGeometryError> {
    if sample_steps < 2 {
        return Err(TieSlurGeometryError::InvalidSampleCount {
            sample_count: sample_steps,
        });
    }
    let sample_count = sample_steps + 1;
    let upper_pts = envelope.upper_envelope().sample_points(sample_count)?;
    let lower_pts = envelope.lower_envelope().sample_points(sample_count)?;

    let mut colliding_ids = BTreeSet::new();
    let mut max_penetration_sp = 0.0_f64;

    for obstacle in obstacles {
        if !envelope.bounding_box.intersects(obstacle.bounds) {
            continue;
        }
        let mut hit = false;
        let mut local_penetration = 0.0_f64;

        for idx in 0..sample_steps {
            let u0 = upper_pts[idx];
            let u1 = upper_pts[idx + 1];
            let l0 = lower_pts[idx];
            let l1 = lower_pts[idx + 1];

            if segment_intersects_aabb(u0, u1, obstacle.bounds)
                || segment_intersects_aabb(l0, l1, obstacle.bounds)
            {
                hit = true;
            }

            let seg_min_x = u0.x_sp.min(u1.x_sp).min(l0.x_sp).min(l1.x_sp);
            let seg_max_x = u0.x_sp.max(u1.x_sp).max(l0.x_sp).max(l1.x_sp);
            if seg_max_x >= obstacle.bounds.min_x_sp && seg_min_x <= obstacle.bounds.max_x_sp {
                let slice_top = u0.y_sp.max(u1.y_sp);
                let slice_bottom = l0.y_sp.min(l1.y_sp);
                if slice_top >= obstacle.bounds.min_y_sp && slice_bottom <= obstacle.bounds.max_y_sp
                {
                    hit = true;
                    let overlap_y = slice_top.min(obstacle.bounds.max_y_sp)
                        - slice_bottom.max(obstacle.bounds.min_y_sp);
                    if overlap_y > local_penetration {
                        local_penetration = overlap_y;
                    }
                }
            }
        }

        if hit {
            colliding_ids.insert(obstacle.id);
            if local_penetration > max_penetration_sp {
                max_penetration_sp = local_penetration;
            }
        }
    }

    let ids: Vec<u64> = colliding_ids.into_iter().collect();
    let collision_count = ids.len();
    Ok(CollisionCheckReport {
        colliding_obstacle_ids: ids,
        collision_count,
        max_penetration_sp,
    })
}

pub fn solve_single_system_tie_slur(
    request: &SingleSystemTieSlurRequest,
    config: &TieSlurGeometryConfig,
) -> Result<AvoidanceResult, TieSlurGeometryError> {
    config.validate()?;
    request.start_note.validate()?;
    request.end_note.validate()?;

    let avg_y = 0.5 * (request.start_note.y_sp + request.end_note.y_sp);
    let direction = resolve_default_arc_direction(
        request.start_note.stem_direction,
        request.end_note.stem_direction,
        request.direction_policy,
        avg_y,
        config.staff_middle_line_y_sp,
    );

    let (start_pt, end_pt) = compute_cleared_endpoints(
        request.kind,
        &request.start_note,
        &request.end_note,
        direction,
        config,
    )?;

    solve_envelope_with_avoidance(
        request.kind,
        start_pt,
        end_pt,
        direction,
        false,
        false,
        &request.obstacles,
        config,
    )
}

pub fn solve_tie_slur_layout(
    request: &CrossSystemTieSlurRequest,
    config: &TieSlurGeometryConfig,
) -> Result<TieSlurLayoutResult, TieSlurGeometryError> {
    config.validate()?;
    request.start_note.validate()?;
    request.end_note.validate()?;

    let sys = request.system_break;
    if !sys.start_system_barline_x_sp.is_finite() || !sys.end_system_post_clef_x_sp.is_finite() {
        return Err(TieSlurGeometryError::NonFiniteCoordinate);
    }
    if sys.end_system_index < sys.start_system_index {
        return Err(TieSlurGeometryError::InvalidSystemOrder {
            start_system: sys.start_system_index,
            end_system: sys.end_system_index,
        });
    }

    if sys.start_system_index == sys.end_system_index {
        let single_req = SingleSystemTieSlurRequest {
            kind: request.kind,
            start_note: request.start_note,
            end_note: request.end_note,
            direction_policy: request.direction_policy,
            obstacles: request.start_system_obstacles.clone(),
        };
        let solved = solve_single_system_tie_slur(&single_req, config)?;
        return Ok(TieSlurLayoutResult::SingleSystem(solved));
    }

    let avg_y = 0.5 * (request.start_note.y_sp + request.end_note.y_sp);
    let direction = resolve_default_arc_direction(
        request.start_note.stem_direction,
        request.end_note.stem_direction,
        request.direction_policy,
        avg_y,
        config.staff_middle_line_y_sp,
    );
    let sign_y = direction.sign_y();
    let vertical_extra = match request.kind {
        CurveKind::Tie => 0.12,
        CurveKind::Slur => 0.22,
    };

    let start_base_x_offset = config
        .min_notehead_clearance_sp
        .max(request.start_note.notehead_radius_x_sp * 0.65);
    let mut outgoing_start_x = request.start_note.x_sp + start_base_x_offset;
    if let Some(dot_right_edge) = request.start_note.rightmost_dot_edge_x_sp() {
        let dot_cleared_x = dot_right_edge + config.min_dot_clearance_sp;
        if dot_cleared_x > outgoing_start_x {
            outgoing_start_x = dot_cleared_x;
        }
    }
    let outgoing_end_x = sys.start_system_barline_x_sp + config.system_break_tail_extension_sp;
    if outgoing_end_x <= outgoing_start_x {
        return Err(TieSlurGeometryError::InvalidSystemBreakGeometry);
    }

    let start_y_offset = (request.start_note.notehead_radius_y_sp + vertical_extra)
        .max(config.min_notehead_clearance_sp);
    let outgoing_start_pt = PointSp::new(
        outgoing_start_x,
        request.start_note.y_sp + sign_y * start_y_offset,
    )?;
    let outgoing_end_pt = PointSp::new(
        outgoing_end_x,
        request.start_note.y_sp + sign_y * (start_y_offset + 0.15),
    )?;

    let outgoing_avoidance = solve_envelope_with_avoidance(
        request.kind,
        outgoing_start_pt,
        outgoing_end_pt,
        direction,
        true,
        false,
        &request.start_system_obstacles,
        config,
    )?;

    let end_base_x_offset = config
        .min_notehead_clearance_sp
        .max(request.end_note.notehead_radius_x_sp * 0.65);
    let incoming_start_x = sys.end_system_post_clef_x_sp - config.system_break_head_lead_in_sp;
    let incoming_end_x = request.end_note.x_sp - end_base_x_offset;
    if incoming_end_x <= incoming_start_x {
        return Err(TieSlurGeometryError::InvalidSystemBreakGeometry);
    }

    let end_y_offset = (request.end_note.notehead_radius_y_sp + vertical_extra)
        .max(config.min_notehead_clearance_sp);
    let incoming_start_pt = PointSp::new(
        incoming_start_x,
        request.end_note.y_sp + sign_y * (end_y_offset + 0.15),
    )?;
    let incoming_end_pt = PointSp::new(
        incoming_end_x,
        request.end_note.y_sp + sign_y * end_y_offset,
    )?;

    let incoming_avoidance = solve_envelope_with_avoidance(
        request.kind,
        incoming_start_pt,
        incoming_end_pt,
        direction,
        false,
        true,
        &request.end_system_obstacles,
        config,
    )?;

    Ok(TieSlurLayoutResult::SplitAcrossSystems {
        outgoing: SplitSegmentResult {
            segment_kind: SystemBreakSegmentKind::OutgoingSystemTail,
            system_index: sys.start_system_index,
            avoidance: outgoing_avoidance,
        },
        incoming: SplitSegmentResult {
            segment_kind: SystemBreakSegmentKind::IncomingSystemHead,
            system_index: sys.end_system_index,
            avoidance: incoming_avoidance,
        },
    })
}

pub fn compute_layout_digest_fnv1a64(result: &TieSlurLayoutResult) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    match result {
        TieSlurLayoutResult::SingleSystem(avoidance) => {
            fnv1a_feed_u8(&mut hash, 1);
            fnv1a_feed_avoidance(&mut hash, avoidance);
        }
        TieSlurLayoutResult::SplitAcrossSystems { outgoing, incoming } => {
            fnv1a_feed_u8(&mut hash, 2);
            fnv1a_feed_split_segment(&mut hash, outgoing);
            fnv1a_feed_split_segment(&mut hash, incoming);
        }
    }
    hash
}

#[allow(clippy::too_many_arguments)]
fn solve_envelope_with_avoidance(
    kind: CurveKind,
    start_pt: PointSp,
    end_pt: PointSp,
    direction: ArcDirection,
    open_tail: bool,
    open_head: bool,
    obstacles: &[ObstacleRectSp],
    config: &TieSlurGeometryConfig,
) -> Result<AvoidanceResult, TieSlurGeometryError> {
    let initial_envelope = build_tie_slur_envelope(
        kind, start_pt, end_pt, direction, 0.0, open_tail, open_head, config,
    )?;
    let initial_report =
        detect_envelope_collisions(&initial_envelope, obstacles, config.collision_sample_steps)?;
    if initial_report.collision_count == 0 {
        return Ok(AvoidanceResult {
            envelope: initial_envelope,
            avoidance_rounds_applied: 0,
            total_lift_sp: 0.0,
            collision_resolved: true,
            initial_colliding_ids: Vec::new(),
            remaining_colliding_ids: Vec::new(),
        });
    }

    let initial_colliding_ids = initial_report.colliding_obstacle_ids;
    let mut latest_envelope = initial_envelope;
    let mut latest_remaining = initial_colliding_ids.clone();
    let mut applied_rounds = 0_u8;
    let mut total_lift_sp = 0.0_f64;

    for round in 1..=config.max_avoidance_rounds {
        applied_rounds = round;
        total_lift_sp = f64::from(round) * config.avoidance_step_sp;
        let candidate = build_tie_slur_envelope(
            kind,
            start_pt,
            end_pt,
            direction,
            total_lift_sp,
            open_tail,
            open_head,
            config,
        )?;
        let report =
            detect_envelope_collisions(&candidate, obstacles, config.collision_sample_steps)?;
        latest_envelope = candidate;
        latest_remaining = report.colliding_obstacle_ids;
        if report.collision_count == 0 {
            return Ok(AvoidanceResult {
                envelope: latest_envelope,
                avoidance_rounds_applied: applied_rounds,
                total_lift_sp,
                collision_resolved: true,
                initial_colliding_ids,
                remaining_colliding_ids: Vec::new(),
            });
        }
    }

    Ok(AvoidanceResult {
        envelope: latest_envelope,
        avoidance_rounds_applied: applied_rounds,
        total_lift_sp,
        collision_resolved: false,
        initial_colliding_ids,
        remaining_colliding_ids: latest_remaining,
    })
}

fn cubic_extrema_1d(p0: f64, p1: f64, p2: f64, p3: f64) -> (f64, f64) {
    let mut min_val = p0.min(p3);
    let mut max_val = p0.max(p3);

    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;

    let mut eval_candidate = |t: f64| {
        if t > 0.0 && t < 1.0 {
            let inv = 1.0 - t;
            let val = inv * inv * inv * p0
                + 3.0 * inv * inv * t * p1
                + 3.0 * inv * t * t * p2
                + t * t * t * p3;
            min_val = min_val.min(val);
            max_val = max_val.max(val);
        }
    };

    if a.abs() <= EPSILON_SP {
        if b.abs() > EPSILON_SP {
            eval_candidate(-c / b);
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let sqrt_disc = disc.sqrt();
            eval_candidate((-b - sqrt_disc) / (2.0 * a));
            eval_candidate((-b + sqrt_disc) / (2.0 * a));
        }
    }

    (min_val, max_val)
}

fn segment_intersects_aabb(a: PointSp, b: PointSp, rect: BoundingBoxSp) -> bool {
    if rect.contains_point(a) || rect.contains_point(b) {
        return true;
    }
    let dx = b.x_sp - a.x_sp;
    let dy = b.y_sp - a.y_sp;
    let mut t_min = 0.0_f64;
    let mut t_max = 1.0_f64;

    if !clip_axis(
        dx,
        a.x_sp,
        rect.min_x_sp,
        rect.max_x_sp,
        &mut t_min,
        &mut t_max,
    ) {
        return false;
    }
    if !clip_axis(
        dy,
        a.y_sp,
        rect.min_y_sp,
        rect.max_y_sp,
        &mut t_min,
        &mut t_max,
    ) {
        return false;
    }
    t_min <= t_max
}

fn clip_axis(
    delta: f64,
    origin: f64,
    min_bound: f64,
    max_bound: f64,
    t_min: &mut f64,
    t_max: &mut f64,
) -> bool {
    if delta.abs() <= EPSILON_SP {
        return origin >= min_bound && origin <= max_bound;
    }
    let inv = 1.0 / delta;
    let mut t1 = (min_bound - origin) * inv;
    let mut t2 = (max_bound - origin) * inv;
    if t1 > t2 {
        std::mem::swap(&mut t1, &mut t2);
    }
    *t_min = t_min.max(t1);
    *t_max = t_max.min(t2);
    *t_min <= *t_max
}

fn fnv1a_feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_feed_u8(hash: &mut u64, value: u8) {
    fnv1a_feed_bytes(hash, &[value]);
}

fn fnv1a_feed_u32(hash: &mut u64, value: u32) {
    fnv1a_feed_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_feed_u64(hash: &mut u64, value: u64) {
    fnv1a_feed_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_feed_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0_f64 } else { value };
    fnv1a_feed_bytes(hash, &normalized.to_le_bytes());
}

fn fnv1a_feed_point(hash: &mut u64, pt: PointSp) {
    fnv1a_feed_f64(hash, pt.x_sp);
    fnv1a_feed_f64(hash, pt.y_sp);
}

fn fnv1a_feed_arc(hash: &mut u64, arc: &CubicBezierArc) {
    fnv1a_feed_point(hash, arc.p0);
    fnv1a_feed_point(hash, arc.p1);
    fnv1a_feed_point(hash, arc.p2);
    fnv1a_feed_point(hash, arc.p3);
}

fn fnv1a_feed_bbox(hash: &mut u64, bbox: BoundingBoxSp) {
    fnv1a_feed_f64(hash, bbox.min_x_sp);
    fnv1a_feed_f64(hash, bbox.min_y_sp);
    fnv1a_feed_f64(hash, bbox.max_x_sp);
    fnv1a_feed_f64(hash, bbox.max_y_sp);
}

fn fnv1a_feed_avoidance(hash: &mut u64, avoidance: &AvoidanceResult) {
    let env = &avoidance.envelope;
    let kind_tag = match env.kind {
        CurveKind::Tie => 1_u8,
        CurveKind::Slur => 2_u8,
    };
    let dir_tag = match env.direction {
        ArcDirection::Above => 1_u8,
        ArcDirection::Below => 2_u8,
    };
    fnv1a_feed_u8(hash, kind_tag);
    fnv1a_feed_u8(hash, dir_tag);
    fnv1a_feed_arc(hash, &env.outer_arc);
    fnv1a_feed_arc(hash, &env.inner_arc);
    fnv1a_feed_arc(hash, &env.center_arc);
    fnv1a_feed_point(hash, env.start_endpoint);
    fnv1a_feed_point(hash, env.end_endpoint);
    fnv1a_feed_f64(hash, env.span_sp);
    fnv1a_feed_f64(hash, env.base_arc_height_sp);
    fnv1a_feed_f64(hash, env.effective_arc_height_sp);
    fnv1a_feed_f64(hash, env.mid_thickness_sp);
    fnv1a_feed_f64(hash, env.tip_thickness_sp);
    fnv1a_feed_bbox(hash, env.bounding_box);
    fnv1a_feed_u8(hash, avoidance.avoidance_rounds_applied);
    fnv1a_feed_f64(hash, avoidance.total_lift_sp);
    fnv1a_feed_u8(hash, u8::from(avoidance.collision_resolved));
    fnv1a_feed_u64(hash, avoidance.initial_colliding_ids.len() as u64);
    for &id in &avoidance.initial_colliding_ids {
        fnv1a_feed_u64(hash, id);
    }
    fnv1a_feed_u64(hash, avoidance.remaining_colliding_ids.len() as u64);
    for &id in &avoidance.remaining_colliding_ids {
        fnv1a_feed_u64(hash, id);
    }
}

fn fnv1a_feed_split_segment(hash: &mut u64, segment: &SplitSegmentResult) {
    let seg_tag = match segment.segment_kind {
        SystemBreakSegmentKind::OutgoingSystemTail => 1_u8,
        SystemBreakSegmentKind::IncomingSystemHead => 2_u8,
    };
    fnv1a_feed_u8(hash, seg_tag);
    fnv1a_feed_u32(hash, segment.system_index);
    fnv1a_feed_avoidance(hash, &segment.avoidance);
}

#[cfg(test)]
mod tests;
