use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_MACROS: usize = 64;
const DEFAULT_MAX_TARGETS_PER_MACRO: usize = 128;
const MAX_DEADZONE: f64 = 0.45;
const MIN_POWER_EXPONENT: f64 = 0.05;
const MAX_POWER_EXPONENT: f64 = 20.0;
const MIN_LOG_BASE: f64 = 1.0001;
const MAX_LOG_BASE: f64 = 1000.0;
const MAX_SCURVE_TENSION: f64 = 0.95;
const MIN_SIGMOID_STEEPNESS: f64 = 0.5;
const MAX_SIGMOID_STEEPNESS: f64 = 20.0;
const MIN_SIGMOID_MIDPOINT: f64 = 0.05;
const MAX_SIGMOID_MIDPOINT: f64 = 0.95;
const MIN_QUANTIZED_STEPS: u32 = 2;
const MAX_QUANTIZED_STEPS: u32 = 256;
const CURVE_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroMapError {
    EmptyId { field: &'static str },
    NonFiniteValue { field: &'static str },
    OutOfUnitRange { field: &'static str, value: f64 },
    InvalidCurveParameter { field: &'static str, value: f64 },
    InvalidStepCount { steps: u32 },
    InvalidTolerance { value: f64 },
    InvalidPhysicalRange { min: f64, max: f64 },
    DuplicateMacroId { macro_id: String },
    DuplicateTargetSlot { macro_id: String, target_id: String },
    MacroNotFound { macro_id: String },
    TargetNotFound { macro_id: String, target_id: String },
    TooManyMacros { limit: usize },
    TooManyTargets { macro_id: String, limit: usize },
    NonInvertibleCurve { reason: &'static str },
    MacroLocked { macro_id: String },
    InvalidSampleCount { count: usize },
}

impl fmt::Display for MacroMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { field } => write!(f, "字段「{field}」不能为空"),
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」包含非有限数值（NaN 或无穷大）")
            }
            Self::OutOfUnitRange { field, value } => {
                write!(f, "字段「{field}」的值 {value} 超出归一化区间 [0.0, 1.0]")
            }
            Self::InvalidCurveParameter { field, value } => {
                write!(f, "曲线参数「{field}」的值 {value} 不在有效范围内")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "量化阶梯数 {steps} 无效，必须位于 [2, 256] 区间")
            }
            Self::InvalidTolerance { value } => {
                write!(f, "拾取容差 {value} 无效，必须为 [0.0, 0.5] 内的有限值")
            }
            Self::InvalidPhysicalRange { min, max } => {
                write!(
                    f,
                    "物理量区间 [{min}, {max}] 无效，必须满足有限且 min < max"
                )
            }
            Self::DuplicateMacroId { macro_id } => {
                write!(f, "宏旋钮标识「{macro_id}」已存在，禁止重复注册")
            }
            Self::DuplicateTargetSlot {
                macro_id,
                target_id,
            } => {
                write!(f, "宏旋钮「{macro_id}」已绑定目标参数「{target_id}」")
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "未找到标识为「{macro_id}」的宏旋钮")
            }
            Self::TargetNotFound {
                macro_id,
                target_id,
            } => {
                write!(f, "宏旋钮「{macro_id}」下未找到目标参数「{target_id}」")
            }
            Self::TooManyMacros { limit } => {
                write!(f, "宏旋钮数量超过上限 {limit}")
            }
            Self::TooManyTargets { macro_id, limit } => {
                write!(f, "宏旋钮「{macro_id}」绑定的目标参数数量超过上限 {limit}")
            }
            Self::NonInvertibleCurve { reason } => {
                write!(f, "当前映射不可逆：{reason}")
            }
            Self::MacroLocked { macro_id } => {
                write!(f, "宏旋钮「{macro_id}」已锁定，拒绝修改数值")
            }
            Self::InvalidSampleCount { count } => {
                write!(f, "曲线采样点数 {count} 无效，至少需要 2 个采样点")
            }
        }
    }
}

impl Error for MacroMapError {}

fn check_finite(field: &'static str, value: f64) -> Result<f64, MacroMapError> {
    if !value.is_finite() {
        return Err(MacroMapError::NonFiniteValue { field });
    }
    Ok(value)
}

fn check_unit(field: &'static str, value: f64) -> Result<f64, MacroMapError> {
    let checked = check_finite(field, value)?;
    if !(0.0..=1.0).contains(&checked) {
        return Err(MacroMapError::OutOfUnitRange {
            field,
            value: checked,
        });
    }
    Ok(checked)
}

fn check_non_empty<'a>(field: &'static str, value: &'a str) -> Result<&'a str, MacroMapError> {
    if value.trim().is_empty() {
        return Err(MacroMapError::EmptyId { field });
    }
    Ok(value)
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RangeDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetRange {
    low: f64,
    high: f64,
    direction: RangeDirection,
}

impl TargetRange {
    pub fn new(low: f64, high: f64, direction: RangeDirection) -> Result<Self, MacroMapError> {
        let low = check_unit("目标下界", low)?;
        let high = check_unit("目标上界", high)?;
        let (norm_low, norm_high) = if low <= high {
            (low, high)
        } else {
            return Err(MacroMapError::InvalidPhysicalRange {
                min: low,
                max: high,
            });
        };
        Ok(Self {
            low: norm_low,
            high: norm_high,
            direction,
        })
    }

    pub fn from_endpoints(start: f64, end: f64) -> Result<Self, MacroMapError> {
        let start = check_unit("映射起点", start)?;
        let end = check_unit("映射终点", end)?;
        if start <= end {
            Ok(Self {
                low: start,
                high: end,
                direction: RangeDirection::Forward,
            })
        } else {
            Ok(Self {
                low: end,
                high: start,
                direction: RangeDirection::Reverse,
            })
        }
    }

    pub fn full_forward() -> Self {
        Self {
            low: 0.0,
            high: 1.0,
            direction: RangeDirection::Forward,
        }
    }

    pub fn full_reverse() -> Self {
        Self {
            low: 0.0,
            high: 1.0,
            direction: RangeDirection::Reverse,
        }
    }

    pub fn low(&self) -> f64 {
        self.low
    }

    pub fn high(&self) -> f64 {
        self.high
    }

    pub fn direction(&self) -> RangeDirection {
        self.direction
    }

    pub fn start(&self) -> f64 {
        match self.direction {
            RangeDirection::Forward => self.low,
            RangeDirection::Reverse => self.high,
        }
    }

    pub fn end(&self) -> f64 {
        match self.direction {
            RangeDirection::Forward => self.high,
            RangeDirection::Reverse => self.low,
        }
    }

    pub fn span(&self) -> f64 {
        self.high - self.low
    }

    pub fn midpoint(&self) -> f64 {
        0.5 * (self.low + self.high)
    }

    pub fn is_inverted(&self) -> bool {
        self.direction == RangeDirection::Reverse
    }

    pub fn is_constant(&self) -> bool {
        (self.high - self.low).abs() <= f64::EPSILON
    }

    pub fn reversed(&self) -> Self {
        let direction = match self.direction {
            RangeDirection::Forward => RangeDirection::Reverse,
            RangeDirection::Reverse => RangeDirection::Forward,
        };
        Self {
            low: self.low,
            high: self.high,
            direction,
        }
    }

    pub fn map_unit(&self, u: f64) -> Result<f64, MacroMapError> {
        let u = check_unit("曲线输出", u)?;
        let raw = self.start() + (self.end() - self.start()) * u;
        Ok(raw.clamp(self.low, self.high))
    }

    pub fn unmap_to_unit(&self, target_norm: f64) -> Result<f64, MacroMapError> {
        let target_norm = check_unit("目标归一化值", target_norm)?;
        if self.is_constant() {
            return Err(MacroMapError::NonInvertibleCurve {
                reason: "目标范围上下界相等，无法反算宏旋钮位置",
            });
        }
        let delta = self.end() - self.start();
        let u = (target_norm - self.start()) / delta;
        Ok(u.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhysicalDomain {
    Linear {
        min: f64,
        max: f64,
    },
    Exponential {
        min: f64,
        max: f64,
    },
    Decibel {
        min_db: f64,
        max_db: f64,
        curve_db_power: f64,
    },
}

impl PhysicalDomain {
    pub fn unit() -> Self {
        Self::Linear { min: 0.0, max: 1.0 }
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        match *self {
            Self::Linear { min, max } => {
                let min = check_finite("物理最小值", min)?;
                let max = check_finite("物理最大值", max)?;
                if min >= max {
                    return Err(MacroMapError::InvalidPhysicalRange { min, max });
                }
                Ok(())
            }
            Self::Exponential { min, max } => {
                let min = check_finite("指数物理最小值", min)?;
                let max = check_finite("指数物理最大值", max)?;
                if min <= 0.0 || min >= max {
                    return Err(MacroMapError::InvalidPhysicalRange { min, max });
                }
                Ok(())
            }
            Self::Decibel {
                min_db,
                max_db,
                curve_db_power,
            } => {
                let min_db = check_finite("分贝最小值", min_db)?;
                let max_db = check_finite("分贝最大值", max_db)?;
                let power = check_finite("分贝幂系数", curve_db_power)?;
                if min_db >= max_db {
                    return Err(MacroMapError::InvalidPhysicalRange {
                        min: min_db,
                        max: max_db,
                    });
                }
                if !(MIN_POWER_EXPONENT..=MAX_POWER_EXPONENT).contains(&power) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "分贝幂系数",
                        value: power,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn norm_to_physical(&self, norm: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let norm = check_unit("归一化值", norm)?;
        match *self {
            Self::Linear { min, max } => Ok(min + (max - min) * norm),
            Self::Exponential { min, max } => Ok(min * (max / min).powf(norm)),
            Self::Decibel {
                min_db,
                max_db,
                curve_db_power,
            } => Ok(min_db + (max_db - min_db) * norm.powf(curve_db_power)),
        }
    }

    pub fn physical_to_norm(&self, physical: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let physical = check_finite("物理值", physical)?;
        match *self {
            Self::Linear { min, max } => Ok(((physical - min) / (max - min)).clamp(0.0, 1.0)),
            Self::Exponential { min, max } => {
                if physical <= min {
                    return Ok(0.0);
                }
                if physical >= max {
                    return Ok(1.0);
                }
                Ok(((physical / min).ln() / (max / min).ln()).clamp(0.0, 1.0))
            }
            Self::Decibel {
                min_db,
                max_db,
                curve_db_power,
            } => {
                let ratio = ((physical - min_db) / (max_db - min_db)).clamp(0.0, 1.0);
                Ok(ratio.powf(1.0 / curve_db_power).clamp(0.0, 1.0))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MacroCurve {
    Linear,
    Power { exponent: f64 },
    Logarithmic { base: f64 },
    SCurve { tension: f64 },
    Sigmoid { steepness: f64, midpoint: f64 },
    QuantizedStepped { steps: u32 },
}

fn s_curve_exponent(tension: f64) -> f64 {
    if tension >= 0.0 {
        1.0 + tension * 5.0
    } else {
        1.0 / (1.0 + (-tension) * 5.0)
    }
}

fn apply_power_s_curve(x: f64, exponent: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let a = x.powf(exponent);
    let b = (1.0 - x).powf(exponent);
    (a / (a + b)).clamp(0.0, 1.0)
}

impl MacroCurve {
    pub fn validate(&self) -> Result<(), MacroMapError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Power { exponent } => {
                let exponent = check_finite("幂指数", exponent)?;
                if !(MIN_POWER_EXPONENT..=MAX_POWER_EXPONENT).contains(&exponent) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "幂指数",
                        value: exponent,
                    });
                }
                Ok(())
            }
            Self::Logarithmic { base } => {
                let base = check_finite("对数底数", base)?;
                if !(MIN_LOG_BASE..=MAX_LOG_BASE).contains(&base) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "对数底数",
                        value: base,
                    });
                }
                Ok(())
            }
            Self::SCurve { tension } => {
                let tension = check_finite("S曲线张力", tension)?;
                if !(-MAX_SCURVE_TENSION..=MAX_SCURVE_TENSION).contains(&tension) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "S曲线张力",
                        value: tension,
                    });
                }
                Ok(())
            }
            Self::Sigmoid {
                steepness,
                midpoint,
            } => {
                let steepness = check_finite("Sigmoid陡峭度", steepness)?;
                let midpoint = check_finite("Sigmoid拐点", midpoint)?;
                if !(MIN_SIGMOID_STEEPNESS..=MAX_SIGMOID_STEEPNESS).contains(&steepness) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "Sigmoid陡峭度",
                        value: steepness,
                    });
                }
                if !(MIN_SIGMOID_MIDPOINT..=MAX_SIGMOID_MIDPOINT).contains(&midpoint) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "Sigmoid拐点",
                        value: midpoint,
                    });
                }
                Ok(())
            }
            Self::QuantizedStepped { steps } => {
                if !(MIN_QUANTIZED_STEPS..=MAX_QUANTIZED_STEPS).contains(&steps) {
                    return Err(MacroMapError::InvalidStepCount { steps });
                }
                Ok(())
            }
        }
    }

    pub fn is_invertible(&self) -> bool {
        !matches!(self, Self::QuantizedStepped { .. })
    }

    pub fn apply(&self, x: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let x = check_unit("曲线输入", x)?;
        match *self {
            Self::Linear => Ok(x),
            Self::Power { exponent } => Ok(x.powf(exponent).clamp(0.0, 1.0)),
            Self::Logarithmic { base } => {
                Ok(((1.0 + (base - 1.0) * x).ln() / base.ln()).clamp(0.0, 1.0))
            }
            Self::SCurve { tension } => Ok(apply_power_s_curve(x, s_curve_exponent(tension))),
            Self::Sigmoid {
                steepness,
                midpoint,
            } => {
                let low = logistic(-steepness * midpoint);
                let high = logistic(steepness * (1.0 - midpoint));
                let raw = logistic(steepness * (x - midpoint));
                Ok(((raw - low) / (high - low)).clamp(0.0, 1.0))
            }
            Self::QuantizedStepped { steps } => {
                if x >= 1.0 {
                    return Ok(1.0);
                }
                let denom = f64::from(steps - 1);
                let bucket = (x * denom).round();
                Ok((bucket / denom).clamp(0.0, 1.0))
            }
        }
    }

    pub fn apply_inverse(&self, y: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let y = check_unit("曲线反演输入", y)?;
        match *self {
            Self::Linear => Ok(y),
            Self::Power { exponent } => Ok(y.powf(1.0 / exponent).clamp(0.0, 1.0)),
            Self::Logarithmic { base } => Ok(((base.powf(y) - 1.0) / (base - 1.0)).clamp(0.0, 1.0)),
            Self::SCurve { tension } => {
                let inv_exp = 1.0 / s_curve_exponent(tension);
                Ok(apply_power_s_curve(y, inv_exp))
            }
            Self::Sigmoid {
                steepness,
                midpoint,
            } => {
                if y <= 0.0 {
                    return Ok(0.0);
                }
                if y >= 1.0 {
                    return Ok(1.0);
                }
                let low = logistic(-steepness * midpoint);
                let high = logistic(steepness * (1.0 - midpoint));
                let raw = low + y * (high - low);
                let clamped = raw.clamp(f64::EPSILON, 1.0 - f64::EPSILON);
                let x = midpoint + (clamped / (1.0 - clamped)).ln() / steepness;
                Ok(x.clamp(0.0, 1.0))
            }
            Self::QuantizedStepped { .. } => Err(MacroMapError::NonInvertibleCurve {
                reason: "阶梯量化曲线存在多对一映射，不支持反演",
            }),
        }
    }

    pub fn derivative_estimate(&self, x: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let x = check_unit("导数采样点", x)?;
        let left = (x - CURVE_EPSILON).max(0.0);
        let right = (x + CURVE_EPSILON).min(1.0);
        let span = right - left;
        if span <= 0.0 {
            return Ok(0.0);
        }
        let y_left = self.apply(left)?;
        let y_right = self.apply(right)?;
        Ok((y_right - y_left) / span)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSamplePoint {
    pub input_norm: f64,
    pub curved_norm: f64,
    pub mapped_norm: f64,
    pub physical_value: f64,
}

pub fn apply_deadzone(x: f64, deadzone: f64) -> Result<f64, MacroMapError> {
    let x = check_unit("死区输入", x)?;
    let dz = check_finite("边缘死区", deadzone)?;
    if !(0.0..=MAX_DEADZONE).contains(&dz) {
        return Err(MacroMapError::InvalidCurveParameter {
            field: "边缘死区",
            value: dz,
        });
    }
    if dz == 0.0 {
        return Ok(x);
    }
    if x <= dz {
        return Ok(0.0);
    }
    if x >= 1.0 - dz {
        return Ok(1.0);
    }
    Ok(((x - dz) / (1.0 - 2.0 * dz)).clamp(0.0, 1.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBinding {
    target_id: String,
    range: TargetRange,
    curve: MacroCurve,
    domain: PhysicalDomain,
    bipolar_offset: f64,
    deadzone: f64,
    enabled: bool,
    priority: u16,
}

impl MacroBinding {
    pub fn new(
        target_id: impl Into<String>,
        range: TargetRange,
        curve: MacroCurve,
        domain: PhysicalDomain,
    ) -> Result<Self, MacroMapError> {
        let target_id = target_id.into();
        check_non_empty("目标参数标识", &target_id)?;
        curve.validate()?;
        domain.validate()?;
        Ok(Self {
            target_id,
            range,
            curve,
            domain,
            bipolar_offset: 0.0,
            deadzone: 0.0,
            enabled: true,
            priority: 100,
        })
    }

    pub fn with_bipolar_offset(mut self, offset: f64) -> Result<Self, MacroMapError> {
        let offset = check_finite("双极偏置", offset)?;
        if !(-1.0..=1.0).contains(&offset) {
            return Err(MacroMapError::InvalidCurveParameter {
                field: "双极偏置",
                value: offset,
            });
        }
        self.bipolar_offset = offset;
        Ok(self)
    }

    pub fn with_deadzone(mut self, deadzone: f64) -> Result<Self, MacroMapError> {
        let _ = apply_deadzone(0.5, deadzone)?;
        self.deadzone = deadzone;
        Ok(self)
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_priority(mut self, priority: u16) -> Self {
        self.priority = priority;
        self
    }

    pub fn target_id(&self) -> &str {
        &self.target_id
    }

    pub fn range(&self) -> TargetRange {
        self.range
    }

    pub fn curve(&self) -> MacroCurve {
        self.curve
    }

    pub fn domain(&self) -> PhysicalDomain {
        self.domain
    }

    pub fn bipolar_offset(&self) -> f64 {
        self.bipolar_offset
    }

    pub fn deadzone(&self) -> f64 {
        self.deadzone
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn priority(&self) -> u16 {
        self.priority
    }

    pub fn evaluate(&self, macro_norm: f64) -> Result<TargetOutput, MacroMapError> {
        let after_deadzone = apply_deadzone(macro_norm, self.deadzone)?;
        let after_curve = self.curve.apply(after_deadzone)?;
        let base_norm = self.range.map_unit(after_curve)?;
        let shifted_norm = (base_norm + self.bipolar_offset).clamp(0.0, 1.0);
        let physical = self.domain.norm_to_physical(shifted_norm)?;
        Ok(TargetOutput {
            target_id: self.target_id.clone(),
            after_deadzone,
            after_curve,
            normalized: shifted_norm,
            physical,
            inverted: self.range.is_inverted(),
            priority: self.priority,
        })
    }

    pub fn solve_macro_for_target_norm(&self, target_norm: f64) -> Result<f64, MacroMapError> {
        let target_norm = check_unit("目标归一化值", target_norm)?;
        if !self.curve.is_invertible() {
            return Err(MacroMapError::NonInvertibleCurve {
                reason: "当前绑定使用不可逆量化曲线",
            });
        }
        let unshifted = (target_norm - self.bipolar_offset).clamp(0.0, 1.0);
        let unit = self.range.unmap_to_unit(unshifted)?;
        let pre_curve = self.curve.apply_inverse(unit)?;
        if self.deadzone == 0.0 {
            Ok(pre_curve)
        } else {
            Ok((self.deadzone + pre_curve * (1.0 - 2.0 * self.deadzone)).clamp(0.0, 1.0))
        }
    }

    pub fn sample_curve(&self, count: usize) -> Result<Vec<CurveSamplePoint>, MacroMapError> {
        if count < 2 {
            return Err(MacroMapError::InvalidSampleCount { count });
        }
        let mut points = Vec::with_capacity(count);
        let denom = (count - 1) as f64;
        for idx in 0..count {
            let input_norm = (idx as f64) / denom;
            let eval = self.evaluate(input_norm)?;
            points.push(CurveSamplePoint {
                input_norm,
                curved_norm: eval.after_curve,
                mapped_norm: eval.normalized,
                physical_value: eval.physical,
            });
        }
        Ok(points)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetOutput {
    pub target_id: String,
    pub after_deadzone: f64,
    pub after_curve: f64,
    pub normalized: f64,
    pub physical: f64,
    pub inverted: bool,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnob {
    id: String,
    label: String,
    value_norm: f64,
    default_norm: f64,
    pickup_tolerance: f64,
    locked: bool,
    bindings: BTreeMap<String, MacroBinding>,
}

impl MacroKnob {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        default_norm: f64,
    ) -> Result<Self, MacroMapError> {
        let id = id.into();
        let label = label.into();
        check_non_empty("宏旋钮标识", &id)?;
        check_non_empty("宏旋钮显示名", &label)?;
        let default_norm = check_unit("默认值", default_norm)?;
        Ok(Self {
            id,
            label,
            value_norm: default_norm,
            default_norm,
            pickup_tolerance: 0.02,
            locked: false,
            bindings: BTreeMap::new(),
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn value_norm(&self) -> f64 {
        self.value_norm
    }

    pub fn default_norm(&self) -> f64 {
        self.default_norm
    }

    pub fn pickup_tolerance(&self) -> f64 {
        self.pickup_tolerance
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn set_pickup_tolerance(&mut self, tolerance: f64) -> Result<(), MacroMapError> {
        let tolerance = check_finite("拾取容差", tolerance)?;
        if !(0.0..=0.5).contains(&tolerance) {
            return Err(MacroMapError::InvalidTolerance { value: tolerance });
        }
        self.pickup_tolerance = tolerance;
        Ok(())
    }

    pub fn set_value_norm(&mut self, value_norm: f64) -> Result<(), MacroMapError> {
        let value_norm = check_unit("宏旋钮当前值", value_norm)?;
        if self.locked {
            return Err(MacroMapError::MacroLocked {
                macro_id: self.id.clone(),
            });
        }
        self.value_norm = value_norm;
        Ok(())
    }

    pub fn reset_to_default(&mut self) -> Result<(), MacroMapError> {
        if self.locked {
            return Err(MacroMapError::MacroLocked {
                macro_id: self.id.clone(),
            });
        }
        self.value_norm = self.default_norm;
        Ok(())
    }

    pub fn try_pickup_value(&mut self, hardware_norm: f64) -> Result<bool, MacroMapError> {
        let hardware_norm = check_unit("硬件旋钮位置", hardware_norm)?;
        if self.locked {
            return Err(MacroMapError::MacroLocked {
                macro_id: self.id.clone(),
            });
        }
        if (hardware_norm - self.value_norm).abs() <= self.pickup_tolerance {
            self.value_norm = hardware_norm;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn bindings(&self) -> &BTreeMap<String, MacroBinding> {
        &self.bindings
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn evaluate_all(&self) -> Result<MacroEvaluation, MacroMapError> {
        let mut outputs = BTreeMap::new();
        let mut skipped_disabled = BTreeSet::new();
        for (target_id, binding) in &self.bindings {
            if !binding.is_enabled() {
                skipped_disabled.insert(target_id.clone());
                continue;
            }
            outputs.insert(target_id.clone(), binding.evaluate(self.value_norm)?);
        }
        Ok(MacroEvaluation {
            macro_id: self.id.clone(),
            macro_value: self.value_norm,
            outputs,
            skipped_disabled,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroEvaluation {
    pub macro_id: String,
    pub macro_value: f64,
    pub outputs: BTreeMap<String, TargetOutput>,
    pub skipped_disabled: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlendMode {
    Overwrite,
    Average,
    SumClamped,
    HighestPriority,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConflictReport {
    pub overlapping_targets: BTreeMap<String, BTreeSet<String>>,
}

impl ConflictReport {
    pub fn has_conflicts(&self) -> bool {
        !self.overlapping_targets.is_empty()
    }

    pub fn conflict_count(&self) -> usize {
        self.overlapping_targets.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBank {
    macros: BTreeMap<String, MacroKnob>,
    max_macros: usize,
    max_targets_per_macro: usize,
}

impl Default for MacroBank {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_MACROS, DEFAULT_MAX_TARGETS_PER_MACRO)
    }
}

impl MacroBank {
    pub fn new(max_macros: usize, max_targets_per_macro: usize) -> Self {
        Self {
            macros: BTreeMap::new(),
            max_macros: max_macros.max(1),
            max_targets_per_macro: max_targets_per_macro.max(1),
        }
    }

    pub fn register_macro(&mut self, knob: MacroKnob) -> Result<(), MacroMapError> {
        if self.macros.contains_key(knob.id()) {
            return Err(MacroMapError::DuplicateMacroId {
                macro_id: knob.id().to_string(),
            });
        }
        if self.macros.len() >= self.max_macros {
            return Err(MacroMapError::TooManyMacros {
                limit: self.max_macros,
            });
        }
        self.macros.insert(knob.id().to_string(), knob);
        Ok(())
    }

    pub fn get_macro(&self, macro_id: &str) -> Option<&MacroKnob> {
        self.macros.get(macro_id)
    }

    pub fn get_macro_mut(&mut self, macro_id: &str) -> Option<&mut MacroKnob> {
        self.macros.get_mut(macro_id)
    }

    pub fn bind_target(
        &mut self,
        macro_id: &str,
        binding: MacroBinding,
    ) -> Result<(), MacroMapError> {
        let knob = self
            .macros
            .get_mut(macro_id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: macro_id.to_string(),
            })?;
        if knob.bindings.contains_key(binding.target_id()) {
            return Err(MacroMapError::DuplicateTargetSlot {
                macro_id: macro_id.to_string(),
                target_id: binding.target_id().to_string(),
            });
        }
        if knob.bindings.len() >= self.max_targets_per_macro {
            return Err(MacroMapError::TooManyTargets {
                macro_id: macro_id.to_string(),
                limit: self.max_targets_per_macro,
            });
        }
        knob.bindings
            .insert(binding.target_id().to_string(), binding);
        Ok(())
    }

    pub fn unbind_target(
        &mut self,
        macro_id: &str,
        target_id: &str,
    ) -> Result<MacroBinding, MacroMapError> {
        let knob = self
            .macros
            .get_mut(macro_id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: macro_id.to_string(),
            })?;
        knob.bindings
            .remove(target_id)
            .ok_or_else(|| MacroMapError::TargetNotFound {
                macro_id: macro_id.to_string(),
                target_id: target_id.to_string(),
            })
    }

    pub fn set_macro_value(
        &mut self,
        macro_id: &str,
        value_norm: f64,
    ) -> Result<MacroEvaluation, MacroMapError> {
        let knob = self
            .macros
            .get_mut(macro_id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: macro_id.to_string(),
            })?;
        knob.set_value_norm(value_norm)?;
        knob.evaluate_all()
    }

    pub fn detect_conflicts(&self) -> ConflictReport {
        let mut reverse_index: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (macro_id, knob) in &self.macros {
            for (target_id, binding) in &knob.bindings {
                if !binding.is_enabled() {
                    continue;
                }
                reverse_index
                    .entry(target_id.clone())
                    .or_default()
                    .insert(macro_id.clone());
            }
        }
        let overlapping_targets = reverse_index
            .into_iter()
            .filter(|(_, owners)| owners.len() > 1)
            .collect();
        ConflictReport {
            overlapping_targets,
        }
    }

    pub fn evaluate_blended(
        &self,
        mode: BlendMode,
    ) -> Result<BTreeMap<String, f64>, MacroMapError> {
        let mut buckets: BTreeMap<String, Vec<(u16, f64)>> = BTreeMap::new();
        for knob in self.macros.values() {
            let eval = knob.evaluate_all()?;
            for (target_id, output) in eval.outputs {
                buckets
                    .entry(target_id)
                    .or_default()
                    .push((output.priority, output.normalized));
            }
        }
        let mut merged = BTreeMap::new();
        for (target_id, entries) in buckets {
            let value = match mode {
                BlendMode::Overwrite => entries.last().map(|(_, v)| *v).unwrap_or(0.0),
                BlendMode::Average => {
                    let sum: f64 = entries.iter().map(|(_, v)| *v).sum();
                    (sum / entries.len() as f64).clamp(0.0, 1.0)
                }
                BlendMode::SumClamped => {
                    let sum: f64 = entries.iter().map(|(_, v)| *v).sum();
                    sum.clamp(0.0, 1.0)
                }
                BlendMode::HighestPriority => {
                    let mut best = entries[0];
                    for entry in entries.into_iter().skip(1) {
                        if entry.0 >= best.0 {
                            best = entry;
                        }
                    }
                    best.1
                }
            };
            merged.insert(target_id, value);
        }
        Ok(merged)
    }

    pub fn total_bindings(&self) -> usize {
        self.macros.values().map(MacroKnob::binding_count).sum()
    }

    pub fn summary_zh(&self) -> String {
        let conflicts = self.detect_conflicts();
        format!(
            "宏旋钮总数：{}，目标绑定总数：{}，跨旋钮冲突目标数：{}",
            self.macros.len(),
            self.total_bindings(),
            conflicts.conflict_count()
        )
    }
}

#[cfg(test)]
mod tests;
