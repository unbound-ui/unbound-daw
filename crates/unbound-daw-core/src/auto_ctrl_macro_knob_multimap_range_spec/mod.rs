use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const EPSILON: f64 = 1.0e-9;
const BISECTION_STEPS: usize = 64;
const MAX_STEPPED_LEVELS: u32 = 1024;
const MAX_CURVATURE: f64 = 1000.0;
const MAX_EXPONENT: f64 = 32.0;
const MAX_STEEPNESS: f64 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroKnobId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParameterId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VariationId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub enum MacroSpecError {
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    OutOfUnitRange {
        field: &'static str,
        value: f64,
    },
    EmptyName {
        entity: &'static str,
    },
    InvalidRange {
        field: &'static str,
        min: f64,
        max: f64,
    },
    InvalidCurveParameter {
        curve: &'static str,
        reason: String,
    },
    InvalidPositiveValue {
        field: &'static str,
        value: f64,
    },
    EntityAlreadyExists {
        entity: &'static str,
        id: u32,
    },
    EntityNotFound {
        entity: &'static str,
        id: u32,
    },
    DuplicateMacroTargetBinding {
        macro_id: MacroKnobId,
        target_id: TargetParameterId,
        existing_binding_id: BindingId,
    },
    ExclusiveLockOwnerMissing {
        target_id: TargetParameterId,
        owner_macro_id: MacroKnobId,
    },
    EmptyTimeline,
    InvalidTimelineOrder {
        index: usize,
        prev_pos: f64,
        curr_pos: f64,
    },
    ZeroTargetSpan {
        binding_id: BindingId,
    },
}

impl MacroSpecError {
    fn exists(entity: &'static str, id: u32) -> Self {
        Self::EntityAlreadyExists { entity, id }
    }

    fn not_found(entity: &'static str, id: u32) -> Self {
        Self::EntityNotFound { entity, id }
    }

    fn bad_curve(curve: &'static str, reason: String) -> Self {
        Self::InvalidCurveParameter { curve, reason }
    }
}

impl fmt::Display for MacroSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段“{field}”包含非有限浮点数：{value}")
            }
            Self::OutOfUnitRange { field, value } => {
                write!(f, "字段“{field}”超出归一化区间 [0.0, 1.0]：{value}")
            }
            Self::EmptyName { entity } => write!(f, "实体“{entity}”的名称不能为空或仅含空白字符"),
            Self::InvalidRange { field, min, max } => {
                write!(f, "范围“{field}”无效：下限 {min} 必须严格小于上限 {max}")
            }
            Self::InvalidCurveParameter { curve, reason } => {
                write!(f, "响应曲线“{curve}”参数无效：{reason}")
            }
            Self::InvalidPositiveValue { field, value } => {
                write!(f, "字段“{field}”数值无效：{value}")
            }
            Self::EntityAlreadyExists { entity, id } => {
                write!(f, "{entity}编号 {id} 已存在，禁止重复注册")
            }
            Self::EntityNotFound { entity, id } => write!(f, "未找到编号为 {id} 的{entity}"),
            Self::DuplicateMacroTargetBinding {
                macro_id,
                target_id,
                existing_binding_id,
            } => write!(
                f,
                "宏旋钮 {} 与目标参数 {} 之间已存在绑定 {}，禁止重复映射",
                macro_id.0, target_id.0, existing_binding_id.0
            ),
            Self::ExclusiveLockOwnerMissing {
                target_id,
                owner_macro_id,
            } => write!(
                f,
                "目标参数 {} 的互斥锁持有者宏旋钮 {} 未注册",
                target_id.0, owner_macro_id.0
            ),
            Self::EmptyTimeline => write!(f, "变体插值时间轴不能为空"),
            Self::InvalidTimelineOrder {
                index,
                prev_pos,
                curr_pos,
            } => write!(
                f,
                "变体插值时间轴第 {index} 个关键帧位置 {curr_pos} 未严格大于前一位置 {prev_pos}"
            ),
            Self::ZeroTargetSpan { binding_id } => {
                write!(
                    f,
                    "映射绑定 {} 的目标范围跨度为零，无法反向求解宏旋钮位置",
                    binding_id.0
                )
            }
        }
    }
}

impl std::error::Error for MacroSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepQuantizeMode {
    Floor,
    Round,
    Ceil,
    SymmetricLevels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Logarithmic { curvature: f64 },
    Exponential { exponent: f64 },
    SCurve { steepness: f64, midpoint: f64 },
    Stepped { steps: u32, mode: StepQuantizeMode },
}

impl ResponseCurve {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Logarithmic { curvature } => {
                ensure_curve_pos("对数曲线", "曲率系数", curvature, MAX_CURVATURE)
            }
            Self::Exponential { exponent } => {
                ensure_curve_pos("指数曲线", "指数幂次", exponent, MAX_EXPONENT)
            }
            Self::SCurve {
                steepness,
                midpoint,
            } => {
                ensure_curve_pos("S型曲线", "陡峭度", steepness, MAX_STEEPNESS)?;
                ensure_finite("midpoint", midpoint)?;
                if midpoint <= 0.0 || midpoint >= 1.0 {
                    return Err(MacroSpecError::bad_curve(
                        "S型曲线",
                        format!("拐点位置必须严格位于 (0.0, 1.0)，当前值为 {midpoint}"),
                    ));
                }
                Ok(())
            }
            Self::Stepped { steps, .. } => {
                if !(2..=MAX_STEPPED_LEVELS).contains(&steps) {
                    return Err(MacroSpecError::bad_curve(
                        "阶梯曲线",
                        format!("阶梯级数必须位于 [2, {MAX_STEPPED_LEVELS}]，当前值为 {steps}"),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, unit_x: f64) -> Result<f64, MacroSpecError> {
        self.validate()?;
        ensure_finite("unit_x", unit_x)?;
        Ok(self.evaluate_unchecked(clamp_unit(unit_x)))
    }

    fn evaluate_unchecked(&self, x: f64) -> f64 {
        if x <= 0.0 && !matches!(self, Self::Stepped { .. }) {
            return 0.0;
        }
        if x >= 1.0 && !matches!(self, Self::Stepped { .. }) {
            return 1.0;
        }
        match *self {
            Self::Linear => x,
            Self::Logarithmic { curvature } => (1.0 + curvature * x).ln() / (1.0 + curvature).ln(),
            Self::Exponential { exponent } => x.powf(exponent),
            Self::SCurve {
                steepness,
                midpoint,
            } => {
                let raw_zero = logistic(0.0, steepness, midpoint);
                let span = logistic(1.0, steepness, midpoint) - raw_zero;
                if span.abs() <= EPSILON {
                    x
                } else {
                    clamp_unit((logistic(x, steepness, midpoint) - raw_zero) / span)
                }
            }
            Self::Stepped { steps, mode } => quantize_step(x, steps, mode),
        }
    }

    pub fn inverse(&self, unit_y: f64) -> Result<f64, MacroSpecError> {
        self.validate()?;
        ensure_finite("unit_y", unit_y)?;
        let y = clamp_unit(unit_y);
        if y <= 0.0 {
            return Ok(0.0);
        }
        if y >= 1.0 {
            return Ok(1.0);
        }
        match *self {
            Self::Linear => Ok(y),
            Self::Logarithmic { curvature } => {
                Ok(clamp_unit(((1.0 + curvature).powf(y) - 1.0) / curvature))
            }
            Self::Exponential { exponent } => Ok(clamp_unit(y.powf(1.0 / exponent))),
            Self::SCurve { .. } => {
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..BISECTION_STEPS {
                    let mid = 0.5 * (low + high);
                    if self.evaluate_unchecked(mid) < y {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                Ok(clamp_unit(0.5 * (low + high)))
            }
            Self::Stepped { steps, .. } => {
                let denom = f64::from(steps - 1);
                Ok(clamp_unit((y * denom).round().clamp(0.0, denom) / denom))
            }
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Logarithmic { .. } => "对数",
            Self::Exponential { .. } => "指数",
            Self::SCurve { .. } => "S型",
            Self::Stepped { .. } => "阶梯",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingPolarity {
    Normal,
    Inverted,
    Constant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurvePolarityOrder {
    CurveBeforePolarity,
    PolarityBeforeCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeClampMode {
    ClampToSubRange,
    ClampToParameterBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputWindow {
    pub min: f64,
    pub max: f64,
}

impl InputWindow {
    pub fn full() -> Self {
        Self { min: 0.0, max: 1.0 }
    }

    pub fn new(min: f64, max: f64) -> Result<Self, MacroSpecError> {
        let w = Self { min, max };
        w.validate()?;
        Ok(w)
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        ensure_unit("input_window.min", self.min)?;
        ensure_unit("input_window.max", self.max)?;
        if self.min + EPSILON >= self.max {
            return Err(MacroSpecError::InvalidRange {
                field: "输入窗口",
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    pub fn normalize(&self, raw_macro_pos: f64) -> (f64, bool) {
        if raw_macro_pos <= self.min {
            (0.0, raw_macro_pos < self.min - EPSILON)
        } else if raw_macro_pos >= self.max {
            (1.0, raw_macro_pos > self.max + EPSILON)
        } else {
            (
                clamp_unit((raw_macro_pos - self.min) / (self.max - self.min)),
                false,
            )
        }
    }

    pub fn denormalize(&self, local_t: f64) -> f64 {
        clamp_unit(self.min + clamp_unit(local_t) * (self.max - self.min))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArbitrationPolicy {
    LastTouchedWins,
    HighestPriorityWins,
    AdditiveSum { base_value: f64 },
    WeightedAverage,
    ArithmeticAverage,
    ExclusiveLock { owner_macro_id: MacroKnobId },
}

impl ArbitrationPolicy {
    pub fn validate(&self) -> Result<(), MacroSpecError> {
        match *self {
            Self::AdditiveSum { base_value } => ensure_unit("base_value", base_value),
            _ => Ok(()),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LastTouchedWins => "最近触碰覆盖",
            Self::HighestPriorityWins => "最高优先级覆盖",
            Self::AdditiveSum { .. } => "增量叠加",
            Self::WeightedAverage => "加权平均",
            Self::ArithmeticAverage => "算术平均",
            Self::ExclusiveLock { .. } => "互斥锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobState {
    pub id: MacroKnobId,
    pub name: String,
    pub value: f64,
    pub default_value: f64,
    pub last_touched_seq: u64,
    pub bypassed: bool,
}

impl MacroKnobState {
    pub fn new(
        id: MacroKnobId,
        name: impl Into<String>,
        default_value: f64,
    ) -> Result<Self, MacroSpecError> {
        let state = Self {
            id,
            name: name.into(),
            value: default_value,
            default_value,
            last_touched_seq: 0,
            bypassed: false,
        };
        state.validate()?;
        Ok(state)
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        ensure_non_empty_name("宏旋钮", &self.name)?;
        ensure_unit("value", self.value)?;
        ensure_unit("default_value", self.default_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParameterSpec {
    pub id: TargetParameterId,
    pub name: String,
    pub unit: String,
    pub physical_min: f64,
    pub physical_max: f64,
    pub default_norm: f64,
    pub arbitration_policy: ArbitrationPolicy,
    pub smoothing_ms: f64,
}

impl TargetParameterSpec {
    pub fn new(
        id: TargetParameterId,
        name: impl Into<String>,
        unit: impl Into<String>,
        physical_min: f64,
        physical_max: f64,
        default_norm: f64,
        arbitration_policy: ArbitrationPolicy,
    ) -> Result<Self, MacroSpecError> {
        let spec = Self {
            id,
            name: name.into(),
            unit: unit.into(),
            physical_min,
            physical_max,
            default_norm,
            arbitration_policy,
            smoothing_ms: 0.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        ensure_non_empty_name("目标参数", &self.name)?;
        ensure_finite("physical_min", self.physical_min)?;
        ensure_finite("physical_max", self.physical_max)?;
        if self.physical_min + EPSILON >= self.physical_max {
            return Err(MacroSpecError::InvalidRange {
                field: "目标物理范围",
                min: self.physical_min,
                max: self.physical_max,
            });
        }
        ensure_unit("default_norm", self.default_norm)?;
        self.arbitration_policy.validate()?;
        ensure_finite("smoothing_ms", self.smoothing_ms)?;
        if self.smoothing_ms < 0.0 {
            return Err(MacroSpecError::InvalidPositiveValue {
                field: "平滑时间",
                value: self.smoothing_ms,
            });
        }
        Ok(())
    }

    pub fn norm_to_physical(&self, norm: f64) -> f64 {
        self.physical_min + clamp_unit(norm) * (self.physical_max - self.physical_min)
    }

    pub fn physical_to_norm(&self, physical: f64) -> f64 {
        clamp_unit((physical - self.physical_min) / (self.physical_max - self.physical_min))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBindingSpec {
    pub id: BindingId,
    pub macro_id: MacroKnobId,
    pub target_id: TargetParameterId,
    pub input_window: InputWindow,
    pub range_min: f64,
    pub range_max: f64,
    pub curve: ResponseCurve,
    pub polarity_order: CurvePolarityOrder,
    pub clamp_mode: RangeClampMode,
    pub priority: i32,
    pub weight: f64,
    pub additive_bipolar: bool,
    pub enabled: bool,
}

impl MacroBindingSpec {
    pub fn new(
        id: BindingId,
        macro_id: MacroKnobId,
        target_id: TargetParameterId,
        range_min: f64,
        range_max: f64,
        curve: ResponseCurve,
    ) -> Result<Self, MacroSpecError> {
        let binding = Self {
            id,
            macro_id,
            target_id,
            input_window: InputWindow::full(),
            range_min,
            range_max,
            curve,
            polarity_order: CurvePolarityOrder::CurveBeforePolarity,
            clamp_mode: RangeClampMode::ClampToSubRange,
            priority: 0,
            weight: 1.0,
            additive_bipolar: false,
            enabled: true,
        };
        binding.validate()?;
        Ok(binding)
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        self.input_window.validate()?;
        ensure_unit("range_min", self.range_min)?;
        ensure_unit("range_max", self.range_max)?;
        self.curve.validate()?;
        ensure_finite("weight", self.weight)?;
        if self.weight <= 0.0 {
            return Err(MacroSpecError::InvalidPositiveValue {
                field: "仲裁权重",
                value: self.weight,
            });
        }
        Ok(())
    }

    pub fn polarity(&self) -> MappingPolarity {
        if (self.range_max - self.range_min).abs() <= EPSILON {
            MappingPolarity::Constant
        } else if self.range_min > self.range_max {
            MappingPolarity::Inverted
        } else {
            MappingPolarity::Normal
        }
    }

    pub fn is_inverted(&self) -> bool {
        self.polarity() == MappingPolarity::Inverted
    }

    pub fn ordered_sub_range(&self) -> (f64, f64) {
        if self.range_min <= self.range_max {
            (self.range_min, self.range_max)
        } else {
            (self.range_max, self.range_min)
        }
    }

    pub fn evaluate_binding(&self, macro_pos: f64) -> Result<BindingEvaluation, MacroSpecError> {
        self.validate()?;
        ensure_finite("macro_pos", macro_pos)?;
        let (windowed_t, input_clamped) = self.input_window.normalize(macro_pos);
        let (low, high) = self.ordered_sub_range();
        let raw_output = match self.polarity_order {
            CurvePolarityOrder::CurveBeforePolarity => {
                self.range_min
                    + self.curve.evaluate_unchecked(windowed_t) * (self.range_max - self.range_min)
            }
            CurvePolarityOrder::PolarityBeforeCurve => {
                let directed_t = if self.is_inverted() {
                    1.0 - windowed_t
                } else {
                    windowed_t
                };
                low + self.curve.evaluate_unchecked(directed_t) * (high - low)
            }
        };
        let (output_norm, output_clamped) =
            apply_range_clamp(raw_output, low, high, self.clamp_mode);
        let additive_delta = if self.additive_bipolar {
            output_norm - 0.5 * (low + high)
        } else {
            output_norm - low
        };
        Ok(BindingEvaluation {
            binding_id: self.id,
            macro_id: self.macro_id,
            target_id: self.target_id,
            windowed_input: windowed_t,
            input_clamped,
            output_norm,
            output_clamped,
            additive_delta,
            polarity: self.polarity(),
            priority: self.priority,
            weight: self.weight,
        })
    }

    pub fn inverse_macro_position(&self, target_norm: f64) -> Result<f64, MacroSpecError> {
        self.validate()?;
        ensure_finite("target_norm", target_norm)?;
        let span = self.range_max - self.range_min;
        if span.abs() <= EPSILON {
            return Err(MacroSpecError::ZeroTargetSpan {
                binding_id: self.id,
            });
        }
        let (low, high) = self.ordered_sub_range();
        let clamped_target = target_norm.clamp(low, high);
        let windowed_t = match self.polarity_order {
            CurvePolarityOrder::CurveBeforePolarity => self
                .curve
                .inverse(clamp_unit((clamped_target - self.range_min) / span))?,
            CurvePolarityOrder::PolarityBeforeCurve => {
                let directed = self
                    .curve
                    .inverse(clamp_unit((clamped_target - low) / (high - low)))?;
                if self.is_inverted() {
                    clamp_unit(1.0 - directed)
                } else {
                    directed
                }
            }
        };
        Ok(self.input_window.denormalize(windowed_t))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingEvaluation {
    pub binding_id: BindingId,
    pub macro_id: MacroKnobId,
    pub target_id: TargetParameterId,
    pub windowed_input: f64,
    pub input_clamped: bool,
    pub output_norm: f64,
    pub output_clamped: bool,
    pub additive_delta: f64,
    pub polarity: MappingPolarity,
    pub priority: i32,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTargetValue {
    pub target_id: TargetParameterId,
    pub final_norm: f64,
    pub final_physical: f64,
    pub saturated: bool,
    pub policy: ArbitrationPolicy,
    pub winning_binding_id: Option<BindingId>,
    pub active_bindings: Vec<BindingEvaluation>,
    pub suppressed_binding_ids: Vec<BindingId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RackEvaluationResult {
    pub targets: BTreeMap<TargetParameterId, ResolvedTargetValue>,
    pub active_binding_count: usize,
    pub saturated_target_count: usize,
    pub conflicted_target_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDiagnostic {
    pub target_id: TargetParameterId,
    pub severity: ConflictSeverity,
    pub involved_bindings: Vec<BindingId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictAuditReport {
    pub diagnostics: Vec<ConflictDiagnostic>,
    pub multi_bound_targets: BTreeSet<TargetParameterId>,
    pub exclusive_lock_conflicts: usize,
    pub priority_ties: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroVariation {
    pub id: VariationId,
    pub name: String,
    pub macro_values: BTreeMap<MacroKnobId, f64>,
    pub locked_macros: BTreeSet<MacroKnobId>,
    pub default_morph_curve: ResponseCurve,
}

impl MacroVariation {
    pub fn new(
        id: VariationId,
        name: impl Into<String>,
        macro_values: BTreeMap<MacroKnobId, f64>,
    ) -> Result<Self, MacroSpecError> {
        let variation = Self {
            id,
            name: name.into(),
            macro_values,
            locked_macros: BTreeSet::new(),
            default_morph_curve: ResponseCurve::Linear,
        };
        variation.validate()?;
        Ok(variation)
    }

    pub fn validate(&self) -> Result<(), MacroSpecError> {
        ensure_non_empty_name("宏变体快照", &self.name)?;
        self.default_morph_curve.validate()?;
        for &value in self.macro_values.values() {
            ensure_unit("variation.macro_value", value)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariationMacroDelta {
    pub macro_id: MacroKnobId,
    pub current_value: f64,
    pub next_value: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariationDiffReport {
    pub macro_deltas: Vec<VariationMacroDelta>,
    pub changed_macro_count: usize,
    pub locked_macro_count: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VariationBank {
    pub variations: BTreeMap<VariationId, MacroVariation>,
}

impl VariationBank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, variation: MacroVariation) -> Result<(), MacroSpecError> {
        variation.validate()?;
        if self.variations.contains_key(&variation.id) {
            return Err(MacroSpecError::exists("宏变体快照", variation.id.0));
        }
        self.variations.insert(variation.id, variation);
        Ok(())
    }

    pub fn get(&self, variation_id: VariationId) -> Result<&MacroVariation, MacroSpecError> {
        self.variations
            .get(&variation_id)
            .ok_or_else(|| MacroSpecError::not_found("宏变体快照", variation_id.0))
    }

    pub fn morph_between(
        &self,
        from_id: VariationId,
        to_id: VariationId,
        alpha: f64,
        curve_override: Option<ResponseCurve>,
        current_values: &BTreeMap<MacroKnobId, f64>,
    ) -> Result<BTreeMap<MacroKnobId, f64>, MacroSpecError> {
        ensure_unit("alpha", alpha)?;
        let (from_var, to_var) = (self.get(from_id)?, self.get(to_id)?);
        let curve = curve_override.map_or(to_var.default_morph_curve, |c| c);
        let shaped_alpha = curve.evaluate(alpha)?;
        let mut all_ids = BTreeSet::new();
        all_ids.extend(current_values.keys().copied());
        all_ids.extend(from_var.macro_values.keys().copied());
        all_ids.extend(to_var.macro_values.keys().copied());

        let mut output = BTreeMap::new();
        for macro_id in all_ids {
            let current = current_values.get(&macro_id).copied().map_or(0.0, |v| v);
            if from_var.locked_macros.contains(&macro_id)
                || to_var.locked_macros.contains(&macro_id)
            {
                output.insert(macro_id, current);
                continue;
            }
            let a = from_var
                .macro_values
                .get(&macro_id)
                .copied()
                .map_or(current, |v| v);
            let b = to_var
                .macro_values
                .get(&macro_id)
                .copied()
                .map_or(current, |v| v);
            output.insert(macro_id, clamp_unit(a + (b - a) * shaped_alpha));
        }
        Ok(output)
    }

    pub fn morph_timeline(
        &self,
        keyframes: &[(f64, VariationId)],
        position: f64,
        curve_override: Option<ResponseCurve>,
        current_values: &BTreeMap<MacroKnobId, f64>,
    ) -> Result<BTreeMap<MacroKnobId, f64>, MacroSpecError> {
        if keyframes.is_empty() {
            return Err(MacroSpecError::EmptyTimeline);
        }
        ensure_unit("position", position)?;
        for (idx, &(pos, var_id)) in keyframes.iter().enumerate() {
            ensure_unit("keyframe.position", pos)?;
            let _ = self.get(var_id)?;
            if idx > 0 && pos <= keyframes[idx - 1].0 + EPSILON {
                return Err(MacroSpecError::InvalidTimelineOrder {
                    index: idx,
                    prev_pos: keyframes[idx - 1].0,
                    curr_pos: pos,
                });
            }
        }
        if keyframes.len() == 1 || position <= keyframes[0].0 {
            let first = keyframes[0].1;
            return self.morph_between(first, first, 0.0, curve_override, current_values);
        }
        let last = keyframes[keyframes.len() - 1];
        if position >= last.0 {
            return self.morph_between(last.1, last.1, 1.0, curve_override, current_values);
        }
        for window in keyframes.windows(2) {
            let ((p0, v0), (p1, v1)) = (window[0], window[1]);
            if position >= p0 && position <= p1 {
                let alpha = clamp_unit((position - p0) / (p1 - p0));
                return self.morph_between(v0, v1, alpha, curve_override, current_values);
            }
        }
        self.morph_between(last.1, last.1, 1.0, curve_override, current_values)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MacroRackSpec {
    pub macros: BTreeMap<MacroKnobId, MacroKnobState>,
    pub targets: BTreeMap<TargetParameterId, TargetParameterSpec>,
    pub bindings: BTreeMap<BindingId, MacroBindingSpec>,
    pub variations: VariationBank,
    touch_clock: u64,
}

impl MacroRackSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_macro(&mut self, state: MacroKnobState) -> Result<(), MacroSpecError> {
        state.validate()?;
        if self.macros.contains_key(&state.id) {
            return Err(MacroSpecError::exists("宏旋钮", state.id.0));
        }
        self.macros.insert(state.id, state);
        Ok(())
    }

    pub fn add_target(&mut self, spec: TargetParameterSpec) -> Result<(), MacroSpecError> {
        spec.validate()?;
        if self.targets.contains_key(&spec.id) {
            return Err(MacroSpecError::exists("目标参数", spec.id.0));
        }
        self.verify_exclusive_lock_owner(spec.id, spec.arbitration_policy)?;
        self.targets.insert(spec.id, spec);
        Ok(())
    }

    pub fn set_target_policy(
        &mut self,
        target_id: TargetParameterId,
        policy: ArbitrationPolicy,
    ) -> Result<(), MacroSpecError> {
        policy.validate()?;
        self.verify_exclusive_lock_owner(target_id, policy)?;
        let target = self
            .targets
            .get_mut(&target_id)
            .ok_or_else(|| MacroSpecError::not_found("目标参数", target_id.0))?;
        target.arbitration_policy = policy;
        Ok(())
    }

    fn verify_exclusive_lock_owner(
        &self,
        target_id: TargetParameterId,
        policy: ArbitrationPolicy,
    ) -> Result<(), MacroSpecError> {
        if let ArbitrationPolicy::ExclusiveLock { owner_macro_id } = policy
            && !self.macros.contains_key(&owner_macro_id)
        {
            return Err(MacroSpecError::ExclusiveLockOwnerMissing {
                target_id,
                owner_macro_id,
            });
        }
        Ok(())
    }

    pub fn add_binding(&mut self, binding: MacroBindingSpec) -> Result<(), MacroSpecError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.id) {
            return Err(MacroSpecError::exists("映射绑定", binding.id.0));
        }
        if !self.macros.contains_key(&binding.macro_id) {
            return Err(MacroSpecError::not_found("宏旋钮", binding.macro_id.0));
        }
        if !self.targets.contains_key(&binding.target_id) {
            return Err(MacroSpecError::not_found("目标参数", binding.target_id.0));
        }
        for existing in self.bindings.values() {
            if existing.macro_id == binding.macro_id && existing.target_id == binding.target_id {
                return Err(MacroSpecError::DuplicateMacroTargetBinding {
                    macro_id: binding.macro_id,
                    target_id: binding.target_id,
                    existing_binding_id: existing.id,
                });
            }
        }
        self.bindings.insert(binding.id, binding);
        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        binding_id: BindingId,
    ) -> Result<MacroBindingSpec, MacroSpecError> {
        self.bindings
            .remove(&binding_id)
            .ok_or_else(|| MacroSpecError::not_found("映射绑定", binding_id.0))
    }

    pub fn set_macro_value(
        &mut self,
        macro_id: MacroKnobId,
        value: f64,
    ) -> Result<u64, MacroSpecError> {
        ensure_unit("value", value)?;
        let macro_state = self
            .macros
            .get_mut(&macro_id)
            .ok_or_else(|| MacroSpecError::not_found("宏旋钮", macro_id.0))?;
        self.touch_clock = self.touch_clock.saturating_add(1);
        macro_state.value = value;
        macro_state.last_touched_seq = self.touch_clock;
        Ok(self.touch_clock)
    }

    pub fn set_macro_bypassed(
        &mut self,
        macro_id: MacroKnobId,
        bypassed: bool,
    ) -> Result<(), MacroSpecError> {
        let macro_state = self
            .macros
            .get_mut(&macro_id)
            .ok_or_else(|| MacroSpecError::not_found("宏旋钮", macro_id.0))?;
        macro_state.bypassed = bypassed;
        Ok(())
    }

    pub fn current_macro_map(&self) -> BTreeMap<MacroKnobId, f64> {
        self.macros
            .iter()
            .map(|(id, state)| (*id, state.value))
            .collect()
    }

    pub fn capture_variation(
        &mut self,
        id: VariationId,
        name: impl Into<String>,
        locked_macros: BTreeSet<MacroKnobId>,
        default_morph_curve: ResponseCurve,
    ) -> Result<(), MacroSpecError> {
        default_morph_curve.validate()?;
        for locked_id in &locked_macros {
            if !self.macros.contains_key(locked_id) {
                return Err(MacroSpecError::not_found("宏旋钮", locked_id.0));
            }
        }
        let mut variation = MacroVariation::new(id, name, self.current_macro_map())?;
        variation.locked_macros = locked_macros;
        variation.default_morph_curve = default_morph_curve;
        self.variations.insert(variation)
    }

    pub fn preview_variation_diff(
        &self,
        target_values: &BTreeMap<MacroKnobId, f64>,
        locked_macros: &BTreeSet<MacroKnobId>,
    ) -> VariationDiffReport {
        let mut deltas = Vec::new();
        let (mut changed, mut locked) = (0usize, 0usize);
        for (macro_id, state) in &self.macros {
            let is_locked = locked_macros.contains(macro_id);
            let next_val = if is_locked {
                locked += 1;
                state.value
            } else {
                target_values
                    .get(macro_id)
                    .copied()
                    .map_or(state.value, clamp_unit)
            };
            if (next_val - state.value).abs() > EPSILON {
                changed += 1;
            }
            deltas.push(VariationMacroDelta {
                macro_id: *macro_id,
                current_value: state.value,
                next_value: next_val,
                locked: is_locked,
            });
        }
        VariationDiffReport {
            macro_deltas: deltas,
            changed_macro_count: changed,
            locked_macro_count: locked,
        }
    }

    pub fn recall_variation(
        &mut self,
        variation_id: VariationId,
    ) -> Result<VariationDiffReport, MacroSpecError> {
        let variation = self.variations.get(variation_id)?.clone();
        let report = self.preview_variation_diff(&variation.macro_values, &variation.locked_macros);
        for delta in &report.macro_deltas {
            if !delta.locked {
                let _ = self.set_macro_value(delta.macro_id, delta.next_value)?;
            }
        }
        Ok(report)
    }

    pub fn apply_macro_map(
        &mut self,
        values: &BTreeMap<MacroKnobId, f64>,
    ) -> Result<RackEvaluationResult, MacroSpecError> {
        for (&macro_id, &value) in values {
            if self.macros.contains_key(&macro_id) {
                let _ = self.set_macro_value(macro_id, value)?;
            }
        }
        self.evaluate_all()
    }

    pub fn apply_variation_morph(
        &mut self,
        from_id: VariationId,
        to_id: VariationId,
        alpha: f64,
        curve_override: Option<ResponseCurve>,
    ) -> Result<RackEvaluationResult, MacroSpecError> {
        let current = self.current_macro_map();
        let blended =
            self.variations
                .morph_between(from_id, to_id, alpha, curve_override, &current)?;
        self.apply_macro_map(&blended)
    }

    pub fn evaluate_target(
        &self,
        target_id: TargetParameterId,
    ) -> Result<ResolvedTargetValue, MacroSpecError> {
        let target = self
            .targets
            .get(&target_id)
            .ok_or_else(|| MacroSpecError::not_found("目标参数", target_id.0))?;
        let mut active_evals = Vec::new();
        for binding in self.bindings.values() {
            if binding.target_id != target_id || !binding.enabled {
                continue;
            }
            let macro_state = self
                .macros
                .get(&binding.macro_id)
                .ok_or_else(|| MacroSpecError::not_found("宏旋钮", binding.macro_id.0))?;
            if !macro_state.bypassed {
                active_evals.push((
                    binding.evaluate_binding(macro_state.value)?,
                    macro_state.last_touched_seq,
                ));
            }
        }

        if active_evals.is_empty() {
            return Ok(ResolvedTargetValue {
                target_id,
                final_norm: target.default_norm,
                final_physical: target.norm_to_physical(target.default_norm),
                saturated: false,
                policy: target.arbitration_policy,
                winning_binding_id: None,
                active_bindings: Vec::new(),
                suppressed_binding_ids: Vec::new(),
            });
        }

        let (final_norm, saturated, winning_binding_id, suppressed_binding_ids) =
            arbitrate_target(target, &active_evals);
        Ok(ResolvedTargetValue {
            target_id,
            final_norm,
            final_physical: target.norm_to_physical(final_norm),
            saturated,
            policy: target.arbitration_policy,
            winning_binding_id,
            active_bindings: active_evals.into_iter().map(|(e, _)| e).collect(),
            suppressed_binding_ids,
        })
    }

    pub fn evaluate_all(&self) -> Result<RackEvaluationResult, MacroSpecError> {
        let mut targets = BTreeMap::new();
        let (mut active_binding_count, mut saturated_target_count, mut conflicted_target_count) =
            (0usize, 0usize, 0usize);
        for &target_id in self.targets.keys() {
            let resolved = self.evaluate_target(target_id)?;
            active_binding_count += resolved.active_bindings.len();
            saturated_target_count += usize::from(resolved.saturated);
            conflicted_target_count += usize::from(resolved.active_bindings.len() > 1);
            targets.insert(target_id, resolved);
        }
        Ok(RackEvaluationResult {
            targets,
            active_binding_count,
            saturated_target_count,
            conflicted_target_count,
        })
    }

    pub fn audit_conflicts(&self) -> ConflictAuditReport {
        let mut grouped: BTreeMap<TargetParameterId, Vec<&MacroBindingSpec>> = BTreeMap::new();
        for binding in self.bindings.values() {
            if binding.enabled
                && !self
                    .macros
                    .get(&binding.macro_id)
                    .is_some_and(|m| m.bypassed)
            {
                grouped.entry(binding.target_id).or_default().push(binding);
            }
        }
        let mut diagnostics = Vec::new();
        let mut multi_bound_targets = BTreeSet::new();
        let (mut exclusive_lock_conflicts, mut priority_ties) = (0usize, 0usize);

        for (target_id, list) in grouped {
            let Some(target) = self.targets.get(&target_id) else {
                continue;
            };
            if list.len() > 1 {
                multi_bound_targets.insert(target_id);
                diagnostics.push(ConflictDiagnostic {
                    target_id,
                    severity: ConflictSeverity::Info,
                    involved_bindings: list.iter().map(|b| b.id).collect(),
                    message: format!(
                        "目标参数“{}”({})存在 {} 个活跃宏映射，当前按“{}”策略仲裁",
                        target.name,
                        target_id.0,
                        list.len(),
                        target.arbitration_policy.label_zh()
                    ),
                });
            }
            if let ArbitrationPolicy::ExclusiveLock { owner_macro_id } = target.arbitration_policy {
                let blocked: Vec<BindingId> = list
                    .iter()
                    .filter(|b| b.macro_id != owner_macro_id)
                    .map(|b| b.id)
                    .collect();
                if !blocked.is_empty() {
                    exclusive_lock_conflicts += blocked.len();
                    diagnostics.push(ConflictDiagnostic {
                        target_id,
                        severity: ConflictSeverity::Warning,
                        involved_bindings: blocked,
                        message: format!(
                            "目标参数“{}”已被宏旋钮 {} 互斥锁定，其余绑定输出已被抑制",
                            target.name, owner_macro_id.0
                        ),
                    });
                }
            }
            if matches!(
                target.arbitration_policy,
                ArbitrationPolicy::HighestPriorityWins
            ) && list.len() > 1
            {
                let max_prio = list.iter().map(|b| b.priority).fold(i32::MIN, i32::max);
                let tied: Vec<BindingId> = list
                    .iter()
                    .filter(|b| b.priority == max_prio)
                    .map(|b| b.id)
                    .collect();
                if tied.len() > 1 {
                    priority_ties += 1;
                    diagnostics.push(ConflictDiagnostic {
                        target_id,
                        severity: ConflictSeverity::Warning,
                        involved_bindings: tied,
                        message: format!(
                            "目标参数“{}”在最高优先级 {} 上出现平局，将回退至最近触碰顺序仲裁",
                            target.name, max_prio
                        ),
                    });
                }
            }
            for b in &list {
                if b.polarity() == MappingPolarity::Constant {
                    diagnostics.push(ConflictDiagnostic {
                        target_id,
                        severity: ConflictSeverity::Error,
                        involved_bindings: vec![b.id],
                        message: format!(
                            "映射绑定 {} 的最小与最大输出相等（{}），属于零跨度常量映射",
                            b.id.0, b.range_min
                        ),
                    });
                }
            }
        }
        ConflictAuditReport {
            diagnostics,
            multi_bound_targets,
            exclusive_lock_conflicts,
            priority_ties,
        }
    }
}

fn apply_range_clamp(raw: f64, low: f64, high: f64, mode: RangeClampMode) -> (f64, bool) {
    let (lo, hi) = match mode {
        RangeClampMode::ClampToSubRange => (low, high),
        RangeClampMode::ClampToParameterBounds => (0.0, 1.0),
    };
    if raw < lo {
        (lo, true)
    } else if raw > hi {
        (hi, true)
    } else {
        (raw, false)
    }
}

fn collect_suppressed(
    active_evals: &[(BindingEvaluation, u64)],
    winner_idx: usize,
) -> Vec<BindingId> {
    active_evals
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != winner_idx)
        .map(|(_, (e, _))| e.binding_id)
        .collect()
}

fn pick_best_index(active_evals: &[(BindingEvaluation, u64)], by_priority_first: bool) -> usize {
    let mut best_idx = 0usize;
    for idx in 1..active_evals.len() {
        let ((curr, cseq), (best, bseq)) = (&active_evals[idx], &active_evals[best_idx]);
        let better = if by_priority_first {
            (curr.priority, *cseq, std::cmp::Reverse(curr.macro_id))
                > (best.priority, *bseq, std::cmp::Reverse(best.macro_id))
        } else {
            (*cseq, curr.priority, std::cmp::Reverse(curr.macro_id))
                > (*bseq, best.priority, std::cmp::Reverse(best.macro_id))
        };
        if better {
            best_idx = idx;
        }
    }
    best_idx
}

fn arbitrate_target(
    target: &TargetParameterSpec,
    active_evals: &[(BindingEvaluation, u64)],
) -> (f64, bool, Option<BindingId>, Vec<BindingId>) {
    match target.arbitration_policy {
        ArbitrationPolicy::LastTouchedWins | ArbitrationPolicy::HighestPriorityWins => {
            let best_idx = pick_best_index(
                active_evals,
                matches!(
                    target.arbitration_policy,
                    ArbitrationPolicy::HighestPriorityWins
                ),
            );
            let w = &active_evals[best_idx].0;
            (
                w.output_norm,
                w.output_clamped || w.input_clamped,
                Some(w.binding_id),
                collect_suppressed(active_evals, best_idx),
            )
        }
        ArbitrationPolicy::AdditiveSum { base_value } => {
            let sum = active_evals
                .iter()
                .fold(base_value, |acc, (e, _)| acc + e.additive_delta);
            (
                clamp_unit(sum),
                !(0.0..=1.0).contains(&sum),
                None,
                Vec::new(),
            )
        }
        ArbitrationPolicy::WeightedAverage => {
            let (wsum, wtot) = active_evals.iter().fold((0.0, 0.0), |(s, w), (e, _)| {
                (s + e.output_norm * e.weight, w + e.weight)
            });
            let avg = if wtot > EPSILON {
                wsum / wtot
            } else {
                target.default_norm
            };
            (clamp_unit(avg), false, None, Vec::new())
        }
        ArbitrationPolicy::ArithmeticAverage => {
            let sum = active_evals
                .iter()
                .fold(0.0, |acc, (e, _)| acc + e.output_norm);
            (
                clamp_unit(sum / (active_evals.len() as f64)),
                false,
                None,
                Vec::new(),
            )
        }
        ArbitrationPolicy::ExclusiveLock { owner_macro_id } => {
            match active_evals
                .iter()
                .position(|(e, _)| e.macro_id == owner_macro_id)
            {
                Some(idx) => {
                    let w = &active_evals[idx].0;
                    (
                        w.output_norm,
                        w.output_clamped || w.input_clamped,
                        Some(w.binding_id),
                        collect_suppressed(active_evals, idx),
                    )
                }
                None => (
                    target.default_norm,
                    false,
                    None,
                    active_evals.iter().map(|(e, _)| e.binding_id).collect(),
                ),
            }
        }
    }
}

fn logistic(x: f64, steepness: f64, midpoint: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - midpoint)).exp())
}

fn quantize_step(x: f64, steps: u32, mode: StepQuantizeMode) -> f64 {
    let denom = f64::from(steps - 1);
    let scaled = x * denom;
    let quantized = match mode {
        StepQuantizeMode::Floor => scaled.floor(),
        StepQuantizeMode::Round => scaled.round(),
        StepQuantizeMode::Ceil => scaled.ceil(),
        StepQuantizeMode::SymmetricLevels => (x * f64::from(steps)).floor().min(denom),
    };
    clamp_unit(quantized.clamp(0.0, denom) / denom)
}

fn clamp_unit(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), MacroSpecError> {
    if !value.is_finite() {
        return Err(MacroSpecError::NonFiniteValue { field, value });
    }
    Ok(())
}

fn ensure_unit(field: &'static str, value: f64) -> Result<(), MacroSpecError> {
    ensure_finite(field, value)?;
    if !(0.0..=1.0).contains(&value) {
        return Err(MacroSpecError::OutOfUnitRange { field, value });
    }
    Ok(())
}

fn ensure_curve_pos(
    curve: &'static str,
    field: &'static str,
    value: f64,
    max: f64,
) -> Result<(), MacroSpecError> {
    ensure_finite(field, value)?;
    if value <= 0.0 || value > max {
        return Err(MacroSpecError::bad_curve(
            curve,
            format!("{field}必须位于 (0.0, {max}]，当前值为 {value}"),
        ));
    }
    Ok(())
}

fn ensure_non_empty_name(entity: &'static str, name: &str) -> Result<(), MacroSpecError> {
    if name.trim().is_empty() {
        return Err(MacroSpecError::EmptyName { entity });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
