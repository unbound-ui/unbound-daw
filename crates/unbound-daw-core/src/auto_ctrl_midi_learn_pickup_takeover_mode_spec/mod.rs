use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverMode {
    Immediate,
    Pickup,
    ValueScaling,
}

impl TakeoverMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "瞬跳",
            Self::Pickup => "拾取",
            Self::ValueScaling => "比例缩放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiResolution {
    SevenBit,
    FourteenBit,
}

impl MidiResolution {
    pub fn max_value(self) -> u16 {
        match self {
            Self::SevenBit => 127,
            Self::FourteenBit => 16_383,
        }
    }

    pub fn normalize(self, raw: u16) -> Result<f64, TakeoverSpecError> {
        let max_val = self.max_value();
        if raw > max_val {
            return Err(TakeoverSpecError::MidiValueOutOfRange { raw, max: max_val });
        }
        Ok(f64::from(raw) / f64::from(max_val))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PickupDirection {
    None,
    MoveUp,
    MoveDown,
}

impl PickupDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "已对齐",
            Self::MoveUp => "请上调旋钮",
            Self::MoveDown => "请下调旋钮",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverState {
    Armed,
    Catching,
    Locked,
}

impl TakeoverState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Armed => "待接管",
            Self::Catching => "追赶中",
            Self::Locked => "已锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TakeoverSpecError {
    InvalidRange { min: f64, max: f64 },
    InvalidTolerance { value: f64 },
    InvalidScalingEpsilon { value: f64 },
    NonFiniteValue { field: &'static str },
    MidiValueOutOfRange { raw: u16, max: u16 },
    ChannelOutOfRange { channel: u8 },
    CcOutOfRange { cc_number: u8 },
    BindingNotFound { binding_id: u64 },
    DuplicateBinding { binding_id: u64 },
    MaxBindingsExceeded { limit: usize },
}

impl fmt::Display for TakeoverSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { min, max } => {
                write!(f, "参数范围无效：最小值 {min} 必须小于最大值 {max}")
            }
            Self::InvalidTolerance { value } => {
                write!(f, "拾取容差无效：{value}，必须位于 (0.0, 0.25] 区间")
            }
            Self::InvalidScalingEpsilon { value } => {
                write!(f, "比例缩放收敛阈值无效：{value}，必须位于 (0.0, 0.1] 区间")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值")
            }
            Self::MidiValueOutOfRange { raw, max } => {
                write!(f, "MIDI 原始值 {raw} 超出允许上限 {max}")
            }
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道号 {channel} 超出 0..=15 范围")
            }
            Self::CcOutOfRange { cc_number } => {
                write!(f, "MIDI CC 编号 {cc_number} 超出 0..=127 范围")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到编号为 {binding_id} 的旋钮映射绑定")
            }
            Self::DuplicateBinding { binding_id } => {
                write!(f, "旋钮映射绑定编号 {binding_id} 已存在")
            }
            Self::MaxBindingsExceeded { limit } => {
                write!(f, "旋钮映射绑定数量已达上限 {limit}")
            }
        }
    }
}

impl Error for TakeoverSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverConfig {
    pub mode: TakeoverMode,
    pub resolution: MidiResolution,
    pub pickup_tolerance: f64,
    pub scaling_epsilon: f64,
    pub range_min: f64,
    pub range_max: f64,
    pub invert: bool,
}

impl TakeoverConfig {
    pub fn default_for_mode(mode: TakeoverMode) -> Self {
        Self {
            mode,
            resolution: MidiResolution::SevenBit,
            pickup_tolerance: 0.015,
            scaling_epsilon: 0.005,
            range_min: 0.0,
            range_max: 1.0,
            invert: false,
        }
    }

    pub fn validate(&self) -> Result<(), TakeoverSpecError> {
        if !self.range_min.is_finite() {
            return Err(TakeoverSpecError::NonFiniteValue { field: "range_min" });
        }
        if !self.range_max.is_finite() {
            return Err(TakeoverSpecError::NonFiniteValue { field: "range_max" });
        }
        if self.range_min >= self.range_max {
            return Err(TakeoverSpecError::InvalidRange {
                min: self.range_min,
                max: self.range_max,
            });
        }
        if !self.pickup_tolerance.is_finite()
            || self.pickup_tolerance <= 0.0
            || self.pickup_tolerance > 0.25
        {
            return Err(TakeoverSpecError::InvalidTolerance {
                value: self.pickup_tolerance,
            });
        }
        if !self.scaling_epsilon.is_finite()
            || self.scaling_epsilon <= 0.0
            || self.scaling_epsilon > 0.1
        {
            return Err(TakeoverSpecError::InvalidScalingEpsilon {
                value: self.scaling_epsilon,
            });
        }
        Ok(())
    }

    pub fn to_domain(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        let mapped = if self.invert { 1.0 - clamped } else { clamped };
        self.range_min + mapped * (self.range_max - self.range_min)
    }

    pub fn from_domain(&self, domain_value: f64) -> Result<f64, TakeoverSpecError> {
        if !domain_value.is_finite() {
            return Err(TakeoverSpecError::NonFiniteValue {
                field: "domain_value",
            });
        }
        let span = self.range_max - self.range_min;
        let raw_norm = ((domain_value - self.range_min) / span).clamp(0.0, 1.0);
        Ok(if self.invert {
            1.0 - raw_norm
        } else {
            raw_norm
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BindingKey {
    pub channel: u8,
    pub cc_number: u8,
    pub parameter_id: u64,
}

impl BindingKey {
    pub fn new(channel: u8, cc_number: u8, parameter_id: u64) -> Result<Self, TakeoverSpecError> {
        if channel > 15 {
            return Err(TakeoverSpecError::ChannelOutOfRange { channel });
        }
        if cc_number > 127 {
            return Err(TakeoverSpecError::CcOutOfRange { cc_number });
        }
        Ok(Self {
            channel,
            cc_number,
            parameter_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverDecision {
    pub binding_id: u64,
    pub applied: bool,
    pub normalized_value: f64,
    pub domain_value: f64,
    pub delta_applied: f64,
    pub state: TakeoverState,
    pub direction: PickupDirection,
    pub jump_prevented: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverBinding {
    pub binding_id: u64,
    pub key: BindingKey,
    pub config: TakeoverConfig,
    pub param_norm: f64,
    pub last_hw_norm: Option<f64>,
    pub state: TakeoverState,
    pub anchor_hw_norm: Option<f64>,
    pub anchor_param_norm: Option<f64>,
    pub events_processed: u64,
    pub jumps_prevented: u64,
    pub takeovers_completed: u64,
}

impl TakeoverBinding {
    pub fn new(
        binding_id: u64,
        key: BindingKey,
        config: TakeoverConfig,
        initial_domain_value: f64,
    ) -> Result<Self, TakeoverSpecError> {
        config.validate()?;
        let param_norm = config.from_domain(initial_domain_value)?;
        let initial_state = match config.mode {
            TakeoverMode::Immediate => TakeoverState::Locked,
            TakeoverMode::Pickup | TakeoverMode::ValueScaling => TakeoverState::Armed,
        };
        Ok(Self {
            binding_id,
            key,
            config,
            param_norm,
            last_hw_norm: None,
            state: initial_state,
            anchor_hw_norm: None,
            anchor_param_norm: None,
            events_processed: 0,
            jumps_prevented: 0,
            takeovers_completed: 0,
        })
    }

    pub fn notify_external_param_change(
        &mut self,
        new_domain_value: f64,
    ) -> Result<(), TakeoverSpecError> {
        let next_norm = self.config.from_domain(new_domain_value)?;
        self.param_norm = next_norm;
        if self.config.mode != TakeoverMode::Immediate {
            self.state = TakeoverState::Armed;
            self.anchor_hw_norm = None;
            self.anchor_param_norm = None;
        }
        Ok(())
    }

    pub fn process_raw_midi(&mut self, raw: u16) -> Result<TakeoverDecision, TakeoverSpecError> {
        let hw_norm = self.config.resolution.normalize(raw)?;
        self.process_normalized_midi(hw_norm)
    }

    pub fn process_normalized_midi(
        &mut self,
        hw_norm: f64,
    ) -> Result<TakeoverDecision, TakeoverSpecError> {
        if !hw_norm.is_finite() {
            return Err(TakeoverSpecError::NonFiniteValue { field: "hw_norm" });
        }
        let target_hw = hw_norm.clamp(0.0, 1.0);
        self.events_processed = self.events_processed.saturating_add(1);

        let decision = match self.config.mode {
            TakeoverMode::Immediate => self.apply_immediate(target_hw),
            TakeoverMode::Pickup => self.apply_pickup(target_hw),
            TakeoverMode::ValueScaling => self.apply_value_scaling(target_hw),
        };
        self.last_hw_norm = Some(target_hw);
        Ok(decision)
    }

    fn apply_immediate(&mut self, target_hw: f64) -> TakeoverDecision {
        let prev = self.param_norm;
        self.param_norm = target_hw;
        self.state = TakeoverState::Locked;
        self.anchor_hw_norm = None;
        self.anchor_param_norm = None;
        TakeoverDecision {
            binding_id: self.binding_id,
            applied: true,
            normalized_value: self.param_norm,
            domain_value: self.config.to_domain(self.param_norm),
            delta_applied: self.param_norm - prev,
            state: self.state,
            direction: PickupDirection::None,
            jump_prevented: false,
        }
    }

    fn apply_pickup(&mut self, target_hw: f64) -> TakeoverDecision {
        if self.state == TakeoverState::Locked {
            return self.apply_immediate(target_hw);
        }

        let diff = target_hw - self.param_norm;
        let within_tol = diff.abs() <= self.config.pickup_tolerance;
        let crossed = match self.last_hw_norm {
            Some(prev_hw) => {
                (prev_hw < self.param_norm && target_hw > self.param_norm)
                    || (prev_hw > self.param_norm && target_hw < self.param_norm)
            }
            None => false,
        };

        if within_tol || crossed {
            let prev = self.param_norm;
            self.param_norm = target_hw;
            self.state = TakeoverState::Locked;
            self.takeovers_completed = self.takeovers_completed.saturating_add(1);
            TakeoverDecision {
                binding_id: self.binding_id,
                applied: true,
                normalized_value: self.param_norm,
                domain_value: self.config.to_domain(self.param_norm),
                delta_applied: self.param_norm - prev,
                state: self.state,
                direction: PickupDirection::None,
                jump_prevented: false,
            }
        } else {
            self.state = TakeoverState::Catching;
            self.jumps_prevented = self.jumps_prevented.saturating_add(1);
            let direction = if target_hw < self.param_norm {
                PickupDirection::MoveUp
            } else {
                PickupDirection::MoveDown
            };
            TakeoverDecision {
                binding_id: self.binding_id,
                applied: false,
                normalized_value: self.param_norm,
                domain_value: self.config.to_domain(self.param_norm),
                delta_applied: 0.0,
                state: self.state,
                direction,
                jump_prevented: true,
            }
        }
    }

    fn apply_value_scaling(&mut self, target_hw: f64) -> TakeoverDecision {
        if self.state == TakeoverState::Locked {
            return self.apply_immediate(target_hw);
        }

        let diff = target_hw - self.param_norm;
        if diff.abs() <= self.config.scaling_epsilon {
            let prev = self.param_norm;
            self.param_norm = target_hw;
            self.state = TakeoverState::Locked;
            self.anchor_hw_norm = None;
            self.anchor_param_norm = None;
            self.takeovers_completed = self.takeovers_completed.saturating_add(1);
            return TakeoverDecision {
                binding_id: self.binding_id,
                applied: true,
                normalized_value: self.param_norm,
                domain_value: self.config.to_domain(self.param_norm),
                delta_applied: self.param_norm - prev,
                state: self.state,
                direction: PickupDirection::None,
                jump_prevented: false,
            };
        }

        let (anchor_hw, anchor_param) = match (self.anchor_hw_norm, self.anchor_param_norm) {
            (Some(hw0), Some(p0)) => (hw0, p0),
            _ => {
                self.anchor_hw_norm = Some(target_hw);
                self.anchor_param_norm = Some(self.param_norm);
                self.state = TakeoverState::Catching;
                self.jumps_prevented = self.jumps_prevented.saturating_add(1);
                let direction = if target_hw < self.param_norm {
                    PickupDirection::MoveUp
                } else {
                    PickupDirection::MoveDown
                };
                return TakeoverDecision {
                    binding_id: self.binding_id,
                    applied: false,
                    normalized_value: self.param_norm,
                    domain_value: self.config.to_domain(self.param_norm),
                    delta_applied: 0.0,
                    state: self.state,
                    direction,
                    jump_prevented: true,
                };
            }
        };

        let scaled_norm = if target_hw > anchor_hw {
            let hw_span = 1.0 - anchor_hw;
            if hw_span > f64::EPSILON {
                let ratio = ((target_hw - anchor_hw) / hw_span).clamp(0.0, 1.0);
                (anchor_param + ratio * (1.0 - anchor_param)).clamp(0.0, 1.0)
            } else {
                target_hw
            }
        } else if target_hw < anchor_hw {
            if anchor_hw > f64::EPSILON {
                let ratio = ((anchor_hw - target_hw) / anchor_hw).clamp(0.0, 1.0);
                (anchor_param - ratio * anchor_param).clamp(0.0, 1.0)
            } else {
                target_hw
            }
        } else {
            anchor_param
        };

        let prev = self.param_norm;
        self.param_norm = scaled_norm;

        let caught_by_proximity =
            (target_hw - self.param_norm).abs() <= self.config.scaling_epsilon;
        let caught_by_cross = (anchor_hw < anchor_param && target_hw >= self.param_norm)
            || (anchor_hw > anchor_param && target_hw <= self.param_norm);

        if caught_by_proximity || caught_by_cross {
            self.param_norm = target_hw;
            self.state = TakeoverState::Locked;
            self.anchor_hw_norm = None;
            self.anchor_param_norm = None;
            self.takeovers_completed = self.takeovers_completed.saturating_add(1);
            TakeoverDecision {
                binding_id: self.binding_id,
                applied: true,
                normalized_value: self.param_norm,
                domain_value: self.config.to_domain(self.param_norm),
                delta_applied: self.param_norm - prev,
                state: self.state,
                direction: PickupDirection::None,
                jump_prevented: false,
            }
        } else {
            self.state = TakeoverState::Catching;
            let direction = if target_hw < self.param_norm {
                PickupDirection::MoveUp
            } else {
                PickupDirection::MoveDown
            };
            TakeoverDecision {
                binding_id: self.binding_id,
                applied: true,
                normalized_value: self.param_norm,
                domain_value: self.config.to_domain(self.param_norm),
                delta_applied: self.param_norm - prev,
                state: self.state,
                direction,
                jump_prevented: true,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeoverAuditSummary {
    pub total_bindings: usize,
    pub armed_bindings: usize,
    pub catching_bindings: usize,
    pub locked_bindings: usize,
    pub total_events: u64,
    pub total_jumps_prevented: u64,
    pub total_takeovers_completed: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverRegistry {
    bindings: BTreeMap<u64, TakeoverBinding>,
    by_cc: BTreeMap<(u8, u8), BTreeSet<u64>>,
    max_bindings: usize,
}

impl TakeoverRegistry {
    pub fn new(max_bindings: usize) -> Self {
        Self {
            bindings: BTreeMap::new(),
            by_cc: BTreeMap::new(),
            max_bindings,
        }
    }

    pub fn register(&mut self, binding: TakeoverBinding) -> Result<(), TakeoverSpecError> {
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(TakeoverSpecError::DuplicateBinding {
                binding_id: binding.binding_id,
            });
        }
        if self.bindings.len() >= self.max_bindings {
            return Err(TakeoverSpecError::MaxBindingsExceeded {
                limit: self.max_bindings,
            });
        }
        let cc_key = (binding.key.channel, binding.key.cc_number);
        let id = binding.binding_id;
        self.bindings.insert(id, binding);
        self.by_cc.entry(cc_key).or_default().insert(id);
        Ok(())
    }

    pub fn unregister(&mut self, binding_id: u64) -> Result<TakeoverBinding, TakeoverSpecError> {
        let removed = self
            .bindings
            .remove(&binding_id)
            .ok_or(TakeoverSpecError::BindingNotFound { binding_id })?;
        let cc_key = (removed.key.channel, removed.key.cc_number);
        if let Some(ids) = self.by_cc.get_mut(&cc_key) {
            ids.remove(&binding_id);
            if ids.is_empty() {
                self.by_cc.remove(&cc_key);
            }
        }
        Ok(removed)
    }

    pub fn get(&self, binding_id: u64) -> Option<&TakeoverBinding> {
        self.bindings.get(&binding_id)
    }

    pub fn get_mut(&mut self, binding_id: u64) -> Option<&mut TakeoverBinding> {
        self.bindings.get_mut(&binding_id)
    }

    pub fn notify_param_change(
        &mut self,
        binding_id: u64,
        new_domain_value: f64,
    ) -> Result<(), TakeoverSpecError> {
        let binding = self
            .bindings
            .get_mut(&binding_id)
            .ok_or(TakeoverSpecError::BindingNotFound { binding_id })?;
        binding.notify_external_param_change(new_domain_value)
    }

    pub fn route_cc(
        &mut self,
        channel: u8,
        cc_number: u8,
        raw: u16,
    ) -> Result<Vec<TakeoverDecision>, TakeoverSpecError> {
        if channel > 15 {
            return Err(TakeoverSpecError::ChannelOutOfRange { channel });
        }
        if cc_number > 127 {
            return Err(TakeoverSpecError::CcOutOfRange { cc_number });
        }
        let ids: Vec<u64> = self
            .by_cc
            .get(&(channel, cc_number))
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();
        let mut decisions = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(binding) = self.bindings.get_mut(&id) {
                decisions.push(binding.process_raw_midi(raw)?);
            }
        }
        Ok(decisions)
    }

    pub fn audit_summary(&self) -> TakeoverAuditSummary {
        let mut armed_bindings = 0;
        let mut catching_bindings = 0;
        let mut locked_bindings = 0;
        let mut total_events = 0u64;
        let mut total_jumps_prevented = 0u64;
        let mut total_takeovers_completed = 0u64;

        for binding in self.bindings.values() {
            match binding.state {
                TakeoverState::Armed => armed_bindings += 1,
                TakeoverState::Catching => catching_bindings += 1,
                TakeoverState::Locked => locked_bindings += 1,
            }
            total_events = total_events.saturating_add(binding.events_processed);
            total_jumps_prevented = total_jumps_prevented.saturating_add(binding.jumps_prevented);
            total_takeovers_completed =
                total_takeovers_completed.saturating_add(binding.takeovers_completed);
        }

        TakeoverAuditSummary {
            total_bindings: self.bindings.len(),
            armed_bindings,
            catching_bindings,
            locked_bindings,
            total_events,
            total_jumps_prevented,
            total_takeovers_completed,
        }
    }
}

#[cfg(test)]
mod tests;
