use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_NESTING_DEPTH: usize = 4;
const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const DEFAULT_BRACKET_THICKNESS_SP: f64 = 0.16;
const DEFAULT_HOOK_LENGTH_SP: f64 = 0.80;
const DEFAULT_EDGE_PADDING_LEFT_SP: f64 = 0.20;
const DEFAULT_EDGE_PADDING_RIGHT_SP: f64 = 0.40;
const DEFAULT_NUMBER_GAP_PADDING_SP: f64 = 0.35;
const DEFAULT_NUMBER_FONT_SIZE_SP: f64 = 1.65;
const DEFAULT_VERTICAL_STACK_GAP_SP: f64 = 0.55;
const DEFAULT_BASE_CLEARANCE_SP: f64 = 1.10;
const DEFAULT_NESTED_INNER_CLEARANCE_SP: f64 = 0.35;
const DEFAULT_MAX_ABS_SLOPE: f64 = 0.25;
const DIGIT_WIDTH_FACTOR: f64 = 0.62;
const COLON_WIDTH_FACTOR: f64 = 0.38;
const NOTE_SYMBOL_WIDTH_FACTOR: f64 = 0.78;
const LABEL_HEIGHT_FACTOR: f64 = 1.00;
const MAX_COLLISION_PASSES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NestedTupletError {
    EmptyInput,
    ZeroActualNotes {
        node_id: u32,
    },
    ZeroNormalNotes {
        node_id: u32,
    },
    ZeroSpanWidth {
        node_id: u32,
    },
    ZeroSpanTicks {
        node_id: u32,
    },
    InvalidPosition {
        node_id: u32,
    },
    InvalidPpq,
    DuplicateNodeId {
        node_id: u32,
    },
    MissingParent {
        node_id: u32,
        parent_id: u32,
    },
    CycleDetected {
        node_id: u32,
    },
    DepthExceeded {
        node_id: u32,
        depth: usize,
        max_depth: usize,
    },
    SpanOutOfParent {
        node_id: u32,
        parent_id: u32,
    },
    ArithmeticOverflow {
        node_id: u32,
    },
    InvalidStaffSpace,
    InvalidBracketThickness,
    InvalidHookLength,
    InvalidEdgePadding,
    InvalidNumberPadding,
    InvalidFontSize,
    InvalidMinimumGap,
    InvalidSlopeLimit,
}

impl fmt::Display for NestedTupletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "连音节点列表为空"),
            Self::ZeroActualNotes { node_id } => {
                write!(f, "连音节点 {node_id} 的实际音符数必须大于零")
            }
            Self::ZeroNormalNotes { node_id } => {
                write!(f, "连音节点 {node_id} 的常规音符数必须大于零")
            }
            Self::ZeroSpanWidth { node_id } => {
                write!(f, "连音节点 {node_id} 的水平跨度宽度必须为有限正值")
            }
            Self::ZeroSpanTicks { node_id } => {
                write!(f, "连音节点 {node_id} 的时间跨度必须大于零")
            }
            Self::InvalidPosition { node_id } => {
                write!(f, "连音节点 {node_id} 的坐标或斜率参数必须为有限数值")
            }
            Self::InvalidPpq => write!(f, "每四分音符刻度数必须大于零"),
            Self::DuplicateNodeId { node_id } => {
                write!(f, "检测到重复的连音节点编号 {node_id}")
            }
            Self::MissingParent { node_id, parent_id } => {
                write!(f, "连音节点 {node_id} 引用的父节点 {parent_id} 不存在")
            }
            Self::CycleDetected { node_id } => {
                write!(f, "连音树在节点 {node_id} 处存在循环引用")
            }
            Self::DepthExceeded {
                node_id,
                depth,
                max_depth,
            } => {
                write!(
                    f,
                    "连音节点 {node_id} 嵌套深度 {depth} 超过上限 {max_depth}"
                )
            }
            Self::SpanOutOfParent { node_id, parent_id } => {
                write!(
                    f,
                    "连音节点 {node_id} 的时间跨度超出父节点 {parent_id} 边界"
                )
            }
            Self::ArithmeticOverflow { node_id } => {
                write!(f, "连音节点 {node_id} 比例或时值计算发生溢出")
            }
            Self::InvalidStaffSpace => write!(f, "五线谱线距参数必须为有限正值"),
            Self::InvalidBracketThickness => write!(f, "括号线宽参数必须为有限正值"),
            Self::InvalidHookLength => write!(f, "括号端钩长度参数必须为有限非负值"),
            Self::InvalidEdgePadding => write!(f, "括号端点外扩间距参数必须为有限非负值"),
            Self::InvalidNumberPadding => write!(f, "数字缺口留白参数必须为有限非负值"),
            Self::InvalidFontSize => write!(f, "连音数字字号参数必须为有限正值"),
            Self::InvalidMinimumGap => write!(f, "垂直最小间距参数必须为有限非负值"),
            Self::InvalidSlopeLimit => write!(f, "括号斜率上限参数必须为有限非负值"),
        }
    }
}

impl Error for NestedTupletError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TupletRatio {
    pub actual_notes: u64,
    pub normal_notes: u64,
}

impl TupletRatio {
    pub fn new(actual_notes: u64, normal_notes: u64) -> Result<Self, NestedTupletError> {
        if actual_notes == 0 {
            return Err(NestedTupletError::ZeroActualNotes { node_id: 0 });
        }
        if normal_notes == 0 {
            return Err(NestedTupletError::ZeroNormalNotes { node_id: 0 });
        }
        Ok(Self {
            actual_notes,
            normal_notes,
        })
    }

    pub fn reduced(self) -> Self {
        let g = gcd_u64(self.actual_notes, self.normal_notes);
        if g <= 1 {
            self
        } else {
            Self {
                actual_notes: self.actual_notes / g,
                normal_notes: self.normal_notes / g,
            }
        }
    }

    pub fn multiply_for_node(self, other: Self, node_id: u32) -> Result<Self, NestedTupletError> {
        let num = u128::from(self.actual_notes)
            .checked_mul(u128::from(other.actual_notes))
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id })?;
        let den = u128::from(self.normal_notes)
            .checked_mul(u128::from(other.normal_notes))
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id })?;
        let g = gcd_u128(num, den);
        let r_num = num / g;
        let r_den = den / g;
        let actual_notes =
            u64::try_from(r_num).map_err(|_| NestedTupletError::ArithmeticOverflow { node_id })?;
        let normal_notes =
            u64::try_from(r_den).map_err(|_| NestedTupletError::ArithmeticOverflow { node_id })?;
        Ok(Self {
            actual_notes,
            normal_notes,
        })
    }

    pub fn duration_factor(self) -> (u64, u64) {
        let r = self.reduced();
        (r.normal_notes, r.actual_notes)
    }

    pub fn is_identity(self) -> bool {
        self.actual_notes == self.normal_notes
    }

    pub fn apply_to_ticks_fraction(
        self,
        nominal_ticks: u64,
        node_id: u32,
    ) -> Result<(u128, u128), NestedTupletError> {
        if self.actual_notes == 0 {
            return Err(NestedTupletError::ZeroActualNotes { node_id });
        }
        let num = u128::from(nominal_ticks)
            .checked_mul(u128::from(self.normal_notes))
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id })?;
        let den = u128::from(self.actual_notes);
        let g = gcd_u128(num, den);
        Ok((num / g, den / g))
    }

    pub fn apply_to_ticks_rounded(
        self,
        nominal_ticks: u64,
        node_id: u32,
    ) -> Result<u64, NestedTupletError> {
        let (num, den) = self.apply_to_ticks_fraction(nominal_ticks, node_id)?;
        let half = den / 2;
        let rounded = num
            .checked_add(half)
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id })?
            / den;
        u64::try_from(rounded).map_err(|_| NestedTupletError::ArithmeticOverflow { node_id })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteUnitKind {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl NoteUnitKind {
    pub fn label_symbol(self) -> &'static str {
        match self {
            Self::Whole => "1",
            Self::Half => "2",
            Self::Quarter => "♩",
            Self::Eighth => "♪",
            Self::Sixteenth => "♬",
            Self::ThirtySecond => "32",
            Self::SixtyFourth => "64",
        }
    }

    pub fn base_ticks_fraction(self, ppq: u64) -> (u128, u128) {
        let p = u128::from(ppq);
        match self {
            Self::Whole => (p * 4, 1),
            Self::Half => (p * 2, 1),
            Self::Quarter => (p, 1),
            Self::Eighth => reduce_fraction(p, 2),
            Self::Sixteenth => reduce_fraction(p, 4),
            Self::ThirtySecond => reduce_fraction(p, 8),
            Self::SixtyFourth => reduce_fraction(p, 16),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletNumberStyle {
    None,
    NumberOnly,
    RatioColon,
    RatioWithNoteName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletBracketMode {
    Auto,
    AlwaysShow,
    AlwaysHide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletPlacement {
    Above,
    Below,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TupletDisplayPolicy {
    pub max_nesting_depth: usize,
    pub staff_space_mm: f64,
    pub bracket_thickness_sp: f64,
    pub hook_length_sp: f64,
    pub edge_padding_left_sp: f64,
    pub edge_padding_right_sp: f64,
    pub number_gap_padding_sp: f64,
    pub number_font_size_sp: f64,
    pub vertical_stack_gap_sp: f64,
    pub base_clearance_sp: f64,
    pub nested_inner_clearance_sp: f64,
    pub default_number_style: TupletNumberStyle,
    pub default_bracket_mode: TupletBracketMode,
    pub max_abs_slope: f64,
    pub show_ratio_for_nested: bool,
    pub show_bracket_for_nested: bool,
}

impl TupletDisplayPolicy {
    pub fn standard() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
            bracket_thickness_sp: DEFAULT_BRACKET_THICKNESS_SP,
            hook_length_sp: DEFAULT_HOOK_LENGTH_SP,
            edge_padding_left_sp: DEFAULT_EDGE_PADDING_LEFT_SP,
            edge_padding_right_sp: DEFAULT_EDGE_PADDING_RIGHT_SP,
            number_gap_padding_sp: DEFAULT_NUMBER_GAP_PADDING_SP,
            number_font_size_sp: DEFAULT_NUMBER_FONT_SIZE_SP,
            vertical_stack_gap_sp: DEFAULT_VERTICAL_STACK_GAP_SP,
            base_clearance_sp: DEFAULT_BASE_CLEARANCE_SP,
            nested_inner_clearance_sp: DEFAULT_NESTED_INNER_CLEARANCE_SP,
            default_number_style: TupletNumberStyle::NumberOnly,
            default_bracket_mode: TupletBracketMode::Auto,
            max_abs_slope: DEFAULT_MAX_ABS_SLOPE,
            show_ratio_for_nested: true,
            show_bracket_for_nested: true,
        }
    }

    pub fn validate(&self) -> Result<(), NestedTupletError> {
        if !self.staff_space_mm.is_finite() || self.staff_space_mm <= 0.0 {
            return Err(NestedTupletError::InvalidStaffSpace);
        }
        if !self.bracket_thickness_sp.is_finite() || self.bracket_thickness_sp <= 0.0 {
            return Err(NestedTupletError::InvalidBracketThickness);
        }
        if !self.hook_length_sp.is_finite() || self.hook_length_sp < 0.0 {
            return Err(NestedTupletError::InvalidHookLength);
        }
        if !self.edge_padding_left_sp.is_finite()
            || self.edge_padding_left_sp < 0.0
            || !self.edge_padding_right_sp.is_finite()
            || self.edge_padding_right_sp < 0.0
        {
            return Err(NestedTupletError::InvalidEdgePadding);
        }
        if !self.number_gap_padding_sp.is_finite() || self.number_gap_padding_sp < 0.0 {
            return Err(NestedTupletError::InvalidNumberPadding);
        }
        if !self.number_font_size_sp.is_finite() || self.number_font_size_sp <= 0.0 {
            return Err(NestedTupletError::InvalidFontSize);
        }
        if !self.vertical_stack_gap_sp.is_finite()
            || self.vertical_stack_gap_sp < 0.0
            || !self.base_clearance_sp.is_finite()
            || self.base_clearance_sp < 0.0
            || !self.nested_inner_clearance_sp.is_finite()
            || self.nested_inner_clearance_sp < 0.0
        {
            return Err(NestedTupletError::InvalidMinimumGap);
        }
        if !self.max_abs_slope.is_finite() || self.max_abs_slope < 0.0 {
            return Err(NestedTupletError::InvalidSlopeLimit);
        }
        Ok(())
    }
}

impl Default for TupletDisplayPolicy {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TupletNodeSpec {
    pub node_id: u32,
    pub parent_id: Option<u32>,
    pub ratio: TupletRatio,
    pub unit_kind: NoteUnitKind,
    pub start_tick: u64,
    pub span_ticks: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub content_min_y_sp: f64,
    pub content_max_y_sp: f64,
    pub fully_beamed: bool,
    pub has_rests: bool,
    pub stem_up: bool,
    pub beam_slope: Option<f64>,
    pub number_style_override: Option<TupletNumberStyle>,
    pub bracket_mode_override: Option<TupletBracketMode>,
    pub placement_override: Option<TupletPlacement>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRectSp {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl LayoutRectSp {
    pub fn intersects(self, other: Self) -> bool {
        self.min_x < other.max_x
            && self.max_x > other.min_x
            && self.min_y < other.max_y
            && self.max_y > other.min_y
    }

    pub fn height(self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn width(self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTupletLayout {
    pub node_id: u32,
    pub parent_id: Option<u32>,
    pub nesting_depth: usize,
    pub nesting_level_from_inner: usize,
    pub local_ratio: TupletRatio,
    pub effective_ratio: TupletRatio,
    pub note_duration_ticks_num: u128,
    pub note_duration_ticks_den: u128,
    pub single_note_ticks_rounded: u64,
    pub placement: TupletPlacement,
    pub show_bracket: bool,
    pub number_style: TupletNumberStyle,
    pub label_text: String,
    pub bracket_start_x_sp: f64,
    pub bracket_end_x_sp: f64,
    pub bracket_start_y_sp: f64,
    pub bracket_end_y_sp: f64,
    pub bracket_slope: f64,
    pub hook_direction: f64,
    pub hook_length_sp: f64,
    pub label_center_x_sp: f64,
    pub label_center_y_sp: f64,
    pub label_width_sp: f64,
    pub label_height_sp: f64,
    pub gap_start_x_sp: f64,
    pub gap_end_x_sp: f64,
    pub bounds: LayoutRectSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NestedTupletLayoutPlan {
    pub items: BTreeMap<u32, ResolvedTupletLayout>,
    pub ordered_ids: Vec<u32>,
    pub max_depth_found: usize,
    pub collision_adjustments: usize,
    pub total_bracket_count: usize,
    pub total_label_count: usize,
}

impl NestedTupletLayoutPlan {
    pub fn get(&self, node_id: u32) -> Option<&ResolvedTupletLayout> {
        self.items.get(&node_id)
    }

    pub fn children_of(&self, parent_id: Option<u32>) -> Vec<&ResolvedTupletLayout> {
        self.ordered_ids
            .iter()
            .filter_map(|id| self.items.get(id))
            .filter(|item| item.parent_id == parent_id)
            .collect()
    }

    pub fn overlap_count(&self) -> usize {
        let mut count = 0usize;
        let len = self.ordered_ids.len();
        for i in 0..len {
            let Some(a) = self.items.get(&self.ordered_ids[i]) else {
                continue;
            };
            for j in (i + 1)..len {
                let Some(b) = self.items.get(&self.ordered_ids[j]) else {
                    continue;
                };
                if a.placement == b.placement && a.bounds.intersects(b.bounds) {
                    count += 1;
                }
            }
        }
        count
    }
}

pub fn format_tuplet_label(
    ratio: TupletRatio,
    unit_kind: NoteUnitKind,
    style: TupletNumberStyle,
) -> String {
    match style {
        TupletNumberStyle::None => String::new(),
        TupletNumberStyle::NumberOnly => format!("{}", ratio.actual_notes),
        TupletNumberStyle::RatioColon => format!("{}:{}", ratio.actual_notes, ratio.normal_notes),
        TupletNumberStyle::RatioWithNoteName => {
            format!(
                "{}:{}{}",
                ratio.actual_notes,
                ratio.normal_notes,
                unit_kind.label_symbol()
            )
        }
    }
}

pub fn estimate_label_width_sp(text: &str, font_size_sp: f64) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let mut width = 0.0;
    for ch in text.chars() {
        let factor = if ch.is_ascii_digit() {
            DIGIT_WIDTH_FACTOR
        } else if ch == ':' {
            COLON_WIDTH_FACTOR
        } else {
            NOTE_SYMBOL_WIDTH_FACTOR
        };
        width += factor * font_size_sp;
    }
    width
}

pub fn layout_nested_tuplets(
    nodes: &[TupletNodeSpec],
    ppq: u64,
    policy: &TupletDisplayPolicy,
) -> Result<NestedTupletLayoutPlan, NestedTupletError> {
    policy.validate()?;
    if ppq == 0 {
        return Err(NestedTupletError::InvalidPpq);
    }
    if nodes.is_empty() {
        return Err(NestedTupletError::EmptyInput);
    }

    let mut by_id: BTreeMap<u32, &TupletNodeSpec> = BTreeMap::new();
    for node in nodes {
        validate_node(node)?;
        if by_id.insert(node.node_id, node).is_some() {
            return Err(NestedTupletError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
    }

    let mut children_map: BTreeMap<Option<u32>, Vec<u32>> = BTreeMap::new();
    for node in nodes {
        if let Some(pid) = node.parent_id {
            let Some(parent) = by_id.get(&pid) else {
                return Err(NestedTupletError::MissingParent {
                    node_id: node.node_id,
                    parent_id: pid,
                });
            };
            let child_end = node.start_tick.checked_add(node.span_ticks).ok_or(
                NestedTupletError::ArithmeticOverflow {
                    node_id: node.node_id,
                },
            )?;
            let parent_end = parent
                .start_tick
                .checked_add(parent.span_ticks)
                .ok_or(NestedTupletError::ArithmeticOverflow { node_id: pid })?;
            if node.start_tick < parent.start_tick || child_end > parent_end {
                return Err(NestedTupletError::SpanOutOfParent {
                    node_id: node.node_id,
                    parent_id: pid,
                });
            }
        }
        children_map
            .entry(node.parent_id)
            .or_default()
            .push(node.node_id);
    }

    for list in children_map.values_mut() {
        list.sort_by_key(|id| {
            let n = by_id.get(id);
            (
                n.map_or(0, |v| v.start_tick),
                n.map_or(0, |v| v.span_ticks),
                *id,
            )
        });
    }

    let mut depths: BTreeMap<u32, usize> = BTreeMap::new();
    let mut effective_ratios: BTreeMap<u32, TupletRatio> = BTreeMap::new();
    let mut visit_state: BTreeMap<u32, u8> = BTreeMap::new();

    for node in nodes {
        compute_depth_and_ratio(
            node.node_id,
            &by_id,
            &mut visit_state,
            &mut depths,
            &mut effective_ratios,
            policy.max_nesting_depth,
        )?;
    }

    let mut levels_from_inner: BTreeMap<u32, usize> = BTreeMap::new();
    for node in nodes {
        compute_level_from_inner(node.node_id, &children_map, &mut levels_from_inner);
    }

    let mut ordered_ids: Vec<u32> = nodes.iter().map(|n| n.node_id).collect();
    ordered_ids.sort_by_key(|id| {
        let d = depths.get(id).copied().unwrap_or(0);
        let n = by_id.get(id);
        (d, n.map_or(0, |v| v.start_tick), *id)
    });

    let mut placements: BTreeMap<u32, TupletPlacement> = BTreeMap::new();
    for id in &ordered_ids {
        let Some(node) = by_id.get(id) else {
            continue;
        };
        let resolved_placement = resolve_placement(node, &placements);
        placements.insert(*id, resolved_placement);
    }

    let mut items: BTreeMap<u32, ResolvedTupletLayout> = BTreeMap::new();
    let mut inner_first_ids = ordered_ids.clone();
    inner_first_ids.sort_by_key(|id| {
        let level = levels_from_inner.get(id).copied().unwrap_or(0);
        let n = by_id.get(id);
        (level, n.map_or(0, |v| v.start_tick), *id)
    });

    let mut max_depth_found = 0usize;
    let mut total_bracket_count = 0usize;
    let mut total_label_count = 0usize;

    for id in &inner_first_ids {
        let Some(node) = by_id.get(id) else {
            continue;
        };
        let depth = depths.get(id).copied().unwrap_or(0);
        if depth > max_depth_found {
            max_depth_found = depth;
        }
        let level_inner = levels_from_inner.get(id).copied().unwrap_or(0);
        let eff_ratio = effective_ratios.get(id).copied().unwrap_or(node.ratio);
        let placement = placements
            .get(id)
            .copied()
            .unwrap_or(TupletPlacement::Above);
        let show_bracket = resolve_show_bracket(node, depth, policy);
        let number_style = resolve_number_style(node, depth, policy);
        let label_text = format_tuplet_label(node.ratio, node.unit_kind, number_style);

        let (unit_num, unit_den) = node.unit_kind.base_ticks_fraction(ppq);
        let raw_num = unit_num
            .checked_mul(u128::from(eff_ratio.normal_notes))
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id: *id })?;
        let raw_den = unit_den
            .checked_mul(u128::from(eff_ratio.actual_notes))
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id: *id })?;
        let (dur_num, dur_den) = reduce_fraction(raw_num, raw_den);
        let half = dur_den / 2;
        let rounded_u128 = dur_num
            .checked_add(half)
            .ok_or(NestedTupletError::ArithmeticOverflow { node_id: *id })?
            / dur_den;
        let single_note_ticks_rounded = u64::try_from(rounded_u128)
            .map_err(|_| NestedTupletError::ArithmeticOverflow { node_id: *id })?;

        let bracket_start_x = node.start_x_sp - policy.edge_padding_left_sp;
        let bracket_end_x = node.end_x_sp + policy.edge_padding_right_sp;
        let span_x = (bracket_end_x - bracket_start_x).max(0.0);
        let raw_slope = node.beam_slope.unwrap_or(0.0);
        let bracket_slope = raw_slope.clamp(-policy.max_abs_slope, policy.max_abs_slope);
        let dy = bracket_slope * span_x;

        let label_width = estimate_label_width_sp(&label_text, policy.number_font_size_sp);
        let label_height = if label_text.is_empty() {
            0.0
        } else {
            LABEL_HEIGHT_FACTOR * policy.number_font_size_sp
        };
        let label_center_x = bracket_start_x + span_x * 0.5;
        let (gap_start_x, gap_end_x) = if label_text.is_empty() {
            (label_center_x, label_center_x)
        } else {
            let half_gap = label_width * 0.5 + policy.number_gap_padding_sp;
            (
                (label_center_x - half_gap).max(bracket_start_x),
                (label_center_x + half_gap).min(bracket_end_x),
            )
        };

        let hook_length = if show_bracket {
            policy.hook_length_sp
        } else {
            0.0
        };
        let hook_direction = match placement {
            TupletPlacement::Above => 1.0,
            TupletPlacement::Below | TupletPlacement::Auto => -1.0,
        };

        let child_ids = children_map.get(&Some(*id));
        let (start_y, end_y) = compute_bracket_y(
            node,
            placement,
            dy,
            hook_length,
            label_height,
            policy,
            child_ids,
            &items,
        );

        let mid_y = (start_y + end_y) * 0.5;
        let bounds = compute_bounds(
            bracket_start_x,
            bracket_end_x,
            start_y,
            end_y,
            hook_direction,
            hook_length,
            label_center_x,
            mid_y,
            label_width,
            label_height,
            policy.bracket_thickness_sp,
            show_bracket,
        );

        if show_bracket {
            total_bracket_count += 1;
        }
        if !label_text.is_empty() {
            total_label_count += 1;
        }

        items.insert(
            *id,
            ResolvedTupletLayout {
                node_id: *id,
                parent_id: node.parent_id,
                nesting_depth: depth,
                nesting_level_from_inner: level_inner,
                local_ratio: node.ratio,
                effective_ratio: eff_ratio,
                note_duration_ticks_num: dur_num,
                note_duration_ticks_den: dur_den,
                single_note_ticks_rounded,
                placement,
                show_bracket,
                number_style,
                label_text,
                bracket_start_x_sp: bracket_start_x,
                bracket_end_x_sp: bracket_end_x,
                bracket_start_y_sp: start_y,
                bracket_end_y_sp: end_y,
                bracket_slope,
                hook_direction,
                hook_length_sp: hook_length,
                label_center_x_sp: label_center_x,
                label_center_y_sp: mid_y,
                label_width_sp: label_width,
                label_height_sp: label_height,
                gap_start_x_sp: gap_start_x,
                gap_end_x_sp: gap_end_x,
                bounds,
            },
        );
    }

    let collision_adjustments = resolve_collisions(&inner_first_ids, &mut items, policy);

    Ok(NestedTupletLayoutPlan {
        items,
        ordered_ids,
        max_depth_found,
        collision_adjustments,
        total_bracket_count,
        total_label_count,
    })
}

fn validate_node(node: &TupletNodeSpec) -> Result<(), NestedTupletError> {
    if node.ratio.actual_notes == 0 {
        return Err(NestedTupletError::ZeroActualNotes {
            node_id: node.node_id,
        });
    }
    if node.ratio.normal_notes == 0 {
        return Err(NestedTupletError::ZeroNormalNotes {
            node_id: node.node_id,
        });
    }
    if node.span_ticks == 0 {
        return Err(NestedTupletError::ZeroSpanTicks {
            node_id: node.node_id,
        });
    }
    if !node.start_x_sp.is_finite()
        || !node.end_x_sp.is_finite()
        || !node.content_min_y_sp.is_finite()
        || !node.content_max_y_sp.is_finite()
    {
        return Err(NestedTupletError::InvalidPosition {
            node_id: node.node_id,
        });
    }
    if let Some(slope) = node.beam_slope
        && !slope.is_finite()
    {
        return Err(NestedTupletError::InvalidPosition {
            node_id: node.node_id,
        });
    }
    if node.end_x_sp <= node.start_x_sp {
        return Err(NestedTupletError::ZeroSpanWidth {
            node_id: node.node_id,
        });
    }
    Ok(())
}

fn compute_depth_and_ratio(
    node_id: u32,
    by_id: &BTreeMap<u32, &TupletNodeSpec>,
    visit_state: &mut BTreeMap<u32, u8>,
    depths: &mut BTreeMap<u32, usize>,
    effective_ratios: &mut BTreeMap<u32, TupletRatio>,
    max_depth: usize,
) -> Result<(usize, TupletRatio), NestedTupletError> {
    match visit_state.get(&node_id).copied().unwrap_or(0) {
        1 => return Err(NestedTupletError::CycleDetected { node_id }),
        2 => {
            let d = depths.get(&node_id).copied().unwrap_or(0);
            let r = effective_ratios
                .get(&node_id)
                .copied()
                .unwrap_or(TupletRatio {
                    actual_notes: 1,
                    normal_notes: 1,
                });
            return Ok((d, r));
        }
        _ => {}
    }

    let Some(node) = by_id.get(&node_id) else {
        return Err(NestedTupletError::MissingParent {
            node_id,
            parent_id: node_id,
        });
    };

    visit_state.insert(node_id, 1);

    let (depth, eff_ratio) = match node.parent_id {
        None => (0usize, node.ratio.reduced()),
        Some(pid) => {
            let (pd, pr) = compute_depth_and_ratio(
                pid,
                by_id,
                visit_state,
                depths,
                effective_ratios,
                max_depth,
            )?;
            let next_d = pd.saturating_add(1);
            if next_d > max_depth {
                return Err(NestedTupletError::DepthExceeded {
                    node_id,
                    depth: next_d,
                    max_depth,
                });
            }
            let combined = pr.multiply_for_node(node.ratio, node_id)?;
            (next_d, combined)
        }
    };

    visit_state.insert(node_id, 2);
    depths.insert(node_id, depth);
    effective_ratios.insert(node_id, eff_ratio);
    Ok((depth, eff_ratio))
}

fn compute_level_from_inner(
    node_id: u32,
    children_map: &BTreeMap<Option<u32>, Vec<u32>>,
    memo: &mut BTreeMap<u32, usize>,
) -> usize {
    if let Some(cached) = memo.get(&node_id).copied() {
        return cached;
    }
    let level = match children_map.get(&Some(node_id)) {
        None => 0,
        Some(children) if children.is_empty() => 0,
        Some(children) => {
            let mut max_child = 0usize;
            for cid in children {
                let cl = compute_level_from_inner(*cid, children_map, memo);
                if cl + 1 > max_child {
                    max_child = cl + 1;
                }
            }
            max_child
        }
    };
    memo.insert(node_id, level);
    level
}

fn resolve_placement(
    node: &TupletNodeSpec,
    parent_placements: &BTreeMap<u32, TupletPlacement>,
) -> TupletPlacement {
    if let Some(explicit) = node.placement_override
        && explicit != TupletPlacement::Auto
    {
        return explicit;
    }
    if let Some(pid) = node.parent_id
        && let Some(pp) = parent_placements.get(&pid).copied()
    {
        return pp;
    }
    if node.stem_up {
        TupletPlacement::Above
    } else {
        TupletPlacement::Below
    }
}

fn resolve_show_bracket(node: &TupletNodeSpec, depth: usize, policy: &TupletDisplayPolicy) -> bool {
    let mode = node
        .bracket_mode_override
        .unwrap_or(policy.default_bracket_mode);
    match mode {
        TupletBracketMode::AlwaysShow => true,
        TupletBracketMode::AlwaysHide => false,
        TupletBracketMode::Auto => {
            if depth > 0 && policy.show_bracket_for_nested {
                true
            } else {
                !node.fully_beamed || node.has_rests
            }
        }
    }
}

fn resolve_number_style(
    node: &TupletNodeSpec,
    depth: usize,
    policy: &TupletDisplayPolicy,
) -> TupletNumberStyle {
    if let Some(explicit) = node.number_style_override {
        return explicit;
    }
    if depth > 0 && policy.show_ratio_for_nested {
        TupletNumberStyle::RatioColon
    } else {
        policy.default_number_style
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_bracket_y(
    node: &TupletNodeSpec,
    placement: TupletPlacement,
    dy: f64,
    hook_length: f64,
    label_height: f64,
    policy: &TupletDisplayPolicy,
    child_ids: Option<&Vec<u32>>,
    items: &BTreeMap<u32, ResolvedTupletLayout>,
) -> (f64, f64) {
    let half_label = label_height * 0.5;
    let half_thick = policy.bracket_thickness_sp * 0.5;
    let outward_pad = half_label.max(half_thick);
    match placement {
        TupletPlacement::Above => {
            let mut anchor_y = node.content_min_y_sp - policy.base_clearance_sp;
            if let Some(cids) = child_ids {
                for cid in cids {
                    if let Some(child) = items.get(cid)
                        && child.placement == TupletPlacement::Above
                    {
                        let needed =
                            child.bounds.min_y - policy.vertical_stack_gap_sp - hook_length;
                        if needed < anchor_y {
                            anchor_y = needed;
                        }
                    }
                }
                anchor_y -= policy.nested_inner_clearance_sp;
            }
            let max_end = anchor_y - outward_pad.max(0.0);
            if dy >= 0.0 {
                (max_end - dy, max_end)
            } else {
                (max_end, max_end + dy)
            }
        }
        TupletPlacement::Below | TupletPlacement::Auto => {
            let mut anchor_y = node.content_max_y_sp + policy.base_clearance_sp;
            if let Some(cids) = child_ids {
                for cid in cids {
                    if let Some(child) = items.get(cid)
                        && child.placement == TupletPlacement::Below
                    {
                        let needed =
                            child.bounds.max_y + policy.vertical_stack_gap_sp + hook_length;
                        if needed > anchor_y {
                            anchor_y = needed;
                        }
                    }
                }
                anchor_y += policy.nested_inner_clearance_sp;
            }
            let min_end = anchor_y + outward_pad.max(0.0);
            if dy >= 0.0 {
                (min_end, min_end + dy)
            } else {
                (min_end - dy, min_end)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_bounds(
    start_x: f64,
    end_x: f64,
    start_y: f64,
    end_y: f64,
    hook_direction: f64,
    hook_length: f64,
    label_center_x: f64,
    label_center_y: f64,
    label_width: f64,
    label_height: f64,
    thickness: f64,
    show_bracket: bool,
) -> LayoutRectSp {
    let half_thick = thickness * 0.5;
    let mut min_x = start_x.min(end_x);
    let mut max_x = start_x.max(end_x);
    let mut min_y = start_y.min(end_y) - half_thick;
    let mut max_y = start_y.max(end_y) + half_thick;
    if show_bracket && hook_length > 0.0 {
        let start_hook_y = start_y + hook_direction * hook_length;
        let end_hook_y = end_y + hook_direction * hook_length;
        min_y = min_y.min(start_hook_y).min(end_hook_y);
        max_y = max_y.max(start_hook_y).max(end_hook_y);
    }
    if label_width > 0.0 && label_height > 0.0 {
        let lx0 = label_center_x - label_width * 0.5;
        let lx1 = label_center_x + label_width * 0.5;
        let ly0 = label_center_y - label_height * 0.5;
        let ly1 = label_center_y + label_height * 0.5;
        min_x = min_x.min(lx0);
        max_x = max_x.max(lx1);
        min_y = min_y.min(ly0);
        max_y = max_y.max(ly1);
    }
    LayoutRectSp {
        min_x,
        min_y,
        max_x,
        max_y,
    }
}

fn shift_layout_vertical(item: &mut ResolvedTupletLayout, delta_y: f64) {
    item.bracket_start_y_sp += delta_y;
    item.bracket_end_y_sp += delta_y;
    item.label_center_y_sp += delta_y;
    item.bounds.min_y += delta_y;
    item.bounds.max_y += delta_y;
}

fn resolve_collisions(
    inner_first_ids: &[u32],
    items: &mut BTreeMap<u32, ResolvedTupletLayout>,
    policy: &TupletDisplayPolicy,
) -> usize {
    let mut adjustments = 0usize;
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    for _pass in 0..MAX_COLLISION_PASSES {
        let mut changed = false;
        seen.clear();
        for i in 0..inner_first_ids.len() {
            let id_a = inner_first_ids[i];
            let Some(rect_a) = items.get(&id_a).map(|v| (v.placement, v.bounds)) else {
                continue;
            };
            for j in (i + 1)..inner_first_ids.len() {
                let id_b = inner_first_ids[j];
                let Some(rect_b) = items.get(&id_b).map(|v| (v.placement, v.bounds)) else {
                    continue;
                };
                if rect_a.0 != rect_b.0 {
                    continue;
                }
                if rect_a.1.intersects(rect_b.1) {
                    let shift = match rect_b.0 {
                        TupletPlacement::Above => {
                            let target_max_y = rect_a.1.min_y - policy.vertical_stack_gap_sp;
                            target_max_y - rect_b.1.max_y
                        }
                        TupletPlacement::Below | TupletPlacement::Auto => {
                            let target_min_y = rect_a.1.max_y + policy.vertical_stack_gap_sp;
                            target_min_y - rect_b.1.min_y
                        }
                    };
                    if let Some(item_b) = items.get_mut(&id_b) {
                        shift_layout_vertical(item_b, shift);
                        adjustments += 1;
                        changed = true;
                        seen.insert(id_b);
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    adjustments
}

fn reduce_fraction(num: u128, den: u128) -> (u128, u128) {
    let g = gcd_u128(num, den);
    if g <= 1 {
        (num, den)
    } else {
        (num / g, den / g)
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

#[cfg(test)]
mod tests;
