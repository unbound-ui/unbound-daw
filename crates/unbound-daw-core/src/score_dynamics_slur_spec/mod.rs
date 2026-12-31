use std::collections::BTreeMap;
use std::fmt;

pub const STAFF_SPACE_SP: f32 = 1.0;
pub const DEFAULT_STAFF_HEIGHT_SP: f32 = 4.0;
pub const DEFAULT_STAFF_LINE_THICKNESS_SP: f32 = 0.13;
pub const DEFAULT_MIN_SLUR_HEIGHT_SP: f32 = 0.55;
pub const DEFAULT_MAX_SLUR_HEIGHT_SP: f32 = 1.80;
pub const DEFAULT_MAX_LIFTED_SLUR_HEIGHT_SP: f32 = 3.20;
pub const DEFAULT_SLUR_HEIGHT_BASE_SP: f32 = 0.45;
pub const DEFAULT_SLUR_HEIGHT_SPAN_COEFF: f32 = 0.08;
pub const DEFAULT_SLUR_LIFT_STEP_SP: f32 = 0.35;
pub const DEFAULT_SLUR_MAX_ITERATIONS: u32 = 3;
pub const DEFAULT_STAFF_LINE_CLEARANCE_SP: f32 = 0.18;
pub const DEFAULT_STEM_CLEARANCE_SP: f32 = 0.25;
pub const DEFAULT_FLAG_BEAM_CLEARANCE_SP: f32 = 0.30;
pub const DEFAULT_NOTEHEAD_CLEARANCE_SP: f32 = 0.22;
pub const DEFAULT_ACCIDENTAL_CLEARANCE_SP: f32 = 0.20;
pub const DEFAULT_SYSTEM_BREAK_OUTGOING_SP: f32 = 0.60;
pub const DEFAULT_SYSTEM_BREAK_INCOMING_SP: f32 = 0.50;
pub const DEFAULT_DYNAMIC_BASELINE_GAP_SP: f32 = 1.60;
pub const DEFAULT_DYNAMIC_HAIRPIN_GAP_SP: f32 = 0.35;
pub const DEFAULT_DYNAMIC_HEIGHT_SP: f32 = 1.35;
pub const DEFAULT_HAIRPIN_APERTURE_HALF_SP: f32 = 0.55;
pub const DEFAULT_HAIRPIN_MIN_LENGTH_SP: f32 = 0.80;
pub const DEFAULT_MAX_DYNAMIC_DROP_SP: f32 = 8.0;
pub const SLUR_SAMPLE_COUNT: usize = 17;

#[derive(Debug, Clone, PartialEq)]
pub enum DynamicsSlurError {
    NonFiniteValue { field: &'static str, value: f32 },
    InvalidRange { field: &'static str, detail: String },
    EmptyInput { field: &'static str },
    UnknownMeasure { bar_index: u32 },
    InvalidSpan { id: u64, detail: String },
    DuplicateId { kind: &'static str, id: u64 },
}

impl fmt::Display for DynamicsSlurError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段 {field} 包含非有限数值：{value}")
            }
            Self::InvalidRange { field, detail } => {
                write!(f, "字段 {field} 取值范围非法：{detail}")
            }
            Self::EmptyInput { field } => {
                write!(f, "输入列表 {field} 不能为空")
            }
            Self::UnknownMeasure { bar_index } => {
                write!(f, "未找到小节索引：{bar_index}")
            }
            Self::InvalidSpan { id, detail } => {
                write!(f, "跨度对象 {id} 无效：{detail}")
            }
            Self::DuplicateId { kind, id } => {
                write!(f, "{kind} 存在重复标识：{id}")
            }
        }
    }
}

impl std::error::Error for DynamicsSlurError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2d {
    pub x: f32,
    pub y: f32,
}

impl Point2d {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectSp {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn expand(&self, pad: f32) -> Self {
        Self {
            x: self.x - pad,
            y: self.y - pad,
            w: (self.w + pad * 2.0).max(0.0),
            h: (self.h + pad * 2.0).max(0.0),
        }
    }

    pub fn intersects(&self, other: Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    pub fn contains_point(&self, p: Point2d) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicLevel {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Sfz,
    Fp,
}

impl DynamicLevel {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Sfz => "sfz",
            Self::Fp => "fp",
        }
    }

    pub const fn estimated_width_sp(self) -> f32 {
        match self {
            Self::P | Self::F => 1.15,
            Self::Pp | Self::Mp | Self::Mf | Self::Ff | Self::Fp => 2.05,
            Self::Ppp | Self::Fff | Self::Sfz => 2.85,
        }
    }

    pub const fn midi_velocity_hint(self) -> u8 {
        match self {
            Self::Ppp => 16,
            Self::Pp => 33,
            Self::P => 49,
            Self::Mp => 64,
            Self::Mf => 80,
            Self::F => 96,
            Self::Ff => 112,
            Self::Fff => 124,
            Self::Sfz => 120,
            Self::Fp => 104,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairpinDirection {
    Crescendo,
    Decrescendo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlurKind {
    Tie,
    Slur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlurPlacement {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObstacleKind {
    StaffLine,
    Stem,
    FlagOrBeam,
    Notehead,
    Accidental,
    LedgerLine,
    DynamicMark,
    Hairpin,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasureSpan {
    pub bar_index: u32,
    pub system_index: u32,
    pub x_start_sp: f32,
    pub x_end_sp: f32,
    pub staff_top_y_sp: f32,
    pub staff_height_sp: f32,
}

impl MeasureSpan {
    pub fn staff_bottom_y_sp(&self) -> f32 {
        self.staff_top_y_sp + self.staff_height_sp
    }

    pub fn width_sp(&self) -> f32 {
        self.x_end_sp - self.x_start_sp
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleBox {
    pub id: u64,
    pub staff_index: u8,
    pub system_index: u32,
    pub kind: ObstacleKind,
    pub rect: RectSp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicAnchor {
    pub id: u64,
    pub staff_index: u8,
    pub bar_index: u32,
    pub tick: u64,
    pub anchor_x_sp: f32,
    pub level: DynamicLevel,
    pub custom_y_offset_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinSpan {
    pub id: u64,
    pub staff_index: u8,
    pub direction: HairpinDirection,
    pub start_bar: u32,
    pub start_tick: u64,
    pub start_x_sp: f32,
    pub end_bar: u32,
    pub end_tick: u64,
    pub end_x_sp: f32,
    pub start_aperture_half_sp: f32,
    pub end_aperture_half_sp: f32,
    pub baseline_offset_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurRequest {
    pub id: u64,
    pub staff_index: u8,
    pub kind: SlurKind,
    pub placement: SlurPlacement,
    pub start_system: u32,
    pub end_system: u32,
    pub start_x_sp: f32,
    pub start_y_sp: f32,
    pub end_x_sp: f32,
    pub end_y_sp: f32,
    pub min_height_sp: f32,
    pub max_height_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier2d {
    pub p0: Point2d,
    pub p1: Point2d,
    pub p2: Point2d,
    pub p3: Point2d,
}

impl CubicBezier2d {
    pub fn evaluate(&self, t: f32) -> Point2d {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = clamped * clamped;
        let t3 = t2 * clamped;
        let x = u3 * self.p0.x
            + 3.0 * u2 * clamped * self.p1.x
            + 3.0 * u * t2 * self.p2.x
            + t3 * self.p3.x;
        let y = u3 * self.p0.y
            + 3.0 * u2 * clamped * self.p1.y
            + 3.0 * u * t2 * self.p2.y
            + t3 * self.p3.y;
        Point2d::new(x, y)
    }

    pub fn bounding_rect(&self, samples: usize) -> RectSp {
        let count = samples.max(2);
        let mut min_x = self.p0.x.min(self.p3.x);
        let mut max_x = self.p0.x.max(self.p3.x);
        let mut min_y = self.p0.y.min(self.p3.y);
        let mut max_y = self.p0.y.max(self.p3.y);
        for i in 1..(count - 1) {
            let t = i as f32 / (count - 1) as f32;
            let pt = self.evaluate(t);
            min_x = min_x.min(pt.x);
            max_x = max_x.max(pt.x);
            min_y = min_y.min(pt.y);
            max_y = max_y.max(pt.y);
        }
        RectSp::new(
            min_x,
            min_y,
            (max_x - min_x).max(0.0),
            (max_y - min_y).max(0.0),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedDynamic {
    pub id: u64,
    pub staff_index: u8,
    pub bar_index: u32,
    pub system_index: u32,
    pub x_sp: f32,
    pub y_sp: f32,
    pub rect: RectSp,
    pub level: DynamicLevel,
    pub symbol: &'static str,
    pub collision_shifted_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinSegment {
    pub id: u64,
    pub staff_index: u8,
    pub system_index: u32,
    pub direction: HairpinDirection,
    pub start_bar: u32,
    pub end_bar: u32,
    pub x_start_sp: f32,
    pub x_end_sp: f32,
    pub y_center_sp: f32,
    pub left_half_height_sp: f32,
    pub right_half_height_sp: f32,
    pub open_left: bool,
    pub open_right: bool,
    pub rect: RectSp,
    pub collision_shifted_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurSegment {
    pub id: u64,
    pub staff_index: u8,
    pub system_index: u32,
    pub kind: SlurKind,
    pub placement: SlurPlacement,
    pub bezier: CubicBezier2d,
    pub arch_height_sp: f32,
    pub open_left: bool,
    pub open_right: bool,
    pub iterations_used: u32,
    pub collided_obstacle_count: u32,
    pub bounding_rect: RectSp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlurAvoidanceConfig {
    pub min_slur_height_sp: f32,
    pub max_slur_height_sp: f32,
    pub max_lifted_slur_height_sp: f32,
    pub slur_height_base_sp: f32,
    pub slur_height_span_coeff: f32,
    pub slur_lift_step_sp: f32,
    pub slur_max_iterations: u32,
    pub staff_line_clearance_sp: f32,
    pub stem_clearance_sp: f32,
    pub flag_beam_clearance_sp: f32,
    pub notehead_clearance_sp: f32,
    pub accidental_clearance_sp: f32,
    pub system_break_outgoing_sp: f32,
    pub system_break_incoming_sp: f32,
    pub dynamic_baseline_gap_sp: f32,
    pub dynamic_hairpin_gap_sp: f32,
    pub dynamic_height_sp: f32,
    pub hairpin_min_length_sp: f32,
    pub max_dynamic_drop_sp: f32,
}

impl Default for SlurAvoidanceConfig {
    fn default() -> Self {
        Self {
            min_slur_height_sp: DEFAULT_MIN_SLUR_HEIGHT_SP,
            max_slur_height_sp: DEFAULT_MAX_SLUR_HEIGHT_SP,
            max_lifted_slur_height_sp: DEFAULT_MAX_LIFTED_SLUR_HEIGHT_SP,
            slur_height_base_sp: DEFAULT_SLUR_HEIGHT_BASE_SP,
            slur_height_span_coeff: DEFAULT_SLUR_HEIGHT_SPAN_COEFF,
            slur_lift_step_sp: DEFAULT_SLUR_LIFT_STEP_SP,
            slur_max_iterations: DEFAULT_SLUR_MAX_ITERATIONS,
            staff_line_clearance_sp: DEFAULT_STAFF_LINE_CLEARANCE_SP,
            stem_clearance_sp: DEFAULT_STEM_CLEARANCE_SP,
            flag_beam_clearance_sp: DEFAULT_FLAG_BEAM_CLEARANCE_SP,
            notehead_clearance_sp: DEFAULT_NOTEHEAD_CLEARANCE_SP,
            accidental_clearance_sp: DEFAULT_ACCIDENTAL_CLEARANCE_SP,
            system_break_outgoing_sp: DEFAULT_SYSTEM_BREAK_OUTGOING_SP,
            system_break_incoming_sp: DEFAULT_SYSTEM_BREAK_INCOMING_SP,
            dynamic_baseline_gap_sp: DEFAULT_DYNAMIC_BASELINE_GAP_SP,
            dynamic_hairpin_gap_sp: DEFAULT_DYNAMIC_HAIRPIN_GAP_SP,
            dynamic_height_sp: DEFAULT_DYNAMIC_HEIGHT_SP,
            hairpin_min_length_sp: DEFAULT_HAIRPIN_MIN_LENGTH_SP,
            max_dynamic_drop_sp: DEFAULT_MAX_DYNAMIC_DROP_SP,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreDynamicsSlurLayout {
    pub slurs: Vec<SlurSegment>,
    pub dynamics: Vec<PlacedDynamic>,
    pub hairpins: Vec<HairpinSegment>,
    pub system_baselines: BTreeMap<(u8, u32), f32>,
}

fn ensure_finite(field: &'static str, value: f32) -> Result<(), DynamicsSlurError> {
    if !value.is_finite() {
        return Err(DynamicsSlurError::NonFiniteValue { field, value });
    }
    Ok(())
}

pub fn validate_config(config: &SlurAvoidanceConfig) -> Result<(), DynamicsSlurError> {
    ensure_finite("min_slur_height_sp", config.min_slur_height_sp)?;
    ensure_finite("max_slur_height_sp", config.max_slur_height_sp)?;
    ensure_finite(
        "max_lifted_slur_height_sp",
        config.max_lifted_slur_height_sp,
    )?;
    ensure_finite("slur_height_base_sp", config.slur_height_base_sp)?;
    ensure_finite("slur_height_span_coeff", config.slur_height_span_coeff)?;
    ensure_finite("slur_lift_step_sp", config.slur_lift_step_sp)?;
    ensure_finite("staff_line_clearance_sp", config.staff_line_clearance_sp)?;
    ensure_finite("stem_clearance_sp", config.stem_clearance_sp)?;
    ensure_finite("flag_beam_clearance_sp", config.flag_beam_clearance_sp)?;
    ensure_finite("notehead_clearance_sp", config.notehead_clearance_sp)?;
    ensure_finite("accidental_clearance_sp", config.accidental_clearance_sp)?;
    ensure_finite("system_break_outgoing_sp", config.system_break_outgoing_sp)?;
    ensure_finite("system_break_incoming_sp", config.system_break_incoming_sp)?;
    ensure_finite("dynamic_baseline_gap_sp", config.dynamic_baseline_gap_sp)?;
    ensure_finite("dynamic_hairpin_gap_sp", config.dynamic_hairpin_gap_sp)?;
    ensure_finite("dynamic_height_sp", config.dynamic_height_sp)?;
    ensure_finite("hairpin_min_length_sp", config.hairpin_min_length_sp)?;
    ensure_finite("max_dynamic_drop_sp", config.max_dynamic_drop_sp)?;

    if config.min_slur_height_sp <= 0.0 {
        return Err(DynamicsSlurError::InvalidRange {
            field: "min_slur_height_sp",
            detail: "必须大于 0".to_string(),
        });
    }
    if config.max_slur_height_sp < config.min_slur_height_sp {
        return Err(DynamicsSlurError::InvalidRange {
            field: "max_slur_height_sp",
            detail: "不能小于最小连音线高度".to_string(),
        });
    }
    if config.max_lifted_slur_height_sp < config.max_slur_height_sp {
        return Err(DynamicsSlurError::InvalidRange {
            field: "max_lifted_slur_height_sp",
            detail: "不能小于默认最大连音线高度".to_string(),
        });
    }
    if config.slur_lift_step_sp <= 0.0 {
        return Err(DynamicsSlurError::InvalidRange {
            field: "slur_lift_step_sp",
            detail: "抬升步长必须大于 0".to_string(),
        });
    }
    if config.dynamic_height_sp <= 0.0 || config.hairpin_min_length_sp <= 0.0 {
        return Err(DynamicsSlurError::InvalidRange {
            field: "dynamic_height_sp",
            detail: "强弱记号高度与渐强渐弱最小长度必须大于 0".to_string(),
        });
    }
    Ok(())
}

pub fn clamp_slur_height(
    span_x_sp: f32,
    min_height_sp: f32,
    max_height_sp: f32,
    config: &SlurAvoidanceConfig,
) -> f32 {
    let raw = config.slur_height_base_sp + config.slur_height_span_coeff * span_x_sp.abs();
    let lo = min_height_sp.max(config.min_slur_height_sp);
    let hi = max_height_sp.min(config.max_slur_height_sp).max(lo);
    raw.clamp(lo, hi)
}

pub fn build_slur_bezier(
    start: Point2d,
    end: Point2d,
    placement: SlurPlacement,
    arch_height_sp: f32,
) -> CubicBezier2d {
    let sign = match placement {
        SlurPlacement::Above => -1.0,
        SlurPlacement::Below => 1.0,
    };
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let p1 = Point2d::new(
        start.x + dx * (1.0 / 3.0),
        start.y + dy * (1.0 / 3.0) + sign * arch_height_sp,
    );
    let p2 = Point2d::new(
        start.x + dx * (2.0 / 3.0),
        start.y + dy * (2.0 / 3.0) + sign * arch_height_sp,
    );
    CubicBezier2d {
        p0: start,
        p1,
        p2,
        p3: end,
    }
}

pub fn build_staff_line_obstacles(
    staff_index: u8,
    system_index: u32,
    x_start_sp: f32,
    x_end_sp: f32,
    staff_top_y_sp: f32,
    staff_space_sp: f32,
    line_thickness_sp: f32,
    base_id: u64,
) -> Vec<ObstacleBox> {
    let width = (x_end_sp - x_start_sp).max(0.0);
    let half_t = line_thickness_sp * 0.5;
    let mut lines = Vec::with_capacity(5);
    for idx in 0..5_u64 {
        let y = staff_top_y_sp + idx as f32 * staff_space_sp;
        lines.push(ObstacleBox {
            id: base_id + idx,
            staff_index,
            system_index,
            kind: ObstacleKind::StaffLine,
            rect: RectSp::new(x_start_sp, y - half_t, width, line_thickness_sp),
        });
    }
    lines
}

fn clearance_for_obstacle(kind: ObstacleKind, config: &SlurAvoidanceConfig) -> f32 {
    match kind {
        ObstacleKind::StaffLine => config.staff_line_clearance_sp,
        ObstacleKind::Stem => config.stem_clearance_sp,
        ObstacleKind::FlagOrBeam => config.flag_beam_clearance_sp,
        ObstacleKind::Notehead => config.notehead_clearance_sp,
        ObstacleKind::Accidental => config.accidental_clearance_sp,
        ObstacleKind::LedgerLine => config.staff_line_clearance_sp,
        ObstacleKind::DynamicMark | ObstacleKind::Hairpin => config.dynamic_hairpin_gap_sp,
    }
}

fn count_slur_collisions(
    bezier: &CubicBezier2d,
    staff_index: u8,
    system_index: u32,
    obstacles: &[ObstacleBox],
    config: &SlurAvoidanceConfig,
) -> u32 {
    let mut hits = 0_u32;
    for obs in obstacles {
        if obs.staff_index != staff_index || obs.system_index != system_index {
            continue;
        }
        if matches!(obs.kind, ObstacleKind::DynamicMark | ObstacleKind::Hairpin) {
            continue;
        }
        let expanded = obs.rect.expand(clearance_for_obstacle(obs.kind, config));
        let mut hit_this = false;
        let interior_steps = SLUR_SAMPLE_COUNT.saturating_sub(1);
        for i in 1..interior_steps {
            let t = i as f32 / interior_steps as f32;
            let pt = bezier.evaluate(t);
            if matches!(obs.kind, ObstacleKind::StaffLine) {
                let is_apex_region = (0.30..=0.70).contains(&t);
                if is_apex_region && expanded.contains_point(pt) {
                    hit_this = true;
                    break;
                }
            } else if expanded.contains_point(pt) {
                hit_this = true;
                break;
            }
        }
        if hit_this {
            hits = hits.saturating_add(1);
        }
    }
    hits
}

fn resolve_single_slur_segment(
    id: u64,
    staff_index: u8,
    system_index: u32,
    kind: SlurKind,
    placement: SlurPlacement,
    start: Point2d,
    end: Point2d,
    min_height_sp: f32,
    max_height_sp: f32,
    open_left: bool,
    open_right: bool,
    obstacles: &[ObstacleBox],
    config: &SlurAvoidanceConfig,
) -> SlurSegment {
    let span_x = (end.x - start.x).abs();
    let mut arch_height_sp = clamp_slur_height(span_x, min_height_sp, max_height_sp, config);
    let max_lifted = config.max_lifted_slur_height_sp.max(arch_height_sp);
    let mut bezier = build_slur_bezier(start, end, placement, arch_height_sp);
    let mut collisions =
        count_slur_collisions(&bezier, staff_index, system_index, obstacles, config);
    let mut iterations_used = 0_u32;

    while collisions > 0
        && iterations_used < config.slur_max_iterations
        && arch_height_sp < max_lifted
    {
        let next_height = (arch_height_sp + config.slur_lift_step_sp).min(max_lifted);
        if (next_height - arch_height_sp).abs() <= f32::EPSILON {
            break;
        }
        arch_height_sp = next_height;
        iterations_used = iterations_used.saturating_add(1);
        bezier = build_slur_bezier(start, end, placement, arch_height_sp);
        collisions = count_slur_collisions(&bezier, staff_index, system_index, obstacles, config);
    }

    let bounding_rect = bezier.bounding_rect(SLUR_SAMPLE_COUNT);
    SlurSegment {
        id,
        staff_index,
        system_index,
        kind,
        placement,
        bezier,
        arch_height_sp,
        open_left,
        open_right,
        iterations_used,
        collided_obstacle_count: collisions,
        bounding_rect,
    }
}

fn system_bounds_map(measures: &[MeasureSpan]) -> BTreeMap<u32, (f32, f32, f32)> {
    let mut bounds: BTreeMap<u32, (f32, f32, f32)> = BTreeMap::new();
    for m in measures {
        bounds
            .entry(m.system_index)
            .and_modify(|entry| {
                entry.0 = entry.0.min(m.x_start_sp);
                entry.1 = entry.1.max(m.x_end_sp);
                entry.2 = entry.2.max(m.staff_bottom_y_sp());
            })
            .or_insert((m.x_start_sp, m.x_end_sp, m.staff_bottom_y_sp()));
    }
    bounds
}

fn measure_map(measures: &[MeasureSpan]) -> Result<BTreeMap<u32, MeasureSpan>, DynamicsSlurError> {
    let mut map = BTreeMap::new();
    for m in measures {
        ensure_finite("measure.x_start_sp", m.x_start_sp)?;
        ensure_finite("measure.x_end_sp", m.x_end_sp)?;
        ensure_finite("measure.staff_top_y_sp", m.staff_top_y_sp)?;
        ensure_finite("measure.staff_height_sp", m.staff_height_sp)?;
        if m.x_end_sp <= m.x_start_sp {
            return Err(DynamicsSlurError::InvalidRange {
                field: "measure.x_end_sp",
                detail: format!("小节 {} 结束横坐标必须大于起始横坐标", m.bar_index),
            });
        }
        if m.staff_height_sp <= 0.0 {
            return Err(DynamicsSlurError::InvalidRange {
                field: "measure.staff_height_sp",
                detail: format!("小节 {} 谱表高度必须大于 0", m.bar_index),
            });
        }
        if map.insert(m.bar_index, *m).is_some() {
            return Err(DynamicsSlurError::DuplicateId {
                kind: "小节",
                id: u64::from(m.bar_index),
            });
        }
    }
    Ok(map)
}

pub fn solve_slurs(
    requests: &[SlurRequest],
    measures: &[MeasureSpan],
    obstacles: &[ObstacleBox],
    config: &SlurAvoidanceConfig,
) -> Result<Vec<SlurSegment>, DynamicsSlurError> {
    validate_config(config)?;
    if measures.is_empty() && !requests.is_empty() {
        return Err(DynamicsSlurError::EmptyInput { field: "measures" });
    }
    let sys_bounds = system_bounds_map(measures);
    let mut seen_ids = BTreeMap::new();
    let mut segments = Vec::new();

    for req in requests {
        ensure_finite("slur.start_x_sp", req.start_x_sp)?;
        ensure_finite("slur.start_y_sp", req.start_y_sp)?;
        ensure_finite("slur.end_x_sp", req.end_x_sp)?;
        ensure_finite("slur.end_y_sp", req.end_y_sp)?;
        ensure_finite("slur.min_height_sp", req.min_height_sp)?;
        ensure_finite("slur.max_height_sp", req.max_height_sp)?;
        if req.end_system < req.start_system {
            return Err(DynamicsSlurError::InvalidSpan {
                id: req.id,
                detail: "结束谱行不能小于起始谱行".to_string(),
            });
        }
        if req.max_height_sp < req.min_height_sp {
            return Err(DynamicsSlurError::InvalidSpan {
                id: req.id,
                detail: "最大连音线高度不能小于最小连音线高度".to_string(),
            });
        }
        if seen_ids.insert(req.id, ()).is_some() {
            return Err(DynamicsSlurError::DuplicateId {
                kind: "连音线",
                id: req.id,
            });
        }

        if req.start_system == req.end_system {
            let (s_pt, e_pt) = if req.end_x_sp >= req.start_x_sp {
                (
                    Point2d::new(req.start_x_sp, req.start_y_sp),
                    Point2d::new(req.end_x_sp, req.end_y_sp),
                )
            } else {
                (
                    Point2d::new(req.end_x_sp, req.end_y_sp),
                    Point2d::new(req.start_x_sp, req.start_y_sp),
                )
            };
            segments.push(resolve_single_slur_segment(
                req.id,
                req.staff_index,
                req.start_system,
                req.kind,
                req.placement,
                s_pt,
                e_pt,
                req.min_height_sp,
                req.max_height_sp,
                false,
                false,
                obstacles,
                config,
            ));
        } else {
            for sys in req.start_system..=req.end_system {
                let (sys_left, sys_right, _) = sys_bounds.get(&sys).copied().ok_or_else(|| {
                    DynamicsSlurError::InvalidSpan {
                        id: req.id,
                        detail: format!("未找到跨行连音线对应的谱行：{sys}"),
                    }
                })?;
                let is_first = sys == req.start_system;
                let is_last = sys == req.end_system;
                let seg_start = if is_first {
                    Point2d::new(req.start_x_sp, req.start_y_sp)
                } else {
                    Point2d::new(sys_left - config.system_break_incoming_sp, req.end_y_sp)
                };
                let seg_end = if is_last {
                    Point2d::new(req.end_x_sp, req.end_y_sp)
                } else {
                    Point2d::new(sys_right + config.system_break_outgoing_sp, req.start_y_sp)
                };
                segments.push(resolve_single_slur_segment(
                    req.id,
                    req.staff_index,
                    sys,
                    req.kind,
                    req.placement,
                    seg_start,
                    seg_end,
                    req.min_height_sp,
                    req.max_height_sp,
                    !is_first,
                    !is_last,
                    obstacles,
                    config,
                ));
            }
        }
    }

    segments.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.staff_index.cmp(&b.staff_index))
            .then_with(|| a.bezier.p0.x.total_cmp(&b.bezier.p0.x))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(segments)
}

fn interpolate_aperture(start: f32, end: f32, t: f32) -> f32 {
    start + (end - start) * t.clamp(0.0, 1.0)
}

pub fn solve_dynamics_and_slurs(
    measures: &[MeasureSpan],
    dynamics: &[DynamicAnchor],
    hairpins: &[HairpinSpan],
    slur_requests: &[SlurRequest],
    obstacles: &[ObstacleBox],
    config: &SlurAvoidanceConfig,
) -> Result<ScoreDynamicsSlurLayout, DynamicsSlurError> {
    validate_config(config)?;
    if measures.is_empty()
        && (!dynamics.is_empty() || !hairpins.is_empty() || !slur_requests.is_empty())
    {
        return Err(DynamicsSlurError::EmptyInput { field: "measures" });
    }
    let m_map = measure_map(measures)?;
    let sys_bounds = system_bounds_map(measures);
    let slurs = solve_slurs(slur_requests, measures, obstacles, config)?;

    let mut seen_dyn = BTreeMap::new();
    let mut raw_dynamics = Vec::with_capacity(dynamics.len());
    for dyn_item in dynamics {
        ensure_finite("dynamic.anchor_x_sp", dyn_item.anchor_x_sp)?;
        ensure_finite("dynamic.custom_y_offset_sp", dyn_item.custom_y_offset_sp)?;
        if seen_dyn.insert(dyn_item.id, ()).is_some() {
            return Err(DynamicsSlurError::DuplicateId {
                kind: "强弱记号",
                id: dyn_item.id,
            });
        }
        let measure = m_map
            .get(&dyn_item.bar_index)
            .ok_or(DynamicsSlurError::UnknownMeasure {
                bar_index: dyn_item.bar_index,
            })?;
        raw_dynamics.push((*dyn_item, measure.system_index, measure.staff_bottom_y_sp()));
    }

    let mut seen_hp = BTreeMap::new();
    let mut raw_hairpins: Vec<HairpinSegment> = Vec::new();
    for hp in hairpins {
        ensure_finite("hairpin.start_x_sp", hp.start_x_sp)?;
        ensure_finite("hairpin.end_x_sp", hp.end_x_sp)?;
        ensure_finite("hairpin.start_aperture_half_sp", hp.start_aperture_half_sp)?;
        ensure_finite("hairpin.end_aperture_half_sp", hp.end_aperture_half_sp)?;
        ensure_finite("hairpin.baseline_offset_sp", hp.baseline_offset_sp)?;
        if hp.start_aperture_half_sp < 0.0 || hp.end_aperture_half_sp < 0.0 {
            return Err(DynamicsSlurError::InvalidSpan {
                id: hp.id,
                detail: "渐强渐弱楔形开口高度不能为负数".to_string(),
            });
        }
        if hp.end_bar < hp.start_bar {
            return Err(DynamicsSlurError::InvalidSpan {
                id: hp.id,
                detail: "结束小节不能小于起始小节".to_string(),
            });
        }
        if hp.start_bar == hp.end_bar && hp.end_tick < hp.start_tick {
            return Err(DynamicsSlurError::InvalidSpan {
                id: hp.id,
                detail: "同小节内结束 tick 不能小于起始 tick".to_string(),
            });
        }
        if seen_hp.insert(hp.id, ()).is_some() {
            return Err(DynamicsSlurError::DuplicateId {
                kind: "渐强渐弱楔形",
                id: hp.id,
            });
        }

        let start_m = m_map
            .get(&hp.start_bar)
            .ok_or(DynamicsSlurError::UnknownMeasure {
                bar_index: hp.start_bar,
            })?;
        let end_m = m_map
            .get(&hp.end_bar)
            .ok_or(DynamicsSlurError::UnknownMeasure {
                bar_index: hp.end_bar,
            })?;

        let (start_ap, end_ap) = match hp.direction {
            HairpinDirection::Crescendo => (
                hp.start_aperture_half_sp.min(hp.end_aperture_half_sp),
                hp.end_aperture_half_sp.max(hp.start_aperture_half_sp),
            ),
            HairpinDirection::Decrescendo => (
                hp.start_aperture_half_sp.max(hp.end_aperture_half_sp),
                hp.end_aperture_half_sp.min(hp.start_aperture_half_sp),
            ),
        };

        if start_m.system_index == end_m.system_index {
            let x_end = hp
                .end_x_sp
                .max(hp.start_x_sp + config.hairpin_min_length_sp);
            let max_half = start_ap.max(end_ap);
            raw_hairpins.push(HairpinSegment {
                id: hp.id,
                staff_index: hp.staff_index,
                system_index: start_m.system_index,
                direction: hp.direction,
                start_bar: hp.start_bar,
                end_bar: hp.end_bar,
                x_start_sp: hp.start_x_sp,
                x_end_sp: x_end,
                y_center_sp: start_m.staff_bottom_y_sp()
                    + config.dynamic_baseline_gap_sp
                    + hp.baseline_offset_sp,
                left_half_height_sp: start_ap,
                right_half_height_sp: end_ap,
                open_left: false,
                open_right: false,
                rect: RectSp::new(hp.start_x_sp, 0.0, x_end - hp.start_x_sp, max_half * 2.0),
                collision_shifted_sp: 0.0,
            });
        } else {
            let sys_count = end_m.system_index - start_m.system_index + 1;
            let mut per_sys_bars: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
            for bar in hp.start_bar..=hp.end_bar {
                if let Some(bm) = m_map.get(&bar) {
                    per_sys_bars
                        .entry(bm.system_index)
                        .and_modify(|entry| {
                            entry.0 = entry.0.min(bar);
                            entry.1 = entry.1.max(bar);
                        })
                        .or_insert((bar, bar));
                }
            }
            for sys in start_m.system_index..=end_m.system_index {
                let (sys_left, sys_right, sys_bottom) =
                    sys_bounds.get(&sys).copied().ok_or_else(|| {
                        DynamicsSlurError::InvalidSpan {
                            id: hp.id,
                            detail: format!("未找到跨行楔形对应的谱行：{sys}"),
                        }
                    })?;
                let (seg_start_bar, seg_end_bar) = per_sys_bars
                    .get(&sys)
                    .copied()
                    .unwrap_or((hp.start_bar, hp.end_bar));
                let is_first = sys == start_m.system_index;
                let is_last = sys == end_m.system_index;
                let x_start = if is_first { hp.start_x_sp } else { sys_left };
                let x_end = if is_last { hp.end_x_sp } else { sys_right }
                    .max(x_start + config.hairpin_min_length_sp);
                let step = sys - start_m.system_index;
                let t0 = step as f32 / sys_count as f32;
                let t1 = (step + 1) as f32 / sys_count as f32;
                let left_half = interpolate_aperture(start_ap, end_ap, t0);
                let right_half = interpolate_aperture(start_ap, end_ap, t1);
                let max_half = left_half.max(right_half);
                raw_hairpins.push(HairpinSegment {
                    id: hp.id,
                    staff_index: hp.staff_index,
                    system_index: sys,
                    direction: hp.direction,
                    start_bar: seg_start_bar,
                    end_bar: seg_end_bar,
                    x_start_sp: x_start,
                    x_end_sp: x_end,
                    y_center_sp: sys_bottom
                        + config.dynamic_baseline_gap_sp
                        + hp.baseline_offset_sp,
                    left_half_height_sp: left_half,
                    right_half_height_sp: right_half,
                    open_left: !is_first,
                    open_right: !is_last,
                    rect: RectSp::new(x_start, 0.0, x_end - x_start, max_half * 2.0),
                    collision_shifted_sp: 0.0,
                });
            }
        }
    }

    let mut system_baselines: BTreeMap<(u8, u32), f32> = BTreeMap::new();
    let mut base_y_by_key: BTreeMap<(u8, u32), f32> = BTreeMap::new();

    for &(dyn_item, sys, staff_bottom) in &raw_dynamics {
        let key = (dyn_item.staff_index, sys);
        let base_y = staff_bottom + config.dynamic_baseline_gap_sp;
        base_y_by_key
            .entry(key)
            .and_modify(|v| *v = v.max(base_y))
            .or_insert(base_y);
        system_baselines
            .entry(key)
            .and_modify(|v| *v = v.max(base_y))
            .or_insert(base_y);
    }
    for hp in &raw_hairpins {
        let key = (hp.staff_index, hp.system_index);
        let sys_bottom = sys_bounds
            .get(&hp.system_index)
            .map(|v| v.2)
            .unwrap_or(DEFAULT_STAFF_HEIGHT_SP);
        let base_y = sys_bottom + config.dynamic_baseline_gap_sp;
        base_y_by_key
            .entry(key)
            .and_modify(|v| *v = v.max(base_y))
            .or_insert(base_y);
        system_baselines
            .entry(key)
            .and_modify(|v| *v = v.max(base_y))
            .or_insert(base_y);
    }

    for (&(staff_idx, sys_idx), baseline_y) in &mut system_baselines {
        let initial_y = *baseline_y;
        let max_y = initial_y + config.max_dynamic_drop_sp;
        let half_dyn_h = config.dynamic_height_sp * 0.5;
        let mut required_top = *baseline_y - half_dyn_h;

        for obs in obstacles {
            if obs.staff_index != staff_idx || obs.system_index != sys_idx {
                continue;
            }
            if matches!(obs.kind, ObstacleKind::StaffLine) {
                continue;
            }
            let pad = match obs.kind {
                ObstacleKind::Stem | ObstacleKind::FlagOrBeam => config.stem_clearance_sp,
                ObstacleKind::Notehead | ObstacleKind::Accidental => config.notehead_clearance_sp,
                _ => config.staff_line_clearance_sp,
            };
            let obs_bottom = obs.rect.bottom() + pad;
            if obs_bottom > required_top {
                required_top = obs_bottom;
            }
        }
        for slur in &slurs {
            if slur.staff_index == staff_idx
                && slur.system_index == sys_idx
                && matches!(slur.placement, SlurPlacement::Below)
            {
                let slur_bottom = slur.bounding_rect.bottom() + config.notehead_clearance_sp;
                if slur_bottom > required_top {
                    required_top = slur_bottom;
                }
            }
        }
        *baseline_y = (required_top + half_dyn_h).clamp(initial_y, max_y);
    }

    let mut placed_dynamics: Vec<PlacedDynamic> = Vec::with_capacity(raw_dynamics.len());
    for (dyn_item, sys_idx, _) in raw_dynamics {
        let key = (dyn_item.staff_index, sys_idx);
        let initial_y = base_y_by_key
            .get(&key)
            .copied()
            .unwrap_or(DEFAULT_STAFF_HEIGHT_SP + config.dynamic_baseline_gap_sp);
        let baseline_y = system_baselines.get(&key).copied().unwrap_or(initial_y);
        let y_sp = baseline_y + dyn_item.custom_y_offset_sp;
        let w = dyn_item.level.estimated_width_sp();
        let h = config.dynamic_height_sp;
        let rect = RectSp::new(dyn_item.anchor_x_sp - w * 0.5, y_sp - h * 0.5, w, h);
        placed_dynamics.push(PlacedDynamic {
            id: dyn_item.id,
            staff_index: dyn_item.staff_index,
            bar_index: dyn_item.bar_index,
            system_index: sys_idx,
            x_sp: dyn_item.anchor_x_sp,
            y_sp,
            rect,
            level: dyn_item.level,
            symbol: dyn_item.level.symbol(),
            collision_shifted_sp: (baseline_y - initial_y).max(0.0),
        });
    }
    placed_dynamics.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.staff_index.cmp(&b.staff_index))
            .then_with(|| a.x_sp.total_cmp(&b.x_sp))
            .then_with(|| a.id.cmp(&b.id))
    });

    for hp in &mut raw_hairpins {
        let key = (hp.staff_index, hp.system_index);
        let initial_y = base_y_by_key.get(&key).copied().unwrap_or(hp.y_center_sp);
        let baseline_y = system_baselines.get(&key).copied().unwrap_or(initial_y);
        let y_center = baseline_y + (hp.y_center_sp - initial_y);

        for dyn_item in &placed_dynamics {
            if dyn_item.staff_index != hp.staff_index || dyn_item.system_index != hp.system_index {
                continue;
            }
            let dyn_pad = config.dynamic_hairpin_gap_sp;
            if dyn_item.rect.center_x() <= hp.x_start_sp + 0.5
                && hp.x_start_sp < dyn_item.rect.right() + dyn_pad
            {
                hp.x_start_sp = dyn_item.rect.right() + dyn_pad;
            } else if dyn_item.rect.center_x() >= hp.x_end_sp - 0.5
                && hp.x_end_sp > dyn_item.rect.x - dyn_pad
            {
                hp.x_end_sp = dyn_item.rect.x - dyn_pad;
            }
        }
        if hp.x_end_sp < hp.x_start_sp + config.hairpin_min_length_sp {
            hp.x_end_sp = hp.x_start_sp + config.hairpin_min_length_sp;
        }
        let max_half = hp.left_half_height_sp.max(hp.right_half_height_sp);
        hp.y_center_sp = y_center;
        hp.rect = RectSp::new(
            hp.x_start_sp,
            y_center - max_half,
            hp.x_end_sp - hp.x_start_sp,
            max_half * 2.0,
        );
        hp.collision_shifted_sp = (baseline_y - initial_y).max(0.0);
    }

    raw_hairpins.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.staff_index.cmp(&b.staff_index))
            .then_with(|| a.x_start_sp.total_cmp(&b.x_start_sp))
            .then_with(|| a.id.cmp(&b.id))
    });

    Ok(ScoreDynamicsSlurLayout {
        slurs,
        dynamics: placed_dynamics,
        hairpins: raw_hairpins,
        system_baselines,
    })
}

#[cfg(test)]
mod tests;
