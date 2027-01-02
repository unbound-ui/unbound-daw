use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArcKind {
    Slur,
    Tie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArcPlacement {
    Above,
    Below,
}

impl ArcPlacement {
    pub fn direction_sign(self) -> f64 {
        match self {
            Self::Above => -1.0,
            Self::Below => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScorePoint {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl ScorePoint {
    pub fn new(x_sp: f64, y_sp: f64) -> Self {
        Self { x_sp, y_sp }
    }

    pub fn is_finite(self) -> bool {
        self.x_sp.is_finite() && self.y_sp.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub id: String,
    pub min_x_sp: f64,
    pub max_x_sp: f64,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
    pub clearance_sp: f64,
}

impl ObstacleBox {
    pub fn new(
        id: impl Into<String>,
        min_x_sp: f64,
        max_x_sp: f64,
        min_y_sp: f64,
        max_y_sp: f64,
        clearance_sp: f64,
    ) -> Self {
        Self {
            id: id.into(),
            min_x_sp,
            max_x_sp,
            min_y_sp,
            max_y_sp,
            clearance_sp,
        }
    }

    pub fn contains_with_pad(&self, pt: ScorePoint, default_pad_sp: f64) -> bool {
        let pad = if self.clearance_sp > 0.0 {
            self.clearance_sp
        } else {
            default_pad_sp
        };
        pt.x_sp >= self.min_x_sp - pad
            && pt.x_sp <= self.max_x_sp + pad
            && pt.y_sp >= self.min_y_sp - pad
            && pt.y_sp <= self.max_y_sp + pad
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieInput {
    pub id: String,
    pub kind: ArcKind,
    pub placement: ArcPlacement,
    pub start: ScorePoint,
    pub end: ScorePoint,
    pub span_note_count: usize,
    pub cross_staff: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArchLimits {
    pub min_arch_sp: f64,
    pub max_arch_sp: f64,
    pub base_ratio: f64,
    pub max_slope_rad: f64,
    pub endpoint_thickness_sp: f64,
    pub mid_thickness_sp: f64,
    pub max_avoidance_iter: usize,
    pub lift_step_sp: f64,
    pub default_clearance_sp: f64,
}

impl ArchLimits {
    pub fn default_for(kind: ArcKind) -> Self {
        match kind {
            ArcKind::Slur => Self {
                min_arch_sp: 0.75,
                max_arch_sp: 5.5,
                base_ratio: 0.22,
                max_slope_rad: 0.65,
                endpoint_thickness_sp: 0.08,
                mid_thickness_sp: 0.22,
                max_avoidance_iter: 16,
                lift_step_sp: 0.25,
                default_clearance_sp: 0.30,
            },
            ArcKind::Tie => Self {
                min_arch_sp: 0.55,
                max_arch_sp: 2.6,
                base_ratio: 0.18,
                max_slope_rad: 0.40,
                endpoint_thickness_sp: 0.07,
                mid_thickness_sp: 0.19,
                max_avoidance_iter: 12,
                lift_step_sp: 0.20,
                default_clearance_sp: 0.22,
            },
        }
    }

    pub fn validate(&self) -> Result<(), SlurTieSpecError> {
        let all_finite = self.min_arch_sp.is_finite()
            && self.max_arch_sp.is_finite()
            && self.base_ratio.is_finite()
            && self.max_slope_rad.is_finite()
            && self.endpoint_thickness_sp.is_finite()
            && self.mid_thickness_sp.is_finite()
            && self.lift_step_sp.is_finite()
            && self.default_clearance_sp.is_finite();
        if !all_finite
            || self.min_arch_sp <= 0.0
            || self.max_arch_sp < self.min_arch_sp
            || self.base_ratio <= 0.0
            || self.max_slope_rad <= 0.0
            || self.endpoint_thickness_sp <= 0.0
            || self.mid_thickness_sp < self.endpoint_thickness_sp
            || self.lift_step_sp <= 0.0
            || self.default_clearance_sp < 0.0
            || self.max_avoidance_iter == 0
        {
            return Err(SlurTieSpecError::InvalidLimits);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub p0: ScorePoint,
    pub p1: ScorePoint,
    pub p2: ScorePoint,
    pub p3: ScorePoint,
}

impl CubicBezier {
    pub fn eval(&self, t: f64) -> ScorePoint {
        let u = 1.0 - t;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = t * t;
        let t3 = t2 * t;
        let x_sp = u3 * self.p0.x_sp
            + 3.0 * u2 * t * self.p1.x_sp
            + 3.0 * u * t2 * self.p2.x_sp
            + t3 * self.p3.x_sp;
        let y_sp = u3 * self.p0.y_sp
            + 3.0 * u2 * t * self.p1.y_sp
            + 3.0 * u * t2 * self.p2.y_sp
            + t3 * self.p3.y_sp;
        ScorePoint::new(x_sp, y_sp)
    }

    pub fn derivative(&self, t: f64) -> ScorePoint {
        let u = 1.0 - t;
        let dx = 3.0 * u * u * (self.p1.x_sp - self.p0.x_sp)
            + 6.0 * u * t * (self.p2.x_sp - self.p1.x_sp)
            + 3.0 * t * t * (self.p3.x_sp - self.p2.x_sp);
        let dy = 3.0 * u * u * (self.p1.y_sp - self.p0.y_sp)
            + 6.0 * u * t * (self.p2.y_sp - self.p1.y_sp)
            + 3.0 * t * t * (self.p3.y_sp - self.p2.y_sp);
        ScorePoint::new(dx, dy)
    }

    pub fn sample_points(&self, steps: usize) -> Result<Vec<ScorePoint>, SlurTieSpecError> {
        if steps < 2 {
            return Err(SlurTieSpecError::InvalidSampleCount);
        }
        let denom = (steps - 1) as f64;
        let mut pts = Vec::with_capacity(steps);
        for i in 0..steps {
            let t = (i as f64) / denom;
            pts.push(self.eval(t));
        }
        Ok(pts)
    }

    pub fn vertical_bounds(&self, steps: usize) -> Result<(f64, f64), SlurTieSpecError> {
        let pts = self.sample_points(steps)?;
        let mut min_y = pts[0].y_sp;
        let mut max_y = pts[0].y_sp;
        for pt in pts.iter().skip(1) {
            if pt.y_sp < min_y {
                min_y = pt.y_sp;
            }
            if pt.y_sp > max_y {
                max_y = pt.y_sp;
            }
        }
        Ok((min_y, max_y))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvoidanceReport {
    pub iterations: usize,
    pub extra_lift_sp: f64,
    pub touched_obstacles: BTreeSet<String>,
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurTieLayout {
    pub id: String,
    pub kind: ArcKind,
    pub placement: ArcPlacement,
    pub arch_height_sp: f64,
    pub slope_rad: f64,
    pub span_sp: f64,
    pub outer_curve: CubicBezier,
    pub inner_curve: CubicBezier,
    pub avoidance: AvoidanceReport,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlurTieSpecError {
    EmptyId,
    NonFiniteCoordinate,
    InvalidSpan { span_sp: f64 },
    InvalidLimits,
    InvalidSampleCount,
    InvalidObstacle { id: String },
    DuplicateObstacleId { id: String },
    DuplicateArcId { id: String },
    CollisionUnresolved { id: String, remaining: usize },
}

impl fmt::Display for SlurTieSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId => write!(f, "连音线或延音线标识不能为空"),
            Self::NonFiniteCoordinate => write!(f, "坐标或参数存在非有限浮点数"),
            Self::InvalidSpan { span_sp } => {
                write!(f, "起止水平跨度必须大于零，当前值为 {span_sp:.3}")
            }
            Self::InvalidLimits => write!(f, "弧高与避让约束参数不合法"),
            Self::InvalidSampleCount => write!(f, "采样步数必须至少为二"),
            Self::InvalidObstacle { id } => write!(f, "障碍包围盒范围不合法：{id}"),
            Self::DuplicateObstacleId { id } => write!(f, "存在重复的障碍物标识：{id}"),
            Self::DuplicateArcId { id } => write!(f, "存在重复的弧线标识：{id}"),
            Self::CollisionUnresolved { id, remaining } => {
                write!(
                    f,
                    "避让迭代已达上限（{id}），仍存在 {remaining} 处未解除碰撞"
                )
            }
        }
    }
}

impl std::error::Error for SlurTieSpecError {}

#[derive(Debug, Clone)]
pub struct SlurTieArchPlanner {
    limits_by_kind: BTreeMap<ArcKind, ArchLimits>,
}

impl Default for SlurTieArchPlanner {
    fn default() -> Self {
        Self::new()
    }
}

impl SlurTieArchPlanner {
    pub fn new() -> Self {
        let mut limits_by_kind = BTreeMap::new();
        limits_by_kind.insert(ArcKind::Slur, ArchLimits::default_for(ArcKind::Slur));
        limits_by_kind.insert(ArcKind::Tie, ArchLimits::default_for(ArcKind::Tie));
        Self { limits_by_kind }
    }

    pub fn with_limits(
        mut self,
        kind: ArcKind,
        limits: ArchLimits,
    ) -> Result<Self, SlurTieSpecError> {
        limits.validate()?;
        self.limits_by_kind.insert(kind, limits);
        Ok(self)
    }

    pub fn limits_for(&self, kind: ArcKind) -> Result<&ArchLimits, SlurTieSpecError> {
        self.limits_by_kind
            .get(&kind)
            .ok_or(SlurTieSpecError::InvalidLimits)
    }

    pub fn compute_base_arch(&self, input: &SlurTieInput) -> Result<f64, SlurTieSpecError> {
        validate_input(input)?;
        let limits = self.limits_for(input.kind)?;
        let span = input.end.x_sp - input.start.x_sp;
        let note_bonus = if input.kind == ArcKind::Slur && input.span_note_count > 2 {
            ((input.span_note_count - 2) as f64) * 0.14
        } else {
            0.0
        };
        let cross_bonus = if input.cross_staff { 0.45 } else { 0.0 };
        let raw_arch = span * limits.base_ratio + note_bonus + cross_bonus;
        Ok(raw_arch.clamp(limits.min_arch_sp, limits.max_arch_sp))
    }

    pub fn layout(
        &self,
        input: &SlurTieInput,
        obstacles: &[ObstacleBox],
    ) -> Result<SlurTieLayout, SlurTieSpecError> {
        validate_input(input)?;
        validate_obstacles(obstacles)?;
        let limits = self.limits_for(input.kind)?;
        let span_sp = input.end.x_sp - input.start.x_sp;
        let raw_dy = input.end.y_sp - input.start.y_sp;
        let raw_slope = raw_dy.atan2(span_sp);
        let slope_rad = raw_slope.clamp(-limits.max_slope_rad, limits.max_slope_rad);
        let effective_end_y = input.start.y_sp + span_sp * slope_rad.tan();
        let end_pt = ScorePoint::new(input.end.x_sp, effective_end_y);
        let sign = input.placement.direction_sign();
        let base_arch = self.compute_base_arch(input)?;
        let mut extra_lift_sp = 0.0;
        let mut touched_obstacles = BTreeSet::new();
        let mut iterations = 0;

        loop {
            let arch = base_arch + extra_lift_sp;
            let (outer_curve, inner_curve) =
                build_curve_pair(input.start, end_pt, arch, sign, limits);
            let hits = collect_collisions(&outer_curve, obstacles, limits.default_clearance_sp)?;
            if hits.is_empty() {
                return Ok(SlurTieLayout {
                    id: input.id.clone(),
                    kind: input.kind,
                    placement: input.placement,
                    arch_height_sp: arch,
                    slope_rad,
                    span_sp,
                    outer_curve,
                    inner_curve,
                    avoidance: AvoidanceReport {
                        iterations,
                        extra_lift_sp,
                        touched_obstacles,
                        resolved: true,
                    },
                });
            }
            for hit in &hits {
                touched_obstacles.insert(hit.clone());
            }
            if iterations >= limits.max_avoidance_iter {
                return Err(SlurTieSpecError::CollisionUnresolved {
                    id: input.id.clone(),
                    remaining: hits.len(),
                });
            }
            iterations += 1;
            extra_lift_sp += limits.lift_step_sp;
        }
    }

    pub fn layout_batch(
        &self,
        inputs: &[SlurTieInput],
        obstacles: &[ObstacleBox],
    ) -> Result<BTreeMap<String, SlurTieLayout>, SlurTieSpecError> {
        validate_obstacles(obstacles)?;
        let mut result = BTreeMap::new();
        for input in inputs {
            if result.contains_key(&input.id) {
                return Err(SlurTieSpecError::DuplicateArcId {
                    id: input.id.clone(),
                });
            }
            let built = self.layout(input, obstacles)?;
            result.insert(input.id.clone(), built);
        }
        Ok(result)
    }
}

fn validate_input(input: &SlurTieInput) -> Result<(), SlurTieSpecError> {
    if input.id.trim().is_empty() {
        return Err(SlurTieSpecError::EmptyId);
    }
    if !input.start.is_finite() || !input.end.is_finite() {
        return Err(SlurTieSpecError::NonFiniteCoordinate);
    }
    let span_sp = input.end.x_sp - input.start.x_sp;
    if span_sp <= 0.0 {
        return Err(SlurTieSpecError::InvalidSpan { span_sp });
    }
    Ok(())
}

fn validate_obstacles(obstacles: &[ObstacleBox]) -> Result<(), SlurTieSpecError> {
    let mut seen = BTreeSet::new();
    for obs in obstacles {
        if obs.id.trim().is_empty()
            || !obs.min_x_sp.is_finite()
            || !obs.max_x_sp.is_finite()
            || !obs.min_y_sp.is_finite()
            || !obs.max_y_sp.is_finite()
            || !obs.clearance_sp.is_finite()
            || obs.max_x_sp < obs.min_x_sp
            || obs.max_y_sp < obs.min_y_sp
            || obs.clearance_sp < 0.0
        {
            return Err(SlurTieSpecError::InvalidObstacle { id: obs.id.clone() });
        }
        if !seen.insert(obs.id.clone()) {
            return Err(SlurTieSpecError::DuplicateObstacleId { id: obs.id.clone() });
        }
    }
    Ok(())
}

fn build_curve_pair(
    start: ScorePoint,
    end: ScorePoint,
    arch_sp: f64,
    sign: f64,
    limits: &ArchLimits,
) -> (CubicBezier, CubicBezier) {
    let span = end.x_sp - start.x_sp;
    let ctrl_y1 = start.y_sp + (end.y_sp - start.y_sp) * 0.25 + sign * arch_sp;
    let ctrl_y2 = start.y_sp + (end.y_sp - start.y_sp) * 0.75 + sign * arch_sp;
    let outer = CubicBezier {
        p0: start,
        p1: ScorePoint::new(start.x_sp + span * 0.25, ctrl_y1),
        p2: ScorePoint::new(start.x_sp + span * 0.75, ctrl_y2),
        p3: end,
    };
    let end_shift = -sign * limits.endpoint_thickness_sp;
    let mid_shift = -sign * limits.mid_thickness_sp;
    let inner = CubicBezier {
        p0: ScorePoint::new(outer.p0.x_sp, outer.p0.y_sp + end_shift),
        p1: ScorePoint::new(outer.p1.x_sp, outer.p1.y_sp + mid_shift),
        p2: ScorePoint::new(outer.p2.x_sp, outer.p2.y_sp + mid_shift),
        p3: ScorePoint::new(outer.p3.x_sp, outer.p3.y_sp + end_shift),
    };
    (outer, inner)
}

fn collect_collisions(
    curve: &CubicBezier,
    obstacles: &[ObstacleBox],
    default_pad_sp: f64,
) -> Result<BTreeSet<String>, SlurTieSpecError> {
    let pts = curve.sample_points(25)?;
    let mut hits = BTreeSet::new();
    for pt in pts.iter().skip(1).take(pts.len().saturating_sub(2)) {
        for obs in obstacles {
            if obs.contains_with_pad(*pt, default_pad_sp) {
                hits.insert(obs.id.clone());
            }
        }
    }
    Ok(hits)
}

#[cfg(test)]
mod tests;
