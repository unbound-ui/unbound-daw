use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_DEADZONE_EXCLUSIVE: f64 = 0.5;
const MIN_QUANTIZE_STEPS: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroId(pub u32);

impl MacroId {
    pub fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for MacroId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "宏#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MappingSlotId(pub u32);

impl MappingSlotId {
    pub fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for MappingSlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "槽#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParameterTargetId {
    pub track_id: u32,
    pub plugin_slot: u16,
    pub param_id: u32,
}

impl ParameterTargetId {
    pub fn new(track_id: u32, plugin_slot: u16, param_id: u32) -> Self {
        Self {
            track_id,
            plugin_slot,
            param_id,
        }
    }
}

impl fmt::Display for ParameterTargetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "轨{}:插槽{}:参数{}",
            self.track_id, self.plugin_slot, self.param_id
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetEndpoint {
    Parameter(ParameterTargetId),
    Macro(MacroId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroPolarity {
    Unipolar,
    Bipolar,
}

impl MacroPolarity {
    pub fn bounds(self) -> (f64, f64) {
        match self {
            Self::Unipolar => (0.0, 1.0),
            Self::Bipolar => (-1.0, 1.0),
        }
    }

    pub fn clamp(self, value: f64) -> f64 {
        let (min_v, max_v) = self.bounds();
        value.clamp(min_v, max_v)
    }

    pub fn to_unit_normalized(self, value: f64) -> f64 {
        let clamped = self.clamp(value);
        match self {
            Self::Unipolar => clamped,
            Self::Bipolar => ((clamped + 1.0) * 0.5).clamp(0.0, 1.0),
        }
    }

    pub fn from_unit_normalized(self, normalized: f64) -> f64 {
        let unit = normalized.clamp(0.0, 1.0);
        match self {
            Self::Unipolar => unit,
            Self::Bipolar => (unit * 2.0 - 1.0).clamp(-1.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSpec {
    pub id: MacroId,
    pub name: String,
    pub polarity: MacroPolarity,
    pub default_value: f64,
    pub value: f64,
    pub enabled: bool,
    pub last_updated_seq: u64,
}

impl MacroKnobSpec {
    pub fn new(
        id: MacroId,
        name: impl Into<String>,
        polarity: MacroPolarity,
        default_value: f64,
    ) -> Result<Self, MacroMatrixError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(MacroMatrixError::EmptyMacroName { macro_id: id });
        }
        if !default_value.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue { field: "默认值" });
        }
        let (min_v, max_v) = polarity.bounds();
        if default_value < min_v || default_value > max_v {
            return Err(MacroMatrixError::ValueOutOfPolarityRange {
                macro_id: id,
                value: default_value,
                min: min_v,
                max: max_v,
            });
        }
        Ok(Self {
            id,
            name,
            polarity,
            default_value,
            value: default_value,
            enabled: true,
            last_updated_seq: 0,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Power { exponent: f64 },
    Logarithmic { steepness: f64 },
    Stepped { steps: u16 },
}

impl MappingCurve {
    pub fn validate(self) -> Result<(), MacroMatrixError> {
        match self {
            Self::Linear => Ok(()),
            Self::Power { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(MacroMatrixError::InvalidCurveParameter {
                        detail: "幂曲线指数必须为大于零的有限实数",
                    });
                }
                Ok(())
            }
            Self::Logarithmic { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 {
                    return Err(MacroMatrixError::InvalidCurveParameter {
                        detail: "对数曲线陡度必须为大于零的有限实数",
                    });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if steps < MIN_QUANTIZE_STEPS {
                    return Err(MacroMatrixError::InvalidCurveParameter {
                        detail: "阶梯曲线步数至少为二",
                    });
                }
                Ok(())
            }
        }
    }

    pub fn apply(self, unit_input: f64) -> f64 {
        let x = unit_input.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::Power { exponent } => x.powf(exponent).clamp(0.0, 1.0),
            Self::Logarithmic { steepness } => {
                let denom = (1.0 + steepness).ln();
                if denom <= 0.0 || !denom.is_finite() {
                    x
                } else {
                    ((1.0 + steepness * x).ln() / denom).clamp(0.0, 1.0)
                }
            }
            Self::Stepped { steps } => {
                if steps < MIN_QUANTIZE_STEPS {
                    x
                } else {
                    let levels = f64::from(steps - 1);
                    ((x * levels).floor() / levels).clamp(0.0, 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappingSlotSpec {
    pub id: MappingSlotId,
    pub source_macro: MacroId,
    pub target: TargetEndpoint,
    pub min_value: f64,
    pub max_value: f64,
    pub invert: bool,
    pub curve: MappingCurve,
    pub deadzone: f64,
    pub quantize_steps: Option<u16>,
    pub weight: f64,
    pub priority: i32,
    pub enabled: bool,
    pub last_touched_seq: u64,
}

impl MappingSlotSpec {
    pub fn validate(&self) -> Result<(), MacroMatrixError> {
        if !self.min_value.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue {
                field: "映射下界"
            });
        }
        if !self.max_value.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue {
                field: "映射上界"
            });
        }
        if self.min_value > self.max_value {
            return Err(MacroMatrixError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        self.curve.validate()?;
        if !self.deadzone.is_finite()
            || self.deadzone < 0.0
            || self.deadzone >= MAX_DEADZONE_EXCLUSIVE
        {
            return Err(MacroMatrixError::InvalidDeadzone {
                deadzone: self.deadzone,
            });
        }
        if let Some(steps) = self.quantize_steps
            && steps < MIN_QUANTIZE_STEPS
        {
            return Err(MacroMatrixError::InvalidQuantizeSteps { steps });
        }
        if !self.weight.is_finite() || self.weight < 0.0 {
            return Err(MacroMatrixError::InvalidWeight {
                weight: self.weight,
            });
        }
        Ok(())
    }

    pub fn evaluate_value(&self, macro_polarity: MacroPolarity, macro_value: f64) -> f64 {
        let unit = apply_deadzone_to_unit(macro_polarity, macro_value, self.deadzone);
        let mut shaped = self.curve.apply(unit);
        if self.invert {
            shaped = (1.0 - shaped).clamp(0.0, 1.0);
        }
        if let Some(steps) = self.quantize_steps
            && steps >= MIN_QUANTIZE_STEPS
        {
            let levels = f64::from(steps - 1);
            shaped = ((shaped * levels).round() / levels).clamp(0.0, 1.0);
        }
        self.min_value + (self.max_value - self.min_value) * shaped
    }
}

fn apply_deadzone_to_unit(polarity: MacroPolarity, value: f64, deadzone: f64) -> f64 {
    let clamped = polarity.clamp(value);
    let dz = if deadzone.is_finite() && deadzone > 0.0 && deadzone < MAX_DEADZONE_EXCLUSIVE {
        deadzone
    } else {
        0.0
    };
    match polarity {
        MacroPolarity::Unipolar => {
            if dz == 0.0 {
                clamped
            } else if clamped <= dz {
                0.0
            } else {
                ((clamped - dz) / (1.0 - dz)).clamp(0.0, 1.0)
            }
        }
        MacroPolarity::Bipolar => {
            let signed = if dz == 0.0 {
                clamped
            } else if clamped.abs() <= dz {
                0.0
            } else {
                let mag = ((clamped.abs() - dz) / (1.0 - dz)).clamp(0.0, 1.0);
                clamped.signum() * mag
            };
            ((signed + 1.0) * 0.5).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetBlendPolicy {
    AdditiveClamp,
    Average,
    MaxPriority,
    LastWriteWins,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterTargetSpec {
    pub id: ParameterTargetId,
    pub base_value: f64,
    pub min_bound: f64,
    pub max_bound: f64,
    pub blend_policy: TargetBlendPolicy,
}

impl ParameterTargetSpec {
    pub fn new(
        id: ParameterTargetId,
        base_value: f64,
        min_bound: f64,
        max_bound: f64,
        blend_policy: TargetBlendPolicy,
    ) -> Result<Self, MacroMatrixError> {
        if !base_value.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue {
                field: "目标基准值",
            });
        }
        if !min_bound.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue {
                field: "目标下界"
            });
        }
        if !max_bound.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue {
                field: "目标上界"
            });
        }
        if min_bound > max_bound {
            return Err(MacroMatrixError::InvalidRange {
                min: min_bound,
                max: max_bound,
            });
        }
        Ok(Self {
            id,
            base_value: base_value.clamp(min_bound, max_bound),
            min_bound,
            max_bound,
            blend_policy,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroMatrixError {
    EmptyMacroName {
        macro_id: MacroId,
    },
    NonFiniteValue {
        field: &'static str,
    },
    ValueOutOfPolarityRange {
        macro_id: MacroId,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRange {
        min: f64,
        max: f64,
    },
    InvalidCurveParameter {
        detail: &'static str,
    },
    InvalidDeadzone {
        deadzone: f64,
    },
    InvalidQuantizeSteps {
        steps: u16,
    },
    InvalidWeight {
        weight: f64,
    },
    DuplicateMacro {
        macro_id: MacroId,
    },
    MacroNotFound {
        macro_id: MacroId,
    },
    DuplicateSlot {
        slot_id: MappingSlotId,
    },
    SlotNotFound {
        slot_id: MappingSlotId,
    },
    ParameterTargetNotFound {
        target: ParameterTargetId,
    },
    DuplicateParameterTarget {
        target: ParameterTargetId,
    },
    MacroCycleDetected {
        cycle: Vec<MacroId>,
    },
    InvalidTolerance {
        tolerance: f64,
    },
}

impl fmt::Display for MacroMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMacroName { macro_id } => {
                write!(f, "宏控制器名称不能为空（{}）", macro_id)
            }
            Self::NonFiniteValue { field } => {
                write!(f, "数值必须为有限实数（字段：{}）", field)
            }
            Self::ValueOutOfPolarityRange {
                macro_id,
                value,
                min,
                max,
            } => write!(
                f,
                "宏控制器取值超出极性范围（{}，当前值：{}，允许区间：[{}, {}]）",
                macro_id, value, min, max
            ),
            Self::InvalidRange { min, max } => {
                write!(f, "范围区间无效（下界 {} 大于上界 {}）", min, max)
            }
            Self::InvalidCurveParameter { detail } => {
                write!(f, "映射曲线参数无效：{}", detail)
            }
            Self::InvalidDeadzone { deadzone } => write!(
                f,
                "死区阈值无效（当前值：{}，需满足大于等于零且小于零点五）",
                deadzone
            ),
            Self::InvalidQuantizeSteps { steps } => {
                write!(f, "量化步数无效（当前值：{}，至少需为二）", steps)
            }
            Self::InvalidWeight { weight } => {
                write!(f, "映射权重无效（当前值：{}，必须为非负有限实数）", weight)
            }
            Self::DuplicateMacro { macro_id } => {
                write!(f, "宏控制器编号重复（{}）", macro_id)
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "未找到指定宏控制器（{}）", macro_id)
            }
            Self::DuplicateSlot { slot_id } => {
                write!(f, "映射槽编号重复（{}）", slot_id)
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到指定映射槽（{}）", slot_id)
            }
            Self::ParameterTargetNotFound { target } => {
                write!(f, "未找到指定参数目标（{}）", target)
            }
            Self::DuplicateParameterTarget { target } => {
                write!(f, "参数目标重复注册（{}）", target)
            }
            Self::MacroCycleDetected { cycle } => {
                let chain = cycle
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<String>>()
                    .join(" -> ");
                write!(f, "检测到宏链式嵌套循环依赖：{}", chain)
            }
            Self::InvalidTolerance { tolerance } => write!(
                f,
                "差异比较容差无效（当前值：{}，必须为非负有限实数）",
                tolerance
            ),
        }
    }
}

impl std::error::Error for MacroMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTargetValue {
    pub value: f64,
    pub winning_slot: Option<MappingSlotId>,
    pub active_contributors: usize,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixEvaluationSnapshot {
    pub revision: u64,
    pub macro_effective_values: BTreeMap<MacroId, f64>,
    pub target_values: BTreeMap<ParameterTargetId, ResolvedTargetValue>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueDelta {
    pub before: f64,
    pub after: f64,
    pub delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub from_revision: u64,
    pub to_revision: u64,
    pub macro_deltas: BTreeMap<MacroId, ValueDelta>,
    pub target_deltas: BTreeMap<ParameterTargetId, ValueDelta>,
    pub added_targets: BTreeSet<ParameterTargetId>,
    pub removed_targets: BTreeSet<ParameterTargetId>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.macro_deltas.is_empty()
            && self.target_deltas.is_empty()
            && self.added_targets.is_empty()
            && self.removed_targets.is_empty()
    }

    pub fn changed_count(&self) -> usize {
        self.macro_deltas.len()
            + self.target_deltas.len()
            + self.added_targets.len()
            + self.removed_targets.len()
    }

    pub fn export_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "快照差异（版本 {} -> {}，变更总数：{}）",
            self.from_revision,
            self.to_revision,
            self.changed_count()
        ));
        for (macro_id, delta) in &self.macro_deltas {
            lines.push(format!(
                "宏变更 {}：{:.4} -> {:.4}（差值 {:+.4}）",
                macro_id, delta.before, delta.after, delta.delta
            ));
        }
        for (target_id, delta) in &self.target_deltas {
            lines.push(format!(
                "目标变更 {}：{:.4} -> {:.4}（差值 {:+.4}）",
                target_id, delta.before, delta.after, delta.delta
            ));
        }
        for target_id in &self.added_targets {
            lines.push(format!("新增目标 {}", target_id));
        }
        for target_id in &self.removed_targets {
            lines.push(format!("移除目标 {}", target_id));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Default)]
pub struct MacroKnobMatrixSpec {
    macros: BTreeMap<MacroId, MacroKnobSpec>,
    targets: BTreeMap<ParameterTargetId, ParameterTargetSpec>,
    slots: BTreeMap<MappingSlotId, MappingSlotSpec>,
    revision: u64,
    sequence_clock: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DfsMark {
    Visiting,
    Visited,
}

impl MacroKnobMatrixSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn macro_spec(&self, id: MacroId) -> Option<&MacroKnobSpec> {
        self.macros.get(&id)
    }

    pub fn target_spec(&self, id: ParameterTargetId) -> Option<&ParameterTargetSpec> {
        self.targets.get(&id)
    }

    pub fn slot_spec(&self, id: MappingSlotId) -> Option<&MappingSlotSpec> {
        self.slots.get(&id)
    }

    pub fn register_macro(&mut self, mut spec: MacroKnobSpec) -> Result<(), MacroMatrixError> {
        if self.macros.contains_key(&spec.id) {
            return Err(MacroMatrixError::DuplicateMacro { macro_id: spec.id });
        }
        if spec.name.trim().is_empty() {
            return Err(MacroMatrixError::EmptyMacroName { macro_id: spec.id });
        }
        let (min_v, max_v) = spec.polarity.bounds();
        if !spec.value.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue { field: "当前值" });
        }
        if spec.value < min_v || spec.value > max_v {
            return Err(MacroMatrixError::ValueOutOfPolarityRange {
                macro_id: spec.id,
                value: spec.value,
                min: min_v,
                max: max_v,
            });
        }
        self.sequence_clock = self.sequence_clock.saturating_add(1);
        spec.last_updated_seq = self.sequence_clock;
        self.macros.insert(spec.id, spec);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_macro(&mut self, id: MacroId) -> Result<MacroKnobSpec, MacroMatrixError> {
        let removed = self
            .macros
            .remove(&id)
            .ok_or(MacroMatrixError::MacroNotFound { macro_id: id })?;
        let orphan_slots: Vec<MappingSlotId> = self
            .slots
            .iter()
            .filter_map(|(slot_id, slot)| {
                if slot.source_macro == id || slot.target == TargetEndpoint::Macro(id) {
                    Some(*slot_id)
                } else {
                    None
                }
            })
            .collect();
        for slot_id in orphan_slots {
            self.slots.remove(&slot_id);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_macro_value(&mut self, id: MacroId, value: f64) -> Result<(), MacroMatrixError> {
        if !value.is_finite() {
            return Err(MacroMatrixError::NonFiniteValue { field: "当前值" });
        }
        let polarity = self
            .macros
            .get(&id)
            .map(|item| item.polarity)
            .ok_or(MacroMatrixError::MacroNotFound { macro_id: id })?;
        let (min_v, max_v) = polarity.bounds();
        if value < min_v || value > max_v {
            return Err(MacroMatrixError::ValueOutOfPolarityRange {
                macro_id: id,
                value,
                min: min_v,
                max: max_v,
            });
        }
        self.sequence_clock = self.sequence_clock.saturating_add(1);
        let seq = self.sequence_clock;
        if let Some(macro_item) = self.macros.get_mut(&id) {
            macro_item.value = value;
            macro_item.last_updated_seq = seq;
        }
        for slot in self.slots.values_mut() {
            if slot.source_macro == id && slot.enabled {
                slot.last_touched_seq = seq;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_macro_enabled(
        &mut self,
        id: MacroId,
        enabled: bool,
    ) -> Result<(), MacroMatrixError> {
        let macro_item = self
            .macros
            .get_mut(&id)
            .ok_or(MacroMatrixError::MacroNotFound { macro_id: id })?;
        macro_item.enabled = enabled;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn reset_macro_to_default(&mut self, id: MacroId) -> Result<(), MacroMatrixError> {
        let default_value = self
            .macros
            .get(&id)
            .map(|item| item.default_value)
            .ok_or(MacroMatrixError::MacroNotFound { macro_id: id })?;
        self.set_macro_value(id, default_value)
    }

    pub fn register_target(&mut self, spec: ParameterTargetSpec) -> Result<(), MacroMatrixError> {
        if self.targets.contains_key(&spec.id) {
            return Err(MacroMatrixError::DuplicateParameterTarget { target: spec.id });
        }
        self.targets.insert(spec.id, spec);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_target(
        &mut self,
        id: ParameterTargetId,
    ) -> Result<ParameterTargetSpec, MacroMatrixError> {
        let removed = self
            .targets
            .remove(&id)
            .ok_or(MacroMatrixError::ParameterTargetNotFound { target: id })?;
        let orphan_slots: Vec<MappingSlotId> = self
            .slots
            .iter()
            .filter_map(|(slot_id, slot)| {
                if slot.target == TargetEndpoint::Parameter(id) {
                    Some(*slot_id)
                } else {
                    None
                }
            })
            .collect();
        for slot_id in orphan_slots {
            self.slots.remove(&slot_id);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_target_blend_policy(
        &mut self,
        id: ParameterTargetId,
        policy: TargetBlendPolicy,
    ) -> Result<(), MacroMatrixError> {
        let target = self
            .targets
            .get_mut(&id)
            .ok_or(MacroMatrixError::ParameterTargetNotFound { target: id })?;
        target.blend_policy = policy;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_mapping_slot(&mut self, mut slot: MappingSlotSpec) -> Result<(), MacroMatrixError> {
        slot.validate()?;
        if self.slots.contains_key(&slot.id) {
            return Err(MacroMatrixError::DuplicateSlot { slot_id: slot.id });
        }
        if !self.macros.contains_key(&slot.source_macro) {
            return Err(MacroMatrixError::MacroNotFound {
                macro_id: slot.source_macro,
            });
        }
        match slot.target {
            TargetEndpoint::Parameter(target_id) => {
                if !self.targets.contains_key(&target_id) {
                    return Err(MacroMatrixError::ParameterTargetNotFound { target: target_id });
                }
            }
            TargetEndpoint::Macro(dest_macro) => {
                if !self.macros.contains_key(&dest_macro) {
                    return Err(MacroMatrixError::MacroNotFound {
                        macro_id: dest_macro,
                    });
                }
                if slot.enabled
                    && let Some(cycle) =
                        self.find_cycle_with_candidate_edge(slot.source_macro, dest_macro)
                {
                    return Err(MacroMatrixError::MacroCycleDetected { cycle });
                }
            }
        }
        self.sequence_clock = self.sequence_clock.saturating_add(1);
        slot.last_touched_seq = self.sequence_clock;
        self.slots.insert(slot.id, slot);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_mapping_slot(
        &mut self,
        id: MappingSlotId,
    ) -> Result<MappingSlotSpec, MacroMatrixError> {
        let removed = self
            .slots
            .remove(&id)
            .ok_or(MacroMatrixError::SlotNotFound { slot_id: id })?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_slot_enabled(
        &mut self,
        id: MappingSlotId,
        enabled: bool,
    ) -> Result<(), MacroMatrixError> {
        let (source_macro, target, was_enabled) = match self.slots.get(&id) {
            Some(slot) => (slot.source_macro, slot.target, slot.enabled),
            None => return Err(MacroMatrixError::SlotNotFound { slot_id: id }),
        };
        if enabled
            && !was_enabled
            && let TargetEndpoint::Macro(dest_macro) = target
            && let Some(cycle) = self.find_cycle_with_candidate_edge(source_macro, dest_macro)
        {
            return Err(MacroMatrixError::MacroCycleDetected { cycle });
        }
        self.sequence_clock = self.sequence_clock.saturating_add(1);
        let seq = self.sequence_clock;
        if let Some(slot) = self.slots.get_mut(&id) {
            slot.enabled = enabled;
            if enabled {
                slot.last_touched_seq = seq;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn detect_macro_cycle(&self) -> Option<Vec<MacroId>> {
        let adjacency = self.build_macro_adjacency(None);
        find_cycle_in_adjacency(&self.macros, &adjacency)
    }

    pub fn topological_macro_order(&self) -> Result<Vec<MacroId>, MacroMatrixError> {
        if let Some(cycle) = self.detect_macro_cycle() {
            return Err(MacroMatrixError::MacroCycleDetected { cycle });
        }
        let adjacency = self.build_macro_adjacency(None);
        let mut indegree: BTreeMap<MacroId, usize> =
            self.macros.keys().map(|id| (*id, 0)).collect();
        for targets in adjacency.values() {
            for dest in targets {
                if let Some(deg) = indegree.get_mut(dest) {
                    *deg = deg.saturating_add(1);
                }
            }
        }
        let mut ready: BTreeSet<MacroId> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(*id) } else { None })
            .collect();
        let mut order = Vec::with_capacity(self.macros.len());
        while let Some(current) = ready.pop_first() {
            order.push(current);
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(*next);
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    pub fn evaluate_snapshot(&self) -> Result<MatrixEvaluationSnapshot, MacroMatrixError> {
        let order = self.topological_macro_order()?;
        let mut effective_macros: BTreeMap<MacroId, f64> = self
            .macros
            .iter()
            .map(|(id, spec)| (*id, spec.polarity.clamp(spec.value)))
            .collect();

        for macro_id in &order {
            let Some(dest_spec) = self.macros.get(macro_id) else {
                continue;
            };
            let mut modulation_sum = 0.0;
            let mut has_incoming = false;
            for slot in self.slots.values() {
                if !slot.enabled || slot.target != TargetEndpoint::Macro(*macro_id) {
                    continue;
                }
                let Some(src_spec) = self.macros.get(&slot.source_macro) else {
                    continue;
                };
                if !src_spec.enabled {
                    continue;
                }
                let src_val = match effective_macros.get(&slot.source_macro).copied() {
                    Some(val) => val,
                    None => src_spec.value,
                };
                modulation_sum += slot.evaluate_value(src_spec.polarity, src_val) * slot.weight;
                has_incoming = true;
            }
            if has_incoming {
                let combined = dest_spec.polarity.clamp(dest_spec.value + modulation_sum);
                effective_macros.insert(*macro_id, combined);
            }
        }

        let mut target_values = BTreeMap::new();
        for (target_id, target_spec) in &self.targets {
            let mut contributions: Vec<(&MappingSlotSpec, f64)> = Vec::new();
            for slot in self.slots.values() {
                if !slot.enabled || slot.target != TargetEndpoint::Parameter(*target_id) {
                    continue;
                }
                let Some(src_spec) = self.macros.get(&slot.source_macro) else {
                    continue;
                };
                if !src_spec.enabled {
                    continue;
                }
                let src_val = match effective_macros.get(&slot.source_macro).copied() {
                    Some(val) => val,
                    None => src_spec.value,
                };
                let mapped = slot.evaluate_value(src_spec.polarity, src_val);
                contributions.push((slot, mapped));
            }
            let resolved = resolve_target_contributions(target_spec, &contributions);
            target_values.insert(*target_id, resolved);
        }

        Ok(MatrixEvaluationSnapshot {
            revision: self.revision,
            macro_effective_values: effective_macros,
            target_values,
        })
    }

    pub fn diff_snapshots(
        before: &MatrixEvaluationSnapshot,
        after: &MatrixEvaluationSnapshot,
        tolerance: f64,
    ) -> Result<SnapshotDiff, MacroMatrixError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(MacroMatrixError::InvalidTolerance { tolerance });
        }
        let mut macro_deltas = BTreeMap::new();
        for (macro_id, after_val) in &after.macro_effective_values {
            if let Some(before_val) = before.macro_effective_values.get(macro_id) {
                let delta = after_val - before_val;
                if delta.abs() > tolerance {
                    macro_deltas.insert(
                        *macro_id,
                        ValueDelta {
                            before: *before_val,
                            after: *after_val,
                            delta,
                        },
                    );
                }
            }
        }

        let mut target_deltas = BTreeMap::new();
        let mut added_targets = BTreeSet::new();
        let mut removed_targets = BTreeSet::new();

        for (target_id, after_resolved) in &after.target_values {
            match before.target_values.get(target_id) {
                Some(before_resolved) => {
                    let delta = after_resolved.value - before_resolved.value;
                    if delta.abs() > tolerance {
                        target_deltas.insert(
                            *target_id,
                            ValueDelta {
                                before: before_resolved.value,
                                after: after_resolved.value,
                                delta,
                            },
                        );
                    }
                }
                None => {
                    added_targets.insert(*target_id);
                }
            }
        }

        for target_id in before.target_values.keys() {
            if !after.target_values.contains_key(target_id) {
                removed_targets.insert(*target_id);
            }
        }

        Ok(SnapshotDiff {
            from_revision: before.revision,
            to_revision: after.revision,
            macro_deltas,
            target_deltas,
            added_targets,
            removed_targets,
        })
    }

    fn build_macro_adjacency(
        &self,
        extra_edge: Option<(MacroId, MacroId)>,
    ) -> BTreeMap<MacroId, BTreeSet<MacroId>> {
        let mut adjacency: BTreeMap<MacroId, BTreeSet<MacroId>> = BTreeMap::new();
        for slot in self.slots.values() {
            if slot.enabled
                && let TargetEndpoint::Macro(dest_macro) = slot.target
            {
                adjacency
                    .entry(slot.source_macro)
                    .or_default()
                    .insert(dest_macro);
            }
        }
        if let Some((src, dst)) = extra_edge {
            adjacency.entry(src).or_default().insert(dst);
        }
        adjacency
    }

    fn find_cycle_with_candidate_edge(&self, src: MacroId, dst: MacroId) -> Option<Vec<MacroId>> {
        if src == dst {
            return Some(vec![src, dst]);
        }
        let adjacency = self.build_macro_adjacency(Some((src, dst)));
        find_cycle_in_adjacency(&self.macros, &adjacency)
    }
}

fn find_cycle_in_adjacency(
    macros: &BTreeMap<MacroId, MacroKnobSpec>,
    adjacency: &BTreeMap<MacroId, BTreeSet<MacroId>>,
) -> Option<Vec<MacroId>> {
    let mut marks: BTreeMap<MacroId, DfsMark> = BTreeMap::new();
    let mut stack: Vec<MacroId> = Vec::new();
    for macro_id in macros.keys() {
        if marks.contains_key(macro_id) {
            continue;
        }
        if let Some(cycle) = dfs_cycle(*macro_id, adjacency, &mut marks, &mut stack) {
            return Some(cycle);
        }
    }
    None
}

fn dfs_cycle(
    node: MacroId,
    adjacency: &BTreeMap<MacroId, BTreeSet<MacroId>>,
    marks: &mut BTreeMap<MacroId, DfsMark>,
    stack: &mut Vec<MacroId>,
) -> Option<Vec<MacroId>> {
    marks.insert(node, DfsMark::Visiting);
    stack.push(node);
    if let Some(neighbors) = adjacency.get(&node) {
        for next in neighbors {
            match marks.get(next).copied() {
                Some(DfsMark::Visiting) => {
                    if let Some(pos) = stack.iter().position(|item| item == next) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(*next);
                        return Some(cycle);
                    }
                }
                Some(DfsMark::Visited) => {}
                None => {
                    if let Some(cycle) = dfs_cycle(*next, adjacency, marks, stack) {
                        return Some(cycle);
                    }
                }
            }
        }
    }
    stack.pop();
    marks.insert(node, DfsMark::Visited);
    None
}

fn resolve_target_contributions(
    target: &ParameterTargetSpec,
    contributions: &[(&MappingSlotSpec, f64)],
) -> ResolvedTargetValue {
    if contributions.is_empty() {
        return ResolvedTargetValue {
            value: target.base_value.clamp(target.min_bound, target.max_bound),
            winning_slot: None,
            active_contributors: 0,
            clamped: false,
        };
    }

    let (raw_value, winning_slot) = match target.blend_policy {
        TargetBlendPolicy::AdditiveClamp => {
            let mut sum = target.base_value;
            for (slot, mapped) in contributions {
                sum += mapped * slot.weight;
            }
            (sum, None)
        }
        TargetBlendPolicy::Average => {
            let mut weighted_sum = 0.0;
            let mut total_weight = 0.0;
            let mut plain_sum = 0.0;
            for (slot, mapped) in contributions {
                weighted_sum += mapped * slot.weight;
                total_weight += slot.weight;
                plain_sum += *mapped;
            }
            let avg = if total_weight > 0.0 {
                weighted_sum / total_weight
            } else {
                plain_sum / (contributions.len() as f64)
            };
            (avg, None)
        }
        TargetBlendPolicy::MaxPriority => {
            let mut best: Option<(&MappingSlotSpec, f64)> = None;
            for (slot, mapped) in contributions {
                let is_better = match best {
                    None => true,
                    Some((prev_slot, _)) => {
                        (slot.priority, slot.last_touched_seq, slot.id)
                            > (prev_slot.priority, prev_slot.last_touched_seq, prev_slot.id)
                    }
                };
                if is_better {
                    best = Some((slot, *mapped));
                }
            }
            match best {
                Some((slot, mapped)) => (mapped, Some(slot.id)),
                None => (target.base_value, None),
            }
        }
        TargetBlendPolicy::LastWriteWins => {
            let mut best: Option<(&MappingSlotSpec, f64)> = None;
            for (slot, mapped) in contributions {
                let is_better = match best {
                    None => true,
                    Some((prev_slot, _)) => {
                        (slot.last_touched_seq, slot.priority, slot.id)
                            > (prev_slot.last_touched_seq, prev_slot.priority, prev_slot.id)
                    }
                };
                if is_better {
                    best = Some((slot, *mapped));
                }
            }
            match best {
                Some((slot, mapped)) => (mapped, Some(slot.id)),
                None => (target.base_value, None),
            }
        }
    };

    let clamped_value = raw_value.clamp(target.min_bound, target.max_bound);
    let clamped = (raw_value - clamped_value).abs() > f64::EPSILON;
    ResolvedTargetValue {
        value: clamped_value,
        winning_slot,
        active_contributors: contributions.len(),
        clamped,
    }
}
