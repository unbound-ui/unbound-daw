use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EPSILON: f64 = 1e-9;
const DEFAULT_STAFF_LINE_YS: [f64; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];
const DEFAULT_STAFF_LINE_BAND: f64 = 0.14;
const MIN_SHOULDER_RATIO: f64 = 0.05;
const MAX_SHOULDER_RATIO: f64 = 0.48;
const MIN_SAMPLE_COUNT: usize = 4;
const DEFAULT_OUTGOING_LIFT: f64 = 0.25;
const DEFAULT_INCOMING_LIFT: f64 = 0.25;
const DEFAULT_CONSECUTIVE_CLEARANCE: f64 = 0.36;
const INNER_CURVE_OBSTACLE_MARGIN: f64 = 0.28;
const INNER_CURVE_OBSTACLE_WEIGHT: f64 = 18.0;

#[derive(Debug, Clone, PartialEq)]
pub enum SlurTieSpecError {
    NonFiniteCoordinate {
        field: String,
    },
    InvalidBoundingBox {
        label: String,
    },
    ZeroOrNegativeSpan {
        span: f64,
    },
    InvalidSystemBreakRange {
        start_system: usize,
        end_system: usize,
    },
    MissingSystemGeometry {
        system_index: usize,
    },
    InvalidSystemWidth {
        system_index: usize,
    },
    EmptyChordTieGroup,
    MissingVoiceAssignment {
        note_id: String,
    },
    InvalidThicknessProfile {
        midpoint: f64,
        endpoint: f64,
    },
    InvalidShoulderRatio {
        ratio: f64,
    },
    InvalidSlopeLimit {
        max_slope: f64,
    },
    InvalidSampleCount {
        samples: usize,
    },
    InvalidVoiceCount {
        count: usize,
    },
    DuplicateCurveId {
        curve_id: String,
    },
    InvalidNestingReference {
        outer_id: String,
        inner_id: String,
    },
    InvalidStaffGeometry,
    SolverSearchSpaceEmpty,
    InvalidHorizontalClearance {
        clearance: f64,
    },
}

impl fmt::Display for SlurTieSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteCoordinate { field } => {
                write!(f, "坐标或数值参数包含非有限值：{}", field)
            }
            Self::InvalidBoundingBox { label } => {
                write!(f, "包围盒边界无效，最小坐标大于最大坐标：{}", label)
            }
            Self::ZeroOrNegativeSpan { span } => {
                write!(f, "弧线水平跨度必须大于零，当前跨度为 {:.4}", span)
            }
            Self::InvalidSystemBreakRange {
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "跨行断行谱行索引越界：起始谱行 {} 大于结束谱行 {}",
                    start_system, end_system
                )
            }
            Self::MissingSystemGeometry { system_index } => {
                write!(f, "缺少谱行 {} 的几何边界配置", system_index)
            }
            Self::InvalidSystemWidth { system_index } => {
                write!(
                    f,
                    "谱行 {} 的水平边界无效，右边界必须大于左边界",
                    system_index
                )
            }
            Self::EmptyChordTieGroup => {
                write!(f, "和弦延音线组不能为空")
            }
            Self::MissingVoiceAssignment { note_id } => {
                write!(f, "音符 {} 缺少有效的声部编号", note_id)
            }
            Self::InvalidThicknessProfile { midpoint, endpoint } => {
                write!(
                    f,
                    "轮廓厚度参数无效：中点厚度 {:.4} 必须大于端点厚度 {:.4} 且均为正数",
                    midpoint, endpoint
                )
            }
            Self::InvalidShoulderRatio { ratio } => {
                write!(
                    f,
                    "肩部偏移比例 {:.4} 超出允许范围，必须严格位于 0.05 与 0.48 之间",
                    ratio
                )
            }
            Self::InvalidSlopeLimit { max_slope } => {
                write!(f, "最大斜率限制必须为正有限数，当前值为 {:.4}", max_slope)
            }
            Self::InvalidSampleCount { samples } => {
                write!(f, "曲线采样点数必须至少为 4，当前值为 {}", samples)
            }
            Self::InvalidVoiceCount { count } => {
                write!(f, "声部数量必须大于零，当前值为 {}", count)
            }
            Self::DuplicateCurveId { curve_id } => {
                write!(f, "存在重复的连音线或延音线标识：{}", curve_id)
            }
            Self::InvalidNestingReference { outer_id, inner_id } => {
                write!(
                    f,
                    "嵌套连音线引用无效：外层弧线 {} 与内层弧线 {} 不满足嵌套包含关系",
                    outer_id, inner_id
                )
            }
            Self::InvalidStaffGeometry => {
                write!(f, "五线谱几何参数无效：五条谱线纵坐标必须有限且严格递增")
            }
            Self::SolverSearchSpaceEmpty => {
                write!(f, "碰撞避让求解器候选网格为空，无法求解曲线")
            }
            Self::InvalidHorizontalClearance { clearance } => {
                write!(
                    f,
                    "连续连音线端点水平错开间距必须为非负有限数，当前值为 {:.4}",
                    clearance
                )
            }
        }
    }
}

impl Error for SlurTieSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn validate(&self, field: &str) -> Result<(), SlurTieSpecError> {
        if !self.x.is_finite() || !self.y.is_finite() {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: field.to_string(),
            });
        }
        Ok(())
    }

    pub fn add(&self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }

    pub fn sub(&self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }

    pub fn scale(&self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }

    pub fn length(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn distance_to(&self, other: Self) -> f64 {
        self.sub(other).length()
    }

    pub fn lerp(&self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BoundingBox {
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn validate(&self, label: &str) -> Result<(), SlurTieSpecError> {
        if !self.min_x.is_finite()
            || !self.min_y.is_finite()
            || !self.max_x.is_finite()
            || !self.max_y.is_finite()
        {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: label.to_string(),
            });
        }
        if self.min_x > self.max_x || self.min_y > self.max_y {
            return Err(SlurTieSpecError::InvalidBoundingBox {
                label: label.to_string(),
            });
        }
        Ok(())
    }

    pub fn expand(&self, margin: f64) -> Self {
        Self {
            min_x: self.min_x - margin,
            min_y: self.min_y - margin,
            max_x: self.max_x + margin,
            max_y: self.max_y + margin,
        }
    }

    pub fn contains_point(&self, p: Point2D) -> bool {
        p.x >= self.min_x && p.x <= self.max_x && p.y >= self.min_y && p.y <= self.max_y
    }

    pub fn distance_to_point(&self, p: Point2D) -> f64 {
        let dx = if p.x < self.min_x {
            self.min_x - p.x
        } else if p.x > self.max_x {
            p.x - self.max_x
        } else {
            0.0
        };
        let dy = if p.y < self.min_y {
            self.min_y - p.y
        } else if p.y > self.max_y {
            p.y - self.max_y
        } else {
            0.0
        };
        (dx * dx + dy * dy).sqrt()
    }

    pub fn penetration_depth(&self, p: Point2D) -> f64 {
        if !self.contains_point(p) {
            return 0.0;
        }
        let left = p.x - self.min_x;
        let right = self.max_x - p.x;
        let bottom = p.y - self.min_y;
        let top = self.max_y - p.y;
        left.min(right).min(bottom).min(top)
    }

    pub fn intersects(&self, other: &Self) -> bool {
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
    pub fn evaluate(&self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = t * t;
        let t3 = t2 * t;
        Point2D {
            x: u3 * self.p0.x
                + 3.0 * u2 * t * self.p1.x
                + 3.0 * u * t2 * self.p2.x
                + t3 * self.p3.x,
            y: u3 * self.p0.y
                + 3.0 * u2 * t * self.p1.y
                + 3.0 * u * t2 * self.p2.y
                + t3 * self.p3.y,
        }
    }

    pub fn derivative(&self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let d0 = self.p1.sub(self.p0).scale(3.0 * u * u);
        let d1 = self.p2.sub(self.p1).scale(6.0 * u * t);
        let d2 = self.p3.sub(self.p2).scale(3.0 * t * t);
        d0.add(d1).add(d2)
    }

    pub fn tangent_slope(&self, t: f64) -> f64 {
        let d = self.derivative(t);
        if d.x.abs() <= EPSILON {
            if d.y >= 0.0 {
                f64::INFINITY
            } else {
                f64::NEG_INFINITY
            }
        } else {
            d.y / d.x
        }
    }

    pub fn unit_normal(&self, t: f64, direction: CurveDirection) -> Point2D {
        let d = self.derivative(t);
        let len = d.length();
        if len <= EPSILON {
            return Point2D::new(0.0, direction.sign());
        }
        let mut nx = -d.y / len;
        let mut ny = d.x / len;
        if ny * direction.sign() < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        Point2D::new(nx, ny)
    }

    pub fn sample_points(&self, sample_count: usize) -> Result<Vec<Point2D>, SlurTieSpecError> {
        if sample_count < MIN_SAMPLE_COUNT {
            return Err(SlurTieSpecError::InvalidSampleCount {
                samples: sample_count,
            });
        }
        let mut points = Vec::with_capacity(sample_count);
        let denom = (sample_count - 1) as f64;
        for idx in 0..sample_count {
            let t = idx as f64 / denom;
            points.push(self.evaluate(t));
        }
        Ok(points)
    }

    pub fn arc_length_approx(&self, sample_count: usize) -> Result<f64, SlurTieSpecError> {
        let pts = self.sample_points(sample_count)?;
        let mut total = 0.0;
        for pair in pts.windows(2) {
            total += pair[0].distance_to(pair[1]);
        }
        Ok(total)
    }

    pub fn bounding_box(&self, sample_count: usize) -> Result<BoundingBox, SlurTieSpecError> {
        let pts = self.sample_points(sample_count)?;
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for pt in pts {
            if pt.x < min_x {
                min_x = pt.x;
            }
            if pt.y < min_y {
                min_y = pt.y;
            }
            if pt.x > max_x {
                max_x = pt.x;
            }
            if pt.y > max_y {
                max_y = pt.y;
            }
        }
        Ok(BoundingBox::new(min_x, min_y, max_x, max_y))
    }

    pub fn chord_slope(&self) -> f64 {
        let dx = self.p3.x - self.p0.x;
        if dx.abs() <= EPSILON {
            0.0
        } else {
            (self.p3.y - self.p0.y) / dx
        }
    }

    pub fn max_arch_height(
        &self,
        direction: CurveDirection,
        sample_count: usize,
    ) -> Result<f64, SlurTieSpecError> {
        let pts = self.sample_points(sample_count)?;
        let denom = (sample_count - 1) as f64;
        let sign = direction.sign();
        let mut best = 0.0_f64;
        for (idx, pt) in pts.iter().enumerate() {
            let t = idx as f64 / denom;
            let chord_pt = self.p0.lerp(self.p3, t);
            let h = (pt.y - chord_pt.y) * sign;
            if h > best {
                best = h;
            }
        }
        Ok(best)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Slur,
    Tie,
    PhraseSlur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveDirection {
    Above,
    Below,
}

impl CurveDirection {
    pub fn sign(&self) -> f64 {
        match self {
            Self::Above => 1.0,
            Self::Below => -1.0,
        }
    }

    pub fn opposite(&self) -> Self {
        match self {
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    Stemless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicePlacement {
    SingleVoice,
    UpperVoice,
    LowerVoice,
    InnerVoice(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirectionRuleApplied {
    ExplicitOverride,
    CrossStaffMidpoint,
    PolyphonicUpperVoice,
    PolyphonicLowerVoice,
    MixedStemDirectionsAbove,
    UniformStemsOpposite,
    StemlessStaffPosition,
    ChordTieOuterSymmetry,
    ChordTieInnerCompromise,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteEndpoint {
    pub note_id: String,
    pub position: Point2D,
    pub stem_direction: StemDirection,
    pub voice_index: usize,
    pub staff_index: usize,
    pub system_index: usize,
    pub midi_pitch: i16,
    pub notehead_width: f64,
    pub notehead_height: f64,
}

impl NoteEndpoint {
    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        self.position.validate(&self.note_id)?;
        if self.voice_index == 0 {
            return Err(SlurTieSpecError::MissingVoiceAssignment {
                note_id: self.note_id.clone(),
            });
        }
        if !self.notehead_width.is_finite()
            || !self.notehead_height.is_finite()
            || self.notehead_width < 0.0
            || self.notehead_height < 0.0
        {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: format!("{}.notehead_size", self.note_id),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectionDecisionContext {
    pub kind: CurveKind,
    pub start: NoteEndpoint,
    pub end: NoteEndpoint,
    pub intermediate_stems: Vec<StemDirection>,
    pub voice_placement: VoicePlacement,
    pub explicit_override: Option<CurveDirection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectionDecisionResult {
    pub direction: CurveDirection,
    pub rule: DirectionRuleApplied,
    pub is_cross_staff: bool,
}

pub fn decide_curve_direction(
    ctx: &DirectionDecisionContext,
) -> Result<DirectionDecisionResult, SlurTieSpecError> {
    ctx.start.validate()?;
    ctx.end.validate()?;
    let is_cross_staff = ctx.start.staff_index != ctx.end.staff_index;

    if let Some(dir) = ctx.explicit_override {
        return Ok(DirectionDecisionResult {
            direction: dir,
            rule: DirectionRuleApplied::ExplicitOverride,
            is_cross_staff,
        });
    }

    match ctx.voice_placement {
        VoicePlacement::UpperVoice => {
            return Ok(DirectionDecisionResult {
                direction: CurveDirection::Above,
                rule: DirectionRuleApplied::PolyphonicUpperVoice,
                is_cross_staff,
            });
        }
        VoicePlacement::LowerVoice => {
            return Ok(DirectionDecisionResult {
                direction: CurveDirection::Below,
                rule: DirectionRuleApplied::PolyphonicLowerVoice,
                is_cross_staff,
            });
        }
        VoicePlacement::InnerVoice(0) => {
            return Err(SlurTieSpecError::InvalidVoiceCount { count: 0 });
        }
        VoicePlacement::SingleVoice | VoicePlacement::InnerVoice(_) => {}
    }

    if is_cross_staff {
        let dir = if ctx.start.staff_index < ctx.end.staff_index {
            CurveDirection::Above
        } else {
            CurveDirection::Below
        };
        return Ok(DirectionDecisionResult {
            direction: dir,
            rule: DirectionRuleApplied::CrossStaffMidpoint,
            is_cross_staff: true,
        });
    }

    let mut has_up = false;
    let mut has_down = false;
    let mut inspect_stem = |s: StemDirection| match s {
        StemDirection::Up => has_up = true,
        StemDirection::Down => has_down = true,
        StemDirection::Stemless => {}
    };
    inspect_stem(ctx.start.stem_direction);
    inspect_stem(ctx.end.stem_direction);
    for stem in &ctx.intermediate_stems {
        inspect_stem(*stem);
    }

    if has_up && has_down {
        return Ok(DirectionDecisionResult {
            direction: CurveDirection::Above,
            rule: DirectionRuleApplied::MixedStemDirectionsAbove,
            is_cross_staff: false,
        });
    }

    if has_up {
        return Ok(DirectionDecisionResult {
            direction: CurveDirection::Below,
            rule: DirectionRuleApplied::UniformStemsOpposite,
            is_cross_staff: false,
        });
    }

    if has_down {
        return Ok(DirectionDecisionResult {
            direction: CurveDirection::Above,
            rule: DirectionRuleApplied::UniformStemsOpposite,
            is_cross_staff: false,
        });
    }

    let avg_y = 0.5 * (ctx.start.position.y + ctx.end.position.y);
    let dir = if avg_y >= 2.0 {
        CurveDirection::Above
    } else {
        CurveDirection::Below
    };
    Ok(DirectionDecisionResult {
        direction: dir,
        rule: DirectionRuleApplied::StemlessStaffPosition,
        is_cross_staff: false,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordTiePair {
    pub tie_id: String,
    pub start: NoteEndpoint,
    pub end: NoteEndpoint,
}

pub fn assign_chord_tie_directions(
    pairs: &[ChordTiePair],
    chord_stem: StemDirection,
    voice_placement: VoicePlacement,
) -> Result<BTreeMap<String, DirectionDecisionResult>, SlurTieSpecError> {
    if pairs.is_empty() {
        return Err(SlurTieSpecError::EmptyChordTieGroup);
    }

    let mut seen_ids = BTreeSet::new();
    let mut ordered: Vec<&ChordTiePair> = Vec::with_capacity(pairs.len());
    for pair in pairs {
        if !seen_ids.insert(pair.tie_id.clone()) {
            return Err(SlurTieSpecError::DuplicateCurveId {
                curve_id: pair.tie_id.clone(),
            });
        }
        pair.start.validate()?;
        pair.end.validate()?;
        ordered.push(pair);
    }

    ordered.sort_by(|a, b| {
        a.start
            .midi_pitch
            .cmp(&b.start.midi_pitch)
            .then_with(|| a.tie_id.cmp(&b.tie_id))
    });

    let mut result = BTreeMap::new();
    let total = ordered.len();

    if total == 1 {
        let single = ordered[0];
        let ctx = DirectionDecisionContext {
            kind: CurveKind::Tie,
            start: single.start.clone(),
            end: single.end.clone(),
            intermediate_stems: Vec::new(),
            voice_placement,
            explicit_override: None,
        };
        result.insert(single.tie_id.clone(), decide_curve_direction(&ctx)?);
        return Ok(result);
    }

    let mid_index = total / 2;
    let is_odd = total % 2 == 1;

    for (idx, pair) in ordered.iter().enumerate() {
        let is_cross_staff = pair.start.staff_index != pair.end.staff_index;
        let decision = if is_odd && idx == mid_index {
            let dir = match voice_placement {
                VoicePlacement::UpperVoice => CurveDirection::Above,
                VoicePlacement::LowerVoice => CurveDirection::Below,
                VoicePlacement::SingleVoice | VoicePlacement::InnerVoice(_) => match chord_stem {
                    StemDirection::Up => CurveDirection::Below,
                    StemDirection::Down => CurveDirection::Above,
                    StemDirection::Stemless => {
                        if pair.start.position.y >= 2.0 {
                            CurveDirection::Above
                        } else {
                            CurveDirection::Below
                        }
                    }
                },
            };
            DirectionDecisionResult {
                direction: dir,
                rule: DirectionRuleApplied::ChordTieInnerCompromise,
                is_cross_staff,
            }
        } else if idx < mid_index {
            DirectionDecisionResult {
                direction: CurveDirection::Below,
                rule: DirectionRuleApplied::ChordTieOuterSymmetry,
                is_cross_staff,
            }
        } else {
            DirectionDecisionResult {
                direction: CurveDirection::Above,
                rule: DirectionRuleApplied::ChordTieOuterSymmetry,
                is_cross_staff,
            }
        };
        result.insert(pair.tie_id.clone(), decision);
    }

    Ok(result)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThicknessProfile {
    pub midpoint_thickness: f64,
    pub endpoint_tip_thickness: f64,
    pub shoulder_ratio: f64,
    pub max_slope: f64,
    pub min_arch_height: f64,
    pub max_arch_height: f64,
    pub height_per_span_ratio: f64,
}

impl ThicknessProfile {
    pub fn for_kind(kind: CurveKind) -> Self {
        match kind {
            CurveKind::Slur => Self {
                midpoint_thickness: 0.24,
                endpoint_tip_thickness: 0.06,
                shoulder_ratio: 0.22,
                max_slope: 0.55,
                min_arch_height: 0.70,
                max_arch_height: 3.10,
                height_per_span_ratio: 0.14,
            },
            CurveKind::Tie => Self {
                midpoint_thickness: 0.20,
                endpoint_tip_thickness: 0.05,
                shoulder_ratio: 0.25,
                max_slope: 0.30,
                min_arch_height: 0.45,
                max_arch_height: 1.45,
                height_per_span_ratio: 0.11,
            },
            CurveKind::PhraseSlur => Self {
                midpoint_thickness: 0.28,
                endpoint_tip_thickness: 0.06,
                shoulder_ratio: 0.20,
                max_slope: 0.45,
                min_arch_height: 1.15,
                max_arch_height: 4.20,
                height_per_span_ratio: 0.16,
            },
        }
    }

    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        if !self.midpoint_thickness.is_finite()
            || !self.endpoint_tip_thickness.is_finite()
            || self.midpoint_thickness <= 0.0
            || self.endpoint_tip_thickness <= 0.0
            || self.midpoint_thickness <= self.endpoint_tip_thickness
        {
            return Err(SlurTieSpecError::InvalidThicknessProfile {
                midpoint: self.midpoint_thickness,
                endpoint: self.endpoint_tip_thickness,
            });
        }
        if !self.shoulder_ratio.is_finite()
            || self.shoulder_ratio <= MIN_SHOULDER_RATIO
            || self.shoulder_ratio >= MAX_SHOULDER_RATIO
        {
            return Err(SlurTieSpecError::InvalidShoulderRatio {
                ratio: self.shoulder_ratio,
            });
        }
        if !self.max_slope.is_finite() || self.max_slope <= 0.0 {
            return Err(SlurTieSpecError::InvalidSlopeLimit {
                max_slope: self.max_slope,
            });
        }
        if !self.min_arch_height.is_finite()
            || !self.max_arch_height.is_finite()
            || !self.height_per_span_ratio.is_finite()
            || self.min_arch_height <= 0.0
            || self.max_arch_height < self.min_arch_height
            || self.height_per_span_ratio < 0.0
        {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: "arch_height_profile".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourShapeAdjustments {
    pub start_y_offset: f64,
    pub end_y_offset: f64,
    pub extra_arch_height: f64,
    pub asymmetry_shift: f64,
}

impl Default for ContourShapeAdjustments {
    fn default() -> Self {
        Self {
            start_y_offset: 0.0,
            end_y_offset: 0.0,
            extra_arch_height: 0.0,
            asymmetry_shift: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBezierContour {
    pub centerline: CubicBezier,
    pub outer_curve: CubicBezier,
    pub inner_curve: CubicBezier,
    pub direction: CurveDirection,
    pub span: f64,
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub slope_was_clamped: bool,
    pub arch_height: f64,
    pub midpoint_thickness: f64,
    pub endpoint_tip_thickness: f64,
}

impl DualBezierContour {
    pub fn thickness_at(&self, t: f64) -> f64 {
        self.outer_curve
            .evaluate(t)
            .distance_to(self.inner_curve.evaluate(t))
    }
}

pub fn build_dual_bezier_contour(
    start: Point2D,
    end: Point2D,
    direction: CurveDirection,
    profile: &ThicknessProfile,
    adjustments: ContourShapeAdjustments,
) -> Result<DualBezierContour, SlurTieSpecError> {
    start.validate("contour.start")?;
    end.validate("contour.end")?;
    profile.validate()?;
    if !adjustments.start_y_offset.is_finite()
        || !adjustments.end_y_offset.is_finite()
        || !adjustments.extra_arch_height.is_finite()
        || !adjustments.asymmetry_shift.is_finite()
    {
        return Err(SlurTieSpecError::NonFiniteCoordinate {
            field: "contour.adjustments".to_string(),
        });
    }

    let span = end.x - start.x;
    if span <= EPSILON {
        return Err(SlurTieSpecError::ZeroOrNegativeSpan { span });
    }

    let sign = direction.sign();
    let p0 = Point2D::new(start.x, start.y + adjustments.start_y_offset * sign);
    let p3 = Point2D::new(end.x, end.y + adjustments.end_y_offset * sign);

    let raw_slope = (p3.y - p0.y) / span;
    let clamped_slope = raw_slope.clamp(-profile.max_slope, profile.max_slope);
    let slope_was_clamped = (raw_slope - clamped_slope).abs() > EPSILON;

    let base_arch = (profile.min_arch_height + span * profile.height_per_span_ratio)
        .clamp(profile.min_arch_height, profile.max_arch_height);
    let arch_height = (base_arch + adjustments.extra_arch_height).max(0.25);

    let shoulder_dx = span * profile.shoulder_ratio;
    let mid_y = 0.5 * (p0.y + p3.y);
    let half_clamped_dy = clamped_slope * (0.5 * span - shoulder_dx);

    let control_arch = arch_height * (4.0 / 3.0);
    let left_lift = (control_arch + adjustments.asymmetry_shift).max(0.15);
    let right_lift = (control_arch - adjustments.asymmetry_shift).max(0.15);

    let p1 = Point2D::new(
        p0.x + shoulder_dx,
        mid_y - half_clamped_dy + left_lift * sign,
    );
    let p2 = Point2D::new(
        p3.x - shoulder_dx,
        mid_y + half_clamped_dy + right_lift * sign,
    );

    let centerline = CubicBezier { p0, p1, p2, p3 };

    let half_tip = 0.5 * profile.endpoint_tip_thickness;
    let ctrl_half_thickness =
        (4.0 * profile.midpoint_thickness - profile.endpoint_tip_thickness) / 6.0;

    let outer_curve = CubicBezier {
        p0: Point2D::new(p0.x, p0.y + half_tip * sign),
        p1: Point2D::new(p1.x, p1.y + ctrl_half_thickness * sign),
        p2: Point2D::new(p2.x, p2.y + ctrl_half_thickness * sign),
        p3: Point2D::new(p3.x, p3.y + half_tip * sign),
    };

    let inner_curve = CubicBezier {
        p0: Point2D::new(p0.x, p0.y - half_tip * sign),
        p1: Point2D::new(p1.x, p1.y - ctrl_half_thickness * sign),
        p2: Point2D::new(p2.x, p2.y - ctrl_half_thickness * sign),
        p3: Point2D::new(p3.x, p3.y - half_tip * sign),
    };

    Ok(DualBezierContour {
        centerline,
        outer_curve,
        inner_curve,
        direction,
        span,
        raw_slope,
        clamped_slope,
        slope_was_clamped,
        arch_height,
        midpoint_thickness: profile.midpoint_thickness,
        endpoint_tip_thickness: profile.endpoint_tip_thickness,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemGeometry {
    pub system_index: usize,
    pub content_start_x: f64,
    pub right_margin_x: f64,
    pub staff_y_offset: f64,
}

impl SystemGeometry {
    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        if !self.content_start_x.is_finite()
            || !self.right_margin_x.is_finite()
            || !self.staff_y_offset.is_finite()
        {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: format!("system_{}", self.system_index),
            });
        }
        if self.right_margin_x <= self.content_start_x + EPSILON {
            return Err(SlurTieSpecError::InvalidSystemWidth {
                system_index: self.system_index,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitSegmentRole {
    Complete,
    SystemEndOutgoing,
    SystemMiddleContinuation,
    SystemStartIncoming,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitCurveSegment {
    pub segment_index: usize,
    pub system_index: usize,
    pub role: SplitSegmentRole,
    pub start_point: Point2D,
    pub end_point: Point2D,
    pub contour: DualBezierContour,
}

pub fn split_curve_across_systems(
    start: &NoteEndpoint,
    end: &NoteEndpoint,
    direction: CurveDirection,
    profile: &ThicknessProfile,
    systems: &BTreeMap<usize, SystemGeometry>,
) -> Result<Vec<SplitCurveSegment>, SlurTieSpecError> {
    start.validate()?;
    end.validate()?;
    profile.validate()?;

    if start.system_index > end.system_index {
        return Err(SlurTieSpecError::InvalidSystemBreakRange {
            start_system: start.system_index,
            end_system: end.system_index,
        });
    }

    if start.system_index == end.system_index {
        let contour = build_dual_bezier_contour(
            start.position,
            end.position,
            direction,
            profile,
            ContourShapeAdjustments::default(),
        )?;
        return Ok(vec![SplitCurveSegment {
            segment_index: 0,
            system_index: start.system_index,
            role: SplitSegmentRole::Complete,
            start_point: start.position,
            end_point: end.position,
            contour,
        }]);
    }

    let mut segments = Vec::new();
    let sign = direction.sign();
    let mut seg_idx = 0usize;

    for sys_idx in start.system_index..=end.system_index {
        let sys = systems
            .get(&sys_idx)
            .ok_or(SlurTieSpecError::MissingSystemGeometry {
                system_index: sys_idx,
            })?;
        sys.validate()?;

        let (role, p0, p3) = if sys_idx == start.system_index {
            let outgoing_end = Point2D::new(
                sys.right_margin_x,
                start.position.y + DEFAULT_OUTGOING_LIFT * sign,
            );
            (
                SplitSegmentRole::SystemEndOutgoing,
                start.position,
                outgoing_end,
            )
        } else if sys_idx == end.system_index {
            let incoming_start = Point2D::new(
                sys.content_start_x,
                end.position.y + DEFAULT_INCOMING_LIFT * sign,
            );
            (
                SplitSegmentRole::SystemStartIncoming,
                incoming_start,
                end.position,
            )
        } else {
            let mid_y = 0.5 * (start.position.y + end.position.y) + sys.staff_y_offset;
            (
                SplitSegmentRole::SystemMiddleContinuation,
                Point2D::new(sys.content_start_x, mid_y),
                Point2D::new(sys.right_margin_x, mid_y),
            )
        };

        let contour = build_dual_bezier_contour(
            p0,
            p3,
            direction,
            profile,
            ContourShapeAdjustments::default(),
        )?;
        segments.push(SplitCurveSegment {
            segment_index: seg_idx,
            system_index: sys_idx,
            role,
            start_point: p0,
            end_point: p3,
            contour,
        });
        seg_idx += 1;
    }

    Ok(segments)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Beam,
    Accidental,
    Articulation,
    LedgerLine,
    InnerCurve,
    Custom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub id: String,
    pub kind: ObstacleKind,
    pub bounds: BoundingBox,
    pub clearance_margin: f64,
    pub penalty_weight: f64,
}

impl ObstacleBox {
    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        self.bounds.validate(&self.id)?;
        if !self.clearance_margin.is_finite()
            || self.clearance_margin < 0.0
            || !self.penalty_weight.is_finite()
            || self.penalty_weight < 0.0
        {
            return Err(SlurTieSpecError::NonFiniteCoordinate {
                field: format!("{}.obstacle_params", self.id),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffGeometrySpec {
    pub staff_line_ys: [f64; 5],
    pub staff_line_clearance_band: f64,
}

impl Default for StaffGeometrySpec {
    fn default() -> Self {
        Self {
            staff_line_ys: DEFAULT_STAFF_LINE_YS,
            staff_line_clearance_band: DEFAULT_STAFF_LINE_BAND,
        }
    }
}

impl StaffGeometrySpec {
    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        if !self.staff_line_clearance_band.is_finite() || self.staff_line_clearance_band < 0.0 {
            return Err(SlurTieSpecError::InvalidStaffGeometry);
        }
        for idx in 0..5 {
            if !self.staff_line_ys[idx].is_finite() {
                return Err(SlurTieSpecError::InvalidStaffGeometry);
            }
            if idx > 0 && self.staff_line_ys[idx] <= self.staff_line_ys[idx - 1] {
                return Err(SlurTieSpecError::InvalidStaffGeometry);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenaltyWeights {
    pub collision_penetration_weight: f64,
    pub clearance_deficit_weight: f64,
    pub slope_excess_weight: f64,
    pub arch_overheight_weight: f64,
    pub endpoint_drift_weight: f64,
    pub staff_line_sticking_weight: f64,
}

impl Default for PenaltyWeights {
    fn default() -> Self {
        Self {
            collision_penetration_weight: 60.0,
            clearance_deficit_weight: 18.0,
            slope_excess_weight: 12.0,
            arch_overheight_weight: 4.0,
            endpoint_drift_weight: 5.0,
            staff_line_sticking_weight: 6.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverGridConfig {
    pub sample_count: usize,
    pub endpoint_y_offsets: Vec<f64>,
    pub arch_height_deltas: Vec<f64>,
    pub asymmetry_shifts: Vec<f64>,
}

impl Default for SolverGridConfig {
    fn default() -> Self {
        Self {
            sample_count: 24,
            endpoint_y_offsets: vec![0.0, 0.35, 0.75, 1.25, 1.85],
            arch_height_deltas: vec![0.0, 0.40, 0.85, 1.40, 2.00],
            asymmetry_shifts: vec![-0.45, 0.0, 0.45],
        }
    }
}

impl SolverGridConfig {
    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        if self.sample_count < MIN_SAMPLE_COUNT {
            return Err(SlurTieSpecError::InvalidSampleCount {
                samples: self.sample_count,
            });
        }
        if self.endpoint_y_offsets.is_empty()
            || self.arch_height_deltas.is_empty()
            || self.asymmetry_shifts.is_empty()
        {
            return Err(SlurTieSpecError::SolverSearchSpaceEmpty);
        }
        for v in self
            .endpoint_y_offsets
            .iter()
            .chain(self.arch_height_deltas.iter())
            .chain(self.asymmetry_shifts.iter())
        {
            if !v.is_finite() {
                return Err(SlurTieSpecError::NonFiniteCoordinate {
                    field: "solver_grid".to_string(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionHit {
    pub obstacle_id: String,
    pub obstacle_kind: ObstacleKind,
    pub worst_t: f64,
    pub penetration_depth: f64,
    pub clearance_deficit: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CostBreakdown {
    pub collision_penalty: f64,
    pub clearance_penalty: f64,
    pub slope_penalty: f64,
    pub overheight_penalty: f64,
    pub endpoint_drift_penalty: f64,
    pub staff_line_penalty: f64,
    pub total_cost: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionAuditReport {
    pub before_hits: Vec<CollisionHit>,
    pub after_hits: Vec<CollisionHit>,
    pub before_cost: CostBreakdown,
    pub after_cost: CostBreakdown,
    pub candidates_evaluated: usize,
    pub selected_adjustments: ContourShapeAdjustments,
    pub collision_resolved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolvedCurveResult {
    pub contour: DualBezierContour,
    pub audit: CollisionAuditReport,
}

pub fn evaluate_contour_collisions(
    contour: &DualBezierContour,
    obstacles: &[ObstacleBox],
    staff: &StaffGeometrySpec,
    profile: &ThicknessProfile,
    weights: &PenaltyWeights,
    adjustments: ContourShapeAdjustments,
    sample_count: usize,
) -> Result<(Vec<CollisionHit>, CostBreakdown), SlurTieSpecError> {
    staff.validate()?;
    profile.validate()?;
    if sample_count < MIN_SAMPLE_COUNT {
        return Err(SlurTieSpecError::InvalidSampleCount {
            samples: sample_count,
        });
    }
    for obs in obstacles {
        obs.validate()?;
    }

    let outer_pts = contour.outer_curve.sample_points(sample_count)?;
    let inner_pts = contour.inner_curve.sample_points(sample_count)?;
    let center_pts = contour.centerline.sample_points(sample_count)?;
    let denom = (sample_count - 1) as f64;

    let mut hits = Vec::new();
    let mut collision_penalty = 0.0;
    let mut clearance_penalty = 0.0;

    for obs in obstacles {
        let mut worst_pen = 0.0_f64;
        let mut worst_deficit = 0.0_f64;
        let mut worst_t = 0.0_f64;

        for idx in 0..sample_count {
            let t = idx as f64 / denom;
            let sample_set = [outer_pts[idx], center_pts[idx], inner_pts[idx]];
            for pt in sample_set {
                let pen = obs.bounds.penetration_depth(pt);
                let dist = obs.bounds.distance_to_point(pt);
                let deficit = if pen > 0.0 {
                    obs.clearance_margin
                } else {
                    (obs.clearance_margin - dist).max(0.0)
                };
                if pen > worst_pen || (pen == worst_pen && deficit > worst_deficit) {
                    worst_pen = pen;
                    worst_deficit = deficit;
                    worst_t = t;
                }
            }
        }

        if worst_pen > EPSILON || worst_deficit > EPSILON {
            collision_penalty +=
                worst_pen * obs.penalty_weight * weights.collision_penetration_weight;
            clearance_penalty +=
                worst_deficit * obs.penalty_weight * weights.clearance_deficit_weight;
            hits.push(CollisionHit {
                obstacle_id: obs.id.clone(),
                obstacle_kind: obs.kind,
                worst_t,
                penetration_depth: worst_pen,
                clearance_deficit: worst_deficit,
            });
        }
    }

    let slope_excess = (contour.raw_slope.abs() - profile.max_slope).max(0.0);
    let slope_penalty = slope_excess * slope_excess * weights.slope_excess_weight;

    let natural_arch = (profile.min_arch_height + contour.span * profile.height_per_span_ratio)
        .clamp(profile.min_arch_height, profile.max_arch_height);
    let overheight = (contour.arch_height - natural_arch).max(0.0);
    let overheight_penalty = overheight * overheight * weights.arch_overheight_weight;

    let endpoint_drift_penalty = (adjustments.start_y_offset.abs()
        + adjustments.end_y_offset.abs()
        + 0.5 * adjustments.asymmetry_shift.abs())
        * weights.endpoint_drift_weight;

    let mut staff_line_penalty = 0.0;
    if staff.staff_line_clearance_band > EPSILON {
        let apex = contour.centerline.evaluate(0.5);
        let check_points = [contour.centerline.p0, apex, contour.centerline.p3];
        for pt in check_points {
            for &line_y in &staff.staff_line_ys {
                let d = (pt.y - line_y).abs();
                if d < staff.staff_line_clearance_band {
                    let ratio = 1.0 - d / staff.staff_line_clearance_band;
                    staff_line_penalty += ratio * weights.staff_line_sticking_weight;
                }
            }
        }
    }

    let total_cost = collision_penalty
        + clearance_penalty
        + slope_penalty
        + overheight_penalty
        + endpoint_drift_penalty
        + staff_line_penalty;

    Ok((
        hits,
        CostBreakdown {
            collision_penalty,
            clearance_penalty,
            slope_penalty,
            overheight_penalty,
            endpoint_drift_penalty,
            staff_line_penalty,
            total_cost,
        },
    ))
}

pub fn solve_collision_avoidance(
    start: Point2D,
    end: Point2D,
    direction: CurveDirection,
    profile: &ThicknessProfile,
    obstacles: &[ObstacleBox],
    staff: &StaffGeometrySpec,
    weights: &PenaltyWeights,
    grid: &SolverGridConfig,
) -> Result<SolvedCurveResult, SlurTieSpecError> {
    grid.validate()?;
    staff.validate()?;
    profile.validate()?;
    for obs in obstacles {
        obs.validate()?;
    }

    let baseline_adj = ContourShapeAdjustments::default();
    let baseline_contour = build_dual_bezier_contour(start, end, direction, profile, baseline_adj)?;
    let (before_hits, before_cost) = evaluate_contour_collisions(
        &baseline_contour,
        obstacles,
        staff,
        profile,
        weights,
        baseline_adj,
        grid.sample_count,
    )?;

    let mut best_contour = baseline_contour;
    let mut best_hits = before_hits.clone();
    let mut best_cost = before_cost;
    let mut best_adj = baseline_adj;
    let mut candidates_evaluated = 0usize;

    for &start_y_offset in &grid.endpoint_y_offsets {
        for &end_y_offset in &grid.endpoint_y_offsets {
            for &extra_arch_height in &grid.arch_height_deltas {
                for &asymmetry_shift in &grid.asymmetry_shifts {
                    let adj = ContourShapeAdjustments {
                        start_y_offset,
                        end_y_offset,
                        extra_arch_height,
                        asymmetry_shift,
                    };
                    let contour = build_dual_bezier_contour(start, end, direction, profile, adj)?;
                    let (hits, cost) = evaluate_contour_collisions(
                        &contour,
                        obstacles,
                        staff,
                        profile,
                        weights,
                        adj,
                        grid.sample_count,
                    )?;
                    candidates_evaluated += 1;

                    let better = if (cost.total_cost - best_cost.total_cost).abs() > EPSILON {
                        cost.total_cost < best_cost.total_cost
                    } else if (cost.collision_penalty - best_cost.collision_penalty).abs() > EPSILON
                    {
                        cost.collision_penalty < best_cost.collision_penalty
                    } else if (cost.endpoint_drift_penalty - best_cost.endpoint_drift_penalty).abs()
                        > EPSILON
                    {
                        cost.endpoint_drift_penalty < best_cost.endpoint_drift_penalty
                    } else {
                        adj.extra_arch_height.abs() < best_adj.extra_arch_height.abs()
                    };

                    if better {
                        best_contour = contour;
                        best_hits = hits;
                        best_cost = cost;
                        best_adj = adj;
                    }
                }
            }
        }
    }

    let collision_resolved = best_hits.iter().all(|h| h.penetration_depth <= EPSILON);
    let audit = CollisionAuditReport {
        before_hits,
        after_hits: best_hits,
        before_cost,
        after_cost: best_cost,
        candidates_evaluated,
        selected_adjustments: best_adj,
        collision_resolved,
    };

    Ok(SolvedCurveResult {
        contour: best_contour,
        audit,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct NestedCurveRequest {
    pub curve_id: String,
    pub parent_curve_id: Option<String>,
    pub kind: CurveKind,
    pub start: Point2D,
    pub end: Point2D,
    pub direction: CurveDirection,
    pub obstacles: Vec<ObstacleBox>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NestedHierarchyResult {
    pub solved_curves: BTreeMap<String, SolvedCurveResult>,
    pub evaluation_order: Vec<String>,
    pub injected_inner_obstacle_counts: BTreeMap<String, usize>,
}

pub fn solve_nested_slur_hierarchy(
    requests: &[NestedCurveRequest],
    staff: &StaffGeometrySpec,
    weights: &PenaltyWeights,
    grid: &SolverGridConfig,
) -> Result<NestedHierarchyResult, SlurTieSpecError> {
    staff.validate()?;
    grid.validate()?;

    let mut by_id: BTreeMap<String, &NestedCurveRequest> = BTreeMap::new();
    for req in requests {
        if by_id.contains_key(&req.curve_id) {
            return Err(SlurTieSpecError::DuplicateCurveId {
                curve_id: req.curve_id.clone(),
            });
        }
        req.start.validate(&req.curve_id)?;
        req.end.validate(&req.curve_id)?;
        if req.end.x - req.start.x <= EPSILON {
            return Err(SlurTieSpecError::ZeroOrNegativeSpan {
                span: req.end.x - req.start.x,
            });
        }
        by_id.insert(req.curve_id.clone(), req);
    }

    let mut children_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    for req in requests {
        in_degree.entry(req.curve_id.clone()).or_insert(0);
    }

    for req in requests {
        if let Some(parent_id) = &req.parent_curve_id {
            if parent_id == &req.curve_id {
                return Err(SlurTieSpecError::InvalidNestingReference {
                    outer_id: parent_id.clone(),
                    inner_id: req.curve_id.clone(),
                });
            }
            let parent =
                by_id
                    .get(parent_id)
                    .ok_or_else(|| SlurTieSpecError::InvalidNestingReference {
                        outer_id: parent_id.clone(),
                        inner_id: req.curve_id.clone(),
                    })?;
            if parent.start.x > req.start.x + EPSILON || parent.end.x < req.end.x - EPSILON {
                return Err(SlurTieSpecError::InvalidNestingReference {
                    outer_id: parent_id.clone(),
                    inner_id: req.curve_id.clone(),
                });
            }
            children_map
                .entry(parent_id.clone())
                .or_default()
                .push(req.curve_id.clone());
            if let Some(deg) = in_degree.get_mut(parent_id) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<String> = BTreeSet::new();
    for (id, &deg) in &in_degree {
        if deg == 0 {
            ready.insert(id.clone());
        }
    }

    let mut evaluation_order = Vec::with_capacity(requests.len());
    while let Some(next_id) = ready.pop_first() {
        evaluation_order.push(next_id.clone());
        if let Some(req) = by_id.get(&next_id) {
            if let Some(parent_id) = &req.parent_curve_id {
                if let Some(deg) = in_degree.get_mut(parent_id) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(parent_id.clone());
                    }
                }
            }
        }
    }

    if evaluation_order.len() != requests.len() {
        let first_remaining = match by_id.keys().find(|k| !evaluation_order.contains(k)) {
            Some(k) => k.clone(),
            None => String::new(),
        };
        return Err(SlurTieSpecError::InvalidNestingReference {
            outer_id: first_remaining.clone(),
            inner_id: first_remaining,
        });
    }

    let mut solved_curves: BTreeMap<String, SolvedCurveResult> = BTreeMap::new();
    let mut injected_inner_obstacle_counts: BTreeMap<String, usize> = BTreeMap::new();

    for curve_id in &evaluation_order {
        let req = match by_id.get(curve_id) {
            Some(r) => *r,
            None => continue,
        };
        let mut combined_obstacles = req.obstacles.clone();
        let mut injected_count = 0usize;

        if let Some(child_ids) = children_map.get(curve_id) {
            for child_id in child_ids {
                if let Some(child_solved) = solved_curves.get(child_id) {
                    let samples = child_solved.contour.outer_curve.sample_points(9)?;
                    for (seg_idx, pair) in samples.windows(2).enumerate() {
                        let min_x = pair[0].x.min(pair[1].x);
                        let max_x = pair[0].x.max(pair[1].x);
                        let min_y = pair[0].y.min(pair[1].y);
                        let max_y = pair[0].y.max(pair[1].y);
                        combined_obstacles.push(ObstacleBox {
                            id: format!("inner_{}_{}", child_id, seg_idx),
                            kind: ObstacleKind::InnerCurve,
                            bounds: BoundingBox::new(min_x, min_y, max_x, max_y),
                            clearance_margin: INNER_CURVE_OBSTACLE_MARGIN,
                            penalty_weight: INNER_CURVE_OBSTACLE_WEIGHT,
                        });
                        injected_count += 1;
                    }
                }
            }
        }

        let profile = ThicknessProfile::for_kind(req.kind);
        let solved = solve_collision_avoidance(
            req.start,
            req.end,
            req.direction,
            &profile,
            &combined_obstacles,
            staff,
            weights,
            grid,
        )?;
        solved_curves.insert(curve_id.clone(), solved);
        injected_inner_obstacle_counts.insert(curve_id.clone(), injected_count);
    }

    Ok(NestedHierarchyResult {
        solved_curves,
        evaluation_order,
        injected_inner_obstacle_counts,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsecutiveSlurSpan {
    pub slur_id: String,
    pub start_note_id: String,
    pub end_note_id: String,
    pub start_point: Point2D,
    pub end_point: Point2D,
    pub direction: CurveDirection,
    pub staff_index: usize,
    pub system_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsecutiveClearanceReport {
    pub adjusted_spans: Vec<ConsecutiveSlurSpan>,
    pub junction_gaps: BTreeMap<String, f64>,
}

pub fn default_consecutive_horizontal_clearance() -> f64 {
    DEFAULT_CONSECUTIVE_CLEARANCE
}

pub fn resolve_consecutive_slur_endpoints(
    spans: &[ConsecutiveSlurSpan],
    horizontal_clearance: f64,
) -> Result<ConsecutiveClearanceReport, SlurTieSpecError> {
    if !horizontal_clearance.is_finite() || horizontal_clearance < 0.0 {
        return Err(SlurTieSpecError::InvalidHorizontalClearance {
            clearance: horizontal_clearance,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut adjusted = Vec::with_capacity(spans.len());
    for span in spans {
        if !seen_ids.insert(span.slur_id.clone()) {
            return Err(SlurTieSpecError::DuplicateCurveId {
                curve_id: span.slur_id.clone(),
            });
        }
        span.start_point.validate(&span.slur_id)?;
        span.end_point.validate(&span.slur_id)?;
        let width = span.end_point.x - span.start_point.x;
        if width <= EPSILON {
            return Err(SlurTieSpecError::ZeroOrNegativeSpan { span: width });
        }
        adjusted.push(span.clone());
    }

    let mut junction_gaps = BTreeMap::new();
    let half_gap = 0.5 * horizontal_clearance;

    for idx in 1..adjusted.len() {
        let same_junction = adjusted[idx - 1].end_note_id == adjusted[idx].start_note_id
            && adjusted[idx - 1].direction == adjusted[idx].direction
            && adjusted[idx - 1].staff_index == adjusted[idx].staff_index
            && adjusted[idx - 1].system_index == adjusted[idx].system_index;

        if same_junction {
            let current_gap = adjusted[idx].start_point.x - adjusted[idx - 1].end_point.x;
            if current_gap < horizontal_clearance {
                let needed = horizontal_clearance - current_gap;
                let shift = 0.5 * needed.max(0.0).min(half_gap * 2.0);
                adjusted[idx - 1].end_point.x -= shift;
                adjusted[idx].start_point.x += shift;

                let prev_span = adjusted[idx - 1].end_point.x - adjusted[idx - 1].start_point.x;
                if prev_span <= EPSILON {
                    return Err(SlurTieSpecError::ZeroOrNegativeSpan { span: prev_span });
                }
                let next_span = adjusted[idx].end_point.x - adjusted[idx].start_point.x;
                if next_span <= EPSILON {
                    return Err(SlurTieSpecError::ZeroOrNegativeSpan { span: next_span });
                }
            }
            let final_gap = adjusted[idx].start_point.x - adjusted[idx - 1].end_point.x;
            junction_gaps.insert(adjusted[idx].start_note_id.clone(), final_gap);
        }
    }

    Ok(ConsecutiveClearanceReport {
        adjusted_spans: adjusted,
        junction_gaps,
    })
}

#[cfg(test)]
mod tests;
