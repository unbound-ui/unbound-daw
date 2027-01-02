use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_NESTING_DEPTH: usize = 6;
const DEFAULT_BASE_CLEARANCE_SP: f64 = 1.0;
const DEFAULT_LEVEL_STEP_SP: f64 = 1.25;
const DEFAULT_HOOK_LENGTH_SP: f64 = 0.75;
const DEFAULT_BRACKET_THICKNESS_SP: f64 = 0.14;
const DEFAULT_NUMBER_GAP_SP: f64 = 1.2;
const DEFAULT_MIN_SPAN_FOR_GAP_SP: f64 = 2.4;
const DEFAULT_MAX_ABS_SLOPE: f64 = 0.35;
const DEFAULT_MIN_SIBLING_GAP_SP: f64 = 0.25;
const DEFAULT_HORIZONTAL_INSET_SP: f64 = 0.0;
const FLOAT_EPS: f64 = 1e-9;

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rational {
    pub num: u64,
    pub den: u64,
}

impl Rational {
    pub fn new(num: u64, den: u64) -> Result<Self, TupletError> {
        if num == 0 || den == 0 {
            return Err(TupletError::InvalidRatio { num, den });
        }
        let g = gcd_u64(num, den);
        Ok(Self {
            num: num / g,
            den: den / g,
        })
    }

    pub fn one() -> Self {
        Self { num: 1, den: 1 }
    }

    pub fn reciprocal(self) -> Self {
        Self {
            num: self.den,
            den: self.num,
        }
    }

    pub fn mul_checked(self, rhs: Self) -> Result<Self, TupletError> {
        let raw_num = u128::from(self.num).checked_mul(u128::from(rhs.num));
        let raw_den = u128::from(self.den).checked_mul(u128::from(rhs.den));
        let (n128, d128) = match (raw_num, raw_den) {
            (Some(n), Some(d)) if n > 0 && d > 0 => (n, d),
            _ => return Err(TupletError::ArithmeticOverflow),
        };
        let g = gcd_u128(n128, d128);
        let rn = n128 / g;
        let rd = d128 / g;
        let num = u64::try_from(rn).map_err(|_| TupletError::ArithmeticOverflow)?;
        let den = u64::try_from(rd).map_err(|_| TupletError::ArithmeticOverflow)?;
        Ok(Self { num, den })
    }

    pub fn apply_to_ticks(self, ticks: u64) -> Result<u64, TupletError> {
        let scaled = u128::from(ticks)
            .checked_mul(u128::from(self.num))
            .ok_or(TupletError::ArithmeticOverflow)?;
        let out = scaled / u128::from(self.den);
        u64::try_from(out).map_err(|_| TupletError::ArithmeticOverflow)
    }

    pub fn as_f64(self) -> f64 {
        (self.num as f64) / (self.den as f64)
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketPlacement {
    AboveStaff,
    BelowStaff,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketVisibility {
    Always,
    OmitWhenBeamed,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioDisplayFormat {
    ActualOnly,
    ActualOverNormal,
    ActualColonNormal,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketStyle {
    SquareHook,
    Slur,
    FlatLine,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TupletError {
    InvalidConfig {
        field: String,
    },
    DuplicateNodeId {
        id: u64,
    },
    MissingParent {
        id: u64,
        parent_id: u64,
    },
    CycleDetected {
        id: u64,
    },
    MaxNestingDepthExceeded {
        id: u64,
        depth: usize,
        limit: usize,
    },
    InvalidRatio {
        num: u64,
        den: u64,
    },
    InvalidTickSpan {
        id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    ChildOutsideParentSpan {
        id: u64,
        parent_id: u64,
    },
    NonFiniteGeometry {
        id: u64,
    },
    InvalidHorizontalSpan {
        id: u64,
        start_x_sp: f64,
        end_x_sp: f64,
    },
    ArithmeticOverflow,
}

impl fmt::Display for TupletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field } => {
                write!(f, "连音排版配置项无效：{}", field)
            }
            Self::DuplicateNodeId { id } => {
                write!(f, "连音节点标识重复：{}", id)
            }
            Self::MissingParent { id, parent_id } => {
                write!(f, "连音节点 {} 引用的父节点 {} 不存在", id, parent_id)
            }
            Self::CycleDetected { id } => {
                write!(f, "嵌套连音结构存在循环引用，节点：{}", id)
            }
            Self::MaxNestingDepthExceeded { id, depth, limit } => {
                write!(f, "连音节点 {} 的嵌套深度 {} 超过上限 {}", id, depth, limit)
            }
            Self::InvalidRatio { num, den } => {
                write!(f, "连音比例无效：{}:{}", num, den)
            }
            Self::InvalidTickSpan {
                id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "连音节点 {} 的时值区间无效：{}..{}",
                    id, start_tick, end_tick
                )
            }
            Self::ChildOutsideParentSpan { id, parent_id } => {
                write!(
                    f,
                    "子连音节点 {} 的时值区间超出父连音节点 {} 范围",
                    id, parent_id
                )
            }
            Self::NonFiniteGeometry { id } => {
                write!(f, "连音节点 {} 包含非有限几何坐标", id)
            }
            Self::InvalidHorizontalSpan {
                id,
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "连音节点 {} 的水平跨度无效：{}..{}",
                    id, start_x_sp, end_x_sp
                )
            }
            Self::ArithmeticOverflow => {
                write!(f, "连音比例有理数运算发生溢出")
            }
        }
    }
}

impl std::error::Error for TupletError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletNodeSpec {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub actual_notes: u64,
    pub normal_notes: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub anchor_y_sp: f64,
    pub end_anchor_y_sp: f64,
    pub has_matching_beam: bool,
    pub placement: BracketPlacement,
    pub visibility: BracketVisibility,
    pub ratio_format: RatioDisplayFormat,
    pub style: BracketStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletLayoutConfig {
    pub max_nesting_depth: usize,
    pub base_clearance_sp: f64,
    pub level_step_sp: f64,
    pub hook_length_sp: f64,
    pub bracket_thickness_sp: f64,
    pub number_gap_sp: f64,
    pub min_span_for_gap_sp: f64,
    pub max_abs_slope: f64,
    pub min_sibling_gap_sp: f64,
    pub horizontal_inset_sp: f64,
}

impl Default for TupletLayoutConfig {
    fn default() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            base_clearance_sp: DEFAULT_BASE_CLEARANCE_SP,
            level_step_sp: DEFAULT_LEVEL_STEP_SP,
            hook_length_sp: DEFAULT_HOOK_LENGTH_SP,
            bracket_thickness_sp: DEFAULT_BRACKET_THICKNESS_SP,
            number_gap_sp: DEFAULT_NUMBER_GAP_SP,
            min_span_for_gap_sp: DEFAULT_MIN_SPAN_FOR_GAP_SP,
            max_abs_slope: DEFAULT_MAX_ABS_SLOPE,
            min_sibling_gap_sp: DEFAULT_MIN_SIBLING_GAP_SP,
            horizontal_inset_sp: DEFAULT_HORIZONTAL_INSET_SP,
        }
    }
}

impl TupletLayoutConfig {
    pub fn validate(&self) -> Result<(), TupletError> {
        if self.max_nesting_depth == 0 {
            return Err(TupletError::InvalidConfig {
                field: "max_nesting_depth".to_string(),
            });
        }
        if !self.base_clearance_sp.is_finite() || self.base_clearance_sp < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "base_clearance_sp".to_string(),
            });
        }
        if !self.level_step_sp.is_finite() || self.level_step_sp <= 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "level_step_sp".to_string(),
            });
        }
        if !self.hook_length_sp.is_finite() || self.hook_length_sp < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "hook_length_sp".to_string(),
            });
        }
        if !self.bracket_thickness_sp.is_finite() || self.bracket_thickness_sp <= 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "bracket_thickness_sp".to_string(),
            });
        }
        if !self.number_gap_sp.is_finite() || self.number_gap_sp < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "number_gap_sp".to_string(),
            });
        }
        if !self.min_span_for_gap_sp.is_finite() || self.min_span_for_gap_sp < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "min_span_for_gap_sp".to_string(),
            });
        }
        if !self.max_abs_slope.is_finite() || self.max_abs_slope < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "max_abs_slope".to_string(),
            });
        }
        if !self.min_sibling_gap_sp.is_finite() || self.min_sibling_gap_sp < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "min_sibling_gap_sp".to_string(),
            });
        }
        if !self.horizontal_inset_sp.is_finite() || self.horizontal_inset_sp < 0.0 {
            return Err(TupletError::InvalidConfig {
                field: "horizontal_inset_sp".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletNodeLayout {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub depth: usize,
    pub stack_tier: usize,
    pub local_ratio: Rational,
    pub effective_time_scale: Rational,
    pub effective_ratio_label: String,
    pub resolved_placement: BracketPlacement,
    pub show_bracket: bool,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub slope: f64,
    pub hook_length_sp: f64,
    pub left_segment: Option<(f64, f64)>,
    pub right_segment: Option<(f64, f64)>,
    pub label_center_x_sp: f64,
    pub label_center_y_sp: f64,
    pub bracket_thickness_sp: f64,
    pub span_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletLayoutPlan {
    pub nodes: BTreeMap<u64, TupletNodeLayout>,
    pub roots: Vec<u64>,
    pub children: BTreeMap<u64, Vec<u64>>,
    pub max_depth: usize,
    pub collision_adjustments: usize,
    pub sibling_conflicts: Vec<(u64, u64)>,
}

impl TupletLayoutPlan {
    pub fn node(&self, id: u64) -> Option<&TupletNodeLayout> {
        self.nodes.get(&id)
    }

    pub fn effective_duration_ticks(
        &self,
        id: u64,
        nominal_ticks: u64,
    ) -> Result<u64, TupletError> {
        match self.nodes.get(&id) {
            Some(layout) => layout.effective_time_scale.apply_to_ticks(nominal_ticks),
            None => Err(TupletError::MissingParent { id, parent_id: id }),
        }
    }

    pub fn has_vertical_overlap(&self, a_id: u64, b_id: u64, min_clearance_sp: f64) -> bool {
        let (Some(a), Some(b)) = (self.nodes.get(&a_id), self.nodes.get(&b_id)) else {
            return false;
        };
        if !a.show_bracket || !b.show_bracket {
            return false;
        }
        if a.resolved_placement != b.resolved_placement {
            return false;
        }
        let overlap_start = a.start_x_sp.max(b.start_x_sp);
        let overlap_end = a.end_x_sp.min(b.end_x_sp);
        if overlap_end <= overlap_start + FLOAT_EPS {
            return false;
        }
        let mid_x = 0.5 * (overlap_start + overlap_end);
        for x in [overlap_start, mid_x, overlap_end] {
            let ya = interpolate_y(a, x);
            let yb = interpolate_y(b, x);
            if (ya - yb).abs() + FLOAT_EPS < min_clearance_sp {
                return true;
            }
        }
        false
    }
}

fn interpolate_y(layout: &TupletNodeLayout, x: f64) -> f64 {
    let span = layout.end_x_sp - layout.start_x_sp;
    if span <= FLOAT_EPS {
        return layout.start_y_sp;
    }
    let t = ((x - layout.start_x_sp) / span).clamp(0.0, 1.0);
    layout.start_y_sp + t * (layout.end_y_sp - layout.start_y_sp)
}

fn format_ratio_label(ratio: Rational, fmt_mode: RatioDisplayFormat) -> String {
    match fmt_mode {
        RatioDisplayFormat::ActualOnly => ratio.num.to_string(),
        RatioDisplayFormat::ActualOverNormal => format!("{}/{}", ratio.num, ratio.den),
        RatioDisplayFormat::ActualColonNormal => format!("{}:{}", ratio.num, ratio.den),
        RatioDisplayFormat::Hidden => String::new(),
    }
}

fn resolve_placement(
    spec: &TupletNodeSpec,
    parent_placement: Option<BracketPlacement>,
) -> BracketPlacement {
    match spec.placement {
        BracketPlacement::AboveStaff => BracketPlacement::AboveStaff,
        BracketPlacement::BelowStaff => BracketPlacement::BelowStaff,
        BracketPlacement::Auto => {
            if let Some(pp) = parent_placement {
                pp
            } else {
                let mid_y = 0.5 * (spec.anchor_y_sp + spec.end_anchor_y_sp);
                if mid_y >= 0.0 {
                    BracketPlacement::AboveStaff
                } else {
                    BracketPlacement::BelowStaff
                }
            }
        }
    }
}

fn should_show_bracket(spec: &TupletNodeSpec) -> bool {
    match spec.visibility {
        BracketVisibility::Always => true,
        BracketVisibility::OmitWhenBeamed => !spec.has_matching_beam,
        BracketVisibility::Hidden => false,
    }
}

fn compute_depths(
    specs_by_id: &BTreeMap<u64, &TupletNodeSpec>,
    max_depth_limit: usize,
) -> Result<BTreeMap<u64, usize>, TupletError> {
    let mut depths: BTreeMap<u64, usize> = BTreeMap::new();
    for (&id, &spec) in specs_by_id {
        if depths.contains_key(&id) {
            continue;
        }
        let mut chain: Vec<u64> = Vec::new();
        let mut visiting: BTreeSet<u64> = BTreeSet::new();
        let mut cursor = Some(spec.id);
        let mut base_depth: usize = 0;

        while let Some(curr_id) = cursor {
            if let Some(&known_depth) = depths.get(&curr_id) {
                base_depth = known_depth + 1;
                break;
            }
            if !visiting.insert(curr_id) {
                return Err(TupletError::CycleDetected { id: curr_id });
            }
            chain.push(curr_id);
            let node = specs_by_id[&curr_id];
            cursor = node.parent_id;
        }

        for (offset, node_id) in chain.into_iter().rev().enumerate() {
            let depth = base_depth + offset;
            if depth > max_depth_limit {
                return Err(TupletError::MaxNestingDepthExceeded {
                    id: node_id,
                    depth,
                    limit: max_depth_limit,
                });
            }
            depths.insert(node_id, depth);
        }
    }
    Ok(depths)
}

fn order_by_depth_asc(depths: &BTreeMap<u64, usize>) -> Vec<u64> {
    let mut items: Vec<(usize, u64)> = depths.iter().map(|(&id, &d)| (d, id)).collect();
    items.sort_unstable();
    items.into_iter().map(|(_, id)| id).collect()
}

fn compute_effective_scale_chain(
    id: u64,
    specs_by_id: &BTreeMap<u64, &TupletNodeSpec>,
    local_ratios: &BTreeMap<u64, Rational>,
    cache: &mut BTreeMap<u64, Rational>,
) -> Result<Rational, TupletError> {
    if let Some(&cached) = cache.get(&id) {
        return Ok(cached);
    }
    let spec = specs_by_id[&id];
    let local_scale = local_ratios[&id].reciprocal();
    let effective = match spec.parent_id {
        Some(pid) => {
            let parent_scale =
                compute_effective_scale_chain(pid, specs_by_id, local_ratios, cache)?;
            parent_scale.mul_checked(local_scale)?
        }
        None => local_scale,
    };
    cache.insert(id, effective);
    Ok(effective)
}

fn compute_stack_tiers(
    ordered_ids: &[u64],
    children_map: &BTreeMap<u64, Vec<u64>>,
    placements: &BTreeMap<u64, BracketPlacement>,
) -> BTreeMap<u64, usize> {
    let mut tiers: BTreeMap<u64, usize> = BTreeMap::new();
    for &id in ordered_ids.iter().rev() {
        let my_side = placements[&id];
        let mut tier: usize = 0;
        if let Some(child_ids) = children_map.get(&id) {
            for &cid in child_ids {
                if placements[&cid] == my_side {
                    let child_tier = tiers.get(&cid).copied().unwrap_or(0);
                    tier = tier.max(child_tier + 1);
                }
            }
        }
        tiers.insert(id, tier);
    }
    tiers
}

fn build_segments(
    start_x_sp: f64,
    end_x_sp: f64,
    show_bracket: bool,
    has_label: bool,
    config: &TupletLayoutConfig,
) -> (Option<(f64, f64)>, Option<(f64, f64)>) {
    if !show_bracket {
        return (None, None);
    }
    let span = end_x_sp - start_x_sp;
    if !has_label || span < config.min_span_for_gap_sp || config.number_gap_sp <= FLOAT_EPS {
        return (Some((start_x_sp, end_x_sp)), None);
    }
    let mid_x = 0.5 * (start_x_sp + end_x_sp);
    let half_gap = 0.5 * config.number_gap_sp;
    let left_end = mid_x - half_gap;
    let right_start = mid_x + half_gap;
    if left_end <= start_x_sp + FLOAT_EPS || right_start >= end_x_sp - FLOAT_EPS {
        return (Some((start_x_sp, end_x_sp)), None);
    }
    (Some((start_x_sp, left_end)), Some((right_start, end_x_sp)))
}

fn detect_sibling_conflicts(
    siblings: &[u64],
    nodes: &BTreeMap<u64, TupletNodeLayout>,
    min_gap: f64,
) -> Vec<(u64, u64)> {
    let mut visible: Vec<(f64, f64, u64, BracketPlacement)> = siblings
        .iter()
        .filter_map(|id| {
            let n = nodes.get(id)?;
            if !n.show_bracket {
                return None;
            }
            Some((n.start_x_sp, n.end_x_sp, n.id, n.resolved_placement))
        })
        .collect();
    let side_ord = |p: BracketPlacement| match p {
        BracketPlacement::AboveStaff => 0u8,
        BracketPlacement::BelowStaff => 1u8,
        BracketPlacement::Auto => 2u8,
    };
    visible.sort_by(|a, b| {
        side_ord(a.3)
            .cmp(&side_ord(b.3))
            .then_with(|| a.0.total_cmp(&b.0))
            .then_with(|| a.2.cmp(&b.2))
    });
    let mut conflicts: Vec<(u64, u64)> = Vec::new();
    for pair in visible.windows(2) {
        let prev = pair[0];
        let next = pair[1];
        if prev.3 == next.3 && next.0 + FLOAT_EPS < prev.1 + min_gap {
            conflicts.push((prev.2, next.2));
        }
    }
    conflicts
}

pub fn compute_nested_tuplet_layout(
    specs: &[TupletNodeSpec],
    config: &TupletLayoutConfig,
) -> Result<TupletLayoutPlan, TupletError> {
    config.validate()?;

    let mut specs_by_id: BTreeMap<u64, &TupletNodeSpec> = BTreeMap::new();
    let mut local_ratios: BTreeMap<u64, Rational> = BTreeMap::new();

    for spec in specs {
        if specs_by_id.insert(spec.id, spec).is_some() {
            return Err(TupletError::DuplicateNodeId { id: spec.id });
        }
        let ratio = Rational::new(spec.actual_notes, spec.normal_notes)?;
        local_ratios.insert(spec.id, ratio);
        if spec.end_tick <= spec.start_tick {
            return Err(TupletError::InvalidTickSpan {
                id: spec.id,
                start_tick: spec.start_tick,
                end_tick: spec.end_tick,
            });
        }
        if !spec.start_x_sp.is_finite()
            || !spec.end_x_sp.is_finite()
            || !spec.anchor_y_sp.is_finite()
            || !spec.end_anchor_y_sp.is_finite()
        {
            return Err(TupletError::NonFiniteGeometry { id: spec.id });
        }
        let adj_start = spec.start_x_sp + config.horizontal_inset_sp;
        let adj_end = spec.end_x_sp - config.horizontal_inset_sp;
        if adj_end <= adj_start + FLOAT_EPS {
            return Err(TupletError::InvalidHorizontalSpan {
                id: spec.id,
                start_x_sp: spec.start_x_sp,
                end_x_sp: spec.end_x_sp,
            });
        }
    }

    let mut roots: Vec<u64> = Vec::new();
    let mut children: BTreeMap<u64, Vec<u64>> = BTreeMap::new();

    for (&id, &spec) in &specs_by_id {
        match spec.parent_id {
            Some(pid) => {
                let parent = specs_by_id
                    .get(&pid)
                    .ok_or(TupletError::MissingParent { id, parent_id: pid })?;
                if spec.start_tick < parent.start_tick || spec.end_tick > parent.end_tick {
                    return Err(TupletError::ChildOutsideParentSpan { id, parent_id: pid });
                }
                children.entry(pid).or_default().push(id);
            }
            None => roots.push(id),
        }
    }

    for list in children.values_mut() {
        list.sort_by_key(|cid| (specs_by_id[cid].start_tick, *cid));
    }
    roots.sort_by_key(|rid| (specs_by_id[rid].start_tick, *rid));

    let depths = compute_depths(&specs_by_id, config.max_nesting_depth)?;
    let ordered_ids = order_by_depth_asc(&depths);
    let max_depth = depths.values().copied().max().unwrap_or(0);

    let mut placements: BTreeMap<u64, BracketPlacement> = BTreeMap::new();
    for &id in &ordered_ids {
        let spec = specs_by_id[&id];
        let parent_p = spec.parent_id.and_then(|pid| placements.get(&pid).copied());
        placements.insert(id, resolve_placement(spec, parent_p));
    }

    let mut scale_cache: BTreeMap<u64, Rational> = BTreeMap::new();
    for &id in &ordered_ids {
        compute_effective_scale_chain(id, &specs_by_id, &local_ratios, &mut scale_cache)?;
    }

    let stack_tiers = compute_stack_tiers(&ordered_ids, &children, &placements);

    let mut nodes: BTreeMap<u64, TupletNodeLayout> = BTreeMap::new();
    let mut collision_adjustments: usize = 0;

    for &id in ordered_ids.iter().rev() {
        let spec = specs_by_id[&id];
        let depth = depths[&id];
        let stack_tier = stack_tiers[&id];
        let local_ratio = local_ratios[&id];
        let effective_time_scale = scale_cache[&id];
        let resolved_placement = placements[&id];
        let show_bracket = should_show_bracket(spec);
        let effective_ratio_label = format_ratio_label(local_ratio, spec.ratio_format);

        let start_x_sp = spec.start_x_sp + config.horizontal_inset_sp;
        let end_x_sp = spec.end_x_sp - config.horizontal_inset_sp;
        let span_x = end_x_sp - start_x_sp;

        let raw_slope = (spec.end_anchor_y_sp - spec.anchor_y_sp) / span_x;
        let slope = raw_slope.clamp(-config.max_abs_slope, config.max_abs_slope);
        let mid_anchor_y = 0.5 * (spec.anchor_y_sp + spec.end_anchor_y_sp);
        let half_rise = 0.5 * slope * span_x;

        let sign = match resolved_placement {
            BracketPlacement::AboveStaff | BracketPlacement::Auto => 1.0,
            BracketPlacement::BelowStaff => -1.0,
        };
        let tier_offset = config.base_clearance_sp + (stack_tier as f64) * config.level_step_sp;

        let mut start_y_sp = mid_anchor_y - half_rise + sign * tier_offset;
        let mut end_y_sp = mid_anchor_y + half_rise + sign * tier_offset;

        if let Some(child_ids) = children.get(&id) {
            let mut required_shift = 0.0_f64;
            for &cid in child_ids {
                if let Some(child_layout) = nodes.get(&cid) {
                    if !child_layout.show_bracket
                        || child_layout.resolved_placement != resolved_placement
                    {
                        continue;
                    }
                    for sample_x in [
                        child_layout.start_x_sp,
                        0.5 * (child_layout.start_x_sp + child_layout.end_x_sp),
                        child_layout.end_x_sp,
                    ] {
                        let t = ((sample_x - start_x_sp) / span_x).clamp(0.0, 1.0);
                        let parent_y = start_y_sp + t * (end_y_sp - start_y_sp);
                        let child_y = interpolate_y(child_layout, sample_x);
                        let clearance = (parent_y - child_y) * sign;
                        if clearance + FLOAT_EPS < config.level_step_sp {
                            required_shift = required_shift.max(config.level_step_sp - clearance);
                        }
                    }
                }
            }
            if required_shift > FLOAT_EPS {
                start_y_sp += sign * required_shift;
                end_y_sp += sign * required_shift;
                collision_adjustments += 1;
            }
        }

        let hook_length_sp = match spec.style {
            BracketStyle::SquareHook => -sign * config.hook_length_sp,
            BracketStyle::Slur | BracketStyle::FlatLine => 0.0,
        };

        let (left_segment, right_segment) = build_segments(
            start_x_sp,
            end_x_sp,
            show_bracket,
            !effective_ratio_label.is_empty(),
            config,
        );

        let label_center_x_sp = 0.5 * (start_x_sp + end_x_sp);
        let label_center_y_sp = 0.5 * (start_y_sp + end_y_sp);
        let span_ticks = spec.end_tick - spec.start_tick;

        nodes.insert(
            id,
            TupletNodeLayout {
                id,
                parent_id: spec.parent_id,
                depth,
                stack_tier,
                local_ratio,
                effective_time_scale,
                effective_ratio_label,
                resolved_placement,
                show_bracket,
                start_x_sp,
                end_x_sp,
                start_y_sp,
                end_y_sp,
                slope,
                hook_length_sp,
                left_segment,
                right_segment,
                label_center_x_sp,
                label_center_y_sp,
                bracket_thickness_sp: config.bracket_thickness_sp,
                span_ticks,
            },
        );
    }

    let mut sibling_conflicts: Vec<(u64, u64)> =
        detect_sibling_conflicts(&roots, &nodes, config.min_sibling_gap_sp);
    for child_ids in children.values() {
        sibling_conflicts.extend(detect_sibling_conflicts(
            child_ids,
            &nodes,
            config.min_sibling_gap_sp,
        ));
    }

    Ok(TupletLayoutPlan {
        nodes,
        roots,
        children,
        max_depth,
        collision_adjustments,
        sibling_conflicts,
    })
}

#[cfg(test)]
mod tests;
