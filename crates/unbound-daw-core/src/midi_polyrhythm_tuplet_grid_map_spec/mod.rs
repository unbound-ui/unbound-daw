#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

const MAX_PPQN: u32 = 153_600;
const MAX_QUANTIZE_STRENGTH_BPS: u16 = 10_000;
const MAX_GRID_POINTS: usize = 65_536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolyrhythmGridError {
    InvalidPpqn { ppqn: u32 },
    InvalidRatio { tuplet_notes: u32, base_units: u32 },
    InvalidBaseUnitTicks { base_unit_ticks: u64 },
    InvalidCycleCount { cycles: u32 },
    GridPointLimitExceeded { requested: usize, limit: usize },
    InvalidPhaseDenominator { denominator: u128 },
    InvalidQuantizeStrength { strength_bps: u16 },
    InvalidAccentStride { stride: u32 },
    EmptyAccentMask,
    EmptyTrackList,
    DuplicateTrackId { track_id: u32 },
    EmptyGrid,
    ArithmeticOverflow { context: &'static str },
}

impl fmt::Display for PolyrhythmGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn { ppqn } => {
                write!(
                    f,
                    "每四分音符脉冲数无效：{ppqn}，有效范围为 1 至 {MAX_PPQN}"
                )
            }
            Self::InvalidRatio {
                tuplet_notes,
                base_units,
            } => {
                write!(
                    f,
                    "复节奏比例无效：{tuplet_notes}:{base_units}，分子与分母均须大于零"
                )
            }
            Self::InvalidBaseUnitTicks { base_unit_ticks } => {
                write!(f, "基准单位脉冲数无效：{base_unit_ticks}，必须大于零")
            }
            Self::InvalidCycleCount { cycles } => {
                write!(f, "周期数量无效：{cycles}，必须大于零")
            }
            Self::GridPointLimitExceeded { requested, limit } => {
                write!(
                    f,
                    "请求生成的网格点数量超出上限：请求 {requested}，上限 {limit}"
                )
            }
            Self::InvalidPhaseDenominator { denominator } => {
                write!(f, "有理数分母无效：{denominator}，必须大于零")
            }
            Self::InvalidQuantizeStrength { strength_bps } => {
                write!(
                    f,
                    "量化吸附强度基点无效：{strength_bps}，有效范围为 0 至 {MAX_QUANTIZE_STRENGTH_BPS}"
                )
            }
            Self::InvalidAccentStride { stride } => {
                write!(f, "重音步进间隔无效：{stride}，必须大于零")
            }
            Self::EmptyAccentMask => {
                write!(f, "自定义重音序列不能为空")
            }
            Self::EmptyTrackList => {
                write!(f, "多轨复节奏轨道列表不能为空")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "多轨复节奏轨道编号重复：{track_id}")
            }
            Self::EmptyGrid => {
                write!(f, "复节奏网格不包含任何拍点，无法执行吸附")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "有理数或周期脉冲计算发生整数溢出：{context}")
            }
        }
    }
}

impl std::error::Error for PolyrhythmGridError {}

pub fn default_ppqn() -> u32 {
    960
}

pub fn max_ppqn() -> u32 {
    MAX_PPQN
}

pub fn max_quantize_strength_bps() -> u16 {
    MAX_QUANTIZE_STRENGTH_BPS
}

pub fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_u128(a: u128, b: u128) -> Result<u128, PolyrhythmGridError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u128(a, b);
    (a / g)
        .checked_mul(b)
        .ok_or(PolyrhythmGridError::ArithmeticOverflow {
            context: "最小公倍数计算",
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RationalTicks {
    numerator: u128,
    denominator: u128,
}

impl RationalTicks {
    pub fn new(numerator: u128, denominator: u128) -> Result<Self, PolyrhythmGridError> {
        if denominator == 0 {
            return Err(PolyrhythmGridError::InvalidPhaseDenominator { denominator });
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

    pub fn from_integer(ticks: u64) -> Self {
        Self {
            numerator: u128::from(ticks),
            denominator: 1,
        }
    }

    pub fn numerator(&self) -> u128 {
        self.numerator
    }

    pub fn denominator(&self) -> u128 {
        self.denominator
    }

    pub fn is_zero(&self) -> bool {
        self.numerator == 0
    }

    pub fn is_integer(&self) -> bool {
        self.denominator == 1
    }

    pub fn floor_ticks(&self) -> Result<u64, PolyrhythmGridError> {
        let q = self.numerator / self.denominator;
        u64::try_from(q).map_err(|_| PolyrhythmGridError::ArithmeticOverflow {
            context: "有理数向下取整脉冲转换",
        })
    }

    pub fn round_nearest_ticks(&self) -> Result<u64, PolyrhythmGridError> {
        let q = self.numerator / self.denominator;
        let r = self.numerator % self.denominator;
        let half_up = r >= self.denominator - (self.denominator / 2);
        let rounded = if half_up {
            q.checked_add(1)
                .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                    context: "有理数四舍五入进位",
                })?
        } else {
            q
        };
        u64::try_from(rounded).map_err(|_| PolyrhythmGridError::ArithmeticOverflow {
            context: "有理数四舍五入脉冲转换",
        })
    }

    pub fn checked_add(&self, other: &Self) -> Result<Self, PolyrhythmGridError> {
        let g = gcd_u128(self.denominator, other.denominator);
        let lhs_scale = other.denominator / g;
        let rhs_scale = self.denominator / g;
        let lhs = self.numerator.checked_mul(lhs_scale).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数加法左项通分",
            },
        )?;
        let rhs = other.numerator.checked_mul(rhs_scale).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数加法右项通分",
            },
        )?;
        let num = lhs
            .checked_add(rhs)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数分子相加",
            })?;
        let den = self.denominator.checked_mul(lhs_scale).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数分母通分",
            },
        )?;
        Self::new(num, den)
    }

    pub fn checked_sub(&self, other: &Self) -> Result<Self, PolyrhythmGridError> {
        if self < other {
            return Err(PolyrhythmGridError::ArithmeticOverflow {
                context: "无符号有理数减法下溢",
            });
        }
        let g = gcd_u128(self.denominator, other.denominator);
        let lhs_scale = other.denominator / g;
        let rhs_scale = self.denominator / g;
        let lhs = self.numerator.checked_mul(lhs_scale).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数减法左项通分",
            },
        )?;
        let rhs = other.numerator.checked_mul(rhs_scale).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数减法右项通分",
            },
        )?;
        let num = lhs
            .checked_sub(rhs)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数分子相减",
            })?;
        let den = self.denominator.checked_mul(lhs_scale).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数减法分母通分",
            },
        )?;
        Self::new(num, den)
    }

    pub fn checked_mul_u128(&self, factor: u128) -> Result<Self, PolyrhythmGridError> {
        if factor == 0 || self.numerator == 0 {
            return Ok(Self::zero());
        }
        let g = gcd_u128(factor, self.denominator);
        let scaled_factor = factor / g;
        let new_den = self.denominator / g;
        let new_num = self.numerator.checked_mul(scaled_factor).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "有理数整数倍乘",
            },
        )?;
        Self::new(new_num, new_den)
    }

    pub fn abs_diff(&self, other: &Self) -> Result<Self, PolyrhythmGridError> {
        if self >= other {
            self.checked_sub(other)
        } else {
            other.checked_sub(self)
        }
    }

    pub fn signed_offset_from(&self, tick: u64) -> Result<(i128, u128), PolyrhythmGridError> {
        let tick_rational = Self::from_integer(tick);
        if tick_rational >= *self {
            let diff = tick_rational.checked_sub(self)?;
            let signed_num = i128::try_from(diff.numerator).map_err(|_| {
                PolyrhythmGridError::ArithmeticOverflow {
                    context: "正误差分子转换",
                }
            })?;
            Ok((signed_num, diff.denominator))
        } else {
            let diff = self.checked_sub(&tick_rational)?;
            let signed_num = i128::try_from(diff.numerator).map_err(|_| {
                PolyrhythmGridError::ArithmeticOverflow {
                    context: "负误差分子转换",
                }
            })?;
            Ok((-signed_num, diff.denominator))
        }
    }
}

impl Ord for RationalTicks {
    fn cmp(&self, other: &Self) -> Ordering {
        let mut n1 = self.numerator;
        let mut d1 = self.denominator;
        let mut n2 = other.numerator;
        let mut d2 = other.denominator;
        let mut flip = false;

        loop {
            let q1 = n1 / d1;
            let q2 = n2 / d2;
            match q1.cmp(&q2) {
                Ordering::Equal => {}
                ord => return if flip { ord.reverse() } else { ord },
            }
            let r1 = n1 % d1;
            let r2 = n2 % d2;
            if r1 == 0 && r2 == 0 {
                return Ordering::Equal;
            }
            if r1 == 0 {
                return if flip {
                    Ordering::Greater
                } else {
                    Ordering::Less
                };
            }
            if r2 == 0 {
                return if flip {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            if let (Some(lhs), Some(rhs)) = (r1.checked_mul(d2), r2.checked_mul(d1)) {
                let ord = lhs.cmp(&rhs);
                return if flip { ord.reverse() } else { ord };
            }
            n1 = d1;
            d1 = r1;
            n2 = d2;
            d2 = r2;
            flip = !flip;
        }
    }
}

impl PartialOrd for RationalTicks {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolyrhythmRatio {
    tuplet_notes: u32,
    base_units: u32,
}

impl PolyrhythmRatio {
    pub fn new(tuplet_notes: u32, base_units: u32) -> Result<Self, PolyrhythmGridError> {
        if tuplet_notes == 0 || base_units == 0 {
            return Err(PolyrhythmGridError::InvalidRatio {
                tuplet_notes,
                base_units,
            });
        }
        Ok(Self {
            tuplet_notes,
            base_units,
        })
    }

    pub fn triplet_3_over_2() -> Self {
        Self {
            tuplet_notes: 3,
            base_units: 2,
        }
    }

    pub fn quintuplet_5_over_4() -> Self {
        Self {
            tuplet_notes: 5,
            base_units: 4,
        }
    }

    pub fn septuplet_7_over_8() -> Self {
        Self {
            tuplet_notes: 7,
            base_units: 8,
        }
    }

    pub fn tuplet_notes(&self) -> u32 {
        self.tuplet_notes
    }

    pub fn base_units(&self) -> u32 {
        self.base_units
    }

    pub fn reduced(&self) -> Self {
        let g = gcd_u128(u128::from(self.tuplet_notes), u128::from(self.base_units)) as u32;
        Self {
            tuplet_notes: self.tuplet_notes / g,
            base_units: self.base_units / g,
        }
    }

    pub fn cycle_span_ticks(&self, base_unit_ticks: u64) -> Result<u64, PolyrhythmGridError> {
        if base_unit_ticks == 0 {
            return Err(PolyrhythmGridError::InvalidBaseUnitTicks { base_unit_ticks });
        }
        base_unit_ticks
            .checked_mul(u64::from(self.base_units))
            .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                context: "单周期脉冲跨度计算",
            })
    }

    pub fn step_duration(
        &self,
        base_unit_ticks: u64,
    ) -> Result<RationalTicks, PolyrhythmGridError> {
        let span = self.cycle_span_ticks(base_unit_ticks)?;
        RationalTicks::new(u128::from(span), u128::from(self.tuplet_notes))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffusionMode {
    FloorAccumulator,
    CenteredBresenham,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccentLevel {
    Unaccented,
    SecondaryAccent,
    PrimaryAccent,
    CycleDownbeat,
}

impl AccentLevel {
    pub fn suggested_velocity(&self) -> u8 {
        match self {
            Self::CycleDownbeat => 120,
            Self::PrimaryAccent => 102,
            Self::SecondaryAccent => 84,
            Self::Unaccented => 66,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccentPatternSpec {
    AutoMetric,
    FixedStride { stride: u32 },
    CustomMask { levels: Vec<AccentLevel> },
}

impl AccentPatternSpec {
    pub fn validate(&self) -> Result<(), PolyrhythmGridError> {
        match self {
            Self::AutoMetric => Ok(()),
            Self::FixedStride { stride } => {
                if *stride == 0 {
                    return Err(PolyrhythmGridError::InvalidAccentStride { stride: *stride });
                }
                Ok(())
            }
            Self::CustomMask { levels } => {
                if levels.is_empty() {
                    return Err(PolyrhythmGridError::EmptyAccentMask);
                }
                Ok(())
            }
        }
    }

    pub fn accent_for_position(&self, position_in_cycle: u32, tuplet_notes: u32) -> AccentLevel {
        match self {
            Self::AutoMetric => {
                if position_in_cycle == 0 {
                    AccentLevel::CycleDownbeat
                } else if tuplet_notes >= 4 && tuplet_notes % 2 == 0 {
                    let half = tuplet_notes / 2;
                    if position_in_cycle == half {
                        AccentLevel::PrimaryAccent
                    } else if position_in_cycle % 2 == 0 {
                        AccentLevel::SecondaryAccent
                    } else {
                        AccentLevel::Unaccented
                    }
                } else if tuplet_notes >= 6 && tuplet_notes % 3 == 0 {
                    if position_in_cycle % 3 == 0 {
                        AccentLevel::PrimaryAccent
                    } else {
                        AccentLevel::Unaccented
                    }
                } else if tuplet_notes == 5 {
                    if position_in_cycle == 3 {
                        AccentLevel::SecondaryAccent
                    } else {
                        AccentLevel::Unaccented
                    }
                } else if tuplet_notes == 7 {
                    if position_in_cycle == 2 || position_in_cycle == 4 {
                        AccentLevel::SecondaryAccent
                    } else {
                        AccentLevel::Unaccented
                    }
                } else if tuplet_notes > 3 && position_in_cycle % 3 == 0 {
                    AccentLevel::SecondaryAccent
                } else {
                    AccentLevel::Unaccented
                }
            }
            Self::FixedStride { stride } => {
                if position_in_cycle == 0 {
                    AccentLevel::CycleDownbeat
                } else if *stride > 0 && position_in_cycle % *stride == 0 {
                    AccentLevel::PrimaryAccent
                } else {
                    AccentLevel::Unaccented
                }
            }
            Self::CustomMask { levels } => {
                if levels.is_empty() {
                    AccentLevel::Unaccented
                } else {
                    let idx = (position_in_cycle as usize) % levels.len();
                    levels[idx]
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyrhythmGridConfig {
    pub ppqn: u32,
    pub ratio: PolyrhythmRatio,
    pub base_unit_ticks: u64,
    pub origin_ticks: u64,
    pub phase_offset: RationalTicks,
    pub cycles: u32,
    pub diffusion_mode: DiffusionMode,
    pub accent_pattern: AccentPatternSpec,
}

impl PolyrhythmGridConfig {
    pub fn validate(&self) -> Result<(), PolyrhythmGridError> {
        if self.ppqn == 0 || self.ppqn > MAX_PPQN {
            return Err(PolyrhythmGridError::InvalidPpqn { ppqn: self.ppqn });
        }
        if self.ratio.tuplet_notes == 0 || self.ratio.base_units == 0 {
            return Err(PolyrhythmGridError::InvalidRatio {
                tuplet_notes: self.ratio.tuplet_notes,
                base_units: self.ratio.base_units,
            });
        }
        if self.base_unit_ticks == 0 {
            return Err(PolyrhythmGridError::InvalidBaseUnitTicks {
                base_unit_ticks: self.base_unit_ticks,
            });
        }
        if self.cycles == 0 {
            return Err(PolyrhythmGridError::InvalidCycleCount {
                cycles: self.cycles,
            });
        }
        self.accent_pattern.validate()?;
        let total_steps = (self.cycles as usize)
            .checked_mul(self.ratio.tuplet_notes as usize)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                context: "总步数计算",
            })?;
        if total_steps > MAX_GRID_POINTS {
            return Err(PolyrhythmGridError::GridPointLimitExceeded {
                requested: total_steps,
                limit: MAX_GRID_POINTS,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridPoint {
    pub step_index: u64,
    pub cycle_index: u32,
    pub position_in_cycle: u32,
    pub tick: u64,
    pub step_duration_ticks: u64,
    pub exact_position: RationalTicks,
    pub error_num: i128,
    pub error_den: u128,
    pub accent: AccentLevel,
    pub suggested_velocity: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyrhythmGridMap {
    ppqn: u32,
    ratio: PolyrhythmRatio,
    base_unit_ticks: u64,
    origin_ticks: u64,
    cycle_span_ticks: u64,
    total_span_ticks: u64,
    end_tick: u64,
    cycles: u32,
    diffusion_mode: DiffusionMode,
    points: Vec<GridPoint>,
}

impl PolyrhythmGridMap {
    pub fn build(config: &PolyrhythmGridConfig) -> Result<Self, PolyrhythmGridError> {
        config.validate()?;
        let cycle_span_ticks = config.ratio.cycle_span_ticks(config.base_unit_ticks)?;
        let total_span_ticks = cycle_span_ticks
            .checked_mul(u64::from(config.cycles))
            .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                context: "总脉冲跨度计算",
            })?;
        let end_tick = config.origin_ticks.checked_add(total_span_ticks).ok_or(
            PolyrhythmGridError::ArithmeticOverflow {
                context: "结束脉冲位置计算",
            },
        )?;

        let m = u128::from(config.ratio.tuplet_notes);
        let s = u128::from(cycle_span_ticks);
        let total_steps = (config.cycles as usize) * (config.ratio.tuplet_notes as usize);

        let mut raw_ticks = Vec::with_capacity(total_steps + 1);
        let mut exact_positions = Vec::with_capacity(total_steps);

        if config.phase_offset.is_zero() {
            let quot = s / m;
            let rem = s % m;
            let mut acc = match config.diffusion_mode {
                DiffusionMode::FloorAccumulator => 0u128,
                DiffusionMode::CenteredBresenham => m / 2,
            };
            let mut cur_tick = u128::from(config.origin_ticks);

            for step in 0..=total_steps {
                let tick_u64 = u64::try_from(cur_tick).map_err(|_| {
                    PolyrhythmGridError::ArithmeticOverflow {
                        context: "误差扩散整数脉冲转换",
                    }
                })?;
                raw_ticks.push(tick_u64);

                if step < total_steps {
                    let step_num = (step as u128).checked_mul(s).ok_or(
                        PolyrhythmGridError::ArithmeticOverflow {
                            context: "精确有理数分子计算",
                        },
                    )?;
                    let offset = RationalTicks::new(step_num, m)?;
                    let exact =
                        RationalTicks::from_integer(config.origin_ticks).checked_add(&offset)?;
                    exact_positions.push(exact);

                    cur_tick = cur_tick.checked_add(quot).ok_or(
                        PolyrhythmGridError::ArithmeticOverflow {
                            context: "误差扩散脉冲累加",
                        },
                    )?;
                    acc += rem;
                    if acc >= m {
                        cur_tick = cur_tick.checked_add(1).ok_or(
                            PolyrhythmGridError::ArithmeticOverflow {
                                context: "误差扩散进位脉冲累加",
                            },
                        )?;
                        acc -= m;
                    }
                }
            }
        } else {
            let base_rational = RationalTicks::from_integer(config.origin_ticks)
                .checked_add(&config.phase_offset)?;
            for step in 0..=total_steps {
                let step_num = (step as u128).checked_mul(s).ok_or(
                    PolyrhythmGridError::ArithmeticOverflow {
                        context: "带相位偏移精确有理数分子计算",
                    },
                )?;
                let offset = RationalTicks::new(step_num, m)?;
                let exact = base_rational.checked_add(&offset)?;
                let tick_u64 = match config.diffusion_mode {
                    DiffusionMode::FloorAccumulator => exact.floor_ticks()?,
                    DiffusionMode::CenteredBresenham => exact.round_nearest_ticks()?,
                };
                raw_ticks.push(tick_u64);
                if step < total_steps {
                    exact_positions.push(exact);
                }
            }
        }

        let mut points = Vec::with_capacity(total_steps);
        let tuplet_notes = config.ratio.tuplet_notes;
        for step in 0..total_steps {
            let tick = raw_ticks[step];
            let next_tick = raw_ticks[step + 1];
            let step_duration_ticks = next_tick.saturating_sub(tick);
            let exact_position = exact_positions[step];
            let (error_num, error_den) = exact_position.signed_offset_from(tick)?;
            let cycle_index = (step as u32) / tuplet_notes;
            let position_in_cycle = (step as u32) % tuplet_notes;
            let accent = config
                .accent_pattern
                .accent_for_position(position_in_cycle, tuplet_notes);
            points.push(GridPoint {
                step_index: step as u64,
                cycle_index,
                position_in_cycle,
                tick,
                step_duration_ticks,
                exact_position,
                error_num,
                error_den,
                accent,
                suggested_velocity: accent.suggested_velocity(),
            });
        }

        let actual_end_tick = if config.phase_offset.is_zero() {
            end_tick
        } else {
            raw_ticks[total_steps]
        };

        Ok(Self {
            ppqn: config.ppqn,
            ratio: config.ratio,
            base_unit_ticks: config.base_unit_ticks,
            origin_ticks: config.origin_ticks,
            cycle_span_ticks,
            total_span_ticks,
            end_tick: actual_end_tick,
            cycles: config.cycles,
            diffusion_mode: config.diffusion_mode,
            points,
        })
    }

    pub fn ppqn(&self) -> u32 {
        self.ppqn
    }

    pub fn ratio(&self) -> PolyrhythmRatio {
        self.ratio
    }

    pub fn base_unit_ticks(&self) -> u64 {
        self.base_unit_ticks
    }

    pub fn origin_ticks(&self) -> u64 {
        self.origin_ticks
    }

    pub fn cycle_span_ticks(&self) -> u64 {
        self.cycle_span_ticks
    }

    pub fn total_span_ticks(&self) -> u64 {
        self.total_span_ticks
    }

    pub fn end_tick(&self) -> u64 {
        self.end_tick
    }

    pub fn cycles(&self) -> u32 {
        self.cycles
    }

    pub fn diffusion_mode(&self) -> DiffusionMode {
        self.diffusion_mode
    }

    pub fn points(&self) -> &[GridPoint] {
        &self.points
    }

    pub fn cumulative_drift_at_end(&self) -> i64 {
        let sum_durations: u64 = self.points.iter().map(|p| p.step_duration_ticks).sum();
        let expected = i128::from(self.total_span_ticks);
        let actual = i128::from(sum_durations);
        (actual - expected) as i64
    }

    pub fn max_abs_error(&self) -> Result<RationalTicks, PolyrhythmGridError> {
        let mut max_err = RationalTicks::zero();
        for p in &self.points {
            let abs_num = p.error_num.unsigned_abs();
            let cur = RationalTicks::new(abs_num, p.error_den)?;
            if cur > max_err {
                max_err = cur;
            }
        }
        Ok(max_err)
    }

    pub fn accent_indices(&self, min_level: AccentLevel) -> Vec<usize> {
        self.points
            .iter()
            .enumerate()
            .filter_map(|(idx, p)| (p.accent >= min_level).then_some(idx))
            .collect()
    }

    pub fn downbeat_indices(&self) -> Vec<usize> {
        self.accent_indices(AccentLevel::CycleDownbeat)
    }

    pub fn quantize_tick(
        &self,
        input_tick: u64,
        policy: &QuantizePolicy,
    ) -> Result<QuantizeSnapResult, PolyrhythmGridError> {
        policy.validate()?;
        if self.points.is_empty() {
            return Err(PolyrhythmGridError::EmptyGrid);
        }

        let pos = self.points.partition_point(|p| p.tick < input_tick);
        let chosen_idx = if pos == 0 {
            0
        } else if pos >= self.points.len() {
            self.points.len() - 1
        } else {
            let left_idx = pos - 1;
            let right_idx = pos;
            let left_dist = input_tick.abs_diff(self.points[left_idx].tick);
            let right_dist = self.points[right_idx].tick.abs_diff(input_tick);
            match left_dist.cmp(&right_dist) {
                Ordering::Less => left_idx,
                Ordering::Greater => right_idx,
                Ordering::Equal => match policy.tie_break {
                    QuantizeTieBreak::PreferEarlier => left_idx,
                    QuantizeTieBreak::PreferLater => right_idx,
                    QuantizeTieBreak::PreferStrongerAccent => {
                        if self.points[right_idx].accent > self.points[left_idx].accent {
                            right_idx
                        } else {
                            left_idx
                        }
                    }
                },
            }
        };

        let target = self.points[chosen_idx];
        let distance = input_tick.abs_diff(target.tick);
        let within_window = match policy.max_window_ticks {
            Some(window) => distance <= window,
            None => true,
        };

        if !within_window || policy.strength_bps == 0 {
            return Ok(QuantizeSnapResult {
                original_tick: input_tick,
                snapped_tick: input_tick,
                target_grid_tick: target.tick,
                target_step_index: target.step_index,
                target_accent: target.accent,
                signed_offset_ticks: 0,
                within_window,
                applied: false,
            });
        }

        let delta = i128::from(target.tick) - i128::from(input_tick);
        let abs_delta = delta.unsigned_abs();
        let scaled = abs_delta
            .checked_mul(u128::from(policy.strength_bps))
            .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                context: "量化吸附强度缩放",
            })?;
        let denom = u128::from(MAX_QUANTIZE_STRENGTH_BPS);
        let rounded_step = (scaled + (denom / 2)) / denom;
        let step_u64 =
            u64::try_from(rounded_step).map_err(|_| PolyrhythmGridError::ArithmeticOverflow {
                context: "量化吸附位移转换",
            })?;

        let snapped_tick = if delta >= 0 {
            input_tick
                .checked_add(step_u64)
                .ok_or(PolyrhythmGridError::ArithmeticOverflow {
                    context: "正向吸附目标脉冲计算",
                })?
        } else {
            input_tick.saturating_sub(step_u64)
        };
        let signed_offset_ticks = (i128::from(snapped_tick) - i128::from(input_tick)) as i64;

        Ok(QuantizeSnapResult {
            original_tick: input_tick,
            snapped_tick,
            target_grid_tick: target.tick,
            target_step_index: target.step_index,
            target_accent: target.accent,
            signed_offset_ticks,
            within_window: true,
            applied: snapped_tick != input_tick || distance == 0,
        })
    }

    pub fn quantize_batch(
        &self,
        ticks: &[u64],
        policy: &QuantizePolicy,
    ) -> Result<Vec<QuantizeSnapResult>, PolyrhythmGridError> {
        policy.validate()?;
        let mut results = Vec::with_capacity(ticks.len());
        for &tick in ticks {
            results.push(self.quantize_tick(tick, policy)?);
        }
        Ok(results)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizeTieBreak {
    PreferEarlier,
    PreferLater,
    PreferStrongerAccent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizePolicy {
    pub strength_bps: u16,
    pub max_window_ticks: Option<u64>,
    pub tie_break: QuantizeTieBreak,
}

impl QuantizePolicy {
    pub fn hard_snap() -> Self {
        Self {
            strength_bps: MAX_QUANTIZE_STRENGTH_BPS,
            max_window_ticks: None,
            tie_break: QuantizeTieBreak::PreferStrongerAccent,
        }
    }

    pub fn validate(&self) -> Result<(), PolyrhythmGridError> {
        if self.strength_bps > MAX_QUANTIZE_STRENGTH_BPS {
            return Err(PolyrhythmGridError::InvalidQuantizeStrength {
                strength_bps: self.strength_bps,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizeSnapResult {
    pub original_tick: u64,
    pub snapped_tick: u64,
    pub target_grid_tick: u64,
    pub target_step_index: u64,
    pub target_accent: AccentLevel,
    pub signed_offset_ticks: i64,
    pub within_window: bool,
    pub applied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyrhythmTrackSpec {
    pub track_id: u32,
    pub ratio: PolyrhythmRatio,
    pub base_unit_ticks: u64,
    pub accent_pattern: AccentPatternSpec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackCycleSummary {
    pub track_id: u32,
    pub single_cycle_ticks: u64,
    pub cycles_in_super_cycle: u32,
    pub total_steps_in_super_cycle: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackStepHit {
    pub track_id: u32,
    pub step_index: u64,
    pub accent: AccentLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoincidencePoint {
    pub exact_position: RationalTicks,
    pub rounded_tick: u64,
    pub hits: Vec<TrackStepHit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiTrackPolyrhythmCycle {
    pub super_cycle_ticks: u64,
    pub pulse_subdivision_lcm: u128,
    pub track_summaries: Vec<TrackCycleSummary>,
    pub track_grids: BTreeMap<u32, PolyrhythmGridMap>,
    pub coincidences: Vec<CoincidencePoint>,
}

impl MultiTrackPolyrhythmCycle {
    pub fn compute(
        ppqn: u32,
        origin_ticks: u64,
        diffusion_mode: DiffusionMode,
        tracks: &[PolyrhythmTrackSpec],
    ) -> Result<Self, PolyrhythmGridError> {
        if ppqn == 0 || ppqn > MAX_PPQN {
            return Err(PolyrhythmGridError::InvalidPpqn { ppqn });
        }
        if tracks.is_empty() {
            return Err(PolyrhythmGridError::EmptyTrackList);
        }

        let mut seen_ids = BTreeMap::new();
        let mut super_cycle_u128 = 1u128;
        let mut pulse_subdivision_lcm = 1u128;

        for track in tracks {
            if seen_ids.insert(track.track_id, ()).is_some() {
                return Err(PolyrhythmGridError::DuplicateTrackId {
                    track_id: track.track_id,
                });
            }
            track.accent_pattern.validate()?;
            let span = track.ratio.cycle_span_ticks(track.base_unit_ticks)?;
            super_cycle_u128 = lcm_u128(super_cycle_u128, u128::from(span))?;
            pulse_subdivision_lcm = lcm_u128(
                pulse_subdivision_lcm,
                u128::from(track.ratio.tuplet_notes()),
            )?;
        }

        let super_cycle_ticks = u64::try_from(super_cycle_u128).map_err(|_| {
            PolyrhythmGridError::ArithmeticOverflow {
                context: "多轨最小公倍数总周期脉冲转换",
            }
        })?;

        let mut track_summaries = Vec::with_capacity(tracks.len());
        let mut track_grids = BTreeMap::new();
        let mut exact_map: BTreeMap<RationalTicks, Vec<TrackStepHit>> = BTreeMap::new();

        for track in tracks {
            let single_cycle_ticks = track.ratio.cycle_span_ticks(track.base_unit_ticks)?;
            let cycles_u64 = super_cycle_ticks / single_cycle_ticks;
            let cycles =
                u32::try_from(cycles_u64).map_err(|_| PolyrhythmGridError::ArithmeticOverflow {
                    context: "轨道在总周期内的循环次数转换",
                })?;
            let total_steps = cycles.checked_mul(track.ratio.tuplet_notes()).ok_or(
                PolyrhythmGridError::ArithmeticOverflow {
                    context: "轨道总步数计算",
                },
            )?;

            let cfg = PolyrhythmGridConfig {
                ppqn,
                ratio: track.ratio,
                base_unit_ticks: track.base_unit_ticks,
                origin_ticks,
                phase_offset: RationalTicks::zero(),
                cycles,
                diffusion_mode,
                accent_pattern: track.accent_pattern.clone(),
            };
            let grid = PolyrhythmGridMap::build(&cfg)?;

            for p in grid.points() {
                exact_map
                    .entry(p.exact_position)
                    .or_default()
                    .push(TrackStepHit {
                        track_id: track.track_id,
                        step_index: p.step_index,
                        accent: p.accent,
                    });
            }

            track_summaries.push(TrackCycleSummary {
                track_id: track.track_id,
                single_cycle_ticks,
                cycles_in_super_cycle: cycles,
                total_steps_in_super_cycle: total_steps,
            });
            track_grids.insert(track.track_id, grid);
        }

        let mut coincidences = Vec::new();
        for (exact_position, hits) in exact_map {
            if hits.len() >= 2 {
                let rounded_tick = exact_position.round_nearest_ticks()?;
                coincidences.push(CoincidencePoint {
                    exact_position,
                    rounded_tick,
                    hits,
                });
            }
        }

        Ok(Self {
            super_cycle_ticks,
            pulse_subdivision_lcm,
            track_summaries,
            track_grids,
            coincidences,
        })
    }
}
