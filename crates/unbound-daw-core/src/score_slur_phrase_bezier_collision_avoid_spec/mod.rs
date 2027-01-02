use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_HEAD_CLEARANCE_SP: f64 = 0.35;
const DEFAULT_MIN_DOT_CLEARANCE_SP: f64 = 0.25;
const DEFAULT_BASE_HEIGHT_SP: f64 = 0.45;
const DEFAULT_SPAN_HEIGHT_SLOPE: f64 = 0.08;
const DEFAULT_MIN_HEIGHT_SP: f64 = 0.55;
const DEFAULT_MAX_HEIGHT_SP: f64 = 1.80;
const DEFAULT_PHRASE_EXTRA_HEIGHT_SP: f64 = 0.35;
const DEFAULT_NESTING_STEP_HEIGHT_SP: f64 = 0.28;
const DEFAULT_LIFT_STEP_SP: f64 = 0.35;
const DEFAULT_MAX_LIFT_ITERATIONS: usize = 3;
const DEFAULT_SYSTEM_BREAK_RIGHT_OVERHANG_SP: f64 = 0.60;
const DEFAULT_SYSTEM_BREAK_LEFT_LEAD_IN_SP: f64 = 0.50;
const DEFAULT_ENDPOINT_THICKNESS_SP: f64 = 0.08;
const DEFAULT_MIDPOINT_THICKNESS_SP: f64 = 0.22;
const DEFAULT_SAMPLE_SEGMENTS: usize = 16;
const DEFAULT_COLLISION_PADDING_SP: f64 = 0.04;
const CONTROL_HANDLE_RATIO_FIRST: f64 = 0.25;
const CONTROL_HANDLE_RATIO_SECOND: f64 = 0.75;
const BEZIER_APEX_FACTOR: f64 = 4.0 / 3.0;
const EPSILON_SP: f64 = 1e-6;
const NORMAL_DEGENERATE_LEN: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSp {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl PointSp {
    pub fn new(x_sp: f64, y_sp: f64) -> Self {
        Self { x_sp, y_sp }
    }

    pub fn is_finite(self) -> bool {
        self.x_sp.is_finite() && self.y_sp.is_finite()
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x_sp: self.x_sp + (other.x_sp - self.x_sp) * t,
            y_sp: self.y_sp + (other.y_sp - self.y_sp) * t,
        }
    }

    pub fn distance(self, other: Self) -> f64 {
        let dx = other.x_sp - self.x_sp;
        let dy = other.y_sp - self.y_sp;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl RectSp {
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
            && self.min_x_sp <= self.max_x_sp
            && self.min_y_sp <= self.max_y_sp
    }

    pub fn width(self) -> f64 {
        (self.max_x_sp - self.min_x_sp).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max_y_sp - self.min_y_sp).max(0.0)
    }

    pub fn expand(self, padding_sp: f64) -> Self {
        Self {
            min_x_sp: self.min_x_sp - padding_sp,
            min_y_sp: self.min_y_sp - padding_sp,
            max_x_sp: self.max_x_sp + padding_sp,
            max_y_sp: self.max_y_sp + padding_sp,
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

    pub fn center(self) -> PointSp {
        PointSp {
            x_sp: (self.min_x_sp + self.max_x_sp) * 0.5,
            y_sp: (self.min_y_sp + self.max_y_sp) * 0.5,
        }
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
    pub fn eval(self, t: f64) -> PointSp {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = clamped * clamped;
        let t3 = t2 * clamped;
        PointSp {
            x_sp: u3 * self.p0.x_sp
                + 3.0 * u2 * clamped * self.p1.x_sp
                + 3.0 * u * t2 * self.p2.x_sp
                + t3 * self.p3.x_sp,
            y_sp: u3 * self.p0.y_sp
                + 3.0 * u2 * clamped * self.p1.y_sp
                + 3.0 * u * t2 * self.p2.y_sp
                + t3 * self.p3.y_sp,
        }
    }

    pub fn tangent(self, t: f64) -> PointSp {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let u2 = u * u;
        let t2 = clamped * clamped;
        PointSp {
            x_sp: 3.0 * u2 * (self.p1.x_sp - self.p0.x_sp)
                + 6.0 * u * clamped * (self.p2.x_sp - self.p1.x_sp)
                + 3.0 * t2 * (self.p3.x_sp - self.p2.x_sp),
            y_sp: 3.0 * u2 * (self.p1.y_sp - self.p0.y_sp)
                + 6.0 * u * clamped * (self.p2.y_sp - self.p1.y_sp)
                + 3.0 * t2 * (self.p3.y_sp - self.p2.y_sp),
        }
    }

    pub fn split_at(self, t: f64) -> (Self, Self) {
        let clamped = t.clamp(0.0, 1.0);
        let p01 = self.p0.lerp(self.p1, clamped);
        let p12 = self.p1.lerp(self.p2, clamped);
        let p23 = self.p2.lerp(self.p3, clamped);
        let p012 = p01.lerp(p12, clamped);
        let p123 = p12.lerp(p23, clamped);
        let mid = p012.lerp(p123, clamped);
        let left = Self {
            p0: self.p0,
            p1: p01,
            p2: p012,
            p3: mid,
        };
        let right = Self {
            p0: mid,
            p1: p123,
            p2: p23,
            p3: self.p3,
        };
        (left, right)
    }

    pub fn sample_bbox(self, segments: usize) -> RectSp {
        let steps = segments.max(2);
        let mut min_x = self.p0.x_sp;
        let mut max_x = self.p0.x_sp;
        let mut min_y = self.p0.y_sp;
        let mut max_y = self.p0.y_sp;
        for idx in 1..=steps {
            let t = idx as f64 / steps as f64;
            let pt = self.eval(t);
            min_x = min_x.min(pt.x_sp);
            max_x = max_x.max(pt.x_sp);
            min_y = min_y.min(pt.y_sp);
            max_y = max_y.max(pt.y_sp);
        }
        RectSp::new(min_x, min_y, max_x, max_y)
    }

    pub fn approx_length(self, segments: usize) -> f64 {
        let steps = segments.max(2);
        let mut prev = self.p0;
        let mut total = 0.0;
        for idx in 1..=steps {
            let t = idx as f64 / steps as f64;
            let next = self.eval(t);
            total += prev.distance(next);
            prev = next;
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlurKind {
    Tie,
    Slur,
    PhraseArc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArcDirection {
    Above,
    Below,
}

impl ArcDirection {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemSide {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndpointAnchor {
    pub note_id: u64,
    pub system_index: usize,
    pub staff_index: usize,
    pub center: PointSp,
    pub stem_side: StemSide,
    pub has_dot: bool,
    pub dot_clearance_sp: f64,
    pub head_radius_x_sp: f64,
    pub head_radius_y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    Notehead,
    Stem,
    Accidental,
    Dot,
    StaffLine,
    Barline,
    LedgerLine,
    Lyric,
    ChordSymbol,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleBox {
    pub id: u64,
    pub kind: ObstacleKind,
    pub system_index: usize,
    pub staff_index: usize,
    pub bounds: RectSp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemSpanBounds {
    pub system_index: usize,
    pub clef_right_x_sp: f64,
    pub barline_x_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurAvoidSpec {
    pub min_head_clearance_sp: f64,
    pub min_dot_clearance_sp: f64,
    pub base_height_sp: f64,
    pub span_height_slope: f64,
    pub min_height_sp: f64,
    pub max_height_sp: f64,
    pub phrase_extra_height_sp: f64,
    pub nesting_step_height_sp: f64,
    pub lift_step_sp: f64,
    pub max_lift_iterations: usize,
    pub system_break_right_overhang_sp: f64,
    pub system_break_left_lead_in_sp: f64,
    pub endpoint_thickness_sp: f64,
    pub midpoint_thickness_sp: f64,
    pub sample_segments: usize,
    pub allow_direction_flip: bool,
    pub collision_padding_sp: f64,
}

impl Default for SlurAvoidSpec {
    fn default() -> Self {
        Self {
            min_head_clearance_sp: DEFAULT_MIN_HEAD_CLEARANCE_SP,
            min_dot_clearance_sp: DEFAULT_MIN_DOT_CLEARANCE_SP,
            base_height_sp: DEFAULT_BASE_HEIGHT_SP,
            span_height_slope: DEFAULT_SPAN_HEIGHT_SLOPE,
            min_height_sp: DEFAULT_MIN_HEIGHT_SP,
            max_height_sp: DEFAULT_MAX_HEIGHT_SP,
            phrase_extra_height_sp: DEFAULT_PHRASE_EXTRA_HEIGHT_SP,
            nesting_step_height_sp: DEFAULT_NESTING_STEP_HEIGHT_SP,
            lift_step_sp: DEFAULT_LIFT_STEP_SP,
            max_lift_iterations: DEFAULT_MAX_LIFT_ITERATIONS,
            system_break_right_overhang_sp: DEFAULT_SYSTEM_BREAK_RIGHT_OVERHANG_SP,
            system_break_left_lead_in_sp: DEFAULT_SYSTEM_BREAK_LEFT_LEAD_IN_SP,
            endpoint_thickness_sp: DEFAULT_ENDPOINT_THICKNESS_SP,
            midpoint_thickness_sp: DEFAULT_MIDPOINT_THICKNESS_SP,
            sample_segments: DEFAULT_SAMPLE_SEGMENTS,
            allow_direction_flip: true,
            collision_padding_sp: DEFAULT_COLLISION_PADDING_SP,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlurError {
    InvalidSpec(String),
    InvalidEndpoint { note_id: u64, reason: String },
    SameAnchor { note_id: u64 },
    NonMonotonicSpan { start_id: u64, end_id: u64 },
    InvalidObstacle { obstacle_id: u64 },
    MissingSystemBounds { system_index: usize },
}

impl fmt::Display for SlurError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpec(msg) => write!(f, "连线避让规范参数无效：{msg}"),
            Self::InvalidEndpoint { note_id, reason } => {
                write!(f, "连线端点音符 {note_id} 无效：{reason}")
            }
            Self::SameAnchor { note_id } => {
                write!(f, "连线起止端点不能为同一音符：{note_id}")
            }
            Self::NonMonotonicSpan { start_id, end_id } => {
                write!(f, "连线跨度非单调递增：起点 {start_id}，终点 {end_id}")
            }
            Self::InvalidObstacle { obstacle_id } => {
                write!(f, "碰撞障碍物包围盒无效：{obstacle_id}")
            }
            Self::MissingSystemBounds { system_index } => {
                write!(f, "缺少跨行谱表 {system_index} 的边界定义")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurRequest {
    pub id: u64,
    pub kind: SlurKind,
    pub start: EndpointAnchor,
    pub end: EndpointAnchor,
    pub forced_direction: Option<ArcDirection>,
    pub nesting_level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlurSegmentKind {
    Complete,
    BreakStartOpen,
    BreakEndOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionReport {
    pub hit_obstacle_ids: BTreeSet<u64>,
    pub hit_count_by_kind: BTreeMap<ObstacleKind, usize>,
    pub resolved_iterations: usize,
    pub flipped: bool,
    pub residual_collision_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurPlacement {
    pub request_id: u64,
    pub kind: SlurKind,
    pub segment_kind: SlurSegmentKind,
    pub system_index: usize,
    pub staff_index: usize,
    pub direction: ArcDirection,
    pub curve: CubicBezierSp,
    pub endpoint_thickness_sp: f64,
    pub midpoint_thickness_sp: f64,
    pub arch_height_sp: f64,
    pub report: CollisionReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurLayoutResult {
    pub placements: Vec<SlurPlacement>,
    pub placements_by_system: BTreeMap<usize, Vec<usize>>,
    pub unresolved_ids: BTreeSet<u64>,
}

pub fn validate_spec(spec: &SlurAvoidSpec) -> Result<(), SlurError> {
    let finite_checks = [
        spec.min_head_clearance_sp,
        spec.min_dot_clearance_sp,
        spec.base_height_sp,
        spec.span_height_slope,
        spec.min_height_sp,
        spec.max_height_sp,
        spec.phrase_extra_height_sp,
        spec.nesting_step_height_sp,
        spec.lift_step_sp,
        spec.system_break_right_overhang_sp,
        spec.system_break_left_lead_in_sp,
        spec.endpoint_thickness_sp,
        spec.midpoint_thickness_sp,
        spec.collision_padding_sp,
    ];
    if finite_checks.iter().any(|v| !v.is_finite()) {
        return Err(SlurError::InvalidSpec("存在非有限数值字段".to_owned()));
    }
    if spec.min_head_clearance_sp < 0.0 || spec.min_dot_clearance_sp < 0.0 {
        return Err(SlurError::InvalidSpec(
            "符头与附点避让距离不能为负数".to_owned(),
        ));
    }
    if spec.min_height_sp <= 0.0 || spec.max_height_sp < spec.min_height_sp {
        return Err(SlurError::InvalidSpec("弧高上下限区间无效".to_owned()));
    }
    if spec.lift_step_sp < 0.0 || spec.collision_padding_sp < 0.0 {
        return Err(SlurError::InvalidSpec(
            "抬升步进与碰撞外扩不能为负数".to_owned(),
        ));
    }
    if spec.endpoint_thickness_sp <= 0.0 || spec.midpoint_thickness_sp < spec.endpoint_thickness_sp
    {
        return Err(SlurError::InvalidSpec(
            "弧线端点与中点线宽关系无效".to_owned(),
        ));
    }
    if spec.sample_segments < 4 {
        return Err(SlurError::InvalidSpec("采样分段数至少为 4".to_owned()));
    }
    Ok(())
}

fn validate_endpoint(endpoint: &EndpointAnchor) -> Result<(), SlurError> {
    if !endpoint.center.is_finite() {
        return Err(SlurError::InvalidEndpoint {
            note_id: endpoint.note_id,
            reason: "中心坐标非有限数".to_owned(),
        });
    }
    if !endpoint.head_radius_x_sp.is_finite()
        || !endpoint.head_radius_y_sp.is_finite()
        || endpoint.head_radius_x_sp < 0.0
        || endpoint.head_radius_y_sp < 0.0
    {
        return Err(SlurError::InvalidEndpoint {
            note_id: endpoint.note_id,
            reason: "符头半径无效".to_owned(),
        });
    }
    if !endpoint.dot_clearance_sp.is_finite() || endpoint.dot_clearance_sp < 0.0 {
        return Err(SlurError::InvalidEndpoint {
            note_id: endpoint.note_id,
            reason: "附点间距无效".to_owned(),
        });
    }
    Ok(())
}

pub fn default_direction(
    start_stem: StemSide,
    end_stem: StemSide,
    kind: SlurKind,
    forced: Option<ArcDirection>,
) -> ArcDirection {
    if let Some(dir) = forced {
        return dir;
    }
    if kind == SlurKind::PhraseArc && start_stem != end_stem {
        return ArcDirection::Above;
    }
    match (start_stem, end_stem) {
        (StemSide::Up, StemSide::Up) => ArcDirection::Below,
        (StemSide::Down, StemSide::Down) => ArcDirection::Above,
        _ => ArcDirection::Above,
    }
}

pub fn compute_arch_height(
    span_x_sp: f64,
    kind: SlurKind,
    nesting_level: u8,
    spec: &SlurAvoidSpec,
) -> f64 {
    let raw = spec.base_height_sp + spec.span_height_slope * span_x_sp.max(0.0);
    let clamped = raw.clamp(spec.min_height_sp, spec.max_height_sp);
    let phrase_bonus = match kind {
        SlurKind::PhraseArc => spec.phrase_extra_height_sp,
        SlurKind::Tie | SlurKind::Slur => 0.0,
    };
    let nest_bonus = f64::from(nesting_level) * spec.nesting_step_height_sp;
    clamped + phrase_bonus + nest_bonus
}

fn anchor_point(
    endpoint: &EndpointAnchor,
    direction: ArcDirection,
    spec: &SlurAvoidSpec,
    is_start: bool,
) -> PointSp {
    let base_y_offset = endpoint.head_radius_y_sp.max(0.0) + spec.min_head_clearance_sp;
    let y_sp = endpoint.center.y_sp + direction.sign() * base_y_offset;
    let dot_extra = if is_start && endpoint.has_dot {
        endpoint.dot_clearance_sp.max(spec.min_dot_clearance_sp)
    } else {
        0.0
    };
    let x_shift = if is_start {
        endpoint.head_radius_x_sp * 0.25 + dot_extra
    } else {
        -endpoint.head_radius_x_sp * 0.25
    };
    PointSp::new(endpoint.center.x_sp + x_shift, y_sp)
}

pub fn build_cubic_curve(
    p0: PointSp,
    p3: PointSp,
    direction: ArcDirection,
    arch_height_sp: f64,
) -> CubicBezierSp {
    let dx = p3.x_sp - p0.x_sp;
    let dy = p3.y_sp - p0.y_sp;
    let control_lift = arch_height_sp * BEZIER_APEX_FACTOR * direction.sign();
    let p1 = PointSp::new(
        p0.x_sp + dx * CONTROL_HANDLE_RATIO_FIRST,
        p0.y_sp + dy * CONTROL_HANDLE_RATIO_FIRST + control_lift,
    );
    let p2 = PointSp::new(
        p0.x_sp + dx * CONTROL_HANDLE_RATIO_SECOND,
        p0.y_sp + dy * CONTROL_HANDLE_RATIO_SECOND + control_lift,
    );
    CubicBezierSp { p0, p1, p2, p3 }
}

fn segment_intersects_rect(a: PointSp, b: PointSp, rect: RectSp) -> bool {
    if rect.contains_point(a) || rect.contains_point(b) {
        return true;
    }
    let dx = b.x_sp - a.x_sp;
    let dy = b.y_sp - a.y_sp;
    let mut t_min = 0.0_f64;
    let mut t_max = 1.0_f64;

    if dx.abs() < NORMAL_DEGENERATE_LEN {
        if a.x_sp < rect.min_x_sp || a.x_sp > rect.max_x_sp {
            return false;
        }
    } else {
        let inv = 1.0 / dx;
        let mut t1 = (rect.min_x_sp - a.x_sp) * inv;
        let mut t2 = (rect.max_x_sp - a.x_sp) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        t_min = t_min.max(t1);
        t_max = t_max.min(t2);
        if t_min > t_max {
            return false;
        }
    }

    if dy.abs() < NORMAL_DEGENERATE_LEN {
        if a.y_sp < rect.min_y_sp || a.y_sp > rect.max_y_sp {
            return false;
        }
    } else {
        let inv = 1.0 / dy;
        let mut t1 = (rect.min_y_sp - a.y_sp) * inv;
        let mut t2 = (rect.max_y_sp - a.y_sp) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        t_min = t_min.max(t1);
        t_max = t_max.min(t2);
        if t_min > t_max {
            return false;
        }
    }
    true
}

pub fn detect_curve_collisions(
    curve: &CubicBezierSp,
    system_index: usize,
    staff_index: usize,
    obstacles: &[ObstacleBox],
    spec: &SlurAvoidSpec,
    ignore_ids: &BTreeSet<u64>,
) -> (BTreeSet<u64>, BTreeMap<ObstacleKind, usize>) {
    let mut hit_ids = BTreeSet::new();
    let mut by_kind = BTreeMap::new();
    let steps = spec.sample_segments.max(4);
    let pad = spec.collision_padding_sp + spec.midpoint_thickness_sp * 0.5;
    let curve_box = curve.sample_bbox(steps).expand(pad);

    for obs in obstacles {
        if obs.system_index != system_index || obs.staff_index != staff_index {
            continue;
        }
        if ignore_ids.contains(&obs.id) {
            continue;
        }
        let padded = obs.bounds.expand(pad);
        if !curve_box.intersects(padded) {
            continue;
        }
        let mut prev = curve.p0;
        let mut hit = false;
        for idx in 1..=steps {
            let t = idx as f64 / steps as f64;
            let next = curve.eval(t);
            if segment_intersects_rect(prev, next, padded) {
                hit = true;
                break;
            }
            prev = next;
        }
        if hit {
            hit_ids.insert(obs.id);
            *by_kind.entry(obs.kind).or_insert(0) += 1;
        }
    }
    (hit_ids, by_kind)
}

fn solve_single_segment(
    request_id: u64,
    kind: SlurKind,
    segment_kind: SlurSegmentKind,
    system_index: usize,
    staff_index: usize,
    p0: PointSp,
    p3: PointSp,
    initial_direction: ArcDirection,
    nesting_level: u8,
    obstacles: &[ObstacleBox],
    ignore_ids: &BTreeSet<u64>,
    spec: &SlurAvoidSpec,
) -> SlurPlacement {
    let span_x = (p3.x_sp - p0.x_sp).abs();
    let base_height = compute_arch_height(span_x, kind, nesting_level, spec);

    let evaluate_direction = |dir: ArcDirection| -> (
        CubicBezierSp,
        f64,
        usize,
        BTreeSet<u64>,
        BTreeMap<ObstacleKind, usize>,
    ) {
        let mut best_curve = build_cubic_curve(p0, p3, dir, base_height);
        let mut best_height = base_height;
        let mut best_iter = 0_usize;
        let (mut best_ids, mut best_counts) = detect_curve_collisions(
            &best_curve,
            system_index,
            staff_index,
            obstacles,
            spec,
            ignore_ids,
        );

        if !best_ids.is_empty() {
            for iter in 1..=spec.max_lift_iterations {
                let lifted_height = base_height + spec.lift_step_sp * iter as f64;
                let candidate = build_cubic_curve(p0, p3, dir, lifted_height);
                let (ids, counts) = detect_curve_collisions(
                    &candidate,
                    system_index,
                    staff_index,
                    obstacles,
                    spec,
                    ignore_ids,
                );
                if ids.len() < best_ids.len() {
                    best_curve = candidate;
                    best_height = lifted_height;
                    best_iter = iter;
                    best_ids = ids;
                    best_counts = counts;
                    if best_ids.is_empty() {
                        break;
                    }
                }
            }
        }
        (best_curve, best_height, best_iter, best_ids, best_counts)
    };

    let (primary_curve, primary_height, primary_iter, primary_ids, primary_counts) =
        evaluate_direction(initial_direction);

    let (chosen_dir, curve, arch_height_sp, resolved_iterations, flipped, hit_ids, hit_counts) =
        if !primary_ids.is_empty()
            && spec.allow_direction_flip
            && !matches!(kind, SlurKind::PhraseArc)
        {
            let flipped_dir = initial_direction.flip();
            let (alt_curve, alt_height, alt_iter, alt_ids, alt_counts) =
                evaluate_direction(flipped_dir);
            if alt_ids.len() < primary_ids.len() {
                (
                    flipped_dir,
                    alt_curve,
                    alt_height,
                    alt_iter,
                    true,
                    alt_ids,
                    alt_counts,
                )
            } else {
                (
                    initial_direction,
                    primary_curve,
                    primary_height,
                    primary_iter,
                    false,
                    primary_ids,
                    primary_counts,
                )
            }
        } else {
            (
                initial_direction,
                primary_curve,
                primary_height,
                primary_iter,
                false,
                primary_ids,
                primary_counts,
            )
        };

    let residual_collision_count = hit_ids.len();
    SlurPlacement {
        request_id,
        kind,
        segment_kind,
        system_index,
        staff_index,
        direction: chosen_dir,
        curve,
        endpoint_thickness_sp: spec.endpoint_thickness_sp,
        midpoint_thickness_sp: spec.midpoint_thickness_sp,
        arch_height_sp,
        report: CollisionReport {
            hit_obstacle_ids: hit_ids,
            hit_count_by_kind: hit_counts,
            resolved_iterations,
            flipped,
            residual_collision_count,
        },
    }
}

pub fn layout_slur(
    request: &SlurRequest,
    obstacles: &[ObstacleBox],
    system_bounds: &BTreeMap<usize, SystemSpanBounds>,
    spec: &SlurAvoidSpec,
) -> Result<Vec<SlurPlacement>, SlurError> {
    validate_spec(spec)?;
    validate_endpoint(&request.start)?;
    validate_endpoint(&request.end)?;
    if request.start.note_id == request.end.note_id {
        return Err(SlurError::SameAnchor {
            note_id: request.start.note_id,
        });
    }
    for obs in obstacles {
        if !obs.bounds.is_valid() {
            return Err(SlurError::InvalidObstacle {
                obstacle_id: obs.id,
            });
        }
    }

    let mut ignore_ids = BTreeSet::new();
    ignore_ids.insert(request.start.note_id);
    ignore_ids.insert(request.end.note_id);

    let initial_dir = default_direction(
        request.start.stem_side,
        request.end.stem_side,
        request.kind,
        request.forced_direction,
    );

    if request.start.system_index == request.end.system_index {
        if request.end.center.x_sp <= request.start.center.x_sp + EPSILON_SP {
            return Err(SlurError::NonMonotonicSpan {
                start_id: request.start.note_id,
                end_id: request.end.note_id,
            });
        }
        let p0 = anchor_point(&request.start, initial_dir, spec, true);
        let p3 = anchor_point(&request.end, initial_dir, spec, false);
        let placement = solve_single_segment(
            request.id,
            request.kind,
            SlurSegmentKind::Complete,
            request.start.system_index,
            request.start.staff_index,
            p0,
            p3,
            initial_dir,
            request.nesting_level,
            obstacles,
            &ignore_ids,
            spec,
        );
        return Ok(vec![placement]);
    }

    if request.end.system_index < request.start.system_index {
        return Err(SlurError::NonMonotonicSpan {
            start_id: request.start.note_id,
            end_id: request.end.note_id,
        });
    }

    let start_sys =
        system_bounds
            .get(&request.start.system_index)
            .ok_or(SlurError::MissingSystemBounds {
                system_index: request.start.system_index,
            })?;
    let end_sys =
        system_bounds
            .get(&request.end.system_index)
            .ok_or(SlurError::MissingSystemBounds {
                system_index: request.end.system_index,
            })?;

    let first_p0 = anchor_point(&request.start, initial_dir, spec, true);
    let first_p3 = PointSp::new(
        start_sys.barline_x_sp + spec.system_break_right_overhang_sp,
        first_p0.y_sp,
    );
    let first_seg = solve_single_segment(
        request.id,
        request.kind,
        SlurSegmentKind::BreakStartOpen,
        request.start.system_index,
        request.start.staff_index,
        first_p0,
        first_p3,
        initial_dir,
        request.nesting_level,
        obstacles,
        &ignore_ids,
        spec,
    );

    let second_p3 = anchor_point(&request.end, initial_dir, spec, false);
    let second_p0 = PointSp::new(
        end_sys.clef_right_x_sp - spec.system_break_left_lead_in_sp,
        second_p3.y_sp,
    );
    let second_seg = solve_single_segment(
        request.id,
        request.kind,
        SlurSegmentKind::BreakEndOpen,
        request.end.system_index,
        request.end.staff_index,
        second_p0,
        second_p3,
        initial_dir,
        request.nesting_level,
        obstacles,
        &ignore_ids,
        spec,
    );

    Ok(vec![first_seg, second_seg])
}

pub fn layout_slur_batch(
    requests: &[SlurRequest],
    obstacles: &[ObstacleBox],
    system_bounds: &BTreeMap<usize, SystemSpanBounds>,
    spec: &SlurAvoidSpec,
) -> Result<SlurLayoutResult, SlurError> {
    validate_spec(spec)?;
    let mut placements = Vec::new();
    let mut placements_by_system: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut unresolved_ids = BTreeSet::new();

    for req in requests {
        let segs = layout_slur(req, obstacles, system_bounds, spec)?;
        for seg in segs {
            if seg.report.residual_collision_count > 0 {
                unresolved_ids.insert(req.id);
            }
            let idx = placements.len();
            placements_by_system
                .entry(seg.system_index)
                .or_default()
                .push(idx);
            placements.push(seg);
        }
    }

    Ok(SlurLayoutResult {
        placements,
        placements_by_system,
        unresolved_ids,
    })
}

pub fn curve_outline_polygon(
    curve: &CubicBezierSp,
    endpoint_thickness_sp: f64,
    midpoint_thickness_sp: f64,
    segments: usize,
) -> Vec<PointSp> {
    let steps = segments.max(4);
    let mut upper = Vec::with_capacity(steps + 1);
    let mut lower = Vec::with_capacity(steps + 1);
    for idx in 0..=steps {
        let t = idx as f64 / steps as f64;
        let pt = curve.eval(t);
        let tan = curve.tangent(t);
        let len = (tan.x_sp * tan.x_sp + tan.y_sp * tan.y_sp).sqrt();
        let (nx, ny) = if len > NORMAL_DEGENERATE_LEN {
            (-tan.y_sp / len, tan.x_sp / len)
        } else {
            (0.0, 1.0)
        };
        let profile = (std::f64::consts::PI * t).sin().max(0.0);
        let half_w = (endpoint_thickness_sp
            + (midpoint_thickness_sp - endpoint_thickness_sp) * profile)
            * 0.5;
        upper.push(PointSp::new(pt.x_sp + nx * half_w, pt.y_sp + ny * half_w));
        lower.push(PointSp::new(pt.x_sp - nx * half_w, pt.y_sp - ny * half_w));
    }
    lower.reverse();
    upper.extend(lower);
    upper
}

#[cfg(test)]
mod tests;
