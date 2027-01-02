use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MappingPolarity {
    Normal,
    Inverted,
}

impl MappingPolarity {
    pub fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正向映射",
            Self::Inverted => "反向极性",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveSensitivityClass {
    LogarithmicFast,
    Linear,
    ExponentialFine,
}

impl CurveSensitivityClass {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LogarithmicFast => "对数快启曲线",
            Self::Linear => "线性曲线",
            Self::ExponentialFine => "指数精调曲线",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroSpecError {
    EmptyName {
        field: &'static str,
    },
    NonFiniteValue {
        field: &'static str,
    },
    MacroValueOutOfRange {
        value: f64,
    },
    InvalidExponent {
        exponent: f64,
    },
    InvalidTargetRange {
        min_value: f64,
        max_value: f64,
    },
    TargetValueOutOfRange {
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    InvalidCenterValue {
        center: f64,
        min_value: f64,
        max_value: f64,
    },
    InvalidMaxTargets {
        max_targets: usize,
    },
    InvalidSampleSteps {
        steps: usize,
    },
    InvalidSlopeLimit {
        limit: f64,
    },
    DuplicateMacroId {
        macro_id: u64,
    },
    MacroNotFound {
        macro_id: u64,
    },
    DuplicateBindingId {
        binding_id: u64,
    },
    DuplicateParamKey {
        param_key: String,
    },
    BindingNotFound {
        binding_id: u64,
    },
    TargetLimitExceeded {
        macro_id: u64,
        limit: usize,
    },
    SharedTargetConflict {
        param_key: String,
        existing_macro_id: u64,
        new_macro_id: u64,
    },
}

impl fmt::Display for MacroSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName { field } => write!(f, "字段 {field} 不能为空"),
            Self::NonFiniteValue { field } => write!(f, "字段 {field} 必须为有限数值"),
            Self::MacroValueOutOfRange { value } => {
                write!(f, "宏旋钮归一化数值 {value} 超出 [0.0, 1.0] 范围")
            }
            Self::InvalidExponent { exponent } => {
                write!(f, "幂曲线指数 {exponent} 超出合法区间 [0.1, 10.0]")
            }
            Self::InvalidTargetRange {
                min_value,
                max_value,
            } => write!(
                f,
                "目标参数区间非法：下界 {min_value} 必须小于上界 {max_value}"
            ),
            Self::TargetValueOutOfRange {
                value,
                min_value,
                max_value,
            } => write!(
                f,
                "目标参数值 {value} 超出映射区间 [{min_value}, {max_value}]"
            ),
            Self::InvalidCenterValue {
                center,
                min_value,
                max_value,
            } => write!(
                f,
                "双极性中心点 {center} 超出映射区间 [{min_value}, {max_value}]"
            ),
            Self::InvalidMaxTargets { max_targets } => {
                write!(f, "宏旋钮最大目标数量 {max_targets} 必须大于 0")
            }
            Self::InvalidSampleSteps { steps } => {
                write!(f, "灵敏度采样步数 {steps} 必须至少为 2")
            }
            Self::InvalidSlopeLimit { limit } => {
                write!(f, "灵敏度斜率上限 {limit} 必须为大于 0 的有限数值")
            }
            Self::DuplicateMacroId { macro_id } => {
                write!(f, "宏旋钮编号 {macro_id} 已存在")
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "未找到编号为 {macro_id} 的宏旋钮")
            }
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "目标绑定编号 {binding_id} 已存在")
            }
            Self::DuplicateParamKey { param_key } => {
                write!(f, "同一宏旋钮内参数 {param_key} 重复绑定")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到编号为 {binding_id} 的目标绑定")
            }
            Self::TargetLimitExceeded { macro_id, limit } => {
                write!(f, "宏旋钮 {macro_id} 已达到目标绑定上限 {limit}")
            }
            Self::SharedTargetConflict {
                param_key,
                existing_macro_id,
                new_macro_id,
            } => write!(
                f,
                "参数 {param_key} 已被宏旋钮 {existing_macro_id} 占用，无法再绑定到宏旋钮 {new_macro_id}"
            ),
        }
    }
}

impl Error for MacroSpecError {}

fn validate_unit_norm(value: f64, field: &'static str) -> Result<f64, MacroSpecError> {
    if !value.is_finite() {
        return Err(MacroSpecError::NonFiniteValue { field });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(MacroSpecError::MacroValueOutOfRange { value });
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerCurveSpec {
    exponent: f64,
}

impl PowerCurveSpec {
    pub fn new(exponent: f64) -> Result<Self, MacroSpecError> {
        if !exponent.is_finite() {
            return Err(MacroSpecError::NonFiniteValue { field: "exponent" });
        }
        if !(0.1..=10.0).contains(&exponent) {
            return Err(MacroSpecError::InvalidExponent { exponent });
        }
        Ok(Self { exponent })
    }

    pub fn linear() -> Self {
        Self { exponent: 1.0 }
    }

    pub fn exponent(self) -> f64 {
        self.exponent
    }

    pub fn sensitivity_class(self) -> CurveSensitivityClass {
        if (self.exponent - 1.0).abs() <= 1e-9 {
            CurveSensitivityClass::Linear
        } else if self.exponent < 1.0 {
            CurveSensitivityClass::LogarithmicFast
        } else {
            CurveSensitivityClass::ExponentialFine
        }
    }

    pub fn shape(self, macro_norm: f64) -> Result<f64, MacroSpecError> {
        let x = validate_unit_norm(macro_norm, "macro_norm")?;
        if x == 0.0 {
            return Ok(0.0);
        }
        if x == 1.0 {
            return Ok(1.0);
        }
        Ok(x.powf(self.exponent).clamp(0.0, 1.0))
    }

    pub fn inverse_shape(self, shaped_norm: f64) -> Result<f64, MacroSpecError> {
        let y = validate_unit_norm(shaped_norm, "shaped_norm")?;
        if y == 0.0 {
            return Ok(0.0);
        }
        if y == 1.0 {
            return Ok(1.0);
        }
        Ok(y.powf(1.0 / self.exponent).clamp(0.0, 1.0))
    }

    pub fn derivative_at(self, macro_norm: f64) -> Result<f64, MacroSpecError> {
        let x = validate_unit_norm(macro_norm, "macro_norm")?;
        if (self.exponent - 1.0).abs() <= 1e-9 {
            return Ok(1.0);
        }
        if x == 0.0 {
            if self.exponent > 1.0 {
                return Ok(0.0);
            }
            return Ok(f64::INFINITY);
        }
        Ok(self.exponent * x.powf(self.exponent - 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetParameterRange {
    min_value: f64,
    max_value: f64,
    polarity: MappingPolarity,
    curve: PowerCurveSpec,
}

impl TargetParameterRange {
    pub fn new(
        min_value: f64,
        max_value: f64,
        polarity: MappingPolarity,
        curve: PowerCurveSpec,
    ) -> Result<Self, MacroSpecError> {
        if !min_value.is_finite() {
            return Err(MacroSpecError::NonFiniteValue { field: "min_value" });
        }
        if !max_value.is_finite() {
            return Err(MacroSpecError::NonFiniteValue { field: "max_value" });
        }
        if min_value >= max_value {
            return Err(MacroSpecError::InvalidTargetRange {
                min_value,
                max_value,
            });
        }
        Ok(Self {
            min_value,
            max_value,
            polarity,
            curve,
        })
    }

    pub fn min_value(self) -> f64 {
        self.min_value
    }

    pub fn max_value(self) -> f64 {
        self.max_value
    }

    pub fn span(self) -> f64 {
        self.max_value - self.min_value
    }

    pub fn polarity(self) -> MappingPolarity {
        self.polarity
    }

    pub fn curve(self) -> PowerCurveSpec {
        self.curve
    }

    pub fn flip_polarity(&mut self) {
        self.polarity = self.polarity.flipped();
    }

    pub fn set_curve(&mut self, curve: PowerCurveSpec) {
        self.curve = curve;
    }

    pub fn evaluate_normalized(self, macro_norm: f64) -> Result<f64, MacroSpecError> {
        let shaped = self.curve.shape(macro_norm)?;
        let effective = match self.polarity {
            MappingPolarity::Normal => shaped,
            MappingPolarity::Inverted => 1.0 - shaped,
        };
        Ok(effective.clamp(0.0, 1.0))
    }

    pub fn evaluate(self, macro_norm: f64) -> Result<f64, MacroSpecError> {
        let effective = self.evaluate_normalized(macro_norm)?;
        Ok(self.min_value + self.span() * effective)
    }

    pub fn reverse_macro_for_target(self, target_value: f64) -> Result<f64, MacroSpecError> {
        if !target_value.is_finite() {
            return Err(MacroSpecError::NonFiniteValue {
                field: "target_value",
            });
        }
        if target_value < self.min_value || target_value > self.max_value {
            return Err(MacroSpecError::TargetValueOutOfRange {
                value: target_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        let effective = ((target_value - self.min_value) / self.span()).clamp(0.0, 1.0);
        let shaped = match self.polarity {
            MappingPolarity::Normal => effective,
            MappingPolarity::Inverted => 1.0 - effective,
        };
        self.curve.inverse_shape(shaped)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroTargetBinding {
    pub binding_id: u64,
    pub param_key: String,
    pub range: TargetParameterRange,
    pub enabled: bool,
    pub bipolar_center: Option<f64>,
}

impl MacroTargetBinding {
    pub fn new(
        binding_id: u64,
        param_key: String,
        range: TargetParameterRange,
        enabled: bool,
        bipolar_center: Option<f64>,
    ) -> Result<Self, MacroSpecError> {
        let trimmed = param_key.trim().to_string();
        if trimmed.is_empty() {
            return Err(MacroSpecError::EmptyName { field: "param_key" });
        }
        if let Some(center) = bipolar_center {
            if !center.is_finite() {
                return Err(MacroSpecError::NonFiniteValue {
                    field: "bipolar_center",
                });
            }
            if center < range.min_value() || center > range.max_value() {
                return Err(MacroSpecError::InvalidCenterValue {
                    center,
                    min_value: range.min_value(),
                    max_value: range.max_value(),
                });
            }
        }
        Ok(Self {
            binding_id,
            param_key: trimmed,
            range,
            enabled,
            bipolar_center,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedTargetOutput {
    pub binding_id: u64,
    pub param_key: String,
    pub normalized_value: f64,
    pub mapped_value: f64,
    pub polarity: MappingPolarity,
    pub sensitivity_class: CurveSensitivityClass,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroEvaluationFrame {
    pub macro_id: u64,
    pub macro_norm: f64,
    pub outputs: Vec<EvaluatedTargetOutput>,
    pub disabled_count: usize,
    pub inverted_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetSensitivityFinding {
    pub binding_id: u64,
    pub param_key: String,
    pub max_abs_slope: f64,
    pub exceeded_limit: bool,
    pub monotonic_ok: bool,
    pub sensitivity_class: CurveSensitivityClass,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SensitivityAuditReport {
    pub macro_id: u64,
    pub max_allowed_slope: f64,
    pub sample_steps: usize,
    pub findings: Vec<TargetSensitivityFinding>,
    pub flagged_count: usize,
    pub all_monotonic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSpec {
    macro_id: u64,
    display_name: String,
    value_norm: f64,
    max_targets: usize,
    bindings: BTreeMap<u64, MacroTargetBinding>,
    param_keys: BTreeSet<String>,
}

impl MacroKnobSpec {
    pub fn new(
        macro_id: u64,
        display_name: String,
        max_targets: usize,
    ) -> Result<Self, MacroSpecError> {
        let trimmed = display_name.trim().to_string();
        if trimmed.is_empty() {
            return Err(MacroSpecError::EmptyName {
                field: "display_name",
            });
        }
        if max_targets == 0 {
            return Err(MacroSpecError::InvalidMaxTargets { max_targets });
        }
        Ok(Self {
            macro_id,
            display_name: trimmed,
            value_norm: 0.0,
            max_targets,
            bindings: BTreeMap::new(),
            param_keys: BTreeSet::new(),
        })
    }

    pub fn macro_id(&self) -> u64 {
        self.macro_id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn value_norm(&self) -> f64 {
        self.value_norm
    }

    pub fn max_targets(&self) -> usize {
        self.max_targets
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn bindings(&self) -> &BTreeMap<u64, MacroTargetBinding> {
        &self.bindings
    }

    pub fn add_binding(&mut self, binding: MacroTargetBinding) -> Result<(), MacroSpecError> {
        if self.bindings.len() >= self.max_targets {
            return Err(MacroSpecError::TargetLimitExceeded {
                macro_id: self.macro_id,
                limit: self.max_targets,
            });
        }
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(MacroSpecError::DuplicateBindingId {
                binding_id: binding.binding_id,
            });
        }
        if self.param_keys.contains(&binding.param_key) {
            return Err(MacroSpecError::DuplicateParamKey {
                param_key: binding.param_key,
            });
        }
        self.param_keys.insert(binding.param_key.clone());
        self.bindings.insert(binding.binding_id, binding);
        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        binding_id: u64,
    ) -> Result<MacroTargetBinding, MacroSpecError> {
        let removed = self
            .bindings
            .remove(&binding_id)
            .ok_or(MacroSpecError::BindingNotFound { binding_id })?;
        self.param_keys.remove(&removed.param_key);
        Ok(removed)
    }

    pub fn set_binding_enabled(
        &mut self,
        binding_id: u64,
        enabled: bool,
    ) -> Result<(), MacroSpecError> {
        let binding = self
            .bindings
            .get_mut(&binding_id)
            .ok_or(MacroSpecError::BindingNotFound { binding_id })?;
        binding.enabled = enabled;
        Ok(())
    }

    pub fn flip_binding_polarity(
        &mut self,
        binding_id: u64,
    ) -> Result<MappingPolarity, MacroSpecError> {
        let binding = self
            .bindings
            .get_mut(&binding_id)
            .ok_or(MacroSpecError::BindingNotFound { binding_id })?;
        binding.range.flip_polarity();
        Ok(binding.range.polarity())
    }

    pub fn update_binding_curve(
        &mut self,
        binding_id: u64,
        curve: PowerCurveSpec,
    ) -> Result<(), MacroSpecError> {
        let binding = self
            .bindings
            .get_mut(&binding_id)
            .ok_or(MacroSpecError::BindingNotFound { binding_id })?;
        binding.range.set_curve(curve);
        Ok(())
    }

    pub fn set_macro_value(
        &mut self,
        macro_norm: f64,
    ) -> Result<MacroEvaluationFrame, MacroSpecError> {
        let frame = self.evaluate_at(macro_norm)?;
        self.value_norm = macro_norm;
        Ok(frame)
    }

    pub fn evaluate_at(&self, macro_norm: f64) -> Result<MacroEvaluationFrame, MacroSpecError> {
        let x = validate_unit_norm(macro_norm, "macro_norm")?;
        let mut outputs = Vec::with_capacity(self.bindings.len());
        let mut disabled_count = 0usize;
        let mut inverted_count = 0usize;
        for binding in self.bindings.values() {
            if !binding.enabled {
                disabled_count += 1;
                continue;
            }
            let normalized_value = binding.range.evaluate_normalized(x)?;
            let mapped_value = binding.range.evaluate(x)?;
            let polarity = binding.range.polarity();
            if polarity.is_inverted() {
                inverted_count += 1;
            }
            outputs.push(EvaluatedTargetOutput {
                binding_id: binding.binding_id,
                param_key: binding.param_key.clone(),
                normalized_value,
                mapped_value,
                polarity,
                sensitivity_class: binding.range.curve().sensitivity_class(),
            });
        }
        Ok(MacroEvaluationFrame {
            macro_id: self.macro_id,
            macro_norm: x,
            outputs,
            disabled_count,
            inverted_count,
        })
    }

    pub fn audit_sensitivity(
        &self,
        max_allowed_slope: f64,
        sample_steps: usize,
    ) -> Result<SensitivityAuditReport, MacroSpecError> {
        if !max_allowed_slope.is_finite() || max_allowed_slope <= 0.0 {
            return Err(MacroSpecError::InvalidSlopeLimit {
                limit: max_allowed_slope,
            });
        }
        if sample_steps < 2 {
            return Err(MacroSpecError::InvalidSampleSteps {
                steps: sample_steps,
            });
        }
        let mut findings = Vec::with_capacity(self.bindings.len());
        let mut flagged_count = 0usize;
        let mut all_monotonic = true;
        let step_f = sample_steps as f64;
        for binding in self.bindings.values() {
            let mut prev = binding.range.evaluate(0.0)?;
            let mut max_abs_slope = 0.0f64;
            let mut monotonic_ok = true;
            for idx in 1..=sample_steps {
                let x = (idx as f64 / step_f).clamp(0.0, 1.0);
                let cur = binding.range.evaluate(x)?;
                let delta = cur - prev;
                let norm_delta = delta / binding.range.span();
                let abs_slope = (norm_delta * step_f).abs();
                if abs_slope > max_abs_slope {
                    max_abs_slope = abs_slope;
                }
                match binding.range.polarity() {
                    MappingPolarity::Normal => {
                        if delta < -1e-12 {
                            monotonic_ok = false;
                        }
                    }
                    MappingPolarity::Inverted => {
                        if delta > 1e-12 {
                            monotonic_ok = false;
                        }
                    }
                }
                prev = cur;
            }
            let exceeded_limit = max_abs_slope > max_allowed_slope + 1e-9;
            if exceeded_limit {
                flagged_count += 1;
            }
            if !monotonic_ok {
                all_monotonic = false;
            }
            findings.push(TargetSensitivityFinding {
                binding_id: binding.binding_id,
                param_key: binding.param_key.clone(),
                max_abs_slope,
                exceeded_limit,
                monotonic_ok,
                sensitivity_class: binding.range.curve().sensitivity_class(),
            });
        }
        Ok(SensitivityAuditReport {
            macro_id: self.macro_id,
            max_allowed_slope,
            sample_steps,
            findings,
            flagged_count,
            all_monotonic,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroBankSummary {
    pub total_macros: usize,
    pub total_bindings: usize,
    pub enabled_bindings: usize,
    pub inverted_bindings: usize,
    pub shared_param_count: usize,
}

#[derive(Debug, Clone)]
pub struct MacroBankRegistry {
    allow_shared_targets: bool,
    macros: BTreeMap<u64, MacroKnobSpec>,
}

impl MacroBankRegistry {
    pub fn new(allow_shared_targets: bool) -> Self {
        Self {
            allow_shared_targets,
            macros: BTreeMap::new(),
        }
    }

    pub fn allow_shared_targets(&self) -> bool {
        self.allow_shared_targets
    }

    pub fn register_macro(&mut self, macro_spec: MacroKnobSpec) -> Result<(), MacroSpecError> {
        let id = macro_spec.macro_id();
        if self.macros.contains_key(&id) {
            return Err(MacroSpecError::DuplicateMacroId { macro_id: id });
        }
        if !self.allow_shared_targets {
            for param_key in &macro_spec.param_keys {
                if let Some(existing_id) = self.find_macro_owning_param(param_key) {
                    return Err(MacroSpecError::SharedTargetConflict {
                        param_key: param_key.clone(),
                        existing_macro_id: existing_id,
                        new_macro_id: id,
                    });
                }
            }
        }
        self.macros.insert(id, macro_spec);
        Ok(())
    }

    pub fn get_macro(&self, macro_id: u64) -> Option<&MacroKnobSpec> {
        self.macros.get(&macro_id)
    }

    pub fn get_macro_mut(&mut self, macro_id: u64) -> Option<&mut MacroKnobSpec> {
        self.macros.get_mut(&macro_id)
    }

    pub fn assign_binding(
        &mut self,
        macro_id: u64,
        binding: MacroTargetBinding,
    ) -> Result<(), MacroSpecError> {
        if !self.macros.contains_key(&macro_id) {
            return Err(MacroSpecError::MacroNotFound { macro_id });
        }
        if !self.allow_shared_targets
            && let Some(existing_id) = self.find_macro_owning_param(&binding.param_key)
            && existing_id != macro_id
        {
            return Err(MacroSpecError::SharedTargetConflict {
                param_key: binding.param_key,
                existing_macro_id: existing_id,
                new_macro_id: macro_id,
            });
        }
        let spec = self
            .macros
            .get_mut(&macro_id)
            .ok_or(MacroSpecError::MacroNotFound { macro_id })?;
        spec.add_binding(binding)
    }

    fn find_macro_owning_param(&self, param_key: &str) -> Option<u64> {
        for (macro_id, spec) in &self.macros {
            if spec.param_keys.contains(param_key) {
                return Some(*macro_id);
            }
        }
        None
    }

    pub fn detect_shared_targets(&self) -> BTreeMap<String, BTreeSet<u64>> {
        let mut owners: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
        for (macro_id, spec) in &self.macros {
            for param_key in &spec.param_keys {
                owners
                    .entry(param_key.clone())
                    .or_default()
                    .insert(*macro_id);
            }
        }
        owners.retain(|_, set| set.len() > 1);
        owners
    }

    pub fn bank_summary(&self) -> MacroBankSummary {
        let mut total_bindings = 0usize;
        let mut enabled_bindings = 0usize;
        let mut inverted_bindings = 0usize;
        for spec in self.macros.values() {
            total_bindings += spec.bindings.len();
            for binding in spec.bindings.values() {
                if binding.enabled {
                    enabled_bindings += 1;
                }
                if binding.range.polarity().is_inverted() {
                    inverted_bindings += 1;
                }
            }
        }
        MacroBankSummary {
            total_macros: self.macros.len(),
            total_bindings,
            enabled_bindings,
            inverted_bindings,
            shared_param_count: self.detect_shared_targets().len(),
        }
    }
}

#[cfg(test)]
mod tests;
