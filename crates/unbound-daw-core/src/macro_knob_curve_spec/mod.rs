use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MAX_MACRO_SLOTS_PER_TRACK: usize = 8;
pub const MAX_TARGETS_PER_MACRO: usize = 16;
pub const MIN_NORM_VALUE: f64 = 0.0;
pub const MAX_NORM_VALUE: f64 = 1.0;
pub const DEFAULT_EXP_TENSION: f64 = 0.0;
pub const MIN_EXP_TENSION: f64 = -1.0;
pub const MAX_EXP_TENSION: f64 = 1.0;
pub const MIN_STEPPED_LEVELS: u16 = 2;
pub const MAX_STEPPED_LEVELS: u16 = 128;
pub const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
pub const DEFAULT_BOUNDARY_EPS: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MacroCurveShape {
    Linear,
    Logarithmic,
    Exponential { tension: f64 },
    SCurve,
    Bipolar,
    Stepped { levels: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicalScaleKind {
    Linear,
    Logarithmic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArbitrationSourceKind {
    StaticBase,
    MacroKnob,
    AutomationLane,
    ManualOverride,
}

impl ArbitrationSourceKind {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::StaticBase => 0,
            Self::MacroKnob => 1,
            Self::AutomationLane => 2,
            Self::ManualOverride => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictResolution {
    KeepLatest,
    RemoveOld,
    ConvertToRelativeOffset,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MacroCurveSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    NormOutOfRange {
        field: &'static str,
        value: f64,
    },
    InvalidTension {
        tension: f64,
    },
    InvalidSteppedLevels {
        levels: u16,
    },
    InvalidSlotIndex {
        index: u8,
    },
    TooManyTargets {
        slot_index: u8,
        count: usize,
        max: usize,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidPhysicalRange {
        min: f64,
        max: f64,
    },
    InvalidLogPhysicalRange {
        min: f64,
        max: f64,
    },
    InvalidTargetDomain {
        min: f64,
        max: f64,
    },
    CycleDetected {
        from_node: String,
        to_node: String,
    },
    DuplicateBindingId {
        binding_id: String,
    },
    DuplicateSlotIndex {
        index: u8,
    },
}

impl fmt::Display for MacroCurveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值")
            }
            Self::NormOutOfRange { field, value } => {
                write!(f, "字段 {field} 归一化数值 {value} 超出 [0.0, 1.0] 范围")
            }
            Self::InvalidTension { tension } => {
                write!(f, "指数曲线张力系数 {tension} 超出 [-1.0, 1.0] 范围")
            }
            Self::InvalidSteppedLevels { levels } => {
                write!(
                    f,
                    "阶梯曲线档位数 {levels} 超出 [{MIN_STEPPED_LEVELS}, {MAX_STEPPED_LEVELS}] 范围"
                )
            }
            Self::InvalidSlotIndex { index } => {
                write!(
                    f,
                    "宏旋钮槽位索引 {index} 超出上限 {}",
                    MAX_MACRO_SLOTS_PER_TRACK - 1
                )
            }
            Self::TooManyTargets {
                slot_index,
                count,
                max,
            } => {
                write!(
                    f,
                    "宏旋钮槽位 {slot_index} 绑定目标数 {count} 超过上限 {max}"
                )
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 标识不能为空")
            }
            Self::InvalidPhysicalRange { min, max } => {
                write!(f, "物理值域无效：最小值 {min} 大于最大值 {max}")
            }
            Self::InvalidLogPhysicalRange { min, max } => {
                write!(f, "对数物理值域必须严格为正：最小值 {min}，最大值 {max}")
            }
            Self::InvalidTargetDomain { min, max } => {
                write!(f, "目标参数钳位域无效：最小值 {min} 大于最大值 {max}")
            }
            Self::CycleDetected { from_node, to_node } => {
                write!(f, "检测到宏级联循环依赖：{from_node} -> {to_node}")
            }
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "绑定标识重复：{binding_id}")
            }
            Self::DuplicateSlotIndex { index } => {
                write!(f, "宏旋钮槽位索引重复：{index}")
            }
        }
    }
}

impl Error for MacroCurveSpecError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalRange {
    pub min: f64,
    pub max: f64,
    pub scale: PhysicalScaleKind,
}

impl PhysicalRange {
    pub fn validate(self) -> Result<(), MacroCurveSpecError> {
        if !self.min.is_finite() {
            return Err(MacroCurveSpecError::NonFiniteValue {
                field: "physical_range.min",
            });
        }
        if !self.max.is_finite() {
            return Err(MacroCurveSpecError::NonFiniteValue {
                field: "physical_range.max",
            });
        }
        if self.min > self.max {
            return Err(MacroCurveSpecError::InvalidPhysicalRange {
                min: self.min,
                max: self.max,
            });
        }
        if matches!(self.scale, PhysicalScaleKind::Logarithmic)
            && (self.min <= 0.0 || self.max <= 0.0)
        {
            return Err(MacroCurveSpecError::InvalidLogPhysicalRange {
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    pub fn from_norm(self, norm: f64) -> Result<f64, MacroCurveSpecError> {
        self.validate()?;
        let t = validate_norm("norm", norm)?;
        if (self.max - self.min).abs() == 0.0 {
            return Ok(sanitize_finite(self.min, 0.0));
        }
        let value = match self.scale {
            PhysicalScaleKind::Linear => self.min + (self.max - self.min) * t,
            PhysicalScaleKind::Logarithmic => self.min * (self.max / self.min).powf(t),
        };
        Ok(sanitize_finite(value, self.min).clamp(self.min, self.max))
    }

    pub fn to_norm(self, physical: f64) -> Result<f64, MacroCurveSpecError> {
        self.validate()?;
        if !physical.is_finite() {
            return Err(MacroCurveSpecError::NonFiniteValue { field: "physical" });
        }
        if (self.max - self.min).abs() == 0.0 {
            return Ok(MIN_NORM_VALUE);
        }
        let clamped = physical.clamp(self.min, self.max);
        let raw = match self.scale {
            PhysicalScaleKind::Linear => (clamped - self.min) / (self.max - self.min),
            PhysicalScaleKind::Logarithmic => {
                (clamped / self.min).ln() / (self.max / self.min).ln()
            }
        };
        Ok(clamp_norm(sanitize_finite(raw, MIN_NORM_VALUE)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroTargetBinding {
    pub binding_id: String,
    pub target_param_key: String,
    pub curve: MacroCurveShape,
    pub range_start_norm: f64,
    pub range_end_norm: f64,
    pub physical_range: Option<PhysicalRange>,
    pub enabled: bool,
}

impl MacroTargetBinding {
    pub fn is_inverted(&self) -> bool {
        self.range_start_norm > self.range_end_norm
    }

    pub fn validate(&self) -> Result<(), MacroCurveSpecError> {
        if self.binding_id.trim().is_empty() {
            return Err(MacroCurveSpecError::EmptyIdentifier {
                field: "binding_id",
            });
        }
        if self.target_param_key.trim().is_empty() {
            return Err(MacroCurveSpecError::EmptyIdentifier {
                field: "target_param_key",
            });
        }
        validate_curve_shape(self.curve)?;
        validate_norm("range_start_norm", self.range_start_norm)?;
        validate_norm("range_end_norm", self.range_end_norm)?;
        if let Some(range) = self.physical_range {
            range.validate()?;
        }
        Ok(())
    }

    pub fn evaluate_norm(&self, knob_norm: f64) -> Result<f64, MacroCurveSpecError> {
        self.validate()?;
        let curved = apply_curve_shape(knob_norm, self.curve)?;
        map_range_clamped(curved, self.range_start_norm, self.range_end_norm)
    }

    pub fn evaluate_physical(&self, knob_norm: f64) -> Result<Option<f64>, MacroCurveSpecError> {
        let norm = self.evaluate_norm(knob_norm)?;
        match self.physical_range {
            Some(range) => Ok(Some(range.from_norm(norm)?)),
            None => Ok(None),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroKnobSpec {
    pub slot_index: u8,
    pub label: String,
    pub value_norm: f64,
    pub bindings: Vec<MacroTargetBinding>,
}

impl MacroKnobSpec {
    pub fn validate(&self) -> Result<(), MacroCurveSpecError> {
        if usize::from(self.slot_index) >= MAX_MACRO_SLOTS_PER_TRACK {
            return Err(MacroCurveSpecError::InvalidSlotIndex {
                index: self.slot_index,
            });
        }
        if self.label.trim().is_empty() {
            return Err(MacroCurveSpecError::EmptyIdentifier { field: "label" });
        }
        validate_norm("value_norm", self.value_norm)?;
        if self.bindings.len() > MAX_TARGETS_PER_MACRO {
            return Err(MacroCurveSpecError::TooManyTargets {
                slot_index: self.slot_index,
                count: self.bindings.len(),
                max: MAX_TARGETS_PER_MACRO,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for binding in &self.bindings {
            binding.validate()?;
            if !seen_ids.insert(binding.binding_id.as_str()) {
                return Err(MacroCurveSpecError::DuplicateBindingId {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn evaluate_all(&self) -> Result<Vec<EvaluatedMacroTarget>, MacroCurveSpecError> {
        self.validate()?;
        let mut out = Vec::with_capacity(self.bindings.len());
        for binding in &self.bindings {
            if !binding.enabled {
                continue;
            }
            let value_norm = binding.evaluate_norm(self.value_norm)?;
            let physical_value = match binding.physical_range {
                Some(range) => Some(range.from_norm(value_norm)?),
                None => None,
            };
            out.push(EvaluatedMacroTarget {
                slot_index: self.slot_index,
                binding_id: binding.binding_id.clone(),
                target_param_key: binding.target_param_key.clone(),
                value_norm,
                physical_value,
                inverted: binding.is_inverted(),
            });
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvaluatedMacroTarget {
    pub slot_index: u8,
    pub binding_id: String,
    pub target_param_key: String,
    pub value_norm: f64,
    pub physical_value: Option<f64>,
    pub inverted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroCascadeEdge {
    pub source_macro_key: String,
    pub target_macro_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroBindingConflict {
    pub target_param_key: String,
    pub binding_ids: Vec<String>,
    pub suggested_resolution: ConflictResolution,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArbitrationInput {
    pub static_base: f64,
    pub macro_value: Option<f64>,
    pub automation_value: Option<f64>,
    pub manual_override: Option<f64>,
    pub mod_offset_sum: f64,
    pub min_val: f64,
    pub max_val: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArbitrationResult {
    pub winning_source: ArbitrationSourceKind,
    pub base_value: f64,
    pub final_value: f64,
    pub was_clamped: bool,
}

pub fn sanitize_finite(value: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        return if fallback.is_finite() { fallback } else { 0.0 };
    }
    if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn clamp_norm(value: f64) -> f64 {
    sanitize_finite(value, MIN_NORM_VALUE).clamp(MIN_NORM_VALUE, MAX_NORM_VALUE)
}

pub fn validate_norm(field: &'static str, value: f64) -> Result<f64, MacroCurveSpecError> {
    if !value.is_finite() {
        return Err(MacroCurveSpecError::NonFiniteValue { field });
    }
    if !(MIN_NORM_VALUE..=MAX_NORM_VALUE).contains(&value) {
        return Err(MacroCurveSpecError::NormOutOfRange { field, value });
    }
    Ok(sanitize_finite(value, MIN_NORM_VALUE))
}

pub fn validate_curve_shape(curve: MacroCurveShape) -> Result<(), MacroCurveSpecError> {
    match curve {
        MacroCurveShape::Exponential { tension } => {
            if !tension.is_finite() {
                return Err(MacroCurveSpecError::NonFiniteValue {
                    field: "curve.tension",
                });
            }
            if !(MIN_EXP_TENSION..=MAX_EXP_TENSION).contains(&tension) {
                return Err(MacroCurveSpecError::InvalidTension { tension });
            }
        }
        MacroCurveShape::Stepped { levels } => {
            if !(MIN_STEPPED_LEVELS..=MAX_STEPPED_LEVELS).contains(&levels) {
                return Err(MacroCurveSpecError::InvalidSteppedLevels { levels });
            }
        }
        MacroCurveShape::Linear
        | MacroCurveShape::Logarithmic
        | MacroCurveShape::SCurve
        | MacroCurveShape::Bipolar => {}
    }
    Ok(())
}

pub fn apply_curve_shape(
    knob_norm: f64,
    curve: MacroCurveShape,
) -> Result<f64, MacroCurveSpecError> {
    validate_curve_shape(curve)?;
    let u = validate_norm("knob_norm", knob_norm)?;
    let curved = match curve {
        MacroCurveShape::Linear => u,
        MacroCurveShape::Logarithmic => (1.0 + 9.0 * u).ln() / 10.0_f64.ln(),
        MacroCurveShape::Exponential { tension } => {
            let exponent = 2.0_f64.powf(tension * 2.0);
            u.powf(exponent)
        }
        MacroCurveShape::SCurve => u * u * (3.0 - 2.0 * u),
        MacroCurveShape::Bipolar => {
            let signed = 2.0 * u - 1.0;
            0.5 + 0.5 * signed.signum() * signed.abs().powf(1.5)
        }
        MacroCurveShape::Stepped { levels } => {
            let steps = f64::from(levels - 1);
            let idx = (u * steps).round();
            idx / steps
        }
    };
    Ok(clamp_norm(curved))
}

pub fn map_range_clamped(
    curved_norm: f64,
    range_start: f64,
    range_end: f64,
) -> Result<f64, MacroCurveSpecError> {
    let t = validate_norm("curved_norm", curved_norm)?;
    let start = validate_norm("range_start_norm", range_start)?;
    let end = validate_norm("range_end_norm", range_end)?;
    let low = start.min(end);
    let high = start.max(end);
    let mapped = start + (end - start) * t;
    Ok(sanitize_finite(mapped, start)
        .clamp(low, high)
        .clamp(MIN_NORM_VALUE, MAX_NORM_VALUE))
}

pub fn evaluate_binding_inverse_norm(
    target_norm: f64,
    binding: &MacroTargetBinding,
) -> Result<Option<f64>, MacroCurveSpecError> {
    binding.validate()?;
    let y = validate_norm("target_norm", target_norm)?;
    let span = binding.range_end_norm - binding.range_start_norm;
    if span.abs() <= DEFAULT_BOUNDARY_EPS {
        return Ok(None);
    }
    let low = binding.range_start_norm.min(binding.range_end_norm);
    let high = binding.range_start_norm.max(binding.range_end_norm);
    let clamped_y = y.clamp(low, high);
    let curved = clamp_norm((clamped_y - binding.range_start_norm) / span);
    let u = match binding.curve {
        MacroCurveShape::Linear => curved,
        MacroCurveShape::Logarithmic => (10.0_f64.powf(curved) - 1.0) / 9.0,
        MacroCurveShape::Exponential { tension } => {
            let exponent = 2.0_f64.powf(tension * 2.0);
            curved.powf(1.0 / exponent)
        }
        MacroCurveShape::SCurve => {
            let mut lo = 0.0_f64;
            let mut hi = 1.0_f64;
            for _ in 0..48 {
                let mid = 0.5 * (lo + hi);
                let val = mid * mid * (3.0 - 2.0 * mid);
                if val < curved {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        }
        MacroCurveShape::Bipolar => {
            let signed = 2.0 * curved - 1.0;
            let inverted = signed.signum() * signed.abs().powf(1.0 / 1.5);
            0.5 * (inverted + 1.0)
        }
        MacroCurveShape::Stepped { .. } => return Ok(None),
    };
    Ok(Some(clamp_norm(u)))
}

pub fn validate_track_macro_bank(slots: &[MacroKnobSpec]) -> Result<(), MacroCurveSpecError> {
    let mut seen_slots = BTreeSet::new();
    let mut seen_binding_ids = BTreeSet::new();
    for slot in slots {
        slot.validate()?;
        if !seen_slots.insert(slot.slot_index) {
            return Err(MacroCurveSpecError::DuplicateSlotIndex {
                index: slot.slot_index,
            });
        }
        for binding in &slot.bindings {
            if !seen_binding_ids.insert(binding.binding_id.as_str()) {
                return Err(MacroCurveSpecError::DuplicateBindingId {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
    }
    Ok(())
}

pub fn detect_macro_cascade_cycle(edges: &[MacroCascadeEdge]) -> Result<(), MacroCurveSpecError> {
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut nodes: BTreeSet<&str> = BTreeSet::new();
    for edge in edges {
        if edge.source_macro_key.trim().is_empty() {
            return Err(MacroCurveSpecError::EmptyIdentifier {
                field: "source_macro_key",
            });
        }
        if edge.target_macro_key.trim().is_empty() {
            return Err(MacroCurveSpecError::EmptyIdentifier {
                field: "target_macro_key",
            });
        }
        let src = edge.source_macro_key.as_str();
        let dst = edge.target_macro_key.as_str();
        if src == dst {
            return Err(MacroCurveSpecError::CycleDetected {
                from_node: src.to_string(),
                to_node: dst.to_string(),
            });
        }
        nodes.insert(src);
        nodes.insert(dst);
        adjacency.entry(src).or_default().push(dst);
    }
    for neighbors in adjacency.values_mut() {
        neighbors.sort_unstable();
        neighbors.dedup();
    }

    let mut visit_state: BTreeMap<&str, u8> = BTreeMap::new();
    for &start in &nodes {
        let start_state = match visit_state.get(start) {
            Some(v) => *v,
            None => 0,
        };
        if start_state != 0 {
            continue;
        }
        let mut stack: Vec<(&str, usize)> = vec![(start, 0)];
        visit_state.insert(start, 1);
        while let Some((current, next_idx)) = stack.last_mut() {
            let neighbors: &[&str] = match adjacency.get(*current) {
                Some(list) => list.as_slice(),
                None => &[],
            };
            if *next_idx < neighbors.len() {
                let target = neighbors[*next_idx];
                *next_idx += 1;
                let target_state = match visit_state.get(target) {
                    Some(v) => *v,
                    None => 0,
                };
                match target_state {
                    1 => {
                        return Err(MacroCurveSpecError::CycleDetected {
                            from_node: (*current).to_string(),
                            to_node: target.to_string(),
                        });
                    }
                    0 => {
                        visit_state.insert(target, 1);
                        stack.push((target, 0));
                    }
                    _ => {}
                }
            } else {
                let finished = *current;
                visit_state.insert(finished, 2);
                stack.pop();
            }
        }
    }
    Ok(())
}

pub fn detect_target_binding_conflicts(slots: &[MacroKnobSpec]) -> Vec<MacroBindingConflict> {
    let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for slot in slots {
        for binding in &slot.bindings {
            if !binding.enabled {
                continue;
            }
            grouped
                .entry(binding.target_param_key.clone())
                .or_default()
                .push(binding.binding_id.clone());
        }
    }
    let mut conflicts = Vec::new();
    for (target_param_key, mut binding_ids) in grouped {
        if binding_ids.len() > 1 {
            binding_ids.sort();
            conflicts.push(MacroBindingConflict {
                target_param_key,
                binding_ids,
                suggested_resolution: ConflictResolution::KeepLatest,
            });
        }
    }
    conflicts
}

pub fn apply_conflict_resolution(
    conflicts: &[MacroBindingConflict],
    resolution: ConflictResolution,
) -> BTreeMap<String, ConflictResolution> {
    let mut decisions = BTreeMap::new();
    for conflict in conflicts {
        decisions.insert(conflict.target_param_key.clone(), resolution);
    }
    decisions
}

pub fn resolve_parameter_arbitration(
    input: &ArbitrationInput,
) -> Result<ArbitrationResult, MacroCurveSpecError> {
    if !input.min_val.is_finite() {
        return Err(MacroCurveSpecError::NonFiniteValue { field: "min_val" });
    }
    if !input.max_val.is_finite() {
        return Err(MacroCurveSpecError::NonFiniteValue { field: "max_val" });
    }
    if input.min_val > input.max_val {
        return Err(MacroCurveSpecError::InvalidTargetDomain {
            min: input.min_val,
            max: input.max_val,
        });
    }
    let safe_static = sanitize_finite(input.static_base, input.min_val);
    let safe_mod = sanitize_finite(input.mod_offset_sum, 0.0);

    let (winning_source, base_raw) = if let Some(v) = input.manual_override {
        (
            ArbitrationSourceKind::ManualOverride,
            sanitize_finite(v, safe_static),
        )
    } else if let Some(v) = input.automation_value {
        (
            ArbitrationSourceKind::AutomationLane,
            sanitize_finite(v, safe_static),
        )
    } else if let Some(v) = input.macro_value {
        (
            ArbitrationSourceKind::MacroKnob,
            sanitize_finite(v, safe_static),
        )
    } else {
        (ArbitrationSourceKind::StaticBase, safe_static)
    };

    let base_value = base_raw.clamp(input.min_val, input.max_val);
    let combined = sanitize_finite(base_value + safe_mod, base_value);
    let final_value = combined.clamp(input.min_val, input.max_val);
    let was_clamped = (combined - final_value).abs() > DEFAULT_BOUNDARY_EPS
        || (base_raw - base_value).abs() > DEFAULT_BOUNDARY_EPS;

    Ok(ArbitrationResult {
        winning_source,
        base_value,
        final_value,
        was_clamped,
    })
}
