use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const DEFAULT_SAMPLE_SEGMENTS: usize = 24;
const DEFAULT_TIP_THICKNESS_SP: f64 = 0.06;
const DEFAULT_MID_THICKNESS_SP: f64 = 0.18;
const DEFAULT_MIN_ARCH_HEIGHT_SP: f64 = 0.55;
const DEFAULT_MAX_ARCH_HEIGHT_SP: f64 = 6.0;
const DEFAULT_MAX_LIFT_SP: f64 = 4.5;
const DEFAULT_LIFT_STEP_SP: f64 = 0.20;
const DEFAULT_MAX_ITERATIONS: usize = 32;
const DEFAULT_TIE_BASE_CLEARANCE_SP: f64 = 0.22;
const DEFAULT_SLUR_BASE_CLEARANCE_SP: f64 = 0.28;
const DEFAULT_PHRASING_BASE_CLEARANCE_SP: f64 = 0.42;
const DEFAULT_NESTING_GAP_SP: f64 = 0.35;
const DEFAULT_ENDPOINT_LIFT_RATIO: f64 = 0.25;
const DEFAULT_SPLIT_LEAD_IN_SP: f64 = 0.50;
const DEFAULT_SPLIT_TAIL_OUT_SP: f64 = 0.60;
const MIN_SPAN_WIDTH_SP: f64 = 0.25;
const DEFAULT_STAFF_SPACING_SP: f64 = 1.0;
const EPSILON_SP: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SlurTieSpecError {
    EmptyId {
        field: &'static str,
    },
    DuplicateId {
        id: String,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidRange {
        field: &'static str,
        detail: String,
    },
    InvalidSampleSegments {
        value: usize,
    },
    InvalidMaxIterations {
        value: usize,
    },
    InvalidStaffLineCount {
        value: usize,
    },
    InvalidSystemSpan {
        id: String,
        start_system: u32,
        end_system: u32,
    },
    MissingSplitBoundary {
        id: String,
        field: &'static str,
    },
    InvalidSplitBoundary {
        id: String,
        detail: String,
    },
    SpanTooShort {
        id: String,
        width_sp: f64,
    },
}

impl fmt::Display for SlurTieSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { field } => write!(f, "字段 {field} 的标识不能为空"),
            Self::DuplicateId { id } => write!(f, "存在重复的曲线或障碍标识：{id}"),
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidRange { field, detail } => write!(f, "字段 {field} 范围非法：{detail}"),
            Self::InvalidSampleSegments { value } => {
                write!(f, "贝塞尔采样分段数非法：{value}，至少需要 4 段")
            }
            Self::InvalidMaxIterations { value } => {
                write!(f, "避让迭代次数上限非法：{value}，必须大于 0")
            }
            Self::InvalidStaffLineCount { value } => {
                write!(f, "谱线数量非法：{value}，必须在 1 到 12 之间")
            }
            Self::InvalidSystemSpan {
                id,
                start_system,
                end_system,
            } => write!(
                f,
                "曲线 {id} 跨谱行范围非法：起始谱行 {start_system} 大于结束谱行 {end_system}"
            ),
            Self::MissingSplitBoundary { id, field } => {
                write!(f, "跨谱行曲线 {id} 缺少拆分边界字段：{field}")
            }
            Self::InvalidSplitBoundary { id, detail } => {
                write!(f, "跨谱行曲线 {id} 拆分边界非法：{detail}")
            }
            Self::SpanTooShort { id, width_sp } => {
                write!(
                    f,
                    "曲线 {id} 水平跨度过短：{width_sp:.3} sp，小于最小阈值 {MIN_SPAN_WIDTH_SP:.2} sp"
                )
            }
        }
    }
}

impl Error for SlurTieSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl Point2D {
    pub fn new(x_sp: f64, y_sp: f64) -> Result<Self, SlurTieSpecError> {
        ensure_finite(x_sp, "x_sp")?;
        ensure_finite(y_sp, "y_sp")?;
        Ok(Self { x_sp, y_sp })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub min_x_sp: f64,
    pub max_x_sp: f64,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
}

impl RectSp {
    pub fn new(
        min_x_sp: f64,
        max_x_sp: f64,
        min_y_sp: f64,
        max_y_sp: f64,
    ) -> Result<Self, SlurTieSpecError> {
        ensure_finite(min_x_sp, "min_x_sp")?;
        ensure_finite(max_x_sp, "max_x_sp")?;
        ensure_finite(min_y_sp, "min_y_sp")?;
        ensure_finite(max_y_sp, "max_y_sp")?;
        if min_x_sp > max_x_sp {
            return Err(SlurTieSpecError::InvalidRange {
                field: "x_sp",
                detail: format!("最小值 {min_x_sp:.3} 大于最大值 {max_x_sp:.3}"),
            });
        }
        if min_y_sp > max_y_sp {
            return Err(SlurTieSpecError::InvalidRange {
                field: "y_sp",
                detail: format!("最小值 {min_y_sp:.3} 大于最大值 {max_y_sp:.3}"),
            });
        }
        Ok(Self {
            min_x_sp,
            max_x_sp,
            min_y_sp,
            max_y_sp,
        })
    }

    pub fn expanded(self, margin_sp: f64) -> Self {
        Self {
            min_x_sp: self.min_x_sp - margin_sp,
            max_x_sp: self.max_x_sp + margin_sp,
            min_y_sp: self.min_y_sp - margin_sp,
            max_y_sp: self.max_y_sp + margin_sp,
        }
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x_sp <= other.max_x_sp
            && self.max_x_sp >= other.min_x_sp
            && self.min_y_sp <= other.max_y_sp
            && self.max_y_sp >= other.min_y_sp
    }

    pub fn width(self) -> f64 {
        self.max_x_sp - self.min_x_sp
    }

    pub fn height(self) -> f64 {
        self.max_y_sp - self.min_y_sp
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Tie,
    Slur,
    PhrasingSlur,
}

impl CurveKind {
    pub fn resolution_rank(self) -> u8 {
        match self {
            Self::Tie => 0,
            Self::Slur => 1,
            Self::PhrasingSlur => 2,
        }
    }

    pub fn base_clearance_sp(self, config: &CollisionConfig) -> f64 {
        match self {
            Self::Tie => config.tie_base_clearance_sp,
            Self::Slur => config.slur_base_clearance_sp,
            Self::PhrasingSlur => config.phrasing_base_clearance_sp,
        }
    }

    fn arch_ratio(self) -> f64 {
        match self {
            Self::Tie => 0.14,
            Self::Slur => 0.20,
            Self::PhrasingSlur => 0.24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArcDirection {
    Above,
    Below,
}

impl ArcDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Accidental,
    Flag,
    Beam,
    StaffLine,
    Barline,
    Lyric,
    Articulation,
    OtherCurve,
}

impl ObstacleKind {
    pub fn extra_clearance_sp(self) -> f64 {
        match self {
            Self::Notehead => 0.18,
            Self::Stem => 0.14,
            Self::Accidental => 0.22,
            Self::Flag => 0.20,
            Self::Beam => 0.24,
            Self::StaffLine => 0.10,
            Self::Barline => 0.08,
            Self::Lyric => 0.28,
            Self::Articulation => 0.22,
            Self::OtherCurve => 0.26,
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            Self::Notehead => 10,
            Self::Accidental => 9,
            Self::Lyric => 9,
            Self::Articulation => 8,
            Self::Beam => 8,
            Self::Flag => 7,
            Self::Stem => 7,
            Self::OtherCurve => 6,
            Self::StaffLine => 4,
            Self::Barline => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Obstacle {
    pub id: String,
    pub kind: ObstacleKind,
    pub bounds: RectSp,
    pub staff_index: u32,
    pub system_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezier {
    pub fn eval(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let tt = t * t;
        let uu = u * u;
        let uuu = uu * u;
        let ttt = tt * t;
        Point2D {
            x_sp: uuu * self.p0.x_sp
                + 3.0 * uu * t * self.p1.x_sp
                + 3.0 * u * tt * self.p2.x_sp
                + ttt * self.p3.x_sp,
            y_sp: uuu * self.p0.y_sp
                + 3.0 * uu * t * self.p1.y_sp
                + 3.0 * u * tt * self.p2.y_sp
                + ttt * self.p3.y_sp,
        }
    }

    pub fn derivative(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        Point2D {
            x_sp: 3.0 * u * u * (self.p1.x_sp - self.p0.x_sp)
                + 6.0 * u * t * (self.p2.x_sp - self.p1.x_sp)
                + 3.0 * t * t * (self.p3.x_sp - self.p2.x_sp),
            y_sp: 3.0 * u * u * (self.p1.y_sp - self.p0.y_sp)
                + 6.0 * u * t * (self.p2.y_sp - self.p1.y_sp)
                + 3.0 * t * t * (self.p3.y_sp - self.p2.y_sp),
        }
    }

    pub fn thickness_at(t: f64, tip_thickness_sp: f64, mid_thickness_sp: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        let weight = 4.0 * clamped_t * (1.0 - clamped_t);
        tip_thickness_sp + (mid_thickness_sp - tip_thickness_sp) * weight
    }

    pub fn sample_points(self, segments: usize) -> Vec<Point2D> {
        let count = segments.max(1);
        let mut points = Vec::with_capacity(count + 1);
        for idx in 0..=count {
            let t = idx as f64 / count as f64;
            points.push(self.eval(t));
        }
        points
    }

    pub fn bounding_box(self, segments: usize, mid_thickness_sp: f64) -> RectSp {
        let half_t = (mid_thickness_sp.max(0.0)) * 0.5;
        let samples = self.sample_points(segments);
        let mut min_x = self.p0.x_sp;
        let mut max_x = self.p0.x_sp;
        let mut min_y = self.p0.y_sp;
        let mut max_y = self.p0.y_sp;
        for pt in samples {
            min_x = min_x.min(pt.x_sp);
            max_x = max_x.max(pt.x_sp);
            min_y = min_y.min(pt.y_sp - half_t);
            max_y = max_y.max(pt.y_sp + half_t);
        }
        RectSp {
            min_x_sp: min_x,
            max_x_sp: max_x,
            min_y_sp: min_y,
            max_y_sp: max_y,
        }
    }

    pub fn arch_height_sp(self) -> f64 {
        let mid_chord_y = (self.p0.y_sp + self.p3.y_sp) * 0.5;
        let mid_curve = self.eval(0.5);
        (mid_curve.y_sp - mid_chord_y).abs()
    }

    pub fn apply_vertical_lift(
        self,
        direction: ArcDirection,
        lift_sp: f64,
        endpoint_lift_ratio: f64,
    ) -> Self {
        let sign = direction.sign();
        let ctrl_delta = sign * lift_sp;
        let end_delta = sign * lift_sp * endpoint_lift_ratio.clamp(0.0, 0.6);
        Self {
            p0: Point2D {
                x_sp: self.p0.x_sp,
                y_sp: self.p0.y_sp + end_delta,
            },
            p1: Point2D {
                x_sp: self.p1.x_sp,
                y_sp: self.p1.y_sp + ctrl_delta,
            },
            p2: Point2D {
                x_sp: self.p2.x_sp,
                y_sp: self.p2.y_sp + ctrl_delta,
            },
            p3: Point2D {
                x_sp: self.p3.x_sp,
                y_sp: self.p3.y_sp + end_delta,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieSpanRequest {
    pub id: String,
    pub kind: CurveKind,
    pub staff_index: u32,
    pub start_system: u32,
    pub end_system: u32,
    pub start: Point2D,
    pub end: Point2D,
    pub direction: ArcDirection,
    pub nesting_depth: u32,
    pub voice_index: u32,
    pub crosses_barline: bool,
    pub barline_x_sp: Option<f64>,
    pub start_system_end_x_sp: Option<f64>,
    pub end_system_start_x_sp: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionConfig {
    pub sample_segments: usize,
    pub tip_thickness_sp: f64,
    pub mid_thickness_sp: f64,
    pub min_arch_height_sp: f64,
    pub max_arch_height_sp: f64,
    pub max_lift_sp: f64,
    pub lift_step_sp: f64,
    pub max_iterations: usize,
    pub tie_base_clearance_sp: f64,
    pub slur_base_clearance_sp: f64,
    pub phrasing_base_clearance_sp: f64,
    pub nesting_gap_sp: f64,
    pub endpoint_lift_ratio: f64,
    pub split_lead_in_sp: f64,
    pub split_tail_out_sp: f64,
}

impl Default for CollisionConfig {
    fn default() -> Self {
        Self {
            sample_segments: DEFAULT_SAMPLE_SEGMENTS,
            tip_thickness_sp: DEFAULT_TIP_THICKNESS_SP,
            mid_thickness_sp: DEFAULT_MID_THICKNESS_SP,
            min_arch_height_sp: DEFAULT_MIN_ARCH_HEIGHT_SP,
            max_arch_height_sp: DEFAULT_MAX_ARCH_HEIGHT_SP,
            max_lift_sp: DEFAULT_MAX_LIFT_SP,
            lift_step_sp: DEFAULT_LIFT_STEP_SP,
            max_iterations: DEFAULT_MAX_ITERATIONS,
            tie_base_clearance_sp: DEFAULT_TIE_BASE_CLEARANCE_SP,
            slur_base_clearance_sp: DEFAULT_SLUR_BASE_CLEARANCE_SP,
            phrasing_base_clearance_sp: DEFAULT_PHRASING_BASE_CLEARANCE_SP,
            nesting_gap_sp: DEFAULT_NESTING_GAP_SP,
            endpoint_lift_ratio: DEFAULT_ENDPOINT_LIFT_RATIO,
            split_lead_in_sp: DEFAULT_SPLIT_LEAD_IN_SP,
            split_tail_out_sp: DEFAULT_SPLIT_TAIL_OUT_SP,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionHit {
    pub obstacle_id: String,
    pub kind: ObstacleKind,
    pub penetration_sp: f64,
    pub sample_t: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveSegmentResult {
    pub id: String,
    pub kind: CurveKind,
    pub system_index: u32,
    pub staff_index: u32,
    pub direction: ArcDirection,
    pub nesting_depth: u32,
    pub open_left: bool,
    pub open_right: bool,
    pub bezier: CubicBezier,
    pub bounds: RectSp,
    pub applied_lift_sp: f64,
    pub iterations: usize,
    pub max_penetration_sp: f64,
    pub remaining_collisions: Vec<CollisionHit>,
    pub clamped_to_max_lift: bool,
    pub crosses_barline: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchCollisionReport {
    pub segments: Vec<CurveSegmentResult>,
    pub total_collisions_resolved: usize,
    pub total_unresolved_collisions: usize,
    pub max_applied_lift_sp: f64,
    pub digest_fnv1a64: u64,
}

pub fn validate_config(config: &CollisionConfig) -> Result<(), SlurTieSpecError> {
    if config.sample_segments < 4 {
        return Err(SlurTieSpecError::InvalidSampleSegments {
            value: config.sample_segments,
        });
    }
    if config.max_iterations == 0 {
        return Err(SlurTieSpecError::InvalidMaxIterations {
            value: config.max_iterations,
        });
    }
    ensure_non_negative_finite(config.tip_thickness_sp, "tip_thickness_sp")?;
    ensure_non_negative_finite(config.mid_thickness_sp, "mid_thickness_sp")?;
    ensure_positive_finite(config.min_arch_height_sp, "min_arch_height_sp")?;
    ensure_positive_finite(config.max_arch_height_sp, "max_arch_height_sp")?;
    if config.min_arch_height_sp > config.max_arch_height_sp {
        return Err(SlurTieSpecError::InvalidRange {
            field: "arch_height_sp",
            detail: format!(
                "最小弧高 {:.3} 大于最大弧高 {:.3}",
                config.min_arch_height_sp, config.max_arch_height_sp
            ),
        });
    }
    ensure_non_negative_finite(config.max_lift_sp, "max_lift_sp")?;
    ensure_positive_finite(config.lift_step_sp, "lift_step_sp")?;
    ensure_non_negative_finite(config.tie_base_clearance_sp, "tie_base_clearance_sp")?;
    ensure_non_negative_finite(config.slur_base_clearance_sp, "slur_base_clearance_sp")?;
    ensure_non_negative_finite(
        config.phrasing_base_clearance_sp,
        "phrasing_base_clearance_sp",
    )?;
    ensure_non_negative_finite(config.nesting_gap_sp, "nesting_gap_sp")?;
    ensure_non_negative_finite(config.endpoint_lift_ratio, "endpoint_lift_ratio")?;
    if config.endpoint_lift_ratio > 0.6 {
        return Err(SlurTieSpecError::InvalidRange {
            field: "endpoint_lift_ratio",
            detail: format!(
                "端点抬升比例 {:.3} 超过上限 0.600",
                config.endpoint_lift_ratio
            ),
        });
    }
    ensure_non_negative_finite(config.split_lead_in_sp, "split_lead_in_sp")?;
    ensure_non_negative_finite(config.split_tail_out_sp, "split_tail_out_sp")?;
    Ok(())
}

pub fn build_staff_line_obstacles(
    staff_index: u32,
    system_index: u32,
    min_x_sp: f64,
    max_x_sp: f64,
    bottom_line_y_sp: f64,
    line_count: usize,
    line_thickness_sp: f64,
) -> Result<Vec<Obstacle>, SlurTieSpecError> {
    if line_count == 0 || line_count > 12 {
        return Err(SlurTieSpecError::InvalidStaffLineCount { value: line_count });
    }
    ensure_non_negative_finite(line_thickness_sp, "line_thickness_sp")?;
    ensure_finite(bottom_line_y_sp, "bottom_line_y_sp")?;
    let base_rect = RectSp::new(min_x_sp, max_x_sp, bottom_line_y_sp, bottom_line_y_sp)?;
    let half = line_thickness_sp * 0.5;
    let mut result = Vec::with_capacity(line_count);
    for idx in 0..line_count {
        let y = bottom_line_y_sp + idx as f64 * DEFAULT_STAFF_SPACING_SP;
        result.push(Obstacle {
            id: format!("staff-{system_index}-{staff_index}-line-{idx}"),
            kind: ObstacleKind::StaffLine,
            bounds: RectSp {
                min_x_sp: base_rect.min_x_sp,
                max_x_sp: base_rect.max_x_sp,
                min_y_sp: y - half,
                max_y_sp: y + half,
            },
            staff_index,
            system_index,
        });
    }
    Ok(result)
}

pub fn build_initial_bezier(
    kind: CurveKind,
    start: Point2D,
    end: Point2D,
    direction: ArcDirection,
    nesting_depth: u32,
    config: &CollisionConfig,
) -> Result<CubicBezier, SlurTieSpecError> {
    validate_config(config)?;
    ensure_finite(start.x_sp, "start.x_sp")?;
    ensure_finite(start.y_sp, "start.y_sp")?;
    ensure_finite(end.x_sp, "end.x_sp")?;
    ensure_finite(end.y_sp, "end.y_sp")?;
    let dx = end.x_sp - start.x_sp;
    if dx < MIN_SPAN_WIDTH_SP {
        return Err(SlurTieSpecError::SpanTooShort {
            id: String::from("匿名曲线"),
            width_sp: dx,
        });
    }
    let dy = end.y_sp - start.y_sp;
    let base_arch =
        (dx * kind.arch_ratio()).clamp(config.min_arch_height_sp, config.max_arch_height_sp);
    let nest_offset = nesting_depth as f64 * config.nesting_gap_sp;
    let total_arch = (base_arch + nest_offset).min(config.max_arch_height_sp + nest_offset);
    let sign = direction.sign();
    let ctrl_offset = total_arch * 4.0 / 3.0;
    let slope_factor = 0.28;
    let p1 = Point2D {
        x_sp: start.x_sp + dx * slope_factor,
        y_sp: start.y_sp + dy * 0.22 + sign * ctrl_offset,
    };
    let p2 = Point2D {
        x_sp: end.x_sp - dx * slope_factor,
        y_sp: end.y_sp - dy * 0.22 + sign * ctrl_offset,
    };
    Ok(CubicBezier {
        p0: start,
        p1,
        p2,
        p3: end,
    })
}

pub fn detect_curve_collisions(
    bezier: &CubicBezier,
    kind: CurveKind,
    staff_index: u32,
    system_index: u32,
    obstacles: &[Obstacle],
    config: &CollisionConfig,
) -> Vec<CollisionHit> {
    let base_clearance = kind.base_clearance_sp(config);
    let curve_box = bezier.bounding_box(config.sample_segments, config.mid_thickness_sp);
    let mut hits = Vec::new();
    for obs in obstacles {
        if obs.staff_index != staff_index || obs.system_index != system_index {
            continue;
        }
        let clearance = base_clearance + obs.kind.extra_clearance_sp();
        let inflated = obs.bounds.expanded(clearance);
        if !curve_box.intersects(inflated) {
            continue;
        }
        let mut worst_pen = 0.0_f64;
        let mut worst_t = 0.0_f64;
        for idx in 1..config.sample_segments {
            let t = idx as f64 / config.sample_segments as f64;
            let pt = bezier.eval(t);
            let half_thick =
                CubicBezier::thickness_at(t, config.tip_thickness_sp, config.mid_thickness_sp)
                    * 0.5;
            if pt.x_sp + half_thick < inflated.min_x_sp || pt.x_sp - half_thick > inflated.max_x_sp
            {
                continue;
            }
            let pen_top = inflated.max_y_sp - (pt.y_sp - half_thick);
            let pen_bottom = (pt.y_sp + half_thick) - inflated.min_y_sp;
            let pen = pen_top.min(pen_bottom);
            if pen > worst_pen + EPSILON_SP {
                worst_pen = pen;
                worst_t = t;
            }
        }
        if worst_pen > EPSILON_SP {
            hits.push(CollisionHit {
                obstacle_id: obs.id.clone(),
                kind: obs.kind,
                penetration_sp: worst_pen,
                sample_t: worst_t,
            });
        }
    }
    hits.sort_by(|a, b| {
        b.kind
            .priority()
            .cmp(&a.kind.priority())
            .then_with(|| b.penetration_sp.total_cmp(&a.penetration_sp))
            .then_with(|| a.obstacle_id.cmp(&b.obstacle_id))
    });
    hits
}

pub fn split_cross_system_request(
    req: &SlurTieSpanRequest,
    config: &CollisionConfig,
) -> Result<Vec<(SlurTieSpanRequest, bool, bool)>, SlurTieSpecError> {
    validate_config(config)?;
    validate_request(req)?;
    if req.start_system == req.end_system {
        return Ok(vec![(req.clone(), false, false)]);
    }
    let start_end_x = req
        .start_system_end_x_sp
        .ok_or(SlurTieSpecError::MissingSplitBoundary {
            id: req.id.clone(),
            field: "start_system_end_x_sp",
        })?;
    let end_start_x = req
        .end_system_start_x_sp
        .ok_or(SlurTieSpecError::MissingSplitBoundary {
            id: req.id.clone(),
            field: "end_system_start_x_sp",
        })?;
    ensure_finite(start_end_x, "start_system_end_x_sp")?;
    ensure_finite(end_start_x, "end_system_start_x_sp")?;
    let tail_end_x = start_end_x + config.split_tail_out_sp;
    let lead_start_x = end_start_x - config.split_lead_in_sp;
    if tail_end_x - req.start.x_sp < MIN_SPAN_WIDTH_SP {
        return Err(SlurTieSpecError::InvalidSplitBoundary {
            id: req.id.clone(),
            detail: String::from("首段跨谱行曲线末端不满足最小水平跨度"),
        });
    }
    if req.end.x_sp - lead_start_x < MIN_SPAN_WIDTH_SP {
        return Err(SlurTieSpecError::InvalidSplitBoundary {
            id: req.id.clone(),
            detail: String::from("末段跨谱行曲线起点不满足最小水平跨度"),
        });
    }
    let mut parts = Vec::new();
    let first = SlurTieSpanRequest {
        id: format!("{}#sys{}", req.id, req.start_system),
        kind: req.kind,
        staff_index: req.staff_index,
        start_system: req.start_system,
        end_system: req.start_system,
        start: req.start,
        end: Point2D {
            x_sp: tail_end_x,
            y_sp: req.start.y_sp,
        },
        direction: req.direction,
        nesting_depth: req.nesting_depth,
        voice_index: req.voice_index,
        crosses_barline: true,
        barline_x_sp: Some(start_end_x),
        start_system_end_x_sp: None,
        end_system_start_x_sp: None,
    };
    parts.push((first, false, true));
    if req.end_system > req.start_system + 1 {
        let mid_end_x = tail_end_x;
        let mid_start_x = lead_start_x;
        if mid_end_x - mid_start_x >= MIN_SPAN_WIDTH_SP {
            for sys in (req.start_system + 1)..req.end_system {
                let mid = SlurTieSpanRequest {
                    id: format!("{}#sys{sys}", req.id),
                    kind: req.kind,
                    staff_index: req.staff_index,
                    start_system: sys,
                    end_system: sys,
                    start: Point2D {
                        x_sp: mid_start_x,
                        y_sp: req.start.y_sp,
                    },
                    end: Point2D {
                        x_sp: mid_end_x,
                        y_sp: req.end.y_sp,
                    },
                    direction: req.direction,
                    nesting_depth: req.nesting_depth,
                    voice_index: req.voice_index,
                    crosses_barline: true,
                    barline_x_sp: None,
                    start_system_end_x_sp: None,
                    end_system_start_x_sp: None,
                };
                parts.push((mid, true, true));
            }
        }
    }
    let last = SlurTieSpanRequest {
        id: format!("{}#sys{}", req.id, req.end_system),
        kind: req.kind,
        staff_index: req.staff_index,
        start_system: req.end_system,
        end_system: req.end_system,
        start: Point2D {
            x_sp: lead_start_x,
            y_sp: req.end.y_sp,
        },
        end: req.end,
        direction: req.direction,
        nesting_depth: req.nesting_depth,
        voice_index: req.voice_index,
        crosses_barline: true,
        barline_x_sp: Some(end_start_x),
        start_system_end_x_sp: None,
        end_system_start_x_sp: None,
    };
    parts.push((last, true, false));
    Ok(parts)
}

pub fn resolve_slur_tie_curve(
    req: &SlurTieSpanRequest,
    obstacles: &[Obstacle],
    config: &CollisionConfig,
) -> Result<CurveSegmentResult, SlurTieSpecError> {
    resolve_single_segment(req, false, false, obstacles, config)
}

pub fn resolve_batch_slur_ties(
    requests: &[SlurTieSpanRequest],
    obstacles: &[Obstacle],
    config: &CollisionConfig,
) -> Result<BatchCollisionReport, SlurTieSpecError> {
    validate_config(config)?;
    let mut seen_req_ids = BTreeSet::new();
    for req in requests {
        validate_request(req)?;
        if !seen_req_ids.insert(req.id.clone()) {
            return Err(SlurTieSpecError::DuplicateId { id: req.id.clone() });
        }
    }
    let mut seen_obs_ids = BTreeSet::new();
    for obs in obstacles {
        if obs.id.trim().is_empty() {
            return Err(SlurTieSpecError::EmptyId {
                field: "obstacle.id",
            });
        }
        if !seen_obs_ids.insert(obs.id.clone()) {
            return Err(SlurTieSpecError::DuplicateId { id: obs.id.clone() });
        }
        ensure_finite(obs.bounds.min_x_sp, "obstacle.min_x_sp")?;
        ensure_finite(obs.bounds.max_x_sp, "obstacle.max_x_sp")?;
        ensure_finite(obs.bounds.min_y_sp, "obstacle.min_y_sp")?;
        ensure_finite(obs.bounds.max_y_sp, "obstacle.max_y_sp")?;
    }
    let mut expanded = Vec::new();
    for req in requests {
        let parts = split_cross_system_request(req, config)?;
        expanded.extend(parts);
    }
    expanded.sort_by(|(a, _, _), (b, _, _)| {
        a.start_system
            .cmp(&b.start_system)
            .then_with(|| a.staff_index.cmp(&b.staff_index))
            .then_with(|| a.kind.resolution_rank().cmp(&b.kind.resolution_rank()))
            .then_with(|| a.nesting_depth.cmp(&b.nesting_depth))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut working_obstacles = obstacles.to_vec();
    let mut segments = Vec::with_capacity(expanded.len());
    let mut total_resolved = 0_usize;
    let mut total_unresolved = 0_usize;
    let mut max_lift = 0.0_f64;
    for (part, open_left, open_right) in expanded {
        let initial_hits = detect_curve_collisions(
            &build_initial_bezier(
                part.kind,
                part.start,
                part.end,
                part.direction,
                part.nesting_depth,
                config,
            )?,
            part.kind,
            part.staff_index,
            part.start_system,
            &working_obstacles,
            config,
        );
        let seg = resolve_single_segment(&part, open_left, open_right, &working_obstacles, config)?;
        let remaining = seg.remaining_collisions.len();
        if initial_hits.len() > remaining {
            total_resolved += initial_hits.len() - remaining;
        }
        total_unresolved += remaining;
        max_lift = max_lift.max(seg.applied_lift_sp);
        working_obstacles.push(Obstacle {
            id: format!("curve-{}", seg.id),
            kind: ObstacleKind::OtherCurve,
            bounds: seg.bounds,
            staff_index: seg.staff_index,
            system_index: seg.system_index,
        });
        segments.push(seg);
    }
    let digest_fnv1a64 = compute_report_digest(&segments);
    Ok(BatchCollisionReport {
        segments,
        total_collisions_resolved: total_resolved,
        total_unresolved_collisions: total_unresolved,
        max_applied_lift_sp: max_lift,
        digest_fnv1a64,
    })
}

fn resolve_single_segment(
    req: &SlurTieSpanRequest,
    open_left: bool,
    open_right: bool,
    obstacles: &[Obstacle],
    config: &CollisionConfig,
) -> Result<CurveSegmentResult, SlurTieSpecError> {
    validate_config(config)?;
    validate_request(req)?;
    let base_bezier = build_initial_bezier(
        req.kind,
        req.start,
        req.end,
        req.direction,
        req.nesting_depth,
        config,
    )?;
    let mut applied_lift = 0.0_f64;
    let mut iterations = 0_usize;
    let mut clamped = false;
    let mut current_bezier = base_bezier;
    let mut hits = detect_curve_collisions(
        &current_bezier,
        req.kind,
        req.staff_index,
        req.start_system,
        obstacles,
        config,
    );
    while !hits.is_empty() && iterations < config.max_iterations {
        let max_pen = hits
            .iter()
            .map(|h| h.penetration_sp)
            .fold(0.0_f64, f64::max);
        let step = max_pen.max(config.lift_step_sp);
        let next_lift = applied_lift + step;
        if next_lift >= config.max_lift_sp {
            applied_lift = config.max_lift_sp;
            clamped = true;
        } else {
            applied_lift = next_lift;
        }
        iterations += 1;
        current_bezier = base_bezier.apply_vertical_lift(
            req.direction,
            applied_lift,
            config.endpoint_lift_ratio,
        );
        hits = detect_curve_collisions(
            &current_bezier,
            req.kind,
            req.staff_index,
            req.start_system,
            obstacles,
            config,
        );
        if clamped {
            break;
        }
    }
    let max_penetration_sp = hits
        .iter()
        .map(|h| h.penetration_sp)
        .fold(0.0_f64, f64::max);
    let bounds = current_bezier.bounding_box(config.sample_segments, config.mid_thickness_sp);
    Ok(CurveSegmentResult {
        id: req.id.clone(),
        kind: req.kind,
        system_index: req.start_system,
        staff_index: req.staff_index,
        direction: req.direction,
        nesting_depth: req.nesting_depth,
        open_left,
        open_right,
        bezier: current_bezier,
        bounds,
        applied_lift_sp: applied_lift,
        iterations,
        max_penetration_sp,
        remaining_collisions: hits,
        clamped_to_max_lift: clamped,
        crosses_barline: req.crosses_barline,
    })
}

fn validate_request(req: &SlurTieSpanRequest) -> Result<(), SlurTieSpecError> {
    if req.id.trim().is_empty() {
        return Err(SlurTieSpecError::EmptyId {
            field: "request.id",
        });
    }
    ensure_finite(req.start.x_sp, "request.start.x_sp")?;
    ensure_finite(req.start.y_sp, "request.start.y_sp")?;
    ensure_finite(req.end.x_sp, "request.end.x_sp")?;
    ensure_finite(req.end.y_sp, "request.end.y_sp")?;
    if req.start_system > req.end_system {
        return Err(SlurTieSpecError::InvalidSystemSpan {
            id: req.id.clone(),
            start_system: req.start_system,
            end_system: req.end_system,
        });
    }
    if req.start_system == req.end_system {
        let width_sp = req.end.x_sp - req.start.x_sp;
        if width_sp < MIN_SPAN_WIDTH_SP {
            return Err(SlurTieSpecError::SpanTooShort {
                id: req.id.clone(),
                width_sp,
            });
        }
    }
    if let Some(bx) = req.barline_x_sp {
        ensure_finite(bx, "request.barline_x_sp")?;
    }
    Ok(())
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), SlurTieSpecError> {
    if !value.is_finite() {
        return Err(SlurTieSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn ensure_non_negative_finite(value: f64, field: &'static str) -> Result<(), SlurTieSpecError> {
    ensure_finite(value, field)?;
    if value < 0.0 {
        return Err(SlurTieSpecError::InvalidRange {
            field,
            detail: format!("值 {value:.3} 不能为负数"),
        });
    }
    Ok(())
}

fn ensure_positive_finite(value: f64, field: &'static str) -> Result<(), SlurTieSpecError> {
    ensure_finite(value, field)?;
    if value <= 0.0 {
        return Err(SlurTieSpecError::InvalidRange {
            field,
            detail: format!("值 {value:.3} 必须大于 0"),
        });
    }
    Ok(())
}

fn compute_report_digest(segments: &[CurveSegmentResult]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for seg in segments {
        for b in seg.id.as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for val in [
            seg.bezier.p0.x_sp,
            seg.bezier.p0.y_sp,
            seg.bezier.p1.x_sp,
            seg.bezier.p1.y_sp,
            seg.bezier.p2.x_sp,
            seg.bezier.p2.y_sp,
            seg.bezier.p3.x_sp,
            seg.bezier.p3.y_sp,
            seg.applied_lift_sp,
        ] {
            let bits = if val == 0.0 { 0_u64 } else { val.to_bits() };
            for b in bits.to_le_bytes() {
                hash ^= b as u64;
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
    }
    hash
}

#[cfg(test)]
mod tests;
