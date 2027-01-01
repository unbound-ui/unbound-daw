use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CurveKind {
    Slur,
    Tie,
    PhraseSlur,
}

impl CurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Slur => "圆滑线",
            Self::Tie => "连音线",
            Self::PhraseSlur => "乐句连线",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Slur => 1,
            Self::Tie => 2,
            Self::PhraseSlur => 3,
        }
    }
}

impl fmt::Display for CurveKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlacementSide {
    Above,
    Below,
}

impl PlacementSide {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Above => "谱表上方",
            Self::Below => "谱表下方",
        }
    }

    pub fn sign(self) -> f64 {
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

impl fmt::Display for PlacementSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrientationRule {
    Auto,
    ForceAbove,
    ForceBelow,
    OppositeStems,
    MixedVoiceUpper,
    MixedVoiceLower,
}

impl OrientationRule {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Auto => "自动朝向",
            Self::ForceAbove => "强制上方",
            Self::ForceBelow => "强制下方",
            Self::OppositeStems => "背离符干",
            Self::MixedVoiceUpper => "多声部上声部",
            Self::MixedVoiceLower => "多声部下声部",
        }
    }
}

impl fmt::Display for OrientationRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

impl StemDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "符干朝上",
            Self::Down => "符干朝下",
            Self::None => "无符干",
        }
    }
}

impl fmt::Display for StemDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorRole {
    Notehead,
    StemTip,
    SystemEdge,
}

impl AnchorRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头锚点",
            Self::StemTip => "符干端点",
            Self::SystemEdge => "行尾断线锚点",
        }
    }
}

impl fmt::Display for AnchorRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Accidental,
    Articulation,
    LedgerLine,
}

impl ObstacleKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头",
            Self::Stem => "符干",
            Self::Accidental => "变音记号",
            Self::Articulation => "奏法记号",
            Self::LedgerLine => "加线",
        }
    }
}

impl fmt::Display for ObstacleKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BreakSegmentRole {
    Complete,
    LeadingSplit,
    MiddleContinuation,
    TrailingSplit,
}

impl BreakSegmentRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Complete => "完整曲线",
            Self::LeadingSplit => "跨行前段",
            Self::MiddleContinuation => "跨行中段",
            Self::TrailingSplit => "跨行尾段",
        }
    }
}

impl fmt::Display for BreakSegmentRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvoidanceSpecError {
    NonFiniteCoordinate(&'static str),
    NonFiniteParameter(&'static str),
    InvalidStaffSpace,
    InvalidThickness,
    InvalidArchConstraint,
    InvalidSlopeLimit,
    InvalidClearance,
    InvalidHandleRatio,
    InvalidSampleCount,
    InvalidMaxIterations,
    InvalidLiftFactor,
    InvalidStubLength,
    InvalidSpanOrder,
    DegenerateAnchorDistance,
    InvalidBoxBounds(u64),
    InvalidSystemRange,
    DuplicateSystemIndex(u16),
    MissingSystemDefinition(u16),
    NonMonotonicSystemOrder,
}

impl AvoidanceSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteCoordinate(field) => format!("坐标字段存在非有限数值：{field}"),
            Self::NonFiniteParameter(field) => format!("配置参数存在非有限数值：{field}"),
            Self::InvalidStaffSpace => "谱间距离必须大于零且为有限值".to_string(),
            Self::InvalidThickness => "曲线中段与端点线宽必须大于零且端点不大于中段".to_string(),
            Self::InvalidArchConstraint => {
                "拱高上下限无效：最小值需大于零且不大于最大值".to_string()
            }
            Self::InvalidSlopeLimit => "端点最大斜率限制必须为正且为有限值".to_string(),
            Self::InvalidClearance => "碰撞避让安全边距不能为负数".to_string(),
            Self::InvalidHandleRatio => "贝塞尔控制柄比例必须位于 (0.05, 0.49] 区间内".to_string(),
            Self::InvalidSampleCount => "曲线采样点数必须介于 8 与 512 之间".to_string(),
            Self::InvalidMaxIterations => "碰撞抬升最大迭代次数必须大于零".to_string(),
            Self::InvalidLiftFactor => "碰撞抬升步长系数必须大于零".to_string(),
            Self::InvalidStubLength => "跨行断线延伸长度必须大于零".to_string(),
            Self::InvalidSpanOrder => "终点横坐标必须大于起点横坐标或跨行序号递增".to_string(),
            Self::DegenerateAnchorDistance => {
                "起止锚点水平跨度过小，无法拟合有效三次贝塞尔曲线".to_string()
            }
            Self::InvalidBoxBounds(id) => format!("障碍物包围盒边界无效，编号：{id}"),
            Self::InvalidSystemRange => "谱表行边界无效：结束横坐标必须大于起始横坐标".to_string(),
            Self::DuplicateSystemIndex(idx) => format!("存在重复的谱表行序号：{idx}"),
            Self::MissingSystemDefinition(idx) => format!("未找到指定的谱表行定义：{idx}"),
            Self::NonMonotonicSystemOrder => "跨行连线终点行序号不能小于起点行序号".to_string(),
        }
    }
}

impl fmt::Display for AvoidanceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AvoidanceSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn new(x: f64, y: f64) -> Result<Self, AvoidanceSpecError> {
        if !x.is_finite() {
            return Err(AvoidanceSpecError::NonFiniteCoordinate("横坐标"));
        }
        if !y.is_finite() {
            return Err(AvoidanceSpecError::NonFiniteCoordinate("纵坐标"));
        }
        Ok(Self {
            x: normalize_zero(x),
            y: normalize_zero(y),
        })
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: normalize_zero(self.x + (other.x - self.x) * t),
            y: normalize_zero(self.y + (other.y - self.y) * t),
        }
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
    pub fn new(
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
        owner_id: u64,
    ) -> Result<Self, AvoidanceSpecError> {
        if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
            return Err(AvoidanceSpecError::InvalidBoxBounds(owner_id));
        }
        if max_x < min_x || max_y < min_y {
            return Err(AvoidanceSpecError::InvalidBoxBounds(owner_id));
        }
        Ok(Self {
            min_x: normalize_zero(min_x),
            min_y: normalize_zero(min_y),
            max_x: normalize_zero(max_x),
            max_y: normalize_zero(max_y),
        })
    }

    pub fn expanded(self, margin: f64) -> Self {
        Self {
            min_x: normalize_zero(self.min_x - margin),
            min_y: normalize_zero(self.min_y - margin),
            max_x: normalize_zero(self.max_x + margin),
            max_y: normalize_zero(self.max_y + margin),
        }
    }

    pub fn contains_point(self, p: Point2D) -> bool {
        p.x >= self.min_x && p.x <= self.max_x && p.y >= self.min_y && p.y <= self.max_y
    }

    pub fn signed_clearance_from_side(self, p: Point2D, side: PlacementSide) -> f64 {
        match side {
            PlacementSide::Above => p.y - self.max_y,
            PlacementSide::Below => self.min_y - p.y,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurNoteAnchor {
    pub id: u64,
    pub x: f64,
    pub notehead_y: f64,
    pub stem_tip_y: f64,
    pub stem_direction: StemDirection,
    pub voice_index: u8,
    pub system_index: u16,
}

impl SlurNoteAnchor {
    pub fn validate(&self) -> Result<(), AvoidanceSpecError> {
        if !self.x.is_finite() || !self.notehead_y.is_finite() || !self.stem_tip_y.is_finite() {
            return Err(AvoidanceSpecError::NonFiniteCoordinate("音符锚点"));
        }
        Ok(())
    }

    pub fn envelope_y(&self, side: PlacementSide, staff_space: f64) -> f64 {
        let half_head = staff_space * 0.52;
        match side {
            PlacementSide::Above => {
                let stem_bound = if self.stem_direction == StemDirection::Up {
                    self.stem_tip_y
                } else {
                    self.notehead_y + half_head
                };
                stem_bound.max(self.notehead_y + half_head)
            }
            PlacementSide::Below => {
                let stem_bound = if self.stem_direction == StemDirection::Down {
                    self.stem_tip_y
                } else {
                    self.notehead_y - half_head
                };
                stem_bound.min(self.notehead_y - half_head)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleBox {
    pub id: u64,
    pub kind: ObstacleKind,
    pub bounds: Rect2D,
    pub system_index: u16,
    pub priority: u8,
}

impl ObstacleBox {
    pub fn validate(&self) -> Result<(), AvoidanceSpecError> {
        let _ = Rect2D::new(
            self.bounds.min_x,
            self.bounds.min_y,
            self.bounds.max_x,
            self.bounds.max_y,
            self.id,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBreakBoundary {
    pub system_index: u16,
    pub start_x: f64,
    pub end_x: f64,
    pub baseline_y: f64,
}

impl SystemBreakBoundary {
    pub fn validate(&self) -> Result<(), AvoidanceSpecError> {
        if !self.start_x.is_finite() || !self.end_x.is_finite() || !self.baseline_y.is_finite() {
            return Err(AvoidanceSpecError::NonFiniteCoordinate("谱表行边界"));
        }
        if self.end_x <= self.start_x {
            return Err(AvoidanceSpecError::InvalidSystemRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvoidanceConfig {
    pub staff_space: f64,
    pub mid_thickness: f64,
    pub end_thickness: f64,
    pub min_arch_height: f64,
    pub max_arch_height: f64,
    pub arch_ratio: f64,
    pub max_endpoint_slope: f64,
    pub clearance_margin: f64,
    pub handle_ratio: f64,
    pub sample_count: usize,
    pub max_lift_iterations: usize,
    pub lift_step_factor: f64,
    pub tie_max_arch_height: f64,
    pub cross_system_stub_length: f64,
}

impl Default for AvoidanceConfig {
    fn default() -> Self {
        Self {
            staff_space: 10.0,
            mid_thickness: 2.2,
            end_thickness: 0.7,
            min_arch_height: 8.0,
            max_arch_height: 48.0,
            arch_ratio: 0.22,
            max_endpoint_slope: 0.85,
            clearance_margin: 3.0,
            handle_ratio: 0.28,
            sample_count: 32,
            max_lift_iterations: 24,
            lift_step_factor: 1.15,
            tie_max_arch_height: 16.0,
            cross_system_stub_length: 18.0,
        }
    }
}

impl AvoidanceConfig {
    pub fn validate(&self) -> Result<(), AvoidanceSpecError> {
        let checks = [
            (self.staff_space, "谱间距离"),
            (self.mid_thickness, "中段线宽"),
            (self.end_thickness, "端点线宽"),
            (self.min_arch_height, "最小拱高"),
            (self.max_arch_height, "最大拱高"),
            (self.arch_ratio, "拱高比例"),
            (self.max_endpoint_slope, "最大端点斜率"),
            (self.clearance_margin, "安全边距"),
            (self.handle_ratio, "控制柄比例"),
            (self.lift_step_factor, "抬升步长系数"),
            (self.tie_max_arch_height, "连音线最大拱高"),
            (self.cross_system_stub_length, "跨行断线长度"),
        ];
        for (value, label) in checks {
            if !value.is_finite() {
                return Err(AvoidanceSpecError::NonFiniteParameter(label));
            }
        }
        if self.staff_space <= 0.0 {
            return Err(AvoidanceSpecError::InvalidStaffSpace);
        }
        if self.mid_thickness <= 0.0
            || self.end_thickness <= 0.0
            || self.end_thickness > self.mid_thickness
        {
            return Err(AvoidanceSpecError::InvalidThickness);
        }
        if self.min_arch_height <= 0.0
            || self.max_arch_height < self.min_arch_height
            || self.arch_ratio <= 0.0
            || self.tie_max_arch_height <= 0.0
        {
            return Err(AvoidanceSpecError::InvalidArchConstraint);
        }
        if self.max_endpoint_slope <= 0.0 {
            return Err(AvoidanceSpecError::InvalidSlopeLimit);
        }
        if self.clearance_margin < 0.0 {
            return Err(AvoidanceSpecError::InvalidClearance);
        }
        if self.handle_ratio <= 0.05 || self.handle_ratio > 0.49 {
            return Err(AvoidanceSpecError::InvalidHandleRatio);
        }
        if self.sample_count < 8 || self.sample_count > 512 {
            return Err(AvoidanceSpecError::InvalidSampleCount);
        }
        if self.max_lift_iterations == 0 {
            return Err(AvoidanceSpecError::InvalidMaxIterations);
        }
        if self.lift_step_factor <= 0.0 {
            return Err(AvoidanceSpecError::InvalidLiftFactor);
        }
        if self.cross_system_stub_length <= 0.0 {
            return Err(AvoidanceSpecError::InvalidStubLength);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier2D {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezier2D {
    pub fn eval(&self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let b0 = u * u * u;
        let b1 = 3.0 * u * u * t;
        let b2 = 3.0 * u * t * t;
        let b3 = t * t * t;
        Point2D {
            x: normalize_zero(b0 * self.p0.x + b1 * self.p1.x + b2 * self.p2.x + b3 * self.p3.x),
            y: normalize_zero(b0 * self.p0.y + b1 * self.p1.y + b2 * self.p2.y + b3 * self.p3.y),
        }
    }

    pub fn derivative(&self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let c0 = 3.0 * u * u;
        let c1 = 6.0 * u * t;
        let c2 = 3.0 * t * t;
        Point2D {
            x: normalize_zero(
                c0 * (self.p1.x - self.p0.x)
                    + c1 * (self.p2.x - self.p1.x)
                    + c2 * (self.p3.x - self.p2.x),
            ),
            y: normalize_zero(
                c0 * (self.p1.y - self.p0.y)
                    + c1 * (self.p2.y - self.p1.y)
                    + c2 * (self.p3.y - self.p2.y),
            ),
        }
    }

    pub fn endpoint_slopes(&self) -> (f64, f64) {
        let dx0 = (self.p1.x - self.p0.x).abs().max(1.0e-6);
        let dy0 = self.p1.y - self.p0.y;
        let dx1 = (self.p3.x - self.p2.x).abs().max(1.0e-6);
        let dy1 = self.p3.y - self.p2.y;
        (normalize_zero(dy0 / dx0), normalize_zero(dy1 / dx1))
    }

    pub fn arc_length_approx(&self, samples: usize) -> f64 {
        let steps = samples.max(4);
        let mut prev = self.p0;
        let mut total = 0.0;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let curr = self.eval(t);
            total += prev.distance_to(curr);
            prev = curr;
        }
        normalize_zero(total)
    }

    pub fn arch_height_from_chord(&self, side: PlacementSide, samples: usize) -> f64 {
        let steps = samples.max(8);
        let mut max_dev = 0.0_f64;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let curve_pt = self.eval(t);
            let chord_y = self.p0.y + (self.p3.y - self.p0.y) * t;
            let dev = (curve_pt.y - chord_y) * side.sign();
            if dev > max_dev {
                max_dev = dev;
            }
        }
        normalize_zero(max_dev)
    }

    pub fn split_at(&self, t: f64) -> (Self, Self) {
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

    pub fn build_thickness_outlines(
        &self,
        side: PlacementSide,
        mid_thickness: f64,
        end_thickness: f64,
    ) -> (Self, Self) {
        let sign = side.sign();
        let half_end = end_thickness * 0.5;
        let half_mid = mid_thickness * 0.5;
        let upper = Self {
            p0: Point2D {
                x: self.p0.x,
                y: normalize_zero(self.p0.y + sign * half_end),
            },
            p1: Point2D {
                x: self.p1.x,
                y: normalize_zero(self.p1.y + sign * half_mid),
            },
            p2: Point2D {
                x: self.p2.x,
                y: normalize_zero(self.p2.y + sign * half_mid),
            },
            p3: Point2D {
                x: self.p3.x,
                y: normalize_zero(self.p3.y + sign * half_end),
            },
        };
        let lower = Self {
            p0: Point2D {
                x: self.p0.x,
                y: normalize_zero(self.p0.y - sign * half_end),
            },
            p1: Point2D {
                x: self.p1.x,
                y: normalize_zero(self.p1.y - sign * half_mid),
            },
            p2: Point2D {
                x: self.p2.x,
                y: normalize_zero(self.p2.y - sign * half_mid),
            },
            p3: Point2D {
                x: self.p3.x,
                y: normalize_zero(self.p3.y - sign * half_end),
            },
        };
        (upper, lower)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvoidanceDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
    pub obstacle_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolvedCurveSegment {
    pub role: BreakSegmentRole,
    pub system_index: u16,
    pub side: PlacementSide,
    pub start_role: AnchorRole,
    pub end_role: AnchorRole,
    pub center_curve: CubicBezier2D,
    pub upper_outline: CubicBezier2D,
    pub lower_outline: CubicBezier2D,
    pub arch_height: f64,
    pub start_slope: f64,
    pub end_slope: f64,
    pub min_clearance: f64,
    pub collision_count: usize,
    pub lift_iterations: usize,
    pub arc_length: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurAvoidanceReport {
    pub kind: CurveKind,
    pub side: PlacementSide,
    pub segments: Vec<SolvedCurveSegment>,
    pub obstacle_hits_by_kind: BTreeMap<String, usize>,
    pub diagnostics: Vec<AvoidanceDiagnostic>,
    pub total_arc_length: f64,
    pub min_clearance: f64,
    pub digest_fnv1a64: u64,
}

pub fn resolve_placement_side(
    kind: CurveKind,
    rule: OrientationRule,
    start: &SlurNoteAnchor,
    end: &SlurNoteAnchor,
    middle_notes: &[SlurNoteAnchor],
) -> PlacementSide {
    match rule {
        OrientationRule::ForceAbove => PlacementSide::Above,
        OrientationRule::ForceBelow => PlacementSide::Below,
        OrientationRule::MixedVoiceUpper => PlacementSide::Above,
        OrientationRule::MixedVoiceLower => PlacementSide::Below,
        OrientationRule::OppositeStems | OrientationRule::Auto => {
            let mut up_count = 0usize;
            let mut down_count = 0usize;
            let mut iter_count = 0usize;
            let all_slice = [start, end];
            for anchor in all_slice {
                iter_count += 1;
                match anchor.stem_direction {
                    StemDirection::Up => up_count += 1,
                    StemDirection::Down => down_count += 1,
                    StemDirection::None => {}
                }
            }
            for anchor in middle_notes {
                iter_count += 1;
                match anchor.stem_direction {
                    StemDirection::Up => up_count += 1,
                    StemDirection::Down => down_count += 1,
                    StemDirection::None => {}
                }
            }
            if up_count > down_count {
                PlacementSide::Below
            } else if down_count > up_count {
                PlacementSide::Above
            } else if kind == CurveKind::Tie {
                if start.stem_direction == StemDirection::Up {
                    PlacementSide::Below
                } else {
                    PlacementSide::Above
                }
            } else {
                let voice_sum = start.voice_index as usize + end.voice_index as usize;
                if iter_count > 0 && voice_sum % 2 == 1 {
                    PlacementSide::Below
                } else {
                    PlacementSide::Above
                }
            }
        }
    }
}

pub fn select_anchor_point(
    anchor: &SlurNoteAnchor,
    side: PlacementSide,
    kind: CurveKind,
    staff_space: f64,
) -> (Point2D, AnchorRole) {
    let head_offset = staff_space * 0.65;
    let stem_offset = staff_space * 0.45;
    if kind == CurveKind::Tie {
        let y = normalize_zero(anchor.notehead_y + side.sign() * head_offset);
        return (Point2D { x: anchor.x, y }, AnchorRole::Notehead);
    }
    let attach_to_stem = matches!(
        (side, anchor.stem_direction),
        (PlacementSide::Above, StemDirection::Up) | (PlacementSide::Below, StemDirection::Down)
    );
    if attach_to_stem {
        let y = normalize_zero(anchor.stem_tip_y + side.sign() * stem_offset);
        (Point2D { x: anchor.x, y }, AnchorRole::StemTip)
    } else {
        let y = normalize_zero(anchor.notehead_y + side.sign() * head_offset);
        (Point2D { x: anchor.x, y }, AnchorRole::Notehead)
    }
}

pub fn fit_initial_cubic(
    kind: CurveKind,
    side: PlacementSide,
    p0: Point2D,
    p3: Point2D,
    middle_notes: &[SlurNoteAnchor],
    config: &AvoidanceConfig,
) -> Result<CubicBezier2D, AvoidanceSpecError> {
    config.validate()?;
    let span_x = p3.x - p0.x;
    if span_x <= 1.0e-3 {
        return Err(AvoidanceSpecError::DegenerateAnchorDistance);
    }
    let sign = side.sign();
    let max_arch = if kind == CurveKind::Tie {
        config.tie_max_arch_height.min(config.max_arch_height)
    } else {
        config.max_arch_height
    };
    let mut base_arch = (span_x * config.arch_ratio).clamp(config.min_arch_height, max_arch);
    let mut max_env_push = 0.0_f64;
    for note in middle_notes {
        if note.x <= p0.x || note.x >= p3.x {
            continue;
        }
        let t = (note.x - p0.x) / span_x;
        let chord_y = p0.y + (p3.y - p0.y) * t;
        let env_y = note.envelope_y(side, config.staff_space) + sign * config.clearance_margin;
        let push = (env_y - chord_y) * sign;
        if push > max_env_push {
            max_env_push = push;
        }
    }
    if max_env_push > base_arch {
        base_arch = max_env_push.clamp(config.min_arch_height, max_arch);
    }
    let dx = span_x * config.handle_ratio;
    let chord_dy = p3.y - p0.y;
    let p1 = Point2D {
        x: normalize_zero(p0.x + dx),
        y: normalize_zero(p0.y + chord_dy * config.handle_ratio + sign * base_arch),
    };
    let p2 = Point2D {
        x: normalize_zero(p3.x - dx),
        y: normalize_zero(p3.y - chord_dy * config.handle_ratio + sign * base_arch),
    };
    let fitted = CubicBezier2D { p0, p1, p2, p3 };
    Ok(clamp_endpoint_slopes(fitted, config.max_endpoint_slope))
}

pub fn clamp_endpoint_slopes(curve: CubicBezier2D, max_slope: f64) -> CubicBezier2D {
    let dx0 = (curve.p1.x - curve.p0.x).abs().max(1.0e-6);
    let max_dy0 = max_slope * dx0;
    let dy0 = (curve.p1.y - curve.p0.y).clamp(-max_dy0, max_dy0);
    let dx1 = (curve.p3.x - curve.p2.x).abs().max(1.0e-6);
    let max_dy1 = max_slope * dx1;
    let dy1 = (curve.p3.y - curve.p2.y).clamp(-max_dy1, max_dy1);
    CubicBezier2D {
        p0: curve.p0,
        p1: Point2D {
            x: curve.p1.x,
            y: normalize_zero(curve.p0.y + dy0),
        },
        p2: Point2D {
            x: curve.p2.x,
            y: normalize_zero(curve.p3.y - dy1),
        },
        p3: curve.p3,
    }
}

pub fn enforce_arch_height(
    curve: CubicBezier2D,
    side: PlacementSide,
    min_arch: f64,
    max_arch: f64,
    samples: usize,
) -> CubicBezier2D {
    let current = curve.arch_height_from_chord(side, samples);
    let target = current.clamp(min_arch, max_arch);
    if (current - target).abs() <= 1.0e-6 {
        return curve;
    }
    let sign = side.sign();
    let delta = target - current;
    CubicBezier2D {
        p0: curve.p0,
        p1: Point2D {
            x: curve.p1.x,
            y: normalize_zero(curve.p1.y + sign * delta),
        },
        p2: Point2D {
            x: curve.p2.x,
            y: normalize_zero(curve.p2.y + sign * delta),
        },
        p3: curve.p3,
    }
}

pub fn audit_curve_collisions(
    curve: CubicBezier2D,
    side: PlacementSide,
    obstacles: &[ObstacleBox],
    config: &AvoidanceConfig,
) -> (
    usize,
    f64,
    f64,
    BTreeMap<String, usize>,
    Vec<AvoidanceDiagnostic>,
) {
    let mut hits = 0usize;
    let mut max_penetration = 0.0_f64;
    let mut min_clearance = f64::INFINITY;
    let mut hits_by_kind = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let steps = config.sample_count;
    for obs in obstacles {
        let expanded = obs.bounds.expanded(config.clearance_margin);
        let mut obs_hit = false;
        let mut obs_min_clearance = f64::INFINITY;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let p = curve.eval(t);
            if p.x < expanded.min_x || p.x > expanded.max_x {
                continue;
            }
            let c = expanded.signed_clearance_from_side(p, side);
            if c < obs_min_clearance {
                obs_min_clearance = c;
            }
            if c < 0.0 {
                obs_hit = true;
                let pen = -c;
                if pen > max_penetration {
                    max_penetration = pen;
                }
            }
        }
        if obs_min_clearance.is_finite() && obs_min_clearance < min_clearance {
            min_clearance = obs_min_clearance;
        }
        if obs_hit {
            hits += 1;
            let key = obs.kind.label_zh().to_string();
            let entry = hits_by_kind.entry(key).or_insert(0);
            *entry += 1;
            diagnostics.push(AvoidanceDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "SLUR_COLLISION_DETECTED",
                message_zh: format!(
                    "圆滑线与{}发生间距不足（编号 {}）",
                    obs.kind.label_zh(),
                    obs.id
                ),
                obstacle_id: Some(obs.id),
            });
        }
    }
    if !min_clearance.is_finite() {
        min_clearance = config.clearance_margin;
    }
    (
        hits,
        normalize_zero(max_penetration),
        normalize_zero(min_clearance),
        hits_by_kind,
        diagnostics,
    )
}

pub fn solve_single_segment(
    kind: CurveKind,
    role: BreakSegmentRole,
    system_index: u16,
    side: PlacementSide,
    p0: Point2D,
    start_role: AnchorRole,
    p3: Point2D,
    end_role: AnchorRole,
    middle_notes: &[SlurNoteAnchor],
    obstacles: &[ObstacleBox],
    config: &AvoidanceConfig,
) -> Result<
    (
        SolvedCurveSegment,
        BTreeMap<String, usize>,
        Vec<AvoidanceDiagnostic>,
    ),
    AvoidanceSpecError,
> {
    config.validate()?;
    for note in middle_notes {
        note.validate()?;
    }
    for obs in obstacles {
        obs.validate()?;
    }
    let filtered_obs: Vec<ObstacleBox> = obstacles
        .iter()
        .copied()
        .filter(|o| o.system_index == system_index)
        .collect();
    let max_arch = if kind == CurveKind::Tie {
        config.tie_max_arch_height.min(config.max_arch_height)
    } else {
        config.max_arch_height
    };
    let mut curve = fit_initial_cubic(kind, side, p0, p3, middle_notes, config)?;
    let mut iterations = 0usize;
    let mut final_hits = 0usize;
    let mut final_min_clearance = config.clearance_margin;
    let mut final_hits_map = BTreeMap::new();
    let mut final_diags = Vec::new();
    let sign = side.sign();
    for iter in 0..config.max_lift_iterations {
        let (hits, max_pen, min_clear, hits_map, diags) =
            audit_curve_collisions(curve, side, &filtered_obs, config);
        final_hits = hits;
        final_min_clearance = min_clear;
        final_hits_map = hits_map;
        final_diags = diags;
        if hits == 0 {
            iterations = iter;
            break;
        }
        iterations = iter + 1;
        let lift = (max_pen * config.lift_step_factor).max(config.staff_space * 0.15);
        let lifted = CubicBezier2D {
            p0: curve.p0,
            p1: Point2D {
                x: curve.p1.x,
                y: normalize_zero(curve.p1.y + sign * lift),
            },
            p2: Point2D {
                x: curve.p2.x,
                y: normalize_zero(curve.p2.y + sign * lift),
            },
            p3: curve.p3,
        };
        let clamped_slope = clamp_endpoint_slopes(lifted, config.max_endpoint_slope);
        let next_curve = enforce_arch_height(
            clamped_slope,
            side,
            config.min_arch_height,
            max_arch,
            config.sample_count,
        );
        if (next_curve.p1.y - curve.p1.y).abs() <= 1.0e-5
            && (next_curve.p2.y - curve.p2.y).abs() <= 1.0e-5
        {
            break;
        }
        curve = next_curve;
    }
    if final_hits > 0 {
        final_diags.push(AvoidanceDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: "SLUR_CLEARANCE_EXHAUSTED",
            message_zh: format!("已达到拱高或迭代上限，仍有 {final_hits} 处障碍物未完全避让"),
            obstacle_id: None,
        });
    } else if iterations > 0 {
        final_diags.push(AvoidanceDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "SLUR_AUTO_LIFTED",
            message_zh: format!("已通过 {iterations} 次自动抬升迭代完成碰撞避让"),
            obstacle_id: None,
        });
    }
    let (upper_outline, lower_outline) =
        curve.build_thickness_outlines(side, config.mid_thickness, config.end_thickness);
    let (start_slope, end_slope) = curve.endpoint_slopes();
    let arch_height = curve.arch_height_from_chord(side, config.sample_count);
    let arc_length = curve.arc_length_approx(config.sample_count);
    let segment = SolvedCurveSegment {
        role,
        system_index,
        side,
        start_role,
        end_role,
        center_curve: curve,
        upper_outline,
        lower_outline,
        arch_height,
        start_slope,
        end_slope,
        min_clearance: final_min_clearance,
        collision_count: final_hits,
        lift_iterations: iterations,
        arc_length,
    };
    Ok((segment, final_hits_map, final_diags))
}

pub fn solve_cross_system_slur(
    kind: CurveKind,
    rule: OrientationRule,
    start: &SlurNoteAnchor,
    end: &SlurNoteAnchor,
    middle_notes: &[SlurNoteAnchor],
    obstacles: &[ObstacleBox],
    systems: &[SystemBreakBoundary],
    config: &AvoidanceConfig,
) -> Result<SlurAvoidanceReport, AvoidanceSpecError> {
    config.validate()?;
    start.validate()?;
    end.validate()?;
    if end.system_index < start.system_index {
        return Err(AvoidanceSpecError::NonMonotonicSystemOrder);
    }
    if end.system_index == start.system_index && end.x <= start.x {
        return Err(AvoidanceSpecError::InvalidSpanOrder);
    }
    let mut sys_map = BTreeMap::new();
    for sys in systems {
        sys.validate()?;
        if sys_map.contains_key(&sys.system_index) {
            return Err(AvoidanceSpecError::DuplicateSystemIndex(sys.system_index));
        }
        sys_map.insert(sys.system_index, *sys);
    }
    let side = resolve_placement_side(kind, rule, start, end, middle_notes);
    let mut segments = Vec::new();
    let mut total_hits_by_kind = BTreeMap::new();
    let mut diagnostics = Vec::new();
    if start.system_index == end.system_index {
        let (p0, sr) = select_anchor_point(start, side, kind, config.staff_space);
        let (p3, er) = select_anchor_point(end, side, kind, config.staff_space);
        let sys_notes: Vec<SlurNoteAnchor> = middle_notes
            .iter()
            .copied()
            .filter(|n| n.system_index == start.system_index)
            .collect();
        let (seg, hits, mut diags) = solve_single_segment(
            kind,
            BreakSegmentRole::Complete,
            start.system_index,
            side,
            p0,
            sr,
            p3,
            er,
            &sys_notes,
            obstacles,
            config,
        )?;
        merge_counts(&mut total_hits_by_kind, hits);
        diagnostics.append(&mut diags);
        segments.push(seg);
    } else {
        for sys_idx in start.system_index..=end.system_index {
            let sys = match sys_map.get(&sys_idx) {
                Some(v) => *v,
                None => return Err(AvoidanceSpecError::MissingSystemDefinition(sys_idx)),
            };
            let (role, p0, sr, p3, er) = if sys_idx == start.system_index {
                let (a, r) = select_anchor_point(start, side, kind, config.staff_space);
                let edge_x = (a.x + config.cross_system_stub_length).max(sys.end_x);
                (
                    BreakSegmentRole::LeadingSplit,
                    a,
                    r,
                    Point2D { x: edge_x, y: a.y },
                    AnchorRole::SystemEdge,
                )
            } else if sys_idx == end.system_index {
                let (b, r) = select_anchor_point(end, side, kind, config.staff_space);
                let edge_x = (b.x - config.cross_system_stub_length).min(sys.start_x);
                (
                    BreakSegmentRole::TrailingSplit,
                    Point2D { x: edge_x, y: b.y },
                    AnchorRole::SystemEdge,
                    b,
                    r,
                )
            } else {
                let y = normalize_zero(sys.baseline_y + side.sign() * config.staff_space * 2.0);
                (
                    BreakSegmentRole::MiddleContinuation,
                    Point2D { x: sys.start_x, y },
                    AnchorRole::SystemEdge,
                    Point2D { x: sys.end_x, y },
                    AnchorRole::SystemEdge,
                )
            };
            let sys_notes: Vec<SlurNoteAnchor> = middle_notes
                .iter()
                .copied()
                .filter(|n| n.system_index == sys_idx)
                .collect();
            let (seg, hits, mut diags) = solve_single_segment(
                kind, role, sys_idx, side, p0, sr, p3, er, &sys_notes, obstacles, config,
            )?;
            merge_counts(&mut total_hits_by_kind, hits);
            diagnostics.append(&mut diags);
            segments.push(seg);
        }
    }
    let mut total_arc_length = 0.0_f64;
    let mut min_clearance = f64::INFINITY;
    for seg in &segments {
        total_arc_length += seg.arc_length;
        if seg.min_clearance < min_clearance {
            min_clearance = seg.min_clearance;
        }
    }
    if !min_clearance.is_finite() {
        min_clearance = config.clearance_margin;
    }
    let digest_fnv1a64 = compute_report_digest(kind, side, &segments, &total_hits_by_kind);
    Ok(SlurAvoidanceReport {
        kind,
        side,
        segments,
        obstacle_hits_by_kind: total_hits_by_kind,
        diagnostics,
        total_arc_length: normalize_zero(total_arc_length),
        min_clearance: normalize_zero(min_clearance),
        digest_fnv1a64,
    })
}

fn merge_counts(target: &mut BTreeMap<String, usize>, source: BTreeMap<String, usize>) {
    for (key, value) in source {
        let entry = target.entry(key).or_insert(0);
        *entry += value;
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 || value.abs() < 1.0e-18 {
        0.0
    } else {
        value
    }
}

fn compute_report_digest(
    kind: CurveKind,
    side: PlacementSide,
    segments: &[SolvedCurveSegment],
    hits: &BTreeMap<String, usize>,
) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    fnv_mix_u8(&mut hash, kind.code());
    fnv_mix_u8(&mut hash, if side == PlacementSide::Above { 1 } else { 2 });
    fnv_mix_u64(&mut hash, segments.len() as u64);
    for seg in segments {
        fnv_mix_u16(&mut hash, seg.system_index);
        fnv_mix_u64(&mut hash, seg.collision_count as u64);
        fnv_mix_u64(&mut hash, seg.lift_iterations as u64);
        fnv_mix_f64(&mut hash, seg.arch_height);
        fnv_mix_f64(&mut hash, seg.min_clearance);
        fnv_mix_f64(&mut hash, seg.center_curve.p0.x);
        fnv_mix_f64(&mut hash, seg.center_curve.p0.y);
        fnv_mix_f64(&mut hash, seg.center_curve.p3.x);
        fnv_mix_f64(&mut hash, seg.center_curve.p3.y);
    }
    for (k, v) in hits {
        for b in k.as_bytes() {
            fnv_mix_u8(&mut hash, *b);
        }
        fnv_mix_u64(&mut hash, *v as u64);
    }
    hash
}

fn fnv_mix_u8(hash: &mut u64, byte: u8) {
    *hash ^= byte as u64;
    *hash = hash.wrapping_mul(0x0100_0000_01b3);
}

fn fnv_mix_u16(hash: &mut u64, value: u16) {
    for b in value.to_le_bytes() {
        fnv_mix_u8(hash, b);
    }
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        fnv_mix_u8(hash, b);
    }
}

fn fnv_mix_f64(hash: &mut u64, value: f64) {
    fnv_mix_u64(hash, normalize_zero(value).to_bits());
}

#[cfg(test)]
mod tests;
