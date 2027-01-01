use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

pub fn normalized_min() -> f64 {
    0.0
}

pub fn normalized_max() -> f64 {
    1.0
}

pub fn default_audit_epsilon() -> f64 {
    1e-9
}

pub fn max_macro_count() -> usize {
    128
}

pub fn max_bindings_per_macro() -> usize {
    256
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroSpecError {
    EmptyIdentifier { field: &'static str },
    NonFiniteValue { field: &'static str },
    OutOfNormalizedRange { field: &'static str, value: f64 },
    InvalidDisplayRange { value: f64, min: f64, max: f64 },
    InvalidStepCount { steps: u32 },
    InvalidCurveParameter { curve: &'static str, value: f64 },
    InvalidBoundaryRange { min: f64, max: f64 },
    InvalidSoftClipKnee { knee: f64, max_knee: f64 },
    InvalidMorphAlpha { alpha: f64 },
    InvalidRandomRange { min: f64, max: f64 },
    InvalidAuditEpsilon { epsilon: f64 },
    DuplicateMacro { macro_id: String },
    MacroNotFound { macro_id: String },
    MacroLocked { macro_id: String },
    MacroCapacityExceeded { limit: usize },
    DuplicateBindingId { binding_id: String },
    DuplicateMacroTargetBinding { macro_id: String, target: String },
    BindingNotFound { binding_id: String },
    BindingCapacityExceeded { macro_id: String, limit: usize },
    SelfDependency { macro_id: String },
    CyclicDependency { cycle: Vec<String> },
    DuplicateMacroLink { source: String, target: String },
    SnapshotAlreadyExists { snapshot_id: String },
    SnapshotNotFound { snapshot_id: String },
}

impl fmt::Display for MacroSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段“{}”不能为空白字符串", field),
            Self::NonFiniteValue { field } => write!(f, "字段“{}”必须为有限实数", field),
            Self::OutOfNormalizedRange { field, value } => {
                write!(
                    f,
                    "字段“{}”的数值 {} 超出归一化区间 [0.0, 1.0]",
                    field, value
                )
            }
            Self::InvalidDisplayRange { value, min, max } => {
                write!(f, "旋钮显示值 {} 超出允许区间 [{}, {}]", value, min, max)
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "步进量化格数 {} 无效，必须不少于 2", steps)
            }
            Self::InvalidCurveParameter { curve, value } => {
                write!(
                    f,
                    "响应曲线“{}”的参数 {} 无效，必须为大于 0 的有限实数",
                    curve, value
                )
            }
            Self::InvalidBoundaryRange { min, max } => {
                write!(f, "边界保护范围无效：下限 {} 不能大于上限 {}", min, max)
            }
            Self::InvalidSoftClipKnee { knee, max_knee } => {
                write!(
                    f,
                    "软限幅拐点宽度 {} 无效，必须处于 (0.0, {}] 区间内",
                    knee, max_knee
                )
            }
            Self::InvalidMorphAlpha { alpha } => {
                write!(f, "快照插值系数 {} 无效，必须位于 [0.0, 1.0] 区间内", alpha)
            }
            Self::InvalidRandomRange { min, max } => {
                write!(
                    f,
                    "随机化安全范围 [{}, {}] 无效，必须满足 0.0 <= 最小值 <= 最大值 <= 1.0",
                    min, max
                )
            }
            Self::InvalidAuditEpsilon { epsilon } => {
                write!(f, "审计差异阈值 {} 无效，必须为非负有限实数", epsilon)
            }
            Self::DuplicateMacro { macro_id } => {
                write!(f, "宏旋钮“{}”已存在，禁止重复注册", macro_id)
            }
            Self::MacroNotFound { macro_id } => write!(f, "未找到宏旋钮“{}”", macro_id),
            Self::MacroLocked { macro_id } => {
                write!(f, "宏旋钮“{}”已锁定，禁止修改其数值", macro_id)
            }
            Self::MacroCapacityExceeded { limit } => {
                write!(f, "宏旋钮注册数量已达上限 {}", limit)
            }
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "绑定标识“{}”已存在，禁止重复注册", binding_id)
            }
            Self::DuplicateMacroTargetBinding { macro_id, target } => {
                write!(
                    f,
                    "宏旋钮“{}”已绑定目标参数“{}”，禁止重复绑定",
                    macro_id, target
                )
            }
            Self::BindingNotFound { binding_id } => write!(f, "未找到绑定条目“{}”", binding_id),
            Self::BindingCapacityExceeded { macro_id, limit } => {
                write!(f, "宏旋钮“{}”的绑定数量已达上限 {}", macro_id, limit)
            }
            Self::SelfDependency { macro_id } => {
                write!(f, "宏旋钮“{}”不能指向自身形成自环依赖", macro_id)
            }
            Self::CyclicDependency { cycle } => {
                write!(f, "检测到宏级联循环依赖：{}", cycle.join(" -> "))
            }
            Self::DuplicateMacroLink { source, target } => {
                write!(
                    f,
                    "宏级联连接“{} -> {}”已存在，禁止重复添加",
                    source, target
                )
            }
            Self::SnapshotAlreadyExists { snapshot_id } => {
                write!(f, "宏快照“{}”已存在，禁止重复保存", snapshot_id)
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到宏快照“{}”", snapshot_id)
            }
        }
    }
}

impl std::error::Error for MacroSpecError {}

fn validate_non_empty(field: &'static str, text: &str) -> Result<(), MacroSpecError> {
    if text.trim().is_empty() {
        return Err(MacroSpecError::EmptyIdentifier { field });
    }
    Ok(())
}

fn validate_finite(field: &'static str, value: f64) -> Result<(), MacroSpecError> {
    if !value.is_finite() {
        return Err(MacroSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn validate_normalized(field: &'static str, value: f64) -> Result<(), MacroSpecError> {
    validate_finite(field, value)?;
    if value < normalized_min() || value > normalized_max() {
        return Err(MacroSpecError::OutOfNormalizedRange { field, value });
    }
    Ok(())
}

fn quantize_normalized(value: f64, step_count: Option<u32>) -> f64 {
    let clamped = value.clamp(normalized_min(), normalized_max());
    match step_count {
        None => clamped,
        Some(steps) => {
            if steps <= 1 {
                return clamped;
            }
            let intervals = f64::from(steps - 1);
            ((clamped * intervals).round() / intervals).clamp(normalized_min(), normalized_max())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroDisplayMode {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnob {
    pub id: String,
    pub name: String,
    pub group_tag: String,
    pub value: f64,
    pub default_value: f64,
    pub display_mode: MacroDisplayMode,
    pub step_count: Option<u32>,
    pub locked: bool,
    pub bypassed: bool,
}

impl MacroKnob {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        group_tag: impl Into<String>,
        default_value: f64,
        display_mode: MacroDisplayMode,
        step_count: Option<u32>,
    ) -> Result<Self, MacroSpecError> {
        let id = id.into();
        let name = name.into();
        let group_tag = group_tag.into();
        validate_non_empty("宏旋钮标识", &id)?;
        validate_non_empty("宏旋钮名称", &name)?;
        validate_non_empty("分组标签", &group_tag)?;
        validate_normalized("默认复位值", default_value)?;
        if let Some(steps) = step_count {
            if steps < 2 {
                return Err(MacroSpecError::InvalidStepCount { steps });
            }
        }
        let quantized_default = quantize_normalized(default_value, step_count);
        Ok(Self {
            id,
            name,
            group_tag,
            value: quantized_default,
            default_value: quantized_default,
            display_mode,
            step_count,
            locked: false,
            bypassed: false,
        })
    }

    pub fn display_value(&self) -> f64 {
        match self.display_mode {
            MacroDisplayMode::Unipolar => self.value,
            MacroDisplayMode::Bipolar => self.value * 2.0 - 1.0,
        }
    }

    pub fn set_value(&mut self, value: f64) -> Result<f64, MacroSpecError> {
        if self.locked {
            return Err(MacroSpecError::MacroLocked {
                macro_id: self.id.clone(),
            });
        }
        validate_normalized("宏旋钮归一化值", value)?;
        let quantized = quantize_normalized(value, self.step_count);
        self.value = quantized;
        Ok(quantized)
    }

    pub fn set_from_display_value(&mut self, display_value: f64) -> Result<f64, MacroSpecError> {
        validate_finite("旋钮显示值", display_value)?;
        let normalized = match self.display_mode {
            MacroDisplayMode::Unipolar => {
                if !(0.0..=1.0).contains(&display_value) {
                    return Err(MacroSpecError::InvalidDisplayRange {
                        value: display_value,
                        min: 0.0,
                        max: 1.0,
                    });
                }
                display_value
            }
            MacroDisplayMode::Bipolar => {
                if !(-1.0..=1.0).contains(&display_value) {
                    return Err(MacroSpecError::InvalidDisplayRange {
                        value: display_value,
                        min: -1.0,
                        max: 1.0,
                    });
                }
                (display_value + 1.0) * 0.5
            }
        };
        self.set_value(normalized)
    }

    pub fn reset_to_default(&mut self) -> Result<f64, MacroSpecError> {
        self.set_value(self.default_value)
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroTargetId {
    pub track_id: String,
    pub plugin_id: String,
    pub parameter_id: String,
}

impl MacroTargetId {
    pub fn new(
        track_id: impl Into<String>,
        plugin_id: impl Into<String>,
        parameter_id: impl Into<String>,
    ) -> Result<Self, MacroSpecError> {
        let track_id = track_id.into();
        let plugin_id = plugin_id.into();
        let parameter_id = parameter_id.into();
        validate_non_empty("轨道标识", &track_id)?;
        validate_non_empty("插件标识", &plugin_id)?;
        validate_non_empty("参数标识", &parameter_id)?;
        Ok(Self {
            track_id,
            plugin_id,
            parameter_id,
        })
    }

    pub fn canonical_key(&self) -> String {
        format!("{}:{}:{}", self.track_id, self.plugin_id, self.parameter_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { strength: f64 },
    SCurve { steepness: f64 },
    Stepped { steps: u32 },
}

impl MappingCurve {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(MacroSpecError::InvalidCurveParameter {
                        curve: "指数曲线",
                        value: exponent,
                    });
                }
                Ok(())
            }
            Self::Logarithmic { strength } => {
                if !strength.is_finite() || strength <= 0.0 {
                    return Err(MacroSpecError::InvalidCurveParameter {
                        curve: "对数曲线",
                        value: strength,
                    });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 {
                    return Err(MacroSpecError::InvalidCurveParameter {
                        curve: "S形曲线",
                        value: steepness,
                    });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if steps < 2 {
                    return Err(MacroSpecError::InvalidStepCount { steps });
                }
                Ok(())
            }
        }
    }

    pub fn shape(&self, normalized: f64) -> Result<f64, MacroSpecError> {
        validate_normalized("曲线输入归一化值", normalized)?;
        self.validate()?;
        let out = match *self {
            Self::Linear => normalized,
            Self::Exponential { exponent } => normalized.powf(exponent),
            Self::Logarithmic { strength } => {
                let denom = (1.0 + strength).ln();
                if denom.abs() <= f64::EPSILON {
                    normalized
                } else {
                    (1.0 + strength * normalized).ln() / denom
                }
            }
            Self::SCurve { steepness } => {
                let s0 = 1.0 / (1.0 + (steepness * 0.5).exp());
                let s1 = 1.0 / (1.0 + (-steepness * 0.5).exp());
                let span = s1 - s0;
                if span.abs() <= f64::EPSILON {
                    normalized
                } else {
                    let raw = 1.0 / (1.0 + (-steepness * (normalized - 0.5)).exp());
                    (raw - s0) / span
                }
            }
            Self::Stepped { steps } => {
                let intervals = f64::from(steps - 1);
                (normalized * intervals).round() / intervals
            }
        };
        Ok(out.clamp(normalized_min(), normalized_max()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroTargetBinding {
    pub binding_id: String,
    pub macro_id: String,
    pub target: MacroTargetId,
    pub range_min: f64,
    pub range_max: f64,
    pub curve: MappingCurve,
    pub offset: f64,
    pub invert_polarity: bool,
    pub enabled: bool,
    pub priority: i32,
}

impl MacroTargetBinding {
    pub fn new(
        binding_id: impl Into<String>,
        macro_id: impl Into<String>,
        target: MacroTargetId,
        range_min: f64,
        range_max: f64,
        curve: MappingCurve,
        offset: f64,
        invert_polarity: bool,
        priority: i32,
    ) -> Result<Self, MacroSpecError> {
        let binding_id = binding_id.into();
        let macro_id = macro_id.into();
        validate_non_empty("绑定标识", &binding_id)?;
        validate_non_empty("宏旋钮标识", &macro_id)?;
        validate_finite("映射最小值", range_min)?;
        validate_finite("映射最大值", range_max)?;
        validate_finite("输出偏移量", offset)?;
        curve.validate()?;
        Ok(Self {
            binding_id,
            macro_id,
            target,
            range_min,
            range_max,
            curve,
            offset,
            invert_polarity,
            enabled: true,
            priority,
        })
    }

    pub fn is_reverse_range(&self) -> bool {
        self.range_min > self.range_max
    }

    pub fn evaluate(&self, macro_normalized: f64) -> Result<f64, MacroSpecError> {
        let shaped = self.curve.shape(macro_normalized)?;
        let oriented = if self.invert_polarity {
            1.0 - shaped
        } else {
            shaped
        };
        let mapped = self.range_min + (self.range_max - self.range_min) * oriented + self.offset;
        validate_finite("映射输出值", mapped)?;
        Ok(mapped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictArbitrationStrategy {
    OverrideByPriority,
    AdditiveSum,
    Average,
    Maximum,
    Minimum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoundaryProtection {
    Unbounded,
    HardClamp { min: f64, max: f64 },
    SoftClip { min: f64, max: f64, knee: f64 },
}

impl BoundaryProtection {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        match *self {
            Self::Unbounded => Ok(()),
            Self::HardClamp { min, max } => {
                validate_finite("硬钳位下限", min)?;
                validate_finite("硬钳位上限", max)?;
                if min > max {
                    return Err(MacroSpecError::InvalidBoundaryRange { min, max });
                }
                Ok(())
            }
            Self::SoftClip { min, max, knee } => {
                validate_finite("软限幅下限", min)?;
                validate_finite("软限幅上限", max)?;
                validate_finite("软限幅拐点宽度", knee)?;
                if min >= max {
                    return Err(MacroSpecError::InvalidBoundaryRange { min, max });
                }
                let max_knee = (max - min) * 0.5;
                if knee <= 0.0 || knee > max_knee {
                    return Err(MacroSpecError::InvalidSoftClipKnee { knee, max_knee });
                }
                Ok(())
            }
        }
    }

    pub fn apply(&self, value: f64) -> Result<(f64, bool), MacroSpecError> {
        validate_finite("待限幅数值", value)?;
        self.validate()?;
        match *self {
            Self::Unbounded => Ok((value, false)),
            Self::HardClamp { min, max } => {
                let clamped = value.clamp(min, max);
                Ok((clamped, (clamped - value).abs() > f64::EPSILON))
            }
            Self::SoftClip { min, max, knee } => {
                let lower_knee = min + knee;
                let upper_knee = max - knee;
                if value > upper_knee {
                    let excess = value - upper_knee;
                    let shaped = (upper_knee + knee * (excess / knee).tanh()).clamp(min, max);
                    Ok((shaped, true))
                } else if value < lower_knee {
                    let deficit = lower_knee - value;
                    let shaped = (lower_knee - knee * (deficit / knee).tanh()).clamp(min, max);
                    Ok((shaped, true))
                } else {
                    Ok((value, false))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetArbitrationPolicy {
    pub strategy: ConflictArbitrationStrategy,
    pub boundary: BoundaryProtection,
}

impl TargetArbitrationPolicy {
    pub fn new(
        strategy: ConflictArbitrationStrategy,
        boundary: BoundaryProtection,
    ) -> Result<Self, MacroSpecError> {
        boundary.validate()?;
        Ok(Self { strategy, boundary })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingContribution {
    pub binding_id: String,
    pub macro_id: String,
    pub priority: i32,
    pub raw_output: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluation {
    pub target: MacroTargetId,
    pub pre_boundary_value: f64,
    pub final_value: f64,
    pub strategy: ConflictArbitrationStrategy,
    pub boundary_clamped: bool,
    pub contributions: Vec<BindingContribution>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationReport {
    pub targets: BTreeMap<MacroTargetId, TargetEvaluation>,
    pub active_binding_count: usize,
    pub bypassed_binding_count: usize,
    pub disabled_binding_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSnapshot {
    pub snapshot_id: String,
    pub name: String,
    pub values: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotRecallReport {
    pub snapshot_id: String,
    pub recalled_macros: Vec<String>,
    pub skipped_locked_macros: Vec<String>,
    pub missing_macros: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotMorphReport {
    pub from_snapshot_id: String,
    pub to_snapshot_id: String,
    pub alpha: f64,
    pub updated_macros: BTreeMap<String, f64>,
    pub skipped_locked_macros: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RandomizeConstraints {
    pub seed: u64,
    pub safe_min: f64,
    pub safe_max: f64,
    pub excluded_macros: BTreeSet<String>,
    pub per_macro_ranges: BTreeMap<String, (f64, f64)>,
    pub skip_bypassed: bool,
}

impl RandomizeConstraints {
    pub fn new(seed: u64, safe_min: f64, safe_max: f64) -> Result<Self, MacroSpecError> {
        validate_random_pair(safe_min, safe_max)?;
        Ok(Self {
            seed,
            safe_min,
            safe_max,
            excluded_macros: BTreeSet::new(),
            per_macro_ranges: BTreeMap::new(),
            skip_bypassed: true,
        })
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        validate_random_pair(self.safe_min, self.safe_max)?;
        for (min, max) in self.per_macro_ranges.values() {
            validate_random_pair(*min, *max)?;
        }
        Ok(())
    }
}

fn validate_random_pair(min: f64, max: f64) -> Result<(), MacroSpecError> {
    if !min.is_finite() || !max.is_finite() || min < 0.0 || max > 1.0 || min > max {
        return Err(MacroSpecError::InvalidRandomRange { min, max });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct RandomizeReport {
    pub updated_macros: BTreeMap<String, f64>,
    pub skipped_locked_macros: Vec<String>,
    pub skipped_excluded_macros: Vec<String>,
    pub skipped_bypassed_macros: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterChangeEntry {
    pub target: MacroTargetId,
    pub before: f64,
    pub after: f64,
    pub delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationAuditDiff {
    pub added: BTreeMap<MacroTargetId, f64>,
    pub removed: BTreeMap<MacroTargetId, f64>,
    pub changed: Vec<ParameterChangeEntry>,
    pub unchanged_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroBankSummary {
    pub total_macros: usize,
    pub locked_macros: usize,
    pub bypassed_macros: usize,
    pub total_bindings: usize,
    pub enabled_bindings: usize,
    pub unique_targets: usize,
    pub multi_macro_targets: usize,
    pub snapshot_count: usize,
    pub macro_link_count: usize,
    pub group_distribution: BTreeMap<String, usize>,
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) / ((1u64 << 53) as f64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBank {
    macros: BTreeMap<String, MacroKnob>,
    bindings: BTreeMap<String, MacroTargetBinding>,
    target_policies: BTreeMap<MacroTargetId, TargetArbitrationPolicy>,
    default_policy: TargetArbitrationPolicy,
    snapshots: BTreeMap<String, MacroSnapshot>,
    macro_links: BTreeMap<String, BTreeSet<String>>,
}

impl MacroBank {
    pub fn new(default_policy: TargetArbitrationPolicy) -> Result<Self, MacroSpecError> {
        default_policy.boundary.validate()?;
        Ok(Self {
            macros: BTreeMap::new(),
            bindings: BTreeMap::new(),
            target_policies: BTreeMap::new(),
            default_policy,
            snapshots: BTreeMap::new(),
            macro_links: BTreeMap::new(),
        })
    }

    pub fn add_macro(&mut self, knob: MacroKnob) -> Result<(), MacroSpecError> {
        if self.macros.contains_key(&knob.id) {
            return Err(MacroSpecError::DuplicateMacro { macro_id: knob.id });
        }
        if self.macros.len() >= max_macro_count() {
            return Err(MacroSpecError::MacroCapacityExceeded {
                limit: max_macro_count(),
            });
        }
        self.macros.insert(knob.id.clone(), knob);
        Ok(())
    }

    pub fn get_macro(&self, macro_id: &str) -> Option<&MacroKnob> {
        self.macros.get(macro_id)
    }

    pub fn get_macro_mut(&mut self, macro_id: &str) -> Result<&mut MacroKnob, MacroSpecError> {
        match self.macros.get_mut(macro_id) {
            Some(knob) => Ok(knob),
            None => Err(MacroSpecError::MacroNotFound {
                macro_id: macro_id.to_string(),
            }),
        }
    }

    pub fn set_macro_value(&mut self, macro_id: &str, value: f64) -> Result<f64, MacroSpecError> {
        let knob = self.get_macro_mut(macro_id)?;
        knob.set_value(value)
    }

    pub fn set_macro_display_value(
        &mut self,
        macro_id: &str,
        display_value: f64,
    ) -> Result<f64, MacroSpecError> {
        let knob = self.get_macro_mut(macro_id)?;
        knob.set_from_display_value(display_value)
    }

    pub fn reset_macro(&mut self, macro_id: &str) -> Result<f64, MacroSpecError> {
        let knob = self.get_macro_mut(macro_id)?;
        knob.reset_to_default()
    }

    pub fn add_binding(&mut self, binding: MacroTargetBinding) -> Result<(), MacroSpecError> {
        if !self.macros.contains_key(&binding.macro_id) {
            return Err(MacroSpecError::MacroNotFound {
                macro_id: binding.macro_id,
            });
        }
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(MacroSpecError::DuplicateBindingId {
                binding_id: binding.binding_id,
            });
        }
        let mut count_for_macro = 0usize;
        for existing in self.bindings.values() {
            if existing.macro_id == binding.macro_id {
                count_for_macro += 1;
                if existing.target == binding.target {
                    return Err(MacroSpecError::DuplicateMacroTargetBinding {
                        macro_id: binding.macro_id,
                        target: binding.target.canonical_key(),
                    });
                }
            }
        }
        if count_for_macro >= max_bindings_per_macro() {
            return Err(MacroSpecError::BindingCapacityExceeded {
                macro_id: binding.macro_id,
                limit: max_bindings_per_macro(),
            });
        }
        self.bindings.insert(binding.binding_id.clone(), binding);
        Ok(())
    }

    pub fn set_binding_enabled(
        &mut self,
        binding_id: &str,
        enabled: bool,
    ) -> Result<(), MacroSpecError> {
        match self.bindings.get_mut(binding_id) {
            Some(binding) => {
                binding.enabled = enabled;
                Ok(())
            }
            None => Err(MacroSpecError::BindingNotFound {
                binding_id: binding_id.to_string(),
            }),
        }
    }

    pub fn set_target_policy(
        &mut self,
        target: MacroTargetId,
        policy: TargetArbitrationPolicy,
    ) -> Result<(), MacroSpecError> {
        policy.boundary.validate()?;
        self.target_policies.insert(target, policy);
        Ok(())
    }

    pub fn add_macro_link(
        &mut self,
        source_macro_id: &str,
        target_macro_id: &str,
    ) -> Result<(), MacroSpecError> {
        if !self.macros.contains_key(source_macro_id) {
            return Err(MacroSpecError::MacroNotFound {
                macro_id: source_macro_id.to_string(),
            });
        }
        if !self.macros.contains_key(target_macro_id) {
            return Err(MacroSpecError::MacroNotFound {
                macro_id: target_macro_id.to_string(),
            });
        }
        if source_macro_id == target_macro_id {
            return Err(MacroSpecError::SelfDependency {
                macro_id: source_macro_id.to_string(),
            });
        }
        if let Some(targets) = self.macro_links.get(source_macro_id) {
            if targets.contains(target_macro_id) {
                return Err(MacroSpecError::DuplicateMacroLink {
                    source: source_macro_id.to_string(),
                    target: target_macro_id.to_string(),
                });
            }
        }
        let mut probe_links = self.macro_links.clone();
        probe_links
            .entry(source_macro_id.to_string())
            .or_default()
            .insert(target_macro_id.to_string());
        if let Some(cycle) = detect_cycle_in_links(&probe_links) {
            return Err(MacroSpecError::CyclicDependency { cycle });
        }
        self.macro_links = probe_links;
        Ok(())
    }

    pub fn validate_dependency_graph(&self) -> Result<(), MacroSpecError> {
        if let Some(cycle) = detect_cycle_in_links(&self.macro_links) {
            return Err(MacroSpecError::CyclicDependency { cycle });
        }
        Ok(())
    }

    pub fn save_snapshot(
        &mut self,
        snapshot_id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<MacroSnapshot, MacroSpecError> {
        let snapshot_id = snapshot_id.into();
        let name = name.into();
        validate_non_empty("快照标识", &snapshot_id)?;
        validate_non_empty("快照名称", &name)?;
        if self.snapshots.contains_key(&snapshot_id) {
            return Err(MacroSpecError::SnapshotAlreadyExists { snapshot_id });
        }
        let mut values = BTreeMap::new();
        for (id, knob) in &self.macros {
            values.insert(id.clone(), knob.value);
        }
        let snapshot = MacroSnapshot {
            snapshot_id: snapshot_id.clone(),
            name,
            values,
        };
        self.snapshots.insert(snapshot_id, snapshot.clone());
        Ok(snapshot)
    }

    pub fn recall_snapshot(
        &mut self,
        snapshot_id: &str,
    ) -> Result<SnapshotRecallReport, MacroSpecError> {
        let snapshot = match self.snapshots.get(snapshot_id) {
            Some(snap) => snap.clone(),
            None => {
                return Err(MacroSpecError::SnapshotNotFound {
                    snapshot_id: snapshot_id.to_string(),
                });
            }
        };
        let mut recalled_macros = Vec::new();
        let mut skipped_locked_macros = Vec::new();
        let mut missing_macros = Vec::new();
        for (macro_id, saved_val) in &snapshot.values {
            match self.macros.get_mut(macro_id) {
                Some(knob) => {
                    if knob.locked {
                        skipped_locked_macros.push(macro_id.clone());
                    } else {
                        knob.set_value(*saved_val)?;
                        recalled_macros.push(macro_id.clone());
                    }
                }
                None => {
                    missing_macros.push(macro_id.clone());
                }
            }
        }
        Ok(SnapshotRecallReport {
            snapshot_id: snapshot.snapshot_id,
            recalled_macros,
            skipped_locked_macros,
            missing_macros,
        })
    }

    pub fn morph_snapshots(
        &mut self,
        from_snapshot_id: &str,
        to_snapshot_id: &str,
        alpha: f64,
    ) -> Result<SnapshotMorphReport, MacroSpecError> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(MacroSpecError::InvalidMorphAlpha { alpha });
        }
        let from_snap = match self.snapshots.get(from_snapshot_id) {
            Some(snap) => snap.clone(),
            None => {
                return Err(MacroSpecError::SnapshotNotFound {
                    snapshot_id: from_snapshot_id.to_string(),
                });
            }
        };
        let to_snap = match self.snapshots.get(to_snapshot_id) {
            Some(snap) => snap.clone(),
            None => {
                return Err(MacroSpecError::SnapshotNotFound {
                    snapshot_id: to_snapshot_id.to_string(),
                });
            }
        };
        let mut updated_macros = BTreeMap::new();
        let mut skipped_locked_macros = Vec::new();
        for (macro_id, knob) in &mut self.macros {
            if knob.locked {
                skipped_locked_macros.push(macro_id.clone());
                continue;
            }
            let start = match from_snap.values.get(macro_id) {
                Some(v) => *v,
                None => knob.value,
            };
            let end = match to_snap.values.get(macro_id) {
                Some(v) => *v,
                None => knob.value,
            };
            let interpolated = (start + (end - start) * alpha).clamp(0.0, 1.0);
            let applied = knob.set_value(interpolated)?;
            updated_macros.insert(macro_id.clone(), applied);
        }
        Ok(SnapshotMorphReport {
            from_snapshot_id: from_snap.snapshot_id,
            to_snapshot_id: to_snap.snapshot_id,
            alpha,
            updated_macros,
            skipped_locked_macros,
        })
    }

    pub fn randomize_macros(
        &mut self,
        constraints: &RandomizeConstraints,
    ) -> Result<RandomizeReport, MacroSpecError> {
        constraints.validate()?;
        let mut prng = SplitMix64::new(constraints.seed);
        let mut updated_macros = BTreeMap::new();
        let mut skipped_locked_macros = Vec::new();
        let mut skipped_excluded_macros = Vec::new();
        let mut skipped_bypassed_macros = Vec::new();
        for (macro_id, knob) in &mut self.macros {
            if constraints.excluded_macros.contains(macro_id) {
                skipped_excluded_macros.push(macro_id.clone());
                continue;
            }
            if knob.locked {
                skipped_locked_macros.push(macro_id.clone());
                continue;
            }
            if constraints.skip_bypassed && knob.bypassed {
                skipped_bypassed_macros.push(macro_id.clone());
                continue;
            }
            let (low, high) = match constraints.per_macro_ranges.get(macro_id) {
                Some(pair) => *pair,
                None => (constraints.safe_min, constraints.safe_max),
            };
            let unit = prng.next_unit_f64();
            let candidate = (low + (high - low) * unit).clamp(low, high);
            let applied = knob.set_value(candidate)?;
            updated_macros.insert(macro_id.clone(), applied);
        }
        Ok(RandomizeReport {
            updated_macros,
            skipped_locked_macros,
            skipped_excluded_macros,
            skipped_bypassed_macros,
        })
    }

    pub fn evaluate_all(&self) -> Result<EvaluationReport, MacroSpecError> {
        let mut grouped: BTreeMap<MacroTargetId, Vec<BindingContribution>> = BTreeMap::new();
        let mut active_binding_count = 0usize;
        let mut bypassed_binding_count = 0usize;
        let mut disabled_binding_count = 0usize;

        for binding in self.bindings.values() {
            if !binding.enabled {
                disabled_binding_count += 1;
                continue;
            }
            let knob = match self.macros.get(&binding.macro_id) {
                Some(k) => k,
                None => {
                    return Err(MacroSpecError::MacroNotFound {
                        macro_id: binding.macro_id.clone(),
                    });
                }
            };
            if knob.bypassed {
                bypassed_binding_count += 1;
                continue;
            }
            let raw_output = binding.evaluate(knob.value)?;
            active_binding_count += 1;
            grouped
                .entry(binding.target.clone())
                .or_default()
                .push(BindingContribution {
                    binding_id: binding.binding_id.clone(),
                    macro_id: binding.macro_id.clone(),
                    priority: binding.priority,
                    raw_output,
                });
        }

        let mut targets = BTreeMap::new();
        for (target, contributions) in grouped {
            let policy = match self.target_policies.get(&target) {
                Some(p) => *p,
                None => self.default_policy,
            };
            let pre_boundary_value = arbitrate_contributions(policy.strategy, &contributions)?;
            let (final_value, boundary_clamped) = policy.boundary.apply(pre_boundary_value)?;
            targets.insert(
                target.clone(),
                TargetEvaluation {
                    target,
                    pre_boundary_value,
                    final_value,
                    strategy: policy.strategy,
                    boundary_clamped,
                    contributions,
                },
            );
        }

        Ok(EvaluationReport {
            targets,
            active_binding_count,
            bypassed_binding_count,
            disabled_binding_count,
        })
    }

    pub fn evaluate_target(
        &self,
        target: &MacroTargetId,
    ) -> Result<Option<TargetEvaluation>, MacroSpecError> {
        let report = self.evaluate_all()?;
        Ok(report.targets.get(target).cloned())
    }

    pub fn diff_evaluations(
        before: &EvaluationReport,
        after: &EvaluationReport,
        epsilon: f64,
    ) -> Result<EvaluationAuditDiff, MacroSpecError> {
        if !epsilon.is_finite() || epsilon < 0.0 {
            return Err(MacroSpecError::InvalidAuditEpsilon { epsilon });
        }
        let mut added = BTreeMap::new();
        let mut removed = BTreeMap::new();
        let mut changed = Vec::new();
        let mut unchanged_count = 0usize;

        for (target, after_eval) in &after.targets {
            match before.targets.get(target) {
                None => {
                    added.insert(target.clone(), after_eval.final_value);
                }
                Some(before_eval) => {
                    let delta = after_eval.final_value - before_eval.final_value;
                    if delta.abs() > epsilon {
                        changed.push(ParameterChangeEntry {
                            target: target.clone(),
                            before: before_eval.final_value,
                            after: after_eval.final_value,
                            delta,
                        });
                    } else {
                        unchanged_count += 1;
                    }
                }
            }
        }

        for (target, before_eval) in &before.targets {
            if !after.targets.contains_key(target) {
                removed.insert(target.clone(), before_eval.final_value);
            }
        }

        Ok(EvaluationAuditDiff {
            added,
            removed,
            changed,
            unchanged_count,
        })
    }

    pub fn summary(&self) -> MacroBankSummary {
        let mut locked_macros = 0usize;
        let mut bypassed_macros = 0usize;
        let mut group_distribution: BTreeMap<String, usize> = BTreeMap::new();
        for knob in self.macros.values() {
            if knob.locked {
                locked_macros += 1;
            }
            if knob.bypassed {
                bypassed_macros += 1;
            }
            *group_distribution
                .entry(knob.group_tag.clone())
                .or_insert(0) += 1;
        }

        let mut enabled_bindings = 0usize;
        let mut target_macro_sets: BTreeMap<MacroTargetId, BTreeSet<String>> = BTreeMap::new();
        for binding in self.bindings.values() {
            if binding.enabled {
                enabled_bindings += 1;
            }
            target_macro_sets
                .entry(binding.target.clone())
                .or_default()
                .insert(binding.macro_id.clone());
        }

        let unique_targets = target_macro_sets.len();
        let multi_macro_targets = target_macro_sets
            .values()
            .filter(|set| set.len() > 1)
            .count();

        let macro_link_count = self.macro_links.values().map(BTreeSet::len).sum();

        MacroBankSummary {
            total_macros: self.macros.len(),
            locked_macros,
            bypassed_macros,
            total_bindings: self.bindings.len(),
            enabled_bindings,
            unique_targets,
            multi_macro_targets,
            snapshot_count: self.snapshots.len(),
            macro_link_count,
            group_distribution,
        }
    }
}

fn arbitrate_contributions(
    strategy: ConflictArbitrationStrategy,
    contributions: &[BindingContribution],
) -> Result<f64, MacroSpecError> {
    let first = match contributions.first() {
        Some(item) => item,
        None => {
            return Err(MacroSpecError::EmptyIdentifier {
                field: "目标参数贡献列表",
            });
        }
    };
    let result = match strategy {
        ConflictArbitrationStrategy::OverrideByPriority => {
            let mut winner = first;
            for item in contributions.iter().skip(1) {
                if item.priority > winner.priority
                    || (item.priority == winner.priority && item.binding_id < winner.binding_id)
                {
                    winner = item;
                }
            }
            winner.raw_output
        }
        ConflictArbitrationStrategy::AdditiveSum => {
            let mut sum = 0.0;
            for item in contributions {
                sum += item.raw_output;
            }
            sum
        }
        ConflictArbitrationStrategy::Average => {
            let mut sum = 0.0;
            for item in contributions {
                sum += item.raw_output;
            }
            sum / (contributions.len() as f64)
        }
        ConflictArbitrationStrategy::Maximum => {
            let mut best = first.raw_output;
            for item in contributions.iter().skip(1) {
                if item.raw_output > best {
                    best = item.raw_output;
                }
            }
            best
        }
        ConflictArbitrationStrategy::Minimum => {
            let mut best = first.raw_output;
            for item in contributions.iter().skip(1) {
                if item.raw_output < best {
                    best = item.raw_output;
                }
            }
            best
        }
    };
    validate_finite("多宏冲突仲裁输出", result)?;
    Ok(result)
}

fn detect_cycle_in_links(links: &BTreeMap<String, BTreeSet<String>>) -> Option<Vec<String>> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut active_stack: Vec<String> = Vec::new();
    let mut active_set: BTreeSet<String> = BTreeSet::new();

    for start in links.keys() {
        if visited.contains(start) {
            continue;
        }
        if let Some(cycle) = dfs_cycle(
            start,
            links,
            &mut visited,
            &mut active_stack,
            &mut active_set,
        ) {
            return Some(cycle);
        }
    }
    None
}

fn dfs_cycle(
    node: &str,
    links: &BTreeMap<String, BTreeSet<String>>,
    visited: &mut BTreeSet<String>,
    active_stack: &mut Vec<String>,
    active_set: &mut BTreeSet<String>,
) -> Option<Vec<String>> {
    visited.insert(node.to_string());
    active_stack.push(node.to_string());
    active_set.insert(node.to_string());

    if let Some(neighbors) = links.get(node) {
        for next in neighbors {
            if active_set.contains(next) {
                let mut cycle = Vec::new();
                let mut collecting = false;
                for item in active_stack.iter() {
                    if item == next {
                        collecting = true;
                    }
                    if collecting {
                        cycle.push(item.clone());
                    }
                }
                cycle.push(next.clone());
                return Some(cycle);
            }
            if !visited.contains(next) {
                if let Some(cycle) = dfs_cycle(next, links, visited, active_stack, active_set) {
                    return Some(cycle);
                }
            }
        }
    }

    active_stack.pop();
    active_set.remove(node);
    None
}
