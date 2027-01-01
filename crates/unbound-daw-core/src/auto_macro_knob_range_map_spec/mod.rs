use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_KNOB_COUNT: usize = 64;
const MAX_BINDINGS_PER_KNOB: usize = 64;
const MAX_LABEL_BYTES: usize = 128;
const MAX_CURVE_BIAS_ABS: f64 = 1.0;
const MIN_STEP_COUNT: u32 = 2;
const MAX_STEP_COUNT: u32 = 4096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroKnobId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamTargetId {
    pub track_id: u32,
    pub slot_id: u16,
    pub param_id: u32,
}

impl ParamTargetId {
    pub fn new(track_id: u32, slot_id: u16, param_id: u32) -> Self {
        Self {
            track_id,
            slot_id,
            param_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MappingDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    Linear,
    Exponential { bias: f64 },
    Logarithmic { bias: f64 },
    SCurve { bias: f64 },
    Stepped { steps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeBounds {
    pub min_value: f64,
    pub max_value: f64,
}

impl RangeBounds {
    pub fn new(min_value: f64, max_value: f64) -> Result<Self, MacroMapError> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
            return Err(MacroMapError::InvalidRangeBounds {
                min_value,
                max_value,
            });
        }
        Ok(Self {
            min_value,
            max_value,
        })
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }

    pub fn clamp(&self, value: f64) -> (f64, bool) {
        if value < self.min_value {
            (self.min_value, true)
        } else if value > self.max_value {
            (self.max_value, true)
        } else {
            (value, false)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClampPolicy {
    Clamp,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    RejectDuplicate,
    KeepFirst,
    OverwriteLast,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetBinding {
    pub target: ParamTargetId,
    pub label: String,
    pub range: RangeBounds,
    pub direction: MappingDirection,
    pub curve: CurveShape,
    pub enabled: bool,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSpec {
    pub id: MacroKnobId,
    pub name: String,
    pub default_value: f64,
    pub bindings: Vec<TargetBinding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappedOutput {
    pub knob_id: MacroKnobId,
    pub target: ParamTargetId,
    pub raw_normalized: f64,
    pub curved_normalized: f64,
    pub mapped_value: f64,
    pub input_clamped: bool,
    pub output_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeduplicationReport {
    pub kept_count: usize,
    pub removed_count: usize,
    pub removed_targets: Vec<ParamTargetId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroMapError {
    EmptyLabel,
    LabelTooLong {
        len: usize,
        limit: usize,
    },
    InvalidKnobValue {
        value: f64,
    },
    KnobValueOutOfRange {
        value: f64,
    },
    InvalidRangeBounds {
        min_value: f64,
        max_value: f64,
    },
    InvalidCurveBias {
        bias: f64,
    },
    InvalidStepCount {
        steps: u32,
        min: u32,
        max: u32,
    },
    InvalidTargetValue {
        value: f64,
    },
    TargetValueOutOfRange {
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    KnobNotFound {
        knob_id: MacroKnobId,
    },
    DuplicateKnob {
        knob_id: MacroKnobId,
    },
    TooManyKnobs {
        limit: usize,
    },
    TooManyBindings {
        knob_id: MacroKnobId,
        limit: usize,
    },
    DuplicateTarget {
        knob_id: MacroKnobId,
        target: ParamTargetId,
    },
    TargetNotFound {
        knob_id: MacroKnobId,
        target: ParamTargetId,
    },
    CollapsedRange {
        knob_id: MacroKnobId,
        target: ParamTargetId,
    },
    DisabledBinding {
        knob_id: MacroKnobId,
        target: ParamTargetId,
    },
}

impl MacroMapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyLabel => String::from("名称或标签不能为空"),
            Self::LabelTooLong { len, limit } => {
                format!("名称或标签长度 {len} 字节超出上限 {limit} 字节")
            }
            Self::InvalidKnobValue { value } => {
                format!("宏旋钮数值非法（非有限浮点数）：{value}")
            }
            Self::KnobValueOutOfRange { value } => {
                format!("宏旋钮数值 {value} 超出归一化区间 [0.0, 1.0]")
            }
            Self::InvalidRangeBounds {
                min_value,
                max_value,
            } => {
                format!("映射区间边界非法：最小值 {min_value}，最大值 {max_value}")
            }
            Self::InvalidCurveBias { bias } => {
                format!("曲线偏置参数 {bias} 非法，必须位于 [-1.0, 1.0] 且为有限值")
            }
            Self::InvalidStepCount { steps, min, max } => {
                format!("阶梯档位数 {steps} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidTargetValue { value } => {
                format!("目标参数数值非法（非有限浮点数）：{value}")
            }
            Self::TargetValueOutOfRange {
                value,
                min_value,
                max_value,
            } => {
                format!("目标参数数值 {value} 超出绑定区间 [{min_value}, {max_value}]")
            }
            Self::KnobNotFound { knob_id } => {
                format!("未找到宏旋钮编号 {}", knob_id.0)
            }
            Self::DuplicateKnob { knob_id } => {
                format!("宏旋钮编号 {} 已存在，禁止重复注册", knob_id.0)
            }
            Self::TooManyKnobs { limit } => {
                format!("宏旋钮总数已达上限 {limit}")
            }
            Self::TooManyBindings { knob_id, limit } => {
                format!("宏旋钮 {} 的绑定数量已达上限 {limit}", knob_id.0)
            }
            Self::DuplicateTarget { knob_id, target } => {
                format!(
                    "检测到重复的目标绑定：旋钮 {} -> 轨道 {} 插槽 {} 参数 {}",
                    knob_id.0, target.track_id, target.slot_id, target.param_id
                )
            }
            Self::TargetNotFound { knob_id, target } => {
                format!(
                    "旋钮 {} 下未找到目标绑定：轨道 {} 插槽 {} 参数 {}",
                    knob_id.0, target.track_id, target.slot_id, target.param_id
                )
            }
            Self::CollapsedRange { knob_id, target } => {
                format!(
                    "旋钮 {} 的目标绑定区间宽度为零，无法执行反向映射：轨道 {} 插槽 {} 参数 {}",
                    knob_id.0, target.track_id, target.slot_id, target.param_id
                )
            }
            Self::DisabledBinding { knob_id, target } => {
                format!(
                    "旋钮 {} 的目标绑定处于禁用状态，无法执行反向映射：轨道 {} 插槽 {} 参数 {}",
                    knob_id.0, target.track_id, target.slot_id, target.param_id
                )
            }
        }
    }
}

impl fmt::Display for MacroMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for MacroMapError {}

fn validate_label(text: &str) -> Result<(), MacroMapError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(MacroMapError::EmptyLabel);
    }
    if text.len() > MAX_LABEL_BYTES {
        return Err(MacroMapError::LabelTooLong {
            len: text.len(),
            limit: MAX_LABEL_BYTES,
        });
    }
    Ok(())
}

pub fn validate_curve(curve: CurveShape) -> Result<(), MacroMapError> {
    match curve {
        CurveShape::Linear => Ok(()),
        CurveShape::Exponential { bias }
        | CurveShape::Logarithmic { bias }
        | CurveShape::SCurve { bias } => {
            if !bias.is_finite() || bias.abs() > MAX_CURVE_BIAS_ABS {
                return Err(MacroMapError::InvalidCurveBias { bias });
            }
            Ok(())
        }
        CurveShape::Stepped { steps } => {
            if !(MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&steps) {
                return Err(MacroMapError::InvalidStepCount {
                    steps,
                    min: MIN_STEP_COUNT,
                    max: MAX_STEP_COUNT,
                });
            }
            Ok(())
        }
    }
}

pub fn normalize_knob_input(value: f64, policy: ClampPolicy) -> Result<(f64, bool), MacroMapError> {
    if !value.is_finite() {
        return Err(MacroMapError::InvalidKnobValue { value });
    }
    match policy {
        ClampPolicy::Clamp => {
            if value < 0.0 {
                Ok((0.0, true))
            } else if value > 1.0 {
                Ok((1.0, true))
            } else {
                Ok((value, false))
            }
        }
        ClampPolicy::Strict => {
            if !(0.0..=1.0).contains(&value) {
                return Err(MacroMapError::KnobValueOutOfRange { value });
            }
            Ok((value, false))
        }
    }
}

pub fn eval_curve(curve: CurveShape, normalized: f64) -> Result<f64, MacroMapError> {
    validate_curve(curve)?;
    let (t, _) = normalize_knob_input(normalized, ClampPolicy::Strict)?;
    let result = match curve {
        CurveShape::Linear => t,
        CurveShape::Exponential { bias } => {
            if bias.abs() <= EPSILON {
                t
            } else {
                let power = 2.0_f64.powf(bias * 3.0);
                t.powf(power)
            }
        }
        CurveShape::Logarithmic { bias } => {
            if bias.abs() <= EPSILON {
                t
            } else {
                let k = (bias.abs() * 8.0).exp_m1();
                let denom = k.ln_1p();
                if bias >= 0.0 {
                    (k * t).ln_1p() / denom
                } else {
                    1.0 - (k * (1.0 - t)).ln_1p() / denom
                }
            }
        }
        CurveShape::SCurve { bias } => {
            if bias.abs() <= EPSILON {
                t
            } else {
                let power = 2.0_f64.powf(bias * 2.5);
                if t <= 0.5 {
                    0.5 * (2.0 * t).powf(power)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - t)).powf(power)
                }
            }
        }
        CurveShape::Stepped { steps } => {
            if t >= 1.0 {
                1.0
            } else {
                let levels = (steps - 1) as f64;
                (t * levels).floor() / levels
            }
        }
    };
    Ok(result.clamp(0.0, 1.0))
}

pub fn invert_curve(curve: CurveShape, curved: f64) -> Result<f64, MacroMapError> {
    validate_curve(curve)?;
    let (y, _) = normalize_knob_input(curved, ClampPolicy::Strict)?;
    let result = match curve {
        CurveShape::Linear => y,
        CurveShape::Exponential { bias } => {
            if bias.abs() <= EPSILON {
                y
            } else {
                let power = 2.0_f64.powf(bias * 3.0);
                y.powf(1.0 / power)
            }
        }
        CurveShape::Logarithmic { bias } => {
            if bias.abs() <= EPSILON {
                y
            } else {
                let k = (bias.abs() * 8.0).exp_m1();
                let ln_term = k.ln_1p();
                if bias >= 0.0 {
                    (y * ln_term).exp_m1() / k
                } else {
                    1.0 - ((1.0 - y) * ln_term).exp_m1() / k
                }
            }
        }
        CurveShape::SCurve { bias } => {
            if bias.abs() <= EPSILON {
                y
            } else {
                let inv_power = 1.0 / 2.0_f64.powf(bias * 2.5);
                if y <= 0.5 {
                    0.5 * (2.0 * y).powf(inv_power)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - y)).powf(inv_power)
                }
            }
        }
        CurveShape::Stepped { steps } => {
            let levels = (steps - 1) as f64;
            let idx = (y * levels).round().clamp(0.0, levels);
            idx / levels
        }
    };
    Ok(result.clamp(0.0, 1.0))
}

fn validate_binding(binding: &TargetBinding) -> Result<(), MacroMapError> {
    validate_label(&binding.label)?;
    let _ = RangeBounds::new(binding.range.min_value, binding.range.max_value)?;
    validate_curve(binding.curve)?;
    Ok(())
}

fn fnv_update_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_update_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_update_bytes(state, &normalized.to_le_bytes());
}

fn fnv_update_target(state: &mut u64, target: ParamTargetId) {
    fnv_update_bytes(state, &target.track_id.to_le_bytes());
    fnv_update_bytes(state, &target.slot_id.to_le_bytes());
    fnv_update_bytes(state, &target.param_id.to_le_bytes());
}

#[derive(Debug, Clone)]
pub struct MacroRangeMapBank {
    knobs: BTreeMap<MacroKnobId, MacroKnobSpec>,
    clamp_policy: ClampPolicy,
    conflict_policy: ConflictPolicy,
}

impl MacroRangeMapBank {
    pub fn new(clamp_policy: ClampPolicy, conflict_policy: ConflictPolicy) -> Self {
        Self {
            knobs: BTreeMap::new(),
            clamp_policy,
            conflict_policy,
        }
    }

    pub fn clamp_policy(&self) -> ClampPolicy {
        self.clamp_policy
    }

    pub fn conflict_policy(&self) -> ConflictPolicy {
        self.conflict_policy
    }

    pub fn knob_count(&self) -> usize {
        self.knobs.len()
    }

    pub fn total_binding_count(&self) -> usize {
        self.knobs.values().map(|knob| knob.bindings.len()).sum()
    }

    pub fn knob(&self, id: MacroKnobId) -> Option<&MacroKnobSpec> {
        self.knobs.get(&id)
    }

    pub fn register_knob(
        &mut self,
        id: MacroKnobId,
        name: String,
        default_value: f64,
    ) -> Result<(), MacroMapError> {
        validate_label(&name)?;
        let (clamped_default, _) = normalize_knob_input(default_value, self.clamp_policy)?;
        if self.knobs.contains_key(&id) {
            return Err(MacroMapError::DuplicateKnob { knob_id: id });
        }
        if self.knobs.len() >= MAX_KNOB_COUNT {
            return Err(MacroMapError::TooManyKnobs {
                limit: MAX_KNOB_COUNT,
            });
        }
        self.knobs.insert(
            id,
            MacroKnobSpec {
                id,
                name,
                default_value: clamped_default,
                bindings: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn bind_target(
        &mut self,
        knob_id: MacroKnobId,
        binding: TargetBinding,
    ) -> Result<Option<ParamTargetId>, MacroMapError> {
        validate_binding(&binding)?;
        let knob = self
            .knobs
            .get_mut(&knob_id)
            .ok_or(MacroMapError::KnobNotFound { knob_id })?;

        if let Some(pos) = knob
            .bindings
            .iter()
            .position(|existing| existing.target == binding.target)
        {
            match self.conflict_policy {
                ConflictPolicy::RejectDuplicate => {
                    return Err(MacroMapError::DuplicateTarget {
                        knob_id,
                        target: binding.target,
                    });
                }
                ConflictPolicy::KeepFirst => {
                    return Ok(Some(binding.target));
                }
                ConflictPolicy::OverwriteLast => {
                    let replaced = binding.target;
                    knob.bindings[pos] = binding;
                    return Ok(Some(replaced));
                }
            }
        }

        if knob.bindings.len() >= MAX_BINDINGS_PER_KNOB {
            return Err(MacroMapError::TooManyBindings {
                knob_id,
                limit: MAX_BINDINGS_PER_KNOB,
            });
        }

        knob.bindings.push(binding);
        knob.bindings.sort_by_key(|item| item.target);
        Ok(None)
    }

    pub fn unbind_target(
        &mut self,
        knob_id: MacroKnobId,
        target: ParamTargetId,
    ) -> Result<bool, MacroMapError> {
        let knob = self
            .knobs
            .get_mut(&knob_id)
            .ok_or(MacroMapError::KnobNotFound { knob_id })?;
        if let Some(pos) = knob
            .bindings
            .iter()
            .position(|existing| existing.target == target)
        {
            knob.bindings.remove(pos);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn deduplicate_targets(
        &mut self,
        policy: ConflictPolicy,
    ) -> Result<DeduplicationReport, MacroMapError> {
        if policy == ConflictPolicy::RejectDuplicate {
            let mut seen = BTreeSet::new();
            for (knob_id, knob) in &self.knobs {
                for binding in &knob.bindings {
                    if !seen.insert(binding.target) {
                        return Err(MacroMapError::DuplicateTarget {
                            knob_id: *knob_id,
                            target: binding.target,
                        });
                    }
                }
            }
            return Ok(DeduplicationReport {
                kept_count: seen.len(),
                removed_count: 0,
                removed_targets: Vec::new(),
            });
        }

        let mut winners: BTreeMap<ParamTargetId, (MacroKnobId, usize, u16)> = BTreeMap::new();
        for (knob_id, knob) in &self.knobs {
            for (idx, binding) in knob.bindings.iter().enumerate() {
                match winners.get(&binding.target).copied() {
                    None => {
                        winners.insert(binding.target, (*knob_id, idx, binding.priority));
                    }
                    Some((_, _, existing_priority)) => {
                        let should_replace = match policy {
                            ConflictPolicy::KeepFirst => binding.priority > existing_priority,
                            ConflictPolicy::OverwriteLast => binding.priority >= existing_priority,
                            ConflictPolicy::RejectDuplicate => false,
                        };
                        if should_replace {
                            winners.insert(binding.target, (*knob_id, idx, binding.priority));
                        }
                    }
                }
            }
        }

        let mut removed_targets = Vec::new();
        let mut kept_count = 0usize;
        for (knob_id, knob) in &mut self.knobs {
            let mut kept_bindings = Vec::with_capacity(knob.bindings.len());
            for (idx, binding) in knob.bindings.drain(..).enumerate() {
                let is_winner = winners
                    .get(&binding.target)
                    .is_some_and(|&(w_knob, w_idx, _)| w_knob == *knob_id && w_idx == idx);
                if is_winner {
                    kept_bindings.push(binding);
                    kept_count += 1;
                } else {
                    removed_targets.push(binding.target);
                }
            }
            knob.bindings = kept_bindings;
        }

        removed_targets.sort();
        Ok(DeduplicationReport {
            kept_count,
            removed_count: removed_targets.len(),
            removed_targets,
        })
    }

    pub fn evaluate_knob(
        &self,
        knob_id: MacroKnobId,
        knob_value: f64,
    ) -> Result<Vec<MappedOutput>, MacroMapError> {
        let knob = self
            .knobs
            .get(&knob_id)
            .ok_or(MacroMapError::KnobNotFound { knob_id })?;
        let (raw_normalized, input_clamped) = normalize_knob_input(knob_value, self.clamp_policy)?;

        let mut outputs = Vec::with_capacity(knob.bindings.len());
        for binding in &knob.bindings {
            if !binding.enabled {
                continue;
            }
            let curved_base = eval_curve(binding.curve, raw_normalized)?;
            let curved_normalized = match binding.direction {
                MappingDirection::Forward => curved_base,
                MappingDirection::Reverse => 1.0 - curved_base,
            };
            let projected = binding.range.min_value + curved_normalized * binding.range.span();
            let (mapped_value, output_clamped) = binding.range.clamp(projected);
            outputs.push(MappedOutput {
                knob_id,
                target: binding.target,
                raw_normalized,
                curved_normalized,
                mapped_value,
                input_clamped,
                output_clamped,
            });
        }
        outputs.sort_by_key(|item| item.target);
        Ok(outputs)
    }

    pub fn evaluate_defaults(&self) -> Result<Vec<MappedOutput>, MacroMapError> {
        let mut all_outputs = Vec::new();
        for (knob_id, knob) in &self.knobs {
            let mut single = self.evaluate_knob(*knob_id, knob.default_value)?;
            all_outputs.append(&mut single);
        }
        Ok(all_outputs)
    }

    pub fn inverse_evaluate_single(
        &self,
        knob_id: MacroKnobId,
        target: ParamTargetId,
        target_value: f64,
    ) -> Result<f64, MacroMapError> {
        if !target_value.is_finite() {
            return Err(MacroMapError::InvalidTargetValue {
                value: target_value,
            });
        }
        let knob = self
            .knobs
            .get(&knob_id)
            .ok_or(MacroMapError::KnobNotFound { knob_id })?;
        let binding = knob
            .bindings
            .iter()
            .find(|item| item.target == target)
            .ok_or(MacroMapError::TargetNotFound { knob_id, target })?;
        if !binding.enabled {
            return Err(MacroMapError::DisabledBinding { knob_id, target });
        }
        let span = binding.range.span();
        if span <= EPSILON {
            return Err(MacroMapError::CollapsedRange { knob_id, target });
        }

        let effective_value = match self.clamp_policy {
            ClampPolicy::Clamp => binding.range.clamp(target_value).0,
            ClampPolicy::Strict => {
                if target_value < binding.range.min_value || target_value > binding.range.max_value
                {
                    return Err(MacroMapError::TargetValueOutOfRange {
                        value: target_value,
                        min_value: binding.range.min_value,
                        max_value: binding.range.max_value,
                    });
                }
                target_value
            }
        };

        let directed = ((effective_value - binding.range.min_value) / span).clamp(0.0, 1.0);
        let curved_base = match binding.direction {
            MappingDirection::Forward => directed,
            MappingDirection::Reverse => 1.0 - directed,
        };
        invert_curve(binding.curve, curved_base)
    }

    pub fn deterministic_digest(&self) -> u64 {
        let mut state = FNV_OFFSET_BASIS;
        let clamp_tag = match self.clamp_policy {
            ClampPolicy::Clamp => 1u8,
            ClampPolicy::Strict => 2u8,
        };
        let conflict_tag = match self.conflict_policy {
            ConflictPolicy::RejectDuplicate => 1u8,
            ConflictPolicy::KeepFirst => 2u8,
            ConflictPolicy::OverwriteLast => 3u8,
        };
        fnv_update_bytes(&mut state, &[clamp_tag, conflict_tag]);
        fnv_update_bytes(&mut state, &(self.knobs.len() as u64).to_le_bytes());

        for (knob_id, knob) in &self.knobs {
            fnv_update_bytes(&mut state, &knob_id.0.to_le_bytes());
            fnv_update_bytes(&mut state, &(knob.name.len() as u64).to_le_bytes());
            fnv_update_bytes(&mut state, knob.name.as_bytes());
            fnv_update_f64(&mut state, knob.default_value);
            fnv_update_bytes(&mut state, &(knob.bindings.len() as u64).to_le_bytes());

            for binding in &knob.bindings {
                fnv_update_target(&mut state, binding.target);
                fnv_update_bytes(&mut state, &(binding.label.len() as u64).to_le_bytes());
                fnv_update_bytes(&mut state, binding.label.as_bytes());
                fnv_update_f64(&mut state, binding.range.min_value);
                fnv_update_f64(&mut state, binding.range.max_value);
                let dir_tag = match binding.direction {
                    MappingDirection::Forward => 1u8,
                    MappingDirection::Reverse => 2u8,
                };
                fnv_update_bytes(&mut state, &[dir_tag, u8::from(binding.enabled)]);
                fnv_update_bytes(&mut state, &binding.priority.to_le_bytes());
                match binding.curve {
                    CurveShape::Linear => fnv_update_bytes(&mut state, &[0u8]),
                    CurveShape::Exponential { bias } => {
                        fnv_update_bytes(&mut state, &[1u8]);
                        fnv_update_f64(&mut state, bias);
                    }
                    CurveShape::Logarithmic { bias } => {
                        fnv_update_bytes(&mut state, &[2u8]);
                        fnv_update_f64(&mut state, bias);
                    }
                    CurveShape::SCurve { bias } => {
                        fnv_update_bytes(&mut state, &[3u8]);
                        fnv_update_f64(&mut state, bias);
                    }
                    CurveShape::Stepped { steps } => {
                        fnv_update_bytes(&mut state, &[4u8]);
                        fnv_update_bytes(&mut state, &steps.to_le_bytes());
                    }
                }
            }
        }
        state
    }
}

#[cfg(test)]
mod tests;
