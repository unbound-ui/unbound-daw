use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_STAFF_LINES: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];
const EPSILON_SP: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffPoint {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl StaffPoint {
    pub fn new(x_sp: f64, y_sp: f64) -> Self {
        Self { x_sp, y_sp }
    }

    pub fn is_finite(self) -> bool {
        self.x_sp.is_finite() && self.y_sp.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = other.x_sp - self.x_sp;
        let dy = other.y_sp - self.y_sp;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffRect {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl StaffRect {
    pub fn new(min_x_sp: f64, min_y_sp: f64, max_x_sp: f64, max_y_sp: f64) -> Self {
        Self {
            min_x_sp,
            min_y_sp,
            max_x_sp,
            max_y_sp,
        }
    }

    pub fn is_valid(self) -> bool {
        self.min_x_sp.is_finite()
            && self.min_y_sp.is_finite()
            && self.max_x_sp.is_finite()
            && self.max_y_sp.is_finite()
            && self.max_x_sp >= self.min_x_sp
            && self.max_y_sp >= self.min_y_sp
    }

    pub fn width(self) -> f64 {
        self.max_x_sp - self.min_x_sp
    }

    pub fn height(self) -> f64 {
        self.max_y_sp - self.min_y_sp
    }

    pub fn center(self) -> StaffPoint {
        StaffPoint::new(
            0.5 * (self.min_x_sp + self.max_x_sp),
            0.5 * (self.min_y_sp + self.max_y_sp),
        )
    }

    pub fn inflate(self, margin_sp: f64) -> Self {
        Self {
            min_x_sp: self.min_x_sp - margin_sp,
            min_y_sp: self.min_y_sp - margin_sp,
            max_x_sp: self.max_x_sp + margin_sp,
            max_y_sp: self.max_y_sp + margin_sp,
        }
    }

    pub fn contains_point(self, point: StaffPoint) -> bool {
        point.x_sp >= self.min_x_sp
            && point.x_sp <= self.max_x_sp
            && point.y_sp >= self.min_y_sp
            && point.y_sp <= self.max_y_sp
    }

    pub fn penetration_depth_for_point(self, point: StaffPoint) -> f64 {
        if !self.contains_point(point) {
            return 0.0;
        }
        let dx_left = point.x_sp - self.min_x_sp;
        let dx_right = self.max_x_sp - point.x_sp;
        let dy_bottom = point.y_sp - self.min_y_sp;
        let dy_top = self.max_y_sp - point.y_sp;
        dx_left.min(dx_right).min(dy_bottom.min(dy_top))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemMetrics {
    pub system_index: usize,
    pub content_start_x_sp: f64,
    pub content_end_x_sp: f64,
    pub staff_line_positions_sp: [f64; 5],
}

impl SystemMetrics {
    pub fn standard(system_index: usize, content_start_x_sp: f64, content_end_x_sp: f64) -> Self {
        Self {
            system_index,
            content_start_x_sp,
            content_end_x_sp,
            staff_line_positions_sp: DEFAULT_STAFF_LINES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Slur,
    Tie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveOrientation {
    Above,
    Below,
}

impl CurveOrientation {
    pub fn flip(self) -> Self {
        match self {
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }

    pub fn sign(self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceLane {
    Single,
    Upper,
    Lower,
    Inner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttachmentSide {
    NoteheadSide,
    StemSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveSegmentRole {
    SingleSpan,
    BreakOutgoing,
    BreakIncoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Beam,
    Accidental,
    AugmentationDot,
    LedgerLine,
    Barline,
    ClefOrKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QualityGrade {
    Excellent,
    Good,
    Acceptable,
    NeedsManualReview,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteAnchor {
    pub note_id: u64,
    pub system_index: usize,
    pub x_sp: f64,
    pub notehead_y_sp: f64,
    pub notehead_width_sp: f64,
    pub notehead_height_sp: f64,
    pub stem_direction: StemDirection,
    pub stem_tip_y_sp: f64,
    pub has_augmentation_dot: bool,
    pub dot_right_x_sp: f64,
    pub voice_lane: VoiceLane,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionObstacle {
    pub obstacle_id: u64,
    pub kind: ObstacleKind,
    pub system_index: usize,
    pub bounds: StaffRect,
    pub clearance_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveRequest {
    pub curve_id: u64,
    pub kind: CurveKind,
    pub start: NoteAnchor,
    pub end: NoteAnchor,
    pub forced_orientation: Option<CurveOrientation>,
    pub forced_attachment: Option<AttachmentSide>,
    pub tie_fan_offset_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordTiePair {
    pub curve_id: u64,
    pub start: NoteAnchor,
    pub end: NoteAnchor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordTieFanRequest {
    pub chord_id: u64,
    pub pairs: Vec<ChordTiePair>,
    pub forced_orientation: Option<CurveOrientation>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurTieLayoutConfig {
    pub notehead_clearance_sp: f64,
    pub dot_clearance_sp: f64,
    pub stem_tip_clearance_sp: f64,
    pub base_arch_height_sp: f64,
    pub span_height_slope: f64,
    pub min_arch_height_sp: f64,
    pub max_arch_height_sp: f64,
    pub slur_long_span_max_height_sp: f64,
    pub shoulder_ratio: f64,
    pub slur_mid_thickness_sp: f64,
    pub tie_mid_thickness_sp: f64,
    pub tip_thickness_sp: f64,
    pub break_outgoing_extension_sp: f64,
    pub break_incoming_lead_in_sp: f64,
    pub lift_step_sp: f64,
    pub endpoint_shift_step_sp: f64,
    pub max_iterations: usize,
    pub sample_count: usize,
    pub staff_line_clearance_sp: f64,
    pub allow_orientation_flip: bool,
    pub chord_fan_min_gap_sp: f64,
}

impl Default for SlurTieLayoutConfig {
    fn default() -> Self {
        Self {
            notehead_clearance_sp: 0.35,
            dot_clearance_sp: 0.25,
            stem_tip_clearance_sp: 0.30,
            base_arch_height_sp: 0.45,
            span_height_slope: 0.08,
            min_arch_height_sp: 0.55,
            max_arch_height_sp: 1.80,
            slur_long_span_max_height_sp: 3.20,
            shoulder_ratio: 0.28,
            slur_mid_thickness_sp: 0.24,
            tie_mid_thickness_sp: 0.22,
            tip_thickness_sp: 0.10,
            break_outgoing_extension_sp: 0.60,
            break_incoming_lead_in_sp: 0.50,
            lift_step_sp: 0.35,
            endpoint_shift_step_sp: 0.20,
            max_iterations: 4,
            sample_count: 25,
            staff_line_clearance_sp: 0.14,
            allow_orientation_flip: true,
            chord_fan_min_gap_sp: 0.45,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub p0: StaffPoint,
    pub p1: StaffPoint,
    pub p2: StaffPoint,
    pub p3: StaffPoint,
}

impl CubicBezier {
    pub fn evaluate(&self, t: f64) -> StaffPoint {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = clamped * clamped;
        let t3 = t2 * clamped;
        let x = u3 * self.p0.x_sp
            + 3.0 * u2 * clamped * self.p1.x_sp
            + 3.0 * u * t2 * self.p2.x_sp
            + t3 * self.p3.x_sp;
        let y = u3 * self.p0.y_sp
            + 3.0 * u2 * clamped * self.p1.y_sp
            + 3.0 * u * t2 * self.p2.y_sp
            + t3 * self.p3.y_sp;
        StaffPoint::new(x, y)
    }

    pub fn derivative(&self, t: f64) -> StaffPoint {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let x = 3.0 * u * u * (self.p1.x_sp - self.p0.x_sp)
            + 6.0 * u * clamped * (self.p2.x_sp - self.p1.x_sp)
            + 3.0 * clamped * clamped * (self.p3.x_sp - self.p2.x_sp);
        let y = 3.0 * u * u * (self.p1.y_sp - self.p0.y_sp)
            + 6.0 * u * clamped * (self.p2.y_sp - self.p1.y_sp)
            + 3.0 * clamped * clamped * (self.p3.y_sp - self.p2.y_sp);
        StaffPoint::new(x, y)
    }

    pub fn unit_normal(&self, t: f64) -> StaffPoint {
        let d = self.derivative(t);
        let len = (d.x_sp * d.x_sp + d.y_sp * d.y_sp).sqrt();
        if len <= EPSILON_SP {
            return StaffPoint::new(0.0, 1.0);
        }
        StaffPoint::new(-d.y_sp / len, d.x_sp / len)
    }

    pub fn bounding_box(&self, sample_count: usize) -> StaffRect {
        let steps = sample_count.max(4);
        let first = self.evaluate(0.0);
        let mut min_x = first.x_sp;
        let mut min_y = first.y_sp;
        let mut max_x = first.x_sp;
        let mut max_y = first.y_sp;
        for i in 1..=steps {
            let t = (i as f64) / (steps as f64);
            let pt = self.evaluate(t);
            min_x = min_x.min(pt.x_sp);
            min_y = min_y.min(pt.y_sp);
            max_x = max_x.max(pt.x_sp);
            max_y = max_y.max(pt.y_sp);
        }
        StaffRect::new(min_x, min_y, max_x, max_y)
    }

    pub fn approximate_arc_length(&self, sample_count: usize) -> f64 {
        let steps = sample_count.max(4);
        let mut prev = self.evaluate(0.0);
        let mut total = 0.0;
        for i in 1..=steps {
            let t = (i as f64) / (steps as f64);
            let cur = self.evaluate(t);
            total += prev.distance_to(cur);
            prev = cur;
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaperedStrokeContour {
    pub centerline: CubicBezier,
    pub outer: CubicBezier,
    pub inner: CubicBezier,
    pub tip_thickness_sp: f64,
    pub mid_thickness_sp: f64,
}

impl TaperedStrokeContour {
    pub fn half_thickness_at(&self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        let bell = 4.0 * clamped * (1.0 - clamped);
        let full = self.tip_thickness_sp + (self.mid_thickness_sp - self.tip_thickness_sp) * bell;
        0.5 * full
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionHit {
    pub obstacle_id: u64,
    pub kind: ObstacleKind,
    pub sample_t: f64,
    pub penetration_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvoidanceIterationTrace {
    pub iteration: usize,
    pub arch_height_sp: f64,
    pub start_y_offset_sp: f64,
    pub end_y_offset_sp: f64,
    pub shoulder_bias: f64,
    pub max_penetration_sp: f64,
    pub collision_count: usize,
    pub staff_line_clash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutQualityScore {
    pub total_score: f64,
    pub collision_penalty: f64,
    pub staff_line_penalty: f64,
    pub arch_ratio_penalty: f64,
    pub flip_penalty: f64,
    pub grade: QualityGrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolvedCurveSegment {
    pub system_index: usize,
    pub role: CurveSegmentRole,
    pub orientation: CurveOrientation,
    pub attachment_side: AttachmentSide,
    pub contour: TaperedStrokeContour,
    pub arch_height_sp: f64,
    pub residual_hits: Vec<CollisionHit>,
    pub staff_line_clash: bool,
    pub iterations_used: usize,
    pub trace: Vec<AvoidanceIterationTrace>,
    pub quality: LayoutQualityScore,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolvedCurveResult {
    pub curve_id: u64,
    pub kind: CurveKind,
    pub initial_orientation: CurveOrientation,
    pub final_orientation: CurveOrientation,
    pub orientation_flipped: bool,
    pub is_system_break: bool,
    pub segments: Vec<SolvedCurveSegment>,
    pub overall_quality: LayoutQualityScore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticWarning {
    pub curve_id: u64,
    pub system_index: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionAvoidanceDiagnostics {
    pub total_curves: usize,
    pub total_segments: usize,
    pub collision_free_segments: usize,
    pub residual_collision_segments: usize,
    pub flipped_orientation_count: usize,
    pub system_break_split_count: usize,
    pub max_iterations_used: usize,
    pub average_quality_score: f64,
    pub obstacle_hit_histogram: BTreeMap<ObstacleKind, usize>,
    pub warnings: Vec<DiagnosticWarning>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchLayoutReport {
    pub results: BTreeMap<u64, SolvedCurveResult>,
    pub diagnostics: CollisionAvoidanceDiagnostics,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlurTieSpecError {
    InvalidConfig {
        field: String,
        detail: String,
    },
    DuplicateCurveId {
        curve_id: u64,
    },
    NonFiniteCoordinate {
        curve_id: u64,
        field: String,
    },
    InvalidHorizontalSpan {
        curve_id: u64,
        start_x_sp: f64,
        end_x_sp: f64,
    },
    InvalidSystemOrder {
        curve_id: u64,
        start_system: usize,
        end_system: usize,
    },
    UnsupportedMultiSystemBreak {
        curve_id: u64,
        start_system: usize,
        end_system: usize,
    },
    MissingSystemMetrics {
        curve_id: u64,
        system_index: usize,
    },
    InvalidSystemMetrics {
        system_index: usize,
        detail: String,
    },
    InvalidObstacle {
        obstacle_id: u64,
        detail: String,
    },
    EmptyChordTieFan {
        chord_id: u64,
    },
    TiePitchMismatch {
        curve_id: u64,
        start_y_sp: f64,
        end_y_sp: f64,
    },
}

impl fmt::Display for SlurTieSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "布局配置参数 `{field}` 非法：{detail}")
            }
            Self::DuplicateCurveId { curve_id } => {
                write!(
                    f,
                    "检测到重复的连线编号 {curve_id}，批量求解要求曲线编号唯一"
                )
            }
            Self::NonFiniteCoordinate { curve_id, field } => {
                write!(f, "连线 {curve_id} 的坐标字段 `{field}` 包含非有限浮点数")
            }
            Self::InvalidHorizontalSpan {
                curve_id,
                start_x_sp,
                end_x_sp,
            } => write!(
                f,
                "连线 {curve_id} 在同一谱行内的水平跨度非法：起点 {start_x_sp:.3} 不小于终点 {end_x_sp:.3}"
            ),
            Self::InvalidSystemOrder {
                curve_id,
                start_system,
                end_system,
            } => write!(
                f,
                "连线 {curve_id} 的谱行顺序非法：起点谱行 {start_system} 晚于终点谱行 {end_system}"
            ),
            Self::UnsupportedMultiSystemBreak {
                curve_id,
                start_system,
                end_system,
            } => write!(
                f,
                "连线 {curve_id} 跨越超过两行谱表（从谱行 {start_system} 到 {end_system}），当前规范仅支持相邻谱行断行拆分"
            ),
            Self::MissingSystemMetrics {
                curve_id,
                system_index,
            } => write!(
                f,
                "连线 {curve_id} 引用的谱行 {system_index} 缺少谱行度量信息"
            ),
            Self::InvalidSystemMetrics {
                system_index,
                detail,
            } => write!(f, "谱行 {system_index} 的度量参数非法：{detail}"),
            Self::InvalidObstacle {
                obstacle_id,
                detail,
            } => write!(f, "障碍物 {obstacle_id} 参数非法：{detail}"),
            Self::EmptyChordTieFan { chord_id } => {
                write!(f, "和弦延音扇形分布请求 {chord_id} 不包含任何音符对")
            }
            Self::TiePitchMismatch {
                curve_id,
                start_y_sp,
                end_y_sp,
            } => write!(
                f,
                "延音线 {curve_id} 起止音符的谱表纵坐标不一致（起点 {start_y_sp:.3}，终点 {end_y_sp:.3}）"
            ),
        }
    }
}

impl Error for SlurTieSpecError {}

pub fn validate_config(config: &SlurTieLayoutConfig) -> Result<(), SlurTieSpecError> {
    let check_positive = |val: f64, name: &str| -> Result<(), SlurTieSpecError> {
        if !val.is_finite() || val <= 0.0 {
            return Err(SlurTieSpecError::InvalidConfig {
                field: name.to_string(),
                detail: "必须为大于零的有限数值".to_string(),
            });
        }
        Ok(())
    };
    let check_non_negative = |val: f64, name: &str| -> Result<(), SlurTieSpecError> {
        if !val.is_finite() || val < 0.0 {
            return Err(SlurTieSpecError::InvalidConfig {
                field: name.to_string(),
                detail: "必须为非负有限数值".to_string(),
            });
        }
        Ok(())
    };

    check_non_negative(config.notehead_clearance_sp, "notehead_clearance_sp")?;
    check_non_negative(config.dot_clearance_sp, "dot_clearance_sp")?;
    check_non_negative(config.stem_tip_clearance_sp, "stem_tip_clearance_sp")?;
    check_positive(config.base_arch_height_sp, "base_arch_height_sp")?;
    check_non_negative(config.span_height_slope, "span_height_slope")?;
    check_positive(config.min_arch_height_sp, "min_arch_height_sp")?;
    check_positive(config.max_arch_height_sp, "max_arch_height_sp")?;
    check_positive(
        config.slur_long_span_max_height_sp,
        "slur_long_span_max_height_sp",
    )?;
    check_positive(config.slur_mid_thickness_sp, "slur_mid_thickness_sp")?;
    check_positive(config.tie_mid_thickness_sp, "tie_mid_thickness_sp")?;
    check_positive(config.tip_thickness_sp, "tip_thickness_sp")?;
    check_positive(
        config.break_outgoing_extension_sp,
        "break_outgoing_extension_sp",
    )?;
    check_positive(
        config.break_incoming_lead_in_sp,
        "break_incoming_lead_in_sp",
    )?;
    check_positive(config.lift_step_sp, "lift_step_sp")?;
    check_non_negative(config.endpoint_shift_step_sp, "endpoint_shift_step_sp")?;
    check_non_negative(config.staff_line_clearance_sp, "staff_line_clearance_sp")?;
    check_positive(config.chord_fan_min_gap_sp, "chord_fan_min_gap_sp")?;

    if config.min_arch_height_sp > config.max_arch_height_sp {
        return Err(SlurTieSpecError::InvalidConfig {
            field: "min_arch_height_sp".to_string(),
            detail: "最小弧高不能大于最大弧高".to_string(),
        });
    }
    if config.max_arch_height_sp > config.slur_long_span_max_height_sp {
        return Err(SlurTieSpecError::InvalidConfig {
            field: "slur_long_span_max_height_sp".to_string(),
            detail: "长跨度连音线最大弧高不能小于基础最大弧高".to_string(),
        });
    }
    if !config.shoulder_ratio.is_finite()
        || config.shoulder_ratio < 0.10
        || config.shoulder_ratio > 0.45
    {
        return Err(SlurTieSpecError::InvalidConfig {
            field: "shoulder_ratio".to_string(),
            detail: "控制点肩宽比例必须位于 0.10 至 0.45 之间".to_string(),
        });
    }
    if config.tip_thickness_sp >= config.slur_mid_thickness_sp
        || config.tip_thickness_sp >= config.tie_mid_thickness_sp
    {
        return Err(SlurTieSpecError::InvalidConfig {
            field: "tip_thickness_sp".to_string(),
            detail: "端点描边厚度必须严格小于中段最大厚度以维持变宽锥度".to_string(),
        });
    }
    if config.sample_count < 9 {
        return Err(SlurTieSpecError::InvalidConfig {
            field: "sample_count".to_string(),
            detail: "碰撞采样点数不能少于 9 个".to_string(),
        });
    }
    Ok(())
}

fn validate_anchor(
    curve_id: u64,
    prefix: &str,
    anchor: &NoteAnchor,
) -> Result<(), SlurTieSpecError> {
    let fields = [
        ("x_sp", anchor.x_sp),
        ("notehead_y_sp", anchor.notehead_y_sp),
        ("notehead_width_sp", anchor.notehead_width_sp),
        ("notehead_height_sp", anchor.notehead_height_sp),
        ("stem_tip_y_sp", anchor.stem_tip_y_sp),
        ("dot_right_x_sp", anchor.dot_right_x_sp),
    ];
    for (name, val) in fields {
        if !val.is_finite() {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                curve_id,
                field: format!("{prefix}.{name}"),
            });
        }
    }
    if anchor.notehead_width_sp <= 0.0 || anchor.notehead_height_sp <= 0.0 {
        return Err(SlurTieSpecError::InvalidConfig {
            field: format!("{prefix}.notehead_size"),
            detail: "符头宽高必须大于零".to_string(),
        });
    }
    Ok(())
}

fn validate_system_metrics(metrics: &SystemMetrics) -> Result<(), SlurTieSpecError> {
    if !metrics.content_start_x_sp.is_finite() || !metrics.content_end_x_sp.is_finite() {
        return Err(SlurTieSpecError::InvalidSystemMetrics {
            system_index: metrics.system_index,
            detail: "谱行起止横坐标必须为有限数值".to_string(),
        });
    }
    if metrics.content_end_x_sp <= metrics.content_start_x_sp {
        return Err(SlurTieSpecError::InvalidSystemMetrics {
            system_index: metrics.system_index,
            detail: "谱行结束横坐标必须严格大于起始横坐标".to_string(),
        });
    }
    for line in metrics.staff_line_positions_sp {
        if !line.is_finite() {
            return Err(SlurTieSpecError::InvalidSystemMetrics {
                system_index: metrics.system_index,
                detail: "五线谱线位纵坐标必须全部为有限数值".to_string(),
            });
        }
    }
    Ok(())
}

fn validate_obstacles(obstacles: &[CollisionObstacle]) -> Result<(), SlurTieSpecError> {
    for obs in obstacles {
        if !obs.bounds.is_valid() {
            return Err(SlurTieSpecError::InvalidObstacle {
                obstacle_id: obs.obstacle_id,
                detail: "包围盒坐标非有限或上下界倒置".to_string(),
            });
        }
        if !obs.clearance_sp.is_finite() || obs.clearance_sp < 0.0 {
            return Err(SlurTieSpecError::InvalidObstacle {
                obstacle_id: obs.obstacle_id,
                detail: "避让安全边距必须为非负有限数值".to_string(),
            });
        }
    }
    Ok(())
}

pub fn resolve_curve_orientation(req: &CurveRequest) -> CurveOrientation {
    if let Some(forced) = req.forced_orientation {
        return forced;
    }

    match (req.start.voice_lane, req.end.voice_lane) {
        (VoiceLane::Upper, _) | (_, VoiceLane::Upper) => return CurveOrientation::Above,
        (VoiceLane::Lower, _) | (_, VoiceLane::Lower) => return CurveOrientation::Below,
        _ => {}
    }

    match (req.start.stem_direction, req.end.stem_direction) {
        (StemDirection::Up, StemDirection::Up) => CurveOrientation::Below,
        (StemDirection::Down, StemDirection::Down) => CurveOrientation::Above,
        (StemDirection::Up, StemDirection::Down) | (StemDirection::Down, StemDirection::Up) => {
            match req.kind {
                CurveKind::Slur => CurveOrientation::Above,
                CurveKind::Tie => {
                    if req.start.notehead_y_sp >= 2.0 {
                        CurveOrientation::Above
                    } else {
                        CurveOrientation::Below
                    }
                }
            }
        }
        (StemDirection::Up, StemDirection::None) | (StemDirection::None, StemDirection::Up) => {
            CurveOrientation::Below
        }
        (StemDirection::Down, StemDirection::None) | (StemDirection::None, StemDirection::Down) => {
            CurveOrientation::Above
        }
        (StemDirection::None, StemDirection::None) => {
            let avg_y = 0.5 * (req.start.notehead_y_sp + req.end.notehead_y_sp);
            if avg_y >= 2.0 {
                CurveOrientation::Above
            } else {
                CurveOrientation::Below
            }
        }
    }
}

pub fn resolve_attachment_side(
    req: &CurveRequest,
    orientation: CurveOrientation,
) -> AttachmentSide {
    if let Some(forced) = req.forced_attachment {
        return forced;
    }
    if req.kind == CurveKind::Tie {
        return AttachmentSide::NoteheadSide;
    }
    let start_stem_conflicts = matches!(
        (req.start.stem_direction, orientation),
        (StemDirection::Up, CurveOrientation::Above)
            | (StemDirection::Down, CurveOrientation::Below)
    );
    let end_stem_conflicts = matches!(
        (req.end.stem_direction, orientation),
        (StemDirection::Up, CurveOrientation::Above)
            | (StemDirection::Down, CurveOrientation::Below)
    );
    if start_stem_conflicts && end_stem_conflicts {
        AttachmentSide::StemSide
    } else {
        AttachmentSide::NoteheadSide
    }
}

pub fn build_chord_tie_fan_requests(
    fan: &ChordTieFanRequest,
    config: &SlurTieLayoutConfig,
) -> Result<Vec<CurveRequest>, SlurTieSpecError> {
    validate_config(config)?;
    if fan.pairs.is_empty() {
        return Err(SlurTieSpecError::EmptyChordTieFan {
            chord_id: fan.chord_id,
        });
    }

    let mut sorted = fan.pairs.clone();
    for pair in &sorted {
        validate_anchor(pair.curve_id, "start", &pair.start)?;
        validate_anchor(pair.curve_id, "end", &pair.end)?;
    }
    sorted.sort_by(|a, b| {
        a.start
            .notehead_y_sp
            .total_cmp(&b.start.notehead_y_sp)
            .then_with(|| a.curve_id.cmp(&b.curve_id))
    });

    let count = sorted.len();
    let mid_index = count / 2;
    let mut requests = Vec::with_capacity(count);

    for (idx, pair) in sorted.iter().enumerate() {
        let orientation = if let Some(forced) = fan.forced_orientation {
            forced
        } else if count == 1 {
            let probe = CurveRequest {
                curve_id: pair.curve_id,
                kind: CurveKind::Tie,
                start: pair.start,
                end: pair.end,
                forced_orientation: None,
                forced_attachment: Some(AttachmentSide::NoteheadSide),
                tie_fan_offset_sp: 0.0,
            };
            resolve_curve_orientation(&probe)
        } else if idx >= mid_index {
            CurveOrientation::Above
        } else {
            CurveOrientation::Below
        };

        let dist_from_center = if count <= 2 {
            0.0
        } else if idx >= mid_index {
            (idx - mid_index) as f64
        } else {
            (mid_index - 1 - idx) as f64
        };
        let fan_offset = dist_from_center * (0.25 * config.chord_fan_min_gap_sp);

        requests.push(CurveRequest {
            curve_id: pair.curve_id,
            kind: CurveKind::Tie,
            start: pair.start,
            end: pair.end,
            forced_orientation: Some(orientation),
            forced_attachment: Some(AttachmentSide::NoteheadSide),
            tie_fan_offset_sp: fan_offset,
        });
    }

    Ok(requests)
}

fn compute_anchor_point(
    anchor: &NoteAnchor,
    is_start: bool,
    kind: CurveKind,
    orientation: CurveOrientation,
    attachment_side: AttachmentSide,
    fan_offset_sp: f64,
    config: &SlurTieLayoutConfig,
) -> StaffPoint {
    let dir = orientation.sign();
    let half_w = 0.5 * anchor.notehead_width_sp;
    let half_h = 0.5 * anchor.notehead_height_sp;

    let x_sp = match kind {
        CurveKind::Tie => {
            if is_start {
                let base_x = anchor.x_sp + half_w + config.notehead_clearance_sp;
                if anchor.has_augmentation_dot {
                    base_x.max(anchor.dot_right_x_sp + config.dot_clearance_sp)
                } else {
                    base_x
                }
            } else {
                anchor.x_sp - half_w - config.notehead_clearance_sp
            }
        }
        CurveKind::Slur => {
            if attachment_side == AttachmentSide::StemSide {
                let stem_x = match anchor.stem_direction {
                    StemDirection::Up => anchor.x_sp + half_w,
                    StemDirection::Down => anchor.x_sp - half_w,
                    StemDirection::None => anchor.x_sp,
                };
                if is_start {
                    stem_x + 0.10
                } else {
                    stem_x - 0.10
                }
            } else if is_start {
                anchor.x_sp + 0.20 * half_w
            } else {
                anchor.x_sp - 0.20 * half_w
            }
        }
    };

    let y_sp = match attachment_side {
        AttachmentSide::NoteheadSide => {
            let extra = if kind == CurveKind::Tie {
                0.20 + fan_offset_sp
            } else {
                config.notehead_clearance_sp
            };
            anchor.notehead_y_sp + dir * (half_h + extra)
        }
        AttachmentSide::StemSide => {
            let stem_matches = matches!(
                (anchor.stem_direction, orientation),
                (StemDirection::Up, CurveOrientation::Above)
                    | (StemDirection::Down, CurveOrientation::Below)
            );
            if stem_matches {
                anchor.stem_tip_y_sp + dir * config.stem_tip_clearance_sp
            } else {
                anchor.notehead_y_sp + dir * (half_h + config.notehead_clearance_sp)
            }
        }
    };

    StaffPoint::new(x_sp, y_sp)
}

fn compute_initial_arch_height(
    span_x_sp: f64,
    kind: CurveKind,
    config: &SlurTieLayoutConfig,
) -> f64 {
    let raw = config.base_arch_height_sp + config.span_height_slope * span_x_sp.max(0.0);
    let upper = match kind {
        CurveKind::Tie => config.max_arch_height_sp,
        CurveKind::Slur => {
            if span_x_sp > 16.0 {
                config.slur_long_span_max_height_sp
            } else {
                config.max_arch_height_sp
            }
        }
    };
    raw.clamp(config.min_arch_height_sp, upper)
}

pub fn build_tapered_contour(
    p0: StaffPoint,
    p3: StaffPoint,
    orientation: CurveOrientation,
    arch_height_sp: f64,
    shoulder_bias: f64,
    kind: CurveKind,
    config: &SlurTieLayoutConfig,
) -> TaperedStrokeContour {
    let dir = orientation.sign();
    let dx = p3.x_sp - p0.x_sp;
    let dy = p3.y_sp - p0.y_sp;
    let bias = shoulder_bias.clamp(-0.15, 0.15);
    let s1 = (config.shoulder_ratio + bias).clamp(0.12, 0.44);
    let s2 = (1.0 - config.shoulder_ratio + bias).clamp(0.56, 0.88);
    let ctrl_height = arch_height_sp / 0.75;

    let p1 = StaffPoint::new(p0.x_sp + dx * s1, p0.y_sp + dy * s1 + dir * ctrl_height);
    let p2 = StaffPoint::new(p0.x_sp + dx * s2, p0.y_sp + dy * s2 + dir * ctrl_height);
    let centerline = CubicBezier { p0, p1, p2, p3 };

    let mid_thickness = match kind {
        CurveKind::Slur => config.slur_mid_thickness_sp,
        CurveKind::Tie => config.tie_mid_thickness_sp,
    };
    let tip_half = 0.5 * config.tip_thickness_sp;
    let mid_ctrl_half = 0.5 * mid_thickness / 0.75;

    let outer = CubicBezier {
        p0: StaffPoint::new(p0.x_sp, p0.y_sp + dir * tip_half),
        p1: StaffPoint::new(p1.x_sp, p1.y_sp + dir * mid_ctrl_half),
        p2: StaffPoint::new(p2.x_sp, p2.y_sp + dir * mid_ctrl_half),
        p3: StaffPoint::new(p3.x_sp, p3.y_sp + dir * tip_half),
    };
    let inner = CubicBezier {
        p0: StaffPoint::new(p0.x_sp, p0.y_sp - dir * tip_half),
        p1: StaffPoint::new(p1.x_sp, p1.y_sp - dir * mid_ctrl_half),
        p2: StaffPoint::new(p2.x_sp, p2.y_sp - dir * mid_ctrl_half),
        p3: StaffPoint::new(p3.x_sp, p3.y_sp - dir * tip_half),
    };

    TaperedStrokeContour {
        centerline,
        outer,
        inner,
        tip_thickness_sp: config.tip_thickness_sp,
        mid_thickness_sp: mid_thickness,
    }
}

fn detect_collisions(
    contour: &TaperedStrokeContour,
    system_index: usize,
    obstacles: &[CollisionObstacle],
    config: &SlurTieLayoutConfig,
) -> (Vec<CollisionHit>, f64, f64) {
    let steps = config.sample_count.max(9);
    let mut hits_by_obstacle: BTreeMap<u64, CollisionHit> = BTreeMap::new();
    let mut weighted_t_sum = 0.0;
    let mut weight_sum = 0.0;

    for obs in obstacles {
        if obs.system_index != system_index {
            continue;
        }
        let inflated = obs.bounds.inflate(obs.clearance_sp);
        for i in 1..steps {
            let t = (i as f64) / (steps as f64);
            let center_pt = contour.centerline.evaluate(t);
            let half_thick = contour.half_thickness_at(t);
            let expanded = inflated.inflate(half_thick);
            let depth = expanded.penetration_depth_for_point(center_pt);
            if depth > EPSILON_SP {
                weighted_t_sum += t * depth;
                weight_sum += depth;
                let entry = hits_by_obstacle.entry(obs.obstacle_id);
                entry
                    .and_modify(|existing| {
                        if depth > existing.penetration_sp {
                            existing.penetration_sp = depth;
                            existing.sample_t = t;
                        }
                    })
                    .or_insert(CollisionHit {
                        obstacle_id: obs.obstacle_id,
                        kind: obs.kind,
                        sample_t: t,
                        penetration_sp: depth,
                    });
            }
        }
    }

    let mut max_penetration: f64 = 0.0;
    let mut hits = Vec::with_capacity(hits_by_obstacle.len());
    for hit in hits_by_obstacle.into_values() {
        max_penetration = max_penetration.max(hit.penetration_sp);
        hits.push(hit);
    }
    let centroid_t = if weight_sum > EPSILON_SP {
        weighted_t_sum / weight_sum
    } else {
        0.5
    };
    (hits, max_penetration, centroid_t)
}

fn has_staff_line_clash(
    contour: &TaperedStrokeContour,
    metrics: &SystemMetrics,
    config: &SlurTieLayoutConfig,
) -> bool {
    let apex = contour.centerline.evaluate(0.5);
    let apex_half_thick = contour.half_thickness_at(0.5);
    let threshold = config.staff_line_clearance_sp + apex_half_thick * 0.5;
    for line_y in metrics.staff_line_positions_sp {
        if (apex.y_sp - line_y).abs() < threshold {
            return true;
        }
    }
    false
}

fn score_segment(
    arch_height_sp: f64,
    initial_arch_height_sp: f64,
    hits: &[CollisionHit],
    staff_line_clash: bool,
    orientation_flipped: bool,
) -> LayoutQualityScore {
    let total_penetration: f64 = hits.iter().map(|h| h.penetration_sp).sum();
    let collision_penalty = (hits.len() as f64 * 12.0 + total_penetration * 35.0).min(70.0);
    let staff_line_penalty = if staff_line_clash { 8.0 } else { 0.0 };
    let ratio = (arch_height_sp / initial_arch_height_sp.max(EPSILON_SP)).max(1.0);
    let arch_ratio_penalty = ((ratio - 1.0) * 10.0).min(15.0);
    let flip_penalty = if orientation_flipped { 5.0 } else { 0.0 };
    let total_score =
        (100.0 - collision_penalty - staff_line_penalty - arch_ratio_penalty - flip_penalty)
            .clamp(0.0, 100.0);

    let grade = if hits.is_empty() && !staff_line_clash && total_score >= 90.0 {
        QualityGrade::Excellent
    } else if hits.is_empty() && total_score >= 78.0 {
        QualityGrade::Good
    } else if total_score >= 55.0 {
        QualityGrade::Acceptable
    } else {
        QualityGrade::NeedsManualReview
    };

    LayoutQualityScore {
        total_score,
        collision_penalty,
        staff_line_penalty,
        arch_ratio_penalty,
        flip_penalty,
        grade,
    }
}

struct SegmentSpec {
    system_index: usize,
    role: CurveSegmentRole,
    p0: StaffPoint,
    p3: StaffPoint,
    orientation: CurveOrientation,
    attachment_side: AttachmentSide,
    kind: CurveKind,
    orientation_flipped: bool,
}

fn solve_segment(
    spec: &SegmentSpec,
    metrics: &SystemMetrics,
    obstacles: &[CollisionObstacle],
    config: &SlurTieLayoutConfig,
) -> SolvedCurveSegment {
    let dir = spec.orientation.sign();
    let span_x = (spec.p3.x_sp - spec.p0.x_sp).abs();
    let initial_arch = compute_initial_arch_height(span_x, spec.kind, config);
    let mut arch_height = initial_arch;
    let mut start_y_offset = 0.0;
    let mut end_y_offset = 0.0;
    let mut shoulder_bias = 0.0;
    let mut trace = Vec::with_capacity(config.max_iterations + 1);

    let mut best_contour = build_tapered_contour(
        spec.p0,
        spec.p3,
        spec.orientation,
        arch_height,
        shoulder_bias,
        spec.kind,
        config,
    );
    let mut best_hits = Vec::new();
    let mut best_staff_clash = false;
    let mut best_arch = arch_height;
    let mut best_quality = LayoutQualityScore {
        total_score: -1.0,
        collision_penalty: 100.0,
        staff_line_penalty: 0.0,
        arch_ratio_penalty: 0.0,
        flip_penalty: 0.0,
        grade: QualityGrade::NeedsManualReview,
    };
    let mut iterations_used = 0usize;

    for iter in 0..=config.max_iterations {
        let p0 = StaffPoint::new(spec.p0.x_sp, spec.p0.y_sp + dir * start_y_offset);
        let p3 = StaffPoint::new(spec.p3.x_sp, spec.p3.y_sp + dir * end_y_offset);
        let contour = build_tapered_contour(
            p0,
            p3,
            spec.orientation,
            arch_height,
            shoulder_bias,
            spec.kind,
            config,
        );
        let (hits, max_pen, centroid_t) =
            detect_collisions(&contour, spec.system_index, obstacles, config);
        let staff_clash = has_staff_line_clash(&contour, metrics, config);
        let quality = score_segment(
            arch_height,
            initial_arch,
            &hits,
            staff_clash,
            spec.orientation_flipped,
        );

        trace.push(AvoidanceIterationTrace {
            iteration: iter,
            arch_height_sp: arch_height,
            start_y_offset_sp: start_y_offset,
            end_y_offset_sp: end_y_offset,
            shoulder_bias,
            max_penetration_sp: max_pen,
            collision_count: hits.len(),
            staff_line_clash: staff_clash,
        });

        if quality.total_score > best_quality.total_score {
            best_quality = quality;
            best_contour = contour;
            best_hits = hits.clone();
            best_staff_clash = staff_clash;
            best_arch = arch_height;
        }

        iterations_used = iter;
        if hits.is_empty() && !staff_clash {
            break;
        }

        if !hits.is_empty() {
            arch_height += config.lift_step_sp.max(max_pen * 1.15);
            if centroid_t < 0.42 {
                start_y_offset += config.endpoint_shift_step_sp;
                shoulder_bias = (shoulder_bias - 0.05).clamp(-0.15, 0.15);
            } else if centroid_t > 0.58 {
                end_y_offset += config.endpoint_shift_step_sp;
                shoulder_bias = (shoulder_bias + 0.05).clamp(-0.15, 0.15);
            } else {
                start_y_offset += 0.5 * config.endpoint_shift_step_sp;
                end_y_offset += 0.5 * config.endpoint_shift_step_sp;
            }
        } else if staff_clash {
            arch_height += 0.25;
        }
    }

    SolvedCurveSegment {
        system_index: spec.system_index,
        role: spec.role,
        orientation: spec.orientation,
        attachment_side: spec.attachment_side,
        contour: best_contour,
        arch_height_sp: best_arch,
        residual_hits: best_hits,
        staff_line_clash: best_staff_clash,
        iterations_used,
        trace,
        quality: best_quality,
    }
}

fn solve_curve_with_orientation(
    req: &CurveRequest,
    orientation: CurveOrientation,
    orientation_flipped: bool,
    systems: &BTreeMap<usize, SystemMetrics>,
    obstacles: &[CollisionObstacle],
    config: &SlurTieLayoutConfig,
) -> Result<Vec<SolvedCurveSegment>, SlurTieSpecError> {
    let attachment = resolve_attachment_side(req, orientation);
    let start_pt = compute_anchor_point(
        &req.start,
        true,
        req.kind,
        orientation,
        attachment,
        req.tie_fan_offset_sp,
        config,
    );
    let end_pt = compute_anchor_point(
        &req.end,
        false,
        req.kind,
        orientation,
        attachment,
        req.tie_fan_offset_sp,
        config,
    );

    if req.start.system_index == req.end.system_index {
        let metrics =
            systems
                .get(&req.start.system_index)
                .ok_or(SlurTieSpecError::MissingSystemMetrics {
                    curve_id: req.curve_id,
                    system_index: req.start.system_index,
                })?;
        let spec = SegmentSpec {
            system_index: req.start.system_index,
            role: CurveSegmentRole::SingleSpan,
            p0: start_pt,
            p3: end_pt,
            orientation,
            attachment_side: attachment,
            kind: req.kind,
            orientation_flipped,
        };
        Ok(vec![solve_segment(&spec, metrics, obstacles, config)])
    } else {
        let start_metrics =
            systems
                .get(&req.start.system_index)
                .ok_or(SlurTieSpecError::MissingSystemMetrics {
                    curve_id: req.curve_id,
                    system_index: req.start.system_index,
                })?;
        let end_metrics =
            systems
                .get(&req.end.system_index)
                .ok_or(SlurTieSpecError::MissingSystemMetrics {
                    curve_id: req.curve_id,
                    system_index: req.end.system_index,
                })?;

        let out_end_x = (start_metrics.content_end_x_sp + config.break_outgoing_extension_sp)
            .max(start_pt.x_sp + 1.0);
        let out_end_pt = StaffPoint::new(out_end_x, start_pt.y_sp + orientation.sign() * 0.15);

        let in_start_x = (end_metrics.content_start_x_sp - config.break_incoming_lead_in_sp)
            .min(end_pt.x_sp - 1.0);
        let in_start_pt = StaffPoint::new(in_start_x, end_pt.y_sp + orientation.sign() * 0.15);

        let outgoing_spec = SegmentSpec {
            system_index: req.start.system_index,
            role: CurveSegmentRole::BreakOutgoing,
            p0: start_pt,
            p3: out_end_pt,
            orientation,
            attachment_side: attachment,
            kind: req.kind,
            orientation_flipped,
        };
        let incoming_spec = SegmentSpec {
            system_index: req.end.system_index,
            role: CurveSegmentRole::BreakIncoming,
            p0: in_start_pt,
            p3: end_pt,
            orientation,
            attachment_side: attachment,
            kind: req.kind,
            orientation_flipped,
        };

        Ok(vec![
            solve_segment(&outgoing_spec, start_metrics, obstacles, config),
            solve_segment(&incoming_spec, end_metrics, obstacles, config),
        ])
    }
}

fn aggregate_quality(segments: &[SolvedCurveSegment]) -> LayoutQualityScore {
    if segments.is_empty() {
        return LayoutQualityScore {
            total_score: 0.0,
            collision_penalty: 0.0,
            staff_line_penalty: 0.0,
            arch_ratio_penalty: 0.0,
            flip_penalty: 0.0,
            grade: QualityGrade::NeedsManualReview,
        };
    }
    let count = segments.len() as f64;
    let total_score = segments.iter().map(|s| s.quality.total_score).sum::<f64>() / count;
    let collision_penalty = segments
        .iter()
        .map(|s| s.quality.collision_penalty)
        .sum::<f64>()
        / count;
    let staff_line_penalty = segments
        .iter()
        .map(|s| s.quality.staff_line_penalty)
        .sum::<f64>()
        / count;
    let arch_ratio_penalty = segments
        .iter()
        .map(|s| s.quality.arch_ratio_penalty)
        .sum::<f64>()
        / count;
    let flip_penalty = segments.iter().map(|s| s.quality.flip_penalty).sum::<f64>() / count;
    let any_hits = segments.iter().any(|s| !s.residual_hits.is_empty());
    let any_clash = segments.iter().any(|s| s.staff_line_clash);

    let grade = if !any_hits && !any_clash && total_score >= 90.0 {
        QualityGrade::Excellent
    } else if !any_hits && total_score >= 78.0 {
        QualityGrade::Good
    } else if total_score >= 55.0 {
        QualityGrade::Acceptable
    } else {
        QualityGrade::NeedsManualReview
    };

    LayoutQualityScore {
        total_score,
        collision_penalty,
        staff_line_penalty,
        arch_ratio_penalty,
        flip_penalty,
        grade,
    }
}

pub fn solve_single_curve(
    req: &CurveRequest,
    systems: &BTreeMap<usize, SystemMetrics>,
    obstacles: &[CollisionObstacle],
    config: &SlurTieLayoutConfig,
) -> Result<SolvedCurveResult, SlurTieSpecError> {
    validate_config(config)?;
    validate_anchor(req.curve_id, "start", &req.start)?;
    validate_anchor(req.curve_id, "end", &req.end)?;
    if !req.tie_fan_offset_sp.is_finite() {
        return Err(SlurTieSpecError::NonFiniteCoordinate {
            curve_id: req.curve_id,
            field: "tie_fan_offset_sp".to_string(),
        });
    }
    for metrics in systems.values() {
        validate_system_metrics(metrics)?;
    }
    validate_obstacles(obstacles)?;

    if req.end.system_index < req.start.system_index {
        return Err(SlurTieSpecError::InvalidSystemOrder {
            curve_id: req.curve_id,
            start_system: req.start.system_index,
            end_system: req.end.system_index,
        });
    }
    let system_delta = req.end.system_index - req.start.system_index;
    if system_delta > 1 {
        return Err(SlurTieSpecError::UnsupportedMultiSystemBreak {
            curve_id: req.curve_id,
            start_system: req.start.system_index,
            end_system: req.end.system_index,
        });
    }
    if system_delta == 0 && req.start.x_sp >= req.end.x_sp {
        return Err(SlurTieSpecError::InvalidHorizontalSpan {
            curve_id: req.curve_id,
            start_x_sp: req.start.x_sp,
            end_x_sp: req.end.x_sp,
        });
    }
    if req.kind == CurveKind::Tie && (req.start.notehead_y_sp - req.end.notehead_y_sp).abs() > 0.25
    {
        return Err(SlurTieSpecError::TiePitchMismatch {
            curve_id: req.curve_id,
            start_y_sp: req.start.notehead_y_sp,
            end_y_sp: req.end.notehead_y_sp,
        });
    }

    let initial_orientation = resolve_curve_orientation(req);
    let primary_segments =
        solve_curve_with_orientation(req, initial_orientation, false, systems, obstacles, config)?;
    let primary_quality = aggregate_quality(&primary_segments);
    let primary_has_hits = primary_segments.iter().any(|s| !s.residual_hits.is_empty());

    let can_flip = config.allow_orientation_flip
        && req.forced_orientation.is_none()
        && req.start.voice_lane == VoiceLane::Single
        && req.end.voice_lane == VoiceLane::Single
        && primary_has_hits;

    if can_flip {
        let flipped_orientation = initial_orientation.flip();
        let alt_segments = solve_curve_with_orientation(
            req,
            flipped_orientation,
            true,
            systems,
            obstacles,
            config,
        )?;
        let alt_quality = aggregate_quality(&alt_segments);
        if alt_quality.total_score > primary_quality.total_score {
            return Ok(SolvedCurveResult {
                curve_id: req.curve_id,
                kind: req.kind,
                initial_orientation,
                final_orientation: flipped_orientation,
                orientation_flipped: true,
                is_system_break: system_delta == 1,
                segments: alt_segments,
                overall_quality: alt_quality,
            });
        }
    }

    Ok(SolvedCurveResult {
        curve_id: req.curve_id,
        kind: req.kind,
        initial_orientation,
        final_orientation: initial_orientation,
        orientation_flipped: false,
        is_system_break: system_delta == 1,
        segments: primary_segments,
        overall_quality: primary_quality,
    })
}

pub fn solve_batch_layout(
    requests: &[CurveRequest],
    systems: &BTreeMap<usize, SystemMetrics>,
    obstacles: &[CollisionObstacle],
    config: &SlurTieLayoutConfig,
) -> Result<BatchLayoutReport, SlurTieSpecError> {
    validate_config(config)?;
    for metrics in systems.values() {
        validate_system_metrics(metrics)?;
    }
    validate_obstacles(obstacles)?;

    let mut seen_ids = BTreeSet::new();
    for req in requests {
        if !seen_ids.insert(req.curve_id) {
            return Err(SlurTieSpecError::DuplicateCurveId {
                curve_id: req.curve_id,
            });
        }
    }

    let mut results = BTreeMap::new();
    let mut total_segments = 0usize;
    let mut collision_free_segments = 0usize;
    let mut residual_collision_segments = 0usize;
    let mut flipped_orientation_count = 0usize;
    let mut system_break_split_count = 0usize;
    let mut max_iterations_used = 0usize;
    let mut quality_sum = 0.0;
    let mut obstacle_hit_histogram: BTreeMap<ObstacleKind, usize> = BTreeMap::new();
    let mut warnings = Vec::new();

    for req in requests {
        let solved = solve_single_curve(req, systems, obstacles, config)?;
        if solved.orientation_flipped {
            flipped_orientation_count += 1;
        }
        if solved.is_system_break {
            system_break_split_count += 1;
        }
        quality_sum += solved.overall_quality.total_score;

        for seg in &solved.segments {
            total_segments += 1;
            max_iterations_used = max_iterations_used.max(seg.iterations_used);
            if seg.residual_hits.is_empty() {
                collision_free_segments += 1;
            } else {
                residual_collision_segments += 1;
                for hit in &seg.residual_hits {
                    *obstacle_hit_histogram.entry(hit.kind).or_insert(0) += 1;
                }
                warnings.push(DiagnosticWarning {
                    curve_id: solved.curve_id,
                    system_index: seg.system_index,
                    message: format!(
                        "连线 {} 在谱行 {} 经 {} 轮避让后仍存在 {} 处残余碰撞，建议人工微调控制点",
                        solved.curve_id,
                        seg.system_index,
                        seg.iterations_used,
                        seg.residual_hits.len()
                    ),
                });
            }
            if seg.staff_line_clash {
                warnings.push(DiagnosticWarning {
                    curve_id: solved.curve_id,
                    system_index: seg.system_index,
                    message: format!(
                        "连线 {} 在谱行 {} 弧顶与五线谱谱线过于贴近，建议适当微调弧高",
                        solved.curve_id, seg.system_index
                    ),
                });
            }
        }

        results.insert(solved.curve_id, solved);
    }

    let average_quality_score = if results.is_empty() {
        100.0
    } else {
        quality_sum / (results.len() as f64)
    };

    Ok(BatchLayoutReport {
        results,
        diagnostics: CollisionAvoidanceDiagnostics {
            total_curves: requests.len(),
            total_segments,
            collision_free_segments,
            residual_collision_segments,
            flipped_orientation_count,
            system_break_split_count,
            max_iterations_used,
            average_quality_score,
            obstacle_hit_histogram,
            warnings,
        },
    })
}

#[cfg(test)]
mod tests;
