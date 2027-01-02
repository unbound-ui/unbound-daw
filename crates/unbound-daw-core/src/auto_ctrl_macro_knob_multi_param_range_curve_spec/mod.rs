use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const EPSILON: f64 = 1.0e-9;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroId(String);

impl MacroId {
    pub fn new(raw: &str) -> Result<Self, MacroCurveError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroCurveError::InvalidIdentifier {
                kind: "宏旋钮标识",
                reason: "不能为空".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TargetParamId(String);

impl TargetParamId {
    pub fn new(raw: &str) -> Result<Self, MacroCurveError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroCurveError::InvalidIdentifier {
                kind: "目标参数标识",
                reason: "不能为空".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotId(String);

impl SnapshotId {
    pub fn new(raw: &str) -> Result<Self, MacroCurveError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroCurveError::InvalidIdentifier {
                kind: "快照标识",
                reason: "不能为空".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MacroCurveError {
    InvalidIdentifier {
        kind: &'static str,
        reason: String,
    },
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRange {
        start: f64,
        end: f64,
    },
    InvalidCurveParameter {
        curve: &'static str,
        reason: String,
    },
    InvalidStepCount {
        steps: u32,
    },
    MacroNotFound {
        macro_id: String,
    },
    MacroAlreadyExists {
        macro_id: String,
    },
    TargetAlreadyBound {
        macro_id: String,
        target_id: String,
    },
    TargetNotBound {
        macro_id: String,
        target_id: String,
    },
    BindingLimitExceeded {
        macro_id: String,
        limit: usize,
    },
    ConflictDetected {
        target_id: String,
        sources: Vec<String>,
    },
    SnapshotNotFound {
        snapshot_id: String,
    },
    SnapshotAlreadyExists {
        snapshot_id: String,
    },
}

impl fmt::Display for MacroCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { kind, reason } => {
                write!(f, "{kind}无效：{reason}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段“{field}”必须是有限数值")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "字段“{field}”的值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidRange { start, end } => {
                write!(f, "输出区间无效：起点 {start} 与终点 {end} 不能相等")
            }
            Self::InvalidCurveParameter { curve, reason } => {
                write!(f, "曲线“{curve}”参数无效：{reason}")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "步进曲线级数 {steps} 无效，至少需要 2 级")
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "未找到宏旋钮：{macro_id}")
            }
            Self::MacroAlreadyExists { macro_id } => {
                write!(f, "宏旋钮已存在：{macro_id}")
            }
            Self::TargetAlreadyBound {
                macro_id,
                target_id,
            } => {
                write!(f, "宏旋钮“{macro_id}”已绑定目标参数“{target_id}”")
            }
            Self::TargetNotBound {
                macro_id,
                target_id,
            } => {
                write!(f, "宏旋钮“{macro_id}”未绑定目标参数“{target_id}”")
            }
            Self::BindingLimitExceeded { macro_id, limit } => {
                write!(f, "宏旋钮“{macro_id}”绑定数量超过上限 {limit}")
            }
            Self::ConflictDetected { target_id, sources } => {
                write!(
                    f,
                    "目标参数“{target_id}”存在绑定冲突，来源宏旋钮：{}",
                    sources.join("、")
                )
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到快照变体：{snapshot_id}")
            }
            Self::SnapshotAlreadyExists { snapshot_id } => {
                write!(f, "快照变体已存在：{snapshot_id}")
            }
        }
    }
}

impl std::error::Error for MacroCurveError {}

fn ensure_finite(field: &'static str, value: f64) -> Result<f64, MacroCurveError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(MacroCurveError::NonFiniteValue { field })
    }
}

fn ensure_unit(field: &'static str, value: f64) -> Result<f64, MacroCurveError> {
    let checked = ensure_finite(field, value)?;
    if !(0.0..=1.0).contains(&checked) {
        return Err(MacroCurveError::OutOfRange {
            field,
            value: checked,
            min: 0.0,
            max: 1.0,
        });
    }
    Ok(checked)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MappingDirection {
    Forward,
    Inverted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Logarithmic { base: f64 },
    Exponential { exponent: f64 },
    SCurve { steepness: f64 },
    Stepped { steps: u32 },
}

impl ResponseCurve {
    pub fn validate(&self) -> Result<(), MacroCurveError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Logarithmic { base } => {
                let b = ensure_finite("对数底数", base)?;
                if b <= 1.0 {
                    return Err(MacroCurveError::InvalidCurveParameter {
                        curve: "对数曲线",
                        reason: format!("底数 {b} 必须大于 1.0"),
                    });
                }
                Ok(())
            }
            Self::Exponential { exponent } => {
                let e = ensure_finite("指数幂次", exponent)?;
                if e <= 0.0 {
                    return Err(MacroCurveError::InvalidCurveParameter {
                        curve: "指数曲线",
                        reason: format!("幂次 {e} 必须大于 0.0"),
                    });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                let s = ensure_finite("S曲线陡度", steepness)?;
                if s <= 0.0 {
                    return Err(MacroCurveError::InvalidCurveParameter {
                        curve: "S曲线",
                        reason: format!("陡度 {s} 必须大于 0.0"),
                    });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if steps < 2 {
                    return Err(MacroCurveError::InvalidStepCount { steps });
                }
                Ok(())
            }
        }
    }

    pub fn shape(&self, normalized: f64) -> Result<f64, MacroCurveError> {
        self.validate()?;
        let x = ensure_unit("归一化输入", normalized)?;
        let y = match *self {
            Self::Linear => x,
            Self::Logarithmic { base } => {
                let denom = base.ln();
                (1.0 + x * (base - 1.0)).ln() / denom
            }
            Self::Exponential { exponent } => x.powf(exponent),
            Self::SCurve { steepness } => {
                let raw = 1.0 / (1.0 + (-steepness * (x - 0.5)).exp());
                let lo = 1.0 / (1.0 + (steepness * 0.5).exp());
                let hi = 1.0 / (1.0 + (-steepness * 0.5).exp());
                let span = hi - lo;
                if span.abs() < EPSILON {
                    x
                } else {
                    (raw - lo) / span
                }
            }
            Self::Stepped { steps } => {
                let max_index = (steps - 1) as f64;
                ((x * max_index).floor() / max_index).clamp(0.0, 1.0)
            }
        };
        Ok(y.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipolarConfig {
    pub center: f64,
    pub deadzone: f64,
    pub offset: f64,
}

impl BipolarConfig {
    pub fn new(center: f64, deadzone: f64, offset: f64) -> Result<Self, MacroCurveError> {
        let c = ensure_unit("双极中心", center)?;
        let d = ensure_unit("双极死区", deadzone)?;
        if d >= 0.5 {
            return Err(MacroCurveError::OutOfRange {
                field: "双极死区",
                value: d,
                min: 0.0,
                max: 0.499_999,
            });
        }
        let o = ensure_finite("双极偏移", offset)?;
        if !(-1.0..=1.0).contains(&o) {
            return Err(MacroCurveError::OutOfRange {
                field: "双极偏移",
                value: o,
                min: -1.0,
                max: 1.0,
            });
        }
        Ok(Self {
            center: c,
            deadzone: d,
            offset: o,
        })
    }

    pub fn apply(&self, input: f64) -> Result<f64, MacroCurveError> {
        let x = ensure_unit("双极输入", input)?;
        let shifted = x - self.center;
        let signed = if shifted.abs() <= self.deadzone {
            0.0
        } else if shifted > 0.0 {
            let avail = (1.0 - self.center - self.deadzone).max(EPSILON);
            ((shifted - self.deadzone) / avail).clamp(0.0, 1.0)
        } else {
            let avail = (self.center - self.deadzone).max(EPSILON);
            -(((-shifted) - self.deadzone) / avail).clamp(0.0, 1.0)
        };
        Ok(((signed + self.offset) * 0.5 + 0.5).clamp(0.0, 1.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamRange {
    pub min_value: f64,
    pub max_value: f64,
}

impl ParamRange {
    pub fn new(min_value: f64, max_value: f64) -> Result<Self, MacroCurveError> {
        let lo = ensure_finite("输出下限", min_value)?;
        let hi = ensure_finite("输出上限", max_value)?;
        if (hi - lo).abs() < EPSILON {
            return Err(MacroCurveError::InvalidRange { start: lo, end: hi });
        }
        Ok(Self {
            min_value: lo,
            max_value: hi,
        })
    }

    pub fn map_unit(
        &self,
        shaped: f64,
        direction: MappingDirection,
    ) -> Result<f64, MacroCurveError> {
        let t = ensure_unit("映射比例", shaped)?;
        let effective = match direction {
            MappingDirection::Forward => t,
            MappingDirection::Inverted => 1.0 - t,
        };
        Ok(self.min_value + (self.max_value - self.min_value) * effective)
    }

    pub fn normalized_min(&self) -> f64 {
        self.min_value.min(self.max_value)
    }

    pub fn normalized_max(&self) -> f64 {
        self.min_value.max(self.max_value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamBinding {
    pub target_id: TargetParamId,
    pub range: ParamRange,
    pub direction: MappingDirection,
    pub curve: ResponseCurve,
    pub bipolar: Option<BipolarConfig>,
    pub priority: i32,
    pub weight: f64,
    pub enabled: bool,
}

impl ParamBinding {
    pub fn new(
        target_id: TargetParamId,
        range: ParamRange,
        direction: MappingDirection,
        curve: ResponseCurve,
    ) -> Result<Self, MacroCurveError> {
        curve.validate()?;
        Ok(Self {
            target_id,
            range,
            direction,
            curve,
            bipolar: None,
            priority: 0,
            weight: 1.0,
            enabled: true,
        })
    }

    pub fn with_bipolar(mut self, bipolar: BipolarConfig) -> Self {
        self.bipolar = Some(bipolar);
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_weight(mut self, weight: f64) -> Result<Self, MacroCurveError> {
        let w = ensure_finite("绑定权重", weight)?;
        if w < 0.0 {
            return Err(MacroCurveError::OutOfRange {
                field: "绑定权重",
                value: w,
                min: 0.0,
                max: f64::MAX,
            });
        }
        self.weight = w;
        Ok(self)
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn evaluate(&self, macro_position: f64) -> Result<f64, MacroCurveError> {
        let pos = ensure_unit("宏旋钮位置", macro_position)?;
        let adjusted = match self.bipolar {
            Some(cfg) => cfg.apply(pos)?,
            None => pos,
        };
        let shaped = self.curve.shape(adjusted)?;
        self.range.map_unit(shaped, self.direction)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroKnob {
    pub id: MacroId,
    pub label: String,
    position: f64,
    default_position: f64,
    max_bindings: usize,
    bindings: BTreeMap<TargetParamId, ParamBinding>,
}

impl MacroKnob {
    pub fn new(
        id: MacroId,
        label: &str,
        default_position: f64,
        max_bindings: usize,
    ) -> Result<Self, MacroCurveError> {
        let def = ensure_unit("默认位置", default_position)?;
        if max_bindings == 0 {
            return Err(MacroCurveError::BindingLimitExceeded {
                macro_id: id.as_str().to_string(),
                limit: 0,
            });
        }
        let cleaned_label = label.trim();
        if cleaned_label.is_empty() {
            return Err(MacroCurveError::InvalidIdentifier {
                kind: "宏旋钮名称",
                reason: "不能为空".to_string(),
            });
        }
        Ok(Self {
            id,
            label: cleaned_label.to_string(),
            position: def,
            default_position: def,
            max_bindings,
            bindings: BTreeMap::new(),
        })
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn default_position(&self) -> f64 {
        self.default_position
    }

    pub fn set_position(&mut self, value: f64) -> Result<(), MacroCurveError> {
        self.position = ensure_unit("宏旋钮位置", value)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.position = self.default_position;
    }

    pub fn bindings(&self) -> &BTreeMap<TargetParamId, ParamBinding> {
        &self.bindings
    }

    pub fn add_binding(&mut self, binding: ParamBinding) -> Result<(), MacroCurveError> {
        if self.bindings.contains_key(&binding.target_id) {
            return Err(MacroCurveError::TargetAlreadyBound {
                macro_id: self.id.as_str().to_string(),
                target_id: binding.target_id.as_str().to_string(),
            });
        }
        if self.bindings.len() >= self.max_bindings {
            return Err(MacroCurveError::BindingLimitExceeded {
                macro_id: self.id.as_str().to_string(),
                limit: self.max_bindings,
            });
        }
        self.bindings.insert(binding.target_id.clone(), binding);
        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        target_id: &TargetParamId,
    ) -> Result<ParamBinding, MacroCurveError> {
        self.bindings
            .remove(target_id)
            .ok_or_else(|| MacroCurveError::TargetNotBound {
                macro_id: self.id.as_str().to_string(),
                target_id: target_id.as_str().to_string(),
            })
    }

    pub fn set_binding_enabled(
        &mut self,
        target_id: &TargetParamId,
        enabled: bool,
    ) -> Result<(), MacroCurveError> {
        let entry =
            self.bindings
                .get_mut(target_id)
                .ok_or_else(|| MacroCurveError::TargetNotBound {
                    macro_id: self.id.as_str().to_string(),
                    target_id: target_id.as_str().to_string(),
                })?;
        entry.set_enabled(enabled);
        Ok(())
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<TargetParamId, f64>, MacroCurveError> {
        let mut results = BTreeMap::new();
        for (target_id, binding) in &self.bindings {
            if binding.enabled {
                results.insert(target_id.clone(), binding.evaluate(self.position)?);
            }
        }
        Ok(results)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictArbitrationPolicy {
    LastWins,
    HighestPriority,
    WeightedAverage,
    Additive,
    Multiply,
    MaxValue,
    MinValue,
    RejectConflict,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CandidateContribution {
    pub macro_id: MacroId,
    pub order: usize,
    pub priority: i32,
    pub weight: f64,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArbitratedParam {
    pub target_id: TargetParamId,
    pub value: f64,
    pub had_conflict: bool,
    pub contributors: Vec<MacroId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    SmoothStep,
    EaseInOutCubic,
}

impl InterpolationMode {
    pub fn shape(&self, ratio: f64) -> Result<f64, MacroCurveError> {
        let t = ensure_unit("插值比例", ratio)?;
        let out = match self {
            Self::Linear => t,
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroSnapshot {
    pub id: SnapshotId,
    pub label: String,
    pub positions: BTreeMap<MacroId, f64>,
}

impl MacroSnapshot {
    pub fn new(
        id: SnapshotId,
        label: &str,
        positions: BTreeMap<MacroId, f64>,
    ) -> Result<Self, MacroCurveError> {
        let cleaned = label.trim();
        if cleaned.is_empty() {
            return Err(MacroCurveError::InvalidIdentifier {
                kind: "快照名称",
                reason: "不能为空".to_string(),
            });
        }
        for value in positions.values() {
            ensure_unit("快照宏位置", *value)?;
        }
        Ok(Self {
            id,
            label: cleaned.to_string(),
            positions,
        })
    }
}

#[derive(Clone, Debug)]
pub struct MacroBank {
    knobs: BTreeMap<MacroId, MacroKnob>,
    insertion_order: Vec<MacroId>,
    snapshots: BTreeMap<SnapshotId, MacroSnapshot>,
    policy: ConflictArbitrationPolicy,
}

impl MacroBank {
    pub fn new(policy: ConflictArbitrationPolicy) -> Self {
        Self {
            knobs: BTreeMap::new(),
            insertion_order: Vec::new(),
            snapshots: BTreeMap::new(),
            policy,
        }
    }

    pub fn policy(&self) -> ConflictArbitrationPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: ConflictArbitrationPolicy) {
        self.policy = policy;
    }

    pub fn register_macro(&mut self, knob: MacroKnob) -> Result<(), MacroCurveError> {
        if self.knobs.contains_key(&knob.id) {
            return Err(MacroCurveError::MacroAlreadyExists {
                macro_id: knob.id.as_str().to_string(),
            });
        }
        self.insertion_order.push(knob.id.clone());
        self.knobs.insert(knob.id.clone(), knob);
        Ok(())
    }

    pub fn get_macro(&self, id: &MacroId) -> Result<&MacroKnob, MacroCurveError> {
        self.knobs
            .get(id)
            .ok_or_else(|| MacroCurveError::MacroNotFound {
                macro_id: id.as_str().to_string(),
            })
    }

    pub fn get_macro_mut(&mut self, id: &MacroId) -> Result<&mut MacroKnob, MacroCurveError> {
        self.knobs
            .get_mut(id)
            .ok_or_else(|| MacroCurveError::MacroNotFound {
                macro_id: id.as_str().to_string(),
            })
    }

    pub fn set_macro_position(&mut self, id: &MacroId, value: f64) -> Result<(), MacroCurveError> {
        self.get_macro_mut(id)?.set_position(value)
    }

    pub fn detect_conflicts(&self) -> BTreeMap<TargetParamId, Vec<MacroId>> {
        let mut sources_by_target: BTreeMap<TargetParamId, Vec<MacroId>> = BTreeMap::new();
        for macro_id in &self.insertion_order {
            if let Some(knob) = self.knobs.get(macro_id) {
                for (target_id, binding) in knob.bindings() {
                    if binding.enabled {
                        sources_by_target
                            .entry(target_id.clone())
                            .or_default()
                            .push(macro_id.clone());
                    }
                }
            }
        }
        sources_by_target.retain(|_, sources| sources.len() > 1);
        sources_by_target
    }

    pub fn evaluate_resolved(
        &self,
    ) -> Result<BTreeMap<TargetParamId, ArbitratedParam>, MacroCurveError> {
        let mut grouped: BTreeMap<TargetParamId, Vec<CandidateContribution>> = BTreeMap::new();
        for (order, macro_id) in self.insertion_order.iter().enumerate() {
            if let Some(knob) = self.knobs.get(macro_id) {
                for (target_id, binding) in knob.bindings() {
                    if !binding.enabled {
                        continue;
                    }
                    let value = binding.evaluate(knob.position())?;
                    grouped
                        .entry(target_id.clone())
                        .or_default()
                        .push(CandidateContribution {
                            macro_id: macro_id.clone(),
                            order,
                            priority: binding.priority,
                            weight: binding.weight,
                            value,
                        });
                }
            }
        }
        self.arbitrate_grouped(grouped)
    }

    fn evaluate_with_positions(
        &self,
        positions: &BTreeMap<MacroId, f64>,
    ) -> Result<BTreeMap<TargetParamId, ArbitratedParam>, MacroCurveError> {
        let mut grouped: BTreeMap<TargetParamId, Vec<CandidateContribution>> = BTreeMap::new();
        for (order, macro_id) in self.insertion_order.iter().enumerate() {
            if let Some(knob) = self.knobs.get(macro_id) {
                let pos = match positions.get(macro_id) {
                    Some(v) => ensure_unit("插值宏位置", *v)?,
                    None => knob.position(),
                };
                for (target_id, binding) in knob.bindings() {
                    if !binding.enabled {
                        continue;
                    }
                    let value = binding.evaluate(pos)?;
                    grouped
                        .entry(target_id.clone())
                        .or_default()
                        .push(CandidateContribution {
                            macro_id: macro_id.clone(),
                            order,
                            priority: binding.priority,
                            weight: binding.weight,
                            value,
                        });
                }
            }
        }
        self.arbitrate_grouped(grouped)
    }

    fn arbitrate_grouped(
        &self,
        grouped: BTreeMap<TargetParamId, Vec<CandidateContribution>>,
    ) -> Result<BTreeMap<TargetParamId, ArbitratedParam>, MacroCurveError> {
        let mut resolved = BTreeMap::new();
        for (target_id, items) in grouped {
            if items.is_empty() {
                continue;
            }
            let had_conflict = items.len() > 1;
            let contributors: Vec<MacroId> = items.iter().map(|c| c.macro_id.clone()).collect();
            let value = if !had_conflict {
                items[0].value
            } else {
                match self.policy {
                    ConflictArbitrationPolicy::LastWins => {
                        let mut best = &items[0];
                        for item in &items[1..] {
                            if item.order >= best.order {
                                best = item;
                            }
                        }
                        best.value
                    }
                    ConflictArbitrationPolicy::HighestPriority => {
                        let mut best = &items[0];
                        for item in &items[1..] {
                            if item.priority > best.priority
                                || (item.priority == best.priority && item.order >= best.order)
                            {
                                best = item;
                            }
                        }
                        best.value
                    }
                    ConflictArbitrationPolicy::WeightedAverage => {
                        let total_weight: f64 = items.iter().map(|c| c.weight).sum();
                        if total_weight <= EPSILON {
                            let sum: f64 = items.iter().map(|c| c.value).sum();
                            sum / items.len() as f64
                        } else {
                            let weighted_sum: f64 = items.iter().map(|c| c.value * c.weight).sum();
                            weighted_sum / total_weight
                        }
                    }
                    ConflictArbitrationPolicy::Additive => items.iter().map(|c| c.value).sum(),
                    ConflictArbitrationPolicy::Multiply => {
                        items.iter().fold(1.0, |acc, c| acc * c.value)
                    }
                    ConflictArbitrationPolicy::MaxValue => items
                        .iter()
                        .map(|c| c.value)
                        .fold(f64::NEG_INFINITY, f64::max),
                    ConflictArbitrationPolicy::MinValue => {
                        items.iter().map(|c| c.value).fold(f64::INFINITY, f64::min)
                    }
                    ConflictArbitrationPolicy::RejectConflict => {
                        return Err(MacroCurveError::ConflictDetected {
                            target_id: target_id.as_str().to_string(),
                            sources: contributors
                                .iter()
                                .map(|id| id.as_str().to_string())
                                .collect(),
                        });
                    }
                }
            };
            resolved.insert(
                target_id.clone(),
                ArbitratedParam {
                    target_id,
                    value,
                    had_conflict,
                    contributors,
                },
            );
        }
        Ok(resolved)
    }

    pub fn capture_snapshot(
        &mut self,
        id: SnapshotId,
        label: &str,
    ) -> Result<MacroSnapshot, MacroCurveError> {
        if self.snapshots.contains_key(&id) {
            return Err(MacroCurveError::SnapshotAlreadyExists {
                snapshot_id: id.as_str().to_string(),
            });
        }
        let mut positions = BTreeMap::new();
        for (macro_id, knob) in &self.knobs {
            positions.insert(macro_id.clone(), knob.position());
        }
        let snap = MacroSnapshot::new(id.clone(), label, positions)?;
        self.snapshots.insert(id, snap.clone());
        Ok(snap)
    }

    pub fn register_snapshot(&mut self, snapshot: MacroSnapshot) -> Result<(), MacroCurveError> {
        if self.snapshots.contains_key(&snapshot.id) {
            return Err(MacroCurveError::SnapshotAlreadyExists {
                snapshot_id: snapshot.id.as_str().to_string(),
            });
        }
        self.snapshots.insert(snapshot.id.clone(), snapshot);
        Ok(())
    }

    pub fn get_snapshot(&self, id: &SnapshotId) -> Result<&MacroSnapshot, MacroCurveError> {
        self.snapshots
            .get(id)
            .ok_or_else(|| MacroCurveError::SnapshotNotFound {
                snapshot_id: id.as_str().to_string(),
            })
    }

    pub fn recall_snapshot(&mut self, id: &SnapshotId) -> Result<(), MacroCurveError> {
        let snap = self.get_snapshot(id)?.clone();
        for (macro_id, pos) in snap.positions {
            if let Some(knob) = self.knobs.get_mut(&macro_id) {
                knob.set_position(pos)?;
            }
        }
        Ok(())
    }

    pub fn interpolate_snapshots(
        &self,
        from_id: &SnapshotId,
        to_id: &SnapshotId,
        ratio: f64,
        mode: InterpolationMode,
    ) -> Result<BTreeMap<MacroId, f64>, MacroCurveError> {
        let from = self.get_snapshot(from_id)?;
        let to = self.get_snapshot(to_id)?;
        let shaped = mode.shape(ratio)?;
        let mut all_ids: BTreeSet<MacroId> = BTreeSet::new();
        for key in from.positions.keys() {
            all_ids.insert(key.clone());
        }
        for key in to.positions.keys() {
            all_ids.insert(key.clone());
        }
        let mut out = BTreeMap::new();
        for id in all_ids {
            let a = from
                .positions
                .get(&id)
                .copied()
                .or_else(|| self.knobs.get(&id).map(MacroKnob::position))
                .unwrap_or(0.0);
            let b = to
                .positions
                .get(&id)
                .copied()
                .or_else(|| self.knobs.get(&id).map(MacroKnob::position))
                .unwrap_or(a);
            out.insert(id, (a + (b - a) * shaped).clamp(0.0, 1.0));
        }
        Ok(out)
    }

    pub fn evaluate_interpolated_snapshots(
        &self,
        from_id: &SnapshotId,
        to_id: &SnapshotId,
        ratio: f64,
        mode: InterpolationMode,
    ) -> Result<BTreeMap<TargetParamId, ArbitratedParam>, MacroCurveError> {
        let positions = self.interpolate_snapshots(from_id, to_id, ratio, mode)?;
        self.evaluate_with_positions(&positions)
    }
}

#[cfg(test)]
mod tests;
