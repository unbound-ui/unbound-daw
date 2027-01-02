use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQN: u32 = 960;
const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 1000.0;
const BPM_EPSILON: f64 = 1e-9;
const TIME_EPSILON: f64 = 1e-12;
const NEWTON_MAX_ITERS: usize = 48;

#[derive(Debug, Clone, PartialEq)]
pub enum TempoMapError {
    InvalidPpqn { value: u32 },
    InvalidBpm { value: f64 },
    InvalidSampleRate { value: u32 },
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidTick { tick: i64, reason: String },
    InvalidSeconds { seconds: f64 },
    InvalidBeat { beat: f64 },
    NonExactRationalConversion { num: i128, den: u64, ppqn: u32 },
    ZeroDenominator,
    PpqnMismatch { lhs: u32, rhs: u32 },
    MissingBaseTempoEvent,
    MissingBaseTimeSignature,
    ArithmeticOverflow { context: String },
    InvalidGridDivision { division: u32 },
    WarpAnchorNotFound { id: u64 },
    WarpAnchorConflict { reason: String },
    InsufficientWarpAnchors { count: usize },
    NewtonDiverged { target_seconds: f64, residual: f64 },
    MonotonicityViolation { detail: String },
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn { value } => {
                write!(f, "无效的每四分音符刻度数 PPQN：{value}，必须大于 0")
            }
            Self::InvalidBpm { value } => {
                write!(
                    f,
                    "无效的速度值 BPM：{value}，必须是 [{MIN_BPM}, {MAX_BPM}] 范围内的有限数值"
                )
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "无效的采样率：{value} Hz，必须大于 0")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的拍号：{numerator}/{denominator}，分子须大于 0 且分母须为 1..=64 的 2 的幂"
                )
            }
            Self::InvalidTick { tick, reason } => {
                write!(f, "无效的刻度位置 {tick}：{reason}")
            }
            Self::InvalidSeconds { seconds } => {
                write!(f, "无效的时间值：{seconds} 秒，必须为有限非负数")
            }
            Self::InvalidBeat { beat } => {
                write!(f, "无效的拍点值：{beat}，必须为有限非负数")
            }
            Self::NonExactRationalConversion { num, den, ppqn } => {
                write!(
                    f,
                    "有理数拍点 {num}/{den} 无法无损转换为 PPQN={ppqn} 的整数刻度"
                )
            }
            Self::ZeroDenominator => write!(f, "有理数分母不能为 0"),
            Self::PpqnMismatch { lhs, rhs } => {
                write!(f, "PPQN 分辨率不匹配：左值 {lhs} 与右值 {rhs}")
            }
            Self::MissingBaseTempoEvent => write!(f, "缺少 tick=0 处的初始速度事件"),
            Self::MissingBaseTimeSignature => write!(f, "缺少 tick=0 处的初始拍号事件"),
            Self::ArithmeticOverflow { context } => {
                write!(f, "有理数或刻度运算溢出：{context}")
            }
            Self::InvalidGridDivision { division } => {
                write!(f, "无效的网格细分值：{division}，必须大于 0")
            }
            Self::WarpAnchorNotFound { id } => {
                write!(f, "未找到编号为 {id} 的 Warp 锚点")
            }
            Self::WarpAnchorConflict { reason } => {
                write!(f, "Warp 锚点约束冲突：{reason}")
            }
            Self::InsufficientWarpAnchors { count } => {
                write!(f, "Warp 重算至少需要 2 个锚点，当前仅有 {count} 个")
            }
            Self::NewtonDiverged {
                target_seconds,
                residual,
            } => {
                write!(
                    f,
                    "牛顿反演未能收敛：目标时间 {target_seconds} 秒，残差 {residual}"
                )
            }
            Self::MonotonicityViolation { detail } => {
                write!(f, "时间映射单调性校验失败：{detail}")
            }
        }
    }
}

impl Error for TempoMapError {}

pub fn default_ppqn() -> u32 {
    DEFAULT_PPQN
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn lcm_u128(a: u128, b: u128) -> Result<u128, TempoMapError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u128(a, b);
    (a / g)
        .checked_mul(b)
        .ok_or_else(|| TempoMapError::ArithmeticOverflow {
            context: "计算最小公倍数时溢出".to_string(),
        })
}

fn validate_bpm(bpm: f64) -> Result<f64, TempoMapError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoMapError::InvalidBpm { value: bpm });
    }
    Ok(bpm)
}

fn validate_non_negative_seconds(seconds: f64) -> Result<f64, TempoMapError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoMapError::InvalidSeconds { seconds });
    }
    Ok(seconds)
}

fn validate_non_negative_beat(beat: f64) -> Result<f64, TempoMapError> {
    if !beat.is_finite() || beat < 0.0 {
        return Err(TempoMapError::InvalidBeat { beat });
    }
    Ok(beat)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BeatFraction {
    num: i128,
    den: u128,
}

impl BeatFraction {
    pub fn new(num: i128, den: u128) -> Result<Self, TempoMapError> {
        if den == 0 {
            return Err(TempoMapError::ZeroDenominator);
        }
        if num == 0 {
            return Ok(Self { num: 0, den: 1 });
        }
        let g = gcd_u128(num.unsigned_abs(), den);
        Ok(Self {
            num: num / (g as i128),
            den: den / g,
        })
    }

    pub fn from_ticks(ticks: i128, ppqn: u32) -> Result<Self, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        Self::new(ticks, u128::from(ppqn))
    }

    pub fn numerator(&self) -> i128 {
        self.num
    }

    pub fn denominator(&self) -> u128 {
        self.den
    }

    pub fn add(&self, other: &Self) -> Result<Self, TempoMapError> {
        let common = lcm_u128(self.den, other.den)?;
        let lhs_scale = (common / self.den) as i128;
        let rhs_scale = (common / other.den) as i128;
        let lhs_num =
            self.num
                .checked_mul(lhs_scale)
                .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                    context: "有理数加法左分子缩放溢出".to_string(),
                })?;
        let rhs_num =
            other
                .num
                .checked_mul(rhs_scale)
                .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                    context: "有理数加法右分子缩放溢出".to_string(),
                })?;
        let sum =
            lhs_num
                .checked_add(rhs_num)
                .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                    context: "有理数加法分子相加溢出".to_string(),
                })?;
        Self::new(sum, common)
    }

    pub fn sub(&self, other: &Self) -> Result<Self, TempoMapError> {
        let neg_num = other
            .num
            .checked_neg()
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "有理数减法取反溢出".to_string(),
            })?;
        let neg = Self {
            num: neg_num,
            den: other.den,
        };
        self.add(&neg)
    }

    pub fn mul(&self, other: &Self) -> Result<Self, TempoMapError> {
        let g1 = gcd_u128(self.num.unsigned_abs(), other.den);
        let g2 = gcd_u128(other.num.unsigned_abs(), self.den);
        let n1 = self.num / (g1 as i128);
        let n2 = other.num / (g2 as i128);
        let d1 = self.den / g2;
        let d2 = other.den / g1;
        let num = n1
            .checked_mul(n2)
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "有理数乘法分子溢出".to_string(),
            })?;
        let den = d1
            .checked_mul(d2)
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "有理数乘法分母溢出".to_string(),
            })?;
        Self::new(num, den)
    }

    pub fn div(&self, other: &Self) -> Result<Self, TempoMapError> {
        if other.num == 0 {
            return Err(TempoMapError::ZeroDenominator);
        }
        let sign = if other.num < 0 { -1i128 } else { 1i128 };
        let inv_num = (other.den as i128).checked_mul(sign).ok_or_else(|| {
            TempoMapError::ArithmeticOverflow {
                context: "有理数除法倒数溢出".to_string(),
            }
        })?;
        let inv_den = other.num.unsigned_abs();
        let inv = Self::new(inv_num, inv_den)?;
        self.mul(&inv)
    }

    pub fn to_exact_ticks(&self, ppqn: u32) -> Result<i128, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        let scaled = self.num.checked_mul(i128::from(ppqn)).ok_or_else(|| {
            TempoMapError::ArithmeticOverflow {
                context: "有理数拍点转刻度分子溢出".to_string(),
            }
        })?;
        let den_i128 = self.den as i128;
        if scaled % den_i128 != 0 {
            return Err(TempoMapError::NonExactRationalConversion {
                num: self.num,
                den: self.den as u64,
                ppqn,
            });
        }
        Ok(scaled / den_i128)
    }

    pub fn to_f64(&self) -> f64 {
        (self.num as f64) / (self.den as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalBeat {
    ticks: i128,
    ppqn: u32,
}

impl RationalBeat {
    pub fn new(ticks: i128, ppqn: u32) -> Result<Self, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        Ok(Self { ticks, ppqn })
    }

    pub fn from_whole_beats(beats: i64, ppqn: u32) -> Result<Self, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        let ticks = i128::from(beats)
            .checked_mul(i128::from(ppqn))
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "整拍转换为刻度时溢出".to_string(),
            })?;
        Ok(Self { ticks, ppqn })
    }

    pub fn from_exact_fraction(num: i128, den: u64, ppqn: u32) -> Result<Self, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        if den == 0 {
            return Err(TempoMapError::ZeroDenominator);
        }
        let frac = BeatFraction::new(num, u128::from(den))?;
        let ticks = frac.to_exact_ticks(ppqn)?;
        Ok(Self { ticks, ppqn })
    }

    pub fn from_fraction_rounded(
        num: i128,
        den: u64,
        ppqn: u32,
        mode: RoundingMode,
    ) -> Result<Self, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        if den == 0 {
            return Err(TempoMapError::ZeroDenominator);
        }
        let val = (num as f64) * (f64::from(ppqn)) / (den as f64);
        if !val.is_finite() {
            return Err(TempoMapError::ArithmeticOverflow {
                context: "有理数拍点舍入转换超出浮点有限范围".to_string(),
            });
        }
        let ticks = round_f64(val, mode) as i128;
        Ok(Self { ticks, ppqn })
    }

    pub fn ticks(&self) -> i128 {
        self.ticks
    }

    pub fn ppqn(&self) -> u32 {
        self.ppqn
    }

    pub fn to_fraction(&self) -> Result<BeatFraction, TempoMapError> {
        BeatFraction::from_ticks(self.ticks, self.ppqn)
    }

    pub fn to_ppqn_exact(&self, target_ppqn: u32) -> Result<Self, TempoMapError> {
        if target_ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: target_ppqn });
        }
        let frac = self.to_fraction()?;
        let new_ticks = frac.to_exact_ticks(target_ppqn)?;
        Ok(Self {
            ticks: new_ticks,
            ppqn: target_ppqn,
        })
    }

    pub fn add_same_ppqn(&self, other: &Self) -> Result<Self, TempoMapError> {
        if self.ppqn != other.ppqn {
            return Err(TempoMapError::PpqnMismatch {
                lhs: self.ppqn,
                rhs: other.ppqn,
            });
        }
        let ticks = self.ticks.checked_add(other.ticks).ok_or_else(|| {
            TempoMapError::ArithmeticOverflow {
                context: "同分辨率拍点相加溢出".to_string(),
            }
        })?;
        Ok(Self {
            ticks,
            ppqn: self.ppqn,
        })
    }

    pub fn sub_same_ppqn(&self, other: &Self) -> Result<Self, TempoMapError> {
        if self.ppqn != other.ppqn {
            return Err(TempoMapError::PpqnMismatch {
                lhs: self.ppqn,
                rhs: other.ppqn,
            });
        }
        let ticks = self.ticks.checked_sub(other.ticks).ok_or_else(|| {
            TempoMapError::ArithmeticOverflow {
                context: "同分辨率拍点相减溢出".to_string(),
            }
        })?;
        Ok(Self {
            ticks,
            ppqn: self.ppqn,
        })
    }

    pub fn cmp_exact(&self, other: &Self) -> Result<Ordering, TempoMapError> {
        let lhs = self
            .ticks
            .checked_mul(i128::from(other.ppqn))
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "拍点精确比较左项溢出".to_string(),
            })?;
        let rhs = other
            .ticks
            .checked_mul(i128::from(self.ppqn))
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "拍点精确比较右项溢出".to_string(),
            })?;
        Ok(lhs.cmp(&rhs))
    }

    pub fn to_f64(&self) -> f64 {
        (self.ticks as f64) / f64::from(self.ppqn)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    Nearest,
    Floor,
    Ceil,
}

fn round_f64(value: f64, mode: RoundingMode) -> i64 {
    match mode {
        RoundingMode::Nearest => value.round() as i64,
        RoundingMode::Floor => value.floor() as i64,
        RoundingMode::Ceil => value.ceil() as i64,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRate {
    hz: u32,
}

impl SampleRate {
    pub fn new(hz: u32) -> Result<Self, TempoMapError> {
        if hz == 0 {
            return Err(TempoMapError::InvalidSampleRate { value: hz });
        }
        Ok(Self { hz })
    }

    pub fn hz(&self) -> u32 {
        self.hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleFrame {
    index: i64,
}

impl SampleFrame {
    pub fn new(index: i64) -> Self {
        Self { index }
    }

    pub fn index(&self) -> i64 {
        self.index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoCurveKind {
    Step,
    Linear,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoEvent {
    pub tick: i64,
    pub bpm: f64,
    pub curve: TempoCurveKind,
}

impl TempoEvent {
    pub fn new(tick: i64, bpm: f64, curve: TempoCurveKind) -> Result<Self, TempoMapError> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick,
                reason: "速度事件刻度不能为负数".to_string(),
            });
        }
        let valid_bpm = validate_bpm(bpm)?;
        Ok(Self {
            tick,
            bpm: valid_bpm,
            curve,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    numerator: u16,
    denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TempoMapError> {
        let valid_den = denominator.is_power_of_two() && (1..=64).contains(&denominator);
        if numerator == 0 || !valid_den {
            return Err(TempoMapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(&self) -> u16 {
        self.numerator
    }

    pub fn denominator(&self) -> u16 {
        self.denominator
    }

    pub fn ticks_per_beat(&self, ppqn: u32) -> Result<i64, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        let scaled = i128::from(ppqn) * 4;
        let den = i128::from(self.denominator);
        if scaled % den != 0 {
            return Err(TempoMapError::NonExactRationalConversion {
                num: 4,
                den: u64::from(self.denominator),
                ppqn,
            });
        }
        let val = scaled / den;
        i64::try_from(val).map_err(|_| TempoMapError::ArithmeticOverflow {
            context: "每拍刻度数超出 i64 范围".to_string(),
        })
    }

    pub fn ticks_per_bar(&self, ppqn: u32) -> Result<i64, TempoMapError> {
        let per_beat = self.ticks_per_beat(ppqn)?;
        per_beat
            .checked_mul(i64::from(self.numerator))
            .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                context: "每小节刻度数超出 i64 范围".to_string(),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u16,
    pub tick: u32,
    pub numerator: u16,
    pub denominator: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewtonInversionReport {
    pub beat_offset: f64,
    pub iterations: usize,
    pub residual_seconds: f64,
    pub converged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSegment {
    pub start_tick: i64,
    pub end_tick: Option<i64>,
    pub start_beat: f64,
    pub beat_len: Option<f64>,
    pub start_seconds: f64,
    pub end_seconds: Option<f64>,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub curve: TempoCurveKind,
}

impl TempoSegment {
    pub fn bpm_at_offset(&self, offset_beats: f64) -> f64 {
        match (self.curve, self.beat_len) {
            (TempoCurveKind::Step, _) | (_, None) => self.start_bpm,
            (TempoCurveKind::Linear, Some(len)) => {
                if len <= TIME_EPSILON || (self.end_bpm - self.start_bpm).abs() <= BPM_EPSILON {
                    return self.start_bpm;
                }
                let ratio = (offset_beats / len).clamp(0.0, 1.0);
                self.start_bpm + (self.end_bpm - self.start_bpm) * ratio
            }
            (TempoCurveKind::Logarithmic, Some(len)) => {
                if len <= TIME_EPSILON || (self.end_bpm - self.start_bpm).abs() <= BPM_EPSILON {
                    return self.start_bpm;
                }
                let ratio = (offset_beats / len).clamp(0.0, 1.0);
                let alpha = (self.end_bpm / self.start_bpm).ln();
                self.start_bpm * (alpha * ratio).exp()
            }
        }
    }

    pub fn integrate_offset_beats(&self, offset_beats: f64) -> f64 {
        if offset_beats <= 0.0 {
            return 0.0;
        }
        match (self.curve, self.beat_len) {
            (TempoCurveKind::Step, _) | (_, None) => 60.0 * offset_beats / self.start_bpm,
            (TempoCurveKind::Linear, Some(len)) => {
                if len <= TIME_EPSILON {
                    return 0.0;
                }
                let delta_bpm = self.end_bpm - self.start_bpm;
                if delta_bpm.abs() <= BPM_EPSILON {
                    let k = delta_bpm / len;
                    let x = k * offset_beats / self.start_bpm;
                    return (60.0 * offset_beats / self.start_bpm)
                        * (1.0 - 0.5 * x + (x * x) / 3.0);
                }
                let k = delta_bpm / len;
                let end_at_u = (self.start_bpm + k * offset_beats).max(MIN_BPM * 0.5);
                (60.0 / k) * (end_at_u / self.start_bpm).ln()
            }
            (TempoCurveKind::Logarithmic, Some(len)) => {
                if len <= TIME_EPSILON {
                    return 0.0;
                }
                let delta_bpm = self.end_bpm - self.start_bpm;
                let alpha = (self.end_bpm / self.start_bpm).ln() / len;
                if delta_bpm.abs() <= BPM_EPSILON || alpha.abs() <= BPM_EPSILON {
                    let x = alpha * offset_beats;
                    return (60.0 * offset_beats / self.start_bpm)
                        * (1.0 - 0.5 * x + (x * x) / 6.0);
                }
                (60.0 / (self.start_bpm * alpha)) * (1.0 - (-alpha * offset_beats).exp())
            }
        }
    }

    pub fn invert_delta_seconds_analytic(&self, delta_seconds: f64) -> f64 {
        if delta_seconds <= 0.0 {
            return 0.0;
        }
        match (self.curve, self.beat_len) {
            (TempoCurveKind::Step, _) | (_, None) => delta_seconds * self.start_bpm / 60.0,
            (TempoCurveKind::Linear, Some(len)) => {
                if len <= TIME_EPSILON {
                    return 0.0;
                }
                let delta_bpm = self.end_bpm - self.start_bpm;
                if delta_bpm.abs() <= BPM_EPSILON {
                    return (delta_seconds * self.start_bpm / 60.0).clamp(0.0, len);
                }
                let k = delta_bpm / len;
                let exponent = (k * delta_seconds / 60.0).clamp(-50.0, 50.0);
                let u = (self.start_bpm / k) * (exponent.exp() - 1.0);
                u.clamp(0.0, len)
            }
            (TempoCurveKind::Logarithmic, Some(len)) => {
                if len <= TIME_EPSILON {
                    return 0.0;
                }
                let delta_bpm = self.end_bpm - self.start_bpm;
                let alpha = (self.end_bpm / self.start_bpm).ln() / len;
                if delta_bpm.abs() <= BPM_EPSILON || alpha.abs() <= BPM_EPSILON {
                    return (delta_seconds * self.start_bpm / 60.0).clamp(0.0, len);
                }
                let inner = (1.0 - (self.start_bpm * alpha * delta_seconds / 60.0)).max(1e-15);
                let u = -inner.ln() / alpha;
                u.clamp(0.0, len)
            }
        }
    }

    pub fn invert_delta_seconds_newton(
        &self,
        delta_seconds: f64,
    ) -> Result<NewtonInversionReport, TempoMapError> {
        let target = validate_non_negative_seconds(delta_seconds)?;
        if target == 0.0 {
            return Ok(NewtonInversionReport {
                beat_offset: 0.0,
                iterations: 0,
                residual_seconds: 0.0,
                converged: true,
            });
        }
        let max_beat = match self.beat_len {
            Some(len) => len,
            None => {
                let u = target * self.start_bpm / 60.0;
                let res = self.integrate_offset_beats(u) - target;
                return Ok(NewtonInversionReport {
                    beat_offset: u,
                    iterations: 1,
                    residual_seconds: res,
                    converged: res.abs() <= TIME_EPSILON * (1.0 + target),
                });
            }
        };
        let mut lo = 0.0;
        let mut hi = max_beat;
        let mut u = self.invert_delta_seconds_analytic(target).clamp(lo, hi);
        let tol = TIME_EPSILON * (1.0 + target);
        for iter in 1..=NEWTON_MAX_ITERS {
            let f_val = self.integrate_offset_beats(u) - target;
            if f_val.abs() <= tol {
                return Ok(NewtonInversionReport {
                    beat_offset: u,
                    iterations: iter,
                    residual_seconds: f_val,
                    converged: true,
                });
            }
            if f_val < 0.0 {
                lo = u;
            } else {
                hi = u;
            }
            let bpm = self.bpm_at_offset(u);
            let deriv = 60.0 / bpm;
            let candidate = if deriv.is_finite() && deriv > 0.0 {
                u - f_val / deriv
            } else {
                0.5 * (lo + hi)
            };
            if candidate > lo && candidate < hi {
                u = candidate;
            } else {
                u = 0.5 * (lo + hi);
            }
        }
        let final_residual = self.integrate_offset_beats(u) - target;
        if final_residual.abs() <= tol * 100.0 {
            return Ok(NewtonInversionReport {
                beat_offset: u,
                iterations: NEWTON_MAX_ITERS,
                residual_seconds: final_residual,
                converged: true,
            });
        }
        Err(TempoMapError::NewtonDiverged {
            target_seconds: target,
            residual: final_residual,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpAnchor {
    pub id: u64,
    pub musical_tick: i64,
    pub target_seconds: f64,
    pub locked: bool,
}

impl WarpAnchor {
    pub fn new(
        id: u64,
        musical_tick: i64,
        target_seconds: f64,
        locked: bool,
    ) -> Result<Self, TempoMapError> {
        if musical_tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick: musical_tick,
                reason: "Warp 锚点刻度不能为负数".to_string(),
            });
        }
        let valid_seconds = validate_non_negative_seconds(target_seconds)?;
        Ok(Self {
            id,
            musical_tick,
            target_seconds: valid_seconds,
            locked,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpRecalculationReport {
    pub segment_count: usize,
    pub derived_bpms: Vec<f64>,
    pub max_anchor_error_seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotonicityReport {
    pub checked_points: usize,
    pub max_roundtrip_beat_error: f64,
    pub max_roundtrip_seconds_error: f64,
    pub is_strictly_monotonic: bool,
}

#[derive(Debug, Clone)]
pub struct TempoMap {
    ppqn: u32,
    sample_rate: SampleRate,
    events: BTreeMap<i64, TempoEvent>,
    segments: Vec<TempoSegment>,
    time_signatures: BTreeMap<i64, TimeSignature>,
    warp_anchors: BTreeMap<u64, WarpAnchor>,
}

impl TempoMap {
    pub fn new(
        ppqn: u32,
        sample_rate: SampleRate,
        initial_bpm: f64,
        initial_time_sig: TimeSignature,
    ) -> Result<Self, TempoMapError> {
        if ppqn == 0 {
            return Err(TempoMapError::InvalidPpqn { value: ppqn });
        }
        let base_event = TempoEvent::new(0, initial_bpm, TempoCurveKind::Step)?;
        let mut events = BTreeMap::new();
        events.insert(0, base_event);
        let mut time_signatures = BTreeMap::new();
        time_signatures.insert(0, initial_time_sig);
        let mut map = Self {
            ppqn,
            sample_rate,
            events,
            segments: Vec::new(),
            time_signatures,
            warp_anchors: BTreeMap::new(),
        };
        map.rebuild_segments()?;
        Ok(map)
    }

    pub fn ppqn(&self) -> u32 {
        self.ppqn
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn events(&self) -> &BTreeMap<i64, TempoEvent> {
        &self.events
    }

    pub fn time_signatures(&self) -> &BTreeMap<i64, TimeSignature> {
        &self.time_signatures
    }

    pub fn warp_anchors(&self) -> &BTreeMap<u64, WarpAnchor> {
        &self.warp_anchors
    }

    pub fn set_tempo_event(&mut self, event: TempoEvent) -> Result<(), TempoMapError> {
        validate_bpm(event.bpm)?;
        if event.tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick: event.tick,
                reason: "速度事件刻度不能为负数".to_string(),
            });
        }
        self.events.insert(event.tick, event);
        self.rebuild_segments()
    }

    pub fn remove_tempo_event(&mut self, tick: i64) -> Result<(), TempoMapError> {
        if tick == 0 {
            return Err(TempoMapError::MissingBaseTempoEvent);
        }
        self.events.remove(&tick);
        self.rebuild_segments()
    }

    pub fn set_time_signature(
        &mut self,
        tick: i64,
        sig: TimeSignature,
    ) -> Result<(), TempoMapError> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick,
                reason: "拍号变更刻度不能为负数".to_string(),
            });
        }
        self.time_signatures.insert(tick, sig);
        Ok(())
    }

    fn rebuild_segments(&mut self) -> Result<(), TempoMapError> {
        if !self.events.contains_key(&0) {
            return Err(TempoMapError::MissingBaseTempoEvent);
        }
        let ordered: Vec<TempoEvent> = self.events.values().copied().collect();
        let mut segments = Vec::with_capacity(ordered.len());
        let mut acc_seconds = 0.0;
        let ppqn_f = f64::from(self.ppqn);

        for idx in 0..ordered.len() {
            let cur = ordered[idx];
            let start_beat = (cur.tick as f64) / ppqn_f;
            if idx + 1 < ordered.len() {
                let next = ordered[idx + 1];
                let beat_len = ((next.tick - cur.tick) as f64) / ppqn_f;
                let end_bpm = match cur.curve {
                    TempoCurveKind::Step => cur.bpm,
                    TempoCurveKind::Linear | TempoCurveKind::Logarithmic => next.bpm,
                };
                let seg = TempoSegment {
                    start_tick: cur.tick,
                    end_tick: Some(next.tick),
                    start_beat,
                    beat_len: Some(beat_len),
                    start_seconds: acc_seconds,
                    end_seconds: None,
                    start_bpm: cur.bpm,
                    end_bpm,
                    curve: cur.curve,
                };
                let dur = seg.integrate_offset_beats(beat_len);
                let end_seconds = acc_seconds + dur;
                segments.push(TempoSegment {
                    end_seconds: Some(end_seconds),
                    ..seg
                });
                acc_seconds = end_seconds;
            } else {
                segments.push(TempoSegment {
                    start_tick: cur.tick,
                    end_tick: None,
                    start_beat,
                    beat_len: None,
                    start_seconds: acc_seconds,
                    end_seconds: None,
                    start_bpm: cur.bpm,
                    end_bpm: cur.bpm,
                    curve: TempoCurveKind::Step,
                });
            }
        }

        self.segments = segments;
        Ok(())
    }

    fn find_segment_for_beat(&self, beat: f64) -> Result<&TempoSegment, TempoMapError> {
        if self.segments.is_empty() {
            return Err(TempoMapError::MissingBaseTempoEvent);
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_beat <= beat)
            .saturating_sub(1);
        Ok(&self.segments[idx])
    }

    fn find_segment_for_seconds(&self, seconds: f64) -> Result<&TempoSegment, TempoMapError> {
        if self.segments.is_empty() {
            return Err(TempoMapError::MissingBaseTempoEvent);
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_seconds <= seconds)
            .saturating_sub(1);
        Ok(&self.segments[idx])
    }

    pub fn beats_to_seconds(&self, beat: f64) -> Result<f64, TempoMapError> {
        let valid_beat = validate_non_negative_beat(beat)?;
        let seg = self.find_segment_for_beat(valid_beat)?;
        let offset = (valid_beat - seg.start_beat).max(0.0);
        Ok(seg.start_seconds + seg.integrate_offset_beats(offset))
    }

    pub fn tick_to_seconds(&self, tick: i64) -> Result<f64, TempoMapError> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick,
                reason: "刻度不能为负数".to_string(),
            });
        }
        let beat = (tick as f64) / f64::from(self.ppqn);
        self.beats_to_seconds(beat)
    }

    pub fn rational_beat_to_seconds(&self, beat: RationalBeat) -> Result<f64, TempoMapError> {
        if beat.ticks() < 0 {
            return Err(TempoMapError::InvalidBeat {
                beat: beat.to_f64(),
            });
        }
        self.beats_to_seconds(beat.to_f64())
    }

    pub fn seconds_to_beats(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let valid_seconds = validate_non_negative_seconds(seconds)?;
        let seg = self.find_segment_for_seconds(valid_seconds)?;
        let delta = (valid_seconds - seg.start_seconds).max(0.0);
        let report = seg.invert_delta_seconds_newton(delta)?;
        Ok(seg.start_beat + report.beat_offset)
    }

    pub fn seconds_to_tick(
        &self,
        seconds: f64,
        rounding: RoundingMode,
    ) -> Result<i64, TempoMapError> {
        let beats = self.seconds_to_beats(seconds)?;
        Ok(round_f64(beats * f64::from(self.ppqn), rounding))
    }

    pub fn seconds_to_rational_beat(
        &self,
        seconds: f64,
        rounding: RoundingMode,
    ) -> Result<RationalBeat, TempoMapError> {
        let tick = self.seconds_to_tick(seconds, rounding)?;
        RationalBeat::new(i128::from(tick), self.ppqn)
    }

    pub fn seconds_to_sample_frame(
        &self,
        seconds: f64,
        rounding: RoundingMode,
    ) -> Result<SampleFrame, TempoMapError> {
        let valid = validate_non_negative_seconds(seconds)?;
        let frames = valid * f64::from(self.sample_rate.hz());
        if !frames.is_finite() {
            return Err(TempoMapError::ArithmeticOverflow {
                context: "秒数转采样帧超出有限范围".to_string(),
            });
        }
        Ok(SampleFrame::new(round_f64(frames, rounding)))
    }

    pub fn sample_frame_to_seconds(&self, frame: SampleFrame) -> Result<f64, TempoMapError> {
        if frame.index() < 0 {
            return Err(TempoMapError::InvalidSeconds {
                seconds: (frame.index() as f64) / f64::from(self.sample_rate.hz()),
            });
        }
        Ok((frame.index() as f64) / f64::from(self.sample_rate.hz()))
    }

    pub fn beat_to_sample_frame(
        &self,
        beat: f64,
        rounding: RoundingMode,
    ) -> Result<SampleFrame, TempoMapError> {
        let seconds = self.beats_to_seconds(beat)?;
        self.seconds_to_sample_frame(seconds, rounding)
    }

    pub fn sample_frame_to_beat(&self, frame: SampleFrame) -> Result<f64, TempoMapError> {
        let seconds = self.sample_frame_to_seconds(frame)?;
        self.seconds_to_beats(seconds)
    }

    pub fn tick_to_sample_frame(
        &self,
        tick: i64,
        rounding: RoundingMode,
    ) -> Result<SampleFrame, TempoMapError> {
        let seconds = self.tick_to_seconds(tick)?;
        self.seconds_to_sample_frame(seconds, rounding)
    }

    pub fn sample_frame_to_tick(
        &self,
        frame: SampleFrame,
        rounding: RoundingMode,
    ) -> Result<i64, TempoMapError> {
        let seconds = self.sample_frame_to_seconds(frame)?;
        self.seconds_to_tick(seconds, rounding)
    }

    pub fn instantaneous_bpm_at_tick(&self, tick: i64) -> Result<f64, TempoMapError> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick,
                reason: "刻度不能为负数".to_string(),
            });
        }
        let beat = (tick as f64) / f64::from(self.ppqn);
        let seg = self.find_segment_for_beat(beat)?;
        Ok(seg.bpm_at_offset((beat - seg.start_beat).max(0.0)))
    }

    pub fn tick_to_bar_beat_tick(&self, tick: i64) -> Result<BarBeatTick, TempoMapError> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick,
                reason: "刻度不能为负数".to_string(),
            });
        }
        if !self.time_signatures.contains_key(&0) {
            return Err(TempoMapError::MissingBaseTimeSignature);
        }
        let entries: Vec<(i64, TimeSignature)> =
            self.time_signatures.iter().map(|(&k, &v)| (k, v)).collect();
        let mut current_bar: u64 = 1;
        for idx in 0..entries.len() {
            let (start_tick, sig) = entries[idx];
            let next_tick = if idx + 1 < entries.len() {
                Some(entries[idx + 1].0)
            } else {
                None
            };
            let ticks_per_bar = sig.ticks_per_bar(self.ppqn)?;
            let ticks_per_beat = sig.ticks_per_beat(self.ppqn)?;
            if let Some(nt) = next_tick
                && tick >= nt
            {
                let span = nt - start_tick;
                let bars_in_span = (span + ticks_per_bar - 1) / ticks_per_bar;
                current_bar += bars_in_span as u64;
                continue;
            }
            let rel = tick - start_tick;
            let bar_offset = (rel / ticks_per_bar) as u64;
            let in_bar = rel % ticks_per_bar;
            let beat_offset = (in_bar / ticks_per_beat) as u16;
            let tick_in_beat = (in_bar % ticks_per_beat) as u32;
            return Ok(BarBeatTick {
                bar: current_bar + bar_offset,
                beat: beat_offset + 1,
                tick: tick_in_beat,
                numerator: sig.numerator(),
                denominator: sig.denominator(),
            });
        }
        Err(TempoMapError::MissingBaseTimeSignature)
    }

    pub fn bar_beat_tick_to_tick(&self, bbt: &BarBeatTick) -> Result<i64, TempoMapError> {
        if bbt.bar == 0 || bbt.beat == 0 {
            return Err(TempoMapError::InvalidTick {
                tick: -1,
                reason: "小节号与拍号索引必须从 1 开始".to_string(),
            });
        }
        if !self.time_signatures.contains_key(&0) {
            return Err(TempoMapError::MissingBaseTimeSignature);
        }
        let entries: Vec<(i64, TimeSignature)> =
            self.time_signatures.iter().map(|(&k, &v)| (k, v)).collect();
        let mut current_bar: u64 = 1;
        for idx in 0..entries.len() {
            let (start_tick, sig) = entries[idx];
            let next_tick = if idx + 1 < entries.len() {
                Some(entries[idx + 1].0)
            } else {
                None
            };
            let ticks_per_bar = sig.ticks_per_bar(self.ppqn)?;
            let ticks_per_beat = sig.ticks_per_beat(self.ppqn)?;
            if let Some(nt) = next_tick {
                let span = nt - start_tick;
                let bars_in_span = ((span + ticks_per_bar - 1) / ticks_per_bar) as u64;
                if bbt.bar >= current_bar + bars_in_span {
                    current_bar += bars_in_span;
                    continue;
                }
            }
            if bbt.beat > sig.numerator() {
                return Err(TempoMapError::InvalidTick {
                    tick: -1,
                    reason: format!(
                        "第 {} 小节的拍数 {} 超出当前拍号分子 {}",
                        bbt.bar,
                        bbt.beat,
                        sig.numerator()
                    ),
                });
            }
            let bar_offset = (bbt.bar - current_bar) as i64;
            let beat_offset = i64::from(bbt.beat - 1);
            let total = start_tick
                .checked_add(bar_offset * ticks_per_bar)
                .and_then(|v| v.checked_add(beat_offset * ticks_per_beat))
                .and_then(|v| v.checked_add(i64::from(bbt.tick)))
                .ok_or_else(|| TempoMapError::ArithmeticOverflow {
                    context: "小节拍点转刻度溢出".to_string(),
                })?;
            return Ok(total);
        }
        Err(TempoMapError::MissingBaseTimeSignature)
    }

    pub fn snap_tick_to_grid(
        &self,
        tick: i64,
        division_per_quarter: u32,
        mode: RoundingMode,
    ) -> Result<i64, TempoMapError> {
        if tick < 0 {
            return Err(TempoMapError::InvalidTick {
                tick,
                reason: "待对齐刻度不能为负数".to_string(),
            });
        }
        if division_per_quarter == 0 {
            return Err(TempoMapError::InvalidGridDivision {
                division: division_per_quarter,
            });
        }
        let step = f64::from(self.ppqn) / f64::from(division_per_quarter);
        let snapped_idx = round_f64((tick as f64) / step, mode);
        Ok((snapped_idx as f64 * step).round() as i64)
    }

    pub fn recalculate_from_warp_anchors(
        &mut self,
        anchors: &[WarpAnchor],
    ) -> Result<WarpRecalculationReport, TempoMapError> {
        if anchors.len() < 2 {
            return Err(TempoMapError::InsufficientWarpAnchors {
                count: anchors.len(),
            });
        }
        let mut sorted = anchors.to_vec();
        sorted.sort_by_key(|a| a.musical_tick);
        let mut seen_ids = BTreeSet::new();
        for anchor in &sorted {
            if anchor.musical_tick < 0 {
                return Err(TempoMapError::InvalidTick {
                    tick: anchor.musical_tick,
                    reason: "Warp 锚点刻度不能为负数".to_string(),
                });
            }
            validate_non_negative_seconds(anchor.target_seconds)?;
            if !seen_ids.insert(anchor.id) {
                return Err(TempoMapError::WarpAnchorConflict {
                    reason: format!("存在重复的 Warp 锚点 ID：{}", anchor.id),
                });
            }
        }
        for pair in sorted.windows(2) {
            if pair[1].musical_tick <= pair[0].musical_tick {
                return Err(TempoMapError::WarpAnchorConflict {
                    reason: format!(
                        "Warp 锚点刻度必须严格递增：{} >= {}",
                        pair[0].musical_tick, pair[1].musical_tick
                    ),
                });
            }
            if pair[1].target_seconds <= pair[0].target_seconds {
                return Err(TempoMapError::WarpAnchorConflict {
                    reason: format!(
                        "Warp 锚点目标时间必须严格递增：{} >= {}",
                        pair[0].target_seconds, pair[1].target_seconds
                    ),
                });
            }
        }
        let ppqn_f = f64::from(self.ppqn);
        let mut new_events = BTreeMap::new();
        let mut derived_bpms = Vec::with_capacity(sorted.len() - 1);
        for pair in sorted.windows(2) {
            let delta_beats = ((pair[1].musical_tick - pair[0].musical_tick) as f64) / ppqn_f;
            let delta_seconds = pair[1].target_seconds - pair[0].target_seconds;
            let bpm = validate_bpm(60.0 * delta_beats / delta_seconds)?;
            derived_bpms.push(bpm);
            new_events.insert(
                pair[0].musical_tick,
                TempoEvent::new(pair[0].musical_tick, bpm, TempoCurveKind::Step)?,
            );
        }
        let last_bpm = derived_bpms[derived_bpms.len() - 1];
        let last_tick = sorted[sorted.len() - 1].musical_tick;
        new_events.insert(
            last_tick,
            TempoEvent::new(last_tick, last_bpm, TempoCurveKind::Step)?,
        );
        if sorted[0].musical_tick > 0 {
            let first_bpm = derived_bpms[0];
            new_events.insert(0, TempoEvent::new(0, first_bpm, TempoCurveKind::Step)?);
        }
        let base_offset = sorted[0].target_seconds
            - ((sorted[0].musical_tick as f64) / ppqn_f) * 60.0 / derived_bpms[0];
        let mut new_anchors = BTreeMap::new();
        for a in &sorted {
            new_anchors.insert(a.id, *a);
        }
        self.events = new_events;
        self.warp_anchors = new_anchors;
        self.rebuild_segments()?;

        let mut max_err = 0.0f64;
        for a in &sorted {
            let actual = self.tick_to_seconds(a.musical_tick)?;
            let ref_rel = if sorted[0].musical_tick == 0 && sorted[0].target_seconds == 0.0 {
                a.target_seconds
            } else {
                a.target_seconds - base_offset.max(0.0)
            };
            let err = (actual - ref_rel).abs();
            if err > max_err {
                max_err = err;
            }
        }

        Ok(WarpRecalculationReport {
            segment_count: self.segments.len(),
            derived_bpms,
            max_anchor_error_seconds: max_err,
        })
    }

    pub fn apply_warp_anchor_drag(
        &mut self,
        anchor_id: u64,
        new_target_seconds: f64,
    ) -> Result<WarpRecalculationReport, TempoMapError> {
        let mut updated: Vec<WarpAnchor> = self.warp_anchors.values().copied().collect();
        let pos = updated
            .iter()
            .position(|a| a.id == anchor_id)
            .ok_or(TempoMapError::WarpAnchorNotFound { id: anchor_id })?;
        if updated[pos].locked {
            return Err(TempoMapError::WarpAnchorConflict {
                reason: format!("Warp 锚点 {anchor_id} 已锁定，禁止拖动"),
            });
        }
        updated[pos].target_seconds = validate_non_negative_seconds(new_target_seconds)?;
        self.recalculate_from_warp_anchors(&updated)
    }

    pub fn verify_monotonicity(&self, ticks: &[i64]) -> Result<MonotonicityReport, TempoMapError> {
        if ticks.is_empty() {
            return Ok(MonotonicityReport {
                checked_points: 0,
                max_roundtrip_beat_error: 0.0,
                max_roundtrip_seconds_error: 0.0,
                is_strictly_monotonic: true,
            });
        }
        let mut sorted = ticks.to_vec();
        sorted.sort();
        sorted.dedup();
        let mut prev_seconds = -1.0f64;
        let mut prev_beat = -1.0f64;
        let mut max_beat_err = 0.0f64;
        let mut max_sec_err = 0.0f64;
        for &t in &sorted {
            let b = (t as f64) / f64::from(self.ppqn);
            let s = self.beats_to_seconds(b)?;
            let b_back = self.seconds_to_beats(s)?;
            let s_back = self.beats_to_seconds(b_back)?;
            if s <= prev_seconds || b_back <= prev_beat {
                return Err(TempoMapError::MonotonicityViolation {
                    detail: format!("在 tick={t} 处检测到非严格单调递增"),
                });
            }
            prev_seconds = s;
            prev_beat = b_back;
            max_beat_err = max_beat_err.max((b_back - b).abs());
            max_sec_err = max_sec_err.max((s_back - s).abs());
        }
        Ok(MonotonicityReport {
            checked_points: sorted.len(),
            max_roundtrip_beat_error: max_beat_err,
            max_roundtrip_seconds_error: max_sec_err,
            is_strictly_monotonic: true,
        })
    }
}

#[cfg(test)]
mod tests;
