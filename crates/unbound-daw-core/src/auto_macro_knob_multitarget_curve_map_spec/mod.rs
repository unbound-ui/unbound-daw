use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const UNIT_MIN: f64 = 0.0;
const UNIT_MAX: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroKnobId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MappingId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VariationId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroPolarity {
    Normal,
    Inverted,
}

impl MacroPolarity {
    pub fn apply(self, shaped: f64) -> f64 {
        let clamped = shaped.clamp(UNIT_MIN, UNIT_MAX);
        match self {
            Self::Normal => clamped,
            Self::Inverted => UNIT_MAX - clamped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransferCurve {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { base: f64 },
    SCurve { steepness: f64 },
    Stepped { steps: u32 },
}

impl TransferCurve {
    pub fn validate(&self) -> Result<(), MacroMapError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(MacroMapError::InvalidCurveParameter {
                        detail: "指数曲线的指数参数必须为大于零的有限数值".to_string(),
                    });
                }
                Ok(())
            }
            Self::Logarithmic { base } => {
                if !base.is_finite() || base <= 1.0 {
                    return Err(MacroMapError::InvalidCurveParameter {
                        detail: "对数曲线的底数参数必须为大于一的有限数值".to_string(),
                    });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 {
                    return Err(MacroMapError::InvalidCurveParameter {
                        detail: "S型曲线的陡峭度参数必须为大于零的有限数值".to_string(),
                    });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if steps < 2 {
                    return Err(MacroMapError::InvalidCurveParameter {
                        detail: "阶梯量化曲线的档位数量必须不少于两档".to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, normalized_input: f64) -> Result<f64, MacroMapError> {
        if !normalized_input.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "曲线归一化输入".to_string(),
            });
        }
        self.validate()?;
        let x = normalized_input.clamp(UNIT_MIN, UNIT_MAX);
        let y = match *self {
            Self::Linear => x,
            Self::Exponential { exponent } => x.powf(exponent),
            Self::Logarithmic { base } => (1.0 + (base - 1.0) * x).ln() / base.ln(),
            Self::SCurve { steepness } => {
                let s0 = logistic_value(UNIT_MIN, steepness);
                let s1 = logistic_value(UNIT_MAX, steepness);
                let sx = logistic_value(x, steepness);
                let denom = s1 - s0;
                if denom.abs() <= f64::EPSILON {
                    x
                } else {
                    (sx - s0) / denom
                }
            }
            Self::Stepped { steps } => {
                let max_index = steps - 1;
                let raw_index = (x * f64::from(steps)).floor();
                let clamped_index = if raw_index <= 0.0 {
                    0_u32
                } else if raw_index >= f64::from(max_index) {
                    max_index
                } else {
                    raw_index as u32
                };
                f64::from(clamped_index) / f64::from(max_index)
            }
        };
        Ok(y.clamp(UNIT_MIN, UNIT_MAX))
    }
}

fn logistic_value(x: f64, steepness: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - 0.5)).exp())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictArbitrationMode {
    HighestPriority,
    AdditiveFromDefault,
    WeightedAverage,
    MaxValue,
    MinValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfRangePolicy {
    ClampToHardBounds,
    RejectOutOfBounds,
    FoldIntoBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VariationInterpMode {
    Linear,
    SmoothStep,
    SmootherStep,
    Curve(TransferCurve),
}

impl VariationInterpMode {
    pub fn validate(&self) -> Result<(), MacroMapError> {
        match self {
            Self::Linear | Self::SmoothStep | Self::SmootherStep => Ok(()),
            Self::Curve(curve) => curve.validate(),
        }
    }

    pub fn ease(&self, progress: f64) -> Result<f64, MacroMapError> {
        if !progress.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "变体插值进度".to_string(),
            });
        }
        self.validate()?;
        let t = progress.clamp(UNIT_MIN, UNIT_MAX);
        let eased = match self {
            Self::Linear => t,
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::SmootherStep => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
            Self::Curve(curve) => curve.evaluate(t)?,
        };
        Ok(eased.clamp(UNIT_MIN, UNIT_MAX))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroMapError {
    NonFiniteNumber {
        field: String,
    },
    InvalidRange {
        min: f64,
        max: f64,
    },
    InvalidCurveParameter {
        detail: String,
    },
    InvalidWeight {
        weight: f64,
    },
    ZeroTotalWeight {
        target_id: TargetParamId,
    },
    DuplicateMacroKnob {
        macro_id: MacroKnobId,
    },
    DuplicateTargetParam {
        target_id: TargetParamId,
    },
    DuplicateMapping {
        mapping_id: MappingId,
    },
    DuplicateVariation {
        variation_id: VariationId,
    },
    UnknownMacroKnob {
        macro_id: MacroKnobId,
    },
    UnknownTargetParam {
        target_id: TargetParamId,
    },
    UnknownMapping {
        mapping_id: MappingId,
    },
    UnknownVariation {
        variation_id: VariationId,
    },
    TargetOutOfBounds {
        target_id: TargetParamId,
        raw_value: f64,
        hard_min: f64,
        hard_max: f64,
    },
    EmptyName {
        entity: String,
    },
}

impl fmt::Display for MacroMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteNumber { field } => {
                write!(f, "字段「{field}」包含非有限数值，无法参与映射计算")
            }
            Self::InvalidRange { min, max } => {
                write!(f, "参数范围无效：最小值 {min} 不能大于最大值 {max}")
            }
            Self::InvalidCurveParameter { detail } => {
                write!(f, "非线性传递函数参数无效：{detail}")
            }
            Self::InvalidWeight { weight } => {
                write!(f, "绑定权重无效：{weight} 必须为非负有限数值")
            }
            Self::ZeroTotalWeight { target_id } => {
                write!(
                    f,
                    "目标参数 {} 在加权平均仲裁模式下的有效总权重为零",
                    target_id.0
                )
            }
            Self::DuplicateMacroKnob { macro_id } => {
                write!(f, "宏旋钮编号 {} 已存在，禁止重复注册", macro_id.0)
            }
            Self::DuplicateTargetParam { target_id } => {
                write!(f, "目标参数编号 {} 已存在，禁止重复注册", target_id.0)
            }
            Self::DuplicateMapping { mapping_id } => {
                write!(f, "映射绑定编号 {} 已存在，禁止重复添加", mapping_id.0)
            }
            Self::DuplicateVariation { variation_id } => {
                write!(f, "快照变体编号 {} 已存在，禁止重复注册", variation_id.0)
            }
            Self::UnknownMacroKnob { macro_id } => {
                write!(f, "未找到编号为 {} 的宏旋钮定义", macro_id.0)
            }
            Self::UnknownTargetParam { target_id } => {
                write!(f, "未找到编号为 {} 的目标参数定义", target_id.0)
            }
            Self::UnknownMapping { mapping_id } => {
                write!(f, "未找到编号为 {} 的映射绑定记录", mapping_id.0)
            }
            Self::UnknownVariation { variation_id } => {
                write!(f, "未找到编号为 {} 的宏快照变体", variation_id.0)
            }
            Self::TargetOutOfBounds {
                target_id,
                raw_value,
                hard_min,
                hard_max,
            } => {
                write!(
                    f,
                    "目标参数 {} 计算值 {raw_value} 超出硬边界 [{hard_min}, {hard_max}]，已被越界保护拒绝",
                    target_id.0
                )
            }
            Self::EmptyName { entity } => {
                write!(f, "「{entity}」名称不能为空白字符")
            }
        }
    }
}

impl Error for MacroMapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSpec {
    pub id: MacroKnobId,
    pub name: String,
    pub default_value: f64,
}

impl MacroKnobSpec {
    pub fn validate(&self) -> Result<(), MacroMapError> {
        if self.name.trim().is_empty() {
            return Err(MacroMapError::EmptyName {
                entity: "宏旋钮".to_string(),
            });
        }
        if !self.default_value.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "宏旋钮默认值".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParamSpec {
    pub id: TargetParamId,
    pub name: String,
    pub hard_min: f64,
    pub hard_max: f64,
    pub default_value: f64,
    pub arbitration: ConflictArbitrationMode,
    pub out_of_range: OutOfRangePolicy,
}

impl TargetParamSpec {
    pub fn validate(&self) -> Result<(), MacroMapError> {
        if self.name.trim().is_empty() {
            return Err(MacroMapError::EmptyName {
                entity: "目标参数".to_string(),
            });
        }
        if !self.hard_min.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "目标参数硬下限".to_string(),
            });
        }
        if !self.hard_max.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "目标参数硬上限".to_string(),
            });
        }
        if !self.default_value.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "目标参数默认值".to_string(),
            });
        }
        if self.hard_min >= self.hard_max {
            return Err(MacroMapError::InvalidRange {
                min: self.hard_min,
                max: self.hard_max,
            });
        }
        if self.default_value < self.hard_min || self.default_value > self.hard_max {
            return Err(MacroMapError::TargetOutOfBounds {
                target_id: self.id,
                raw_value: self.default_value,
                hard_min: self.hard_min,
                hard_max: self.hard_max,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroTargetBinding {
    pub mapping_id: MappingId,
    pub macro_id: MacroKnobId,
    pub target_id: TargetParamId,
    pub range_min: f64,
    pub range_max: f64,
    pub polarity: MacroPolarity,
    pub curve: TransferCurve,
    pub weight: f64,
    pub priority: u32,
    pub enabled: bool,
}

impl MacroTargetBinding {
    pub fn validate(&self) -> Result<(), MacroMapError> {
        if !self.range_min.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "映射范围最小值".to_string(),
            });
        }
        if !self.range_max.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "映射范围最大值".to_string(),
            });
        }
        if self.range_min > self.range_max {
            return Err(MacroMapError::InvalidRange {
                min: self.range_min,
                max: self.range_max,
            });
        }
        if !self.weight.is_finite() || self.weight < 0.0 {
            return Err(MacroMapError::InvalidWeight {
                weight: self.weight,
            });
        }
        self.curve.validate()?;
        Ok(())
    }

    pub fn map_value(&self, macro_value: f64) -> Result<(f64, f64, f64), MacroMapError> {
        self.validate()?;
        if !macro_value.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "宏旋钮当前值".to_string(),
            });
        }
        let clamped_input = macro_value.clamp(UNIT_MIN, UNIT_MAX);
        let shaped = self.curve.evaluate(clamped_input)?;
        let polarized = self.polarity.apply(shaped);
        let mapped = self.range_min + (self.range_max - self.range_min) * polarized;
        Ok((shaped, polarized, mapped))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroContribution {
    pub mapping_id: MappingId,
    pub macro_id: MacroKnobId,
    pub macro_value: f64,
    pub shaped_value: f64,
    pub polarized_value: f64,
    pub mapped_value: f64,
    pub weight: f64,
    pub priority: u32,
    pub is_winner: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluation {
    pub target_id: TargetParamId,
    pub raw_value: f64,
    pub final_value: f64,
    pub clamped: bool,
    pub winning_mapping_id: Option<MappingId>,
    pub contributors: Vec<MacroContribution>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroVariation {
    pub id: VariationId,
    pub name: String,
    pub macro_values: BTreeMap<MacroKnobId, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixEvaluationReport {
    pub macro_values: BTreeMap<MacroKnobId, f64>,
    pub targets: BTreeMap<TargetParamId, TargetEvaluation>,
}

#[derive(Debug, Clone, Default)]
pub struct MacroMappingMatrix {
    macros: BTreeMap<MacroKnobId, MacroKnobSpec>,
    macro_values: BTreeMap<MacroKnobId, f64>,
    targets: BTreeMap<TargetParamId, TargetParamSpec>,
    bindings: BTreeMap<MappingId, MacroTargetBinding>,
    variations: BTreeMap<VariationId, MacroVariation>,
}

impl MacroMappingMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_macro(&mut self, spec: MacroKnobSpec) -> Result<(), MacroMapError> {
        spec.validate()?;
        if self.macros.contains_key(&spec.id) {
            return Err(MacroMapError::DuplicateMacroKnob { macro_id: spec.id });
        }
        let clamped_default = spec.default_value.clamp(UNIT_MIN, UNIT_MAX);
        let id = spec.id;
        self.macros.insert(id, spec);
        self.macro_values.insert(id, clamped_default);
        Ok(())
    }

    pub fn register_target(&mut self, spec: TargetParamSpec) -> Result<(), MacroMapError> {
        spec.validate()?;
        if self.targets.contains_key(&spec.id) {
            return Err(MacroMapError::DuplicateTargetParam { target_id: spec.id });
        }
        self.targets.insert(spec.id, spec);
        Ok(())
    }

    pub fn add_binding(&mut self, binding: MacroTargetBinding) -> Result<(), MacroMapError> {
        binding.validate()?;
        if !self.macros.contains_key(&binding.macro_id) {
            return Err(MacroMapError::UnknownMacroKnob {
                macro_id: binding.macro_id,
            });
        }
        if !self.targets.contains_key(&binding.target_id) {
            return Err(MacroMapError::UnknownTargetParam {
                target_id: binding.target_id,
            });
        }
        if self.bindings.contains_key(&binding.mapping_id) {
            return Err(MacroMapError::DuplicateMapping {
                mapping_id: binding.mapping_id,
            });
        }
        self.bindings.insert(binding.mapping_id, binding);
        Ok(())
    }

    pub fn set_binding_enabled(
        &mut self,
        mapping_id: MappingId,
        enabled: bool,
    ) -> Result<(), MacroMapError> {
        let Some(binding) = self.bindings.get_mut(&mapping_id) else {
            return Err(MacroMapError::UnknownMapping { mapping_id });
        };
        binding.enabled = enabled;
        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        mapping_id: MappingId,
    ) -> Result<MacroTargetBinding, MacroMapError> {
        let Some(removed) = self.bindings.remove(&mapping_id) else {
            return Err(MacroMapError::UnknownMapping { mapping_id });
        };
        Ok(removed)
    }

    pub fn set_macro_value(
        &mut self,
        macro_id: MacroKnobId,
        value: f64,
    ) -> Result<f64, MacroMapError> {
        if !value.is_finite() {
            return Err(MacroMapError::NonFiniteNumber {
                field: "宏旋钮设定值".to_string(),
            });
        }
        if !self.macros.contains_key(&macro_id) {
            return Err(MacroMapError::UnknownMacroKnob { macro_id });
        }
        let clamped = value.clamp(UNIT_MIN, UNIT_MAX);
        self.macro_values.insert(macro_id, clamped);
        Ok(clamped)
    }

    pub fn macro_value(&self, macro_id: MacroKnobId) -> Result<f64, MacroMapError> {
        let Some(&value) = self.macro_values.get(&macro_id) else {
            return Err(MacroMapError::UnknownMacroKnob { macro_id });
        };
        Ok(value)
    }

    pub fn bound_targets_for_macro(
        &self,
        macro_id: MacroKnobId,
    ) -> Result<BTreeSet<TargetParamId>, MacroMapError> {
        if !self.macros.contains_key(&macro_id) {
            return Err(MacroMapError::UnknownMacroKnob { macro_id });
        }
        let mut set = BTreeSet::new();
        for binding in self.bindings.values() {
            if binding.enabled && binding.macro_id == macro_id {
                set.insert(binding.target_id);
            }
        }
        Ok(set)
    }

    pub fn active_macros_for_target(
        &self,
        target_id: TargetParamId,
    ) -> Result<BTreeSet<MacroKnobId>, MacroMapError> {
        if !self.targets.contains_key(&target_id) {
            return Err(MacroMapError::UnknownTargetParam { target_id });
        }
        let mut set = BTreeSet::new();
        for binding in self.bindings.values() {
            if binding.enabled && binding.target_id == target_id {
                set.insert(binding.macro_id);
            }
        }
        Ok(set)
    }

    pub fn evaluate_target(
        &self,
        target_id: TargetParamId,
    ) -> Result<TargetEvaluation, MacroMapError> {
        let Some(target) = self.targets.get(&target_id) else {
            return Err(MacroMapError::UnknownTargetParam { target_id });
        };
        let mut contributors = Vec::new();
        for binding in self.bindings.values() {
            if !binding.enabled || binding.target_id != target_id {
                continue;
            }
            let macro_value = self.macro_value(binding.macro_id)?;
            let (shaped_value, polarized_value, mapped_value) = binding.map_value(macro_value)?;
            contributors.push(MacroContribution {
                mapping_id: binding.mapping_id,
                macro_id: binding.macro_id,
                macro_value,
                shaped_value,
                polarized_value,
                mapped_value,
                weight: binding.weight,
                priority: binding.priority,
                is_winner: false,
            });
        }

        let mut diagnostics = Vec::new();
        if contributors.is_empty() {
            diagnostics.push("当前目标参数无激活宏绑定，保持默认值输出".to_string());
            return Ok(TargetEvaluation {
                target_id,
                raw_value: target.default_value,
                final_value: target.default_value,
                clamped: false,
                winning_mapping_id: None,
                contributors,
                diagnostics,
            });
        }

        let (raw_value, winning_mapping_id) =
            arbitrate_contributions(target, &mut contributors, &mut diagnostics)?;
        let (final_value, clamped) =
            apply_out_of_range_protection(target, raw_value, &mut diagnostics)?;

        Ok(TargetEvaluation {
            target_id,
            raw_value,
            final_value,
            clamped,
            winning_mapping_id,
            contributors,
            diagnostics,
        })
    }

    pub fn evaluate_all(&self) -> Result<MatrixEvaluationReport, MacroMapError> {
        let mut targets = BTreeMap::new();
        for &target_id in self.targets.keys() {
            let eval = self.evaluate_target(target_id)?;
            targets.insert(target_id, eval);
        }
        Ok(MatrixEvaluationReport {
            macro_values: self.macro_values.clone(),
            targets,
        })
    }

    pub fn capture_variation(
        &mut self,
        id: VariationId,
        name: String,
    ) -> Result<MacroVariation, MacroMapError> {
        if name.trim().is_empty() {
            return Err(MacroMapError::EmptyName {
                entity: "宏快照变体".to_string(),
            });
        }
        if self.variations.contains_key(&id) {
            return Err(MacroMapError::DuplicateVariation { variation_id: id });
        }
        let variation = MacroVariation {
            id,
            name,
            macro_values: self.macro_values.clone(),
        };
        self.variations.insert(id, variation.clone());
        Ok(variation)
    }

    pub fn register_variation(&mut self, variation: MacroVariation) -> Result<(), MacroMapError> {
        if variation.name.trim().is_empty() {
            return Err(MacroMapError::EmptyName {
                entity: "宏快照变体".to_string(),
            });
        }
        if self.variations.contains_key(&variation.id) {
            return Err(MacroMapError::DuplicateVariation {
                variation_id: variation.id,
            });
        }
        let mut sanitized = BTreeMap::new();
        for (&macro_id, &val) in &variation.macro_values {
            if !self.macros.contains_key(&macro_id) {
                return Err(MacroMapError::UnknownMacroKnob { macro_id });
            }
            if !val.is_finite() {
                return Err(MacroMapError::NonFiniteNumber {
                    field: "快照变体宏数值".to_string(),
                });
            }
            sanitized.insert(macro_id, val.clamp(UNIT_MIN, UNIT_MAX));
        }
        let stored = MacroVariation {
            id: variation.id,
            name: variation.name,
            macro_values: sanitized,
        };
        self.variations.insert(stored.id, stored);
        Ok(())
    }

    pub fn variation_ids(&self) -> BTreeSet<VariationId> {
        self.variations.keys().copied().collect()
    }

    pub fn recall_variation(
        &mut self,
        id: VariationId,
    ) -> Result<MatrixEvaluationReport, MacroMapError> {
        let Some(variation) = self.variations.get(&id).cloned() else {
            return Err(MacroMapError::UnknownVariation { variation_id: id });
        };
        for (&macro_id, &val) in &variation.macro_values {
            self.macro_values.insert(macro_id, val);
        }
        self.evaluate_all()
    }

    pub fn interpolate_variations(
        &self,
        from_id: VariationId,
        to_id: VariationId,
        progress: f64,
        mode: &VariationInterpMode,
    ) -> Result<BTreeMap<MacroKnobId, f64>, MacroMapError> {
        let Some(from_var) = self.variations.get(&from_id) else {
            return Err(MacroMapError::UnknownVariation {
                variation_id: from_id,
            });
        };
        let Some(to_var) = self.variations.get(&to_id) else {
            return Err(MacroMapError::UnknownVariation {
                variation_id: to_id,
            });
        };
        let eased = mode.ease(progress)?;
        let mut result = BTreeMap::new();
        for (&macro_id, spec) in &self.macros {
            let fallback = match self.macro_values.get(&macro_id) {
                Some(&v) => v,
                None => spec.default_value.clamp(UNIT_MIN, UNIT_MAX),
            };
            let a = match from_var.macro_values.get(&macro_id) {
                Some(&v) => v,
                None => fallback,
            };
            let b = match to_var.macro_values.get(&macro_id) {
                Some(&v) => v,
                None => fallback,
            };
            let interpolated = (a + (b - a) * eased).clamp(UNIT_MIN, UNIT_MAX);
            result.insert(macro_id, interpolated);
        }
        Ok(result)
    }

    pub fn apply_variation_morph(
        &mut self,
        from_id: VariationId,
        to_id: VariationId,
        progress: f64,
        mode: &VariationInterpMode,
    ) -> Result<MatrixEvaluationReport, MacroMapError> {
        let next_values = self.interpolate_variations(from_id, to_id, progress, mode)?;
        for (macro_id, val) in next_values {
            self.macro_values.insert(macro_id, val);
        }
        self.evaluate_all()
    }
}

fn arbitrate_contributions(
    target: &TargetParamSpec,
    contributors: &mut [MacroContribution],
    diagnostics: &mut Vec<String>,
) -> Result<(f64, Option<MappingId>), MacroMapError> {
    let multi = contributors.len() > 1;
    match target.arbitration {
        ConflictArbitrationMode::HighestPriority => {
            let mut best_index = 0_usize;
            for (idx, item) in contributors.iter().enumerate().skip(1) {
                let best = &contributors[best_index];
                if item.priority > best.priority
                    || (item.priority == best.priority && item.mapping_id > best.mapping_id)
                {
                    best_index = idx;
                }
            }
            contributors[best_index].is_winner = true;
            let winner = &contributors[best_index];
            if multi {
                diagnostics.push(format!(
                    "多宏冲突已按最高优先级仲裁：映射 {}（优先级 {}）胜出",
                    winner.mapping_id.0, winner.priority
                ));
            }
            Ok((winner.mapped_value, Some(winner.mapping_id)))
        }
        ConflictArbitrationMode::AdditiveFromDefault => {
            let mut total = target.default_value;
            for item in contributors.iter_mut() {
                item.is_winner = true;
                total += (item.mapped_value - target.default_value) * item.weight;
            }
            if multi {
                diagnostics.push("多宏调制已按默认值基准执行加权叠加".to_string());
            }
            Ok((total, None))
        }
        ConflictArbitrationMode::WeightedAverage => {
            let mut weighted_sum = 0.0;
            let mut total_weight = 0.0;
            for item in contributors.iter_mut() {
                item.is_winner = item.weight > 0.0;
                weighted_sum += item.mapped_value * item.weight;
                total_weight += item.weight;
            }
            if total_weight <= 0.0 {
                return Err(MacroMapError::ZeroTotalWeight {
                    target_id: target.id,
                });
            }
            if multi {
                diagnostics.push("多宏调制已按权重执行加权平均融合".to_string());
            }
            Ok((weighted_sum / total_weight, None))
        }
        ConflictArbitrationMode::MaxValue => {
            let mut best_index = 0_usize;
            for (idx, item) in contributors.iter().enumerate().skip(1) {
                let best = &contributors[best_index];
                if item.mapped_value > best.mapped_value
                    || (item.mapped_value == best.mapped_value && item.priority > best.priority)
                {
                    best_index = idx;
                }
            }
            contributors[best_index].is_winner = true;
            let winner = &contributors[best_index];
            if multi {
                diagnostics.push(format!(
                    "多宏冲突已按最大值仲裁：映射 {} 胜出",
                    winner.mapping_id.0
                ));
            }
            Ok((winner.mapped_value, Some(winner.mapping_id)))
        }
        ConflictArbitrationMode::MinValue => {
            let mut best_index = 0_usize;
            for (idx, item) in contributors.iter().enumerate().skip(1) {
                let best = &contributors[best_index];
                if item.mapped_value < best.mapped_value
                    || (item.mapped_value == best.mapped_value && item.priority > best.priority)
                {
                    best_index = idx;
                }
            }
            contributors[best_index].is_winner = true;
            let winner = &contributors[best_index];
            if multi {
                diagnostics.push(format!(
                    "多宏冲突已按最小值仲裁：映射 {} 胜出",
                    winner.mapping_id.0
                ));
            }
            Ok((winner.mapped_value, Some(winner.mapping_id)))
        }
    }
}

fn apply_out_of_range_protection(
    target: &TargetParamSpec,
    raw_value: f64,
    diagnostics: &mut Vec<String>,
) -> Result<(f64, bool), MacroMapError> {
    if !raw_value.is_finite() {
        return Err(MacroMapError::NonFiniteNumber {
            field: "目标参数仲裁输出值".to_string(),
        });
    }
    if raw_value >= target.hard_min && raw_value <= target.hard_max {
        return Ok((raw_value, false));
    }
    match target.out_of_range {
        OutOfRangePolicy::ClampToHardBounds => {
            let clamped = raw_value.clamp(target.hard_min, target.hard_max);
            diagnostics.push(format!(
                "目标参数 {} 计算值 {raw_value:.4} 越界，已钳位至硬边界 [{}, {}]",
                target.id.0, target.hard_min, target.hard_max
            ));
            Ok((clamped, true))
        }
        OutOfRangePolicy::RejectOutOfBounds => Err(MacroMapError::TargetOutOfBounds {
            target_id: target.id,
            raw_value,
            hard_min: target.hard_min,
            hard_max: target.hard_max,
        }),
        OutOfRangePolicy::FoldIntoBounds => {
            let span = target.hard_max - target.hard_min;
            let period = 2.0 * span;
            let shifted = (raw_value - target.hard_min).rem_euclid(period);
            let folded = if shifted <= span {
                target.hard_min + shifted
            } else {
                target.hard_max - (shifted - span)
            };
            let bounded = folded.clamp(target.hard_min, target.hard_max);
            diagnostics.push(format!(
                "目标参数 {} 计算值 {raw_value:.4} 越界，已执行三角波折叠回硬边界 [{}, {}]",
                target.id.0, target.hard_min, target.hard_max
            ));
            Ok((bounded, true))
        }
    }
}

#[cfg(test)]
mod tests;
