use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_RATIO_VALUE: u64 = 256;
const MAX_VOICES: usize = 16;
const MAX_SUBDIV_DEPTH: usize = 4;
const MAX_STEPS_PER_SPAN: u64 = 4096;
const MAX_BARS: u64 = 256;
const MAX_PPQ: u64 = 9600;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn max_ratio_value() -> u64 {
    MAX_RATIO_VALUE
}

pub fn max_voices() -> usize {
    MAX_VOICES
}

pub fn max_subdiv_depth() -> usize {
    MAX_SUBDIV_DEPTH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridSubdivError {
    InvalidPpq { ppq: u64 },
    InvalidRatio { numerator: u64, denominator: u64 },
    RatioOutOfRange { value: u64, limit: u64 },
    ZeroSpanTicks,
    EmptyVoiceSet,
    TooManyVoices { count: usize, limit: usize },
    DuplicateVoiceId { voice_id: String },
    VoiceIdEmpty,
    SubdivDepthExceeded { depth: usize, limit: usize },
    TooManySteps { steps: u64, limit: u64 },
    TooManyBars { bars: u64, limit: u64 },
    InvalidStrengthPermille { permille: u16 },
    InvalidCompensationTolerance { max_error_ticks: u64 },
    ArithmeticOverflow { context: String },
    SpanClosureMismatch { expected: u64, actual: u64 },
    DecodeError { line: usize, reason: String },
    MissingField { field: String },
}

impl fmt::Display for GridSubdivError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的 PPQ 基准值：{}（允许范围 1..={}）", ppq, MAX_PPQ)
            }
            Self::InvalidRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的复节奏比例：{}:{}（分子与分母均须大于 0）",
                    numerator, denominator
                )
            }
            Self::RatioOutOfRange { value, limit } => {
                write!(f, "复节奏比例数值超出上限：{}（最大允许 {}）", value, limit)
            }
            Self::ZeroSpanTicks => write!(f, "时间跨度 Tick 必须大于 0"),
            Self::EmptyVoiceSet => write!(f, "复节奏声部集合不能为空"),
            Self::TooManyVoices { count, limit } => {
                write!(f, "声部数量超出上限：{}（最大允许 {}）", count, limit)
            }
            Self::DuplicateVoiceId { voice_id } => {
                write!(f, "存在重复的声部标识：{}", voice_id)
            }
            Self::VoiceIdEmpty => write!(f, "声部标识不能为空"),
            Self::SubdivDepthExceeded { depth, limit } => {
                write!(
                    f,
                    "连音嵌套细分深度超出上限：{}（最大允许 {}）",
                    depth, limit
                )
            }
            Self::TooManySteps { steps, limit } => {
                write!(f, "单跨度细分步数超出上限：{}（最大允许 {}）", steps, limit)
            }
            Self::TooManyBars { bars, limit } => {
                write!(f, "生成小节数超出上限：{}（最大允许 {}）", bars, limit)
            }
            Self::InvalidStrengthPermille { permille } => {
                write!(
                    f,
                    "量化吸附强度越界：{}（允许范围 0..=1000 千分比）",
                    permille
                )
            }
            Self::InvalidCompensationTolerance { max_error_ticks } => {
                write!(f, "误差容差配置无效：{}", max_error_ticks)
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数有理数运算溢出：{}", context)
            }
            Self::SpanClosureMismatch { expected, actual } => {
                write!(
                    f,
                    "跨度闭合校验失败：期望 {} tick，实际累计 {} tick",
                    expected, actual
                )
            }
            Self::DecodeError { line, reason } => {
                write!(f, "规范文本解码失败（第 {} 行）：{}", line, reason)
            }
            Self::MissingField { field } => {
                write!(f, "规范文本缺少必填字段：{}", field)
            }
        }
    }
}

impl Error for GridSubdivError {}

pub fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_u128(a: u128, b: u128) -> Option<u128> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    let g = gcd_u128(a, b);
    (a / g).checked_mul(b)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RationalTick {
    pub num: u128,
    pub den: u128,
}

impl RationalTick {
    pub fn new(num: u128, den: u128) -> Result<Self, GridSubdivError> {
        if den == 0 {
            return Err(GridSubdivError::InvalidRatio {
                numerator: u64::try_from(num).unwrap_or(u64::MAX),
                denominator: 0,
            });
        }
        if num == 0 {
            return Ok(Self { num: 0, den: 1 });
        }
        let g = gcd_u128(num, den);
        Ok(Self {
            num: num / g,
            den: den / g,
        })
    }

    pub fn from_integer(val: u64) -> Self {
        Self {
            num: u128::from(val),
            den: 1,
        }
    }

    pub fn floor_u64(self) -> Result<u64, GridSubdivError> {
        let q = self.num / self.den;
        u64::try_from(q).map_err(|_| GridSubdivError::ArithmeticOverflow {
            context: "向下取整超出 u64 范围".to_string(),
        })
    }

    pub fn round_half_up_u64(self) -> Result<u64, GridSubdivError> {
        let q = self.num / self.den;
        let rem = self.num % self.den;
        let rounded = if rem.checked_mul(2).is_some_and(|d| d >= self.den) {
            q.checked_add(1)
                .ok_or_else(|| GridSubdivError::ArithmeticOverflow {
                    context: "四舍五入进位溢出".to_string(),
                })?
        } else {
            q
        };
        u64::try_from(rounded).map_err(|_| GridSubdivError::ArithmeticOverflow {
            context: "四舍五入结果超出 u64 范围".to_string(),
        })
    }

    pub fn remainder_fraction(self) -> RationalTick {
        let rem = self.num % self.den;
        if rem == 0 {
            Self { num: 0, den: 1 }
        } else {
            let g = gcd_u128(rem, self.den);
            Self {
                num: rem / g,
                den: self.den / g,
            }
        }
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, GridSubdivError> {
        let g = gcd_u128(self.den, rhs.den);
        let left_scale = rhs.den / g;
        let right_scale = self.den / g;
        let num_a = self.num.checked_mul(left_scale).ok_or_else(|| {
            GridSubdivError::ArithmeticOverflow {
                context: "有理数加法左项溢出".to_string(),
            }
        })?;
        let num_b = rhs.num.checked_mul(right_scale).ok_or_else(|| {
            GridSubdivError::ArithmeticOverflow {
                context: "有理数加法右项溢出".to_string(),
            }
        })?;
        let num = num_a
            .checked_add(num_b)
            .ok_or_else(|| GridSubdivError::ArithmeticOverflow {
                context: "有理数加法分子溢出".to_string(),
            })?;
        let den = (self.den / g).checked_mul(rhs.den).ok_or_else(|| {
            GridSubdivError::ArithmeticOverflow {
                context: "有理数加法分母溢出".to_string(),
            }
        })?;
        Self::new(num, den)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, GridSubdivError> {
        let g1 = gcd_u128(self.num, rhs.den);
        let g2 = gcd_u128(rhs.num, self.den);
        let num = (self.num / g1).checked_mul(rhs.num / g2).ok_or_else(|| {
            GridSubdivError::ArithmeticOverflow {
                context: "有理数乘法分子溢出".to_string(),
            }
        })?;
        let den = (self.den / g2).checked_mul(rhs.den / g1).ok_or_else(|| {
            GridSubdivError::ArithmeticOverflow {
                context: "有理数乘法分母溢出".to_string(),
            }
        })?;
        Self::new(num, den)
    }

    pub fn signed_diff_micro_ticks(actual_tick: u64, ideal: Self) -> i128 {
        let actual_micro = i128::from(actual_tick) * 1_000_000_i128;
        let ideal_num = i128::try_from(ideal.num).unwrap_or(i128::MAX);
        let ideal_den = i128::try_from(ideal.den).unwrap_or(1);
        let scaled = ideal_num.saturating_mul(1_000_000_i128);
        let ideal_micro = if scaled >= 0 {
            (scaled + ideal_den / 2) / ideal_den
        } else {
            (scaled - ideal_den / 2) / ideal_den
        };
        actual_micro.saturating_sub(ideal_micro)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PolyrhythmRatio {
    pub numerator: u64,
    pub denominator: u64,
}

impl PolyrhythmRatio {
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, GridSubdivError> {
        if numerator == 0 || denominator == 0 {
            return Err(GridSubdivError::InvalidRatio {
                numerator,
                denominator,
            });
        }
        if numerator > MAX_RATIO_VALUE {
            return Err(GridSubdivError::RatioOutOfRange {
                value: numerator,
                limit: MAX_RATIO_VALUE,
            });
        }
        if denominator > MAX_RATIO_VALUE {
            return Err(GridSubdivError::RatioOutOfRange {
                value: denominator,
                limit: MAX_RATIO_VALUE,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn three_over_two() -> Self {
        Self {
            numerator: 3,
            denominator: 2,
        }
    }

    pub fn four_over_three() -> Self {
        Self {
            numerator: 4,
            denominator: 3,
        }
    }

    pub fn five_over_four() -> Self {
        Self {
            numerator: 5,
            denominator: 4,
        }
    }

    pub fn seven_over_four() -> Self {
        Self {
            numerator: 7,
            denominator: 4,
        }
    }

    pub fn five_over_three() -> Self {
        Self {
            numerator: 5,
            denominator: 3,
        }
    }

    pub fn seven_over_eight() -> Self {
        Self {
            numerator: 7,
            denominator: 8,
        }
    }

    pub fn reduced(self) -> Self {
        let g = gcd_u128(u128::from(self.numerator), u128::from(self.denominator));
        let g_u64 = u64::try_from(g).unwrap_or(1);
        Self {
            numerator: self.numerator / g_u64,
            denominator: self.denominator / g_u64,
        }
    }

    pub fn is_coprime(self) -> bool {
        gcd_u128(u128::from(self.numerator), u128::from(self.denominator)) == 1
    }

    pub fn step_duration_ticks(self, span_ticks: u64) -> Result<RationalTick, GridSubdivError> {
        if span_ticks == 0 {
            return Err(GridSubdivError::ZeroSpanTicks);
        }
        RationalTick::new(u128::from(span_ticks), u128::from(self.numerator))
    }

    pub fn label(self) -> String {
        format!("{}:{}", self.numerator, self.denominator)
    }

    pub fn minimum_exact_ppq_factor(self, current_ppq: u64) -> Result<u64, GridSubdivError> {
        if current_ppq == 0 || current_ppq > MAX_PPQ {
            return Err(GridSubdivError::InvalidPpq { ppq: current_ppq });
        }
        let step_num = u128::from(current_ppq)
            .checked_mul(u128::from(self.denominator))
            .ok_or_else(|| GridSubdivError::ArithmeticOverflow {
                context: "计算精确 PPQ 因子溢出".to_string(),
            })?;
        let den = u128::from(self.numerator);
        let g = gcd_u128(step_num, den);
        let factor = den / g;
        u64::try_from(factor).map_err(|_| GridSubdivError::ArithmeticOverflow {
            context: "PPQ 倍率超出 u64 范围".to_string(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompensationStrategy {
    Truncate,
    RoundHalfUp,
    BresenhamAccumulator,
    FirstHeavyRemainder,
    LastHeavyRemainder,
    SymmetricSpread,
    MinimumVariance,
}

impl CompensationStrategy {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Truncate => "truncate",
            Self::RoundHalfUp => "round_half_up",
            Self::BresenhamAccumulator => "bresenham",
            Self::FirstHeavyRemainder => "first_heavy",
            Self::LastHeavyRemainder => "last_heavy",
            Self::SymmetricSpread => "symmetric_spread",
            Self::MinimumVariance => "minimum_variance",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "truncate" => Some(Self::Truncate),
            "round_half_up" => Some(Self::RoundHalfUp),
            "bresenham" => Some(Self::BresenhamAccumulator),
            "first_heavy" => Some(Self::FirstHeavyRemainder),
            "last_heavy" => Some(Self::LastHeavyRemainder),
            "symmetric_spread" => Some(Self::SymmetricSpread),
            "minimum_variance" => Some(Self::MinimumVariance),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Truncate => "直接截断（基准漂移对照）",
            Self::RoundHalfUp => "独立四舍五入",
            Self::BresenhamAccumulator => "Bresenham 误差累积扩散",
            Self::FirstHeavyRemainder => "前重余数分配",
            Self::LastHeavyRemainder => "后重余数分配",
            Self::SymmetricSpread => "对称居中余数分配",
            Self::MinimumVariance => "最小方差最大余数分配",
        }
    }

    pub fn closes_span_exactly(self) -> bool {
        matches!(
            self,
            Self::BresenhamAccumulator
                | Self::FirstHeavyRemainder
                | Self::LastHeavyRemainder
                | Self::SymmetricSpread
                | Self::MinimumVariance
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletSubdivNode {
    pub ratio: PolyrhythmRatio,
    pub children: Vec<TupletSubdivNode>,
}

impl TupletSubdivNode {
    pub fn leaf(ratio: PolyrhythmRatio) -> Self {
        Self {
            ratio,
            children: Vec::new(),
        }
    }

    pub fn with_children(ratio: PolyrhythmRatio, children: Vec<TupletSubdivNode>) -> Self {
        Self { ratio, children }
    }

    pub fn depth(&self) -> usize {
        if self.children.is_empty() {
            1
        } else {
            let max_child = self.children.iter().map(Self::depth).max().unwrap_or(0);
            1 + max_child
        }
    }

    pub fn validate(&self) -> Result<(), GridSubdivError> {
        let d = self.depth();
        if d > MAX_SUBDIV_DEPTH {
            return Err(GridSubdivError::SubdivDepthExceeded {
                depth: d,
                limit: MAX_SUBDIV_DEPTH,
            });
        }
        PolyrhythmRatio::new(self.ratio.numerator, self.ratio.denominator)?;
        for child in &self.children {
            child.validate()?;
        }
        Ok(())
    }

    pub fn flatten_step_ratios(&self) -> Result<Vec<RationalTick>, GridSubdivError> {
        self.validate()?;
        let mut out = Vec::new();
        self.collect_ratios(RationalTick::from_integer(1), &mut out)?;
        Ok(out)
    }

    fn collect_ratios(
        &self,
        parent_weight: RationalTick,
        out: &mut Vec<RationalTick>,
    ) -> Result<(), GridSubdivError> {
        let step_weight =
            parent_weight.checked_mul(RationalTick::new(1, u128::from(self.ratio.numerator))?)?;
        if self.children.is_empty() {
            for _ in 0..self.ratio.numerator {
                out.push(step_weight);
            }
        } else {
            let count = u64::try_from(self.children.len()).unwrap_or(u64::MAX);
            if count == self.ratio.numerator {
                for child in &self.children {
                    child.collect_ratios(step_weight, out)?;
                }
            } else {
                let child_share =
                    parent_weight.checked_mul(RationalTick::new(1, u128::from(count))?)?;
                for child in &self.children {
                    child.collect_ratios(child_share, out)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseCarryState {
    pub remainder_num: u128,
    pub denominator: u128,
    pub completed_spans: u64,
    pub completed_steps: u64,
}

impl PhaseCarryState {
    pub fn initial(denominator: u128) -> Result<Self, GridSubdivError> {
        if denominator == 0 {
            return Err(GridSubdivError::InvalidRatio {
                numerator: 0,
                denominator: 0,
            });
        }
        Ok(Self {
            remainder_num: 0,
            denominator,
            completed_spans: 0,
            completed_steps: 0,
        })
    }

    pub fn is_aligned(&self) -> bool {
        self.remainder_num == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompensatedStep {
    pub step_index: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub ideal_start_num: u128,
    pub ideal_start_den: u128,
    pub signed_error_micro_ticks: i128,
    pub cumulative_drift_micro_ticks: i128,
    pub compensation_delta: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompensationErrorStats {
    pub strategy: CompensationStrategy,
    pub span_ticks: u64,
    pub actual_total_ticks: u64,
    pub step_count: u64,
    pub span_closure_error_ticks: i64,
    pub max_abs_error_micro_ticks: u128,
    pub max_abs_cumulative_drift_micro_ticks: u128,
    pub rms_error_micro_ticks: u128,
    pub compensated_step_count: u64,
}

impl CompensationErrorStats {
    pub fn is_exact_closure(&self) -> bool {
        self.span_closure_error_ticks == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompensatedGrid {
    pub voice_id: String,
    pub ratio: PolyrhythmRatio,
    pub strategy: CompensationStrategy,
    pub steps: Vec<CompensatedStep>,
    pub stats: CompensationErrorStats,
    pub carry_out: PhaseCarryState,
}

pub fn distribute_ticks(
    span_ticks: u64,
    step_count: u64,
    strategy: CompensationStrategy,
    carry_in: Option<PhaseCarryState>,
) -> Result<(Vec<u64>, Vec<i8>, PhaseCarryState), GridSubdivError> {
    if span_ticks == 0 {
        return Err(GridSubdivError::ZeroSpanTicks);
    }
    if step_count == 0 {
        return Err(GridSubdivError::InvalidRatio {
            numerator: 0,
            denominator: 1,
        });
    }
    if step_count > MAX_STEPS_PER_SPAN {
        return Err(GridSubdivError::TooManySteps {
            steps: step_count,
            limit: MAX_STEPS_PER_SPAN,
        });
    }

    let base_dur = span_ticks / step_count;
    let rem = span_ticks % step_count;
    let n_usize = usize::try_from(step_count).map_err(|_| GridSubdivError::TooManySteps {
        steps: step_count,
        limit: MAX_STEPS_PER_SPAN,
    })?;
    let den = u128::from(step_count);
    let mut durations = vec![base_dur; n_usize];
    let mut deltas = vec![0_i8; n_usize];

    let mut acc = match carry_in {
        Some(state) if state.denominator == den => state.remainder_num % den,
        _ => 0,
    };

    match strategy {
        CompensationStrategy::Truncate => {
            acc = (acc + u128::from(rem)) % den;
        }
        CompensationStrategy::RoundHalfUp => {
            let add_one = u128::from(rem).saturating_mul(2) >= den;
            if add_one {
                for i in 0..n_usize {
                    durations[i] = durations[i].saturating_add(1);
                    deltas[i] = 1;
                }
            }
            acc = 0;
        }
        CompensationStrategy::BresenhamAccumulator => {
            let rem_u128 = u128::from(rem);
            for i in 0..n_usize {
                acc = acc.checked_add(rem_u128).ok_or_else(|| {
                    GridSubdivError::ArithmeticOverflow {
                        context: "Bresenham 误差累加器溢出".to_string(),
                    }
                })?;
                if acc >= den {
                    acc -= den;
                    durations[i] = durations[i].saturating_add(1);
                    deltas[i] = 1;
                }
            }
        }
        CompensationStrategy::FirstHeavyRemainder => {
            let rem_usize = usize::try_from(rem).unwrap_or(0);
            for i in 0..rem_usize.min(n_usize) {
                durations[i] = durations[i].saturating_add(1);
                deltas[i] = 1;
            }
            acc = 0;
        }
        CompensationStrategy::LastHeavyRemainder => {
            let rem_usize = usize::try_from(rem).unwrap_or(0);
            let start = n_usize.saturating_sub(rem_usize);
            for i in start..n_usize {
                durations[i] = durations[i].saturating_add(1);
                deltas[i] = 1;
            }
            acc = 0;
        }
        CompensationStrategy::SymmetricSpread => {
            let rem_usize = usize::try_from(rem).unwrap_or(0);
            let mut assigned = 0_usize;
            let mut left = n_usize / 2;
            let mut right = left;
            let mut go_left = true;
            if rem_usize > 0 && n_usize > 0 {
                if n_usize % 2 == 1 {
                    durations[left] = durations[left].saturating_add(1);
                    deltas[left] = 1;
                    assigned += 1;
                    if left > 0 {
                        left -= 1;
                    }
                    right = right.saturating_add(1);
                } else {
                    left = left.saturating_sub(1);
                }
                while assigned < rem_usize && (left < n_usize || right < n_usize) {
                    if go_left && left < n_usize && deltas[left] == 0 {
                        durations[left] = durations[left].saturating_add(1);
                        deltas[left] = 1;
                        assigned += 1;
                        if left == 0 {
                            left = n_usize;
                        } else {
                            left -= 1;
                        }
                    } else if !go_left && right < n_usize && deltas[right] == 0 {
                        durations[right] = durations[right].saturating_add(1);
                        deltas[right] = 1;
                        assigned += 1;
                        right = right.saturating_add(1);
                    } else if left < n_usize && deltas[left] == 0 {
                        durations[left] = durations[left].saturating_add(1);
                        deltas[left] = 1;
                        assigned += 1;
                        if left == 0 {
                            left = n_usize;
                        } else {
                            left -= 1;
                        }
                    } else if right < n_usize && deltas[right] == 0 {
                        durations[right] = durations[right].saturating_add(1);
                        deltas[right] = 1;
                        assigned += 1;
                        right = right.saturating_add(1);
                    } else {
                        break;
                    }
                    go_left = !go_left;
                }
            }
            acc = 0;
        }
        CompensationStrategy::MinimumVariance => {
            let rem_usize = usize::try_from(rem).unwrap_or(0);
            let mut candidates: Vec<(u128, usize)> = Vec::with_capacity(n_usize);
            for i in 0..n_usize {
                let ideal_end_rem =
                    (u128::from(i as u64 + 1).saturating_mul(u128::from(rem))) % den;
                candidates.push((ideal_end_rem, i));
            }
            candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for &(_, idx) in candidates.iter().take(rem_usize) {
                durations[idx] = durations[idx].saturating_add(1);
                deltas[idx] = 1;
            }
            acc = 0;
        }
    }

    let prev_spans = carry_in.map_or(0, |s| s.completed_spans);
    let prev_steps = carry_in.map_or(0, |s| s.completed_steps);
    let carry_out = PhaseCarryState {
        remainder_num: acc,
        denominator: den,
        completed_spans: prev_spans.saturating_add(1),
        completed_steps: prev_steps.saturating_add(step_count),
    };

    Ok((durations, deltas, carry_out))
}

pub fn build_compensated_grid(
    voice_id: &str,
    ratio: PolyrhythmRatio,
    span_ticks: u64,
    strategy: CompensationStrategy,
    carry_in: Option<PhaseCarryState>,
) -> Result<CompensatedGrid, GridSubdivError> {
    if voice_id.trim().is_empty() {
        return Err(GridSubdivError::VoiceIdEmpty);
    }
    PolyrhythmRatio::new(ratio.numerator, ratio.denominator)?;
    let (durations, deltas, carry_out) =
        distribute_ticks(span_ticks, ratio.numerator, strategy, carry_in)?;

    let mut steps = Vec::with_capacity(durations.len());
    let mut cursor = 0_u64;
    let mut max_abs_err = 0_u128;
    let mut max_abs_drift = 0_u128;
    let mut sum_sq_err = 0_u128;
    let mut compensated_count = 0_u64;
    let den = u128::from(ratio.numerator);

    for (idx, (&dur, &delta)) in durations.iter().zip(deltas.iter()).enumerate() {
        let step_index = u64::try_from(idx).unwrap_or(0);
        let ideal_num = u128::from(step_index).saturating_mul(u128::from(span_ticks));
        let ideal = RationalTick::new(ideal_num, den)?;
        let signed_err = RationalTick::signed_diff_micro_ticks(cursor, ideal);
        let abs_err = signed_err.unsigned_abs();
        if abs_err > max_abs_err {
            max_abs_err = abs_err;
        }
        let drift = signed_err;
        let abs_drift = drift.unsigned_abs();
        if abs_drift > max_abs_drift {
            max_abs_drift = abs_drift;
        }
        sum_sq_err = sum_sq_err.saturating_add(abs_err.saturating_mul(abs_err));
        if delta != 0 {
            compensated_count = compensated_count.saturating_add(1);
        }
        steps.push(CompensatedStep {
            step_index,
            start_tick: cursor,
            duration_ticks: dur,
            ideal_start_num: ideal.num,
            ideal_start_den: ideal.den,
            signed_error_micro_ticks: signed_err,
            cumulative_drift_micro_ticks: drift,
            compensation_delta: delta,
        });
        cursor = cursor.saturating_add(dur);
    }

    let closure_err = i64::try_from(i128::from(cursor) - i128::from(span_ticks)).unwrap_or(0);
    let step_count = u64::try_from(steps.len()).unwrap_or(0);
    let mean_sq = if step_count > 0 {
        sum_sq_err / u128::from(step_count)
    } else {
        0
    };
    let rms_err = integer_sqrt_u128(mean_sq);

    let stats = CompensationErrorStats {
        strategy,
        span_ticks,
        actual_total_ticks: cursor,
        step_count,
        span_closure_error_ticks: closure_err,
        max_abs_error_micro_ticks: max_abs_err,
        max_abs_cumulative_drift_micro_ticks: max_abs_drift,
        rms_error_micro_ticks: rms_err,
        compensated_step_count: compensated_count,
    };

    Ok(CompensatedGrid {
        voice_id: voice_id.to_string(),
        ratio,
        strategy,
        steps,
        stats,
        carry_out,
    })
}

pub fn integer_sqrt_u128(value: u128) -> u128 {
    if value < 2 {
        return value;
    }
    let mut x0 = value;
    let mut x1 = (x0 + value / x0) / 2;
    while x1 < x0 {
        x0 = x1;
        x1 = (x0 + value / x0) / 2;
    }
    x0
}

pub fn build_multi_bar_compensated_grid(
    voice_id: &str,
    ratio: PolyrhythmRatio,
    bar_span_ticks: u64,
    bars: u64,
    strategy: CompensationStrategy,
) -> Result<Vec<CompensatedStep>, GridSubdivError> {
    if bars == 0 || bars > MAX_BARS {
        return Err(GridSubdivError::TooManyBars {
            bars,
            limit: MAX_BARS,
        });
    }
    let mut all_steps = Vec::new();
    let mut carry = PhaseCarryState::initial(u128::from(ratio.numerator))?;
    let mut bar_offset = 0_u64;
    let mut global_index = 0_u64;
    let den = u128::from(ratio.numerator);

    for _ in 0..bars {
        let grid = build_compensated_grid(voice_id, ratio, bar_span_ticks, strategy, Some(carry))?;
        carry = grid.carry_out;
        for step in grid.steps {
            let abs_start = bar_offset.saturating_add(step.start_tick);
            let ideal_num = u128::from(global_index).saturating_mul(u128::from(bar_span_ticks));
            let ideal = RationalTick::new(ideal_num, den)?;
            let err = RationalTick::signed_diff_micro_ticks(abs_start, ideal);
            all_steps.push(CompensatedStep {
                step_index: global_index,
                start_tick: abs_start,
                duration_ticks: step.duration_ticks,
                ideal_start_num: ideal.num,
                ideal_start_den: ideal.den,
                signed_error_micro_ticks: err,
                cumulative_drift_micro_ticks: err,
                compensation_delta: step.compensation_delta,
            });
            global_index = global_index.saturating_add(1);
        }
        bar_offset = bar_offset.saturating_add(bar_span_ticks);
    }

    Ok(all_steps)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceSpec {
    pub voice_id: String,
    pub ratio: PolyrhythmRatio,
    pub strategy: CompensationStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmGridSpec {
    pub spec_id: String,
    pub ppq: u64,
    pub span_ticks: u64,
    pub voices: Vec<VoiceSpec>,
}

impl PolyrhythmGridSpec {
    pub fn validate(&self) -> Result<(), GridSubdivError> {
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(GridSubdivError::InvalidPpq { ppq: self.ppq });
        }
        if self.span_ticks == 0 {
            return Err(GridSubdivError::ZeroSpanTicks);
        }
        if self.voices.is_empty() {
            return Err(GridSubdivError::EmptyVoiceSet);
        }
        if self.voices.len() > MAX_VOICES {
            return Err(GridSubdivError::TooManyVoices {
                count: self.voices.len(),
                limit: MAX_VOICES,
            });
        }
        let mut seen = BTreeSet::new();
        for voice in &self.voices {
            if voice.voice_id.trim().is_empty() {
                return Err(GridSubdivError::VoiceIdEmpty);
            }
            if !seen.insert(voice.voice_id.clone()) {
                return Err(GridSubdivError::DuplicateVoiceId {
                    voice_id: voice.voice_id.clone(),
                });
            }
            PolyrhythmRatio::new(voice.ratio.numerator, voice.ratio.denominator)?;
        }
        Ok(())
    }

    pub fn preset_three_over_two() -> Self {
        Self {
            spec_id: "preset_3_2".to_string(),
            ppq: DEFAULT_PPQ,
            span_ticks: DEFAULT_PPQ * 2,
            voices: vec![
                VoiceSpec {
                    voice_id: "triplet".to_string(),
                    ratio: PolyrhythmRatio::three_over_two(),
                    strategy: CompensationStrategy::BresenhamAccumulator,
                },
                VoiceSpec {
                    voice_id: "duplet".to_string(),
                    ratio: PolyrhythmRatio {
                        numerator: 2,
                        denominator: 2,
                    },
                    strategy: CompensationStrategy::BresenhamAccumulator,
                },
            ],
        }
    }

    pub fn preset_five_over_four() -> Self {
        Self {
            spec_id: "preset_5_4".to_string(),
            ppq: DEFAULT_PPQ,
            span_ticks: DEFAULT_PPQ * 4,
            voices: vec![
                VoiceSpec {
                    voice_id: "quintuplet".to_string(),
                    ratio: PolyrhythmRatio::five_over_four(),
                    strategy: CompensationStrategy::BresenhamAccumulator,
                },
                VoiceSpec {
                    voice_id: "quarter".to_string(),
                    ratio: PolyrhythmRatio {
                        numerator: 4,
                        denominator: 4,
                    },
                    strategy: CompensationStrategy::BresenhamAccumulator,
                },
            ],
        }
    }

    pub fn preset_seven_over_four() -> Self {
        Self {
            spec_id: "preset_7_4".to_string(),
            ppq: DEFAULT_PPQ,
            span_ticks: DEFAULT_PPQ * 4,
            voices: vec![
                VoiceSpec {
                    voice_id: "septuplet".to_string(),
                    ratio: PolyrhythmRatio::seven_over_four(),
                    strategy: CompensationStrategy::SymmetricSpread,
                },
                VoiceSpec {
                    voice_id: "quarter".to_string(),
                    ratio: PolyrhythmRatio {
                        numerator: 4,
                        denominator: 4,
                    },
                    strategy: CompensationStrategy::BresenhamAccumulator,
                },
            ],
        }
    }

    pub fn combined_cycle_lcm(&self) -> Result<u64, GridSubdivError> {
        self.validate()?;
        let mut acc = 1_u128;
        for voice in &self.voices {
            let num = u128::from(voice.ratio.numerator);
            acc = lcm_u128(acc, num).ok_or_else(|| GridSubdivError::ArithmeticOverflow {
                context: "计算多声部最小公倍周期溢出".to_string(),
            })?;
        }
        u64::try_from(acc).map_err(|_| GridSubdivError::ArithmeticOverflow {
            context: "多声部最小公倍周期超出 u64".to_string(),
        })
    }

    pub fn recommended_exact_ppq(&self) -> Result<u64, GridSubdivError> {
        self.validate()?;
        let mut factor_lcm = 1_u128;
        for voice in &self.voices {
            let f = u128::from(voice.ratio.minimum_exact_ppq_factor(self.ppq)?);
            factor_lcm =
                lcm_u128(factor_lcm, f).ok_or_else(|| GridSubdivError::ArithmeticOverflow {
                    context: "计算推荐精确 PPQ 倍率溢出".to_string(),
                })?;
        }
        let target = u128::from(self.ppq)
            .checked_mul(factor_lcm)
            .ok_or_else(|| GridSubdivError::ArithmeticOverflow {
                context: "推荐精确 PPQ 溢出".to_string(),
            })?;
        u64::try_from(target).map_err(|_| GridSubdivError::ArithmeticOverflow {
            context: "推荐精确 PPQ 超出 u64".to_string(),
        })
    }

    pub fn generate_all_grids(&self) -> Result<BTreeMap<String, CompensatedGrid>, GridSubdivError> {
        self.validate()?;
        let mut map = BTreeMap::new();
        for voice in &self.voices {
            let grid = build_compensated_grid(
                &voice.voice_id,
                voice.ratio,
                self.span_ticks,
                voice.strategy,
                None,
            )?;
            map.insert(voice.voice_id.clone(), grid);
        }
        Ok(map)
    }

    pub fn find_coincidence_ticks(&self) -> Result<BTreeMap<u64, Vec<String>>, GridSubdivError> {
        let grids = self.generate_all_grids()?;
        let mut by_tick: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for (voice_id, grid) in &grids {
            for step in &grid.steps {
                by_tick
                    .entry(step.start_tick)
                    .or_default()
                    .push(voice_id.clone());
            }
        }
        let coincidences = by_tick
            .into_iter()
            .filter(|(_, voices)| voices.len() >= 2)
            .collect();
        Ok(coincidences)
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, GridSubdivError> {
        let grids = self.generate_all_grids()?;
        let mut hash = FNV_OFFSET_BASIS;
        for b in self.spec_id.as_bytes() {
            hash = fnv_mix(hash, u64::from(*b));
        }
        hash = fnv_mix(hash, self.ppq);
        hash = fnv_mix(hash, self.span_ticks);
        for (voice_id, grid) in &grids {
            for b in voice_id.as_bytes() {
                hash = fnv_mix(hash, u64::from(*b));
            }
            hash = fnv_mix(hash, grid.ratio.numerator);
            hash = fnv_mix(hash, grid.ratio.denominator);
            for step in &grid.steps {
                hash = fnv_mix(hash, step.start_tick);
                hash = fnv_mix(hash, step.duration_ticks);
            }
        }
        Ok(hash)
    }
}

fn fnv_mix(mut hash: u64, value: u64) -> u64 {
    hash ^= value;
    hash = hash.wrapping_mul(FNV_PRIME);
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapResult {
    pub original_tick: u64,
    pub snapped_tick: u64,
    pub grid_step_index: u64,
    pub delta_ticks: i64,
}

pub fn snap_tick_to_grid(
    raw_tick: u64,
    grid: &CompensatedGrid,
    strength_permille: u16,
) -> Result<SnapResult, GridSubdivError> {
    if strength_permille > 1000 {
        return Err(GridSubdivError::InvalidStrengthPermille {
            permille: strength_permille,
        });
    }
    let mut best_tick = 0_u64;
    let mut best_idx = 0_u64;
    let mut best_dist = u64::MAX;

    for step in &grid.steps {
        let dist = raw_tick.abs_diff(step.start_tick);
        if dist < best_dist {
            best_dist = dist;
            best_tick = step.start_tick;
            best_idx = step.step_index;
        }
    }

    let end_dist = raw_tick.abs_diff(grid.stats.actual_total_ticks);
    if end_dist < best_dist {
        best_tick = grid.stats.actual_total_ticks;
        best_idx = grid.stats.step_count;
    }

    let diff = i128::from(best_tick) - i128::from(raw_tick);
    let weighted = (diff * i128::from(strength_permille)) / 1000_i128;
    let snapped_i128 = i128::from(raw_tick) + weighted;
    let snapped = u64::try_from(snapped_i128.max(0)).unwrap_or(raw_tick);
    let delta = i64::try_from(i128::from(snapped) - i128::from(raw_tick)).unwrap_or(0);

    Ok(SnapResult {
        original_tick: raw_tick,
        snapped_tick: snapped,
        grid_step_index: best_idx,
        delta_ticks: delta,
    })
}

pub fn compare_strategies(
    voice_id: &str,
    ratio: PolyrhythmRatio,
    span_ticks: u64,
) -> Result<Vec<CompensationErrorStats>, GridSubdivError> {
    let strategies = [
        CompensationStrategy::Truncate,
        CompensationStrategy::RoundHalfUp,
        CompensationStrategy::BresenhamAccumulator,
        CompensationStrategy::FirstHeavyRemainder,
        CompensationStrategy::LastHeavyRemainder,
        CompensationStrategy::SymmetricSpread,
        CompensationStrategy::MinimumVariance,
    ];
    let mut results = Vec::with_capacity(strategies.len());
    for strategy in strategies {
        let grid = build_compensated_grid(voice_id, ratio, span_ticks, strategy, None)?;
        results.push(grid.stats);
    }
    Ok(results)
}

pub fn encode_spec_text(spec: &PolyrhythmGridSpec) -> Result<String, GridSubdivError> {
    spec.validate()?;
    let mut lines = Vec::new();
    lines.push(format!("spec_id={}", spec.spec_id));
    lines.push(format!("ppq={}", spec.ppq));
    lines.push(format!("span_ticks={}", spec.span_ticks));
    for voice in &spec.voices {
        lines.push(format!(
            "voice={},{}:{},{}",
            voice.voice_id,
            voice.ratio.numerator,
            voice.ratio.denominator,
            voice.strategy.as_code()
        ));
    }
    Ok(lines.join("\n"))
}

pub fn decode_spec_text(text: &str) -> Result<PolyrhythmGridSpec, GridSubdivError> {
    let mut spec_id: Option<String> = None;
    let mut ppq: Option<u64> = None;
    let mut span_ticks: Option<u64> = None;
    let mut voices: Vec<VoiceSpec> = Vec::new();

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            return Err(GridSubdivError::DecodeError {
                line: line_no,
                reason: "缺少等号分隔符".to_string(),
            });
        };
        match key.trim() {
            "spec_id" => spec_id = Some(val.trim().to_string()),
            "ppq" => {
                let parsed =
                    val.trim()
                        .parse::<u64>()
                        .map_err(|_| GridSubdivError::DecodeError {
                            line: line_no,
                            reason: "ppq 字段不是有效整数".to_string(),
                        })?;
                ppq = Some(parsed);
            }
            "span_ticks" => {
                let parsed =
                    val.trim()
                        .parse::<u64>()
                        .map_err(|_| GridSubdivError::DecodeError {
                            line: line_no,
                            reason: "span_ticks 字段不是有效整数".to_string(),
                        })?;
                span_ticks = Some(parsed);
            }
            "voice" => {
                let parts: Vec<&str> = val.split(',').collect();
                if parts.len() != 3 {
                    return Err(GridSubdivError::DecodeError {
                        line: line_no,
                        reason: "voice 行需要 3 段逗号分隔值".to_string(),
                    });
                }
                let voice_id = parts[0].trim().to_string();
                let Some((num_s, den_s)) = parts[1].trim().split_once(':') else {
                    return Err(GridSubdivError::DecodeError {
                        line: line_no,
                        reason: "比例字段缺少冒号分隔符".to_string(),
                    });
                };
                let num =
                    num_s
                        .trim()
                        .parse::<u64>()
                        .map_err(|_| GridSubdivError::DecodeError {
                            line: line_no,
                            reason: "比例分子不是有效整数".to_string(),
                        })?;
                let den =
                    den_s
                        .trim()
                        .parse::<u64>()
                        .map_err(|_| GridSubdivError::DecodeError {
                            line: line_no,
                            reason: "比例分母不是有效整数".to_string(),
                        })?;
                let strategy =
                    CompensationStrategy::from_code(parts[2].trim()).ok_or_else(|| {
                        GridSubdivError::DecodeError {
                            line: line_no,
                            reason: format!("未知的补偿策略：{}", parts[2].trim()),
                        }
                    })?;
                voices.push(VoiceSpec {
                    voice_id,
                    ratio: PolyrhythmRatio::new(num, den)?,
                    strategy,
                });
            }
            other => {
                return Err(GridSubdivError::DecodeError {
                    line: line_no,
                    reason: format!("未知字段：{}", other),
                });
            }
        }
    }

    let spec = PolyrhythmGridSpec {
        spec_id: spec_id.ok_or_else(|| GridSubdivError::MissingField {
            field: "spec_id".to_string(),
        })?,
        ppq: ppq.ok_or_else(|| GridSubdivError::MissingField {
            field: "ppq".to_string(),
        })?,
        span_ticks: span_ticks.ok_or_else(|| GridSubdivError::MissingField {
            field: "span_ticks".to_string(),
        })?,
        voices,
    };
    spec.validate()?;
    Ok(spec)
}

pub fn format_diagnostic_report(
    spec: &PolyrhythmGridSpec,
    max_allowed_error_ticks: u64,
) -> Result<String, GridSubdivError> {
    if max_allowed_error_ticks > MAX_PPQ {
        return Err(GridSubdivError::InvalidCompensationTolerance {
            max_error_ticks: max_allowed_error_ticks,
        });
    }
    let grids = spec.generate_all_grids()?;
    let lcm = spec.combined_cycle_lcm()?;
    let rec_ppq = spec.recommended_exact_ppq()?;
    let fp = spec.fingerprint_fnv1a64()?;
    let tol_micro = u128::from(max_allowed_error_ticks).saturating_mul(1_000_000);

    let mut out = Vec::new();
    out.push(format!(
        "复节奏与连音网格细分补偿诊断报告：{}",
        spec.spec_id
    ));
    out.push(format!(
        "基准 PPQ：{}，跨度：{} tick，多声部 LCM：{}，推荐零误差 PPQ：{}",
        spec.ppq, spec.span_ticks, lcm, rec_ppq
    ));
    out.push(format!("确定性指纹（FNV-1a 64）：0x{:016x}", fp));

    for (voice_id, grid) in &grids {
        let status =
            if grid.stats.is_exact_closure() && grid.stats.max_abs_error_micro_ticks <= tol_micro {
                "达标"
            } else {
                "超差"
            };
        out.push(format!(
            "声部 [{}] 比例 {} 策略={} 闭合误差={} tick 最大单步误差={} 微tick 均方根误差={} 微tick 补偿步数={} 状态={}",
            voice_id,
            grid.ratio.label(),
            grid.strategy.display_name(),
            grid.stats.span_closure_error_ticks,
            grid.stats.max_abs_error_micro_ticks,
            grid.stats.rms_error_micro_ticks,
            grid.stats.compensated_step_count,
            status
        ));
    }
    Ok(out.join("\n"))
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u64) -> Result<i64, GridSubdivError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(GridSubdivError::InvalidPpq { ppq: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(DEFAULT_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| GridSubdivError::ArithmeticOverflow {
        context: "历史 PPQ 换算结果超出 i64 范围".to_string(),
    })
}

#[cfg(test)]
mod tests;
