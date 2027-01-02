use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletDisplayError {
    InvalidRatio {
        tuplet_id: u32,
        actual: u32,
        normal: u32,
    },
    InvalidUnitDuration {
        tuplet_id: u32,
        numerator: u32,
        denominator: u32,
    },
    EmptySpan {
        tuplet_id: u32,
    },
    UnknownParent {
        tuplet_id: u32,
        parent_id: u32,
    },
    CyclicNesting {
        tuplet_id: u32,
    },
    ExcessiveNestingDepth {
        tuplet_id: u32,
        depth: usize,
        max_depth: usize,
    },
    ParentSpanOverflow {
        tuplet_id: u32,
        parent_id: u32,
    },
    CrossBarlineDisallowed {
        tuplet_id: u32,
    },
    DuplicateTupletId {
        tuplet_id: u32,
    },
    InvalidElementRange {
        tuplet_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    OverlappingSibling {
        first_id: u32,
        second_id: u32,
    },
    UnmatchedRestBreak {
        tuplet_id: u32,
        rest_start: u64,
        rest_end: u64,
    },
    InvalidFontScale {
        scale_bp: u32,
    },
    InvalidBracketThickness {
        thickness_tenths: u32,
    },
    InvalidHookLength {
        hook_tenths: u32,
    },
    InvalidVerticalPadding {
        padding_tenths: u32,
    },
    ZeroNestingLimit,
}

impl fmt::Display for TupletDisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRatio {
                tuplet_id,
                actual,
                normal,
            } => write!(
                f,
                "连音 {tuplet_id} 的比例无效：{actual}:{normal}（需为正整数且互不相等）"
            ),
            Self::InvalidUnitDuration {
                tuplet_id,
                numerator,
                denominator,
            } => write!(
                f,
                "连音 {tuplet_id} 的基准时值无效：{numerator}/{denominator}"
            ),
            Self::EmptySpan { tuplet_id } => {
                write!(f, "连音 {tuplet_id} 不包含任何音符或休止符元素")
            }
            Self::UnknownParent {
                tuplet_id,
                parent_id,
            } => write!(f, "连音 {tuplet_id} 引用的父连音 {parent_id} 不存在"),
            Self::CyclicNesting { tuplet_id } => {
                write!(f, "连音 {tuplet_id} 存在循环嵌套关系")
            }
            Self::ExcessiveNestingDepth {
                tuplet_id,
                depth,
                max_depth,
            } => write!(
                f,
                "连音 {tuplet_id} 的嵌套层级 {depth} 超出上限 {max_depth}"
            ),
            Self::ParentSpanOverflow {
                tuplet_id,
                parent_id,
            } => write!(
                f,
                "子连音 {tuplet_id} 的时间跨度超出父连音 {parent_id} 的范围"
            ),
            Self::CrossBarlineDisallowed { tuplet_id } => {
                write!(f, "连音 {tuplet_id} 跨越小节线但当前规范禁止跨小节连音")
            }
            Self::DuplicateTupletId { tuplet_id } => {
                write!(f, "检测到重复的连音标识：{tuplet_id}")
            }
            Self::InvalidElementRange {
                tuplet_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "连音 {tuplet_id} 含非法元素区间：[{start_tick}, {end_tick})"
            ),
            Self::OverlappingSibling {
                first_id,
                second_id,
            } => write!(f, "同级连音 {first_id} 与 {second_id} 的时间跨度发生重叠"),
            Self::UnmatchedRestBreak {
                tuplet_id,
                rest_start,
                rest_end,
            } => write!(
                f,
                "连音 {tuplet_id} 在休止符区间 [{rest_start}, {rest_end}) 处违反跨休止符策略"
            ),
            Self::InvalidFontScale { scale_bp } => {
                write!(f, "连音数字字体缩放比例无效：{scale_bp} bp")
            }
            Self::InvalidBracketThickness { thickness_tenths } => {
                write!(f, "连音括号线宽无效：{thickness_tenths} tenths")
            }
            Self::InvalidHookLength { hook_tenths } => {
                write!(f, "连音括号钩长无效：{hook_tenths} tenths")
            }
            Self::InvalidVerticalPadding { padding_tenths } => {
                write!(f, "连音垂直间距无效：{padding_tenths} tenths")
            }
            Self::ZeroNestingLimit => {
                write!(f, "最大连音嵌套层级上限不能为零")
            }
        }
    }
}

impl std::error::Error for TupletDisplayError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletBracketPolicy {
    Auto,
    AlwaysShow,
    AlwaysHide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletRatioDisplay {
    Auto,
    NumberOnly,
    RatioWithColon,
    RatioWithNormalUnit,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletBeamCoverage {
    FullBeam,
    PartialBeam,
    NoBeam,
    MixedRestAndBeam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletPlacement {
    Above,
    Below,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletElementKind {
    Note,
    Chord,
    Rest,
    GraceNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletBracketStyle {
    SolidHooked,
    SolidFlat,
    DashedHooked,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletNumberAlignment {
    CenteredOnBracket,
    CenteredOnBeam,
    OpticalMassCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletRestCrossingPolicy {
    AllowWithBracket,
    SplitAtRest,
    Disallow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletUnitDuration {
    pub numerator: u32,
    pub denominator: u32,
}

impl TupletUnitDuration {
    pub fn label_code(&self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    pub fn is_valid(&self) -> bool {
        self.numerator > 0 && self.denominator > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletElement {
    pub start_tick: u64,
    pub end_tick: u64,
    pub kind: TupletElementKind,
    pub beam_group_id: Option<u32>,
    pub bar_index: u32,
    pub stem_up: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletSpec {
    pub id: u32,
    pub parent_id: Option<u32>,
    pub actual_notes: u32,
    pub normal_notes: u32,
    pub unit_duration: TupletUnitDuration,
    pub bracket_policy: TupletBracketPolicy,
    pub ratio_display: TupletRatioDisplay,
    pub placement: TupletPlacement,
    pub rest_crossing_policy: TupletRestCrossingPolicy,
    pub allow_cross_barline: bool,
    pub elements: Vec<TupletElement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletEngravingConfig {
    pub max_nesting_depth: usize,
    pub bracket_thickness_tenths: u32,
    pub hook_length_tenths: u32,
    pub vertical_padding_tenths: u32,
    pub number_gap_tenths: u32,
    pub font_scale_bp: u32,
    pub show_ratio_for_non_standard: bool,
    pub show_bracket_when_resting_edge: bool,
    pub show_bracket_when_nested: bool,
    pub collapse_inner_redundant_ratio: bool,
}

impl Default for TupletEngravingConfig {
    fn default() -> Self {
        Self {
            max_nesting_depth: 4,
            bracket_thickness_tenths: 2,
            hook_length_tenths: 8,
            vertical_padding_tenths: 10,
            number_gap_tenths: 4,
            font_scale_bp: 10000,
            show_ratio_for_non_standard: true,
            show_bracket_when_resting_edge: true,
            show_bracket_when_nested: true,
            collapse_inner_redundant_ratio: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletRatioText {
    pub primary_text: String,
    pub actual_text: String,
    pub normal_text: Option<String>,
    pub show_colon: bool,
    pub show_unit_suffix: bool,
    pub estimated_width_tenths: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletBracketGeometry {
    pub style: TupletBracketStyle,
    pub show_bracket: bool,
    pub show_left_hook: bool,
    pub show_right_hook: bool,
    pub left_tick: u64,
    pub right_tick: u64,
    pub left_hook_height_tenths: u32,
    pub right_hook_height_tenths: u32,
    pub number_gap_left_tenths: u32,
    pub number_gap_right_tenths: u32,
    pub vertical_offset_tenths: i32,
    pub nesting_tier: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletLayoutPlan {
    pub tuplet_id: u32,
    pub parent_id: Option<u32>,
    pub nesting_depth: usize,
    pub resolved_placement: TupletPlacement,
    pub beam_coverage: TupletBeamCoverage,
    pub has_internal_rest: bool,
    pub has_edge_rest: bool,
    pub crosses_barline: bool,
    pub is_standard_ratio: bool,
    pub ratio_text: TupletRatioText,
    pub number_alignment: TupletNumberAlignment,
    pub bracket: TupletBracketGeometry,
    pub warning_codes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TupletBatchSummary {
    pub total_count: usize,
    pub bracket_visible_count: usize,
    pub nested_count: usize,
    pub rest_crossing_count: usize,
    pub cross_barline_count: usize,
    pub max_depth: usize,
}

pub fn validate_config(config: &TupletEngravingConfig) -> Result<(), TupletDisplayError> {
    if config.max_nesting_depth == 0 {
        return Err(TupletDisplayError::ZeroNestingLimit);
    }
    if config.font_scale_bp < 5000 || config.font_scale_bp > 20000 {
        return Err(TupletDisplayError::InvalidFontScale {
            scale_bp: config.font_scale_bp,
        });
    }
    if config.bracket_thickness_tenths == 0 || config.bracket_thickness_tenths > 10 {
        return Err(TupletDisplayError::InvalidBracketThickness {
            thickness_tenths: config.bracket_thickness_tenths,
        });
    }
    if config.hook_length_tenths == 0 || config.hook_length_tenths > 30 {
        return Err(TupletDisplayError::InvalidHookLength {
            hook_tenths: config.hook_length_tenths,
        });
    }
    if config.vertical_padding_tenths == 0 || config.vertical_padding_tenths > 60 {
        return Err(TupletDisplayError::InvalidVerticalPadding {
            padding_tenths: config.vertical_padding_tenths,
        });
    }
    Ok(())
}

pub fn compute_gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

pub fn is_standard_tuplet_ratio(actual: u32, normal: u32) -> bool {
    if actual == 0 || normal == 0 || actual == normal {
        return false;
    }
    let divisor = compute_gcd(actual, normal);
    let reduced_actual = actual / divisor;
    let reduced_normal = normal / divisor;
    matches!(
        (reduced_actual, reduced_normal),
        (3, 2) | (2, 3) | (4, 3) | (5, 4) | (6, 4) | (7, 4) | (9, 8)
    )
}

pub fn classify_beam_coverage(elements: &[TupletElement]) -> TupletBeamCoverage {
    let mut active_count = 0usize;
    let mut beamed_count = 0usize;
    let mut rest_count = 0usize;
    let mut first_beam_group: Option<u32> = None;
    let mut single_beam_group = true;

    for element in elements {
        if element.kind == TupletElementKind::GraceNote {
            continue;
        }
        active_count += 1;
        if element.kind == TupletElementKind::Rest {
            rest_count += 1;
            continue;
        }
        if let Some(group_id) = element.beam_group_id {
            beamed_count += 1;
            match first_beam_group {
                None => first_beam_group = Some(group_id),
                Some(existing) if existing != group_id => single_beam_group = false,
                Some(_) => {}
            }
        }
    }

    if active_count == 0 || beamed_count == 0 {
        return TupletBeamCoverage::NoBeam;
    }
    if rest_count > 0 {
        return TupletBeamCoverage::MixedRestAndBeam;
    }
    if beamed_count == active_count && single_beam_group {
        TupletBeamCoverage::FullBeam
    } else {
        TupletBeamCoverage::PartialBeam
    }
}

pub fn resolve_placement(
    spec: &TupletSpec,
    beam_coverage: TupletBeamCoverage,
    nesting_depth: usize,
) -> TupletPlacement {
    match spec.placement {
        TupletPlacement::Above => TupletPlacement::Above,
        TupletPlacement::Below => TupletPlacement::Below,
        TupletPlacement::Auto => {
            let mut up_count = 0usize;
            let mut down_count = 0usize;
            for element in &spec.elements {
                if element.kind == TupletElementKind::Rest {
                    continue;
                }
                if element.stem_up {
                    up_count += 1;
                } else {
                    down_count += 1;
                }
            }
            if nesting_depth > 1 && beam_coverage == TupletBeamCoverage::FullBeam {
                if up_count >= down_count {
                    TupletPlacement::Below
                } else {
                    TupletPlacement::Above
                }
            } else if up_count >= down_count {
                TupletPlacement::Above
            } else {
                TupletPlacement::Below
            }
        }
    }
}

fn compute_estimated_width(text: &str, font_scale_bp: u32) -> u32 {
    let base_tenths = text.chars().count() as u32 * 6;
    base_tenths.saturating_mul(font_scale_bp) / 10000
}

pub fn format_ratio_text(
    spec: &TupletSpec,
    config: &TupletEngravingConfig,
    is_standard: bool,
    nesting_depth: usize,
) -> TupletRatioText {
    let actual_text = spec.actual_notes.to_string();
    let normal_text_value = spec.normal_notes.to_string();

    if config.collapse_inner_redundant_ratio && nesting_depth > 1 && is_standard {
        let width = compute_estimated_width(&actual_text, config.font_scale_bp);
        return TupletRatioText {
            primary_text: actual_text.clone(),
            actual_text,
            normal_text: None,
            show_colon: false,
            show_unit_suffix: false,
            estimated_width_tenths: width,
        };
    }

    match spec.ratio_display {
        TupletRatioDisplay::Hidden => TupletRatioText {
            primary_text: String::new(),
            actual_text,
            normal_text: None,
            show_colon: false,
            show_unit_suffix: false,
            estimated_width_tenths: 0,
        },
        TupletRatioDisplay::NumberOnly => {
            let width = compute_estimated_width(&actual_text, config.font_scale_bp);
            TupletRatioText {
                primary_text: actual_text.clone(),
                actual_text,
                normal_text: None,
                show_colon: false,
                show_unit_suffix: false,
                estimated_width_tenths: width,
            }
        }
        TupletRatioDisplay::RatioWithColon => {
            let primary_text = format!("{actual_text}:{normal_text_value}");
            let width = compute_estimated_width(&primary_text, config.font_scale_bp);
            TupletRatioText {
                primary_text,
                actual_text,
                normal_text: Some(normal_text_value),
                show_colon: true,
                show_unit_suffix: false,
                estimated_width_tenths: width,
            }
        }
        TupletRatioDisplay::RatioWithNormalUnit => {
            let unit_label = spec.unit_duration.label_code();
            let primary_text = format!("{actual_text}:{normal_text_value} ({unit_label})");
            let width = compute_estimated_width(&primary_text, config.font_scale_bp);
            TupletRatioText {
                primary_text,
                actual_text,
                normal_text: Some(normal_text_value),
                show_colon: true,
                show_unit_suffix: true,
                estimated_width_tenths: width,
            }
        }
        TupletRatioDisplay::Auto => {
            if !is_standard && config.show_ratio_for_non_standard {
                let primary_text = format!("{actual_text}:{normal_text_value}");
                let width = compute_estimated_width(&primary_text, config.font_scale_bp);
                TupletRatioText {
                    primary_text,
                    actual_text,
                    normal_text: Some(normal_text_value),
                    show_colon: true,
                    show_unit_suffix: false,
                    estimated_width_tenths: width,
                }
            } else {
                let width = compute_estimated_width(&actual_text, config.font_scale_bp);
                TupletRatioText {
                    primary_text: actual_text.clone(),
                    actual_text,
                    normal_text: None,
                    show_colon: false,
                    show_unit_suffix: false,
                    estimated_width_tenths: width,
                }
            }
        }
    }
}

pub fn should_show_bracket(
    spec: &TupletSpec,
    beam_coverage: TupletBeamCoverage,
    has_edge_rest: bool,
    has_internal_rest: bool,
    nesting_depth: usize,
    crosses_barline: bool,
    config: &TupletEngravingConfig,
) -> bool {
    match spec.bracket_policy {
        TupletBracketPolicy::AlwaysShow => true,
        TupletBracketPolicy::AlwaysHide => false,
        TupletBracketPolicy::Auto => {
            if crosses_barline {
                return true;
            }
            if nesting_depth > 1 && config.show_bracket_when_nested {
                return true;
            }
            if has_edge_rest && config.show_bracket_when_resting_edge {
                return true;
            }
            if has_internal_rest
                && spec.rest_crossing_policy == TupletRestCrossingPolicy::AllowWithBracket
            {
                return true;
            }
            !matches!(beam_coverage, TupletBeamCoverage::FullBeam)
        }
    }
}

struct SpanMetrics {
    start_tick: u64,
    end_tick: u64,
    has_internal_rest: bool,
    has_edge_rest: bool,
    crosses_barline: bool,
}

fn inspect_span(spec: &TupletSpec) -> Result<SpanMetrics, TupletDisplayError> {
    if spec.elements.is_empty() {
        return Err(TupletDisplayError::EmptySpan { tuplet_id: spec.id });
    }

    let mut start_tick = u64::MAX;
    let mut end_tick = 0u64;
    let mut first_bar: Option<u32> = None;
    let mut crosses_barline = false;
    let mut non_grace_indices = Vec::new();

    for (idx, element) in spec.elements.iter().enumerate() {
        if element.kind != TupletElementKind::GraceNote && element.end_tick <= element.start_tick {
            return Err(TupletDisplayError::InvalidElementRange {
                tuplet_id: spec.id,
                start_tick: element.start_tick,
                end_tick: element.end_tick,
            });
        }
        if element.kind == TupletElementKind::GraceNote && element.end_tick < element.start_tick {
            return Err(TupletDisplayError::InvalidElementRange {
                tuplet_id: spec.id,
                start_tick: element.start_tick,
                end_tick: element.end_tick,
            });
        }
        if element.start_tick < start_tick {
            start_tick = element.start_tick;
        }
        if element.end_tick > end_tick {
            end_tick = element.end_tick;
        }
        match first_bar {
            None => first_bar = Some(element.bar_index),
            Some(bar) if bar != element.bar_index => crosses_barline = true,
            Some(_) => {}
        }
        if element.kind != TupletElementKind::GraceNote {
            non_grace_indices.push(idx);
        }
    }

    if crosses_barline && !spec.allow_cross_barline {
        return Err(TupletDisplayError::CrossBarlineDisallowed { tuplet_id: spec.id });
    }

    let mut has_edge_rest = false;
    let mut has_internal_rest = false;

    if let (Some(&first_idx), Some(&last_idx)) =
        (non_grace_indices.first(), non_grace_indices.last())
    {
        for &idx in &non_grace_indices {
            let element = spec.elements[idx];
            if element.kind == TupletElementKind::Rest {
                if idx == first_idx || idx == last_idx {
                    has_edge_rest = true;
                } else {
                    has_internal_rest = true;
                }
            }
        }
    }

    if has_internal_rest || has_edge_rest {
        match spec.rest_crossing_policy {
            TupletRestCrossingPolicy::Disallow | TupletRestCrossingPolicy::SplitAtRest => {
                for element in &spec.elements {
                    if element.kind == TupletElementKind::Rest {
                        return Err(TupletDisplayError::UnmatchedRestBreak {
                            tuplet_id: spec.id,
                            rest_start: element.start_tick,
                            rest_end: element.end_tick,
                        });
                    }
                }
            }
            TupletRestCrossingPolicy::AllowWithBracket => {}
        }
    }

    Ok(SpanMetrics {
        start_tick,
        end_tick,
        has_internal_rest,
        has_edge_rest,
        crosses_barline,
    })
}

fn compute_nesting_depths(
    spec_map: &BTreeMap<u32, &TupletSpec>,
    max_depth: usize,
) -> Result<BTreeMap<u32, usize>, TupletDisplayError> {
    let mut depths = BTreeMap::new();

    for &tuplet_id in spec_map.keys() {
        let mut current = tuplet_id;
        let mut visited = BTreeSet::new();
        let mut depth = 1usize;

        while let Some(spec) = spec_map.get(&current) {
            if !visited.insert(current) {
                return Err(TupletDisplayError::CyclicNesting { tuplet_id });
            }
            match spec.parent_id {
                None => break,
                Some(parent_id) => {
                    if !spec_map.contains_key(&parent_id) {
                        return Err(TupletDisplayError::UnknownParent {
                            tuplet_id: current,
                            parent_id,
                        });
                    }
                    depth += 1;
                    if depth > max_depth {
                        return Err(TupletDisplayError::ExcessiveNestingDepth {
                            tuplet_id,
                            depth,
                            max_depth,
                        });
                    }
                    current = parent_id;
                }
            }
        }
        depths.insert(tuplet_id, depth);
    }

    Ok(depths)
}

fn compute_nesting_tiers(
    spec_map: &BTreeMap<u32, &TupletSpec>,
    depths: &BTreeMap<u32, usize>,
) -> BTreeMap<u32, usize> {
    let mut tiers = BTreeMap::new();
    let mut order: Vec<(usize, u32)> = depths.iter().map(|(&id, &depth)| (depth, id)).collect();
    order.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    for (_, id) in order {
        tiers.entry(id).or_insert(0usize);
        if let Some(spec) = spec_map.get(&id)
            && let Some(parent_id) = spec.parent_id
        {
            let child_tier = match tiers.get(&id) {
                Some(&value) => value,
                None => 0usize,
            };
            let entry = tiers.entry(parent_id).or_insert(0usize);
            if child_tier + 1 > *entry {
                *entry = child_tier + 1;
            }
        }
    }

    tiers
}

pub fn validate_and_layout_tuplets(
    specs: &[TupletSpec],
    config: &TupletEngravingConfig,
) -> Result<BTreeMap<u32, TupletLayoutPlan>, TupletDisplayError> {
    validate_config(config)?;

    let mut spec_map: BTreeMap<u32, &TupletSpec> = BTreeMap::new();
    let mut metrics_map: BTreeMap<u32, SpanMetrics> = BTreeMap::new();
    let mut siblings_by_parent: BTreeMap<Option<u32>, Vec<(u64, u64, u32)>> = BTreeMap::new();

    for spec in specs {
        if spec_map.contains_key(&spec.id) {
            return Err(TupletDisplayError::DuplicateTupletId { tuplet_id: spec.id });
        }
        if spec.actual_notes == 0
            || spec.normal_notes == 0
            || spec.actual_notes == spec.normal_notes
        {
            return Err(TupletDisplayError::InvalidRatio {
                tuplet_id: spec.id,
                actual: spec.actual_notes,
                normal: spec.normal_notes,
            });
        }
        if !spec.unit_duration.is_valid() {
            return Err(TupletDisplayError::InvalidUnitDuration {
                tuplet_id: spec.id,
                numerator: spec.unit_duration.numerator,
                denominator: spec.unit_duration.denominator,
            });
        }
        let metrics = inspect_span(spec)?;
        siblings_by_parent.entry(spec.parent_id).or_default().push((
            metrics.start_tick,
            metrics.end_tick,
            spec.id,
        ));
        spec_map.insert(spec.id, spec);
        metrics_map.insert(spec.id, metrics);
    }

    let depths = compute_nesting_depths(&spec_map, config.max_nesting_depth)?;

    for (&id, spec) in &spec_map {
        if let Some(parent_id) = spec.parent_id
            && let (Some(child_metrics), Some(parent_metrics)) =
                (metrics_map.get(&id), metrics_map.get(&parent_id))
            && (child_metrics.start_tick < parent_metrics.start_tick
                || child_metrics.end_tick > parent_metrics.end_tick)
        {
            return Err(TupletDisplayError::ParentSpanOverflow {
                tuplet_id: id,
                parent_id,
            });
        }
    }

    for siblings in siblings_by_parent.values_mut() {
        siblings.sort_by_key(|entry| (entry.0, entry.1, entry.2));
        for pair in siblings.windows(2) {
            let first = pair[0];
            let second = pair[1];
            if second.0 < first.1 {
                return Err(TupletDisplayError::OverlappingSibling {
                    first_id: first.2,
                    second_id: second.2,
                });
            }
        }
    }

    let tiers = compute_nesting_tiers(&spec_map, &depths);
    let mut plans = BTreeMap::new();

    for (&id, spec) in &spec_map {
        let metrics = match metrics_map.get(&id) {
            Some(value) => value,
            None => continue,
        };
        let nesting_depth = match depths.get(&id) {
            Some(&value) => value,
            None => 1usize,
        };
        let nesting_tier = match tiers.get(&id) {
            Some(&value) => value,
            None => 0usize,
        };
        let beam_coverage = classify_beam_coverage(&spec.elements);
        let resolved_placement = resolve_placement(spec, beam_coverage, nesting_depth);
        let is_standard_ratio = is_standard_tuplet_ratio(spec.actual_notes, spec.normal_notes);
        let ratio_text = format_ratio_text(spec, config, is_standard_ratio, nesting_depth);
        let show_bracket = should_show_bracket(
            spec,
            beam_coverage,
            metrics.has_edge_rest,
            metrics.has_internal_rest,
            nesting_depth,
            metrics.crosses_barline,
            config,
        );

        let mut warning_codes = BTreeSet::new();
        if metrics.crosses_barline {
            warning_codes.insert(String::from("CROSS_BARLINE_TUPLET"));
        }
        if metrics.has_edge_rest {
            warning_codes.insert(String::from("EDGE_REST_BRACKET_REQUIRED"));
        }
        if metrics.has_internal_rest {
            warning_codes.insert(String::from("INTERNAL_REST_SPAN"));
        }
        if nesting_depth > 1 {
            warning_codes.insert(String::from("NESTED_TUPLET"));
        }

        let style = if !show_bracket {
            TupletBracketStyle::None
        } else if metrics.crosses_barline {
            TupletBracketStyle::DashedHooked
        } else if beam_coverage == TupletBeamCoverage::FullBeam && !metrics.has_edge_rest {
            TupletBracketStyle::SolidFlat
        } else {
            TupletBracketStyle::SolidHooked
        };

        let show_left_hook = show_bracket && style != TupletBracketStyle::SolidFlat;
        let show_right_hook = show_bracket && style != TupletBracketStyle::SolidFlat;
        let half_gap = if ratio_text.estimated_width_tenths > 0 {
            ratio_text.estimated_width_tenths / 2 + config.number_gap_tenths
        } else {
            0
        };
        let tier_step = config.vertical_padding_tenths + config.hook_length_tenths;
        let abs_offset =
            config.vertical_padding_tenths as i32 + (nesting_tier as i32) * (tier_step as i32);
        let vertical_offset_tenths = match resolved_placement {
            TupletPlacement::Above | TupletPlacement::Auto => abs_offset,
            TupletPlacement::Below => -abs_offset,
        };

        let number_alignment = if metrics.has_edge_rest {
            TupletNumberAlignment::OpticalMassCenter
        } else if show_bracket {
            TupletNumberAlignment::CenteredOnBracket
        } else {
            TupletNumberAlignment::CenteredOnBeam
        };

        let bracket = TupletBracketGeometry {
            style,
            show_bracket,
            show_left_hook,
            show_right_hook,
            left_tick: metrics.start_tick,
            right_tick: metrics.end_tick,
            left_hook_height_tenths: if show_left_hook {
                config.hook_length_tenths
            } else {
                0
            },
            right_hook_height_tenths: if show_right_hook {
                config.hook_length_tenths
            } else {
                0
            },
            number_gap_left_tenths: half_gap,
            number_gap_right_tenths: half_gap,
            vertical_offset_tenths,
            nesting_tier,
        };

        plans.insert(
            id,
            TupletLayoutPlan {
                tuplet_id: id,
                parent_id: spec.parent_id,
                nesting_depth,
                resolved_placement,
                beam_coverage,
                has_internal_rest: metrics.has_internal_rest,
                has_edge_rest: metrics.has_edge_rest,
                crosses_barline: metrics.crosses_barline,
                is_standard_ratio,
                ratio_text,
                number_alignment,
                bracket,
                warning_codes,
            },
        );
    }

    Ok(plans)
}

pub fn summarize_tuplet_batch(plans: &BTreeMap<u32, TupletLayoutPlan>) -> TupletBatchSummary {
    let mut summary = TupletBatchSummary {
        total_count: plans.len(),
        ..TupletBatchSummary::default()
    };

    for plan in plans.values() {
        if plan.bracket.show_bracket {
            summary.bracket_visible_count += 1;
        }
        if plan.nesting_depth > 1 {
            summary.nested_count += 1;
        }
        if plan.has_internal_rest || plan.has_edge_rest {
            summary.rest_crossing_count += 1;
        }
        if plan.crosses_barline {
            summary.cross_barline_count += 1;
        }
        if plan.nesting_depth > summary.max_depth {
            summary.max_depth = plan.nesting_depth;
        }
    }

    summary
}

#[cfg(test)]
mod tests;
