use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletSpecError {
    ZeroDenominator,
    ArithmeticOverflow,
    InvalidMaxDepth {
        max_depth: usize,
    },
    InvalidMaxRatio {
        max_ratio: u32,
    },
    InvalidRatio {
        actual: u32,
        normal: u32,
    },
    DegenerateRatio {
        actual: u32,
        normal: u32,
    },
    RatioOutOfBounds {
        actual: u32,
        normal: u32,
        limit: u32,
    },
    ZeroBaseDuration,
    InvalidBaseNoteValue {
        denominator: u32,
    },
    EmptyTupletGroup {
        group_id: u64,
    },
    DuplicateGroupId {
        group_id: u64,
    },
    DuplicateItemId {
        item_id: u64,
    },
    NestingDepthExceeded {
        depth: usize,
        max_depth: usize,
    },
    DurationConservationMismatch {
        group_id: u64,
        expected_num: u128,
        expected_den: u128,
        actual_num: u128,
        actual_den: u128,
    },
    InvalidPpq {
        ppq: u64,
    },
    UnalignedTickConversion {
        num: u128,
        den: u128,
        ppq: u64,
    },
}

impl fmt::Display for TupletSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "有理数分母不能为零"),
            Self::ArithmeticOverflow => write!(f, "有理数或时钟刻度计算发生溢出"),
            Self::InvalidMaxDepth { max_depth } => {
                write!(f, "最大嵌套深度配置非法：当前值为 {max_depth}，必须大于零")
            }
            Self::InvalidMaxRatio { max_ratio } => {
                write!(f, "最大连音比例上限非法：当前值为 {max_ratio}，必须大于 1")
            }
            Self::InvalidRatio { actual, normal } => {
                write!(
                    f,
                    "连音比例非法：实际音符数 {actual} 与常规音符数 {normal} 均须大于零"
                )
            }
            Self::DegenerateRatio { actual, normal } => {
                write!(
                    f,
                    "连音比例退化：实际音符数 {actual} 与常规音符数 {normal} 相同"
                )
            }
            Self::RatioOutOfBounds {
                actual,
                normal,
                limit,
            } => {
                write!(f, "连音比例越界：{actual}:{normal} 超过允许上限 {limit}")
            }
            Self::ZeroBaseDuration => write!(f, "连音基准时值必须大于零"),
            Self::InvalidBaseNoteValue { denominator } => {
                write!(
                    f,
                    "基准音符时值分母 {denominator} 非法，必须为大于零的 2 的幂次"
                )
            }
            Self::EmptyTupletGroup { group_id } => {
                write!(f, "连音组 {group_id} 不能为空")
            }
            Self::DuplicateGroupId { group_id } => {
                write!(f, "存在重复的连音组标识 {group_id}")
            }
            Self::DuplicateItemId { item_id } => {
                write!(f, "存在重复的乐谱元素标识 {item_id}")
            }
            Self::NestingDepthExceeded { depth, max_depth } => {
                write!(f, "连音嵌套深度 {depth} 超过允许上限 {max_depth}")
            }
            Self::DurationConservationMismatch {
                group_id,
                expected_num,
                expected_den,
                actual_num,
                actual_den,
            } => {
                write!(
                    f,
                    "连音组 {group_id} 时值不守恒：期望 {expected_num}/{expected_den}，实际 {actual_num}/{actual_den}"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "时钟分辨率 PPQ={ppq} 非法，必须大于零")
            }
            Self::UnalignedTickConversion { num, den, ppq } => {
                write!(f, "有理数时值 {num}/{den} 无法精确对齐到分辨率 PPQ={ppq}")
            }
        }
    }
}

impl Error for TupletSpecError {}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalTime {
    num: u128,
    den: u128,
}

impl RationalTime {
    pub fn new(num: u128, den: u128) -> Result<Self, TupletSpecError> {
        if den == 0 {
            return Err(TupletSpecError::ZeroDenominator);
        }
        if num == 0 {
            return Ok(Self { num: 0, den: 1 });
        }
        let divisor = gcd_u128(num, den);
        Ok(Self {
            num: num / divisor,
            den: den / divisor,
        })
    }

    pub fn zero() -> Self {
        Self { num: 0, den: 1 }
    }

    pub fn one() -> Self {
        Self { num: 1, den: 1 }
    }

    pub fn numerator(self) -> u128 {
        self.num
    }

    pub fn denominator(self) -> u128 {
        self.den
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    pub fn from_note_value(multiplier: u64, denominator: u32) -> Result<Self, TupletSpecError> {
        if denominator == 0 || !denominator.is_power_of_two() {
            return Err(TupletSpecError::InvalidBaseNoteValue { denominator });
        }
        Self::new(u128::from(multiplier), u128::from(denominator))
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let divisor = gcd_u128(self.den, rhs.den);
        let lhs_factor = rhs.den / divisor;
        let rhs_factor = self.den / divisor;
        let lhs_term = self
            .num
            .checked_mul(lhs_factor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let rhs_term = rhs
            .num
            .checked_mul(rhs_factor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let num = lhs_term
            .checked_add(rhs_term)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let den = self
            .den
            .checked_mul(lhs_factor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TupletSpecError> {
        let divisor = gcd_u128(self.den, rhs.den);
        let lhs_factor = rhs.den / divisor;
        let rhs_factor = self.den / divisor;
        let lhs_term = self
            .num
            .checked_mul(lhs_factor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let rhs_term = rhs
            .num
            .checked_mul(rhs_factor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let num = lhs_term
            .checked_sub(rhs_term)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let den = self
            .den
            .checked_mul(lhs_factor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, TupletSpecError> {
        if self.num == 0 || rhs.num == 0 {
            return Ok(Self::zero());
        }
        let d1 = gcd_u128(self.num, rhs.den);
        let d2 = gcd_u128(rhs.num, self.den);
        let num = (self.num / d1)
            .checked_mul(rhs.num / d2)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let den = (self.den / d2)
            .checked_mul(rhs.den / d1)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, TupletSpecError> {
        if rhs.num == 0 {
            return Err(TupletSpecError::ZeroDenominator);
        }
        self.checked_mul(Self {
            num: rhs.den,
            den: rhs.num,
        })
    }

    pub fn abs_diff(self, rhs: Self) -> Result<Self, TupletSpecError> {
        if self >= rhs {
            self.checked_sub(rhs)
        } else {
            rhs.checked_sub(self)
        }
    }

    pub fn to_ticks_exact(self, ppq: u64) -> Result<u128, TupletSpecError> {
        if ppq == 0 {
            return Err(TupletSpecError::InvalidPpq { ppq });
        }
        let ticks_per_whole = u128::from(ppq)
            .checked_mul(4)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let divisor = gcd_u128(ticks_per_whole, self.den);
        let reduced_den = self.den / divisor;
        let reduced_tpw = ticks_per_whole / divisor;
        if self.num % reduced_den != 0 {
            return Err(TupletSpecError::UnalignedTickConversion {
                num: self.num,
                den: self.den,
                ppq,
            });
        }
        (self.num / reduced_den)
            .checked_mul(reduced_tpw)
            .ok_or(TupletSpecError::ArithmeticOverflow)
    }

    pub fn to_ticks_rounded(self, ppq: u64) -> Result<(u128, RationalTime), TupletSpecError> {
        if ppq == 0 {
            return Err(TupletSpecError::InvalidPpq { ppq });
        }
        let ticks_per_whole = u128::from(ppq)
            .checked_mul(4)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let divisor = gcd_u128(ticks_per_whole, self.den);
        let scaled_num = self
            .num
            .checked_mul(ticks_per_whole / divisor)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        let scaled_den = self.den / divisor;
        let quotient = scaled_num / scaled_den;
        let rem = scaled_num % scaled_den;
        let half_up = rem
            .checked_mul(2)
            .map(|double_rem| double_rem >= scaled_den)
            .unwrap_or_else(|| rem >= scaled_den - rem);
        let rounded_ticks = if half_up {
            quotient
                .checked_add(1)
                .ok_or(TupletSpecError::ArithmeticOverflow)?
        } else {
            quotient
        };
        let exact_tick_time = RationalTime::new(rounded_ticks, ticks_per_whole)?;
        let residual = self.abs_diff(exact_tick_time)?;
        Ok((rounded_ticks, residual))
    }
}

impl Ord for RationalTime {
    fn cmp(&self, other: &Self) -> Ordering {
        let mut a_num = self.num;
        let mut a_den = self.den;
        let mut b_num = other.num;
        let mut b_den = other.den;
        loop {
            let a_q = a_num / a_den;
            let b_q = b_num / b_den;
            if a_q != b_q {
                return a_q.cmp(&b_q);
            }
            let a_r = a_num % a_den;
            let b_r = b_num % b_den;
            if a_r == 0 && b_r == 0 {
                return Ordering::Equal;
            }
            if a_r == 0 {
                return Ordering::Less;
            }
            if b_r == 0 {
                return Ordering::Greater;
            }
            let next_a_num = b_den;
            let next_a_den = b_r;
            let next_b_num = a_den;
            let next_b_den = a_r;
            a_num = next_a_num;
            a_den = next_a_den;
            b_num = next_b_num;
            b_den = next_b_den;
        }
    }
}

impl PartialOrd for RationalTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for RationalTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TupletRatio {
    pub actual_notes: u32,
    pub normal_notes: u32,
}

impl TupletRatio {
    pub fn new(actual_notes: u32, normal_notes: u32) -> Result<Self, TupletSpecError> {
        if actual_notes == 0 || normal_notes == 0 {
            return Err(TupletSpecError::InvalidRatio {
                actual: actual_notes,
                normal: normal_notes,
            });
        }
        if actual_notes == normal_notes {
            return Err(TupletSpecError::DegenerateRatio {
                actual: actual_notes,
                normal: normal_notes,
            });
        }
        Ok(Self {
            actual_notes,
            normal_notes,
        })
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

    pub fn duplet() -> Self {
        Self {
            actual_notes: 2,
            normal_notes: 3,
        }
    }

    pub fn reduced(self) -> Self {
        let divisor = gcd_u32(self.actual_notes, self.normal_notes);
        if divisor == 0 {
            return self;
        }
        Self {
            actual_notes: self.actual_notes / divisor,
            normal_notes: self.normal_notes / divisor,
        }
    }

    pub fn is_complex(self) -> bool {
        let r = self.reduced();
        !(matches!(
            (r.actual_notes, r.normal_notes),
            (3, 2) | (2, 3) | (5, 4) | (7, 4) | (4, 3)
        ))
    }

    pub fn time_scale(self) -> Result<RationalTime, TupletSpecError> {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return Err(TupletSpecError::InvalidRatio {
                actual: self.actual_notes,
                normal: self.normal_notes,
            });
        }
        RationalTime::new(u128::from(self.normal_notes), u128::from(self.actual_notes))
    }

    pub fn written_to_sounding(
        self,
        written: RationalTime,
    ) -> Result<RationalTime, TupletSpecError> {
        let scale = self.time_scale()?;
        written.checked_mul(scale)
    }

    pub fn sounding_to_written(
        self,
        sounding: RationalTime,
    ) -> Result<RationalTime, TupletSpecError> {
        let scale = self.time_scale()?;
        sounding.checked_div(scale)
    }

    pub fn validate_against(self, policy: &BracketOmissionPolicy) -> Result<(), TupletSpecError> {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return Err(TupletSpecError::InvalidRatio {
                actual: self.actual_notes,
                normal: self.normal_notes,
            });
        }
        if self.actual_notes == self.normal_notes {
            return Err(TupletSpecError::DegenerateRatio {
                actual: self.actual_notes,
                normal: self.normal_notes,
            });
        }
        if self.actual_notes > policy.max_ratio_value || self.normal_notes > policy.max_ratio_value
        {
            return Err(TupletSpecError::RatioOutOfBounds {
                actual: self.actual_notes,
                normal: self.normal_notes,
                limit: policy.max_ratio_value,
            });
        }
        Ok(())
    }

    pub fn format_label(self, mode: TupletNumberDisplay) -> String {
        match mode {
            TupletNumberDisplay::ActualOnly => format!("{}", self.actual_notes),
            TupletNumberDisplay::Ratio => format!("{}:{}", self.actual_notes, self.normal_notes),
            TupletNumberDisplay::None => String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletNumberDisplay {
    ActualOnly,
    Ratio,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TupletBracketMode {
    Auto,
    ForceShow,
    ForceHide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BracketDecisionReason {
    ForcedVisible,
    ForcedHidden,
    OmittedFullBeamMatch,
    OmittedRepeatedPattern,
    ShownUnbeamed,
    ShownPartialBeam,
    ShownBoundaryRest,
    ShownCrossBarline,
    ShownNestedLevel,
    ShownComplexRatio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketDecision {
    pub show_bracket: bool,
    pub number_display: TupletNumberDisplay,
    pub reason: BracketDecisionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketOmissionPolicy {
    pub omit_when_fully_beamed: bool,
    pub omit_nested_when_beamed: bool,
    pub show_for_boundary_rest: bool,
    pub show_for_cross_barline: bool,
    pub show_for_complex_ratio: bool,
    pub omit_after_consecutive_repeats: Option<u32>,
    pub max_nesting_depth: usize,
    pub max_ratio_value: u32,
}

impl Default for BracketOmissionPolicy {
    fn default() -> Self {
        Self {
            omit_when_fully_beamed: true,
            omit_nested_when_beamed: false,
            show_for_boundary_rest: true,
            show_for_cross_barline: true,
            show_for_complex_ratio: true,
            omit_after_consecutive_repeats: None,
            max_nesting_depth: 4,
            max_ratio_value: 64,
        }
    }
}

impl BracketOmissionPolicy {
    pub fn validate(&self) -> Result<(), TupletSpecError> {
        if self.max_nesting_depth == 0 {
            return Err(TupletSpecError::InvalidMaxDepth {
                max_depth: self.max_nesting_depth,
            });
        }
        if self.max_ratio_value <= 1 {
            return Err(TupletSpecError::InvalidMaxRatio {
                max_ratio: self.max_ratio_value,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketContext {
    pub mode: TupletBracketMode,
    pub ratio: TupletRatio,
    pub nesting_depth: usize,
    pub all_children_beamed: bool,
    pub has_unbeamed_child: bool,
    pub has_boundary_rest: bool,
    pub crosses_barline: bool,
    pub consecutive_same_pattern: u32,
}

pub fn decide_bracket(
    policy: &BracketOmissionPolicy,
    ctx: &BracketContext,
) -> Result<BracketDecision, TupletSpecError> {
    policy.validate()?;
    ctx.ratio.validate_against(policy)?;
    if ctx.nesting_depth > policy.max_nesting_depth {
        return Err(TupletSpecError::NestingDepthExceeded {
            depth: ctx.nesting_depth,
            max_depth: policy.max_nesting_depth,
        });
    }

    let number_display = if ctx.ratio.is_complex() {
        TupletNumberDisplay::Ratio
    } else if ctx.ratio == TupletRatio::quintuplet() || ctx.ratio == TupletRatio::septuplet() {
        TupletNumberDisplay::Ratio
    } else {
        TupletNumberDisplay::ActualOnly
    };

    match ctx.mode {
        TupletBracketMode::ForceShow => {
            return Ok(BracketDecision {
                show_bracket: true,
                number_display,
                reason: BracketDecisionReason::ForcedVisible,
            });
        }
        TupletBracketMode::ForceHide => {
            return Ok(BracketDecision {
                show_bracket: false,
                number_display,
                reason: BracketDecisionReason::ForcedHidden,
            });
        }
        TupletBracketMode::Auto => {}
    }

    if ctx.crosses_barline && policy.show_for_cross_barline {
        return Ok(BracketDecision {
            show_bracket: true,
            number_display,
            reason: BracketDecisionReason::ShownCrossBarline,
        });
    }

    if ctx.has_boundary_rest && policy.show_for_boundary_rest {
        return Ok(BracketDecision {
            show_bracket: true,
            number_display,
            reason: BracketDecisionReason::ShownBoundaryRest,
        });
    }

    if ctx.nesting_depth > 1 && !policy.omit_nested_when_beamed {
        return Ok(BracketDecision {
            show_bracket: true,
            number_display,
            reason: BracketDecisionReason::ShownNestedLevel,
        });
    }

    if let Some(threshold) = policy.omit_after_consecutive_repeats {
        if ctx.consecutive_same_pattern >= threshold && threshold > 0 {
            return Ok(BracketDecision {
                show_bracket: false,
                number_display: TupletNumberDisplay::None,
                reason: BracketDecisionReason::OmittedRepeatedPattern,
            });
        }
    }

    if ctx.ratio.is_complex() && policy.show_for_complex_ratio {
        return Ok(BracketDecision {
            show_bracket: true,
            number_display,
            reason: BracketDecisionReason::ShownComplexRatio,
        });
    }

    if ctx.all_children_beamed && !ctx.has_unbeamed_child && policy.omit_when_fully_beamed {
        return Ok(BracketDecision {
            show_bracket: false,
            number_display,
            reason: BracketDecisionReason::OmittedFullBeamMatch,
        });
    }

    if ctx.all_children_beamed && ctx.has_unbeamed_child {
        return Ok(BracketDecision {
            show_bracket: true,
            number_display,
            reason: BracketDecisionReason::ShownPartialBeam,
        });
    }

    Ok(BracketDecision {
        show_bracket: true,
        number_display,
        reason: BracketDecisionReason::ShownUnbeamed,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletNode {
    Item {
        item_id: u64,
        written_duration: RationalTime,
        is_rest: bool,
        beamed_with_group: bool,
    },
    Group(TupletGroup),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletGroup {
    pub group_id: u64,
    pub ratio: TupletRatio,
    pub unit_duration: RationalTime,
    pub bracket_mode: TupletBracketMode,
    pub crosses_barline: bool,
    pub consecutive_same_pattern: u32,
    pub children: Vec<TupletNode>,
}

impl TupletGroup {
    pub fn expected_written_duration(&self) -> Result<RationalTime, TupletSpecError> {
        if self.unit_duration.is_zero() {
            return Err(TupletSpecError::ZeroBaseDuration);
        }
        let factor = RationalTime::new(u128::from(self.ratio.actual_notes), 1)?;
        self.unit_duration.checked_mul(factor)
    }

    pub fn expected_sounding_duration(&self) -> Result<RationalTime, TupletSpecError> {
        if self.unit_duration.is_zero() {
            return Err(TupletSpecError::ZeroBaseDuration);
        }
        let factor = RationalTime::new(u128::from(self.ratio.normal_notes), 1)?;
        self.unit_duration.checked_mul(factor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLeaf {
    pub item_id: u64,
    pub is_rest: bool,
    pub nesting_depth: usize,
    pub cumulative_scale: RationalTime,
    pub written_duration: RationalTime,
    pub sounding_start: RationalTime,
    pub sounding_duration: RationalTime,
    pub sounding_end: RationalTime,
    pub enclosing_group_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedGroup {
    pub group_id: u64,
    pub ratio: TupletRatio,
    pub nesting_depth: usize,
    pub expected_written_sum: RationalTime,
    pub actual_written_sum: RationalTime,
    pub sounding_start: RationalTime,
    pub sounding_duration: RationalTime,
    pub sounding_end: RationalTime,
    pub bracket_decision: BracketDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletResolutionReport {
    pub leaves: Vec<ResolvedLeaf>,
    pub groups: BTreeMap<u64, ResolvedGroup>,
    pub depth_histogram: BTreeMap<usize, usize>,
    pub omitted_bracket_groups: BTreeSet<u64>,
    pub total_sounding_duration: RationalTime,
    pub conservation_verified: bool,
}

struct ResolveState {
    seen_groups: BTreeSet<u64>,
    seen_items: BTreeSet<u64>,
    leaves: Vec<ResolvedLeaf>,
    groups: BTreeMap<u64, ResolvedGroup>,
    depth_histogram: BTreeMap<usize, usize>,
    omitted_bracket_groups: BTreeSet<u64>,
}

fn resolve_group_recursive(
    group: &TupletGroup,
    depth: usize,
    parent_scale: RationalTime,
    start_offset: RationalTime,
    ancestors: &mut Vec<u64>,
    policy: &BracketOmissionPolicy,
    state: &mut ResolveState,
) -> Result<(RationalTime, RationalTime), TupletSpecError> {
    if depth > policy.max_nesting_depth {
        return Err(TupletSpecError::NestingDepthExceeded {
            depth,
            max_depth: policy.max_nesting_depth,
        });
    }
    if !state.seen_groups.insert(group.group_id) {
        return Err(TupletSpecError::DuplicateGroupId {
            group_id: group.group_id,
        });
    }
    group.ratio.validate_against(policy)?;
    if group.children.is_empty() {
        return Err(TupletSpecError::EmptyTupletGroup {
            group_id: group.group_id,
        });
    }
    let expected_written = group.expected_written_duration()?;
    let group_scale = group.ratio.time_scale()?;
    let cumulative_scale = parent_scale.checked_mul(group_scale)?;

    let mut local_written_sum = RationalTime::zero();
    let mut cursor = start_offset;
    let mut all_beamed = true;
    let mut has_unbeamed = false;
    let first_is_rest = matches!(
        group.children.first(),
        Some(TupletNode::Item { is_rest: true, .. })
    );
    let last_is_rest = matches!(
        group.children.last(),
        Some(TupletNode::Item { is_rest: true, .. })
    );
    let has_boundary_rest = first_is_rest || last_is_rest;

    ancestors.push(group.group_id);
    for child in &group.children {
        match child {
            TupletNode::Item {
                item_id,
                written_duration,
                is_rest,
                beamed_with_group,
            } => {
                if written_duration.is_zero() {
                    return Err(TupletSpecError::ZeroBaseDuration);
                }
                if !state.seen_items.insert(*item_id) {
                    return Err(TupletSpecError::DuplicateItemId { item_id: *item_id });
                }
                if !*is_rest {
                    if *beamed_with_group {
                        all_beamed = all_beamed && true;
                    } else {
                        all_beamed = false;
                        has_unbeamed = true;
                    }
                } else {
                    all_beamed = false;
                    has_unbeamed = true;
                }
                local_written_sum = local_written_sum.checked_add(*written_duration)?;
                let sounding_duration = written_duration.checked_mul(cumulative_scale)?;
                let sounding_end = cursor.checked_add(sounding_duration)?;
                state.leaves.push(ResolvedLeaf {
                    item_id: *item_id,
                    is_rest: *is_rest,
                    nesting_depth: depth,
                    cumulative_scale,
                    written_duration: *written_duration,
                    sounding_start: cursor,
                    sounding_duration,
                    sounding_end,
                    enclosing_group_ids: ancestors.clone(),
                });
                cursor = sounding_end;
            }
            TupletNode::Group(nested) => {
                all_beamed = false;
                has_unbeamed = true;
                let (nested_local_sounding, nested_global_sounding) = resolve_group_recursive(
                    nested,
                    depth + 1,
                    cumulative_scale,
                    cursor,
                    ancestors,
                    policy,
                    state,
                )?;
                local_written_sum = local_written_sum.checked_add(nested_local_sounding)?;
                cursor = cursor.checked_add(nested_global_sounding)?;
            }
        }
    }
    ancestors.pop();

    if local_written_sum != expected_written {
        return Err(TupletSpecError::DurationConservationMismatch {
            group_id: group.group_id,
            expected_num: expected_written.numerator(),
            expected_den: expected_written.denominator(),
            actual_num: local_written_sum.numerator(),
            actual_den: local_written_sum.denominator(),
        });
    }

    let local_sounding_in_parent = group.ratio.written_to_sounding(local_written_sum)?;
    let global_sounding = local_written_sum.checked_mul(cumulative_scale)?;
    let expected_end = start_offset.checked_add(global_sounding)?;
    if cursor != expected_end {
        return Err(TupletSpecError::DurationConservationMismatch {
            group_id: group.group_id,
            expected_num: expected_end.numerator(),
            expected_den: expected_end.denominator(),
            actual_num: cursor.numerator(),
            actual_den: cursor.denominator(),
        });
    }

    let decision = decide_bracket(
        policy,
        &BracketContext {
            mode: group.bracket_mode,
            ratio: group.ratio,
            nesting_depth: depth,
            all_children_beamed: all_beamed,
            has_unbeamed_child: has_unbeamed,
            has_boundary_rest,
            crosses_barline: group.crosses_barline,
            consecutive_same_pattern: group.consecutive_same_pattern,
        },
    )?;

    if !decision.show_bracket {
        state.omitted_bracket_groups.insert(group.group_id);
    }

    let count = state.depth_histogram.entry(depth).or_insert(0);
    *count += 1;

    state.groups.insert(
        group.group_id,
        ResolvedGroup {
            group_id: group.group_id,
            ratio: group.ratio,
            nesting_depth: depth,
            expected_written_sum: expected_written,
            actual_written_sum: local_written_sum,
            sounding_start: start_offset,
            sounding_duration: global_sounding,
            sounding_end: expected_end,
            bracket_decision: decision,
        },
    );

    Ok((local_sounding_in_parent, global_sounding))
}

pub fn validate_and_resolve_tuplet_tree(
    root: &TupletGroup,
    start_offset: RationalTime,
    policy: &BracketOmissionPolicy,
) -> Result<TupletResolutionReport, TupletSpecError> {
    policy.validate()?;
    let mut state = ResolveState {
        seen_groups: BTreeSet::new(),
        seen_items: BTreeSet::new(),
        leaves: Vec::new(),
        groups: BTreeMap::new(),
        depth_histogram: BTreeMap::new(),
        omitted_bracket_groups: BTreeSet::new(),
    };
    let mut ancestors = Vec::new();
    let (_, total_global_sounding) = resolve_group_recursive(
        root,
        1,
        RationalTime::one(),
        start_offset,
        &mut ancestors,
        policy,
        &mut state,
    )?;

    let mut leaf_sum = RationalTime::zero();
    for leaf in &state.leaves {
        leaf_sum = leaf_sum.checked_add(leaf.sounding_duration)?;
    }
    let conservation_verified = leaf_sum == total_global_sounding;
    if !conservation_verified {
        return Err(TupletSpecError::DurationConservationMismatch {
            group_id: root.group_id,
            expected_num: total_global_sounding.numerator(),
            expected_den: total_global_sounding.denominator(),
            actual_num: leaf_sum.numerator(),
            actual_den: leaf_sum.denominator(),
        });
    }

    Ok(TupletResolutionReport {
        leaves: state.leaves,
        groups: state.groups,
        depth_histogram: state.depth_histogram,
        omitted_bracket_groups: state.omitted_bracket_groups,
        total_sounding_duration: total_global_sounding,
        conservation_verified,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeafTickSpan {
    pub item_id: u64,
    pub start_tick: u128,
    pub duration_ticks: u128,
    pub end_tick: u128,
    pub rounding_residual: RationalTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickTimelineReport {
    pub ppq: u64,
    pub spans: Vec<LeafTickSpan>,
    pub exact_total_ticks: u128,
    pub quantized_total_ticks: u128,
    pub max_residual: RationalTime,
}

pub fn resolve_tick_timeline(
    report: &TupletResolutionReport,
    ppq: u64,
) -> Result<TickTimelineReport, TupletSpecError> {
    if ppq == 0 {
        return Err(TupletSpecError::InvalidPpq { ppq });
    }
    let start_offset = report
        .leaves
        .first()
        .map(|l| l.sounding_start)
        .unwrap_or_else(RationalTime::zero);
    let end_offset = start_offset.checked_add(report.total_sounding_duration)?;
    let (start_base_tick, _) = start_offset.to_ticks_rounded(ppq)?;
    let (end_base_tick, _) = end_offset.to_ticks_rounded(ppq)?;
    let exact_total_ticks = end_base_tick
        .checked_sub(start_base_tick)
        .ok_or(TupletSpecError::ArithmeticOverflow)?;

    let mut spans = Vec::with_capacity(report.leaves.len());
    let mut prev_end_tick = start_base_tick;
    let mut max_residual = RationalTime::zero();

    for leaf in &report.leaves {
        let (target_end_tick, residual) = leaf.sounding_end.to_ticks_rounded(ppq)?;
        if residual > max_residual {
            max_residual = residual;
        }
        let duration_ticks = target_end_tick
            .checked_sub(prev_end_tick)
            .ok_or(TupletSpecError::ArithmeticOverflow)?;
        spans.push(LeafTickSpan {
            item_id: leaf.item_id,
            start_tick: prev_end_tick,
            duration_ticks,
            end_tick: target_end_tick,
            rounding_residual: residual,
        });
        prev_end_tick = target_end_tick;
    }

    let quantized_total_ticks = prev_end_tick
        .checked_sub(start_base_tick)
        .ok_or(TupletSpecError::ArithmeticOverflow)?;

    Ok(TickTimelineReport {
        ppq,
        spans,
        exact_total_ticks,
        quantized_total_ticks,
        max_residual,
    })
}

#[cfg(test)]
mod tests;
