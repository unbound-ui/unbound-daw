use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_NESTING_DEPTH: u8 = 4;
const MAX_RATIO_COMPONENT: u64 = 64;
const MAX_NODES_PER_GROUP: usize = 256;
const MAX_DOTS_SUPPORTED: u8 = 4;
const MAX_COLLISION_ITERATIONS: u32 = 16;
const DEFAULT_BEAM_MAX_SLOPE: f64 = 0.25;
const DEFAULT_BRACKET_THICKNESS_SP: f64 = 0.16;
const DEFAULT_BRACKET_HOOK_LENGTH_SP: f64 = 0.80;
const DEFAULT_BRACKET_CLEARANCE_SP: f64 = 0.65;
const DEFAULT_NUMERAL_GAP_SP: f64 = 0.45;
const DEFAULT_NUMERAL_HEIGHT_SP: f64 = 1.10;
const DEFAULT_NUMERAL_WIDTH_PER_CHAR_SP: f64 = 0.62;
const DEFAULT_NESTED_LAYER_STEP_SP: f64 = 1.75;
const DEFAULT_FLAG_EXTRA_CLEARANCE_SP: f64 = 0.55;
const DEFAULT_STEM_CLEARANCE_SP: f64 = 0.45;
const DEFAULT_STAFF_HALF_HEIGHT_SP: f64 = 2.0;
const DEFAULT_MIN_ARM_WIDTH_SP: f64 = 0.35;
const DEFAULT_EPSILON: f64 = 1e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletSpecError {
    ZeroRatioComponent {
        group_id: u64,
        actual_notes: u64,
        normal_notes: u64,
    },
    RatioComponentTooLarge {
        group_id: u64,
        actual_notes: u64,
        normal_notes: u64,
        max_allowed: u64,
    },
    EmptyTupletGroup {
        group_id: u64,
    },
    DuplicateGroupId {
        group_id: u64,
    },
    DuplicateEventId {
        event_id: u64,
    },
    NestingDepthExceeded {
        group_id: u64,
        depth: u8,
        max_depth: u8,
    },
    NodeCountExceeded {
        group_id: u64,
        count: usize,
        max_count: usize,
    },
    UnsupportedDotCount {
        event_id: u64,
        dots: u8,
        max_dots: u8,
    },
    DurationMismatch {
        group_id: u64,
        actual_numerator: u128,
        actual_denominator: u128,
        expected_numerator: u128,
        expected_denominator: u128,
    },
    RationalOverflow {
        context: &'static str,
    },
    DivisionByZero {
        context: &'static str,
    },
    InvalidGeometryValue {
        field: &'static str,
    },
    NonFiniteCoordinate {
        event_id: u64,
        field: &'static str,
    },
    NonMonotonicSpan {
        group_id: u64,
        start_x_sp: i64,
        end_x_sp: i64,
    },
    MeasureDurationOverflow,
    MeasureDurationMismatch {
        actual_numerator: u128,
        actual_denominator: u128,
        expected_numerator: u128,
        expected_denominator: u128,
    },
}

impl fmt::Display for TupletSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroRatioComponent {
                group_id,
                actual_notes,
                normal_notes,
            } => write!(
                f,
                "连音组 {} 的比例分量为零（实际 {} : 正常 {}）",
                group_id, actual_notes, normal_notes
            ),
            Self::RatioComponentTooLarge {
                group_id,
                actual_notes,
                normal_notes,
                max_allowed,
            } => write!(
                f,
                "连音组 {} 的比例 {}:{} 超出上限 {}",
                group_id, actual_notes, normal_notes, max_allowed
            ),
            Self::EmptyTupletGroup { group_id } => {
                write!(f, "连音组 {} 不包含任何子音符或嵌套连音组", group_id)
            }
            Self::DuplicateGroupId { group_id } => {
                write!(f, "检测到重复的连音组标识 {}", group_id)
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的音符事件标识 {}", event_id)
            }
            Self::NestingDepthExceeded {
                group_id,
                depth,
                max_depth,
            } => write!(
                f,
                "连音组 {} 的嵌套深度 {} 超出允许上限 {}",
                group_id, depth, max_depth
            ),
            Self::NodeCountExceeded {
                group_id,
                count,
                max_count,
            } => write!(
                f,
                "连音组 {} 的子节点数量 {} 超出上限 {}",
                group_id, count, max_count
            ),
            Self::UnsupportedDotCount {
                event_id,
                dots,
                max_dots,
            } => write!(
                f,
                "音符事件 {} 的附点数量 {} 超出支持上限 {}",
                event_id, dots, max_dots
            ),
            Self::DurationMismatch {
                group_id,
                actual_numerator,
                actual_denominator,
                expected_numerator,
                expected_denominator,
            } => write!(
                f,
                "连音组 {} 时值总和 {}/{} 与期望时值 {}/{} 不一致",
                group_id,
                actual_numerator,
                actual_denominator,
                expected_numerator,
                expected_denominator
            ),
            Self::RationalOverflow { context } => {
                write!(f, "有理数时值运算在「{}」阶段发生溢出", context)
            }
            Self::DivisionByZero { context } => {
                write!(f, "有理数运算在「{}」阶段出现除零错误", context)
            }
            Self::InvalidGeometryValue { field } => {
                write!(f, "排版配置字段「{}」取值非法（必须为有限正数）", field)
            }
            Self::NonFiniteCoordinate { event_id, field } => {
                write!(
                    f,
                    "音符事件 {} 的坐标字段「{}」不是有限数值",
                    event_id, field
                )
            }
            Self::NonMonotonicSpan {
                group_id,
                start_x_sp,
                end_x_sp,
            } => write!(
                f,
                "连音组 {} 的水平跨度非法（起点缩放值 {} 大于终点缩放值 {}）",
                group_id, start_x_sp, end_x_sp
            ),
            Self::MeasureDurationOverflow => {
                write!(f, "小节连音时值守恒校验过程中发生有理数溢出")
            }
            Self::MeasureDurationMismatch {
                actual_numerator,
                actual_denominator,
                expected_numerator,
                expected_denominator,
            } => write!(
                f,
                "小节总时值 {}/{} 与拍号目标时值 {}/{} 不一致",
                actual_numerator, actual_denominator, expected_numerator, expected_denominator
            ),
        }
    }
}

impl std::error::Error for TupletSpecError {}

pub fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn lcm_u128(a: u128, b: u128) -> Result<u128, TupletSpecError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u128(a, b);
    (a / g)
        .checked_mul(b)
        .ok_or(TupletSpecError::RationalOverflow {
            context: "最小公倍数",
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rational {
    numerator: u128,
    denominator: u128,
}

impl Rational {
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

    pub fn from_u64(value: u64) -> Self {
        Self {
            numerator: u128::from(value),
            denominator: 1,
        }
    }

    pub fn new(numerator: u128, denominator: u128) -> Result<Self, TupletSpecError> {
        if denominator == 0 {
            return Err(TupletSpecError::DivisionByZero {
                context: "构造有理数",
            });
        }
        if numerator == 0 {
            return Ok(Self::zero());
        }
        let g = gcd_u128(numerator, denominator);
        Ok(Self {
            numerator: numerator / g,
            denominator: denominator / g,
        })
    }

    pub fn numerator(self) -> u128 {
        self.numerator
    }

    pub fn denominator(self) -> u128 {
        self.denominator
    }

    pub fn as_reduced_pair(self) -> (u128, u128) {
        (self.numerator, self.denominator)
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn is_integer(self) -> bool {
        self.denominator == 1
    }

    pub fn to_f64(self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let g = gcd_u128(self.denominator, rhs.denominator);
        let left_scale = rhs.denominator / g;
        let right_scale = self.denominator / g;
        let left_term =
            self.numerator
                .checked_mul(left_scale)
                .ok_or(TupletSpecError::RationalOverflow {
                    context: "有理数加法左项",
                })?;
        let right_term =
            rhs.numerator
                .checked_mul(right_scale)
                .ok_or(TupletSpecError::RationalOverflow {
                    context: "有理数加法右项",
                })?;
        let num = left_term
            .checked_add(right_term)
            .ok_or(TupletSpecError::RationalOverflow {
                context: "有理数加法分子",
            })?;
        let den =
            self.denominator
                .checked_mul(left_scale)
                .ok_or(TupletSpecError::RationalOverflow {
                    context: "有理数加法分母",
                })?;
        Self::new(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let g = gcd_u128(self.denominator, rhs.denominator);
        let left_scale = rhs.denominator / g;
        let right_scale = self.denominator / g;
        let left_term =
            self.numerator
                .checked_mul(left_scale)
                .ok_or(TupletSpecError::RationalOverflow {
                    context: "有理数减法左项",
                })?;
        let right_term =
            rhs.numerator
                .checked_mul(right_scale)
                .ok_or(TupletSpecError::RationalOverflow {
                    context: "有理数减法右项",
                })?;
        let num = left_term
            .checked_sub(right_term)
            .ok_or(TupletSpecError::RationalOverflow {
                context: "有理数减法下溢",
            })?;
        let den =
            self.denominator
                .checked_mul(left_scale)
                .ok_or(TupletSpecError::RationalOverflow {
                    context: "有理数减法分母",
                })?;
        Self::new(num, den)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, TupletSpecError> {
        if self.numerator == 0 || rhs.numerator == 0 {
            return Ok(Self::zero());
        }
        let g1 = gcd_u128(self.numerator, rhs.denominator);
        let g2 = gcd_u128(rhs.numerator, self.denominator);
        let num = (self.numerator / g1)
            .checked_mul(rhs.numerator / g2)
            .ok_or(TupletSpecError::RationalOverflow {
                context: "有理数乘法分子",
            })?;
        let den = (self.denominator / g2)
            .checked_mul(rhs.denominator / g1)
            .ok_or(TupletSpecError::RationalOverflow {
                context: "有理数乘法分母",
            })?;
        Self::new(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, TupletSpecError> {
        if rhs.numerator == 0 {
            return Err(TupletSpecError::DivisionByZero {
                context: "有理数除法",
            });
        }
        let inv = Self::new(rhs.denominator, rhs.numerator)?;
        self.checked_mul(inv)
    }

    pub fn cmp_exact(self, rhs: Self) -> Result<std::cmp::Ordering, TupletSpecError> {
        let g = gcd_u128(self.denominator, rhs.denominator);
        let left = self.numerator.checked_mul(rhs.denominator / g).ok_or(
            TupletSpecError::RationalOverflow {
                context: "有理数比较左项",
            },
        )?;
        let right = rhs.numerator.checked_mul(self.denominator / g).ok_or(
            TupletSpecError::RationalOverflow {
                context: "有理数比较右项",
            },
        )?;
        Ok(left.cmp(&right))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TupletRatio {
    pub actual_notes: u64,
    pub normal_notes: u64,
}

impl TupletRatio {
    pub fn new(actual_notes: u64, normal_notes: u64) -> Result<Self, TupletSpecError> {
        let ratio = Self {
            actual_notes,
            normal_notes,
        };
        ratio.validate(0, MAX_RATIO_COMPONENT)?;
        Ok(ratio)
    }

    pub fn triplet() -> Self {
        Self {
            actual_notes: 3,
            normal_notes: 2,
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

    pub fn quintuplet() -> Self {
        Self {
            actual_notes: 5,
            normal_notes: 4,
        }
    }

    pub fn sextuplet() -> Self {
        Self {
            actual_notes: 6,
            normal_notes: 4,
        }
    }

    pub fn septuplet() -> Self {
        Self {
            actual_notes: 7,
            normal_notes: 4,
        }
    }

    pub fn nonuplet() -> Self {
        Self {
            actual_notes: 9,
            normal_notes: 8,
        }
    }

    pub fn validate(self, group_id: u64, max_component: u64) -> Result<(), TupletSpecError> {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return Err(TupletSpecError::ZeroRatioComponent {
                group_id,
                actual_notes: self.actual_notes,
                normal_notes: self.normal_notes,
            });
        }
        if self.actual_notes > max_component || self.normal_notes > max_component {
            return Err(TupletSpecError::RatioComponentTooLarge {
                group_id,
                actual_notes: self.actual_notes,
                normal_notes: self.normal_notes,
                max_allowed: max_component,
            });
        }
        Ok(())
    }

    pub fn reduced(self) -> Result<Self, TupletSpecError> {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return Err(TupletSpecError::ZeroRatioComponent {
                group_id: 0,
                actual_notes: self.actual_notes,
                normal_notes: self.normal_notes,
            });
        }
        let g = gcd_u128(u128::from(self.actual_notes), u128::from(self.normal_notes)) as u64;
        Ok(Self {
            actual_notes: self.actual_notes / g,
            normal_notes: self.normal_notes / g,
        })
    }

    pub fn is_reducible(self) -> bool {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return false;
        }
        gcd_u128(u128::from(self.actual_notes), u128::from(self.normal_notes)) > 1
    }

    pub fn time_scale_factor(self) -> Result<Rational, TupletSpecError> {
        Rational::new(u128::from(self.normal_notes), u128::from(self.actual_notes))
    }

    pub fn display_label(self, style: TupletNumberStyle, unit_kind: NoteDurationKind) -> String {
        match style {
            TupletNumberStyle::NumberOnly => format!("{}", self.actual_notes),
            TupletNumberStyle::RatioColon => format!("{}:{}", self.actual_notes, self.normal_notes),
            TupletNumberStyle::RatioWithNoteValue => format!(
                "{}{}:{}{}",
                self.actual_notes,
                unit_kind.short_symbol(),
                self.normal_notes,
                unit_kind.short_symbol()
            ),
            TupletNumberStyle::Hidden => String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteDurationKind {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    OneTwentyEighth,
}

impl NoteDurationKind {
    pub fn rational_whole_value(self) -> Rational {
        let den = match self {
            Self::Whole => 1_u128,
            Self::Half => 2_u128,
            Self::Quarter => 4_u128,
            Self::Eighth => 8_u128,
            Self::Sixteenth => 16_u128,
            Self::ThirtySecond => 32_u128,
            Self::SixtyFourth => 64_u128,
            Self::OneTwentyEighth => 128_u128,
        };
        Rational {
            numerator: 1,
            denominator: den,
        }
    }

    pub fn beam_level(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::SixtyFourth => 4,
            Self::OneTwentyEighth => 5,
        }
    }

    pub fn is_beamable(self) -> bool {
        self.beam_level() > 0
    }

    pub fn requires_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }

    pub fn short_symbol(self) -> &'static str {
        match self {
            Self::Whole => "1",
            Self::Half => "2",
            Self::Quarter => "4",
            Self::Eighth => "8",
            Self::Sixteenth => "16",
            Self::ThirtySecond => "32",
            Self::SixtyFourth => "64",
            Self::OneTwentyEighth => "128",
        }
    }

    pub fn dotted_value(self, dots: u8, event_id: u64) -> Result<Rational, TupletSpecError> {
        if dots > MAX_DOTS_SUPPORTED {
            return Err(TupletSpecError::UnsupportedDotCount {
                event_id,
                dots,
                max_dots: MAX_DOTS_SUPPORTED,
            });
        }
        let base = self.rational_whole_value();
        let pow = 1_u128 << u32::from(dots);
        let factor = Rational::new((pow << 1) - 1, pow)?;
        base.checked_mul(factor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamCoverage {
    FullBeam,
    PartialBeam,
    Unbeamed,
    IncludesRest,
    MixedBeamGroups,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TupletNumberStyle {
    NumberOnly,
    RatioColon,
    RatioWithNoteValue,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TupletBracketVisibilityMode {
    Auto,
    AlwaysShow,
    AlwaysHide,
    ShowOnNestedOrUnbeamed,
    ShowOnRatioDisplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TupletBracketSide {
    Auto,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BracketDecisionReason {
    ExplicitAlwaysShow,
    ExplicitAlwaysHide,
    OmittedFullBeamCoverage,
    ShownNestedLayer,
    ShownPartialOrMixedBeam,
    ShownUnbeamedOrLongNote,
    ShownContainsRest,
    ShownExplicitRatio,
    ShownHiddenNumberFallback,
}

impl BracketDecisionReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::ExplicitAlwaysShow => "显式配置强制显示连音括号",
            Self::ExplicitAlwaysHide => "显式配置强制隐藏连音括号",
            Self::OmittedFullBeamCoverage => "全符杠覆盖且无休止符，按排版惯例自动省略括号",
            Self::ShownNestedLayer => "嵌套连音层级必须显示括号以区分作用域",
            Self::ShownPartialOrMixedBeam => "存在局部符杠或混合符杠组，需要括号标示边界",
            Self::ShownUnbeamedOrLongNote => "包含无符杠音符或长时值音符，需要括号标示范围",
            Self::ShownContainsRest => "连音组内含休止符，需要括号避免节奏歧义",
            Self::ShownExplicitRatio => "使用比例文本标注时同步显示括号以增强可读性",
            Self::ShownHiddenNumberFallback => "数字隐藏时保留括号作为连音分组边界",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSp {
    pub x: f64,
    pub y: f64,
}

impl PointSp {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentSp {
    pub start: PointSp,
    pub end: PointSp,
}

impl SegmentSp {
    pub fn new(start: PointSp, end: PointSp) -> Self {
        Self { start, end }
    }

    pub fn length(self) -> f64 {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl RectSp {
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        let (lx, hx) = if min_x <= max_x {
            (min_x, max_x)
        } else {
            (max_x, min_x)
        };
        let (ly, hy) = if min_y <= max_y {
            (min_y, max_y)
        } else {
            (max_y, min_y)
        };
        Self {
            min_x: lx,
            min_y: ly,
            max_x: hx,
            max_y: hy,
        }
    }

    pub fn width(self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn overlaps(self, other: Self, margin: f64) -> bool {
        let sep_x = self.max_x + margin <= other.min_x || other.max_x + margin <= self.min_x;
        let sep_y = self.max_y + margin <= other.min_y || other.max_y + margin <= self.min_y;
        !(sep_x || sep_y)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    pub fn expanded(self, pad: f64) -> Self {
        Self {
            min_x: self.min_x - pad,
            min_y: self.min_y - pad,
            max_x: self.max_x + pad,
            max_y: self.max_y + pad,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletNoteAnchor {
    pub event_id: u64,
    pub x_center_sp: f64,
    pub head_y_sp: f64,
    pub stem_tip_y_sp: f64,
    pub stem_direction: StemDirection,
    pub duration_kind: NoteDurationKind,
    pub dots: u8,
    pub is_rest: bool,
    pub beam_group_id: Option<u64>,
    pub is_flagged: bool,
    pub flag_clearance_sp: f64,
}

impl TupletNoteAnchor {
    pub fn validate(&self) -> Result<(), TupletSpecError> {
        if !self.x_center_sp.is_finite() {
            return Err(TupletSpecError::NonFiniteCoordinate {
                event_id: self.event_id,
                field: "x_center_sp",
            });
        }
        if !self.head_y_sp.is_finite() {
            return Err(TupletSpecError::NonFiniteCoordinate {
                event_id: self.event_id,
                field: "head_y_sp",
            });
        }
        if !self.stem_tip_y_sp.is_finite() {
            return Err(TupletSpecError::NonFiniteCoordinate {
                event_id: self.event_id,
                field: "stem_tip_y_sp",
            });
        }
        if !self.flag_clearance_sp.is_finite() || self.flag_clearance_sp < 0.0 {
            return Err(TupletSpecError::NonFiniteCoordinate {
                event_id: self.event_id,
                field: "flag_clearance_sp",
            });
        }
        if self.dots > MAX_DOTS_SUPPORTED {
            return Err(TupletSpecError::UnsupportedDotCount {
                event_id: self.event_id,
                dots: self.dots,
                max_dots: MAX_DOTS_SUPPORTED,
            });
        }
        Ok(())
    }

    pub fn local_duration(&self) -> Result<Rational, TupletSpecError> {
        self.duration_kind.dotted_value(self.dots, self.event_id)
    }

    pub fn top_extent_y(&self) -> f64 {
        let base_top = self.head_y_sp.max(self.stem_tip_y_sp);
        if self.is_flagged && matches!(self.stem_direction, StemDirection::Up) {
            base_top + self.flag_clearance_sp
        } else {
            base_top
        }
    }

    pub fn bottom_extent_y(&self) -> f64 {
        let base_bottom = self.head_y_sp.min(self.stem_tip_y_sp);
        if self.is_flagged && matches!(self.stem_direction, StemDirection::Down) {
            base_bottom - self.flag_clearance_sp
        } else {
            base_bottom
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TupletChild {
    Event(TupletNoteAnchor),
    Nested(TupletGroup),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletGroup {
    pub group_id: u64,
    pub ratio: TupletRatio,
    pub normal_unit: NoteDurationKind,
    pub children: Vec<TupletChild>,
    pub style_override: Option<TupletNumberStyle>,
    pub bracket_mode_override: Option<TupletBracketVisibilityMode>,
    pub bracket_side_override: Option<TupletBracketSide>,
    pub explicit_beam_slope: Option<f64>,
}

impl TupletGroup {
    pub fn expected_local_duration(&self) -> Result<Rational, TupletSpecError> {
        let unit = self.normal_unit.rational_whole_value();
        let count = Rational::from_u64(self.ratio.actual_notes);
        unit.checked_mul(count)
    }

    pub fn expected_sounding_duration(&self) -> Result<Rational, TupletSpecError> {
        let unit = self.normal_unit.rational_whole_value();
        let count = Rational::from_u64(self.ratio.normal_notes);
        unit.checked_mul(count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletValidationLimits {
    pub max_nesting_depth: u8,
    pub max_ratio_component: u64,
    pub max_nodes_per_group: usize,
    pub strict_exact_duration: bool,
}

impl Default for TupletValidationLimits {
    fn default() -> Self {
        Self {
            max_nesting_depth: MAX_NESTING_DEPTH,
            max_ratio_component: MAX_RATIO_COMPONENT,
            max_nodes_per_group: MAX_NODES_PER_GROUP,
            strict_exact_duration: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TupletLayoutConfig {
    pub default_number_style: TupletNumberStyle,
    pub default_bracket_mode: TupletBracketVisibilityMode,
    pub default_bracket_side: TupletBracketSide,
    pub bracket_thickness_sp: f64,
    pub bracket_hook_length_sp: f64,
    pub bracket_clearance_sp: f64,
    pub numeral_gap_sp: f64,
    pub numeral_height_sp: f64,
    pub numeral_width_per_char_sp: f64,
    pub nested_layer_step_sp: f64,
    pub flag_extra_clearance_sp: f64,
    pub stem_clearance_sp: f64,
    pub staff_half_height_sp: f64,
    pub max_beam_slope: f64,
    pub min_arm_width_sp: f64,
    pub follow_beam_slope: bool,
    pub enable_flag_avoidance: bool,
    pub enable_stem_avoidance: bool,
}

impl Default for TupletLayoutConfig {
    fn default() -> Self {
        Self {
            default_number_style: TupletNumberStyle::NumberOnly,
            default_bracket_mode: TupletBracketVisibilityMode::Auto,
            default_bracket_side: TupletBracketSide::Auto,
            bracket_thickness_sp: DEFAULT_BRACKET_THICKNESS_SP,
            bracket_hook_length_sp: DEFAULT_BRACKET_HOOK_LENGTH_SP,
            bracket_clearance_sp: DEFAULT_BRACKET_CLEARANCE_SP,
            numeral_gap_sp: DEFAULT_NUMERAL_GAP_SP,
            numeral_height_sp: DEFAULT_NUMERAL_HEIGHT_SP,
            numeral_width_per_char_sp: DEFAULT_NUMERAL_WIDTH_PER_CHAR_SP,
            nested_layer_step_sp: DEFAULT_NESTED_LAYER_STEP_SP,
            flag_extra_clearance_sp: DEFAULT_FLAG_EXTRA_CLEARANCE_SP,
            stem_clearance_sp: DEFAULT_STEM_CLEARANCE_SP,
            staff_half_height_sp: DEFAULT_STAFF_HALF_HEIGHT_SP,
            max_beam_slope: DEFAULT_BEAM_MAX_SLOPE,
            min_arm_width_sp: DEFAULT_MIN_ARM_WIDTH_SP,
            follow_beam_slope: true,
            enable_flag_avoidance: true,
            enable_stem_avoidance: true,
        }
    }
}

impl TupletLayoutConfig {
    pub fn validate(&self) -> Result<(), TupletSpecError> {
        let checks = [
            ("bracket_thickness_sp", self.bracket_thickness_sp),
            ("bracket_hook_length_sp", self.bracket_hook_length_sp),
            ("bracket_clearance_sp", self.bracket_clearance_sp),
            ("numeral_gap_sp", self.numeral_gap_sp),
            ("numeral_height_sp", self.numeral_height_sp),
            ("numeral_width_per_char_sp", self.numeral_width_per_char_sp),
            ("nested_layer_step_sp", self.nested_layer_step_sp),
            ("staff_half_height_sp", self.staff_half_height_sp),
            ("max_beam_slope", self.max_beam_slope),
            ("min_arm_width_sp", self.min_arm_width_sp),
        ];
        for (field, value) in checks {
            if !value.is_finite() || value <= 0.0 {
                return Err(TupletSpecError::InvalidGeometryValue { field });
            }
        }
        if !self.flag_extra_clearance_sp.is_finite() || self.flag_extra_clearance_sp < 0.0 {
            return Err(TupletSpecError::InvalidGeometryValue {
                field: "flag_extra_clearance_sp",
            });
        }
        if !self.stem_clearance_sp.is_finite() || self.stem_clearance_sp < 0.0 {
            return Err(TupletSpecError::InvalidGeometryValue {
                field: "stem_clearance_sp",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedTupletEvent {
    pub anchor: TupletNoteAnchor,
    pub depth: u8,
    pub effective_ratio: Rational,
    pub local_duration: Rational,
    pub effective_duration: Rational,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ValidatedTupletChild {
    Event(ValidatedTupletEvent),
    Nested(ValidatedTupletNode),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedTupletNode {
    pub group_id: u64,
    pub depth: u8,
    pub ratio: TupletRatio,
    pub reduced_ratio: TupletRatio,
    pub normal_unit: NoteDurationKind,
    pub local_scale_factor: Rational,
    pub cumulative_scale_factor: Rational,
    pub local_duration_sum: Rational,
    pub expected_local_duration: Rational,
    pub effective_duration_sum: Rational,
    pub beam_coverage: BeamCoverage,
    pub dominant_stem_direction: StemDirection,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub min_head_y_sp: f64,
    pub max_head_y_sp: f64,
    pub max_top_extent_sp: f64,
    pub min_bottom_extent_sp: f64,
    pub has_flagged_event: bool,
    pub has_stem_event: bool,
    pub style_override: Option<TupletNumberStyle>,
    pub bracket_mode_override: Option<TupletBracketVisibilityMode>,
    pub bracket_side_override: Option<TupletBracketSide>,
    pub explicit_beam_slope: Option<f64>,
    pub total_events: usize,
    pub nested_group_count: usize,
    pub children: Vec<ValidatedTupletChild>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletDiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletDiagnostic {
    pub severity: TupletDiagnosticSeverity,
    pub code: &'static str,
    pub group_id: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletBracketDecision {
    pub group_id: u64,
    pub depth: u8,
    pub visible: bool,
    pub reason: BracketDecisionReason,
    pub side: StemDirection,
    pub number_style: TupletNumberStyle,
    pub label_text: String,
    pub beam_coverage: BeamCoverage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletBracketGeometry {
    pub group_id: u64,
    pub depth: u8,
    pub side: StemDirection,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub slope: f64,
    pub slope_clamped: bool,
    pub followed_beam_slope: bool,
    pub hook_length_sp: f64,
    pub left_hook: SegmentSp,
    pub right_hook: SegmentSp,
    pub left_segment: Option<SegmentSp>,
    pub right_segment: Option<SegmentSp>,
    pub numeral_rect: Option<RectSp>,
    pub combined_bounds: RectSp,
    pub collision_nudges: u32,
    pub flag_avoidance_shift_sp: f64,
    pub stem_avoidance_shift_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletLayoutPlan {
    pub root: ValidatedTupletNode,
    pub decisions: BTreeMap<u64, TupletBracketDecision>,
    pub brackets: BTreeMap<u64, TupletBracketGeometry>,
    pub diagnostics: Vec<TupletDiagnostic>,
    pub total_effective_duration: Rational,
    pub max_depth_seen: u8,
    pub total_events: usize,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureConservationReport {
    pub group_count: usize,
    pub total_effective_duration: Rational,
    pub expected_measure_duration: Rational,
    pub is_exact_match: bool,
    pub residual_ratio: Rational,
    pub group_durations: BTreeMap<u64, Rational>,
}

pub fn validate_tuplet_tree(
    root: &TupletGroup,
    limits: &TupletValidationLimits,
) -> Result<ValidatedTupletNode, TupletSpecError> {
    let mut seen_groups = BTreeSet::new();
    let mut seen_events = BTreeSet::new();
    validate_group_recursive(
        root,
        0,
        Rational::one(),
        limits,
        &mut seen_groups,
        &mut seen_events,
    )
}

fn validate_group_recursive(
    group: &TupletGroup,
    depth: u8,
    parent_scale: Rational,
    limits: &TupletValidationLimits,
    seen_groups: &mut BTreeSet<u64>,
    seen_events: &mut BTreeSet<u64>,
) -> Result<ValidatedTupletNode, TupletSpecError> {
    if !seen_groups.insert(group.group_id) {
        return Err(TupletSpecError::DuplicateGroupId {
            group_id: group.group_id,
        });
    }
    if depth > limits.max_nesting_depth {
        return Err(TupletSpecError::NestingDepthExceeded {
            group_id: group.group_id,
            depth,
            max_depth: limits.max_nesting_depth,
        });
    }
    group
        .ratio
        .validate(group.group_id, limits.max_ratio_component)?;
    if group.children.is_empty() {
        return Err(TupletSpecError::EmptyTupletGroup {
            group_id: group.group_id,
        });
    }
    if group.children.len() > limits.max_nodes_per_group {
        return Err(TupletSpecError::NodeCountExceeded {
            group_id: group.group_id,
            count: group.children.len(),
            max_count: limits.max_nodes_per_group,
        });
    }
    if let Some(slope) = group.explicit_beam_slope
        && !slope.is_finite()
    {
        return Err(TupletSpecError::InvalidGeometryValue {
            field: "explicit_beam_slope",
        });
    }

    let reduced_ratio = group.ratio.reduced()?;
    let local_scale = group.ratio.time_scale_factor()?;
    let cumulative_scale = parent_scale.checked_mul(local_scale)?;
    let expected_local_duration = group.expected_local_duration()?;

    let mut validated_children = Vec::with_capacity(group.children.len());
    let mut local_duration_sum = Rational::zero();
    let mut effective_duration_sum = Rational::zero();
    let mut total_events = 0_usize;
    let mut nested_group_count = 0_usize;
    let mut up_votes = 0_usize;
    let mut down_votes = 0_usize;
    let mut has_rest = false;
    let mut all_beamable = true;
    let mut any_beamable = false;
    let mut beam_ids = BTreeSet::new();
    let mut unbeamed_event_count = 0_usize;
    let mut has_flagged_event = false;
    let mut has_stem_event = false;

    let mut start_x = f64::INFINITY;
    let mut end_x = f64::NEG_INFINITY;
    let mut min_head_y = f64::INFINITY;
    let mut max_head_y = f64::NEG_INFINITY;
    let mut max_top_extent = f64::NEG_INFINITY;
    let mut min_bottom_extent = f64::INFINITY;

    for child in &group.children {
        match child {
            TupletChild::Event(anchor) => {
                anchor.validate()?;
                if !seen_events.insert(anchor.event_id) {
                    return Err(TupletSpecError::DuplicateEventId {
                        event_id: anchor.event_id,
                    });
                }
                let local_dur = anchor.local_duration()?;
                let eff_dur = local_dur.checked_mul(cumulative_scale)?;
                local_duration_sum = local_duration_sum.checked_add(local_dur)?;
                effective_duration_sum = effective_duration_sum.checked_add(eff_dur)?;
                total_events += 1;

                match anchor.stem_direction {
                    StemDirection::Up => up_votes += 1,
                    StemDirection::Down => down_votes += 1,
                }
                if anchor.is_rest {
                    has_rest = true;
                    all_beamable = false;
                } else if anchor.duration_kind.is_beamable() {
                    any_beamable = true;
                    if let Some(bg_id) = anchor.beam_group_id {
                        beam_ids.insert(bg_id);
                    } else {
                        unbeamed_event_count += 1;
                    }
                } else {
                    all_beamable = false;
                    unbeamed_event_count += 1;
                }
                if anchor.is_flagged {
                    has_flagged_event = true;
                }
                if anchor.duration_kind.requires_stem() && !anchor.is_rest {
                    has_stem_event = true;
                }

                start_x = start_x.min(anchor.x_center_sp);
                end_x = end_x.max(anchor.x_center_sp);
                min_head_y = min_head_y.min(anchor.head_y_sp);
                max_head_y = max_head_y.max(anchor.head_y_sp);
                max_top_extent = max_top_extent.max(anchor.top_extent_y());
                min_bottom_extent = min_bottom_extent.min(anchor.bottom_extent_y());

                validated_children.push(ValidatedTupletChild::Event(ValidatedTupletEvent {
                    anchor: anchor.clone(),
                    depth,
                    effective_ratio: cumulative_scale,
                    local_duration: local_dur,
                    effective_duration: eff_dur,
                }));
            }
            TupletChild::Nested(sub_group) => {
                let sub = validate_group_recursive(
                    sub_group,
                    depth + 1,
                    cumulative_scale,
                    limits,
                    seen_groups,
                    seen_events,
                )?;
                let sub_local_contribution = sub
                    .expected_local_duration
                    .checked_mul(sub.local_scale_factor)?;
                local_duration_sum = local_duration_sum.checked_add(sub_local_contribution)?;
                effective_duration_sum =
                    effective_duration_sum.checked_add(sub.effective_duration_sum)?;
                total_events += sub.total_events;
                nested_group_count += 1 + sub.nested_group_count;

                match sub.dominant_stem_direction {
                    StemDirection::Up => up_votes += 1,
                    StemDirection::Down => down_votes += 1,
                }
                match sub.beam_coverage {
                    BeamCoverage::FullBeam => {
                        any_beamable = true;
                    }
                    BeamCoverage::PartialBeam => {
                        any_beamable = true;
                        all_beamable = false;
                    }
                    BeamCoverage::MixedBeamGroups => {
                        any_beamable = true;
                        all_beamable = false;
                    }
                    BeamCoverage::Unbeamed => {
                        all_beamable = false;
                    }
                    BeamCoverage::IncludesRest => {
                        has_rest = true;
                        all_beamable = false;
                    }
                }
                if sub.has_flagged_event {
                    has_flagged_event = true;
                }
                if sub.has_stem_event {
                    has_stem_event = true;
                }

                start_x = start_x.min(sub.start_x_sp);
                end_x = end_x.max(sub.end_x_sp);
                min_head_y = min_head_y.min(sub.min_head_y_sp);
                max_head_y = max_head_y.max(sub.max_head_y_sp);
                max_top_extent = max_top_extent.max(sub.max_top_extent_sp);
                min_bottom_extent = min_bottom_extent.min(sub.min_bottom_extent_sp);

                validated_children.push(ValidatedTupletChild::Nested(sub));
            }
        }
    }

    if limits.strict_exact_duration && local_duration_sum != expected_local_duration {
        return Err(TupletSpecError::DurationMismatch {
            group_id: group.group_id,
            actual_numerator: local_duration_sum.numerator(),
            actual_denominator: local_duration_sum.denominator(),
            expected_numerator: expected_local_duration.numerator(),
            expected_denominator: expected_local_duration.denominator(),
        });
    }

    if end_x + DEFAULT_EPSILON < start_x {
        return Err(TupletSpecError::NonMonotonicSpan {
            group_id: group.group_id,
            start_x_sp: (start_x * 1000.0).round() as i64,
            end_x_sp: (end_x * 1000.0).round() as i64,
        });
    }

    let beam_coverage = if has_rest {
        BeamCoverage::IncludesRest
    } else if all_beamable && any_beamable && unbeamed_event_count == 0 {
        if nested_group_count == 0 && beam_ids.len() == 1 {
            BeamCoverage::FullBeam
        } else if nested_group_count > 0 && beam_ids.len() <= 1 {
            BeamCoverage::FullBeam
        } else {
            BeamCoverage::MixedBeamGroups
        }
    } else if any_beamable {
        if beam_ids.len() > 1 {
            BeamCoverage::MixedBeamGroups
        } else {
            BeamCoverage::PartialBeam
        }
    } else {
        BeamCoverage::Unbeamed
    };

    let dominant_stem_direction = if up_votes >= down_votes {
        StemDirection::Up
    } else {
        StemDirection::Down
    };

    Ok(ValidatedTupletNode {
        group_id: group.group_id,
        depth,
        ratio: group.ratio,
        reduced_ratio,
        normal_unit: group.normal_unit,
        local_scale_factor: local_scale,
        cumulative_scale_factor: cumulative_scale,
        local_duration_sum,
        expected_local_duration,
        effective_duration_sum,
        beam_coverage,
        dominant_stem_direction,
        start_x_sp: start_x,
        end_x_sp: end_x,
        min_head_y_sp: min_head_y,
        max_head_y_sp: max_head_y,
        max_top_extent_sp: max_top_extent,
        min_bottom_extent_sp: min_bottom_extent,
        has_flagged_event,
        has_stem_event,
        style_override: group.style_override,
        bracket_mode_override: group.bracket_mode_override,
        bracket_side_override: group.bracket_side_override,
        explicit_beam_slope: group.explicit_beam_slope,
        total_events,
        nested_group_count,
        children: validated_children,
    })
}

pub fn resolve_bracket_visibility(
    node: &ValidatedTupletNode,
    config: &TupletLayoutConfig,
) -> TupletBracketDecision {
    let number_style = node.style_override.unwrap_or(config.default_number_style);
    let mode = node
        .bracket_mode_override
        .unwrap_or(config.default_bracket_mode);
    let side_pref = node
        .bracket_side_override
        .unwrap_or(config.default_bracket_side);
    let side = match side_pref {
        TupletBracketSide::Auto => node.dominant_stem_direction,
        TupletBracketSide::Above => StemDirection::Up,
        TupletBracketSide::Below => StemDirection::Down,
    };
    let label_text = node.ratio.display_label(number_style, node.normal_unit);

    let (visible, reason) = match mode {
        TupletBracketVisibilityMode::AlwaysShow => {
            (true, BracketDecisionReason::ExplicitAlwaysShow)
        }
        TupletBracketVisibilityMode::AlwaysHide => {
            (false, BracketDecisionReason::ExplicitAlwaysHide)
        }
        TupletBracketVisibilityMode::ShowOnNestedOrUnbeamed => {
            if node.depth > 0 {
                (true, BracketDecisionReason::ShownNestedLayer)
            } else if matches!(node.beam_coverage, BeamCoverage::FullBeam) {
                (false, BracketDecisionReason::OmittedFullBeamCoverage)
            } else if matches!(node.beam_coverage, BeamCoverage::IncludesRest) {
                (true, BracketDecisionReason::ShownContainsRest)
            } else if matches!(node.beam_coverage, BeamCoverage::Unbeamed) {
                (true, BracketDecisionReason::ShownUnbeamedOrLongNote)
            } else {
                (true, BracketDecisionReason::ShownPartialOrMixedBeam)
            }
        }
        TupletBracketVisibilityMode::ShowOnRatioDisplay => {
            if matches!(
                number_style,
                TupletNumberStyle::RatioColon | TupletNumberStyle::RatioWithNoteValue
            ) {
                (true, BracketDecisionReason::ShownExplicitRatio)
            } else if node.depth > 0 {
                (true, BracketDecisionReason::ShownNestedLayer)
            } else if matches!(node.beam_coverage, BeamCoverage::FullBeam) {
                (false, BracketDecisionReason::OmittedFullBeamCoverage)
            } else {
                (true, BracketDecisionReason::ShownPartialOrMixedBeam)
            }
        }
        TupletBracketVisibilityMode::Auto => {
            if matches!(number_style, TupletNumberStyle::Hidden) {
                (true, BracketDecisionReason::ShownHiddenNumberFallback)
            } else if node.depth > 0 {
                (true, BracketDecisionReason::ShownNestedLayer)
            } else {
                match node.beam_coverage {
                    BeamCoverage::FullBeam => {
                        (false, BracketDecisionReason::OmittedFullBeamCoverage)
                    }
                    BeamCoverage::IncludesRest => (true, BracketDecisionReason::ShownContainsRest),
                    BeamCoverage::Unbeamed => {
                        (true, BracketDecisionReason::ShownUnbeamedOrLongNote)
                    }
                    BeamCoverage::PartialBeam | BeamCoverage::MixedBeamGroups => {
                        (true, BracketDecisionReason::ShownPartialOrMixedBeam)
                    }
                }
            }
        }
    };

    TupletBracketDecision {
        group_id: node.group_id,
        depth: node.depth,
        visible,
        reason,
        side,
        number_style,
        label_text,
        beam_coverage: node.beam_coverage,
    }
}

fn collect_direct_stem_tips(node: &ValidatedTupletNode) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for child in &node.children {
        match child {
            ValidatedTupletChild::Event(ev) => {
                points.push((ev.anchor.x_center_sp, ev.anchor.stem_tip_y_sp));
            }
            ValidatedTupletChild::Nested(sub) => {
                let mid_x = (sub.start_x_sp + sub.end_x_sp) * 0.5;
                let tip_y = match sub.dominant_stem_direction {
                    StemDirection::Up => sub.max_top_extent_sp,
                    StemDirection::Down => sub.min_bottom_extent_sp,
                };
                points.push((mid_x, tip_y));
            }
        }
    }
    points
}

fn compute_bracket_slope(
    node: &ValidatedTupletNode,
    config: &TupletLayoutConfig,
) -> (f64, bool, bool) {
    let span = node.end_x_sp - node.start_x_sp;
    if span <= DEFAULT_EPSILON {
        return (0.0, false, false);
    }

    let (raw_slope, followed_beam) = if let Some(explicit) = node.explicit_beam_slope {
        (explicit, true)
    } else if config.follow_beam_slope
        && matches!(
            node.beam_coverage,
            BeamCoverage::FullBeam | BeamCoverage::PartialBeam
        )
    {
        let pts = collect_direct_stem_tips(node);
        if pts.len() >= 2 {
            let first = pts[0];
            let last = pts[pts.len() - 1];
            let dx = last.0 - first.0;
            if dx > DEFAULT_EPSILON {
                let is_flat = pts
                    .iter()
                    .all(|(_, y)| (*y - first.1).abs() <= DEFAULT_EPSILON);
                if is_flat {
                    (0.0, true)
                } else {
                    let slope = linear_regression_slope(&pts);
                    (slope, true)
                }
            } else {
                (0.0, false)
            }
        } else {
            (0.0, false)
        }
    } else {
        (0.0, false)
    };

    let clamped = raw_slope.clamp(-config.max_beam_slope, config.max_beam_slope);
    let was_clamped = (clamped - raw_slope).abs() > DEFAULT_EPSILON;
    (clamped, was_clamped, followed_beam)
}

fn linear_regression_slope(points: &[(f64, f64)]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let n = points.len() as f64;
    let sum_x: f64 = points.iter().map(|(x, _)| *x).sum();
    let sum_y: f64 = points.iter().map(|(_, y)| *y).sum();
    let mean_x = sum_x / n;
    let mean_y = sum_y / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (x, y) in points {
        let dx = *x - mean_x;
        let dy = *y - mean_y;
        num += dx * dy;
        den += dx * dx;
    }
    if den <= DEFAULT_EPSILON {
        0.0
    } else {
        num / den
    }
}

fn build_bracket_geometry(
    node: &ValidatedTupletNode,
    decision: &TupletBracketDecision,
    config: &TupletLayoutConfig,
    inner_bounds: &[RectSp],
) -> TupletBracketGeometry {
    let span = (node.end_x_sp - node.start_x_sp).max(0.0);
    let (slope, slope_clamped, followed_beam_slope) = compute_bracket_slope(node, config);
    let mid_x = (node.start_x_sp + node.end_x_sp) * 0.5;
    let half_span = span * 0.5;

    let mut stem_shift = 0.0;
    let mut flag_shift = 0.0;
    if config.enable_stem_avoidance && node.has_stem_event {
        stem_shift = config.stem_clearance_sp;
    }
    if config.enable_flag_avoidance && node.has_flagged_event {
        flag_shift = config.flag_extra_clearance_sp;
    }

    let base_anchor_y = match decision.side {
        StemDirection::Up => {
            node.max_top_extent_sp.max(config.staff_half_height_sp)
                + config.bracket_clearance_sp
                + stem_shift
                + flag_shift
        }
        StemDirection::Down => {
            node.min_bottom_extent_sp.min(-config.staff_half_height_sp)
                - config.bracket_clearance_sp
                - stem_shift
                - flag_shift
        }
    };

    let mut mid_y = base_anchor_y;
    let hook_dir = match decision.side {
        StemDirection::Up => -1.0,
        StemDirection::Down => 1.0,
    };

    let mut collision_nudges = 0_u32;
    let mut numeral_rect = compute_numeral_rect(mid_x, mid_y, &decision.label_text, config);
    let mut temp_bounds = compute_total_bounds(
        node.start_x_sp,
        node.end_x_sp,
        mid_y - slope * half_span,
        mid_y + slope * half_span,
        hook_dir * config.bracket_hook_length_sp,
        numeral_rect,
        config.bracket_thickness_sp,
    );

    if !inner_bounds.is_empty() {
        for _ in 0..MAX_COLLISION_ITERATIONS {
            let collides = inner_bounds
                .iter()
                .any(|rect| temp_bounds.overlaps(*rect, DEFAULT_EPSILON));
            if !collides {
                break;
            }
            let step = match decision.side {
                StemDirection::Up => config.nested_layer_step_sp,
                StemDirection::Down => -config.nested_layer_step_sp,
            };
            mid_y += step;
            collision_nudges += 1;
            numeral_rect = compute_numeral_rect(mid_x, mid_y, &decision.label_text, config);
            temp_bounds = compute_total_bounds(
                node.start_x_sp,
                node.end_x_sp,
                mid_y - slope * half_span,
                mid_y + slope * half_span,
                hook_dir * config.bracket_hook_length_sp,
                numeral_rect,
                config.bracket_thickness_sp,
            );
        }
    }

    let start_y = mid_y - slope * half_span;
    let end_y = mid_y + slope * half_span;

    let left_hook = SegmentSp::new(
        PointSp::new(node.start_x_sp, start_y),
        PointSp::new(
            node.start_x_sp,
            start_y + hook_dir * config.bracket_hook_length_sp,
        ),
    );
    let right_hook = SegmentSp::new(
        PointSp::new(node.end_x_sp, end_y),
        PointSp::new(
            node.end_x_sp,
            end_y + hook_dir * config.bracket_hook_length_sp,
        ),
    );

    let (left_segment, right_segment) = if let Some(nrect) = numeral_rect {
        let gap_left_x = nrect.min_x - config.numeral_gap_sp;
        let gap_right_x = nrect.max_x + config.numeral_gap_sp;
        let left_seg = if gap_left_x - node.start_x_sp >= config.min_arm_width_sp {
            let gy = mid_y + slope * (gap_left_x - mid_x);
            Some(SegmentSp::new(
                PointSp::new(node.start_x_sp, start_y),
                PointSp::new(gap_left_x, gy),
            ))
        } else {
            None
        };
        let right_seg = if node.end_x_sp - gap_right_x >= config.min_arm_width_sp {
            let gy = mid_y + slope * (gap_right_x - mid_x);
            Some(SegmentSp::new(
                PointSp::new(gap_right_x, gy),
                PointSp::new(node.end_x_sp, end_y),
            ))
        } else {
            None
        };
        (left_seg, right_seg)
    } else if span >= config.min_arm_width_sp {
        (
            Some(SegmentSp::new(
                PointSp::new(node.start_x_sp, start_y),
                PointSp::new(node.end_x_sp, end_y),
            )),
            None,
        )
    } else {
        (None, None)
    };

    TupletBracketGeometry {
        group_id: node.group_id,
        depth: node.depth,
        side: decision.side,
        start_x_sp: node.start_x_sp,
        end_x_sp: node.end_x_sp,
        start_y_sp: start_y,
        end_y_sp: end_y,
        slope,
        slope_clamped,
        followed_beam_slope,
        hook_length_sp: config.bracket_hook_length_sp,
        left_hook,
        right_hook,
        left_segment,
        right_segment,
        numeral_rect,
        combined_bounds: temp_bounds,
        collision_nudges,
        flag_avoidance_shift_sp: flag_shift,
        stem_avoidance_shift_sp: stem_shift,
    }
}

fn compute_numeral_rect(
    mid_x: f64,
    mid_y: f64,
    label: &str,
    config: &TupletLayoutConfig,
) -> Option<RectSp> {
    if label.is_empty() {
        return None;
    }
    let char_count = label.chars().count().max(1) as f64;
    let width = char_count * config.numeral_width_per_char_sp;
    let half_w = width * 0.5;
    let half_h = config.numeral_height_sp * 0.5;
    Some(RectSp::new(
        mid_x - half_w,
        mid_y - half_h,
        mid_x + half_w,
        mid_y + half_h,
    ))
}

fn compute_total_bounds(
    start_x: f64,
    end_x: f64,
    start_y: f64,
    end_y: f64,
    signed_hook: f64,
    numeral_rect: Option<RectSp>,
    thickness: f64,
) -> RectSp {
    let min_y = start_y
        .min(end_y)
        .min(start_y + signed_hook)
        .min(end_y + signed_hook);
    let max_y = start_y
        .max(end_y)
        .max(start_y + signed_hook)
        .max(end_y + signed_hook);
    let base = RectSp::new(start_x, min_y, end_x, max_y).expanded(thickness * 0.5);
    if let Some(nrect) = numeral_rect {
        base.union(nrect)
    } else {
        base
    }
}

pub fn plan_tuplet_layout(
    root: &TupletGroup,
    limits: &TupletValidationLimits,
    config: &TupletLayoutConfig,
) -> Result<TupletLayoutPlan, TupletSpecError> {
    config.validate()?;
    let validated = validate_tuplet_tree(root, limits)?;

    let mut decisions = BTreeMap::new();
    let mut brackets = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut max_depth_seen = 0_u8;

    let _ = layout_node_recursive(
        &validated,
        config,
        &mut decisions,
        &mut brackets,
        &mut diagnostics,
        &mut max_depth_seen,
    );

    let total_effective_duration = validated.effective_duration_sum;
    let total_events = validated.total_events;
    let fingerprint_fnv1a64 = compute_plan_fingerprint(&validated, &decisions, &brackets);

    Ok(TupletLayoutPlan {
        root: validated,
        decisions,
        brackets,
        diagnostics,
        total_effective_duration,
        max_depth_seen,
        total_events,
        fingerprint_fnv1a64,
    })
}

fn layout_node_recursive(
    node: &ValidatedTupletNode,
    config: &TupletLayoutConfig,
    decisions: &mut BTreeMap<u64, TupletBracketDecision>,
    brackets: &mut BTreeMap<u64, TupletBracketGeometry>,
    diagnostics: &mut Vec<TupletDiagnostic>,
    max_depth_seen: &mut u8,
) -> Vec<RectSp> {
    if node.depth > *max_depth_seen {
        *max_depth_seen = node.depth;
    }

    let mut child_bounds = Vec::new();
    for child in &node.children {
        if let ValidatedTupletChild::Nested(sub) = child {
            let sub_bounds = layout_node_recursive(
                sub,
                config,
                decisions,
                brackets,
                diagnostics,
                max_depth_seen,
            );
            child_bounds.extend(sub_bounds);
        }
    }

    if node.ratio.is_reducible() {
        diagnostics.push(TupletDiagnostic {
            severity: TupletDiagnosticSeverity::Info,
            code: "TUPLET_RATIO_REDUCIBLE",
            group_id: node.group_id,
            message: format!(
                "连音组 {} 的比例 {}:{} 可约分为 {}:{}",
                node.group_id,
                node.ratio.actual_notes,
                node.ratio.normal_notes,
                node.reduced_ratio.actual_notes,
                node.reduced_ratio.normal_notes
            ),
        });
    }

    let decision = resolve_bracket_visibility(node, config);
    if decision.visible {
        let geom = build_bracket_geometry(node, &decision, config, &child_bounds);
        if geom.slope_clamped {
            diagnostics.push(TupletDiagnostic {
                severity: TupletDiagnosticSeverity::Warning,
                code: "TUPLET_SLOPE_CLAMPED",
                group_id: node.group_id,
                message: format!(
                    "连音组 {} 括号斜率已钳位至允许范围 ±{:.2}",
                    node.group_id, config.max_beam_slope
                ),
            });
        }
        if geom.collision_nudges > 0 {
            diagnostics.push(TupletDiagnostic {
                severity: TupletDiagnosticSeverity::Info,
                code: "TUPLET_NESTED_NUDGED",
                group_id: node.group_id,
                message: format!(
                    "连音组 {} 为避让内层连音括号已外移 {} 步",
                    node.group_id, geom.collision_nudges
                ),
            });
        }
        let own_bounds = geom.combined_bounds;
        brackets.insert(node.group_id, geom);
        child_bounds.push(own_bounds);
    }

    decisions.insert(node.group_id, decision);
    child_bounds
}

pub fn verify_measure_tuplet_conservation(
    groups: &[TupletGroup],
    extra_non_tuplet_duration: Rational,
    expected_measure_duration: Rational,
    limits: &TupletValidationLimits,
) -> Result<MeasureConservationReport, TupletSpecError> {
    let mut group_durations = BTreeMap::new();
    let mut total = extra_non_tuplet_duration;

    for group in groups {
        let validated = validate_tuplet_tree(group, limits)?;
        let dur = validated.effective_duration_sum;
        total = total
            .checked_add(dur)
            .map_err(|_| TupletSpecError::MeasureDurationOverflow)?;
        group_durations.insert(group.group_id, dur);
    }

    let is_exact_match = total == expected_measure_duration;
    let residual_ratio = if expected_measure_duration.is_zero() {
        Rational::zero()
    } else {
        total.checked_div(expected_measure_duration)?
    };

    Ok(MeasureConservationReport {
        group_count: groups.len(),
        total_effective_duration: total,
        expected_measure_duration,
        is_exact_match,
        residual_ratio,
        group_durations,
    })
}

fn fnv_update_bytes(state: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *state ^= u64::from(*b);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv_update_u64(state: &mut u64, value: u64) {
    fnv_update_bytes(state, &value.to_le_bytes());
}

fn fnv_update_u128(state: &mut u64, value: u128) {
    fnv_update_bytes(state, &value.to_le_bytes());
}

fn fnv_update_f64_quantized(state: &mut u64, value: f64) {
    let q = (value * 10_000.0).round() as i64;
    fnv_update_bytes(state, &q.to_le_bytes());
}

fn compute_plan_fingerprint(
    root: &ValidatedTupletNode,
    decisions: &BTreeMap<u64, TupletBracketDecision>,
    brackets: &BTreeMap<u64, TupletBracketGeometry>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv_update_u64(&mut hash, root.group_id);
    fnv_update_u128(&mut hash, root.effective_duration_sum.numerator());
    fnv_update_u128(&mut hash, root.effective_duration_sum.denominator());
    fnv_update_u64(&mut hash, root.total_events as u64);

    for (gid, decision) in decisions {
        fnv_update_u64(&mut hash, *gid);
        fnv_update_bytes(&mut hash, &[u8::from(decision.visible), decision.depth]);
        fnv_update_bytes(&mut hash, decision.label_text.as_bytes());
    }

    for (gid, geom) in brackets {
        fnv_update_u64(&mut hash, *gid);
        fnv_update_f64_quantized(&mut hash, geom.start_x_sp);
        fnv_update_f64_quantized(&mut hash, geom.end_x_sp);
        fnv_update_f64_quantized(&mut hash, geom.start_y_sp);
        fnv_update_f64_quantized(&mut hash, geom.end_y_sp);
        fnv_update_f64_quantized(&mut hash, geom.slope);
        fnv_update_u64(&mut hash, u64::from(geom.collision_nudges));
    }

    hash
}

#[cfg(test)]
mod tests;
