use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroBipolarError {
    EmptyId { field: &'static str },
    NonFiniteValue { field: &'static str, value: f64 },
    MacroValueOutOfRange { value: f64 },
    BipolarInputOutOfRange { value: f64 },
    InvalidClampBounds { min: f64, max: f64 },
    InvalidCurveExponent { exponent: f64 },
    InvalidCurveTension { tension: f64 },
    InvalidStepCount { steps: u32 },
    InvalidSoftKnee { knee: f64 },
    InvalidDeadzone { half_width: f64 },
    InvalidOutputEndpoint { field: &'static str, value: f64 },
    InvalidWeight { weight: f64 },
    DuplicateTarget { macro_id: String, target_id: String },
    DuplicateMacro { macro_id: String },
    MacroNotFound { macro_id: String },
    TargetNotFound { macro_id: String, target_id: String },
    EmptyTargetSet { macro_id: String },
    MissingMacroValue { macro_id: String },
    NonInvertibleCurve,
    NonMonotonicRange { target_id: String },
}

impl fmt::Display for MacroBipolarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { field } => write!(f, "字段 {field} 不能为空"),
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段 {field} 必须是有限数值，当前为 {value}")
            }
            Self::MacroValueOutOfRange { value } => {
                write!(f, "宏旋钮归一化输入超出 [0.0, 1.0] 区间，当前为 {value}")
            }
            Self::BipolarInputOutOfRange { value } => {
                write!(f, "双极性输入超出 [-1.0, 1.0] 区间，当前为 {value}")
            }
            Self::InvalidClampBounds { min, max } => {
                write!(f, "钳制边界无效：最小值 {min} 大于最大值 {max}")
            }
            Self::InvalidCurveExponent { exponent } => {
                write!(f, "曲线指数必须为大于 0.0 的有限值，当前为 {exponent}")
            }
            Self::InvalidCurveTension { tension } => {
                write!(f, "S 曲线张力必须位于 [0.0, 1.0] 区间，当前为 {tension}")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "阶梯量化步数必须不少于 2，当前为 {steps}")
            }
            Self::InvalidSoftKnee { knee } => {
                write!(f, "软拐点宽度必须为大于 0.0 的有限值，当前为 {knee}")
            }
            Self::InvalidDeadzone { half_width } => {
                write!(f, "死区半宽必须位于 [0.0, 0.5) 区间，当前为 {half_width}")
            }
            Self::InvalidOutputEndpoint { field, value } => {
                write!(f, "映射区间端点 {field} 必须是有限数值，当前为 {value}")
            }
            Self::InvalidWeight { weight } => {
                write!(f, "目标权重必须为有限非负数，当前为 {weight}")
            }
            Self::DuplicateTarget {
                macro_id,
                target_id,
            } => write!(f, "宏旋钮 {macro_id} 已存在重复目标 {target_id}"),
            Self::DuplicateMacro { macro_id } => {
                write!(f, "宏旋钮银行中已存在重复宏旋钮 {macro_id}")
            }
            Self::MacroNotFound { macro_id } => write!(f, "未找到宏旋钮 {macro_id}"),
            Self::TargetNotFound {
                macro_id,
                target_id,
            } => write!(f, "宏旋钮 {macro_id} 中未找到目标 {target_id}"),
            Self::EmptyTargetSet { macro_id } => {
                write!(f, "宏旋钮 {macro_id} 未绑定任何目标")
            }
            Self::MissingMacroValue { macro_id } => {
                write!(f, "缺少宏旋钮 {macro_id} 的归一化输入值")
            }
            Self::NonInvertibleCurve => write!(f, "当前曲线不支持精确反向求解"),
            Self::NonMonotonicRange { target_id } => {
                write!(f, "目标 {target_id} 的双极性映射区间不满足严格单调性")
            }
        }
    }
}

impl Error for MacroBipolarError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlopeDirection {
    Normal,
    Inverted,
}

impl SlopeDirection {
    pub fn flip(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }

    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    Linear,
    Exponential { exponent: f64 },
    SCurve { tension: f64 },
    Stepped { steps: u32 },
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), MacroBipolarError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    Err(MacroBipolarError::InvalidCurveExponent { exponent })
                } else {
                    Ok(())
                }
            }
            Self::SCurve { tension } => {
                if !tension.is_finite() || !(0.0..=1.0).contains(&tension) {
                    Err(MacroBipolarError::InvalidCurveTension { tension })
                } else {
                    Ok(())
                }
            }
            Self::Stepped { steps } => {
                if steps < 2 {
                    Err(MacroBipolarError::InvalidStepCount { steps })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn shape_bipolar(&self, x: f64) -> Result<f64, MacroBipolarError> {
        self.validate()?;
        ensure_bipolar(x)?;
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let mag = x.abs();
        let shaped_mag = match *self {
            Self::Linear => mag,
            Self::Exponential { exponent } => mag.powf(exponent),
            Self::SCurve { tension } => {
                let smooth = mag * mag * (3.0 - 2.0 * mag);
                mag + tension * (smooth - mag)
            }
            Self::Stepped { steps } => {
                let divisions = f64::from(steps - 1);
                (mag * divisions).round() / divisions
            }
        };
        Ok((sign * shaped_mag).clamp(-1.0, 1.0))
    }

    pub fn inverse_bipolar(&self, y: f64) -> Result<f64, MacroBipolarError> {
        self.validate()?;
        ensure_bipolar(y)?;
        let sign = if y < 0.0 { -1.0 } else { 1.0 };
        let mag = y.abs();
        let inv_mag = match *self {
            Self::Linear => mag,
            Self::Exponential { exponent } => mag.powf(1.0 / exponent),
            Self::SCurve { .. } | Self::Stepped { .. } => {
                return Err(MacroBipolarError::NonInvertibleCurve);
            }
        };
        Ok((sign * inv_mag).clamp(-1.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClampPolicy {
    Hard,
    SoftKnee { knee: f64 },
    Fold,
    Wrap,
}

impl ClampPolicy {
    pub fn validate(&self) -> Result<(), MacroBipolarError> {
        match *self {
            Self::Hard | Self::Fold | Self::Wrap => Ok(()),
            Self::SoftKnee { knee } => {
                if !knee.is_finite() || knee <= 0.0 {
                    Err(MacroBipolarError::InvalidSoftKnee { knee })
                } else {
                    Ok(())
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampBounds {
    pub min: f64,
    pub max: f64,
    pub policy: ClampPolicy,
}

impl ClampBounds {
    pub fn new(min: f64, max: f64, policy: ClampPolicy) -> Result<Self, MacroBipolarError> {
        ensure_finite("clamp.min", min)?;
        ensure_finite("clamp.max", max)?;
        policy.validate()?;
        if min > max {
            return Err(MacroBipolarError::InvalidClampBounds { min, max });
        }
        Ok(Self { min, max, policy })
    }

    pub fn hard(min: f64, max: f64) -> Result<Self, MacroBipolarError> {
        Self::new(min, max, ClampPolicy::Hard)
    }

    pub fn validate(&self) -> Result<(), MacroBipolarError> {
        ensure_finite("clamp.min", self.min)?;
        ensure_finite("clamp.max", self.max)?;
        self.policy.validate()?;
        if self.min > self.max {
            return Err(MacroBipolarError::InvalidClampBounds {
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    pub fn width(&self) -> f64 {
        self.max - self.min
    }

    pub fn contains(&self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }

    pub fn apply(&self, raw: f64) -> Result<(f64, bool), MacroBipolarError> {
        self.validate()?;
        ensure_finite("raw", raw)?;
        let span = self.width();
        if span == 0.0 {
            let changed = (raw - self.min).abs() > 0.0;
            return Ok((self.min, changed));
        }
        match self.policy {
            ClampPolicy::Hard => {
                if raw < self.min {
                    Ok((self.min, true))
                } else if raw > self.max {
                    Ok((self.max, true))
                } else {
                    Ok((raw, false))
                }
            }
            ClampPolicy::SoftKnee { knee } => {
                let effective_knee = knee.min(span * 0.5);
                if raw >= self.min + effective_knee && raw <= self.max - effective_knee {
                    Ok((raw, false))
                } else if raw > self.max - effective_knee {
                    let excess = raw - (self.max - effective_knee);
                    let shaped = self.max - effective_knee
                        + effective_knee * (excess / effective_knee).tanh();
                    let clamped = shaped.clamp(self.min, self.max);
                    Ok((clamped, (clamped - raw).abs() > 1e-12))
                } else {
                    let excess = (self.min + effective_knee) - raw;
                    let shaped = self.min + effective_knee
                        - effective_knee * (excess / effective_knee).tanh();
                    let clamped = shaped.clamp(self.min, self.max);
                    Ok((clamped, (clamped - raw).abs() > 1e-12))
                }
            }
            ClampPolicy::Fold => {
                if raw >= self.min && raw <= self.max {
                    return Ok((raw, false));
                }
                let period = 2.0 * span;
                let offset = (raw - self.min).rem_euclid(period);
                let folded = if offset <= span {
                    self.min + offset
                } else {
                    self.max - (offset - span)
                };
                Ok((folded.clamp(self.min, self.max), true))
            }
            ClampPolicy::Wrap => {
                if raw >= self.min && raw < self.max {
                    return Ok((raw, false));
                }
                let wrapped = self.min + (raw - self.min).rem_euclid(span);
                Ok((wrapped.clamp(self.min, self.max), true))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombineMode {
    Replace,
    Additive,
    Multiplicative,
    WeightedAverage,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BipolarRange {
    pub start: f64,
    pub center: f64,
    pub end: f64,
}

impl BipolarRange {
    pub fn symmetric(center: f64, half_span: f64) -> Result<Self, MacroBipolarError> {
        ensure_endpoint("range.center", center)?;
        ensure_endpoint("range.half_span", half_span)?;
        let range = Self {
            start: center - half_span,
            center,
            end: center + half_span,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn asymmetric(start: f64, center: f64, end: f64) -> Result<Self, MacroBipolarError> {
        let range = Self { start, center, end };
        range.validate()?;
        Ok(range)
    }

    pub fn from_endpoints(start: f64, end: f64) -> Result<Self, MacroBipolarError> {
        ensure_endpoint("range.start", start)?;
        ensure_endpoint("range.end", end)?;
        let range = Self {
            start,
            center: 0.5 * (start + end),
            end,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<(), MacroBipolarError> {
        ensure_endpoint("range.start", self.start)?;
        ensure_endpoint("range.center", self.center)?;
        ensure_endpoint("range.end", self.end)?;
        Ok(())
    }

    pub fn is_inverted(&self) -> bool {
        self.start > self.end
    }

    pub fn slope_direction(&self) -> SlopeDirection {
        if self.is_inverted() {
            SlopeDirection::Inverted
        } else {
            SlopeDirection::Normal
        }
    }

    pub fn slope_left(&self) -> f64 {
        self.center - self.start
    }

    pub fn slope_right(&self) -> f64 {
        self.end - self.center
    }

    pub fn invert(&self) -> Self {
        Self {
            start: self.end,
            center: self.center,
            end: self.start,
        }
    }

    pub fn is_strictly_monotonic(&self) -> bool {
        let left = self.slope_left();
        let right = self.slope_right();
        (left > 0.0 && right > 0.0) || (left < 0.0 && right < 0.0)
    }

    pub fn interpolate(&self, bipolar_norm: f64) -> Result<f64, MacroBipolarError> {
        self.validate()?;
        ensure_bipolar(bipolar_norm)?;
        if bipolar_norm >= 0.0 {
            Ok(self.center + bipolar_norm * (self.end - self.center))
        } else {
            Ok(self.center + bipolar_norm * (self.center - self.start))
        }
    }

    pub fn inverse_interpolate(
        &self,
        target_id: &str,
        value: f64,
    ) -> Result<f64, MacroBipolarError> {
        self.validate()?;
        ensure_finite("value", value)?;
        if !self.is_strictly_monotonic() {
            return Err(MacroBipolarError::NonMonotonicRange {
                target_id: target_id.to_string(),
            });
        }
        let ascending = self.end > self.start;
        let on_right = if ascending {
            value >= self.center
        } else {
            value <= self.center
        };
        let raw = if on_right {
            (value - self.center) / (self.end - self.center)
        } else {
            (value - self.center) / (self.center - self.start)
        };
        Ok(raw.clamp(-1.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroTargetBinding {
    pub target_id: String,
    pub polarity: PolarityMode,
    pub direction: SlopeDirection,
    pub range: BipolarRange,
    pub curve: CurveShape,
    pub deadzone_half_width: f64,
    pub clamp: ClampBounds,
    pub combine_mode: CombineMode,
    pub weight: f64,
    pub enabled: bool,
}

impl MacroTargetBinding {
    pub fn validate(&self) -> Result<(), MacroBipolarError> {
        ensure_non_empty("target_id", &self.target_id)?;
        self.range.validate()?;
        self.curve.validate()?;
        self.clamp.validate()?;
        if !self.deadzone_half_width.is_finite()
            || self.deadzone_half_width < 0.0
            || self.deadzone_half_width >= 0.5
        {
            return Err(MacroBipolarError::InvalidDeadzone {
                half_width: self.deadzone_half_width,
            });
        }
        if !self.weight.is_finite() || self.weight < 0.0 {
            return Err(MacroBipolarError::InvalidWeight {
                weight: self.weight,
            });
        }
        Ok(())
    }

    pub fn effective_inverted(&self) -> bool {
        let dir_inv = matches!(self.direction, SlopeDirection::Inverted);
        let range_inv = self.range.is_inverted();
        dir_inv ^ range_inv
    }

    pub fn evaluate_macro(&self, macro_norm: f64) -> Result<TargetEvaluation, MacroBipolarError> {
        self.validate()?;
        ensure_unit("macro_norm", macro_norm)?;
        let bipolar_raw = match self.polarity {
            PolarityMode::Unipolar => macro_norm,
            PolarityMode::Bipolar => macro_norm * 2.0 - 1.0,
        };
        self.evaluate_bipolar_internal(bipolar_raw)
    }

    pub fn evaluate_bipolar(
        &self,
        bipolar_norm: f64,
    ) -> Result<TargetEvaluation, MacroBipolarError> {
        self.validate()?;
        ensure_bipolar(bipolar_norm)?;
        self.evaluate_bipolar_internal(bipolar_norm)
    }

    fn evaluate_bipolar_internal(
        &self,
        bipolar_raw: f64,
    ) -> Result<TargetEvaluation, MacroBipolarError> {
        let (deadzoned, in_deadzone) = apply_deadzone(bipolar_raw, self.deadzone_half_width);
        let directed = deadzoned * self.direction.sign();
        let shaped_bipolar = self.curve.shape_bipolar(directed)?;
        let unclamped_value = match self.polarity {
            PolarityMode::Unipolar => {
                let effective = match self.direction {
                    SlopeDirection::Normal => shaped_bipolar,
                    SlopeDirection::Inverted => 1.0 + shaped_bipolar,
                };
                self.range.start + effective.clamp(0.0, 1.0) * (self.range.end - self.range.start)
            }
            PolarityMode::Bipolar => self.range.interpolate(shaped_bipolar)?,
        };
        let (output_value, clamped) = self.clamp.apply(unclamped_value)?;
        Ok(TargetEvaluation {
            target_id: self.target_id.clone(),
            raw_bipolar_input: bipolar_raw,
            shaped_bipolar,
            unclamped_value,
            output_value,
            clamped,
            in_deadzone,
            inverted_effective: self.effective_inverted(),
            weight: self.weight,
            combine_mode: self.combine_mode,
        })
    }

    pub fn inverse_bipolar(&self, target_value: f64) -> Result<f64, MacroBipolarError> {
        self.validate()?;
        let normalized = self
            .range
            .inverse_interpolate(&self.target_id, target_value)?;
        let pre_curve = self.curve.inverse_bipolar(normalized)?;
        let pre_direction = pre_curve * self.direction.sign();
        Ok(pre_direction.clamp(-1.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluation {
    pub target_id: String,
    pub raw_bipolar_input: f64,
    pub shaped_bipolar: f64,
    pub unclamped_value: f64,
    pub output_value: f64,
    pub clamped: bool,
    pub in_deadzone: bool,
    pub inverted_effective: bool,
    pub weight: f64,
    pub combine_mode: CombineMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroDefinition {
    pub macro_id: String,
    pub label: String,
    pub default_value: f64,
    pub bindings: BTreeMap<String, MacroTargetBinding>,
}

impl MacroDefinition {
    pub fn new(
        macro_id: impl Into<String>,
        label: impl Into<String>,
        default_value: f64,
    ) -> Result<Self, MacroBipolarError> {
        let macro_id = macro_id.into();
        let label = label.into();
        ensure_non_empty("macro_id", &macro_id)?;
        ensure_non_empty("label", &label)?;
        ensure_unit("default_value", default_value)?;
        Ok(Self {
            macro_id,
            label,
            default_value,
            bindings: BTreeMap::new(),
        })
    }

    pub fn add_binding(&mut self, binding: MacroTargetBinding) -> Result<(), MacroBipolarError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.target_id) {
            return Err(MacroBipolarError::DuplicateTarget {
                macro_id: self.macro_id.clone(),
                target_id: binding.target_id,
            });
        }
        self.bindings.insert(binding.target_id.clone(), binding);
        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        target_id: &str,
    ) -> Result<MacroTargetBinding, MacroBipolarError> {
        match self.bindings.remove(target_id) {
            Some(binding) => Ok(binding),
            None => Err(MacroBipolarError::TargetNotFound {
                macro_id: self.macro_id.clone(),
                target_id: target_id.to_string(),
            }),
        }
    }

    pub fn set_binding_enabled(
        &mut self,
        target_id: &str,
        enabled: bool,
    ) -> Result<(), MacroBipolarError> {
        match self.bindings.get_mut(target_id) {
            Some(binding) => {
                binding.enabled = enabled;
                Ok(())
            }
            None => Err(MacroBipolarError::TargetNotFound {
                macro_id: self.macro_id.clone(),
                target_id: target_id.to_string(),
            }),
        }
    }

    pub fn invert_all_directions(&mut self) {
        for binding in self.bindings.values_mut() {
            binding.direction = binding.direction.flip();
        }
    }

    pub fn validate(&self) -> Result<(), MacroBipolarError> {
        ensure_non_empty("macro_id", &self.macro_id)?;
        ensure_non_empty("label", &self.label)?;
        ensure_unit("default_value", self.default_value)?;
        if self.bindings.is_empty() {
            return Err(MacroBipolarError::EmptyTargetSet {
                macro_id: self.macro_id.clone(),
            });
        }
        for binding in self.bindings.values() {
            binding.validate()?;
        }
        Ok(())
    }

    pub fn evaluate(&self, macro_norm: f64) -> Result<MacroEvaluationReport, MacroBipolarError> {
        self.validate()?;
        ensure_unit("macro_norm", macro_norm)?;
        let mut evaluations = BTreeMap::new();
        let mut clamped_targets = BTreeSet::new();
        let mut deadzone_targets = BTreeSet::new();
        let mut skipped_disabled = BTreeSet::new();
        for (target_id, binding) in &self.bindings {
            if !binding.enabled {
                skipped_disabled.insert(target_id.clone());
                continue;
            }
            let eval = binding.evaluate_macro(macro_norm)?;
            if eval.clamped {
                clamped_targets.insert(target_id.clone());
            }
            if eval.in_deadzone {
                deadzone_targets.insert(target_id.clone());
            }
            evaluations.insert(target_id.clone(), eval);
        }
        Ok(MacroEvaluationReport {
            macro_id: self.macro_id.clone(),
            macro_norm,
            evaluations,
            clamped_targets,
            deadzone_targets,
            skipped_disabled,
        })
    }

    pub fn evaluate_default(&self) -> Result<MacroEvaluationReport, MacroBipolarError> {
        self.evaluate(self.default_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroEvaluationReport {
    pub macro_id: String,
    pub macro_norm: f64,
    pub evaluations: BTreeMap<String, TargetEvaluation>,
    pub clamped_targets: BTreeSet<String>,
    pub deadzone_targets: BTreeSet<String>,
    pub skipped_disabled: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombinedTargetResult {
    pub target_id: String,
    pub base_value: f64,
    pub unclamped_combined: f64,
    pub final_value: f64,
    pub clamped: bool,
    pub contributor_count: usize,
    pub contributors: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BankEvaluationReport {
    pub macro_reports: BTreeMap<String, MacroEvaluationReport>,
    pub total_evaluated_bindings: usize,
    pub total_clamped_bindings: usize,
    pub total_deadzone_bindings: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MacroBankSpec {
    pub macros: BTreeMap<String, MacroDefinition>,
    pub global_target_clamps: BTreeMap<String, ClampBounds>,
}

impl MacroBankSpec {
    pub fn new() -> Self {
        Self {
            macros: BTreeMap::new(),
            global_target_clamps: BTreeMap::new(),
        }
    }

    pub fn add_macro(&mut self, definition: MacroDefinition) -> Result<(), MacroBipolarError> {
        definition.validate()?;
        if self.macros.contains_key(&definition.macro_id) {
            return Err(MacroBipolarError::DuplicateMacro {
                macro_id: definition.macro_id,
            });
        }
        self.macros.insert(definition.macro_id.clone(), definition);
        Ok(())
    }

    pub fn set_global_target_clamp(
        &mut self,
        target_id: impl Into<String>,
        clamp: ClampBounds,
    ) -> Result<(), MacroBipolarError> {
        let target_id = target_id.into();
        ensure_non_empty("target_id", &target_id)?;
        clamp.validate()?;
        self.global_target_clamps.insert(target_id, clamp);
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), MacroBipolarError> {
        for definition in self.macros.values() {
            definition.validate()?;
        }
        for clamp in self.global_target_clamps.values() {
            clamp.validate()?;
        }
        Ok(())
    }

    pub fn affected_targets(&self) -> BTreeSet<String> {
        let mut targets = BTreeSet::new();
        for definition in self.macros.values() {
            for target_id in definition.bindings.keys() {
                targets.insert(target_id.clone());
            }
        }
        targets
    }

    pub fn evaluate_bank(
        &self,
        macro_values: &BTreeMap<String, f64>,
    ) -> Result<BankEvaluationReport, MacroBipolarError> {
        self.validate_all()?;
        let mut macro_reports = BTreeMap::new();
        let mut total_evaluated_bindings = 0usize;
        let mut total_clamped_bindings = 0usize;
        let mut total_deadzone_bindings = 0usize;
        for (macro_id, definition) in &self.macros {
            let value = match macro_values.get(macro_id) {
                Some(v) => *v,
                None => {
                    return Err(MacroBipolarError::MissingMacroValue {
                        macro_id: macro_id.clone(),
                    });
                }
            };
            let report = definition.evaluate(value)?;
            total_evaluated_bindings += report.evaluations.len();
            total_clamped_bindings += report.clamped_targets.len();
            total_deadzone_bindings += report.deadzone_targets.len();
            macro_reports.insert(macro_id.clone(), report);
        }
        Ok(BankEvaluationReport {
            macro_reports,
            total_evaluated_bindings,
            total_clamped_bindings,
            total_deadzone_bindings,
        })
    }

    pub fn resolve_combined_targets(
        &self,
        macro_values: &BTreeMap<String, f64>,
        base_values: &BTreeMap<String, f64>,
    ) -> Result<BTreeMap<String, CombinedTargetResult>, MacroBipolarError> {
        let bank_report = self.evaluate_bank(macro_values)?;
        let mut per_target: BTreeMap<String, Vec<(String, TargetEvaluation)>> = BTreeMap::new();
        for (macro_id, report) in &bank_report.macro_reports {
            for (target_id, eval) in &report.evaluations {
                per_target
                    .entry(target_id.clone())
                    .or_default()
                    .push((macro_id.clone(), eval.clone()));
            }
        }
        let mut combined = BTreeMap::new();
        for (target_id, items) in per_target {
            let base_value = match base_values.get(&target_id) {
                Some(v) => *v,
                None => 0.0,
            };
            ensure_finite("base_value", base_value)?;
            let mut acc = base_value;
            let mut weighted_sum = 0.0;
            let mut weight_total = 0.0;
            let mut contributors = BTreeSet::new();
            let mut any_weighted = false;
            for (macro_id, eval) in &items {
                contributors.insert(macro_id.clone());
                match eval.combine_mode {
                    CombineMode::Replace => {
                        acc = eval.output_value;
                    }
                    CombineMode::Additive => {
                        acc += eval.output_value * eval.weight;
                    }
                    CombineMode::Multiplicative => {
                        acc *= eval.output_value;
                    }
                    CombineMode::WeightedAverage => {
                        any_weighted = true;
                        weighted_sum += eval.output_value * eval.weight;
                        weight_total += eval.weight;
                    }
                }
            }
            let unclamped_combined = if any_weighted && weight_total > 0.0 {
                weighted_sum / weight_total
            } else {
                acc
            };
            let (final_value, clamped) = match self.global_target_clamps.get(&target_id) {
                Some(bounds) => bounds.apply(unclamped_combined)?,
                None => (unclamped_combined, false),
            };
            combined.insert(
                target_id.clone(),
                CombinedTargetResult {
                    target_id,
                    base_value,
                    unclamped_combined,
                    final_value,
                    clamped,
                    contributor_count: contributors.len(),
                    contributors,
                },
            );
        }
        Ok(combined)
    }
}

fn ensure_non_empty(field: &'static str, value: &str) -> Result<(), MacroBipolarError> {
    if value.trim().is_empty() {
        Err(MacroBipolarError::EmptyId { field })
    } else {
        Ok(())
    }
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), MacroBipolarError> {
    if !value.is_finite() {
        Err(MacroBipolarError::NonFiniteValue { field, value })
    } else {
        Ok(())
    }
}

fn ensure_endpoint(field: &'static str, value: f64) -> Result<(), MacroBipolarError> {
    if !value.is_finite() {
        Err(MacroBipolarError::InvalidOutputEndpoint { field, value })
    } else {
        Ok(())
    }
}

fn ensure_unit(field: &'static str, value: f64) -> Result<(), MacroBipolarError> {
    ensure_finite(field, value)?;
    if !(0.0..=1.0).contains(&value) {
        Err(MacroBipolarError::MacroValueOutOfRange { value })
    } else {
        Ok(())
    }
}

fn ensure_bipolar(value: f64) -> Result<(), MacroBipolarError> {
    ensure_finite("bipolar_norm", value)?;
    if !(-1.0..=1.0).contains(&value) {
        Err(MacroBipolarError::BipolarInputOutOfRange { value })
    } else {
        Ok(())
    }
}

fn apply_deadzone(x: f64, half_width: f64) -> (f64, bool) {
    if half_width <= 0.0 {
        return (x, false);
    }
    if x.abs() <= half_width {
        (0.0, true)
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let rescaled = (x.abs() - half_width) / (1.0 - half_width);
        (sign * rescaled, false)
    }
}

#[cfg(test)]
mod tests;
