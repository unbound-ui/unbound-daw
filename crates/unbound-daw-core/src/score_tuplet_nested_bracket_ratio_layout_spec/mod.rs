use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rational {
    numerator: u64,
    denominator: u64,
}

impl Rational {
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, TupletSpecError> {
        if denominator == 0 {
            return Err(TupletSpecError::ZeroDenominator);
        }
        Self::from_u128_pair(u128::from(numerator), u128::from(denominator))
    }

    fn from_u128_pair(numerator: u128, denominator: u128) -> Result<Self, TupletSpecError> {
        if denominator == 0 {
            return Err(TupletSpecError::ZeroDenominator);
        }
        if numerator == 0 {
            return Ok(Self {
                numerator: 0,
                denominator: 1,
            });
        }
        let divisor = gcd_u128(numerator, denominator);
        let reduced_num = numerator / divisor;
        let reduced_den = denominator / divisor;
        let num_u64 =
            u64::try_from(reduced_num).map_err(|_| TupletSpecError::ArithmeticOverflow)?;
        let den_u64 =
            u64::try_from(reduced_den).map_err(|_| TupletSpecError::ArithmeticOverflow)?;
        Ok(Self {
            numerator: num_u64,
            denominator: den_u64,
        })
    }

    pub fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub fn one() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }

    pub fn from_integer(value: u64) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    pub fn numerator(self) -> u64 {
        self.numerator
    }

    pub fn denominator(self) -> u64 {
        self.denominator
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let lhs_num = u128::from(self.numerator);
        let lhs_den = u128::from(self.denominator);
        let rhs_num = u128::from(rhs.numerator);
        let rhs_den = u128::from(rhs.denominator);
        let left = lhs_num
            .checked_mul(rhs_den)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let right = rhs_num
            .checked_mul(lhs_den)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let num = left
            .checked_add(right)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let den = lhs_den
            .checked_mul(rhs_den)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::from_u128_pair(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let lhs_num = u128::from(self.numerator);
        let lhs_den = u128::from(self.denominator);
        let rhs_num = u128::from(rhs.numerator);
        let rhs_den = u128::from(rhs.denominator);
        let left = lhs_num
            .checked_mul(rhs_den)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let right = rhs_num
            .checked_mul(lhs_den)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        if left < right {
            return Err(TupletSpecError::NegativeSubtraction);
        }
        let num = left - right;
        let den = lhs_den
            .checked_mul(rhs_den)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::from_u128_pair(num, den)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let num = u128::from(self.numerator)
            .checked_mul(u128::from(rhs.numerator))
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.denominator)
            .checked_mul(u128::from(rhs.denominator))
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::from_u128_pair(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, TupletSpecError> {
        if rhs.numerator == 0 {
            return Err(TupletSpecError::DivisionByZero);
        }
        let num = u128::from(self.numerator)
            .checked_mul(u128::from(rhs.denominator))
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let den = u128::from(self.denominator)
            .checked_mul(u128::from(rhs.numerator))
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::from_u128_pair(num, den)
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Self) -> Ordering {
        let lhs = u128::from(self.numerator) * u128::from(other.denominator);
        let rhs = u128::from(other.numerator) * u128::from(self.denominator);
        lhs.cmp(&rhs)
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator == 1 {
            write!(f, "{}", self.numerator)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeterKind {
    Simple,
    Compound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteUnitSymbol {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl NoteUnitSymbol {
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Whole => "𝅝",
            Self::Half => "𝅗𝅥",
            Self::Quarter => "♩",
            Self::Eighth => "♪",
            Self::Sixteenth => "𝅘𝅥𝅯",
            Self::ThirtySecond => "𝅘𝅥𝅰",
        }
    }

    pub fn whole_note_fraction(self) -> Rational {
        match self {
            Self::Whole => Rational {
                numerator: 1,
                denominator: 1,
            },
            Self::Half => Rational {
                numerator: 1,
                denominator: 2,
            },
            Self::Quarter => Rational {
                numerator: 1,
                denominator: 4,
            },
            Self::Eighth => Rational {
                numerator: 1,
                denominator: 8,
            },
            Self::Sixteenth => Rational {
                numerator: 1,
                denominator: 16,
            },
            Self::ThirtySecond => Rational {
                numerator: 1,
                denominator: 32,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TupletRatio {
    actual: u32,
    normal: u32,
}

impl TupletRatio {
    pub fn new(actual: u32, normal: u32) -> Result<Self, TupletSpecError> {
        if actual == 0 || normal == 0 || actual == normal {
            return Err(TupletSpecError::InvalidRatio { actual, normal });
        }
        Ok(Self { actual, normal })
    }

    pub fn actual(self) -> u32 {
        self.actual
    }

    pub fn normal(self) -> u32 {
        self.normal
    }

    pub fn duration_scale_factor(self) -> Result<Rational, TupletSpecError> {
        Rational::new(u64::from(self.normal), u64::from(self.actual))
    }

    pub fn is_single_numeral_default(self, meter_kind: MeterKind) -> bool {
        match meter_kind {
            MeterKind::Simple => matches!((self.actual, self.normal), (3, 2) | (6, 4)),
            MeterKind::Compound => matches!((self.actual, self.normal), (2, 3) | (4, 3)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TupletLabelPolicy {
    Hidden,
    NumeralOnly,
    Ratio,
    NumeralWithUnitSymbol,
    RatioWithUnitSymbol,
    AutoStandard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TupletBracketPolicy {
    Auto,
    AlwaysShow,
    AlwaysHide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlacementSide {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TupletBracketVisibilityReason {
    PolicyAlwaysShow,
    PolicyAlwaysHide,
    HiddenByMatchingFullBeam,
    ShownDueToUnbeamedEvents,
    ShownDueToOuterRest,
    ShownDueToMultipleBeamGroups,
    ShownDueToBeamSpanMismatch,
    ShownDueToNestedHierarchy,
    ShownDueToOppositeBeamSide,
}

impl TupletBracketVisibilityReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::PolicyAlwaysShow => "策略要求始终显示连音符括号",
            Self::PolicyAlwaysHide => "策略要求始终隐藏连音符括号",
            Self::HiddenByMatchingFullBeam => "连音符范围内全符杠同跨度且同侧，按规范自动隐藏括号",
            Self::ShownDueToUnbeamedEvents => {
                "连音符包含未连符杠的音符或休止符，需显示括号以明确跨度"
            }
            Self::ShownDueToOuterRest => "连音符首尾存在休止符，需显示括号以界定起止边界",
            Self::ShownDueToMultipleBeamGroups => "连音符跨越多个独立符杠组，需显示括号以统一标识",
            Self::ShownDueToBeamSpanMismatch => {
                "符杠跨度超出连音符边界，需显示括号以区分实际连音范围"
            }
            Self::ShownDueToNestedHierarchy => "存在多层嵌套连音结构，需显示括号以清晰表达外扩层级",
            Self::ShownDueToOppositeBeamSide => {
                "连音符位于符杠异侧（符头侧），需显示括号以明确归属"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreEventInput {
    pub event_id: u32,
    pub measure_index: u32,
    pub written_duration: Rational,
    pub is_rest: bool,
    pub beam_group_id: Option<u32>,
    pub beam_side: Option<PlacementSide>,
    pub x_milli_spaces: i64,
    pub anchor_y_milli_spaces: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureBoundarySpec {
    pub measure_index: u32,
    pub capacity: Rational,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletSpanInput {
    pub tuplet_id: u32,
    pub parent_tuplet_id: Option<u32>,
    pub start_event_index: usize,
    pub end_event_index: usize,
    pub ratio: TupletRatio,
    pub unit_symbol: NoteUnitSymbol,
    pub label_policy: TupletLabelPolicy,
    pub bracket_policy: TupletBracketPolicy,
    pub preferred_side: PlacementSide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletLayoutConfig {
    pub meter_kind: MeterKind,
    pub max_nesting_depth: usize,
    pub force_bracket_on_nested: bool,
    pub base_clearance_milli_spaces: i64,
    pub tier_step_milli_spaces: i64,
    pub hook_length_milli_spaces: i64,
    pub label_char_width_milli_spaces: i64,
    pub label_padding_milli_spaces: i64,
    pub validate_written_duration_sum: bool,
}

impl Default for TupletLayoutConfig {
    fn default() -> Self {
        Self {
            meter_kind: MeterKind::Simple,
            max_nesting_depth: 4,
            force_bracket_on_nested: true,
            base_clearance_milli_spaces: 1000,
            tier_step_milli_spaces: 1400,
            hook_length_milli_spaces: 800,
            label_char_width_milli_spaces: 520,
            label_padding_milli_spaces: 300,
            validate_written_duration_sum: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletSpecError {
    ZeroDenominator,
    ArithmeticOverflow,
    NegativeSubtraction,
    DivisionByZero,
    InvalidRatio {
        actual: u32,
        normal: u32,
    },
    DuplicateTupletId {
        tuplet_id: u32,
    },
    EmptyOrInvertedSpan {
        tuplet_id: u32,
        start_index: usize,
        end_index: usize,
    },
    EventIndexOutOfBounds {
        tuplet_id: u32,
        index: usize,
        event_count: usize,
    },
    TupletCrossesBarline {
        tuplet_id: u32,
        start_measure: u32,
        end_measure: u32,
    },
    MissingMeasureSpec {
        measure_index: u32,
    },
    MeasureCapacityExceeded {
        measure_index: u32,
        actual_duration: Rational,
        measure_capacity: Rational,
    },
    IllegalCrossingNesting {
        first_tuplet_id: u32,
        second_tuplet_id: u32,
    },
    DuplicateSpanNesting {
        first_tuplet_id: u32,
        second_tuplet_id: u32,
    },
    MissingParentTuplet {
        tuplet_id: u32,
        parent_tuplet_id: u32,
    },
    InvalidParentContainment {
        tuplet_id: u32,
        parent_tuplet_id: u32,
    },
    CyclicNesting {
        tuplet_id: u32,
    },
    NestingDepthExceeded {
        tuplet_id: u32,
        depth: usize,
        max_depth: usize,
    },
    WrittenDurationMismatch {
        tuplet_id: u32,
        target_written: Rational,
        observed_written: Rational,
    },
}

impl fmt::Display for TupletSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "有理数分母不能为零"),
            Self::ArithmeticOverflow => write!(f, "有理数时值计算发生数值溢出"),
            Self::NegativeSubtraction => write!(f, "有理数相减结果不能为负值"),
            Self::DivisionByZero => write!(f, "有理数除法除数不能为零"),
            Self::InvalidRatio { actual, normal } => {
                write!(
                    f,
                    "非法的连音符比例 {}:{}：实际音数与常规音数必须大于零且互不相等",
                    actual, normal
                )
            }
            Self::DuplicateTupletId { tuplet_id } => {
                write!(f, "检测到重复的连音符编号 {}", tuplet_id)
            }
            Self::EmptyOrInvertedSpan {
                tuplet_id,
                start_index,
                end_index,
            } => {
                write!(
                    f,
                    "连音符 {} 的事件跨度无效：起始索引 {} 大于结束索引 {}",
                    tuplet_id, start_index, end_index
                )
            }
            Self::EventIndexOutOfBounds {
                tuplet_id,
                index,
                event_count,
            } => {
                write!(
                    f,
                    "连音符 {} 引用的事件索引 {} 超出当前事件总数 {}",
                    tuplet_id, index, event_count
                )
            }
            Self::TupletCrossesBarline {
                tuplet_id,
                start_measure,
                end_measure,
            } => {
                write!(
                    f,
                    "连音符 {} 越界跨越小节线：起始于第 {} 小节，结束于第 {} 小节",
                    tuplet_id, start_measure, end_measure
                )
            }
            Self::MissingMeasureSpec { measure_index } => {
                write!(f, "缺少第 {} 小节的拍号容量规范定义", measure_index)
            }
            Self::MeasureCapacityExceeded {
                measure_index,
                actual_duration,
                measure_capacity,
            } => {
                write!(
                    f,
                    "第 {} 小节缩减后实际总时值 {} 超出小节容量上限 {}",
                    measure_index, actual_duration, measure_capacity
                )
            }
            Self::IllegalCrossingNesting {
                first_tuplet_id,
                second_tuplet_id,
            } => {
                write!(
                    f,
                    "连音符 {} 与连音符 {} 发生非法交叉重叠，必须满足严格包含或完全分离",
                    first_tuplet_id, second_tuplet_id
                )
            }
            Self::DuplicateSpanNesting {
                first_tuplet_id,
                second_tuplet_id,
            } => {
                write!(
                    f,
                    "连音符 {} 与连音符 {} 占据完全相同的事件跨度，无法确定唯一嵌套顺序",
                    first_tuplet_id, second_tuplet_id
                )
            }
            Self::MissingParentTuplet {
                tuplet_id,
                parent_tuplet_id,
            } => {
                write!(
                    f,
                    "连音符 {} 声明的父级连音符 {} 不存在",
                    tuplet_id, parent_tuplet_id
                )
            }
            Self::InvalidParentContainment {
                tuplet_id,
                parent_tuplet_id,
            } => {
                write!(
                    f,
                    "连音符 {} 未被声明的父级连音符 {} 严格包含",
                    tuplet_id, parent_tuplet_id
                )
            }
            Self::CyclicNesting { tuplet_id } => {
                write!(f, "连音符 {} 存在循环嵌套引用", tuplet_id)
            }
            Self::NestingDepthExceeded {
                tuplet_id,
                depth,
                max_depth,
            } => {
                write!(
                    f,
                    "连音符 {} 的嵌套层级 {} 超过允许上限 {}",
                    tuplet_id, depth, max_depth
                )
            }
            Self::WrittenDurationMismatch {
                tuplet_id,
                target_written,
                observed_written,
            } => {
                write!(
                    f,
                    "连音符 {} 的局部记谱时值总和 {} 与比例目标时值 {} 不一致",
                    tuplet_id, observed_written, target_written
                )
            }
        }
    }
}

impl std::error::Error for TupletSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaledEventTimelineItem {
    pub event_index: usize,
    pub event_id: u32,
    pub measure_index: u32,
    pub written_duration: Rational,
    pub cumulative_scale_factor: Rational,
    pub sounding_duration: Rational,
    pub measure_onset: Rational,
    pub enclosing_tuplet_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletBracketGeometry {
    pub left_x_milli_spaces: i64,
    pub right_x_milli_spaces: i64,
    pub line_y_milli_spaces: i64,
    pub hook_tip_y_milli_spaces: i64,
    pub label_center_x_milli_spaces: i64,
    pub label_gap_left_x_milli_spaces: i64,
    pub label_gap_right_x_milli_spaces: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTupletLayout {
    pub tuplet_id: u32,
    pub parent_tuplet_id: Option<u32>,
    pub child_tuplet_ids: Vec<u32>,
    pub measure_index: u32,
    pub nesting_depth: usize,
    pub outward_tier: usize,
    pub local_scale_factor: Rational,
    pub cumulative_scale_factor: Rational,
    pub written_total_duration: Rational,
    pub sounding_total_duration: Rational,
    pub label_text: String,
    pub show_bracket: bool,
    pub bracket_reason: TupletBracketVisibilityReason,
    pub side: PlacementSide,
    pub geometry: TupletBracketGeometry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TupletDiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletDiagnostic {
    pub tuplet_id: Option<u32>,
    pub severity: TupletDiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletLayoutPlan {
    pub events: Vec<ScaledEventTimelineItem>,
    pub tuplets: BTreeMap<u32, ResolvedTupletLayout>,
    pub measure_sounding_totals: BTreeMap<u32, Rational>,
    pub diagnostics: Vec<TupletDiagnostic>,
}

pub fn format_tuplet_label(
    ratio: TupletRatio,
    unit_symbol: NoteUnitSymbol,
    policy: TupletLabelPolicy,
    meter_kind: MeterKind,
) -> String {
    match policy {
        TupletLabelPolicy::Hidden => String::new(),
        TupletLabelPolicy::NumeralOnly => format!("{}", ratio.actual()),
        TupletLabelPolicy::Ratio => format!("{}:{}", ratio.actual(), ratio.normal()),
        TupletLabelPolicy::NumeralWithUnitSymbol => {
            format!("{}{}", ratio.actual(), unit_symbol.glyph())
        }
        TupletLabelPolicy::RatioWithUnitSymbol => {
            format!(
                "{}{}:{}{}",
                ratio.actual(),
                unit_symbol.glyph(),
                ratio.normal(),
                unit_symbol.glyph()
            )
        }
        TupletLabelPolicy::AutoStandard => {
            if ratio.is_single_numeral_default(meter_kind) {
                format!("{}", ratio.actual())
            } else {
                format!("{}:{}", ratio.actual(), ratio.normal())
            }
        }
    }
}

fn strictly_contains(outer: &TupletSpanInput, inner: &TupletSpanInput) -> bool {
    outer.start_event_index <= inner.start_event_index
        && outer.end_event_index >= inner.end_event_index
        && (outer.start_event_index < inner.start_event_index
            || outer.end_event_index > inner.end_event_index)
}

fn spans_cross(a: &TupletSpanInput, b: &TupletSpanInput) -> bool {
    let a_before_b = a.start_event_index < b.start_event_index
        && b.start_event_index <= a.end_event_index
        && a.end_event_index < b.end_event_index;
    let b_before_a = b.start_event_index < a.start_event_index
        && a.start_event_index <= b.end_event_index
        && b.end_event_index < a.end_event_index;
    a_before_b || b_before_a
}

fn evaluate_bracket_decision(
    tuplet: &TupletSpanInput,
    events: &[ScoreEventInput],
    measure_index: u32,
    nesting_depth: usize,
    has_children: bool,
    config: &TupletLayoutConfig,
) -> (bool, TupletBracketVisibilityReason) {
    match tuplet.bracket_policy {
        TupletBracketPolicy::AlwaysShow => {
            return (true, TupletBracketVisibilityReason::PolicyAlwaysShow);
        }
        TupletBracketPolicy::AlwaysHide => {
            return (false, TupletBracketVisibilityReason::PolicyAlwaysHide);
        }
        TupletBracketPolicy::Auto => {}
    }

    if config.force_bracket_on_nested && (nesting_depth > 0 || has_children) {
        return (
            true,
            TupletBracketVisibilityReason::ShownDueToNestedHierarchy,
        );
    }

    let first_event = &events[tuplet.start_event_index];
    let last_event = &events[tuplet.end_event_index];
    if first_event.is_rest || last_event.is_rest {
        return (true, TupletBracketVisibilityReason::ShownDueToOuterRest);
    }

    let mut beam_groups = BTreeSet::new();
    let mut beam_sides = BTreeSet::new();
    for event in &events[tuplet.start_event_index..=tuplet.end_event_index] {
        match event.beam_group_id {
            Some(group_id) => {
                beam_groups.insert(group_id);
            }
            None => {
                return (
                    true,
                    TupletBracketVisibilityReason::ShownDueToUnbeamedEvents,
                );
            }
        }
        if let Some(side) = event.beam_side {
            beam_sides.insert(side);
        }
    }

    if beam_groups.len() > 1 {
        return (
            true,
            TupletBracketVisibilityReason::ShownDueToMultipleBeamGroups,
        );
    }

    let Some(&group_id) = beam_groups.iter().next() else {
        return (
            true,
            TupletBracketVisibilityReason::ShownDueToUnbeamedEvents,
        );
    };

    for (idx, event) in events.iter().enumerate() {
        if event.measure_index != measure_index {
            continue;
        }
        let inside_span = idx >= tuplet.start_event_index && idx <= tuplet.end_event_index;
        if !inside_span && event.beam_group_id == Some(group_id) {
            return (
                true,
                TupletBracketVisibilityReason::ShownDueToBeamSpanMismatch,
            );
        }
    }

    if beam_sides.len() != 1 || beam_sides.iter().next().copied() != Some(tuplet.preferred_side) {
        return (
            true,
            TupletBracketVisibilityReason::ShownDueToOppositeBeamSide,
        );
    }

    (
        false,
        TupletBracketVisibilityReason::HiddenByMatchingFullBeam,
    )
}

fn compute_outward_tier(
    tuplet_id: u32,
    children_map: &BTreeMap<u32, Vec<u32>>,
    memo: &mut BTreeMap<u32, usize>,
) -> usize {
    if let Some(&cached) = memo.get(&tuplet_id) {
        return cached;
    }
    let tier = match children_map.get(&tuplet_id) {
        Some(children) if !children.is_empty() => {
            let mut max_child = 0usize;
            for &child_id in children {
                let child_tier = compute_outward_tier(child_id, children_map, memo);
                if child_tier + 1 > max_child {
                    max_child = child_tier + 1;
                }
            }
            max_child
        }
        _ => 0,
    };
    memo.insert(tuplet_id, tier);
    tier
}

pub fn build_tuplet_layout_plan(
    measures: &[MeasureBoundarySpec],
    events: &[ScoreEventInput],
    tuplets: &[TupletSpanInput],
    config: &TupletLayoutConfig,
) -> Result<TupletLayoutPlan, TupletSpecError> {
    let mut measure_capacities = BTreeMap::new();
    for spec in measures {
        measure_capacities.insert(spec.measure_index, spec.capacity);
    }

    for event in events {
        if !measure_capacities.contains_key(&event.measure_index) {
            return Err(TupletSpecError::MissingMeasureSpec {
                measure_index: event.measure_index,
            });
        }
    }

    let mut tuplet_by_id = BTreeMap::new();
    let mut tuplet_measures = BTreeMap::new();
    for tuplet in tuplets {
        if tuplet_by_id.insert(tuplet.tuplet_id, tuplet).is_some() {
            return Err(TupletSpecError::DuplicateTupletId {
                tuplet_id: tuplet.tuplet_id,
            });
        }
        if tuplet.start_event_index > tuplet.end_event_index {
            return Err(TupletSpecError::EmptyOrInvertedSpan {
                tuplet_id: tuplet.tuplet_id,
                start_index: tuplet.start_event_index,
                end_index: tuplet.end_event_index,
            });
        }
        if tuplet.end_event_index >= events.len() {
            return Err(TupletSpecError::EventIndexOutOfBounds {
                tuplet_id: tuplet.tuplet_id,
                index: tuplet.end_event_index,
                event_count: events.len(),
            });
        }

        let start_measure = events[tuplet.start_event_index].measure_index;
        for event in &events[tuplet.start_event_index..=tuplet.end_event_index] {
            if event.measure_index != start_measure {
                return Err(TupletSpecError::TupletCrossesBarline {
                    tuplet_id: tuplet.tuplet_id,
                    start_measure,
                    end_measure: event.measure_index,
                });
            }
        }
        tuplet_measures.insert(tuplet.tuplet_id, start_measure);
    }

    for (idx_a, a) in tuplets.iter().enumerate() {
        for b in tuplets.iter().skip(idx_a + 1) {
            if a.start_event_index == b.start_event_index && a.end_event_index == b.end_event_index
            {
                return Err(TupletSpecError::DuplicateSpanNesting {
                    first_tuplet_id: a.tuplet_id,
                    second_tuplet_id: b.tuplet_id,
                });
            }
            if spans_cross(a, b) {
                return Err(TupletSpecError::IllegalCrossingNesting {
                    first_tuplet_id: a.tuplet_id,
                    second_tuplet_id: b.tuplet_id,
                });
            }
        }
    }

    let mut parent_map: BTreeMap<u32, Option<u32>> = BTreeMap::new();
    let mut children_map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for tuplet in tuplets {
        children_map.insert(tuplet.tuplet_id, Vec::new());
    }

    for tuplet in tuplets {
        let inferred_parent = tuplets
            .iter()
            .filter(|candidate| strictly_contains(candidate, tuplet))
            .min_by_key(|candidate| {
                (
                    candidate.end_event_index - candidate.start_event_index,
                    candidate.tuplet_id,
                )
            })
            .map(|candidate| candidate.tuplet_id);

        if let Some(declared_parent_id) = tuplet.parent_tuplet_id {
            let Some(parent_ref) = tuplet_by_id.get(&declared_parent_id) else {
                return Err(TupletSpecError::MissingParentTuplet {
                    tuplet_id: tuplet.tuplet_id,
                    parent_tuplet_id: declared_parent_id,
                });
            };
            if declared_parent_id == tuplet.tuplet_id {
                return Err(TupletSpecError::CyclicNesting {
                    tuplet_id: tuplet.tuplet_id,
                });
            }
            if !strictly_contains(parent_ref, tuplet) {
                return Err(TupletSpecError::InvalidParentContainment {
                    tuplet_id: tuplet.tuplet_id,
                    parent_tuplet_id: declared_parent_id,
                });
            }
            parent_map.insert(tuplet.tuplet_id, Some(declared_parent_id));
            if let Some(list) = children_map.get_mut(&declared_parent_id) {
                list.push(tuplet.tuplet_id);
            }
        } else {
            parent_map.insert(tuplet.tuplet_id, inferred_parent);
            if let Some(pid) = inferred_parent
                && let Some(list) = children_map.get_mut(&pid)
            {
                list.push(tuplet.tuplet_id);
            }
        }
    }

    for child_list in children_map.values_mut() {
        child_list.sort_by_key(|cid| match tuplet_by_id.get(cid) {
            Some(t) => (t.start_event_index, t.tuplet_id),
            None => (usize::MAX, *cid),
        });
    }

    let mut depth_map: BTreeMap<u32, usize> = BTreeMap::new();
    let mut cumulative_scale_map: BTreeMap<u32, Rational> = BTreeMap::new();
    let mut ancestor_chain_map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for &tuplet_id in tuplet_by_id.keys() {
        let mut visited = BTreeSet::new();
        let mut chain_rev = Vec::new();
        let mut current = Some(tuplet_id);
        while let Some(curr_id) = current {
            if !visited.insert(curr_id) {
                return Err(TupletSpecError::CyclicNesting { tuplet_id });
            }
            chain_rev.push(curr_id);
            current = parent_map.get(&curr_id).copied().flatten();
        }
        chain_rev.reverse();
        let depth = chain_rev.len().saturating_sub(1);
        if depth > config.max_nesting_depth {
            return Err(TupletSpecError::NestingDepthExceeded {
                tuplet_id,
                depth,
                max_depth: config.max_nesting_depth,
            });
        }
        let mut scale = Rational::one();
        for &anc_id in &chain_rev {
            if let Some(anc) = tuplet_by_id.get(&anc_id) {
                let local_factor = anc.ratio.duration_scale_factor()?;
                scale = scale.checked_mul(local_factor)?;
            }
        }
        depth_map.insert(tuplet_id, depth);
        cumulative_scale_map.insert(tuplet_id, scale);
        ancestor_chain_map.insert(tuplet_id, chain_rev);
    }

    let mut resolved_events = Vec::with_capacity(events.len());
    let mut measure_cursors: BTreeMap<u32, Rational> = BTreeMap::new();

    for (event_index, event) in events.iter().enumerate() {
        let innermost = tuplets
            .iter()
            .filter(|t| event_index >= t.start_event_index && event_index <= t.end_event_index)
            .min_by_key(|t| (t.end_event_index - t.start_event_index, t.tuplet_id));

        let (enclosing_ids, cumulative_scale) = match innermost {
            Some(t) => {
                let ids = match ancestor_chain_map.get(&t.tuplet_id) {
                    Some(chain) => chain.clone(),
                    None => Vec::new(),
                };
                let scale = match cumulative_scale_map.get(&t.tuplet_id) {
                    Some(&value) => value,
                    None => Rational::one(),
                };
                (ids, scale)
            }
            None => (Vec::new(), Rational::one()),
        };

        let sounding_duration = event.written_duration.checked_mul(cumulative_scale)?;
        let onset = match measure_cursors.get(&event.measure_index) {
            Some(&cursor) => cursor,
            None => Rational::zero(),
        };
        let next_cursor = onset.checked_add(sounding_duration)?;
        measure_cursors.insert(event.measure_index, next_cursor);

        resolved_events.push(ScaledEventTimelineItem {
            event_index,
            event_id: event.event_id,
            measure_index: event.measure_index,
            written_duration: event.written_duration,
            cumulative_scale_factor: cumulative_scale,
            sounding_duration,
            measure_onset: onset,
            enclosing_tuplet_ids: enclosing_ids,
        });
    }

    for (&measure_index, &total_duration) in &measure_cursors {
        if let Some(&capacity) = measure_capacities.get(&measure_index)
            && total_duration > capacity
        {
            return Err(TupletSpecError::MeasureCapacityExceeded {
                measure_index,
                actual_duration: total_duration,
                measure_capacity: capacity,
            });
        }
    }

    let mut outward_tier_map = BTreeMap::new();
    for &tuplet_id in tuplet_by_id.keys() {
        compute_outward_tier(tuplet_id, &children_map, &mut outward_tier_map);
    }

    let mut resolved_tuplets = BTreeMap::new();
    let mut diagnostics = Vec::new();

    for (&tuplet_id, &tuplet) in &tuplet_by_id {
        let measure_index = match tuplet_measures.get(&tuplet_id) {
            Some(&idx) => idx,
            None => 0,
        };
        let nesting_depth = match depth_map.get(&tuplet_id) {
            Some(&d) => d,
            None => 0,
        };
        let outward_tier = match outward_tier_map.get(&tuplet_id) {
            Some(&t) => t,
            None => 0,
        };
        let local_scale_factor = tuplet.ratio.duration_scale_factor()?;
        let cumulative_scale_factor = match cumulative_scale_map.get(&tuplet_id) {
            Some(&s) => s,
            None => local_scale_factor,
        };

        let mut sounding_total_duration = Rational::zero();
        for item in &resolved_events[tuplet.start_event_index..=tuplet.end_event_index] {
            sounding_total_duration =
                sounding_total_duration.checked_add(item.sounding_duration)?;
        }
        let written_total_duration =
            sounding_total_duration.checked_div(cumulative_scale_factor)?;

        if config.validate_written_duration_sum {
            let target_written = Rational::from_integer(u64::from(tuplet.ratio.actual()))
                .checked_mul(tuplet.unit_symbol.whole_note_fraction())?;
            if written_total_duration != target_written {
                return Err(TupletSpecError::WrittenDurationMismatch {
                    tuplet_id,
                    target_written,
                    observed_written: written_total_duration,
                });
            }
        }

        let child_ids = match children_map.get(&tuplet_id) {
            Some(ids) => ids.clone(),
            None => Vec::new(),
        };
        let has_children = !child_ids.is_empty();
        let (show_bracket, bracket_reason) = evaluate_bracket_decision(
            tuplet,
            events,
            measure_index,
            nesting_depth,
            has_children,
            config,
        );

        let label_text = format_tuplet_label(
            tuplet.ratio,
            tuplet.unit_symbol,
            tuplet.label_policy,
            config.meter_kind,
        );

        let left_x = events[tuplet.start_event_index].x_milli_spaces;
        let right_x = events[tuplet.end_event_index].x_milli_spaces;
        let label_center_x = left_x + (right_x - left_x) / 2;
        let char_count = match i64::try_from(label_text.chars().count()) {
            Ok(v) => v,
            Err(_) => 0,
        };
        let half_label_span = (char_count * config.label_char_width_milli_spaces) / 2
            + config.label_padding_milli_spaces;
        let label_gap_left_x = (label_center_x - half_label_span).max(left_x);
        let label_gap_right_x = (label_center_x + half_label_span).min(right_x);

        let extreme_anchor_y = match tuplet.preferred_side {
            PlacementSide::Above => match events[tuplet.start_event_index..=tuplet.end_event_index]
                .iter()
                .map(|e| e.anchor_y_milli_spaces)
                .max()
            {
                Some(v) => v,
                None => 0,
            },
            PlacementSide::Below => match events[tuplet.start_event_index..=tuplet.end_event_index]
                .iter()
                .map(|e| e.anchor_y_milli_spaces)
                .min()
            {
                Some(v) => v,
                None => 0,
            },
        };

        let tier_offset = match i64::try_from(outward_tier) {
            Ok(v) => v * config.tier_step_milli_spaces,
            Err(_) => 0,
        };
        let (line_y, hook_tip_y) = match tuplet.preferred_side {
            PlacementSide::Above => {
                let y = extreme_anchor_y + config.base_clearance_milli_spaces + tier_offset;
                (y, y - config.hook_length_milli_spaces)
            }
            PlacementSide::Below => {
                let y = extreme_anchor_y - config.base_clearance_milli_spaces - tier_offset;
                (y, y + config.hook_length_milli_spaces)
            }
        };

        if !show_bracket {
            diagnostics.push(TupletDiagnostic {
                tuplet_id: Some(tuplet_id),
                severity: TupletDiagnosticSeverity::Info,
                message_zh: format!(
                    "连音符 {}（{}）已隐藏括号：{}",
                    tuplet_id,
                    label_text,
                    bracket_reason.description_zh()
                ),
            });
        }

        if label_gap_left_x == left_x && label_gap_right_x == right_x && show_bracket {
            diagnostics.push(TupletDiagnostic {
                tuplet_id: Some(tuplet_id),
                severity: TupletDiagnosticSeverity::Warning,
                message_zh: format!(
                    "连音符 {} 水平跨度过窄，数字标注已占满括号横线区间",
                    tuplet_id
                ),
            });
        }

        let geometry = TupletBracketGeometry {
            left_x_milli_spaces: left_x,
            right_x_milli_spaces: right_x,
            line_y_milli_spaces: line_y,
            hook_tip_y_milli_spaces: hook_tip_y,
            label_center_x_milli_spaces: label_center_x,
            label_gap_left_x_milli_spaces: label_gap_left_x,
            label_gap_right_x_milli_spaces: label_gap_right_x,
        };

        resolved_tuplets.insert(
            tuplet_id,
            ResolvedTupletLayout {
                tuplet_id,
                parent_tuplet_id: parent_map.get(&tuplet_id).copied().flatten(),
                child_tuplet_ids: child_ids,
                measure_index,
                nesting_depth,
                outward_tier,
                local_scale_factor,
                cumulative_scale_factor,
                written_total_duration,
                sounding_total_duration,
                label_text,
                show_bracket,
                bracket_reason,
                side: tuplet.preferred_side,
                geometry,
            },
        );
    }

    Ok(TupletLayoutPlan {
        events: resolved_events,
        tuplets: resolved_tuplets,
        measure_sounding_totals: measure_cursors,
        diagnostics,
    })
}

#[cfg(test)]
mod tests;
