use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiKnobPickupMode {
    Jump,
    Pickup,
    Scale,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupState {
    Unlatched,
    Latched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupApproachSide {
    Unknown,
    Below,
    Above,
    Aligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiMappingKey {
    channel: u8,
    cc: u8,
}

impl MidiMappingKey {
    pub fn new(channel: u8, cc: u8) -> Result<Self, PickupValidationError> {
        if channel >= 16 {
            return Err(PickupValidationError::InvalidChannel(channel));
        }
        if cc >= 128 {
            return Err(PickupValidationError::InvalidCcNumber(cc));
        }
        Ok(Self { channel, cc })
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn cc(&self) -> u8 {
        self.cc
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PickupValidationError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidCcByte(u8),
    NonFiniteValue(String),
    ValueOutOfUnitRange(String, f64),
    InvalidConfig(String),
    InvalidParamBounds(f64, f64),
    DuplicateMappingKey(MidiMappingKey),
    DuplicateMappingId(String),
    EmptyMappingId,
    MappingNotFound(MidiMappingKey),
    RelativeModeMismatch,
    InvalidRelativeStepScale(f64),
    JumpGuardExceeded(f64, f64),
}

impl fmt::Display for PickupValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道超出范围（须为 0 至 15）：{}", ch)
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "MIDI CC 编号超出范围（须为 0 至 127）：{}", cc)
            }
            Self::InvalidCcByte(val) => {
                write!(f, "MIDI CC 数据字节超出范围（须为 0 至 127）：{}", val)
            }
            Self::NonFiniteValue(label) => {
                write!(f, "检测到非有限浮点数：{}", label)
            }
            Self::ValueOutOfUnitRange(label, val) => {
                write!(f, "归一化数值 {} 超出 [0.0, 1.0] 范围：{}", label, val)
            }
            Self::InvalidConfig(msg) => {
                write!(f, "拾取与死区迟滞配置无效：{}", msg)
            }
            Self::InvalidParamBounds(min_val, max_val) => {
                write!(
                    f,
                    "参数上下界无效（须满足有限且下界小于上界）：[{}, {}]",
                    min_val, max_val
                )
            }
            Self::DuplicateMappingKey(key) => {
                write!(f, "重复的 MIDI 映射键：通道 {} CC {}", key.channel, key.cc)
            }
            Self::DuplicateMappingId(id) => {
                write!(f, "重复的映射标识符：{}", id)
            }
            Self::EmptyMappingId => {
                write!(f, "映射标识符不能为空")
            }
            Self::MappingNotFound(key) => {
                write!(
                    f,
                    "未找到对应的 MIDI 映射：通道 {} CC {}",
                    key.channel, key.cc
                )
            }
            Self::RelativeModeMismatch => {
                write!(f, "当前映射模式不是相对增量模式，无法执行相对增量输入")
            }
            Self::InvalidRelativeStepScale(scale) => {
                write!(
                    f,
                    "相对增量步长缩放无效（须为有限正数且不超过 0.25）：{}",
                    scale
                )
            }
            Self::JumpGuardExceeded(delta, limit) => {
                write!(f, "防跳变校验拦截：单步变化量 {} 超过上限 {}", delta, limit)
            }
        }
    }
}

impl Error for PickupValidationError {}

#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisConfig {
    pub pickup_tolerance: f64,
    pub deadzone_low: f64,
    pub deadzone_high: f64,
    pub latch_exit_margin: f64,
    pub scale_min_delta: f64,
    pub max_jump_step: f64,
    pub max_audit_entries: usize,
}

impl HysteresisConfig {
    pub fn default_standard() -> Self {
        Self {
            pickup_tolerance: 0.015,
            deadzone_low: 0.005,
            deadzone_high: 0.005,
            latch_exit_margin: 0.02,
            scale_min_delta: 0.0001,
            max_jump_step: 0.15,
            max_audit_entries: 64,
        }
    }

    pub fn validate(&self) -> Result<(), PickupValidationError> {
        ensure_finite("pickup_tolerance", self.pickup_tolerance)?;
        ensure_finite("deadzone_low", self.deadzone_low)?;
        ensure_finite("deadzone_high", self.deadzone_high)?;
        ensure_finite("latch_exit_margin", self.latch_exit_margin)?;
        ensure_finite("scale_min_delta", self.scale_min_delta)?;
        ensure_finite("max_jump_step", self.max_jump_step)?;

        if self.pickup_tolerance <= 0.0 || self.pickup_tolerance > 0.25 {
            return Err(PickupValidationError::InvalidConfig(
                "拾取容差须位于 (0.0, 0.25]".to_string(),
            ));
        }
        if self.deadzone_low < 0.0 || self.deadzone_low >= 0.2 {
            return Err(PickupValidationError::InvalidConfig(
                "底端死区须位于 [0.0, 0.2)".to_string(),
            ));
        }
        if self.deadzone_high < 0.0 || self.deadzone_high >= 0.2 {
            return Err(PickupValidationError::InvalidConfig(
                "顶端死区须位于 [0.0, 0.2)".to_string(),
            ));
        }
        if self.deadzone_low + self.deadzone_high >= 0.5 {
            return Err(PickupValidationError::InvalidConfig(
                "两端死区之和须小于 0.5".to_string(),
            ));
        }
        if self.latch_exit_margin < 0.0 || self.latch_exit_margin > 0.2 {
            return Err(PickupValidationError::InvalidConfig(
                "脱离接管迟滞余量须位于 [0.0, 0.2]".to_string(),
            ));
        }
        if self.scale_min_delta <= 0.0 || self.scale_min_delta > 0.05 {
            return Err(PickupValidationError::InvalidConfig(
                "比例模式最小步进阈值须位于 (0.0, 0.05]".to_string(),
            ));
        }
        if self.max_jump_step <= 0.0 || self.max_jump_step > 1.0 {
            return Err(PickupValidationError::InvalidConfig(
                "防跳变单步上限须位于 (0.0, 1.0]".to_string(),
            ));
        }
        if self.max_audit_entries == 0 {
            return Err(PickupValidationError::InvalidConfig(
                "审计日志容量上限须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

fn ensure_finite(label: &str, value: f64) -> Result<(), PickupValidationError> {
    if !value.is_finite() {
        return Err(PickupValidationError::NonFiniteValue(label.to_string()));
    }
    Ok(())
}

fn ensure_unit(label: &str, value: f64) -> Result<(), PickupValidationError> {
    ensure_finite(label, value)?;
    if !(0.0..=1.0).contains(&value) {
        return Err(PickupValidationError::ValueOutOfUnitRange(
            label.to_string(),
            value,
        ));
    }
    Ok(())
}

fn apply_deadzone(raw_norm: f64, config: &HysteresisConfig) -> (f64, bool) {
    if raw_norm <= config.deadzone_low {
        return (0.0, true);
    }
    if raw_norm >= 1.0 - config.deadzone_high {
        return (1.0, true);
    }
    let span = 1.0 - config.deadzone_low - config.deadzone_high;
    let remapped = ((raw_norm - config.deadzone_low) / span).clamp(0.0, 1.0);
    (remapped, false)
}

pub fn normalize_cc_7bit(
    raw: u8,
    config: &HysteresisConfig,
) -> Result<(f64, bool), PickupValidationError> {
    config.validate()?;
    if raw > 127 {
        return Err(PickupValidationError::InvalidCcByte(raw));
    }
    let norm = f64::from(raw) / 127.0;
    Ok(apply_deadzone(norm, config))
}

pub fn normalize_cc_14bit(
    msb: u8,
    lsb: u8,
    config: &HysteresisConfig,
) -> Result<(f64, bool), PickupValidationError> {
    config.validate()?;
    if msb > 127 {
        return Err(PickupValidationError::InvalidCcByte(msb));
    }
    if lsb > 127 {
        return Err(PickupValidationError::InvalidCcByte(lsb));
    }
    let combined = (u16::from(msb) << 7) | u16::from(lsb);
    let norm = f64::from(combined) / 16383.0;
    Ok(apply_deadzone(norm, config))
}

fn classify_side(hw: f64, target: f64, tolerance: f64) -> PickupApproachSide {
    let diff = hw - target;
    if diff.abs() <= tolerance {
        PickupApproachSide::Aligned
    } else if diff < 0.0 {
        PickupApproachSide::Below
    } else {
        PickupApproachSide::Above
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickupStepOutcome {
    pub accepted: bool,
    pub emitted_norm: f64,
    pub emitted_scaled: f64,
    pub state: PickupState,
    pub crossed_target: bool,
    pub suppressed_by_deadzone: bool,
    pub jump_guard_triggered: bool,
    pub delta_norm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickupMappingSlot {
    pub mapping_id: String,
    pub key: MidiMappingKey,
    pub mode: MidiKnobPickupMode,
    pub param_norm: f64,
    pub last_hw_norm: Option<f64>,
    pub state: PickupState,
    pub approach_side: PickupApproachSide,
    pub min_value: f64,
    pub max_value: f64,
    pub inverted: bool,
    pub scale_anchor_hw: Option<f64>,
    pub scale_anchor_param: Option<f64>,
}

impl PickupMappingSlot {
    pub fn new(
        mapping_id: String,
        key: MidiMappingKey,
        mode: MidiKnobPickupMode,
        initial_param_norm: f64,
        min_value: f64,
        max_value: f64,
        inverted: bool,
    ) -> Result<Self, PickupValidationError> {
        if mapping_id.trim().is_empty() {
            return Err(PickupValidationError::EmptyMappingId);
        }
        ensure_unit("initial_param_norm", initial_param_norm)?;
        ensure_finite("min_value", min_value)?;
        ensure_finite("max_value", max_value)?;
        if min_value >= max_value {
            return Err(PickupValidationError::InvalidParamBounds(
                min_value, max_value,
            ));
        }
        let initial_state = match mode {
            MidiKnobPickupMode::Jump | MidiKnobPickupMode::Relative => PickupState::Latched,
            MidiKnobPickupMode::Pickup | MidiKnobPickupMode::Scale => PickupState::Unlatched,
        };
        Ok(Self {
            mapping_id,
            key,
            mode,
            param_norm: initial_param_norm,
            last_hw_norm: None,
            state: initial_state,
            approach_side: PickupApproachSide::Unknown,
            min_value,
            max_value,
            inverted,
            scale_anchor_hw: None,
            scale_anchor_param: Some(initial_param_norm),
        })
    }

    pub fn scaled_param(&self) -> f64 {
        let effective = if self.inverted {
            1.0 - self.param_norm
        } else {
            self.param_norm
        };
        self.min_value + effective * (self.max_value - self.min_value)
    }

    pub fn set_param_externally(
        &mut self,
        new_norm: f64,
        config: &HysteresisConfig,
    ) -> Result<(), PickupValidationError> {
        config.validate()?;
        ensure_unit("new_norm", new_norm)?;
        self.param_norm = new_norm;
        if matches!(
            self.mode,
            MidiKnobPickupMode::Pickup | MidiKnobPickupMode::Scale
        ) {
            let detach_threshold = config.pickup_tolerance + config.latch_exit_margin;
            if let Some(hw) = self.last_hw_norm {
                if (hw - new_norm).abs() > detach_threshold {
                    self.state = PickupState::Unlatched;
                    self.approach_side = classify_side(hw, new_norm, config.pickup_tolerance);
                    self.scale_anchor_hw = Some(hw);
                    self.scale_anchor_param = Some(new_norm);
                } else {
                    self.approach_side = classify_side(hw, new_norm, config.pickup_tolerance);
                }
            } else {
                self.state = PickupState::Unlatched;
                self.approach_side = PickupApproachSide::Unknown;
                self.scale_anchor_hw = None;
                self.scale_anchor_param = Some(new_norm);
            }
        }
        Ok(())
    }

    pub fn process_normalized(
        &mut self,
        raw_hw_norm: f64,
        hit_deadzone: bool,
        config: &HysteresisConfig,
    ) -> Result<PickupStepOutcome, PickupValidationError> {
        config.validate()?;
        ensure_unit("raw_hw_norm", raw_hw_norm)?;
        let prev_param = self.param_norm;
        let hw = if self.inverted {
            1.0 - raw_hw_norm
        } else {
            raw_hw_norm
        };

        let (mut next_param, crossed, accepted, mut jump_guard) = match self.mode {
            MidiKnobPickupMode::Jump => {
                self.state = PickupState::Latched;
                self.approach_side = PickupApproachSide::Aligned;
                self.last_hw_norm = Some(hw);
                (hw, false, true, false)
            }
            MidiKnobPickupMode::Pickup => self.step_pickup(hw, config),
            MidiKnobPickupMode::Scale => self.step_scale(hw, config),
            MidiKnobPickupMode::Relative => {
                let prev_hw = self.last_hw_norm.unwrap_or(prev_param);
                let delta = hw - prev_hw;
                self.last_hw_norm = Some(hw);
                self.state = PickupState::Latched;
                self.approach_side = PickupApproachSide::Aligned;
                let target = (prev_param + delta).clamp(0.0, 1.0);
                let accepted = (target - prev_param).abs() > 0.0;
                (target, false, accepted, false)
            }
        };

        let raw_delta = next_param - prev_param;
        if !matches!(self.mode, MidiKnobPickupMode::Jump) && raw_delta.abs() > config.max_jump_step
        {
            jump_guard = true;
            let clamped = raw_delta.signum() * config.max_jump_step;
            next_param = (prev_param + clamped).clamp(0.0, 1.0);
        }

        self.param_norm = next_param;
        let final_delta = next_param - prev_param;
        let emitted_scaled = self.scaled_param();

        Ok(PickupStepOutcome {
            accepted,
            emitted_norm: next_param,
            emitted_scaled,
            state: self.state,
            crossed_target: crossed,
            suppressed_by_deadzone: hit_deadzone && final_delta.abs() <= f64::EPSILON,
            jump_guard_triggered: jump_guard,
            delta_norm: final_delta,
        })
    }

    pub fn process_relative_delta(
        &mut self,
        signed_delta: i8,
        step_scale: f64,
        config: &HysteresisConfig,
    ) -> Result<PickupStepOutcome, PickupValidationError> {
        config.validate()?;
        if !matches!(self.mode, MidiKnobPickupMode::Relative) {
            return Err(PickupValidationError::RelativeModeMismatch);
        }
        ensure_finite("step_scale", step_scale)?;
        if step_scale <= 0.0 || step_scale > 0.25 {
            return Err(PickupValidationError::InvalidRelativeStepScale(step_scale));
        }
        let prev_param = self.param_norm;
        let direction = if self.inverted { -1.0 } else { 1.0 };
        let requested_delta = f64::from(signed_delta) * step_scale * direction;
        let mut next_param = (prev_param + requested_delta).clamp(0.0, 1.0);
        let mut jump_guard = false;
        let actual_delta = next_param - prev_param;
        if actual_delta.abs() > config.max_jump_step {
            jump_guard = true;
            next_param =
                (prev_param + actual_delta.signum() * config.max_jump_step).clamp(0.0, 1.0);
        }
        self.param_norm = next_param;
        self.state = PickupState::Latched;
        self.approach_side = PickupApproachSide::Aligned;
        let final_delta = next_param - prev_param;
        Ok(PickupStepOutcome {
            accepted: final_delta.abs() > 0.0,
            emitted_norm: next_param,
            emitted_scaled: self.scaled_param(),
            state: self.state,
            crossed_target: false,
            suppressed_by_deadzone: false,
            jump_guard_triggered: jump_guard,
            delta_norm: final_delta,
        })
    }

    fn step_pickup(&mut self, hw: f64, config: &HysteresisConfig) -> (f64, bool, bool, bool) {
        let target = self.param_norm;
        let tol = config.pickup_tolerance;
        if self.state == PickupState::Latched {
            self.last_hw_norm = Some(hw);
            self.approach_side = PickupApproachSide::Aligned;
            return (hw, false, true, false);
        }

        let current_side = classify_side(hw, target, tol);
        let prev_side = self.approach_side;
        let crossed = matches!(
            (prev_side, current_side),
            (PickupApproachSide::Below, PickupApproachSide::Above)
                | (PickupApproachSide::Above, PickupApproachSide::Below)
        );
        let entered_band = current_side == PickupApproachSide::Aligned;

        self.last_hw_norm = Some(hw);

        if entered_band || crossed {
            self.state = PickupState::Latched;
            self.approach_side = PickupApproachSide::Aligned;
            let snapped = hw;
            (snapped, crossed, true, false)
        } else {
            self.approach_side = current_side;
            (target, false, false, false)
        }
    }

    fn step_scale(&mut self, hw: f64, config: &HysteresisConfig) -> (f64, bool, bool, bool) {
        let target = self.param_norm;
        let tol = config.pickup_tolerance;

        if self.state == PickupState::Latched {
            self.last_hw_norm = Some(hw);
            self.approach_side = PickupApproachSide::Aligned;
            self.scale_anchor_hw = Some(hw);
            self.scale_anchor_param = Some(hw);
            return (hw, false, true, false);
        }

        let (anchor_hw, anchor_param) = match (self.scale_anchor_hw, self.scale_anchor_param) {
            (Some(ah), Some(ap)) => (ah, ap),
            _ => {
                self.last_hw_norm = Some(hw);
                self.scale_anchor_hw = Some(hw);
                self.scale_anchor_param = Some(target);
                let side = classify_side(hw, target, tol);
                if side == PickupApproachSide::Aligned {
                    self.state = PickupState::Latched;
                    self.approach_side = PickupApproachSide::Aligned;
                    return (hw, false, true, false);
                }
                self.approach_side = side;
                return (target, false, false, false);
            }
        };

        let side = classify_side(hw, target, tol);
        if side == PickupApproachSide::Aligned {
            self.last_hw_norm = Some(hw);
            self.state = PickupState::Latched;
            self.approach_side = PickupApproachSide::Aligned;
            self.scale_anchor_hw = Some(hw);
            self.scale_anchor_param = Some(hw);
            return (hw, true, true, false);
        }

        let hw_delta = hw - anchor_hw;
        if hw_delta.abs() < config.scale_min_delta {
            self.last_hw_norm = Some(hw);
            return (target, false, false, false);
        }

        let scaled = if hw_delta > 0.0 {
            let denom = (1.0 - anchor_hw).max(config.scale_min_delta);
            let ratio = (hw - anchor_hw) / denom;
            (anchor_param + ratio * (1.0 - anchor_param)).clamp(0.0, 1.0)
        } else {
            let denom = anchor_hw.max(config.scale_min_delta);
            let ratio = (anchor_hw - hw) / denom;
            (anchor_param - ratio * anchor_param).clamp(0.0, 1.0)
        };

        self.last_hw_norm = Some(hw);
        let crossed = (hw - scaled).abs() <= tol;
        if crossed {
            self.state = PickupState::Latched;
            self.approach_side = PickupApproachSide::Aligned;
            self.scale_anchor_hw = Some(hw);
            self.scale_anchor_param = Some(hw);
            (hw, true, true, false)
        } else {
            self.approach_side = side;
            self.scale_anchor_hw = Some(hw);
            self.scale_anchor_param = Some(scaled);
            (scaled, false, true, false)
        }
    }

    pub fn validate(&self, config: &HysteresisConfig) -> Result<(), PickupValidationError> {
        config.validate()?;
        if self.mapping_id.trim().is_empty() {
            return Err(PickupValidationError::EmptyMappingId);
        }
        ensure_unit("param_norm", self.param_norm)?;
        if let Some(hw) = self.last_hw_norm {
            ensure_unit("last_hw_norm", hw)?;
        }
        if let Some(ah) = self.scale_anchor_hw {
            ensure_unit("scale_anchor_hw", ah)?;
        }
        if let Some(ap) = self.scale_anchor_param {
            ensure_unit("scale_anchor_param", ap)?;
        }
        ensure_finite("min_value", self.min_value)?;
        ensure_finite("max_value", self.max_value)?;
        if self.min_value >= self.max_value {
            return Err(PickupValidationError::InvalidParamBounds(
                self.min_value,
                self.max_value,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickupAuditRecord {
    pub mapping_id: String,
    pub key: MidiMappingKey,
    pub mode: MidiKnobPickupMode,
    pub prev_norm: f64,
    pub next_norm: f64,
    pub accepted: bool,
    pub jump_guard_triggered: bool,
    pub state: PickupState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnPickupRegistry {
    config: HysteresisConfig,
    slots: BTreeMap<MidiMappingKey, PickupMappingSlot>,
    mapping_ids: BTreeSet<String>,
    audit_log: Vec<PickupAuditRecord>,
}

impl MidiLearnPickupRegistry {
    pub fn new(config: HysteresisConfig) -> Result<Self, PickupValidationError> {
        config.validate()?;
        Ok(Self {
            config,
            slots: BTreeMap::new(),
            mapping_ids: BTreeSet::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &HysteresisConfig {
        &self.config
    }

    pub fn register_slot(&mut self, slot: PickupMappingSlot) -> Result<(), PickupValidationError> {
        slot.validate(&self.config)?;
        if self.slots.contains_key(&slot.key) {
            return Err(PickupValidationError::DuplicateMappingKey(slot.key));
        }
        if self.mapping_ids.contains(&slot.mapping_id) {
            return Err(PickupValidationError::DuplicateMappingId(slot.mapping_id));
        }
        self.mapping_ids.insert(slot.mapping_id.clone());
        self.slots.insert(slot.key, slot);
        Ok(())
    }

    pub fn unregister_slot(&mut self, key: &MidiMappingKey) -> Option<PickupMappingSlot> {
        let removed = self.slots.remove(key)?;
        self.mapping_ids.remove(&removed.mapping_id);
        Some(removed)
    }

    pub fn get_slot(&self, key: &MidiMappingKey) -> Option<&PickupMappingSlot> {
        self.slots.get(key)
    }

    pub fn process_cc_7bit(
        &mut self,
        key: &MidiMappingKey,
        raw_cc: u8,
    ) -> Result<PickupStepOutcome, PickupValidationError> {
        let (norm, hit_deadzone) = normalize_cc_7bit(raw_cc, &self.config)?;
        self.apply_normalized(key, norm, hit_deadzone)
    }

    pub fn process_cc_14bit(
        &mut self,
        key: &MidiMappingKey,
        msb: u8,
        lsb: u8,
    ) -> Result<PickupStepOutcome, PickupValidationError> {
        let (norm, hit_deadzone) = normalize_cc_14bit(msb, lsb, &self.config)?;
        self.apply_normalized(key, norm, hit_deadzone)
    }

    pub fn process_relative_cc(
        &mut self,
        key: &MidiMappingKey,
        signed_delta: i8,
        step_scale: f64,
    ) -> Result<PickupStepOutcome, PickupValidationError> {
        let slot = self
            .slots
            .get_mut(key)
            .ok_or(PickupValidationError::MappingNotFound(*key))?;
        let prev = slot.param_norm;
        let outcome = slot.process_relative_delta(signed_delta, step_scale, &self.config)?;
        let record = PickupAuditRecord {
            mapping_id: slot.mapping_id.clone(),
            key: slot.key,
            mode: slot.mode,
            prev_norm: prev,
            next_norm: outcome.emitted_norm,
            accepted: outcome.accepted,
            jump_guard_triggered: outcome.jump_guard_triggered,
            state: outcome.state,
        };
        self.push_audit(record);
        Ok(outcome)
    }

    pub fn notify_external_param_change(
        &mut self,
        key: &MidiMappingKey,
        new_norm: f64,
    ) -> Result<(), PickupValidationError> {
        let slot = self
            .slots
            .get_mut(key)
            .ok_or(PickupValidationError::MappingNotFound(*key))?;
        slot.set_param_externally(new_norm, &self.config)
    }

    pub fn validate_all(&self) -> Result<(), PickupValidationError> {
        self.config.validate()?;
        let mut seen_ids = BTreeSet::new();
        for (key, slot) in &self.slots {
            if key != &slot.key {
                return Err(PickupValidationError::DuplicateMappingKey(*key));
            }
            slot.validate(&self.config)?;
            if !seen_ids.insert(slot.mapping_id.clone()) {
                return Err(PickupValidationError::DuplicateMappingId(
                    slot.mapping_id.clone(),
                ));
            }
        }
        Ok(())
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn latched_count(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| slot.state == PickupState::Latched)
            .count()
    }

    pub fn audit_log(&self) -> &[PickupAuditRecord] {
        &self.audit_log
    }

    fn apply_normalized(
        &mut self,
        key: &MidiMappingKey,
        norm: f64,
        hit_deadzone: bool,
    ) -> Result<PickupStepOutcome, PickupValidationError> {
        let slot = self
            .slots
            .get_mut(key)
            .ok_or(PickupValidationError::MappingNotFound(*key))?;
        let prev = slot.param_norm;
        let outcome = slot.process_normalized(norm, hit_deadzone, &self.config)?;
        let record = PickupAuditRecord {
            mapping_id: slot.mapping_id.clone(),
            key: slot.key,
            mode: slot.mode,
            prev_norm: prev,
            next_norm: outcome.emitted_norm,
            accepted: outcome.accepted,
            jump_guard_triggered: outcome.jump_guard_triggered,
            state: outcome.state,
        };
        self.push_audit(record);
        Ok(outcome)
    }

    fn push_audit(&mut self, record: PickupAuditRecord) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(record);
    }
}

#[cfg(test)]
mod tests;
