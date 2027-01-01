use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_BRACKET_SLOPE: f64 = 0.25;
const DEFAULT_MAX_BRACKET_RISE_SS: f64 = 1.5;
const DEFAULT_BRACKET_THICKNESS_SS: f64 = 0.16;
const DEFAULT_HOOK_LENGTH_SS: f64 = 0.8;
const DEFAULT_BRACKET_LEFT_OVERHANG_SS: f64 = 0.45;
const DEFAULT_BRACKET_RIGHT_OVERHANG_SS: f64 = 0.45;
const DEFAULT_MIN_ARM_LENGTH_SS: f64 = 0.4;
const DEFAULT_MIN_OBSTACLE_CLEARANCE_SS: f64 = 0.55;
const DEFAULT_BEAM_CLEARANCE_SS: f64 = 0.65;
const DEFAULT_LABEL_FONT_SIZE_SS: f64 = 1.1;
const DEFAULT_LABEL_HORIZONTAL_PADDING_SS: f64 = 0.35;
const DEFAULT_LABEL_VERTICAL_PADDING_SS: f64 = 0.2;
const DEFAULT_MAX_LABEL_X_NUDGE_SS: f64 = 0.6;
const DEFAULT_LABEL_NUDGE_STEP_SS: f64 = 0.15;
const DEFAULT_NESTED_LAYER_SPACING_SS: f64 = 1.1;
const DEFAULT_SIBLING_HORIZONTAL_GAP_SS: f64 = 0.35;
const DEFAULT_MAX_NESTING_DEPTH: usize = 4;
const DEFAULT_STAFF_TOP_Y_SS: f64 = 4.0;
const DEFAULT_STAFF_BOTTOM_Y_SS: f64 = 0.0;
const EPSILON: f64 = 1e-6;
const MAX_AUGMENTATION_DOTS: u8 = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum TupletLayoutError {
    ZeroDenominator,
    ArithmeticOverflow,
    SubtractionUnderflow,
    DivisionByZero,
    InvalidAugmentationDots {
        dots: u8,
        max_dots: u8,
    },
    InvalidTupletRatio {
        actual: u32,
        normal: u32,
    },
    EmptyTupletMembers {
        tuplet_id: u32,
    },
    InsufficientTupletMembers {
        tuplet_id: u32,
        count: usize,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    InvalidConfigValue {
        field: &'static str,
    },
    InvalidSpanOrder {
        tuplet_id: u32,
    },
    WrittenDurationMismatch {
        tuplet_id: u32,
        expected: RationalDuration,
        actual: RationalDuration,
    },
    DuplicateTupletId {
        tuplet_id: u32,
    },
    MissingParentTuplet {
        tuplet_id: u32,
        parent_id: u32,
    },
    CyclicNesting {
        tuplet_id: u32,
    },
    MaxNestingDepthExceeded {
        tuplet_id: u32,
        depth: usize,
        limit: usize,
    },
    ChildExceedsParentSpan {
        child_id: u32,
        parent_id: u32,
    },
}

impl fmt::Display for TupletLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "有理数时值分母不能为零"),
            Self::ArithmeticOverflow => write!(f, "有理数时值运算发生整数溢出"),
            Self::SubtractionUnderflow => write!(f, "有理数时值减法结果不能为负"),
            Self::DivisionByZero => write!(f, "有理数时值除法除数不能为零"),
            Self::InvalidAugmentationDots { dots, max_dots } => {
                write!(f, "附点数量 {} 超出允许上限 {}", dots, max_dots)
            }
            Self::InvalidTupletRatio { actual, normal } => write!(
                f,
                "连音符比率 {}:{} 非法：实际音符数须不小于 2、常规音符数须不小于 1 且两者不能相等",
                actual, normal
            ),
            Self::EmptyTupletMembers { tuplet_id } => {
                write!(f, "连音符 {} 的成员列表不能为空", tuplet_id)
            }
            Self::InsufficientTupletMembers { tuplet_id, count } => write!(
                f,
                "连音符 {} 仅有 {} 个成员，至少需要 2 个成员以形成有效跨度",
                tuplet_id, count
            ),
            Self::NonFiniteMetric { field } => {
                write!(f, "布局度量字段「{}」包含非有限浮点数", field)
            }
            Self::InvalidConfigValue { field } => {
                write!(f, "布局配置参数「{}」超出合法取值范围", field)
            }
            Self::InvalidSpanOrder { tuplet_id } => write!(
                f,
                "连音符 {} 的成员横向坐标未严格递增或总跨度非正",
                tuplet_id
            ),
            Self::WrittenDurationMismatch {
                tuplet_id,
                expected,
                actual,
            } => write!(
                f,
                "连音符 {} 的书面时值总和 {} 与比率声明预期值 {} 不一致",
                tuplet_id, actual, expected
            ),
            Self::DuplicateTupletId { tuplet_id } => {
                write!(f, "嵌套连音符层级中存在重复编号 {}", tuplet_id)
            }
            Self::MissingParentTuplet {
                tuplet_id,
                parent_id,
            } => write!(
                f,
                "连音符 {} 引用的父级连音符编号 {} 不存在",
                tuplet_id, parent_id
            ),
            Self::CyclicNesting { tuplet_id } => {
                write!(f, "连音符 {} 所在的嵌套层级存在循环依赖", tuplet_id)
            }
            Self::MaxNestingDepthExceeded {
                tuplet_id,
                depth,
                limit,
            } => write!(
                f,
                "连音符 {} 的嵌套深度 {} 超过配置上限 {}",
                tuplet_id, depth, limit
            ),
            Self::ChildExceedsParentSpan {
                child_id,
                parent_id,
            } => write!(
                f,
                "子连音符 {} 的横向跨度超出父连音符 {} 的边界范围",
                child_id, parent_id
            ),
        }
    }
}

impl Error for TupletLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteValueUnit {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl NoteValueUnit {
    pub fn whole_fraction(self) -> RationalDuration {
        let den = match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
            Self::SixtyFourth => 64,
        };
        RationalDuration {
            numerator: 1,
            denominator: den,
        }
    }

    pub fn with_dots(self, dots: u8) -> Result<RationalDuration, TupletLayoutError> {
        if dots > MAX_AUGMENTATION_DOTS {
            return Err(TupletLayoutError::InvalidAugmentationDots {
                dots,
                max_dots: MAX_AUGMENTATION_DOTS,
            });
        }
        let base = self.whole_fraction();
        let shift = u32::from(dots);
        let factor_den = 1u128 << shift;
        let factor_num = (1u128 << (shift + 1)) - 1;
        let factor = RationalDuration::new(factor_num, factor_den)?;
        base.checked_mul(factor)
    }

    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
        }
    }

    pub fn short_unit_label(self) -> &'static str {
        match self {
            Self::Whole => "全",
            Self::Half => "二分",
            Self::Quarter => "四分",
            Self::Eighth => "八分",
            Self::Sixteenth => "十六分",
            Self::ThirtySecond => "三十二分",
            Self::SixtyFourth => "六十四分",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RationalDuration {
    numerator: u128,
    denominator: u128,
}

impl RationalDuration {
    pub fn new(numerator: u128, denominator: u128) -> Result<Self, TupletLayoutError> {
        if denominator == 0 {
            return Err(TupletLayoutError::ZeroDenominator);
        }
        if numerator == 0 {
            return Ok(Self {
                numerator: 0,
                denominator: 1,
            });
        }
        let g = gcd_u128(numerator, denominator);
        Ok(Self {
            numerator: numerator / g,
            denominator: denominator / g,
        })
    }

    pub fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub fn from_u64(value: u64) -> Self {
        Self {
            numerator: u128::from(value),
            denominator: 1,
        }
    }

    pub fn numerator(self) -> u128 {
        self.numerator
    }

    pub fn denominator(self) -> u128 {
        self.denominator
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TupletLayoutError> {
        let g = gcd_u128(self.denominator, rhs.denominator);
        let left_scale = rhs.denominator / g;
        let right_scale = self.denominator / g;
        let left_num = self
            .numerator
            .checked_mul(left_scale)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let right_num = rhs
            .numerator
            .checked_mul(right_scale)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let num = left_num
            .checked_add(right_num)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let den = self
            .denominator
            .checked_mul(left_scale)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TupletLayoutError> {
        let g = gcd_u128(self.denominator, rhs.denominator);
        let left_scale = rhs.denominator / g;
        let right_scale = self.denominator / g;
        let left_num = self
            .numerator
            .checked_mul(left_scale)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let right_num = rhs
            .numerator
            .checked_mul(right_scale)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        if left_num < right_num {
            return Err(TupletLayoutError::SubtractionUnderflow);
        }
        let num = left_num - right_num;
        let den = self
            .denominator
            .checked_mul(left_scale)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, TupletLayoutError> {
        let g1 = gcd_u128(self.numerator, rhs.denominator);
        let g2 = gcd_u128(rhs.numerator, self.denominator);
        let num = (self.numerator / g1)
            .checked_mul(rhs.numerator / g2)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let den = (self.denominator / g2)
            .checked_mul(rhs.denominator / g1)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, TupletLayoutError> {
        if rhs.numerator == 0 {
            return Err(TupletLayoutError::DivisionByZero);
        }
        self.checked_mul(Self {
            numerator: rhs.denominator,
            denominator: rhs.numerator,
        })
    }

    pub fn to_f64(self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    pub fn to_ticks_exact(self, ppq: u64) -> Result<Option<u64>, TupletLayoutError> {
        let whole_ticks = u128::from(ppq)
            .checked_mul(4)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let scaled = self
            .numerator
            .checked_mul(whole_ticks)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        if scaled % self.denominator != 0 {
            return Ok(None);
        }
        let ticks = scaled / self.denominator;
        let value = u64::try_from(ticks).map_err(|_| TupletLayoutError::ArithmeticOverflow)?;
        Ok(Some(value))
    }

    pub fn to_ticks_rounded(self, ppq: u64) -> Result<u64, TupletLayoutError> {
        let whole_ticks = u128::from(ppq)
            .checked_mul(4)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let scaled = self
            .numerator
            .checked_mul(whole_ticks)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?;
        let half = self.denominator / 2;
        let rounded = scaled
            .checked_add(half)
            .ok_or(TupletLayoutError::ArithmeticOverflow)?
            / self.denominator;
        u64::try_from(rounded).map_err(|_| TupletLayoutError::ArithmeticOverflow)
    }
}

impl Ord for RationalDuration {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let left = self.numerator.saturating_mul(other.denominator);
        let right = other.numerator.saturating_mul(self.denominator);
        left.cmp(&right)
    }
}

impl PartialOrd for RationalDuration {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for RationalDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRatio {
    actual_count: u32,
    normal_count: u32,
    unit: NoteValueUnit,
}

impl TupletRatio {
    pub fn new(
        actual_count: u32,
        normal_count: u32,
        unit: NoteValueUnit,
    ) -> Result<Self, TupletLayoutError> {
        if actual_count < 2 || normal_count < 1 || actual_count == normal_count {
            return Err(TupletLayoutError::InvalidTupletRatio {
                actual: actual_count,
                normal: normal_count,
            });
        }
        Ok(Self {
            actual_count,
            normal_count,
            unit,
        })
    }

    pub fn triplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 3,
            normal_count: 2,
            unit,
        }
    }

    pub fn duplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 2,
            normal_count: 3,
            unit,
        }
    }

    pub fn quadruplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 4,
            normal_count: 3,
            unit,
        }
    }

    pub fn quintuplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 5,
            normal_count: 4,
            unit,
        }
    }

    pub fn sextuplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 6,
            normal_count: 4,
            unit,
        }
    }

    pub fn septuplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 7,
            normal_count: 4,
            unit,
        }
    }

    pub fn nonuplet(unit: NoteValueUnit) -> Self {
        Self {
            actual_count: 9,
            normal_count: 8,
            unit,
        }
    }

    pub fn actual_count(self) -> u32 {
        self.actual_count
    }

    pub fn normal_count(self) -> u32 {
        self.normal_count
    }

    pub fn unit(self) -> NoteValueUnit {
        self.unit
    }

    pub fn scale_factor(self) -> RationalDuration {
        let g = gcd_u128(u128::from(self.normal_count), u128::from(self.actual_count));
        RationalDuration {
            numerator: u128::from(self.normal_count) / g,
            denominator: u128::from(self.actual_count) / g,
        }
    }

    pub fn expected_written_span(self) -> Result<RationalDuration, TupletLayoutError> {
        self.unit
            .whole_fraction()
            .checked_mul(RationalDuration::from_u64(u64::from(self.actual_count)))
    }

    pub fn actual_sounding_span(self) -> Result<RationalDuration, TupletLayoutError> {
        self.unit
            .whole_fraction()
            .checked_mul(RationalDuration::from_u64(u64::from(self.normal_count)))
    }

    pub fn scale_duration(
        self,
        written: RationalDuration,
    ) -> Result<RationalDuration, TupletLayoutError> {
        written.checked_mul(self.scale_factor())
    }

    pub fn validate_written_durations(
        self,
        tuplet_id: u32,
        written: &[RationalDuration],
    ) -> Result<RationalDuration, TupletLayoutError> {
        let mut total = RationalDuration::zero();
        for duration in written {
            total = total.checked_add(*duration)?;
        }
        let expected = self.expected_written_span()?;
        if total != expected {
            return Err(TupletLayoutError::WrittenDurationMismatch {
                tuplet_id,
                expected,
                actual: total,
            });
        }
        self.scale_duration(total)
    }
}

pub fn compose_ratios(ratios: &[TupletRatio]) -> Result<RationalDuration, TupletLayoutError> {
    let mut acc = RationalDuration::from_u64(1);
    for ratio in ratios {
        acc = acc.checked_mul(ratio.scale_factor())?;
    }
    Ok(acc)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletPlacementSide {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementPreference {
    Auto,
    ForceAbove,
    ForceBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRole {
    Single,
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketVisibilityPolicy {
    Auto,
    AlwaysShow,
    AlwaysHide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketVisibilityReason {
    ForcedShow,
    ForcedHide,
    RestPresent,
    UnbeamedOrSplitBeam,
    BeamExtendsBeyondTuplet,
    NestedOuterClarity,
    ExactBeamMatchHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementReason {
    ForcedAbove,
    ForcedBelow,
    VoiceRoleUpper,
    VoiceRoleLower,
    BeamSidePreferred,
    StemTipSide,
    MixedStemDefaultAbove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletLabelStyle {
    None,
    Number,
    Ratio,
    RatioWithUnit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl BoundingBox {
    pub fn new(min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Self {
        Self {
            min_x: min_x.min(max_x),
            max_x: min_x.max(max_x),
            min_y: min_y.min(max_y),
            max_y: min_y.max(max_y),
        }
    }

    pub fn width(self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn height(self) -> f64 {
        self.max_y - self.min_y
    }

    pub fn center_x(self) -> f64 {
        (self.min_x + self.max_x) * 0.5
    }

    pub fn center_y(self) -> f64 {
        (self.min_y + self.max_y) * 0.5
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x < other.max_x - EPSILON
            && self.max_x > other.min_x + EPSILON
            && self.min_y < other.max_y - EPSILON
            && self.max_y > other.min_y + EPSILON
    }

    pub fn expanded(self, pad_x: f64, pad_y: f64) -> Self {
        Self {
            min_x: self.min_x - pad_x,
            max_x: self.max_x + pad_x,
            min_y: self.min_y - pad_y,
            max_y: self.max_y + pad_y,
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            max_x: self.max_x.max(other.max_x),
            min_y: self.min_y.min(other.min_y),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreObstacleBox {
    pub label: String,
    pub bounds: BoundingBox,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamSpanInfo {
    pub beam_group_id: u32,
    pub side: TupletPlacementSide,
    pub start_x_ss: f64,
    pub start_y_ss: f64,
    pub end_x_ss: f64,
    pub end_y_ss: f64,
    pub thickness_ss: f64,
    pub extends_beyond_tuplet: bool,
}

impl BeamSpanInfo {
    pub fn slope(self) -> f64 {
        let dx = self.end_x_ss - self.start_x_ss;
        if dx.abs() <= EPSILON {
            0.0
        } else {
            (self.end_y_ss - self.start_y_ss) / dx
        }
    }

    pub fn y_at_x(self, x: f64) -> f64 {
        let dx = self.end_x_ss - self.start_x_ss;
        if dx.abs() <= EPSILON {
            return self.start_y_ss;
        }
        let t = (x - self.start_x_ss) / dx;
        self.start_y_ss + (self.end_y_ss - self.start_y_ss) * t
    }

    pub fn outer_y_at_x(self, x: f64) -> f64 {
        let base = self.y_at_x(x);
        match self.side {
            TupletPlacementSide::Above => base + self.thickness_ss * 0.5,
            TupletPlacementSide::Below => base - self.thickness_ss * 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TupletMemberAnchor {
    pub note_id: u32,
    pub x_ss: f64,
    pub notehead_y_ss: f64,
    pub stem_tip_y_ss: f64,
    pub stem_direction: StemDirection,
    pub written_duration: RationalDuration,
    pub is_rest: bool,
    pub beam_group_id: Option<u32>,
    pub obstacle_top_y_ss: f64,
    pub obstacle_bottom_y_ss: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletLayoutConfig {
    pub max_bracket_slope: f64,
    pub max_bracket_rise_ss: f64,
    pub bracket_thickness_ss: f64,
    pub hook_length_ss: f64,
    pub bracket_left_overhang_ss: f64,
    pub bracket_right_overhang_ss: f64,
    pub min_arm_length_ss: f64,
    pub min_obstacle_clearance_ss: f64,
    pub beam_clearance_ss: f64,
    pub label_font_size_ss: f64,
    pub label_horizontal_padding_ss: f64,
    pub label_vertical_padding_ss: f64,
    pub max_label_x_nudge_ss: f64,
    pub label_nudge_step_ss: f64,
    pub nested_layer_spacing_ss: f64,
    pub sibling_horizontal_gap_ss: f64,
    pub max_nesting_depth: usize,
    pub flatten_concave_contour: bool,
    pub strict_written_duration_check: bool,
    pub staff_top_y_ss: f64,
    pub staff_bottom_y_ss: f64,
    pub keep_outside_staff: bool,
}

impl Default for TupletLayoutConfig {
    fn default() -> Self {
        Self {
            max_bracket_slope: DEFAULT_MAX_BRACKET_SLOPE,
            max_bracket_rise_ss: DEFAULT_MAX_BRACKET_RISE_SS,
            bracket_thickness_ss: DEFAULT_BRACKET_THICKNESS_SS,
            hook_length_ss: DEFAULT_HOOK_LENGTH_SS,
            bracket_left_overhang_ss: DEFAULT_BRACKET_LEFT_OVERHANG_SS,
            bracket_right_overhang_ss: DEFAULT_BRACKET_RIGHT_OVERHANG_SS,
            min_arm_length_ss: DEFAULT_MIN_ARM_LENGTH_SS,
            min_obstacle_clearance_ss: DEFAULT_MIN_OBSTACLE_CLEARANCE_SS,
            beam_clearance_ss: DEFAULT_BEAM_CLEARANCE_SS,
            label_font_size_ss: DEFAULT_LABEL_FONT_SIZE_SS,
            label_horizontal_padding_ss: DEFAULT_LABEL_HORIZONTAL_PADDING_SS,
            label_vertical_padding_ss: DEFAULT_LABEL_VERTICAL_PADDING_SS,
            max_label_x_nudge_ss: DEFAULT_MAX_LABEL_X_NUDGE_SS,
            label_nudge_step_ss: DEFAULT_LABEL_NUDGE_STEP_SS,
            nested_layer_spacing_ss: DEFAULT_NESTED_LAYER_SPACING_SS,
            sibling_horizontal_gap_ss: DEFAULT_SIBLING_HORIZONTAL_GAP_SS,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            flatten_concave_contour: true,
            strict_written_duration_check: true,
            staff_top_y_ss: DEFAULT_STAFF_TOP_Y_SS,
            staff_bottom_y_ss: DEFAULT_STAFF_BOTTOM_Y_SS,
            keep_outside_staff: true,
        }
    }
}

impl TupletLayoutConfig {
    pub fn default_max_bracket_slope() -> f64 {
        DEFAULT_MAX_BRACKET_SLOPE
    }

    pub fn default_nested_layer_spacing_ss() -> f64 {
        DEFAULT_NESTED_LAYER_SPACING_SS
    }

    pub fn validate(&self) -> Result<(), TupletLayoutError> {
        check_non_negative_finite(self.max_bracket_slope, "最大括号斜率")?;
        check_non_negative_finite(self.max_bracket_rise_ss, "最大括号升程")?;
        check_positive_finite(self.bracket_thickness_ss, "括号线宽")?;
        check_non_negative_finite(self.hook_length_ss, "括号折钩长度")?;
        check_non_negative_finite(self.bracket_left_overhang_ss, "括号左侧外延")?;
        check_non_negative_finite(self.bracket_right_overhang_ss, "括号右侧外延")?;
        check_non_negative_finite(self.min_arm_length_ss, "括号最小臂长")?;
        check_non_negative_finite(self.min_obstacle_clearance_ss, "障碍物最小净空")?;
        check_non_negative_finite(self.beam_clearance_ss, "符杠避让净空")?;
        check_positive_finite(self.label_font_size_ss, "标注字号")?;
        check_non_negative_finite(self.label_horizontal_padding_ss, "标注水平内边距")?;
        check_non_negative_finite(self.label_vertical_padding_ss, "标注垂直内边距")?;
        check_non_negative_finite(self.max_label_x_nudge_ss, "标注最大水平微调")?;
        check_positive_finite(self.label_nudge_step_ss, "标注水平微调步长")?;
        check_positive_finite(self.nested_layer_spacing_ss, "嵌套层叠间距")?;
        check_non_negative_finite(self.sibling_horizontal_gap_ss, "同层兄弟最小水平间隙")?;
        check_finite(self.staff_top_y_ss, "五线谱上沿坐标")?;
        check_finite(self.staff_bottom_y_ss, "五线谱下沿坐标")?;
        if self.staff_top_y_ss <= self.staff_bottom_y_ss {
            return Err(TupletLayoutError::InvalidConfigValue {
                field: "五线谱上下沿坐标",
            });
        }
        if self.max_nesting_depth == 0 {
            return Err(TupletLayoutError::InvalidConfigValue {
                field: "最大嵌套深度",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletNodeInput {
    pub id: u32,
    pub parent_id: Option<u32>,
    pub ratio: TupletRatio,
    pub members: Vec<TupletMemberAnchor>,
    pub beam: Option<BeamSpanInfo>,
    pub voice_role: VoiceRole,
    pub placement_preference: PlacementPreference,
    pub bracket_policy: BracketVisibilityPolicy,
    pub label_style: TupletLabelStyle,
    pub extra_obstacles: Vec<ScoreObstacleBox>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BracketArmSegment {
    pub start_x_ss: f64,
    pub start_y_ss: f64,
    pub end_x_ss: f64,
    pub end_y_ss: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BracketGeometry {
    pub visible: bool,
    pub visibility_reason: BracketVisibilityReason,
    pub start_x_ss: f64,
    pub start_y_ss: f64,
    pub end_x_ss: f64,
    pub end_y_ss: f64,
    pub hook_start_tip_y_ss: f64,
    pub hook_end_tip_y_ss: f64,
    pub slope: f64,
    pub raw_slope: f64,
    pub slope_clamped: bool,
    pub concave_flattened: bool,
    pub left_arm: Option<BracketArmSegment>,
    pub right_arm: Option<BracketArmSegment>,
    pub bounds: BoundingBox,
}

impl BracketGeometry {
    pub fn y_at_x(&self, x: f64) -> f64 {
        let dx = self.end_x_ss - self.start_x_ss;
        if dx.abs() <= EPSILON {
            return self.start_y_ss;
        }
        let t = (x - self.start_x_ss) / dx;
        self.start_y_ss + (self.end_y_ss - self.start_y_ss) * t
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletLabelLayout {
    pub visible: bool,
    pub style: TupletLabelStyle,
    pub text: String,
    pub center_x_ss: f64,
    pub center_y_ss: f64,
    pub bounds: BoundingBox,
    pub x_nudge_ss: f64,
    pub y_shift_ss: f64,
    pub placed_outside_bracket: bool,
    pub collision_resolved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedMemberTiming {
    pub note_id: u32,
    pub written_duration: RationalDuration,
    pub effective_duration: RationalDuration,
    pub onset_offset: RationalDuration,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletLayoutResult {
    pub id: u32,
    pub parent_id: Option<u32>,
    pub nesting_depth: usize,
    pub ratio: TupletRatio,
    pub local_scale: RationalDuration,
    pub effective_scale: RationalDuration,
    pub placement_side: TupletPlacementSide,
    pub placement_reason: PlacementReason,
    pub beam_avoidance_shift_ss: f64,
    pub nested_layer_shift_ss: f64,
    pub bracket: BracketGeometry,
    pub label: TupletLabelLayout,
    pub overall_bounds: BoundingBox,
    pub member_timings: Vec<ResolvedMemberTiming>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletHierarchyLayout {
    pub layouts: BTreeMap<u32, TupletLayoutResult>,
    pub nesting_depths: BTreeMap<u32, usize>,
    pub effective_scales: BTreeMap<u32, RationalDuration>,
    pub max_depth: usize,
    pub total_collision_shifts: usize,
}

pub fn format_tuplet_label(ratio: &TupletRatio, style: TupletLabelStyle) -> String {
    match style {
        TupletLabelStyle::None => String::new(),
        TupletLabelStyle::Number => format!("{}", ratio.actual_count()),
        TupletLabelStyle::Ratio => format!("{}:{}", ratio.actual_count(), ratio.normal_count()),
        TupletLabelStyle::RatioWithUnit => format!(
            "{}:{}({})",
            ratio.actual_count(),
            ratio.normal_count(),
            ratio.unit().short_unit_label()
        ),
    }
}

pub fn decide_bracket_visibility(
    policy: BracketVisibilityPolicy,
    members: &[TupletMemberAnchor],
    beam: Option<&BeamSpanInfo>,
    has_nested_children: bool,
) -> (bool, BracketVisibilityReason) {
    match policy {
        BracketVisibilityPolicy::AlwaysShow => return (true, BracketVisibilityReason::ForcedShow),
        BracketVisibilityPolicy::AlwaysHide => return (false, BracketVisibilityReason::ForcedHide),
        BracketVisibilityPolicy::Auto => {}
    }
    if has_nested_children {
        return (true, BracketVisibilityReason::NestedOuterClarity);
    }
    if members.iter().any(|m| m.is_rest) {
        return (true, BracketVisibilityReason::RestPresent);
    }
    let Some(beam_info) = beam else {
        return (true, BracketVisibilityReason::UnbeamedOrSplitBeam);
    };
    let all_in_same_beam = members
        .iter()
        .all(|m| m.beam_group_id == Some(beam_info.beam_group_id));
    if !all_in_same_beam {
        return (true, BracketVisibilityReason::UnbeamedOrSplitBeam);
    }
    if beam_info.extends_beyond_tuplet {
        return (true, BracketVisibilityReason::BeamExtendsBeyondTuplet);
    }
    (false, BracketVisibilityReason::ExactBeamMatchHidden)
}

pub fn resolve_placement_side(
    preference: PlacementPreference,
    voice_role: VoiceRole,
    members: &[TupletMemberAnchor],
    beam: Option<&BeamSpanInfo>,
) -> (TupletPlacementSide, PlacementReason) {
    match preference {
        PlacementPreference::ForceAbove => {
            return (TupletPlacementSide::Above, PlacementReason::ForcedAbove);
        }
        PlacementPreference::ForceBelow => {
            return (TupletPlacementSide::Below, PlacementReason::ForcedBelow);
        }
        PlacementPreference::Auto => {}
    }
    match voice_role {
        VoiceRole::Upper => {
            return (TupletPlacementSide::Above, PlacementReason::VoiceRoleUpper);
        }
        VoiceRole::Lower => {
            return (TupletPlacementSide::Below, PlacementReason::VoiceRoleLower);
        }
        VoiceRole::Single => {}
    }
    if let Some(beam_info) = beam {
        let all_same_beam = members
            .iter()
            .all(|m| m.is_rest || m.beam_group_id == Some(beam_info.beam_group_id));
        if all_same_beam {
            return (beam_info.side, PlacementReason::BeamSidePreferred);
        }
    }
    let mut up_count = 0usize;
    let mut down_count = 0usize;
    for member in members {
        match member.stem_direction {
            StemDirection::Up => up_count += 1,
            StemDirection::Down => down_count += 1,
            StemDirection::None => {}
        }
    }
    if up_count > 0 && down_count == 0 {
        (TupletPlacementSide::Above, PlacementReason::StemTipSide)
    } else if down_count > 0 && up_count == 0 {
        (TupletPlacementSide::Below, PlacementReason::StemTipSide)
    } else {
        (
            TupletPlacementSide::Above,
            PlacementReason::MixedStemDefaultAbove,
        )
    }
}

pub fn layout_single_tuplet(
    input: &TupletNodeInput,
    config: &TupletLayoutConfig,
) -> Result<TupletLayoutResult, TupletLayoutError> {
    config.validate()?;
    validate_node_input(input, config)?;
    let local_scale = input.ratio.scale_factor();
    compute_node_layout(input, config, 0, local_scale, false, &[], None, None)
}

pub fn layout_tuplet_hierarchy(
    nodes: &[TupletNodeInput],
    config: &TupletLayoutConfig,
) -> Result<TupletHierarchyLayout, TupletLayoutError> {
    config.validate()?;
    let mut by_id: BTreeMap<u32, &TupletNodeInput> = BTreeMap::new();
    for node in nodes {
        if by_id.contains_key(&node.id) {
            return Err(TupletLayoutError::DuplicateTupletId { tuplet_id: node.id });
        }
        validate_node_input(node, config)?;
        by_id.insert(node.id, node);
    }

    let mut children_map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for node in nodes {
        if let Some(pid) = node.parent_id {
            if !by_id.contains_key(&pid) {
                return Err(TupletLayoutError::MissingParentTuplet {
                    tuplet_id: node.id,
                    parent_id: pid,
                });
            }
            children_map.entry(pid).or_default().push(node.id);
        }
    }

    let mut nesting_depths: BTreeMap<u32, usize> = BTreeMap::new();
    let mut effective_scales: BTreeMap<u32, RationalDuration> = BTreeMap::new();
    let mut max_depth = 0usize;

    for node in nodes {
        let mut visited: BTreeSet<u32> = BTreeSet::new();
        let mut chain: Vec<TupletRatio> = Vec::new();
        let mut current = node;
        let mut depth = 0usize;
        visited.insert(current.id);
        chain.push(current.ratio);
        while let Some(pid) = current.parent_id {
            if !visited.insert(pid) {
                return Err(TupletLayoutError::CyclicNesting { tuplet_id: node.id });
            }
            let Some(parent_node) = by_id.get(&pid) else {
                return Err(TupletLayoutError::MissingParentTuplet {
                    tuplet_id: current.id,
                    parent_id: pid,
                });
            };
            depth += 1;
            if depth > config.max_nesting_depth {
                return Err(TupletLayoutError::MaxNestingDepthExceeded {
                    tuplet_id: node.id,
                    depth,
                    limit: config.max_nesting_depth,
                });
            }
            if current.id == node.id {
                verify_child_within_parent(node, parent_node)?;
            }
            chain.push(parent_node.ratio);
            current = parent_node;
        }
        let eff_scale = compose_ratios(&chain)?;
        nesting_depths.insert(node.id, depth);
        effective_scales.insert(node.id, eff_scale);
        if depth > max_depth {
            max_depth = depth;
        }
    }

    let mut order: Vec<(usize, f64, u32)> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let depth = nesting_depths.get(&node.id).copied().unwrap_or(0);
        let first_x = node.members.first().map(|m| m.x_ss).unwrap_or(0.0);
        order.push((depth, first_x, node.id));
    }
    order.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut layouts: BTreeMap<u32, TupletLayoutResult> = BTreeMap::new();
    let mut sibling_right_edges: BTreeMap<(Option<u32>, usize), f64> = BTreeMap::new();
    let mut total_collision_shifts = 0usize;

    for (depth, _, node_id) in order {
        let Some(node) = by_id.get(&node_id) else {
            continue;
        };
        let eff_scale = effective_scales
            .get(&node_id)
            .copied()
            .unwrap_or_else(|| node.ratio.scale_factor());
        let child_ids = children_map.get(&node_id);
        let has_children = child_ids.is_some_and(|v| !v.is_empty());

        let mut child_boxes: Vec<(TupletPlacementSide, BoundingBox)> = Vec::new();
        if let Some(ids) = child_ids {
            for cid in ids {
                if let Some(child_res) = layouts.get(cid) {
                    child_boxes.push((child_res.placement_side, child_res.overall_bounds));
                }
            }
        }

        let sibling_key = (node.parent_id, depth);
        let prev_sibling_right = sibling_right_edges.get(&sibling_key).copied();
        let next_sibling_left = find_next_sibling_left(node, nodes, &nesting_depths, depth);

        let result = compute_node_layout(
            node,
            config,
            depth,
            eff_scale,
            has_children,
            &child_boxes,
            prev_sibling_right,
            next_sibling_left,
        )?;
        if result.beam_avoidance_shift_ss.abs() > EPSILON
            || result.nested_layer_shift_ss.abs() > EPSILON
            || result.label.y_shift_ss.abs() > EPSILON
            || result.label.x_nudge_ss.abs() > EPSILON
        {
            total_collision_shifts += 1;
        }
        sibling_right_edges.insert(sibling_key, result.bracket.end_x_ss);
        layouts.insert(node_id, result);
    }

    Ok(TupletHierarchyLayout {
        layouts,
        nesting_depths,
        effective_scales,
        max_depth,
        total_collision_shifts,
    })
}

fn find_next_sibling_left(
    current: &TupletNodeInput,
    all_nodes: &[TupletNodeInput],
    depths: &BTreeMap<u32, usize>,
    depth: usize,
) -> Option<f64> {
    let cur_end = current.members.last().map(|m| m.x_ss)?;
    let mut best: Option<f64> = None;
    for other in all_nodes {
        if other.id == current.id || other.parent_id != current.parent_id {
            continue;
        }
        if depths.get(&other.id).copied() != Some(depth) {
            continue;
        }
        let Some(other_start) = other.members.first().map(|m| m.x_ss) else {
            continue;
        };
        if other_start > cur_end - EPSILON {
            best = Some(match best {
                Some(prev) => prev.min(other_start),
                None => other_start,
            });
        }
    }
    best
}

fn verify_child_within_parent(
    child: &TupletNodeInput,
    parent: &TupletNodeInput,
) -> Result<(), TupletLayoutError> {
    let child_min = child.members.first().map(|m| m.x_ss).unwrap_or(0.0);
    let child_max = child.members.last().map(|m| m.x_ss).unwrap_or(0.0);
    let parent_min = parent.members.first().map(|m| m.x_ss).unwrap_or(0.0);
    let parent_max = parent.members.last().map(|m| m.x_ss).unwrap_or(0.0);
    if child_min < parent_min - EPSILON || child_max > parent_max + EPSILON {
        return Err(TupletLayoutError::ChildExceedsParentSpan {
            child_id: child.id,
            parent_id: parent.id,
        });
    }
    Ok(())
}

fn validate_node_input(
    input: &TupletNodeInput,
    config: &TupletLayoutConfig,
) -> Result<(), TupletLayoutError> {
    if input.members.is_empty() {
        return Err(TupletLayoutError::EmptyTupletMembers {
            tuplet_id: input.id,
        });
    }
    if input.members.len() < 2 {
        return Err(TupletLayoutError::InsufficientTupletMembers {
            tuplet_id: input.id,
            count: input.members.len(),
        });
    }
    let mut prev_x: Option<f64> = None;
    let mut written_durations: Vec<RationalDuration> = Vec::with_capacity(input.members.len());
    for member in &input.members {
        check_finite(member.x_ss, "成员横向坐标")?;
        check_finite(member.notehead_y_ss, "符头纵向坐标")?;
        check_finite(member.stem_tip_y_ss, "符干尖端坐标")?;
        check_finite(member.obstacle_top_y_ss, "成员上包络坐标")?;
        check_finite(member.obstacle_bottom_y_ss, "成员下包络坐标")?;
        if let Some(px) = prev_x
            && member.x_ss <= px + EPSILON
        {
            return Err(TupletLayoutError::InvalidSpanOrder {
                tuplet_id: input.id,
            });
        }
        prev_x = Some(member.x_ss);
        written_durations.push(member.written_duration);
    }
    if let Some(beam) = &input.beam {
        check_finite(beam.start_x_ss, "符杠起点横坐标")?;
        check_finite(beam.start_y_ss, "符杠起点纵坐标")?;
        check_finite(beam.end_x_ss, "符杠终点横坐标")?;
        check_finite(beam.end_y_ss, "符杠终点纵坐标")?;
        check_non_negative_finite(beam.thickness_ss, "符杠厚度")?;
    }
    for obs in &input.extra_obstacles {
        check_finite(obs.bounds.min_x, "障碍物左边界")?;
        check_finite(obs.bounds.max_x, "障碍物右边界")?;
        check_finite(obs.bounds.min_y, "障碍物下边界")?;
        check_finite(obs.bounds.max_y, "障碍物上边界")?;
    }
    if config.strict_written_duration_check {
        input
            .ratio
            .validate_written_durations(input.id, &written_durations)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn compute_node_layout(
    input: &TupletNodeInput,
    config: &TupletLayoutConfig,
    nesting_depth: usize,
    effective_scale: RationalDuration,
    has_nested_children: bool,
    child_boxes: &[(TupletPlacementSide, BoundingBox)],
    prev_sibling_right: Option<f64>,
    next_sibling_left: Option<f64>,
) -> Result<TupletLayoutResult, TupletLayoutError> {
    let (bracket_visible, visibility_reason) = decide_bracket_visibility(
        input.bracket_policy,
        &input.members,
        input.beam.as_ref(),
        has_nested_children,
    );
    let (placement_side, placement_reason) = resolve_placement_side(
        input.placement_preference,
        input.voice_role,
        &input.members,
        input.beam.as_ref(),
    );

    let first_member = input.members[0];
    let last_member = input.members[input.members.len() - 1];

    let mut start_x = if bracket_visible {
        first_member.x_ss - config.bracket_left_overhang_ss
    } else {
        first_member.x_ss
    };
    let mut end_x = if bracket_visible {
        last_member.x_ss + config.bracket_right_overhang_ss
    } else {
        last_member.x_ss
    };

    if bracket_visible {
        if let Some(prev_right) = prev_sibling_right {
            let min_start = prev_right + config.sibling_horizontal_gap_ss;
            if start_x < min_start {
                start_x = min_start.min(first_member.x_ss);
            }
        }
        if let Some(next_left) = next_sibling_left {
            let max_end = next_left - config.sibling_horizontal_gap_ss * 0.5;
            if end_x > max_end {
                end_x = max_end.max(last_member.x_ss);
            }
        }
    }

    let span_x = (end_x - start_x).max(EPSILON);
    let first_target_y = member_extreme_y(first_member, placement_side);
    let last_target_y = member_extreme_y(last_member, placement_side);

    let raw_slope = if let Some(beam) = input.beam
        && beam.side == placement_side
    {
        beam.slope()
    } else {
        (last_target_y - first_target_y) / span_x
    };

    let concave_flattened = config.flatten_concave_contour
        && is_concave_contour(&input.members, placement_side)
        && input.beam.is_none();

    let slope_before_clamp = if concave_flattened { 0.0 } else { raw_slope };
    let max_slope_from_rise = config.max_bracket_rise_ss / span_x;
    let effective_slope_limit = config.max_bracket_slope.min(max_slope_from_rise);
    let clamped_slope = slope_before_clamp.clamp(-effective_slope_limit, effective_slope_limit);
    let slope_clamped = (clamped_slope - slope_before_clamp).abs() > EPSILON;

    let mut start_y = match placement_side {
        TupletPlacementSide::Above => first_target_y + config.min_obstacle_clearance_ss,
        TupletPlacementSide::Below => first_target_y - config.min_obstacle_clearance_ss,
    };
    let mut end_y = start_y + clamped_slope * span_x;

    let (shift_members, _) = compute_member_and_staff_shift(
        &input.members,
        &input.extra_obstacles,
        start_x,
        start_y,
        end_x,
        end_y,
        placement_side,
        config,
    );
    start_y += shift_members;
    end_y += shift_members;

    let beam_avoidance_shift = if let Some(beam) = input.beam {
        compute_beam_avoidance_shift(
            beam,
            start_x,
            start_y,
            end_x,
            end_y,
            placement_side,
            config.beam_clearance_ss,
        )
    } else {
        0.0
    };
    start_y += beam_avoidance_shift;
    end_y += beam_avoidance_shift;

    let nested_layer_shift = compute_nested_layer_shift(
        child_boxes,
        start_x,
        start_y,
        end_x,
        end_y,
        placement_side,
        bracket_visible,
        config,
    );
    start_y += nested_layer_shift;
    end_y += nested_layer_shift;

    let label_text = format_tuplet_label(&input.ratio, input.label_style);
    let label_visible = !matches!(input.label_style, TupletLabelStyle::None);
    let (label_w, label_h) = estimate_label_dimensions(&label_text, config);
    let mid_x = (start_x + end_x) * 0.5;
    let base_mid_y = (start_y + end_y) * 0.5;

    let mut obstacles = collect_all_obstacles(
        &input.members,
        input.beam.as_ref(),
        &input.extra_obstacles,
        child_boxes,
        config,
    );

    let (mut label_layout, bracket_sync_shift) = resolve_label_layout(
        input.label_style,
        label_visible,
        label_text,
        label_w,
        label_h,
        mid_x,
        base_mid_y,
        start_x,
        end_x,
        clamped_slope,
        placement_side,
        bracket_visible,
        &mut obstacles,
        config,
    );

    if bracket_visible && bracket_sync_shift.abs() > EPSILON {
        start_y += bracket_sync_shift;
        end_y += bracket_sync_shift;
    }

    let (hook_start_tip_y, hook_end_tip_y) = if bracket_visible {
        match placement_side {
            TupletPlacementSide::Above => (
                start_y - config.hook_length_ss,
                end_y - config.hook_length_ss,
            ),
            TupletPlacementSide::Below => (
                start_y + config.hook_length_ss,
                end_y + config.hook_length_ss,
            ),
        }
    } else {
        (start_y, end_y)
    };

    let (left_arm, right_arm) = if bracket_visible {
        split_bracket_arms(
            start_x,
            start_y,
            end_x,
            end_y,
            &mut label_layout,
            placement_side,
            config,
        )
    } else {
        (None, None)
    };

    let half_thick = config.bracket_thickness_ss * 0.5;
    let bracket_min_y = start_y.min(end_y).min(hook_start_tip_y).min(hook_end_tip_y) - half_thick;
    let bracket_max_y = start_y.max(end_y).max(hook_start_tip_y).max(hook_end_tip_y) + half_thick;
    let bracket_bounds = BoundingBox::new(start_x, end_x, bracket_min_y, bracket_max_y);

    let bracket = BracketGeometry {
        visible: bracket_visible,
        visibility_reason,
        start_x_ss: start_x,
        start_y_ss: start_y,
        end_x_ss: end_x,
        end_y_ss: end_y,
        hook_start_tip_y_ss: hook_start_tip_y,
        hook_end_tip_y_ss: hook_end_tip_y,
        slope: clamped_slope,
        raw_slope,
        slope_clamped,
        concave_flattened,
        left_arm,
        right_arm,
        bounds: bracket_bounds,
    };

    let overall_bounds = if bracket_visible && label_layout.visible {
        bracket.bounds.union(label_layout.bounds)
    } else if bracket_visible {
        bracket.bounds
    } else if label_layout.visible {
        label_layout.bounds
    } else {
        BoundingBox::new(start_x, end_x, start_y, end_y)
    };

    let mut member_timings = Vec::with_capacity(input.members.len());
    let mut onset = RationalDuration::zero();
    for member in &input.members {
        let eff_dur = member.written_duration.checked_mul(effective_scale)?;
        member_timings.push(ResolvedMemberTiming {
            note_id: member.note_id,
            written_duration: member.written_duration,
            effective_duration: eff_dur,
            onset_offset: onset,
        });
        onset = onset.checked_add(eff_dur)?;
    }

    Ok(TupletLayoutResult {
        id: input.id,
        parent_id: input.parent_id,
        nesting_depth,
        ratio: input.ratio,
        local_scale: input.ratio.scale_factor(),
        effective_scale,
        placement_side,
        placement_reason,
        beam_avoidance_shift_ss: beam_avoidance_shift,
        nested_layer_shift_ss: nested_layer_shift,
        bracket,
        label: label_layout,
        overall_bounds,
        member_timings,
    })
}

fn member_extreme_y(member: TupletMemberAnchor, side: TupletPlacementSide) -> f64 {
    match side {
        TupletPlacementSide::Above => member
            .obstacle_top_y_ss
            .max(member.notehead_y_ss)
            .max(member.stem_tip_y_ss),
        TupletPlacementSide::Below => member
            .obstacle_bottom_y_ss
            .min(member.notehead_y_ss)
            .min(member.stem_tip_y_ss),
    }
}

fn is_concave_contour(members: &[TupletMemberAnchor], side: TupletPlacementSide) -> bool {
    if members.len() < 3 {
        return false;
    }
    let first = member_extreme_y(members[0], side);
    let last = member_extreme_y(members[members.len() - 1], side);
    let mut has_peak = false;
    let mut has_valley = false;
    for member in &members[1..members.len() - 1] {
        let y = member_extreme_y(*member, side);
        if y > first.max(last) + EPSILON {
            has_peak = true;
        }
        if y < first.min(last) - EPSILON {
            has_valley = true;
        }
    }
    match side {
        TupletPlacementSide::Above => has_peak,
        TupletPlacementSide::Below => has_valley,
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_member_and_staff_shift(
    members: &[TupletMemberAnchor],
    extra_obstacles: &[ScoreObstacleBox],
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    side: TupletPlacementSide,
    config: &TupletLayoutConfig,
) -> (f64, bool) {
    let mut required_shift = 0.0f64;
    let line_y = |x: f64| -> f64 {
        let dx = (end_x - start_x).max(EPSILON);
        start_y + (end_y - start_y) * ((x - start_x) / dx)
    };

    for member in members {
        let ly = line_y(member.x_ss);
        let extreme = member_extreme_y(*member, side);
        match side {
            TupletPlacementSide::Above => {
                let target = extreme + config.min_obstacle_clearance_ss;
                if target > ly {
                    required_shift = required_shift.max(target - ly);
                }
            }
            TupletPlacementSide::Below => {
                let target = extreme - config.min_obstacle_clearance_ss;
                if target < ly {
                    required_shift = required_shift.min(target - ly);
                }
            }
        }
    }

    if config.keep_outside_staff {
        for x in [start_x, (start_x + end_x) * 0.5, end_x] {
            let ly = line_y(x);
            match side {
                TupletPlacementSide::Above => {
                    let target = config.staff_top_y_ss + config.min_obstacle_clearance_ss;
                    if target > ly {
                        required_shift = required_shift.max(target - ly);
                    }
                }
                TupletPlacementSide::Below => {
                    let target = config.staff_bottom_y_ss - config.min_obstacle_clearance_ss;
                    if target < ly {
                        required_shift = required_shift.min(target - ly);
                    }
                }
            }
        }
    }

    for obs in extra_obstacles {
        if obs.bounds.max_x < start_x - EPSILON || obs.bounds.min_x > end_x + EPSILON {
            continue;
        }
        let sample_x = obs.bounds.center_x().clamp(start_x, end_x);
        let ly = line_y(sample_x);
        match side {
            TupletPlacementSide::Above => {
                let target = obs.bounds.max_y + config.min_obstacle_clearance_ss;
                if target > ly {
                    required_shift = required_shift.max(target - ly);
                }
            }
            TupletPlacementSide::Below => {
                let target = obs.bounds.min_y - config.min_obstacle_clearance_ss;
                if target < ly {
                    required_shift = required_shift.min(target - ly);
                }
            }
        }
    }

    (required_shift, required_shift.abs() > EPSILON)
}

fn compute_beam_avoidance_shift(
    beam: BeamSpanInfo,
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    side: TupletPlacementSide,
    clearance: f64,
) -> f64 {
    if beam.side != side {
        return 0.0;
    }
    let overlap_start = start_x.max(beam.start_x_ss);
    let overlap_end = end_x.min(beam.end_x_ss);
    if overlap_end < overlap_start - EPSILON {
        return 0.0;
    }
    let dx = (end_x - start_x).max(EPSILON);
    let mut shift = 0.0f64;
    for x in [
        overlap_start,
        (overlap_start + overlap_end) * 0.5,
        overlap_end,
    ] {
        let line_y = start_y + (end_y - start_y) * ((x - start_x) / dx);
        let beam_outer = beam.outer_y_at_x(x);
        match side {
            TupletPlacementSide::Above => {
                let target = beam_outer + clearance;
                if target > line_y {
                    shift = shift.max(target - line_y);
                }
            }
            TupletPlacementSide::Below => {
                let target = beam_outer - clearance;
                if target < line_y {
                    shift = shift.min(target - line_y);
                }
            }
        }
    }
    shift
}

#[allow(clippy::too_many_arguments)]
fn compute_nested_layer_shift(
    child_boxes: &[(TupletPlacementSide, BoundingBox)],
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    side: TupletPlacementSide,
    bracket_visible: bool,
    config: &TupletLayoutConfig,
) -> f64 {
    let mut shift = 0.0f64;
    let dx = (end_x - start_x).max(EPSILON);
    let hook_allowance = if bracket_visible {
        config.hook_length_ss * 0.35
    } else {
        0.0
    };
    for (child_side, child_box) in child_boxes {
        if *child_side != side {
            continue;
        }
        if child_box.max_x < start_x - EPSILON || child_box.min_x > end_x + EPSILON {
            continue;
        }
        for sample_x in [
            child_box.min_x.clamp(start_x, end_x),
            child_box.center_x().clamp(start_x, end_x),
            child_box.max_x.clamp(start_x, end_x),
        ] {
            let line_y = start_y + (end_y - start_y) * ((sample_x - start_x) / dx);
            match side {
                TupletPlacementSide::Above => {
                    let target = child_box.max_y + config.nested_layer_spacing_ss + hook_allowance;
                    if target > line_y {
                        shift = shift.max(target - line_y);
                    }
                }
                TupletPlacementSide::Below => {
                    let target = child_box.min_y - config.nested_layer_spacing_ss - hook_allowance;
                    if target < line_y {
                        shift = shift.min(target - line_y);
                    }
                }
            }
        }
    }
    shift
}

fn estimate_label_dimensions(text: &str, config: &TupletLayoutConfig) -> (f64, f64) {
    if text.is_empty() {
        return (0.0, 0.0);
    }
    let mut units = 0.0f64;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            units += 0.62;
        } else if ch == ':' || ch == '(' || ch == ')' {
            units += 0.35;
        } else if ch.is_ascii() {
            units += 0.58;
        } else {
            units += 0.95;
        }
    }
    let width = units * config.label_font_size_ss + config.label_horizontal_padding_ss * 2.0;
    let height = config.label_font_size_ss + config.label_vertical_padding_ss * 2.0;
    (width, height)
}

fn collect_all_obstacles(
    members: &[TupletMemberAnchor],
    beam: Option<&BeamSpanInfo>,
    extra: &[ScoreObstacleBox],
    child_boxes: &[(TupletPlacementSide, BoundingBox)],
    config: &TupletLayoutConfig,
) -> Vec<BoundingBox> {
    let mut boxes = Vec::with_capacity(members.len() + extra.len() + child_boxes.len() + 2);
    for m in members {
        let min_y = m
            .obstacle_bottom_y_ss
            .min(m.notehead_y_ss)
            .min(m.stem_tip_y_ss);
        let max_y = m
            .obstacle_top_y_ss
            .max(m.notehead_y_ss)
            .max(m.stem_tip_y_ss);
        boxes.push(BoundingBox::new(m.x_ss - 0.35, m.x_ss + 0.35, min_y, max_y));
    }
    if let Some(b) = beam {
        let min_y = b.start_y_ss.min(b.end_y_ss) - b.thickness_ss * 0.5;
        let max_y = b.start_y_ss.max(b.end_y_ss) + b.thickness_ss * 0.5;
        boxes.push(BoundingBox::new(b.start_x_ss, b.end_x_ss, min_y, max_y));
    }
    for obs in extra {
        boxes.push(obs.bounds);
    }
    for (_, child_box) in child_boxes {
        boxes.push(child_box.expanded(0.0, config.nested_layer_spacing_ss * 0.25));
    }
    boxes
}

#[allow(clippy::too_many_arguments)]
fn resolve_label_layout(
    style: TupletLabelStyle,
    visible: bool,
    text: String,
    width: f64,
    height: f64,
    mid_x: f64,
    base_mid_y: f64,
    start_x: f64,
    end_x: f64,
    slope: f64,
    side: TupletPlacementSide,
    bracket_visible: bool,
    obstacles: &mut [BoundingBox],
    config: &TupletLayoutConfig,
) -> (TupletLabelLayout, f64) {
    if !visible {
        let empty = BoundingBox::new(mid_x, mid_x, base_mid_y, base_mid_y);
        return (
            TupletLabelLayout {
                visible: false,
                style,
                text,
                center_x_ss: mid_x,
                center_y_ss: base_mid_y,
                bounds: empty,
                x_nudge_ss: 0.0,
                y_shift_ss: 0.0,
                placed_outside_bracket: false,
                collision_resolved: false,
            },
            0.0,
        );
    }

    let make_box = |cx: f64, cy: f64| -> BoundingBox {
        BoundingBox::new(
            cx - width * 0.5,
            cx + width * 0.5,
            cy - height * 0.5,
            cy + height * 0.5,
        )
    };

    let has_collision = |candidate: BoundingBox, obs_list: &[BoundingBox]| -> bool {
        obs_list.iter().any(|o| candidate.intersects(*o))
    };

    let mut chosen_x = mid_x;
    let mut chosen_y = base_mid_y;
    let mut x_nudge = 0.0f64;
    let mut y_shift = 0.0f64;
    let mut collision_resolved = false;

    let initial_box = make_box(chosen_x, chosen_y);
    if has_collision(initial_box, obstacles) {
        let max_steps = (config.max_label_x_nudge_ss / config.label_nudge_step_ss).floor() as usize;
        let mut found_by_x = false;
        for step in 1..=max_steps {
            let delta = (step as f64) * config.label_nudge_step_ss;
            for dir in [-1.0, 1.0] {
                let candidate_x = (mid_x + dir * delta).clamp(start_x, end_x);
                let candidate_y = base_mid_y + slope * (candidate_x - mid_x);
                if !has_collision(make_box(candidate_x, candidate_y), obstacles) {
                    chosen_x = candidate_x;
                    chosen_y = candidate_y;
                    x_nudge = candidate_x - mid_x;
                    found_by_x = true;
                    collision_resolved = true;
                    break;
                }
            }
            if found_by_x {
                break;
            }
        }

        if !found_by_x {
            let mut target_y = chosen_y;
            for obs in obstacles.iter() {
                let candidate = make_box(chosen_x, target_y);
                if candidate.intersects(*obs) {
                    match side {
                        TupletPlacementSide::Above => {
                            let needed =
                                obs.max_y + height * 0.5 + config.label_vertical_padding_ss;
                            if needed > target_y {
                                target_y = needed;
                            }
                        }
                        TupletPlacementSide::Below => {
                            let needed =
                                obs.min_y - height * 0.5 - config.label_vertical_padding_ss;
                            if needed < target_y {
                                target_y = needed;
                            }
                        }
                    }
                }
            }
            y_shift = target_y - chosen_y;
            chosen_y = target_y;
            collision_resolved = y_shift.abs() > EPSILON;
        }
    }

    let sync_shift = if bracket_visible { y_shift } else { 0.0 };
    let bounds = make_box(chosen_x, chosen_y);
    (
        TupletLabelLayout {
            visible: true,
            style,
            text,
            center_x_ss: chosen_x,
            center_y_ss: chosen_y,
            bounds,
            x_nudge_ss: x_nudge,
            y_shift_ss: y_shift,
            placed_outside_bracket: false,
            collision_resolved,
        },
        sync_shift,
    )
}

fn split_bracket_arms(
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    label: &mut TupletLabelLayout,
    side: TupletPlacementSide,
    config: &TupletLayoutConfig,
) -> (Option<BracketArmSegment>, Option<BracketArmSegment>) {
    let dx = (end_x - start_x).max(EPSILON);
    let line_y = |x: f64| -> f64 { start_y + (end_y - start_y) * ((x - start_x) / dx) };

    if !label.visible {
        return (
            Some(BracketArmSegment {
                start_x_ss: start_x,
                start_y_ss: start_y,
                end_x_ss: end_x,
                end_y_ss: end_y,
            }),
            None,
        );
    }

    let gap_left = label.bounds.min_x;
    let gap_right = label.bounds.max_x;
    let left_len = gap_left - start_x;
    let right_len = end_x - gap_right;

    if left_len >= config.min_arm_length_ss && right_len >= config.min_arm_length_ss {
        let left_arm = BracketArmSegment {
            start_x_ss: start_x,
            start_y_ss: start_y,
            end_x_ss: gap_left,
            end_y_ss: line_y(gap_left),
        };
        let right_arm = BracketArmSegment {
            start_x_ss: gap_right,
            start_y_ss: line_y(gap_right),
            end_x_ss: end_x,
            end_y_ss: end_y,
        };
        (Some(left_arm), Some(right_arm))
    } else {
        let label_h = label.bounds.height();
        let offset = match side {
            TupletPlacementSide::Above => {
                label_h * 0.5 + config.bracket_thickness_ss + config.label_vertical_padding_ss
            }
            TupletPlacementSide::Below => {
                -(label_h * 0.5 + config.bracket_thickness_ss + config.label_vertical_padding_ss)
            }
        };
        let new_cy = line_y(label.center_x_ss) + offset;
        let half_w = label.bounds.width() * 0.5;
        label.y_shift_ss += new_cy - label.center_y_ss;
        label.center_y_ss = new_cy;
        label.bounds = BoundingBox::new(
            label.center_x_ss - half_w,
            label.center_x_ss + half_w,
            new_cy - label_h * 0.5,
            new_cy + label_h * 0.5,
        );
        label.placed_outside_bracket = true;
        (
            Some(BracketArmSegment {
                start_x_ss: start_x,
                start_y_ss: start_y,
                end_x_ss: end_x,
                end_y_ss: end_y,
            }),
            None,
        )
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

fn check_finite(value: f64, field: &'static str) -> Result<(), TupletLayoutError> {
    if !value.is_finite() {
        return Err(TupletLayoutError::NonFiniteMetric { field });
    }
    Ok(())
}

fn check_non_negative_finite(value: f64, field: &'static str) -> Result<(), TupletLayoutError> {
    check_finite(value, field)?;
    if value < 0.0 {
        return Err(TupletLayoutError::InvalidConfigValue { field });
    }
    Ok(())
}

fn check_positive_finite(value: f64, field: &'static str) -> Result<(), TupletLayoutError> {
    check_finite(value, field)?;
    if value <= 0.0 {
        return Err(TupletLayoutError::InvalidConfigValue { field });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
