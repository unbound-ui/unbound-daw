use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiScope {
    Global,
    Project,
    Track,
    Channel,
    Device,
    FocusedControl,
    Scene,
}

impl MidiScope {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::Global => 0,
            Self::Project => 1,
            Self::Track => 2,
            Self::Channel => 3,
            Self::Device => 4,
            Self::FocusedControl => 5,
            Self::Scene => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Project => "工程",
            Self::Track => "轨道",
            Self::Channel => "通道",
            Self::Device => "设备",
            Self::FocusedControl => "聚焦控件",
            Self::Scene => "场景",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiMessageKind {
    ControlChange,
    NoteOnOff,
    PitchBend,
    Aftertouch,
    ProgramChange,
    Nrpn,
    ControlChange14Bit,
}

impl MidiMessageKind {
    pub fn max_control_number(self) -> u16 {
        match self {
            Self::ControlChange | Self::NoteOnOff | Self::ProgramChange => 127,
            Self::PitchBend | Self::Aftertouch => 0,
            Self::Nrpn => 16_383,
            Self::ControlChange14Bit => 31,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ControlChange => "控制变更",
            Self::NoteOnOff => "音符开关",
            Self::PitchBend => "弯音",
            Self::Aftertouch => "触后",
            Self::ProgramChange => "音色变更",
            Self::Nrpn => "非注册参数",
            Self::ControlChange14Bit => "十四位控制变更",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiBindingKey {
    pub port_id: String,
    pub channel: u8,
    pub kind: MidiMessageKind,
    pub control_number: u16,
}

impl MidiBindingKey {
    pub fn new(
        port_id: impl Into<String>,
        channel: u8,
        kind: MidiMessageKind,
        control_number: u16,
    ) -> Result<Self, ConflictSpecError> {
        let key = Self {
            port_id: port_id.into(),
            channel,
            kind,
            control_number,
        };
        key.validate()?;
        Ok(key)
    }

    pub fn validate(&self) -> Result<(), ConflictSpecError> {
        if self.port_id.trim().is_empty() {
            return Err(ConflictSpecError::EmptyPortId);
        }
        if !(1..=16).contains(&self.channel) {
            return Err(ConflictSpecError::InvalidMidiChannel {
                channel: self.channel,
            });
        }
        let max_num = self.kind.max_control_number();
        if self.control_number > max_num {
            return Err(ConflictSpecError::InvalidControlNumber {
                kind: self.kind,
                number: self.control_number,
                max_number: max_num,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamId {
    pub target_id: String,
    pub param_id: String,
}

impl TargetParamId {
    pub fn new(
        target_id: impl Into<String>,
        param_id: impl Into<String>,
    ) -> Result<Self, ConflictSpecError> {
        let id = Self {
            target_id: target_id.into(),
            param_id: param_id.into(),
        };
        id.validate()?;
        Ok(id)
    }

    pub fn validate(&self) -> Result<(), ConflictSpecError> {
        if self.target_id.trim().is_empty() {
            return Err(ConflictSpecError::EmptyTargetId);
        }
        if self.param_id.trim().is_empty() {
            return Err(ConflictSpecError::EmptyParamId);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverMode {
    Jump,
    Pickup,
    SoftTakeover,
    Scaling,
    RelativeSignedBit,
    RelativeTwosComplement,
}

impl TakeoverMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Jump => "直接跳转",
            Self::Pickup => "拾取同步",
            Self::SoftTakeover => "平滑接管",
            Self::Scaling => "比例缩放",
            Self::RelativeSignedBit => "符号位相对增量",
            Self::RelativeTwosComplement => "补码相对增量",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverConfig {
    pub mode: TakeoverMode,
    pub pickup_tolerance: f64,
    pub soft_takeover_ratio: f64,
    pub relative_step: f64,
}

impl TakeoverConfig {
    pub fn default_for(mode: TakeoverMode) -> Self {
        Self {
            mode,
            pickup_tolerance: 0.02,
            soft_takeover_ratio: 0.35,
            relative_step: 1.0 / 127.0,
        }
    }

    pub fn validate(&self) -> Result<(), ConflictSpecError> {
        if !self.pickup_tolerance.is_finite()
            || self.pickup_tolerance < 0.0
            || self.pickup_tolerance > 0.5
        {
            return Err(ConflictSpecError::InvalidPickupTolerance {
                value: self.pickup_tolerance,
            });
        }
        if !self.soft_takeover_ratio.is_finite()
            || self.soft_takeover_ratio <= 0.0
            || self.soft_takeover_ratio > 1.0
        {
            return Err(ConflictSpecError::InvalidSoftTakeoverRatio {
                value: self.soft_takeover_ratio,
            });
        }
        if !self.relative_step.is_finite() || self.relative_step <= 0.0 || self.relative_step > 1.0
        {
            return Err(ConflictSpecError::InvalidRelativeStep {
                value: self.relative_step,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictPolicy {
    Reject,
    Replace,
    Stack,
    KeepHigherPriority,
    PreferSpecificScope,
}

impl ConflictPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Reject => "拒绝冲突",
            Self::Replace => "替换旧映射",
            Self::Stack => "叠加共存",
            Self::KeepHigherPriority => "保留高优先级",
            Self::PreferSpecificScope => "优先更具体作用域",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnBinding {
    pub binding_id: String,
    pub key: MidiBindingKey,
    pub target: TargetParamId,
    pub scope: MidiScope,
    pub takeover: TakeoverConfig,
    pub locked: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub priority_boost: u16,
    pub revision: u64,
}

impl MidiLearnBinding {
    pub fn validate(&self) -> Result<(), ConflictSpecError> {
        if self.binding_id.trim().is_empty() {
            return Err(ConflictSpecError::EmptyBindingId);
        }
        self.key.validate()?;
        self.target.validate()?;
        self.takeover.validate()?;
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value < 0.0
            || self.max_value > 1.0
            || self.min_value >= self.max_value
        {
            return Err(ConflictSpecError::InvalidValueRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        Ok(())
    }

    pub fn effective_priority(&self) -> (u8, u16, u64) {
        (
            self.scope.priority_rank(),
            self.priority_boost,
            self.revision,
        )
    }

    pub fn map_normalized(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        self.min_value + (self.max_value - self.min_value) * clamped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    SameScopeSameTarget,
    SameScopeDifferentTarget,
    CrossScopeOverlap,
    LockedTargetConflict,
}

impl ConflictKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SameScopeSameTarget => "同作用域同目标重复映射",
            Self::SameScopeDifferentTarget => "同作用域不同目标冲突",
            Self::CrossScopeOverlap => "跨作用域重叠映射",
            Self::LockedTargetConflict => "锁定映射保护冲突",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConflictSpecError {
    EmptyBindingId,
    EmptyPortId,
    EmptyTargetId,
    EmptyParamId,
    DuplicateBindingId {
        binding_id: String,
    },
    BindingNotFound {
        binding_id: String,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidControlNumber {
        kind: MidiMessageKind,
        number: u16,
        max_number: u16,
    },
    InvalidValueRange {
        min_value: f64,
        max_value: f64,
    },
    InvalidPickupTolerance {
        value: f64,
    },
    InvalidSoftTakeoverRatio {
        value: f64,
    },
    InvalidRelativeStep {
        value: f64,
    },
    InvalidNormalizedValue {
        value: f64,
    },
    LockedBindingConflict {
        binding_ids: Vec<String>,
    },
    ConflictRejected {
        kind: ConflictKind,
        binding_ids: Vec<String>,
    },
}

impl fmt::Display for ConflictSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBindingId => write!(f, "映射标识不能为空"),
            Self::EmptyPortId => write!(f, "端口标识不能为空"),
            Self::EmptyTargetId => write!(f, "目标对象标识不能为空"),
            Self::EmptyParamId => write!(f, "参数标识不能为空"),
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "映射标识已存在：{binding_id}")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到指定映射：{binding_id}")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "通道编号超出有效范围（1..=16）：{channel}")
            }
            Self::InvalidControlNumber {
                kind,
                number,
                max_number,
            } => {
                write!(
                    f,
                    "消息类型{}的编号超出范围（0..={max_number}）：{number}",
                    kind.label()
                )
            }
            Self::InvalidValueRange {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "映射值域无效，须满足 0.0 <= 最小值 < 最大值 <= 1.0：[{min_value}, {max_value}]"
                )
            }
            Self::InvalidPickupTolerance { value } => {
                write!(f, "拾取容差超出有效范围（0.0..=0.5）：{value}")
            }
            Self::InvalidSoftTakeoverRatio { value } => {
                write!(f, "平滑接管比例超出有效范围（(0.0, 1.0]）：{value}")
            }
            Self::InvalidRelativeStep { value } => {
                write!(f, "相对步进值超出有效范围（(0.0, 1.0]）：{value}")
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化参数值必须是有限数值：{value}")
            }
            Self::LockedBindingConflict { binding_ids } => {
                write!(
                    f,
                    "存在已锁定的冲突映射，无法覆盖：{}",
                    binding_ids.join("、")
                )
            }
            Self::ConflictRejected { kind, binding_ids } => {
                write!(
                    f,
                    "检测到{}并按策略拒绝，冲突映射：{}",
                    kind.label(),
                    binding_ids.join("、")
                )
            }
        }
    }
}

impl Error for ConflictSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArbitrationOutcome {
    Registered {
        binding_id: String,
        replaced_ids: Vec<String>,
        conflict_kind: Option<ConflictKind>,
    },
    Stacked {
        binding_id: String,
        existing_ids: Vec<String>,
        conflict_kind: ConflictKind,
    },
    Rejected {
        reason: String,
        conflict_kind: ConflictKind,
        blocking_ids: Vec<String>,
    },
    KeptExisting {
        winner_id: String,
        conflict_kind: ConflictKind,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverResult {
    pub next_value: f64,
    pub engaged: bool,
    pub applied: bool,
}

pub fn evaluate_takeover(
    config: &TakeoverConfig,
    current_value: f64,
    incoming_raw: f64,
    previous_raw: Option<f64>,
    engaged: bool,
) -> Result<TakeoverResult, ConflictSpecError> {
    config.validate()?;
    if !current_value.is_finite() {
        return Err(ConflictSpecError::InvalidNormalizedValue {
            value: current_value,
        });
    }
    if !incoming_raw.is_finite() {
        return Err(ConflictSpecError::InvalidNormalizedValue {
            value: incoming_raw,
        });
    }
    if let Some(prev) = previous_raw
        && !prev.is_finite()
    {
        return Err(ConflictSpecError::InvalidNormalizedValue { value: prev });
    }

    let current = current_value.clamp(0.0, 1.0);
    let incoming = incoming_raw.clamp(0.0, 1.0);

    let result = match config.mode {
        TakeoverMode::Jump => TakeoverResult {
            next_value: incoming,
            engaged: true,
            applied: true,
        },
        TakeoverMode::Pickup => {
            if engaged || (incoming - current).abs() <= config.pickup_tolerance {
                TakeoverResult {
                    next_value: incoming,
                    engaged: true,
                    applied: true,
                }
            } else if let Some(prev) = previous_raw {
                let prev_clamped = prev.clamp(0.0, 1.0);
                let crossed = (prev_clamped <= current && incoming >= current)
                    || (prev_clamped >= current && incoming <= current);
                if crossed {
                    TakeoverResult {
                        next_value: incoming,
                        engaged: true,
                        applied: true,
                    }
                } else {
                    TakeoverResult {
                        next_value: current,
                        engaged: false,
                        applied: false,
                    }
                }
            } else {
                TakeoverResult {
                    next_value: current,
                    engaged: false,
                    applied: false,
                }
            }
        }
        TakeoverMode::SoftTakeover => {
            if engaged || (incoming - current).abs() <= config.pickup_tolerance {
                TakeoverResult {
                    next_value: incoming,
                    engaged: true,
                    applied: true,
                }
            } else {
                let blended = current + (incoming - current) * config.soft_takeover_ratio;
                let now_engaged = (blended - incoming).abs() <= config.pickup_tolerance;
                TakeoverResult {
                    next_value: blended.clamp(0.0, 1.0),
                    engaged: now_engaged,
                    applied: true,
                }
            }
        }
        TakeoverMode::Scaling => {
            if engaged {
                TakeoverResult {
                    next_value: incoming,
                    engaged: true,
                    applied: true,
                }
            } else if let Some(prev) = previous_raw {
                let prev_clamped = prev.clamp(0.0, 1.0);
                let raw_delta = incoming - prev_clamped;
                let next_value = if raw_delta >= 0.0 {
                    let denom = (1.0 - prev_clamped).max(f64::EPSILON);
                    current + raw_delta * ((1.0 - current) / denom)
                } else {
                    let denom = prev_clamped.max(f64::EPSILON);
                    current + raw_delta * (current / denom)
                };
                let next_clamped = next_value.clamp(0.0, 1.0);
                let now_engaged = (next_clamped - incoming).abs() <= config.pickup_tolerance;
                TakeoverResult {
                    next_value: next_clamped,
                    engaged: now_engaged,
                    applied: true,
                }
            } else {
                TakeoverResult {
                    next_value: current,
                    engaged: false,
                    applied: false,
                }
            }
        }
        TakeoverMode::RelativeSignedBit => {
            let raw_byte = (incoming * 127.0).round() as i32;
            let delta_steps = if raw_byte >= 64 {
                -(raw_byte - 64)
            } else {
                raw_byte
            };
            let next_value =
                (current + f64::from(delta_steps) * config.relative_step).clamp(0.0, 1.0);
            TakeoverResult {
                next_value,
                engaged: true,
                applied: delta_steps != 0,
            }
        }
        TakeoverMode::RelativeTwosComplement => {
            let raw_byte = (incoming * 127.0).round() as i32;
            let delta_steps = if raw_byte >= 64 {
                raw_byte - 128
            } else {
                raw_byte
            };
            let next_value =
                (current + f64::from(delta_steps) * config.relative_step).clamp(0.0, 1.0);
            TakeoverResult {
                next_value,
                engaged: true,
                applied: delta_steps != 0,
            }
        }
    };

    Ok(result)
}

#[derive(Debug, Clone, Default)]
pub struct MidiLearnRegistry {
    bindings: BTreeMap<String, MidiLearnBinding>,
    by_key: BTreeMap<MidiBindingKey, BTreeSet<String>>,
}

impl MidiLearnRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn get(&self, binding_id: &str) -> Option<&MidiLearnBinding> {
        self.bindings.get(binding_id)
    }

    pub fn detect_conflicts(&self, candidate: &MidiLearnBinding) -> Vec<(String, ConflictKind)> {
        let Some(ids) = self.by_key.get(&candidate.key) else {
            return Vec::new();
        };

        let mut conflicts = Vec::new();
        for id in ids {
            if let Some(existing) = self.bindings.get(id) {
                let kind = if existing.locked {
                    ConflictKind::LockedTargetConflict
                } else if existing.scope == candidate.scope {
                    if existing.target == candidate.target {
                        ConflictKind::SameScopeSameTarget
                    } else {
                        ConflictKind::SameScopeDifferentTarget
                    }
                } else {
                    ConflictKind::CrossScopeOverlap
                };
                conflicts.push((id.clone(), kind));
            }
        }
        conflicts
    }

    pub fn register(
        &mut self,
        binding: MidiLearnBinding,
        policy: ConflictPolicy,
    ) -> Result<ArbitrationOutcome, ConflictSpecError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(ConflictSpecError::DuplicateBindingId {
                binding_id: binding.binding_id,
            });
        }

        let conflicts = self.detect_conflicts(&binding);
        if conflicts.is_empty() {
            let id = binding.binding_id.clone();
            self.insert_raw(binding);
            return Ok(ArbitrationOutcome::Registered {
                binding_id: id,
                replaced_ids: Vec::new(),
                conflict_kind: None,
            });
        }

        let locked_ids: Vec<String> = conflicts
            .iter()
            .filter(|(_, kind)| *kind == ConflictKind::LockedTargetConflict)
            .map(|(id, _)| id.clone())
            .collect();

        let all_ids: Vec<String> = conflicts.iter().map(|(id, _)| id.clone()).collect();
        let primary_kind = if !locked_ids.is_empty() {
            ConflictKind::LockedTargetConflict
        } else if conflicts
            .iter()
            .any(|(_, k)| *k == ConflictKind::SameScopeDifferentTarget)
        {
            ConflictKind::SameScopeDifferentTarget
        } else if conflicts
            .iter()
            .any(|(_, k)| *k == ConflictKind::SameScopeSameTarget)
        {
            ConflictKind::SameScopeSameTarget
        } else {
            ConflictKind::CrossScopeOverlap
        };

        if !locked_ids.is_empty() && policy != ConflictPolicy::Stack {
            let err = ConflictSpecError::LockedBindingConflict {
                binding_ids: locked_ids.clone(),
            };
            return Ok(ArbitrationOutcome::Rejected {
                reason: err.to_string(),
                conflict_kind: ConflictKind::LockedTargetConflict,
                blocking_ids: locked_ids,
            });
        }

        match policy {
            ConflictPolicy::Reject => {
                let err = ConflictSpecError::ConflictRejected {
                    kind: primary_kind,
                    binding_ids: all_ids.clone(),
                };
                Ok(ArbitrationOutcome::Rejected {
                    reason: err.to_string(),
                    conflict_kind: primary_kind,
                    blocking_ids: all_ids,
                })
            }
            ConflictPolicy::Replace => {
                for id in &all_ids {
                    let _ = self.remove(id);
                }
                let new_id = binding.binding_id.clone();
                self.insert_raw(binding);
                Ok(ArbitrationOutcome::Registered {
                    binding_id: new_id,
                    replaced_ids: all_ids,
                    conflict_kind: Some(primary_kind),
                })
            }
            ConflictPolicy::Stack => {
                let new_id = binding.binding_id.clone();
                self.insert_raw(binding);
                Ok(ArbitrationOutcome::Stacked {
                    binding_id: new_id,
                    existing_ids: all_ids,
                    conflict_kind: primary_kind,
                })
            }
            ConflictPolicy::KeepHigherPriority => {
                let candidate_rank = binding.effective_priority();
                let mut best_existing: Option<(String, (u8, u16, u64))> = None;
                for id in &all_ids {
                    if let Some(existing) = self.bindings.get(id) {
                        let rank = existing.effective_priority();
                        match &best_existing {
                            None => best_existing = Some((id.clone(), rank)),
                            Some((_, best_rank)) if rank > *best_rank => {
                                best_existing = Some((id.clone(), rank));
                            }
                            _ => {}
                        }
                    }
                }
                if let Some((winner_id, best_rank)) = best_existing
                    && best_rank >= candidate_rank
                {
                    return Ok(ArbitrationOutcome::KeptExisting {
                        winner_id,
                        conflict_kind: primary_kind,
                    });
                }
                let mut replaced = Vec::new();
                for id in &all_ids {
                    if let Some(existing) = self.bindings.get(id)
                        && existing.effective_priority() < candidate_rank
                    {
                        replaced.push(id.clone());
                    }
                }
                for id in &replaced {
                    let _ = self.remove(id);
                }
                let new_id = binding.binding_id.clone();
                self.insert_raw(binding);
                Ok(ArbitrationOutcome::Registered {
                    binding_id: new_id,
                    replaced_ids: replaced,
                    conflict_kind: Some(primary_kind),
                })
            }
            ConflictPolicy::PreferSpecificScope => {
                let candidate_scope_rank = binding.scope.priority_rank();
                let mut strongest_id: Option<(String, u8)> = None;
                for id in &all_ids {
                    if let Some(existing) = self.bindings.get(id) {
                        let rank = existing.scope.priority_rank();
                        match &strongest_id {
                            None => strongest_id = Some((id.clone(), rank)),
                            Some((_, best_rank)) if rank > *best_rank => {
                                strongest_id = Some((id.clone(), rank));
                            }
                            _ => {}
                        }
                    }
                }
                if let Some((winner_id, best_rank)) = strongest_id
                    && best_rank > candidate_scope_rank
                {
                    return Ok(ArbitrationOutcome::KeptExisting {
                        winner_id,
                        conflict_kind: primary_kind,
                    });
                }
                let mut replaced = Vec::new();
                for id in &all_ids {
                    if let Some(existing) = self.bindings.get(id)
                        && existing.scope.priority_rank() <= candidate_scope_rank
                    {
                        replaced.push(id.clone());
                    }
                }
                for id in &replaced {
                    let _ = self.remove(id);
                }
                let new_id = binding.binding_id.clone();
                self.insert_raw(binding);
                Ok(ArbitrationOutcome::Registered {
                    binding_id: new_id,
                    replaced_ids: replaced,
                    conflict_kind: Some(primary_kind),
                })
            }
        }
    }

    pub fn remove(&mut self, binding_id: &str) -> Result<MidiLearnBinding, ConflictSpecError> {
        let binding =
            self.bindings
                .remove(binding_id)
                .ok_or_else(|| ConflictSpecError::BindingNotFound {
                    binding_id: binding_id.to_owned(),
                })?;
        if let Some(ids) = self.by_key.get_mut(&binding.key) {
            ids.remove(binding_id);
            if ids.is_empty() {
                self.by_key.remove(&binding.key);
            }
        }
        Ok(binding)
    }

    pub fn set_locked(&mut self, binding_id: &str, locked: bool) -> Result<(), ConflictSpecError> {
        let binding = self.bindings.get_mut(binding_id).ok_or_else(|| {
            ConflictSpecError::BindingNotFound {
                binding_id: binding_id.to_owned(),
            }
        })?;
        binding.locked = locked;
        Ok(())
    }

    pub fn resolve_active(
        &self,
        key: &MidiBindingKey,
        scope_filter: Option<MidiScope>,
    ) -> Vec<&MidiLearnBinding> {
        let Some(ids) = self.by_key.get(key) else {
            return Vec::new();
        };
        let mut active: Vec<&MidiLearnBinding> = ids
            .iter()
            .filter_map(|id| self.bindings.get(id))
            .filter(|b| match scope_filter {
                Some(scope) => b.scope.priority_rank() <= scope.priority_rank(),
                None => true,
            })
            .collect();
        active.sort_by(|a, b| {
            b.effective_priority()
                .cmp(&a.effective_priority())
                .then_with(|| a.binding_id.cmp(&b.binding_id))
        });
        active
    }

    fn insert_raw(&mut self, binding: MidiLearnBinding) {
        self.by_key
            .entry(binding.key.clone())
            .or_default()
            .insert(binding.binding_id.clone());
        self.bindings.insert(binding.binding_id.clone(), binding);
    }
}
