use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArcKind {
    Slur,
    Phrase,
    LaissezVibrer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArcSide {
    Above,
    Below,
}

impl ArcSide {
    fn label_zh(self) -> &'static str {
        match self {
            Self::Above => "上方",
            Self::Below => "下方",
        }
    }

    fn sign(self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorPlacement {
    Notehead,
    StemTip,
    BeamEdge,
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
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect2D {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Rect2D {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Flag,
    Beam,
    Accidental,
    Articulation,
    Rest,
}

impl ObstacleKind {
    fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头",
            Self::Stem => "符干",
            Self::Flag => "符尾",
            Self::Beam => "符梁",
            Self::Accidental => "变音记号",
            Self::Articulation => "奏法记号",
            Self::Rest => "休止符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleBox {
    pub id: u64,
    pub kind: ObstacleKind,
    pub bounds: Rect2D,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteAnchor {
    pub note_id: u64,
    pub tick: u64,
    pub staff_index: u16,
    pub voice_index: u8,
    pub measure_index: u32,
    pub notehead_center: Point2D,
    pub stem_direction: StemDirection,
    pub stem_tip: Option<Point2D>,
    pub has_flag: bool,
    pub has_beam: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcAnchorSpec {
    pub note_id: u64,
    pub placement: AnchorPlacement,
    pub point: Point2D,
    pub horizontal_offset: f64,
    pub vertical_clearance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierArc {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezierArc {
    pub fn is_finite(self) -> bool {
        self.p0.is_finite() && self.p1.is_finite() && self.p2.is_finite() && self.p3.is_finite()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurPhraseArcSpec {
    pub id: u64,
    pub kind: ArcKind,
    pub side: ArcSide,
    pub start_anchor: ArcAnchorSpec,
    pub end_anchor: ArcAnchorSpec,
    pub curve: CubicBezierArc,
    pub apex_height: f64,
    pub thickness_mid: f64,
    pub thickness_tip: f64,
    pub avoid_stems: bool,
    pub nesting_level: u8,
    pub parent_arc_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcValidationConfig {
    pub min_horizontal_span: f64,
    pub max_horizontal_span: f64,
    pub min_slur_apex_height: f64,
    pub max_slur_apex_height: f64,
    pub min_phrase_apex_height: f64,
    pub max_phrase_apex_height: f64,
    pub min_thickness_mid: f64,
    pub min_thickness_tip: f64,
    pub min_notehead_clearance: f64,
    pub min_stem_clearance: f64,
    pub min_flag_clearance: f64,
    pub min_beam_clearance: f64,
    pub min_nested_arc_gap: f64,
    pub max_slope_ratio: f64,
    pub max_nesting_depth: u8,
    pub bezier_sample_steps: usize,
    pub endpoint_tolerance: f64,
}

impl Default for ArcValidationConfig {
    fn default() -> Self {
        Self {
            min_horizontal_span: 0.75,
            max_horizontal_span: 96.0,
            min_slur_apex_height: 0.65,
            max_slur_apex_height: 4.5,
            min_phrase_apex_height: 1.1,
            max_phrase_apex_height: 7.5,
            min_thickness_mid: 0.22,
            min_thickness_tip: 0.08,
            min_notehead_clearance: 0.25,
            min_stem_clearance: 0.35,
            min_flag_clearance: 0.45,
            min_beam_clearance: 0.35,
            min_nested_arc_gap: 0.5,
            max_slope_ratio: 1.25,
            max_nesting_depth: 4,
            bezier_sample_steps: 24,
            endpoint_tolerance: 0.05,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionViolation {
    pub arc_id: u64,
    pub obstacle_id: u64,
    pub obstacle_kind: ObstacleKind,
    pub min_distance: f64,
    pub required_clearance: f64,
    pub sample_t: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArcSpecError {
    InvalidConfig {
        detail: String,
    },
    InvalidCoordinate {
        arc_id: u64,
        label: &'static str,
    },
    DuplicateArcId {
        arc_id: u64,
    },
    AnchorNoteNotFound {
        arc_id: u64,
        note_id: u64,
    },
    InvalidAnchorOrder {
        arc_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    CrossStaffAnchor {
        arc_id: u64,
        start_staff: u16,
        end_staff: u16,
    },
    EndpointMismatch {
        arc_id: u64,
        label: &'static str,
        distance: f64,
        tolerance: f64,
    },
    InvalidHorizontalSpan {
        arc_id: u64,
        span: f64,
        min_span: f64,
        max_span: f64,
    },
    InvalidApexHeight {
        arc_id: u64,
        height: f64,
        min_height: f64,
        max_height: f64,
    },
    InvalidThickness {
        arc_id: u64,
        thickness_mid: f64,
        thickness_tip: f64,
    },
    ExcessiveSlope {
        arc_id: u64,
        slope: f64,
        max_slope: f64,
    },
    ControlPointOutOfSide {
        arc_id: u64,
        control_label: &'static str,
    },
    NonConcaveCurvature {
        arc_id: u64,
        sample_t: f64,
    },
    StemSideConflict {
        arc_id: u64,
        note_id: u64,
        side_label: &'static str,
    },
    ObstacleCollision {
        arc_id: u64,
        obstacle_id: u64,
        kind_label: &'static str,
        distance: f64,
        required: f64,
    },
    NestingDepthExceeded {
        arc_id: u64,
        depth: u8,
        max_depth: u8,
    },
    ParentArcMissing {
        arc_id: u64,
        parent_id: u64,
    },
    ParentKindMismatch {
        arc_id: u64,
        parent_id: u64,
    },
    NestedArcGapInsufficient {
        arc_id: u64,
        parent_id: u64,
        gap: f64,
        required: f64,
    },
}

impl fmt::Display for ArcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => {
                write!(f, "弧线校验配置无效：{detail}")
            }
            Self::InvalidCoordinate { arc_id, label } => {
                write!(f, "弧线 {arc_id} 的{label}坐标非法或非有限值")
            }
            Self::DuplicateArcId { arc_id } => {
                write!(f, "存在重复的弧线标识：{arc_id}")
            }
            Self::AnchorNoteNotFound { arc_id, note_id } => {
                write!(f, "弧线 {arc_id} 引用的锚点音符 {note_id} 不存在")
            }
            Self::InvalidAnchorOrder {
                arc_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 起止音符时值顺序非法：起点 {start_tick}，终点 {end_tick}"
                )
            }
            Self::CrossStaffAnchor {
                arc_id,
                start_staff,
                end_staff,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 起止音符跨谱表不匹配：起始谱表 {start_staff}，结束谱表 {end_staff}"
                )
            }
            Self::EndpointMismatch {
                arc_id,
                label,
                distance,
                tolerance,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 的{label}端点与锚点偏差过大：距离 {distance:.3}，允许阈值 {tolerance:.3}"
                )
            }
            Self::InvalidHorizontalSpan {
                arc_id,
                span,
                min_span,
                max_span,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 水平跨度越界：当前 {span:.3}，允许范围 [{min_span:.3}, {max_span:.3}]"
                )
            }
            Self::InvalidApexHeight {
                arc_id,
                height,
                min_height,
                max_height,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 弧高越界：当前 {height:.3}，允许范围 [{min_height:.3}, {max_height:.3}]"
                )
            }
            Self::InvalidThickness {
                arc_id,
                thickness_mid,
                thickness_tip,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 线宽参数非法：中段 {thickness_mid:.3}，端尖 {thickness_tip:.3}"
                )
            }
            Self::ExcessiveSlope {
                arc_id,
                slope,
                max_slope,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 起止连线斜率过大：当前 {slope:.3}，上限 {max_slope:.3}"
                )
            }
            Self::ControlPointOutOfSide {
                arc_id,
                control_label,
            } => {
                write!(f, "弧线 {arc_id} 的控制点 {control_label} 偏离期望弧向侧")
            }
            Self::NonConcaveCurvature { arc_id, sample_t } => {
                write!(f, "弧线 {arc_id} 在参数位置 {sample_t:.2} 出现反向曲率拐点")
            }
            Self::StemSideConflict {
                arc_id,
                note_id,
                side_label,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 位于{side_label}但与音符 {note_id} 符干避让规则冲突"
                )
            }
            Self::ObstacleCollision {
                arc_id,
                obstacle_id,
                kind_label,
                distance,
                required,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 与{kind_label}障碍物 {obstacle_id} 间距不足：当前 {distance:.3}，要求至少 {required:.3}"
                )
            }
            Self::NestingDepthExceeded {
                arc_id,
                depth,
                max_depth,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 嵌套层级超出上限：当前 {depth}，最大允许 {max_depth}"
                )
            }
            Self::ParentArcMissing { arc_id, parent_id } => {
                write!(f, "弧线 {arc_id} 指定的父级弧线 {parent_id} 不存在")
            }
            Self::ParentKindMismatch { arc_id, parent_id } => {
                write!(f, "弧线 {arc_id} 的父级弧线 {parent_id} 类型不兼容")
            }
            Self::NestedArcGapInsufficient {
                arc_id,
                parent_id,
                gap,
                required,
            } => {
                write!(
                    f,
                    "弧线 {arc_id} 与父级弧线 {parent_id} 间距不足：当前 {gap:.3}，要求至少 {required:.3}"
                )
            }
        }
    }
}

impl std::error::Error for ArcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcMetrics {
    pub arc_id: u64,
    pub horizontal_span: f64,
    pub chord_slope: f64,
    pub sampled_apex_height: f64,
    pub max_curvature: f64,
    pub estimated_length: f64,
    pub min_obstacle_clearance: Option<f64>,
    pub recommended_apex_height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArcValidationReport {
    pub validated_count: usize,
    pub metrics_by_arc: BTreeMap<u64, ArcMetrics>,
    pub collisions: Vec<CollisionViolation>,
    pub errors: Vec<ArcSpecError>,
    pub arc_order: BTreeSet<u64>,
}

impl ArcValidationReport {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty() && self.collisions.is_empty()
    }
}

pub fn validate_config(config: &ArcValidationConfig) -> Result<(), ArcSpecError> {
    if !config.min_horizontal_span.is_finite()
        || !config.max_horizontal_span.is_finite()
        || config.min_horizontal_span <= 0.0
        || config.max_horizontal_span < config.min_horizontal_span
    {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("水平跨度范围必须为有限正数且上限不小于下限"),
        });
    }
    if !config.min_slur_apex_height.is_finite()
        || !config.max_slur_apex_height.is_finite()
        || config.min_slur_apex_height <= 0.0
        || config.max_slur_apex_height < config.min_slur_apex_height
    {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("连线弧高范围必须为有限正数且上限不小于下限"),
        });
    }
    if !config.min_phrase_apex_height.is_finite()
        || !config.max_phrase_apex_height.is_finite()
        || config.min_phrase_apex_height <= 0.0
        || config.max_phrase_apex_height < config.min_phrase_apex_height
    {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("乐句弧高范围必须为有限正数且上限不小于下限"),
        });
    }
    if !config.min_thickness_mid.is_finite()
        || !config.min_thickness_tip.is_finite()
        || config.min_thickness_tip <= 0.0
        || config.min_thickness_mid < config.min_thickness_tip
    {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("弧线线宽下限必须为有限正数且中段不小于端尖"),
        });
    }
    if !config.min_notehead_clearance.is_finite()
        || !config.min_stem_clearance.is_finite()
        || !config.min_flag_clearance.is_finite()
        || !config.min_beam_clearance.is_finite()
        || !config.min_nested_arc_gap.is_finite()
        || config.min_notehead_clearance < 0.0
        || config.min_stem_clearance < 0.0
        || config.min_flag_clearance < 0.0
        || config.min_beam_clearance < 0.0
        || config.min_nested_arc_gap <= 0.0
    {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("避让间距参数必须为有限非负数且嵌套间距为正数"),
        });
    }
    if !config.max_slope_ratio.is_finite() || config.max_slope_ratio <= 0.0 {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("最大斜率阈值必须为有限正数"),
        });
    }
    if !config.endpoint_tolerance.is_finite() || config.endpoint_tolerance < 0.0 {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("端点容差必须为有限非负数"),
        });
    }
    if config.bezier_sample_steps < 8 {
        return Err(ArcSpecError::InvalidConfig {
            detail: String::from("贝塞尔采样步数不得少于 8"),
        });
    }
    Ok(())
}

pub fn evaluate_bezier(curve: &CubicBezierArc, t: f64) -> Point2D {
    let u = 1.0 - t;
    let uu = u * u;
    let uuu = uu * u;
    let tt = t * t;
    let ttt = tt * t;
    Point2D::new(
        uuu * curve.p0.x + 3.0 * uu * t * curve.p1.x + 3.0 * u * tt * curve.p2.x + ttt * curve.p3.x,
        uuu * curve.p0.y + 3.0 * uu * t * curve.p1.y + 3.0 * u * tt * curve.p2.y + ttt * curve.p3.y,
    )
}

pub fn evaluate_bezier_first_derivative(curve: &CubicBezierArc, t: f64) -> Point2D {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    Point2D::new(
        3.0 * uu * (curve.p1.x - curve.p0.x)
            + 6.0 * u * t * (curve.p2.x - curve.p1.x)
            + 3.0 * tt * (curve.p3.x - curve.p2.x),
        3.0 * uu * (curve.p1.y - curve.p0.y)
            + 6.0 * u * t * (curve.p2.y - curve.p1.y)
            + 3.0 * tt * (curve.p3.y - curve.p2.y),
    )
}

pub fn evaluate_bezier_second_derivative(curve: &CubicBezierArc, t: f64) -> Point2D {
    let u = 1.0 - t;
    Point2D::new(
        6.0 * u * (curve.p2.x - 2.0 * curve.p1.x + curve.p0.x)
            + 6.0 * t * (curve.p3.x - 2.0 * curve.p2.x + curve.p1.x),
        6.0 * u * (curve.p2.y - 2.0 * curve.p1.y + curve.p0.y)
            + 6.0 * t * (curve.p3.y - 2.0 * curve.p2.y + curve.p1.y),
    )
}

pub fn evaluate_bezier_curvature(curve: &CubicBezierArc, t: f64) -> f64 {
    let d1 = evaluate_bezier_first_derivative(curve, t);
    let d2 = evaluate_bezier_second_derivative(curve, t);
    let cross = (d1.x * d2.y - d1.y * d2.x).abs();
    let speed_sq = d1.x * d1.x + d1.y * d1.y;
    let denom = speed_sq * speed_sq.sqrt();
    if denom <= EPSILON { 0.0 } else { cross / denom }
}

pub fn compute_recommended_apex_height(
    kind: ArcKind,
    span: f64,
    config: &ArcValidationConfig,
) -> f64 {
    let clamped_span = span.max(0.0);
    match kind {
        ArcKind::Slur => (0.65 + 0.14 * clamped_span.sqrt())
            .clamp(config.min_slur_apex_height, config.max_slur_apex_height),
        ArcKind::Phrase => (1.1 + 0.28 * clamped_span.sqrt())
            .clamp(config.min_phrase_apex_height, config.max_phrase_apex_height),
        ArcKind::LaissezVibrer => (0.65 + 0.08 * clamped_span)
            .clamp(config.min_slur_apex_height, config.max_slur_apex_height),
    }
}

pub fn build_recommended_arc_curve(
    start: Point2D,
    end: Point2D,
    side: ArcSide,
    apex_height: f64,
) -> CubicBezierArc {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt();
    let (nx, ny) = if len <= EPSILON {
        (0.0, side.sign())
    } else {
        (-dy / len * side.sign(), dx / len * side.sign())
    };
    let control_offset = (4.0 / 3.0) * apex_height;
    let p1 = Point2D::new(
        start.x + dx * 0.25 + nx * control_offset,
        start.y + dy * 0.25 + ny * control_offset,
    );
    let p2 = Point2D::new(
        start.x + dx * 0.75 + nx * control_offset,
        start.y + dy * 0.75 + ny * control_offset,
    );
    CubicBezierArc {
        p0: start,
        p1,
        p2,
        p3: end,
    }
}

pub fn point_to_rect_distance(point: Point2D, rect: &Rect2D) -> f64 {
    let dx = if point.x < rect.min_x {
        rect.min_x - point.x
    } else if point.x > rect.max_x {
        point.x - rect.max_x
    } else {
        0.0
    };
    let dy = if point.y < rect.min_y {
        rect.min_y - point.y
    } else if point.y > rect.max_y {
        point.y - rect.max_y
    } else {
        0.0
    };
    (dx * dx + dy * dy).sqrt()
}

fn required_clearance_for_obstacle(kind: ObstacleKind, config: &ArcValidationConfig) -> f64 {
    match kind {
        ObstacleKind::Notehead => config.min_notehead_clearance,
        ObstacleKind::Stem => config.min_stem_clearance,
        ObstacleKind::Flag => config.min_flag_clearance,
        ObstacleKind::Beam => config.min_beam_clearance,
        ObstacleKind::Accidental => config.min_notehead_clearance,
        ObstacleKind::Articulation => config.min_notehead_clearance,
        ObstacleKind::Rest => config.min_notehead_clearance,
    }
}

fn apex_bounds_for_kind(kind: ArcKind, config: &ArcValidationConfig) -> (f64, f64) {
    match kind {
        ArcKind::Slur | ArcKind::LaissezVibrer => {
            (config.min_slur_apex_height, config.max_slur_apex_height)
        }
        ArcKind::Phrase => (config.min_phrase_apex_height, config.max_phrase_apex_height),
    }
}

fn signed_height_from_chord(p0: Point2D, p3: Point2D, point: Point2D, side: ArcSide) -> f64 {
    let dx = p3.x - p0.x;
    let dy = p3.y - p0.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= EPSILON {
        return 0.0;
    }
    let cross = dx * (point.y - p0.y) - dy * (point.x - p0.x);
    (cross / len) * side.sign()
}

pub fn compute_stem_avoidance_lift(
    curve: &CubicBezierArc,
    side: ArcSide,
    obstacles: &[ObstacleBox],
    config: &ArcValidationConfig,
) -> f64 {
    let steps = config.bezier_sample_steps.max(8);
    let mut required_lift = 0.0_f64;
    for obstacle in obstacles {
        if !matches!(
            obstacle.kind,
            ObstacleKind::Stem | ObstacleKind::Flag | ObstacleKind::Beam
        ) || !obstacle.bounds.is_valid()
        {
            continue;
        }
        let clearance = required_clearance_for_obstacle(obstacle.kind, config);
        for step in 1..steps {
            let t = step as f64 / steps as f64;
            let sample = evaluate_bezier(curve, t);
            let within_x = sample.x >= obstacle.bounds.min_x - clearance
                && sample.x <= obstacle.bounds.max_x + clearance;
            if !within_x {
                continue;
            }
            let delta = match side {
                ArcSide::Above => (obstacle.bounds.max_y + clearance) - sample.y,
                ArcSide::Below => sample.y - (obstacle.bounds.min_y - clearance),
            };
            if delta > required_lift {
                required_lift = delta;
            }
        }
    }
    required_lift
}

fn validate_single_internal(
    arc: &SlurPhraseArcSpec,
    notes: &BTreeMap<u64, NoteAnchor>,
    obstacles: &[ObstacleBox],
    config: &ArcValidationConfig,
) -> (
    Option<ArcMetrics>,
    Vec<CollisionViolation>,
    Vec<ArcSpecError>,
) {
    let mut errors = Vec::new();
    let mut collisions = Vec::new();

    if !arc.start_anchor.point.is_finite() {
        errors.push(ArcSpecError::InvalidCoordinate {
            arc_id: arc.id,
            label: "起始锚点",
        });
    }
    if !arc.end_anchor.point.is_finite() {
        errors.push(ArcSpecError::InvalidCoordinate {
            arc_id: arc.id,
            label: "结束锚点",
        });
    }
    if !arc.curve.is_finite() {
        errors.push(ArcSpecError::InvalidCoordinate {
            arc_id: arc.id,
            label: "贝塞尔控制点",
        });
    }
    if !arc.apex_height.is_finite()
        || !arc.thickness_mid.is_finite()
        || !arc.thickness_tip.is_finite()
    {
        errors.push(ArcSpecError::InvalidThickness {
            arc_id: arc.id,
            thickness_mid: arc.thickness_mid,
            thickness_tip: arc.thickness_tip,
        });
    }

    if !errors.is_empty() {
        return (None, collisions, errors);
    }

    let start_note = notes.get(&arc.start_anchor.note_id);
    let end_note = notes.get(&arc.end_anchor.note_id);

    if start_note.is_none() {
        errors.push(ArcSpecError::AnchorNoteNotFound {
            arc_id: arc.id,
            note_id: arc.start_anchor.note_id,
        });
    }
    if end_note.is_none() && arc.end_anchor.note_id != arc.start_anchor.note_id {
        errors.push(ArcSpecError::AnchorNoteNotFound {
            arc_id: arc.id,
            note_id: arc.end_anchor.note_id,
        });
    }

    if let (Some(sn), Some(en)) = (start_note, end_note) {
        if sn.staff_index != en.staff_index {
            errors.push(ArcSpecError::CrossStaffAnchor {
                arc_id: arc.id,
                start_staff: sn.staff_index,
                end_staff: en.staff_index,
            });
        }
        if arc.kind != ArcKind::LaissezVibrer && en.tick <= sn.tick {
            errors.push(ArcSpecError::InvalidAnchorOrder {
                arc_id: arc.id,
                start_tick: sn.tick,
                end_tick: en.tick,
            });
        }
        if arc.avoid_stems && arc.start_anchor.placement == AnchorPlacement::Notehead {
            let start_conflict = matches!(
                (arc.side, sn.stem_direction),
                (ArcSide::Above, StemDirection::Up) | (ArcSide::Below, StemDirection::Down)
            ) && (sn.has_flag || sn.has_beam);
            if start_conflict {
                errors.push(ArcSpecError::StemSideConflict {
                    arc_id: arc.id,
                    note_id: sn.note_id,
                    side_label: arc.side.label_zh(),
                });
            }
        }
        if arc.avoid_stems
            && arc.end_anchor.placement == AnchorPlacement::Notehead
            && en.note_id != sn.note_id
        {
            let end_conflict = matches!(
                (arc.side, en.stem_direction),
                (ArcSide::Above, StemDirection::Up) | (ArcSide::Below, StemDirection::Down)
            ) && (en.has_flag || en.has_beam);
            if end_conflict {
                errors.push(ArcSpecError::StemSideConflict {
                    arc_id: arc.id,
                    note_id: en.note_id,
                    side_label: arc.side.label_zh(),
                });
            }
        }
    }

    let start_dist = arc.curve.p0.distance_to(arc.start_anchor.point);
    if start_dist > config.endpoint_tolerance {
        errors.push(ArcSpecError::EndpointMismatch {
            arc_id: arc.id,
            label: "起始",
            distance: start_dist,
            tolerance: config.endpoint_tolerance,
        });
    }
    let end_dist = arc.curve.p3.distance_to(arc.end_anchor.point);
    if end_dist > config.endpoint_tolerance {
        errors.push(ArcSpecError::EndpointMismatch {
            arc_id: arc.id,
            label: "结束",
            distance: end_dist,
            tolerance: config.endpoint_tolerance,
        });
    }

    let span = (arc.curve.p3.x - arc.curve.p0.x).abs();
    if span < config.min_horizontal_span || span > config.max_horizontal_span {
        errors.push(ArcSpecError::InvalidHorizontalSpan {
            arc_id: arc.id,
            span,
            min_span: config.min_horizontal_span,
            max_span: config.max_horizontal_span,
        });
    }

    let slope = if span <= EPSILON {
        f64::INFINITY
    } else {
        (arc.curve.p3.y - arc.curve.p0.y).abs() / span
    };
    if slope > config.max_slope_ratio {
        errors.push(ArcSpecError::ExcessiveSlope {
            arc_id: arc.id,
            slope,
            max_slope: config.max_slope_ratio,
        });
    }

    if arc.thickness_tip < config.min_thickness_tip
        || arc.thickness_mid < config.min_thickness_mid
        || arc.thickness_mid < arc.thickness_tip
    {
        errors.push(ArcSpecError::InvalidThickness {
            arc_id: arc.id,
            thickness_mid: arc.thickness_mid,
            thickness_tip: arc.thickness_tip,
        });
    }

    let (min_apex, max_apex) = apex_bounds_for_kind(arc.kind, config);
    if arc.apex_height < min_apex || arc.apex_height > max_apex {
        errors.push(ArcSpecError::InvalidApexHeight {
            arc_id: arc.id,
            height: arc.apex_height,
            min_height: min_apex,
            max_height: max_apex,
        });
    }

    let p1_height = signed_height_from_chord(arc.curve.p0, arc.curve.p3, arc.curve.p1, arc.side);
    if p1_height <= 0.0 {
        errors.push(ArcSpecError::ControlPointOutOfSide {
            arc_id: arc.id,
            control_label: "P1",
        });
    }
    let p2_height = signed_height_from_chord(arc.curve.p0, arc.curve.p3, arc.curve.p2, arc.side);
    if p2_height <= 0.0 {
        errors.push(ArcSpecError::ControlPointOutOfSide {
            arc_id: arc.id,
            control_label: "P2",
        });
    }

    if arc.nesting_level > config.max_nesting_depth {
        errors.push(ArcSpecError::NestingDepthExceeded {
            arc_id: arc.id,
            depth: arc.nesting_level,
            max_depth: config.max_nesting_depth,
        });
    }

    let steps = config.bezier_sample_steps;
    let dx = arc.curve.p3.x - arc.curve.p0.x;
    let dy = arc.curve.p3.y - arc.curve.p0.y;
    let chord_len = (dx * dx + dy * dy).sqrt();
    let (normal_x, normal_y) = if chord_len <= EPSILON {
        (0.0, arc.side.sign())
    } else {
        (
            -dy / chord_len * arc.side.sign(),
            dx / chord_len * arc.side.sign(),
        )
    };

    let mut prev_point = arc.curve.p0;
    let mut estimated_length = 0.0_f64;
    let mut sampled_apex_height = 0.0_f64;
    let mut max_curvature = 0.0_f64;
    let mut recorded_curvature_error = false;
    let mut min_obstacle_clearance: Option<f64> = None;

    for step in 1..=steps {
        let t = step as f64 / steps as f64;
        let pt = evaluate_bezier(&arc.curve, t);
        estimated_length += prev_point.distance_to(pt);
        prev_point = pt;

        let h = signed_height_from_chord(arc.curve.p0, arc.curve.p3, pt, arc.side);
        if h > sampled_apex_height {
            sampled_apex_height = h;
        }
        let k = evaluate_bezier_curvature(&arc.curve, t);
        if k > max_curvature {
            max_curvature = k;
        }

        if !recorded_curvature_error && (0.15..=0.85).contains(&t) {
            let d2 = evaluate_bezier_second_derivative(&arc.curve, t);
            let normal_acc = d2.x * normal_x + d2.y * normal_y;
            if normal_acc > EPSILON {
                errors.push(ArcSpecError::NonConcaveCurvature {
                    arc_id: arc.id,
                    sample_t: t,
                });
                recorded_curvature_error = true;
            }
        }
    }

    for obstacle in obstacles {
        if !obstacle.bounds.is_valid() {
            continue;
        }
        let required = required_clearance_for_obstacle(obstacle.kind, config);
        let mut closest_dist = f64::INFINITY;
        let mut closest_t = 0.0;
        for step in 1..steps {
            let t = step as f64 / steps as f64;
            let pt = evaluate_bezier(&arc.curve, t);
            let dist = point_to_rect_distance(pt, &obstacle.bounds);
            if dist < closest_dist {
                closest_dist = dist;
                closest_t = t;
            }
        }
        if closest_dist.is_finite() {
            min_obstacle_clearance = Some(match min_obstacle_clearance {
                Some(current) => current.min(closest_dist),
                None => closest_dist,
            });
            if closest_dist < required {
                collisions.push(CollisionViolation {
                    arc_id: arc.id,
                    obstacle_id: obstacle.id,
                    obstacle_kind: obstacle.kind,
                    min_distance: closest_dist,
                    required_clearance: required,
                    sample_t: closest_t,
                });
                errors.push(ArcSpecError::ObstacleCollision {
                    arc_id: arc.id,
                    obstacle_id: obstacle.id,
                    kind_label: obstacle.kind.label_zh(),
                    distance: closest_dist,
                    required,
                });
            }
        }
    }

    let metrics = ArcMetrics {
        arc_id: arc.id,
        horizontal_span: span,
        chord_slope: slope,
        sampled_apex_height,
        max_curvature,
        estimated_length,
        min_obstacle_clearance,
        recommended_apex_height: compute_recommended_apex_height(arc.kind, span, config),
    };

    (Some(metrics), collisions, errors)
}

pub fn validate_arc_spec(
    arc: &SlurPhraseArcSpec,
    notes: &BTreeMap<u64, NoteAnchor>,
    obstacles: &[ObstacleBox],
    config: &ArcValidationConfig,
) -> Result<ArcMetrics, Vec<ArcSpecError>> {
    if let Err(cfg_err) = validate_config(config) {
        return Err(vec![cfg_err]);
    }
    let (metrics, _collisions, errors) = validate_single_internal(arc, notes, obstacles, config);
    if errors.is_empty() {
        match metrics {
            Some(m) => Ok(m),
            None => Err(vec![ArcSpecError::InvalidCoordinate {
                arc_id: arc.id,
                label: "曲线",
            }]),
        }
    } else {
        Err(errors)
    }
}

pub fn validate_arc_collection(
    arcs: &[SlurPhraseArcSpec],
    notes: &BTreeMap<u64, NoteAnchor>,
    obstacles: &[ObstacleBox],
    config: &ArcValidationConfig,
) -> ArcValidationReport {
    let mut metrics_by_arc = BTreeMap::new();
    let mut collisions = Vec::new();
    let mut errors = Vec::new();
    let mut arc_order = BTreeSet::new();
    let mut arc_map = BTreeMap::new();

    if let Err(cfg_err) = validate_config(config) {
        errors.push(cfg_err);
        return ArcValidationReport {
            validated_count: 0,
            metrics_by_arc,
            collisions,
            errors,
            arc_order,
        };
    }

    for arc in arcs {
        if !arc_order.insert(arc.id) {
            errors.push(ArcSpecError::DuplicateArcId { arc_id: arc.id });
            continue;
        }
        arc_map.insert(arc.id, arc);
    }

    for arc in arc_map.values() {
        let (metrics, arc_collisions, arc_errors) =
            validate_single_internal(arc, notes, obstacles, config);
        if let Some(m) = metrics {
            metrics_by_arc.insert(arc.id, m);
        }
        collisions.extend(arc_collisions);
        errors.extend(arc_errors);

        if let Some(parent_id) = arc.parent_arc_id {
            match arc_map.get(&parent_id) {
                None => {
                    errors.push(ArcSpecError::ParentArcMissing {
                        arc_id: arc.id,
                        parent_id,
                    });
                }
                Some(parent) => {
                    if parent.side != arc.side || parent.kind == ArcKind::LaissezVibrer {
                        errors.push(ArcSpecError::ParentKindMismatch {
                            arc_id: arc.id,
                            parent_id,
                        });
                    } else {
                        let parent_mid = evaluate_bezier(&parent.curve, 0.5);
                        let child_mid = evaluate_bezier(&arc.curve, 0.5);
                        let gap = (parent_mid.y - child_mid.y) * arc.side.sign();
                        if gap < config.min_nested_arc_gap {
                            errors.push(ArcSpecError::NestedArcGapInsufficient {
                                arc_id: arc.id,
                                parent_id,
                                gap,
                                required: config.min_nested_arc_gap,
                            });
                        }
                    }
                }
            }
        }
    }

    ArcValidationReport {
        validated_count: arc_map.len(),
        metrics_by_arc,
        collisions,
        errors,
        arc_order,
    }
}

#[cfg(test)]
mod tests;
