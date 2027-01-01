use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const MAX_RATIO_VALUE: u32 = 64;
const MAX_NESTING_DEPTH: u32 = 6;
const DEFAULT_MIN_SLOPE: f64 = -0.25;
const DEFAULT_MAX_SLOPE: f64 = 0.25;
const DEFAULT_GAP_SP: f64 = 0.75;
const DEFAULT_NESTED_STEP_SP: f64 = 1.6;
const DEFAULT_HOOK_LENGTH_SP: f64 = 0.8;
const DEFAULT_LABEL_PADDING_SP: f64 = 0.4;
const DEFAULT_MIN_SPAN_SP: f64 = 1.5;
const DEFAULT_FLAT_THRESHOLD_SP: f64 = 0.15;
const DEFAULT_LABEL_CHAR_WIDTH_SP: f64 = 0.75;
const DEFAULT_LABEL_HEIGHT_SP: f64 = 1.25;
const COLLISION_EPSILON: f64 = 1e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum TupletRatioLayoutError {
    ZeroRatioValue {
        actual: u32,
        normal: u32,
    },
    RatioOutOfRange {
        actual: u32,
        normal: u32,
        limit: u32,
    },
    ZeroBaseTicks,
    TicksOverflow,
    MaxNestingExceeded {
        depth: u32,
        limit: u32,
    },
    InconsistentNestingDepth {
        node_id: u32,
        expected: u32,
        actual: u32,
    },
    DuplicateNodeId {
        node_id: u32,
    },
    InvalidSlopeBounds {
        min_slope: f64,
        max_slope: f64,
    },
    NonFiniteConfigValue {
        field: &'static str,
    },
    NegativeConfigValue {
        field: &'static str,
    },
    NonFiniteCoordinate {
        label: &'static str,
    },
    SpanTooNarrow {
        span_sp: f64,
        min_span_sp: f64,
    },
    InvalidObstacleBox {
        index: usize,
    },
}

impl TupletRatioLayoutError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroRatioValue { actual, normal } => {
                format!("连音符比例不能包含零：{actual}:{normal}")
            }
            Self::RatioOutOfRange {
                actual,
                normal,
                limit,
            } => {
                format!("连音符比例超出允许范围 1..={limit}：{actual}:{normal}")
            }
            Self::ZeroBaseTicks => "基准时值刻度数必须大于零".to_string(),
            Self::TicksOverflow => "连音符时值折算发生整数溢出".to_string(),
            Self::MaxNestingExceeded { depth, limit } => {
                format!("嵌套连音符层级 {depth} 超过最大允许深度 {limit}")
            }
            Self::InconsistentNestingDepth {
                node_id,
                expected,
                actual,
            } => {
                format!("连音符节点 {node_id} 的嵌套深度不一致：期望 {expected}，实际 {actual}")
            }
            Self::DuplicateNodeId { node_id } => {
                format!("嵌套连音符树存在重复节点编号：{node_id}")
            }
            Self::InvalidSlopeBounds {
                min_slope,
                max_slope,
            } => {
                format!("括号斜率上下限无效：最小 {min_slope} 不能大于最大 {max_slope}")
            }
            Self::NonFiniteConfigValue { field } => {
                format!("排版配置参数 {field} 必须为有限实数")
            }
            Self::NegativeConfigValue { field } => {
                format!("排版配置参数 {field} 不能为负数")
            }
            Self::NonFiniteCoordinate { label } => {
                format!("坐标参数 {label} 必须为有限实数")
            }
            Self::SpanTooNarrow {
                span_sp,
                min_span_sp,
            } => {
                format!("连音符水平跨度 {span_sp} 小于最小跨度 {min_span_sp}")
            }
            Self::InvalidObstacleBox { index } => {
                format!("第 {index} 个避让障碍包围盒几何范围无效")
            }
        }
    }
}

impl fmt::Display for TupletRatioLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TupletRatioLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TupletRatio {
    pub actual_notes: u32,
    pub normal_notes: u32,
}

impl TupletRatio {
    pub fn new(actual_notes: u32, normal_notes: u32) -> Result<Self, TupletRatioLayoutError> {
        let ratio = Self {
            actual_notes,
            normal_notes,
        };
        ratio.validate()?;
        Ok(ratio)
    }

    pub fn triplet() -> Self {
        Self {
            actual_notes: 3,
            normal_notes: 2,
        }
    }

    pub fn quintuplet() -> Self {
        Self {
            actual_notes: 5,
            normal_notes: 4,
        }
    }

    pub fn septuplet() -> Self {
        Self {
            actual_notes: 7,
            normal_notes: 4,
        }
    }

    pub fn duplet() -> Self {
        Self {
            actual_notes: 2,
            normal_notes: 3,
        }
    }

    pub fn quadruplet() -> Self {
        Self {
            actual_notes: 4,
            normal_notes: 3,
        }
    }

    pub fn sextuplet() -> Self {
        Self {
            actual_notes: 6,
            normal_notes: 4,
        }
    }

    pub fn validate(&self) -> Result<(), TupletRatioLayoutError> {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return Err(TupletRatioLayoutError::ZeroRatioValue {
                actual: self.actual_notes,
                normal: self.normal_notes,
            });
        }
        if self.actual_notes > MAX_RATIO_VALUE || self.normal_notes > MAX_RATIO_VALUE {
            return Err(TupletRatioLayoutError::RatioOutOfRange {
                actual: self.actual_notes,
                normal: self.normal_notes,
                limit: MAX_RATIO_VALUE,
            });
        }
        Ok(())
    }

    pub fn simplified(&self) -> Result<Self, TupletRatioLayoutError> {
        self.validate()?;
        let divisor = gcd_u32(self.actual_notes, self.normal_notes);
        Ok(Self {
            actual_notes: self.actual_notes / divisor,
            normal_notes: self.normal_notes / divisor,
        })
    }

    pub fn is_simplified(&self) -> bool {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return false;
        }
        gcd_u32(self.actual_notes, self.normal_notes) == 1
    }

    pub fn is_redundant(&self) -> bool {
        self.actual_notes > 0 && self.actual_notes == self.normal_notes
    }

    pub fn is_standard_simple_ratio(&self) -> bool {
        matches!(
            (self.actual_notes, self.normal_notes),
            (2, 3) | (3, 2) | (4, 3) | (5, 4) | (6, 4) | (7, 4) | (5, 8) | (7, 8)
        )
    }

    pub fn scale_factor(&self) -> Result<f64, TupletRatioLayoutError> {
        self.validate()?;
        Ok(f64::from(self.normal_notes) / f64::from(self.actual_notes))
    }

    pub fn apply_duration_ticks(&self, base_ticks: u128) -> Result<u128, TupletRatioLayoutError> {
        self.validate()?;
        if base_ticks == 0 {
            return Err(TupletRatioLayoutError::ZeroBaseTicks);
        }
        let numerator = base_ticks
            .checked_mul(u128::from(self.normal_notes))
            .ok_or(TupletRatioLayoutError::TicksOverflow)?;
        Ok(numerator / u128::from(self.actual_notes))
    }

    pub fn combine_nested(&self, child: &Self) -> Result<(u128, u128), TupletRatioLayoutError> {
        self.validate()?;
        child.validate()?;
        let num = u128::from(self.actual_notes)
            .checked_mul(u128::from(child.actual_notes))
            .ok_or(TupletRatioLayoutError::TicksOverflow)?;
        let den = u128::from(self.normal_notes)
            .checked_mul(u128::from(child.normal_notes))
            .ok_or(TupletRatioLayoutError::TicksOverflow)?;
        let divisor = gcd_u128(num, den);
        Ok((num / divisor, den / divisor))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletLabelStyle {
    NumberOnly,
    RatioColon,
    RatioSlash,
    None,
}

pub fn format_tuplet_label(
    ratio: &TupletRatio,
    style: TupletLabelStyle,
) -> Result<String, TupletRatioLayoutError> {
    ratio.validate()?;
    let text = match style {
        TupletLabelStyle::NumberOnly => format!("{}", ratio.actual_notes),
        TupletLabelStyle::RatioColon => format!("{}:{}", ratio.actual_notes, ratio.normal_notes),
        TupletLabelStyle::RatioSlash => format!("{}/{}", ratio.actual_notes, ratio.normal_notes),
        TupletLabelStyle::None => String::new(),
    };
    Ok(text)
}

pub fn select_default_label_style(ratio: &TupletRatio, is_nested: bool) -> TupletLabelStyle {
    if is_nested {
        return TupletLabelStyle::RatioColon;
    }
    if ratio.is_standard_simple_ratio() {
        TupletLabelStyle::NumberOnly
    } else {
        TupletLabelStyle::RatioColon
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletNode {
    pub id: u32,
    pub ratio: TupletRatio,
    pub nesting_depth: u32,
    pub base_ticks: u128,
    pub children: Vec<TupletNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedTupletAudit {
    pub total_nodes: usize,
    pub max_depth: u32,
    pub root_effective_ticks: u128,
    pub leaf_effective_ratios: Vec<(u32, u128, u128)>,
    pub has_redundant_ratio: bool,
}

pub fn validate_nested_tuplet_tree(
    root: &TupletNode,
) -> Result<NestedTupletAudit, TupletRatioLayoutError> {
    let mut seen_ids = BTreeSet::new();
    let mut leaf_effective_ratios = Vec::new();
    let mut total_nodes = 0usize;
    let mut max_depth = 0u32;
    let mut has_redundant_ratio = false;

    walk_tuplet_node(
        root,
        0,
        1,
        1,
        &mut seen_ids,
        &mut leaf_effective_ratios,
        &mut total_nodes,
        &mut max_depth,
        &mut has_redundant_ratio,
    )?;

    let root_effective_ticks = root.ratio.apply_duration_ticks(root.base_ticks)?;
    Ok(NestedTupletAudit {
        total_nodes,
        max_depth,
        root_effective_ticks,
        leaf_effective_ratios,
        has_redundant_ratio,
    })
}

#[allow(clippy::too_many_arguments)]
fn walk_tuplet_node(
    node: &TupletNode,
    expected_depth: u32,
    parent_num: u128,
    parent_den: u128,
    seen_ids: &mut BTreeSet<u32>,
    leaf_effective_ratios: &mut Vec<(u32, u128, u128)>,
    total_nodes: &mut usize,
    max_depth: &mut u32,
    has_redundant_ratio: &mut bool,
) -> Result<(), TupletRatioLayoutError> {
    if node.nesting_depth != expected_depth {
        return Err(TupletRatioLayoutError::InconsistentNestingDepth {
            node_id: node.id,
            expected: expected_depth,
            actual: node.nesting_depth,
        });
    }
    if node.nesting_depth > MAX_NESTING_DEPTH {
        return Err(TupletRatioLayoutError::MaxNestingExceeded {
            depth: node.nesting_depth,
            limit: MAX_NESTING_DEPTH,
        });
    }
    if !seen_ids.insert(node.id) {
        return Err(TupletRatioLayoutError::DuplicateNodeId { node_id: node.id });
    }
    node.ratio.validate()?;
    if node.base_ticks == 0 {
        return Err(TupletRatioLayoutError::ZeroBaseTicks);
    }
    if node.ratio.is_redundant() {
        *has_redundant_ratio = true;
    }

    let raw_num = parent_num
        .checked_mul(u128::from(node.ratio.actual_notes))
        .ok_or(TupletRatioLayoutError::TicksOverflow)?;
    let raw_den = parent_den
        .checked_mul(u128::from(node.ratio.normal_notes))
        .ok_or(TupletRatioLayoutError::TicksOverflow)?;
    let divisor = gcd_u128(raw_num, raw_den);
    let eff_num = raw_num / divisor;
    let eff_den = raw_den / divisor;

    *total_nodes += 1;
    if node.nesting_depth > *max_depth {
        *max_depth = node.nesting_depth;
    }

    if node.children.is_empty() {
        leaf_effective_ratios.push((node.id, eff_num, eff_den));
    } else {
        for child in &node.children {
            walk_tuplet_node(
                child,
                expected_depth + 1,
                eff_num,
                eff_den,
                seen_ids,
                leaf_effective_ratios,
                total_nodes,
                max_depth,
                has_redundant_ratio,
            )?;
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketPlacement {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamCoverage {
    FullBeam,
    PartialBeam,
    NoBeam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletBracketVisibility {
    BracketWithLabel,
    LabelOnly,
    Hidden,
}

pub fn resolve_bracket_direction(
    stems: &[StemDirection],
    forced: Option<BracketPlacement>,
    is_nested_child: bool,
    parent_placement: Option<BracketPlacement>,
) -> BracketPlacement {
    if let Some(dir) = forced {
        return dir;
    }
    if is_nested_child && let Some(parent_dir) = parent_placement {
        return parent_dir;
    }
    let mut up_count = 0usize;
    let mut down_count = 0usize;
    for stem in stems {
        match stem {
            StemDirection::Up => up_count += 1,
            StemDirection::Down => down_count += 1,
            StemDirection::Neutral => {}
        }
    }
    if down_count > up_count {
        BracketPlacement::Below
    } else {
        BracketPlacement::Above
    }
}

pub fn resolve_bracket_visibility(
    coverage: BeamCoverage,
    has_rests: bool,
    is_nested: bool,
    force_show_bracket: bool,
) -> TupletBracketVisibility {
    if force_show_bracket || is_nested || has_rests {
        return TupletBracketVisibility::BracketWithLabel;
    }
    match coverage {
        BeamCoverage::FullBeam => TupletBracketVisibility::LabelOnly,
        BeamCoverage::PartialBeam | BeamCoverage::NoBeam => {
            TupletBracketVisibility::BracketWithLabel
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TupletPoint {
    pub x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleBox {
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub bottom_y_sp: f64,
    pub top_y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BracketLayoutConfig {
    pub min_slope: f64,
    pub max_slope: f64,
    pub default_gap_sp: f64,
    pub nested_step_sp: f64,
    pub hook_length_sp: f64,
    pub label_padding_sp: f64,
    pub min_span_sp: f64,
    pub flat_threshold_sp: f64,
    pub label_char_width_sp: f64,
    pub label_height_sp: f64,
}

impl Default for BracketLayoutConfig {
    fn default() -> Self {
        Self {
            min_slope: DEFAULT_MIN_SLOPE,
            max_slope: DEFAULT_MAX_SLOPE,
            default_gap_sp: DEFAULT_GAP_SP,
            nested_step_sp: DEFAULT_NESTED_STEP_SP,
            hook_length_sp: DEFAULT_HOOK_LENGTH_SP,
            label_padding_sp: DEFAULT_LABEL_PADDING_SP,
            min_span_sp: DEFAULT_MIN_SPAN_SP,
            flat_threshold_sp: DEFAULT_FLAT_THRESHOLD_SP,
            label_char_width_sp: DEFAULT_LABEL_CHAR_WIDTH_SP,
            label_height_sp: DEFAULT_LABEL_HEIGHT_SP,
        }
    }
}

impl BracketLayoutConfig {
    pub fn validate(&self) -> Result<(), TupletRatioLayoutError> {
        let checks = [
            ("min_slope", self.min_slope),
            ("max_slope", self.max_slope),
            ("default_gap_sp", self.default_gap_sp),
            ("nested_step_sp", self.nested_step_sp),
            ("hook_length_sp", self.hook_length_sp),
            ("label_padding_sp", self.label_padding_sp),
            ("min_span_sp", self.min_span_sp),
            ("flat_threshold_sp", self.flat_threshold_sp),
            ("label_char_width_sp", self.label_char_width_sp),
            ("label_height_sp", self.label_height_sp),
        ];
        for (field, value) in checks {
            if !value.is_finite() {
                return Err(TupletRatioLayoutError::NonFiniteConfigValue { field });
            }
        }
        if self.min_slope > self.max_slope {
            return Err(TupletRatioLayoutError::InvalidSlopeBounds {
                min_slope: self.min_slope,
                max_slope: self.max_slope,
            });
        }
        let non_neg = [
            ("default_gap_sp", self.default_gap_sp),
            ("nested_step_sp", self.nested_step_sp),
            ("hook_length_sp", self.hook_length_sp),
            ("label_padding_sp", self.label_padding_sp),
            ("min_span_sp", self.min_span_sp),
            ("flat_threshold_sp", self.flat_threshold_sp),
            ("label_char_width_sp", self.label_char_width_sp),
            ("label_height_sp", self.label_height_sp),
        ];
        for (field, value) in non_neg {
            if value < 0.0 {
                return Err(TupletRatioLayoutError::NegativeConfigValue { field });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletBracketLayout {
    pub ratio: TupletRatio,
    pub label: String,
    pub label_style: TupletLabelStyle,
    pub placement: BracketPlacement,
    pub visibility: TupletBracketVisibility,
    pub start: TupletPoint,
    pub end: TupletPoint,
    pub raw_slope: f64,
    pub applied_slope: f64,
    pub was_flattened: bool,
    pub was_slope_clamped: bool,
    pub hook_direction_sign: f64,
    pub hook_length_sp: f64,
    pub base_offset_sp: f64,
    pub avoidance_lift_sp: f64,
    pub label_anchor: TupletPoint,
    pub gap_left_x_sp: f64,
    pub gap_right_x_sp: f64,
    pub layout_fingerprint: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct BracketLayoutRequest<'a> {
    pub ratio: TupletRatio,
    pub label_style: TupletLabelStyle,
    pub start_anchor: TupletPoint,
    pub end_anchor: TupletPoint,
    pub stems: &'a [StemDirection],
    pub beam_coverage: BeamCoverage,
    pub has_rests: bool,
    pub nesting_depth: u32,
    pub forced_placement: Option<BracketPlacement>,
    pub parent_placement: Option<BracketPlacement>,
    pub force_show_bracket: bool,
    pub obstacles: &'a [ObstacleBox],
}

pub fn compute_tuplet_bracket_layout(
    request: &BracketLayoutRequest<'_>,
    config: &BracketLayoutConfig,
) -> Result<TupletBracketLayout, TupletRatioLayoutError> {
    config.validate()?;
    request.ratio.validate()?;
    if request.nesting_depth > MAX_NESTING_DEPTH {
        return Err(TupletRatioLayoutError::MaxNestingExceeded {
            depth: request.nesting_depth,
            limit: MAX_NESTING_DEPTH,
        });
    }
    validate_point(request.start_anchor, "start_anchor")?;
    validate_point(request.end_anchor, "end_anchor")?;

    let span_sp = request.end_anchor.x_sp - request.start_anchor.x_sp;
    if span_sp < config.min_span_sp {
        return Err(TupletRatioLayoutError::SpanTooNarrow {
            span_sp,
            min_span_sp: config.min_span_sp,
        });
    }

    for (idx, obs) in request.obstacles.iter().enumerate() {
        if !obs.left_x_sp.is_finite()
            || !obs.right_x_sp.is_finite()
            || !obs.bottom_y_sp.is_finite()
            || !obs.top_y_sp.is_finite()
            || obs.right_x_sp < obs.left_x_sp
            || obs.top_y_sp < obs.bottom_y_sp
        {
            return Err(TupletRatioLayoutError::InvalidObstacleBox { index: idx });
        }
    }

    let placement = resolve_bracket_direction(
        request.stems,
        request.forced_placement,
        request.nesting_depth > 0,
        request.parent_placement,
    );
    let visibility = resolve_bracket_visibility(
        request.beam_coverage,
        request.has_rests,
        request.nesting_depth > 0,
        request.force_show_bracket,
    );
    let label = format_tuplet_label(&request.ratio, request.label_style)?;

    let dy = request.end_anchor.y_sp - request.start_anchor.y_sp;
    let raw_slope = dy / span_sp;
    let mut was_flattened = false;
    let mut was_slope_clamped = false;

    let applied_slope = if dy.abs() <= config.flat_threshold_sp {
        was_flattened = true;
        0.0
    } else if raw_slope < config.min_slope {
        was_slope_clamped = true;
        config.min_slope
    } else if raw_slope > config.max_slope {
        was_slope_clamped = true;
        config.max_slope
    } else {
        raw_slope
    };

    let mid_x = 0.5 * (request.start_anchor.x_sp + request.end_anchor.x_sp);
    let mid_y = 0.5 * (request.start_anchor.y_sp + request.end_anchor.y_sp);
    let half_span = 0.5 * span_sp;

    let dir_sign = match placement {
        BracketPlacement::Above => 1.0,
        BracketPlacement::Below => -1.0,
    };
    let hook_direction_sign = -dir_sign;
    let base_offset_sp =
        config.default_gap_sp + f64::from(request.nesting_depth) * config.nested_step_sp;

    let base_start_y = mid_y - applied_slope * half_span + dir_sign * base_offset_sp;
    let base_end_y = mid_y + applied_slope * half_span + dir_sign * base_offset_sp;

    let avoidance_lift_sp = compute_avoidance_lift(
        request.start_anchor.x_sp,
        base_start_y,
        request.end_anchor.x_sp,
        applied_slope,
        placement,
        request.obstacles,
        config.label_padding_sp,
        config.label_height_sp,
    );

    let final_start = TupletPoint {
        x_sp: request.start_anchor.x_sp,
        y_sp: base_start_y + dir_sign * avoidance_lift_sp,
    };
    let final_end = TupletPoint {
        x_sp: request.end_anchor.x_sp,
        y_sp: base_end_y + dir_sign * avoidance_lift_sp,
    };
    let label_anchor = TupletPoint {
        x_sp: mid_x,
        y_sp: mid_y + dir_sign * (base_offset_sp + avoidance_lift_sp),
    };

    let label_width = (label.chars().count() as f64) * config.label_char_width_sp;
    let gap_half = if label.is_empty() {
        0.0
    } else {
        0.5 * label_width + config.label_padding_sp
    };
    let gap_left_x_sp = (mid_x - gap_half).max(final_start.x_sp);
    let gap_right_x_sp = (mid_x + gap_half).min(final_end.x_sp);

    let layout_fingerprint = compute_layout_fingerprint(
        &request.ratio,
        &label,
        placement,
        visibility,
        final_start,
        final_end,
        avoidance_lift_sp,
    );

    Ok(TupletBracketLayout {
        ratio: request.ratio,
        label,
        label_style: request.label_style,
        placement,
        visibility,
        start: final_start,
        end: final_end,
        raw_slope,
        applied_slope,
        was_flattened,
        was_slope_clamped,
        hook_direction_sign,
        hook_length_sp: config.hook_length_sp,
        base_offset_sp,
        avoidance_lift_sp,
        label_anchor,
        gap_left_x_sp,
        gap_right_x_sp,
        layout_fingerprint,
    })
}

fn validate_point(point: TupletPoint, label: &'static str) -> Result<(), TupletRatioLayoutError> {
    if !point.x_sp.is_finite() || !point.y_sp.is_finite() {
        return Err(TupletRatioLayoutError::NonFiniteCoordinate { label });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn compute_avoidance_lift(
    start_x: f64,
    start_y: f64,
    end_x: f64,
    slope: f64,
    placement: BracketPlacement,
    obstacles: &[ObstacleBox],
    padding_sp: f64,
    label_height_sp: f64,
) -> f64 {
    let mut required_lift = 0.0f64;
    let clearance = padding_sp + 0.5 * label_height_sp;

    for obs in obstacles {
        let overlap_left = obs.left_x_sp.max(start_x);
        let overlap_right = obs.right_x_sp.min(end_x);
        if overlap_right < overlap_left - COLLISION_EPSILON {
            continue;
        }
        let line_y_left = start_y + slope * (overlap_left - start_x);
        let line_y_right = start_y + slope * (overlap_right - start_x);

        let lift = match placement {
            BracketPlacement::Above => {
                let needed_left = (obs.top_y_sp + clearance) - line_y_left;
                let needed_right = (obs.top_y_sp + clearance) - line_y_right;
                needed_left.max(needed_right)
            }
            BracketPlacement::Below => {
                let needed_left = line_y_left - (obs.bottom_y_sp - clearance);
                let needed_right = line_y_right - (obs.bottom_y_sp - clearance);
                needed_left.max(needed_right)
            }
        };

        if lift > required_lift {
            required_lift = lift;
        }
    }

    required_lift
}

fn compute_layout_fingerprint(
    ratio: &TupletRatio,
    label: &str,
    placement: BracketPlacement,
    visibility: TupletBracketVisibility,
    start: TupletPoint,
    end: TupletPoint,
    avoidance_lift_sp: f64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_update_bytes(hash, &ratio.actual_notes.to_le_bytes());
    hash = fnv_update_bytes(hash, &ratio.normal_notes.to_le_bytes());
    hash = fnv_update_bytes(hash, label.as_bytes());
    let placement_byte = match placement {
        BracketPlacement::Above => 1u8,
        BracketPlacement::Below => 2u8,
    };
    let visibility_byte = match visibility {
        TupletBracketVisibility::BracketWithLabel => 1u8,
        TupletBracketVisibility::LabelOnly => 2u8,
        TupletBracketVisibility::Hidden => 3u8,
    };
    hash = fnv_update_bytes(hash, &[placement_byte, visibility_byte]);
    hash = fnv_update_bytes(hash, &start.x_sp.to_bits().to_le_bytes());
    hash = fnv_update_bytes(hash, &start.y_sp.to_bits().to_le_bytes());
    hash = fnv_update_bytes(hash, &end.x_sp.to_bits().to_le_bytes());
    hash = fnv_update_bytes(hash, &end.y_sp.to_bits().to_le_bytes());
    hash = fnv_update_bytes(hash, &avoidance_lift_sp.to_bits().to_le_bytes());
    hash
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

#[cfg(test)]
mod tests;
