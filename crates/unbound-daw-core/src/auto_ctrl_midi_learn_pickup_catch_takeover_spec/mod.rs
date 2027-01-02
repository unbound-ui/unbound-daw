use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverMode {
    Pickup,
    ValueScaling,
    ImmediateJump,
    RelativeSigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossingDirection {
    BelowTarget,
    AboveTarget,
    Matched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PickupPhase {
    Idle,
    Disengaged,
    Scaling,
    SlewLimiting,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HardwareResolution {
    SevenBit,
    FourteenBit,
}

impl HardwareResolution {
    pub fn max_raw(self) -> u16 {
        match self {
            Self::SevenBit => 127,
            Self::FourteenBit => 16_383,
        }
    }

    pub fn normalize(self, raw: u16) -> Result<f64, TakeoverSpecError> {
        let limit = self.max_raw();
        if raw > limit {
            return Err(TakeoverSpecError::InvalidRawValue {
                value: raw,
                max: limit,
            });
        }
        Ok(f64::from(raw) / f64::from(limit))
    }

    pub fn quantize(self, normalized: f64) -> Result<u16, TakeoverSpecError> {
        let valid = validate_unit_value(normalized)?;
        let limit = f64::from(self.max_raw());
        let rounded = (valid * limit).round();
        let clamped = rounded.clamp(0.0, limit);
        Ok(clamped as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ControlBindingId {
    pub channel: u8,
    pub cc_number: u16,
    pub target_param_id: u32,
}

impl ControlBindingId {
    pub fn new(
        channel: u8,
        cc_number: u16,
        target_param_id: u32,
    ) -> Result<Self, TakeoverSpecError> {
        if channel > 15 {
            return Err(TakeoverSpecError::InvalidMidiChannel(channel));
        }
        if cc_number > 16_383 {
            return Err(TakeoverSpecError::InvalidCcNumber(cc_number));
        }
        Ok(Self {
            channel,
            cc_number,
            target_param_id,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverConfig {
    pub mode: TakeoverMode,
    pub resolution: HardwareResolution,
    pub pickup_tolerance: f64,
    pub unlock_drift: f64,
    pub jump_guard_threshold: f64,
    pub max_jump_step: f64,
    pub relative_sensitivity: f64,
    pub deadzone_low: f64,
    pub deadzone_high: f64,
    pub invert_polarity: bool,
}

impl Default for TakeoverConfig {
    fn default() -> Self {
        Self {
            mode: TakeoverMode::Pickup,
            resolution: HardwareResolution::SevenBit,
            pickup_tolerance: 0.015,
            unlock_drift: 0.04,
            jump_guard_threshold: 0.15,
            max_jump_step: 0.08,
            relative_sensitivity: 1.0,
            deadzone_low: 0.0,
            deadzone_high: 0.0,
            invert_polarity: false,
        }
    }
}

impl TakeoverConfig {
    pub fn validate(&self) -> Result<(), TakeoverSpecError> {
        if !self.pickup_tolerance.is_finite()
            || self.pickup_tolerance <= 0.0
            || self.pickup_tolerance > 0.25
        {
            return Err(TakeoverSpecError::InvalidTolerance(self.pickup_tolerance));
        }
        if !self.unlock_drift.is_finite() || self.unlock_drift < 0.0 || self.unlock_drift > 1.0 {
            return Err(TakeoverSpecError::InvalidThreshold(self.unlock_drift));
        }
        if !self.jump_guard_threshold.is_finite()
            || self.jump_guard_threshold <= 0.0
            || self.jump_guard_threshold > 1.0
        {
            return Err(TakeoverSpecError::InvalidThreshold(
                self.jump_guard_threshold,
            ));
        }
        if !self.max_jump_step.is_finite() || self.max_jump_step <= 0.0 || self.max_jump_step > 1.0
        {
            return Err(TakeoverSpecError::InvalidThreshold(self.max_jump_step));
        }
        if !self.relative_sensitivity.is_finite()
            || self.relative_sensitivity <= 0.0
            || self.relative_sensitivity > 4.0
        {
            return Err(TakeoverSpecError::InvalidSensitivity(
                self.relative_sensitivity,
            ));
        }
        if !self.deadzone_low.is_finite()
            || !self.deadzone_high.is_finite()
            || self.deadzone_low < 0.0
            || self.deadzone_high < 0.0
            || self.deadzone_low > 0.2
            || self.deadzone_high > 0.2
            || self.deadzone_low + self.deadzone_high >= 0.9
        {
            return Err(TakeoverSpecError::InvalidDeadzone {
                low: self.deadzone_low,
                high: self.deadzone_high,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TakeoverSpecError {
    InvalidNormalizedValue(f64),
    InvalidRawValue { value: u16, max: u16 },
    InvalidMidiChannel(u8),
    InvalidCcNumber(u16),
    InvalidTolerance(f64),
    InvalidThreshold(f64),
    InvalidSensitivity(f64),
    InvalidDeadzone { low: f64, high: f64 },
    UnknownBinding(ControlBindingId),
    DuplicateBinding(ControlBindingId),
    InvalidTimestamp { current_ms: u64, previous_ms: u64 },
}

impl fmt::Display for TakeoverSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNormalizedValue(v) => {
                write!(f, "归一化参数值无效：{v}，必须为 0.0 到 1.0 之间的有限数值")
            }
            Self::InvalidRawValue { value, max } => {
                write!(f, "硬件原始值越界：{value}，当前分辨率上限为 {max}")
            }
            Self::InvalidMidiChannel(ch) => {
                write!(f, "控制器通道号无效：{ch}，必须在 0 到 15 之间")
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "控制器编号无效：{cc}，必须在 0 到 16383 之间")
            }
            Self::InvalidTolerance(v) => {
                write!(f, "拾取容差无效：{v}，必须大于 0.0 且不超过 0.25")
            }
            Self::InvalidThreshold(v) => {
                write!(f, "防突变或解锁阈值无效：{v}，必须位于合法区间内")
            }
            Self::InvalidSensitivity(v) => {
                write!(f, "相对模式灵敏度无效：{v}，必须大于 0.0 且不超过 4.0")
            }
            Self::InvalidDeadzone { low, high } => {
                write!(f, "死区配置无效：下限 {low}，上限 {high}，总和必须小于 0.9")
            }
            Self::UnknownBinding(id) => {
                write!(
                    f,
                    "未找到控制器绑定：通道 {} 编号 {} 目标参数 {}",
                    id.channel, id.cc_number, id.target_param_id
                )
            }
            Self::DuplicateBinding(id) => {
                write!(
                    f,
                    "控制器绑定已存在：通道 {} 编号 {} 目标参数 {}",
                    id.channel, id.cc_number, id.target_param_id
                )
            }
            Self::InvalidTimestamp {
                current_ms,
                previous_ms,
            } => {
                write!(
                    f,
                    "事件时间戳倒退：当前 {current_ms} 毫秒小于上次 {previous_ms} 毫秒"
                )
            }
        }
    }
}

impl Error for TakeoverSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverInputOutcome {
    Applied,
    SuppressedWaitingPickup,
    AppliedScaled,
    AppliedSlewLimited,
    IgnoredNoChange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverStepReport {
    pub binding: ControlBindingId,
    pub output_param_value: f64,
    pub previous_param_value: f64,
    pub hardware_normalized: f64,
    pub delta_applied: f64,
    pub phase: PickupPhase,
    pub crossing_hint: CrossingDirection,
    pub outcome: TakeoverInputOutcome,
    pub jump_guarded: bool,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelAuditSnapshot {
    pub mode: TakeoverMode,
    pub phase: PickupPhase,
    pub param_value: f64,
    pub last_hardware: Option<f64>,
    pub crossing_hint: CrossingDirection,
    pub external_updates: u64,
    pub suppressed_events: u64,
    pub locked_events: u64,
    pub jump_guard_events: u64,
    pub scaling_events: u64,
    pub pickup_catch_events: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlChannelState {
    config: TakeoverConfig,
    param_value: f64,
    last_hardware: Option<f64>,
    phase: PickupPhase,
    last_timestamp_ms: u64,
    external_updates: u64,
    suppressed_events: u64,
    locked_events: u64,
    jump_guard_events: u64,
    scaling_events: u64,
    pickup_catch_events: u64,
}

impl ControlChannelState {
    pub fn new(config: TakeoverConfig, initial_param: f64) -> Result<Self, TakeoverSpecError> {
        config.validate()?;
        let valid_param = validate_unit_value(initial_param)?;
        Ok(Self {
            config,
            param_value: valid_param,
            last_hardware: None,
            phase: PickupPhase::Idle,
            last_timestamp_ms: 0,
            external_updates: 0,
            suppressed_events: 0,
            locked_events: 0,
            jump_guard_events: 0,
            scaling_events: 0,
            pickup_catch_events: 0,
        })
    }

    pub fn config(&self) -> TakeoverConfig {
        self.config
    }

    pub fn phase(&self) -> PickupPhase {
        self.phase
    }

    pub fn param_value(&self) -> f64 {
        self.param_value
    }

    pub fn last_hardware(&self) -> Option<f64> {
        self.last_hardware
    }

    pub fn crossing_direction(&self, hw: f64) -> CrossingDirection {
        let diff = hw - self.param_value;
        if diff.abs() <= self.config.pickup_tolerance {
            CrossingDirection::Matched
        } else if diff < 0.0 {
            CrossingDirection::BelowTarget
        } else {
            CrossingDirection::AboveTarget
        }
    }

    pub fn map_hardware_value(&self, raw_norm: f64) -> f64 {
        let polarized = if self.config.invert_polarity {
            1.0 - raw_norm
        } else {
            raw_norm
        };
        let low = self.config.deadzone_low;
        let high_edge = 1.0 - self.config.deadzone_high;
        if polarized <= low {
            0.0
        } else if polarized >= high_edge {
            1.0
        } else {
            let span = high_edge - low;
            ((polarized - low) / span).clamp(0.0, 1.0)
        }
    }

    pub fn switch_mode(&mut self, mode: TakeoverMode) {
        if self.config.mode != mode {
            self.config.mode = mode;
            if let Some(hw) = self.last_hardware {
                if (hw - self.param_value).abs() > self.config.pickup_tolerance {
                    self.phase = PickupPhase::Disengaged;
                } else {
                    self.phase = PickupPhase::Locked;
                }
            } else {
                self.phase = PickupPhase::Idle;
            }
        }
    }

    pub fn reset_lock(&mut self) {
        self.phase = match self.last_hardware {
            Some(_) => PickupPhase::Disengaged,
            None => PickupPhase::Idle,
        };
    }

    pub fn notify_external_param_change(
        &mut self,
        new_param: f64,
        timestamp_ms: u64,
    ) -> Result<bool, TakeoverSpecError> {
        self.check_timestamp(timestamp_ms)?;
        let valid_param = validate_unit_value(new_param)?;
        self.param_value = valid_param;
        self.last_timestamp_ms = timestamp_ms;
        self.external_updates = self.external_updates.saturating_add(1);
        let mut unlocked = false;
        if let Some(hw) = self.last_hardware {
            let diff = (valid_param - hw).abs();
            if self.config.mode != TakeoverMode::RelativeSigned && diff > self.config.unlock_drift {
                if self.phase == PickupPhase::Locked {
                    unlocked = true;
                }
                self.phase = PickupPhase::Disengaged;
            }
        }
        Ok(unlocked)
    }

    pub fn process_raw(
        &mut self,
        binding: ControlBindingId,
        raw: u16,
        timestamp_ms: u64,
    ) -> Result<TakeoverStepReport, TakeoverSpecError> {
        let norm = self.config.resolution.normalize(raw)?;
        self.process_normalized(binding, norm, timestamp_ms)
    }

    pub fn process_normalized(
        &mut self,
        binding: ControlBindingId,
        raw_norm: f64,
        timestamp_ms: u64,
    ) -> Result<TakeoverStepReport, TakeoverSpecError> {
        self.check_timestamp(timestamp_ms)?;
        let valid_raw = validate_unit_value(raw_norm)?;
        let hw = self.map_hardware_value(valid_raw);
        let previous_param = self.param_value;
        let previous_hw = self.last_hardware;

        let report = match self.config.mode {
            TakeoverMode::Pickup => {
                self.step_pickup(binding, hw, previous_hw, previous_param, timestamp_ms)
            }
            TakeoverMode::ValueScaling => {
                self.step_value_scaling(binding, hw, previous_hw, previous_param, timestamp_ms)
            }
            TakeoverMode::ImmediateJump => {
                self.step_immediate_jump(binding, hw, previous_param, timestamp_ms)
            }
            TakeoverMode::RelativeSigned => {
                self.step_relative(binding, hw, previous_hw, previous_param, timestamp_ms)
            }
        };

        self.last_hardware = Some(hw);
        self.last_timestamp_ms = timestamp_ms;
        Ok(report)
    }

    pub fn snapshot(&self) -> ChannelAuditSnapshot {
        let crossing_hint = match self.last_hardware {
            Some(hw) => self.crossing_direction(hw),
            None => CrossingDirection::Matched,
        };
        ChannelAuditSnapshot {
            mode: self.config.mode,
            phase: self.phase,
            param_value: self.param_value,
            last_hardware: self.last_hardware,
            crossing_hint,
            external_updates: self.external_updates,
            suppressed_events: self.suppressed_events,
            locked_events: self.locked_events,
            jump_guard_events: self.jump_guard_events,
            scaling_events: self.scaling_events,
            pickup_catch_events: self.pickup_catch_events,
        }
    }

    fn check_timestamp(&self, timestamp_ms: u64) -> Result<(), TakeoverSpecError> {
        if timestamp_ms < self.last_timestamp_ms {
            return Err(TakeoverSpecError::InvalidTimestamp {
                current_ms: timestamp_ms,
                previous_ms: self.last_timestamp_ms,
            });
        }
        Ok(())
    }

    fn step_pickup(
        &mut self,
        binding: ControlBindingId,
        hw: f64,
        previous_hw: Option<f64>,
        previous_param: f64,
        timestamp_ms: u64,
    ) -> TakeoverStepReport {
        if self.phase == PickupPhase::Locked {
            let delta = hw - previous_param;
            self.param_value = hw;
            self.locked_events = self.locked_events.saturating_add(1);
            let outcome = if delta.abs() <= f64::EPSILON {
                TakeoverInputOutcome::IgnoredNoChange
            } else {
                TakeoverInputOutcome::Applied
            };
            return TakeoverStepReport {
                binding,
                output_param_value: hw,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: delta,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        let within_tol = (hw - previous_param).abs() <= self.config.pickup_tolerance;
        let crossed = match previous_hw {
            Some(prev) => {
                (prev < previous_param && hw >= previous_param)
                    || (prev > previous_param && hw <= previous_param)
            }
            None => false,
        };

        if within_tol || crossed {
            self.phase = PickupPhase::Locked;
            self.param_value = hw;
            self.pickup_catch_events = self.pickup_catch_events.saturating_add(1);
            self.locked_events = self.locked_events.saturating_add(1);
            return TakeoverStepReport {
                binding,
                output_param_value: hw,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: hw - previous_param,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome: TakeoverInputOutcome::Applied,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        self.phase = PickupPhase::Disengaged;
        self.suppressed_events = self.suppressed_events.saturating_add(1);
        TakeoverStepReport {
            binding,
            output_param_value: previous_param,
            previous_param_value: previous_param,
            hardware_normalized: hw,
            delta_applied: 0.0,
            phase: PickupPhase::Disengaged,
            crossing_hint: self.crossing_direction(hw),
            outcome: TakeoverInputOutcome::SuppressedWaitingPickup,
            jump_guarded: false,
            timestamp_ms,
        }
    }

    fn step_value_scaling(
        &mut self,
        binding: ControlBindingId,
        hw: f64,
        previous_hw: Option<f64>,
        previous_param: f64,
        timestamp_ms: u64,
    ) -> TakeoverStepReport {
        if self.phase == PickupPhase::Locked {
            let delta = hw - previous_param;
            self.param_value = hw;
            self.locked_events = self.locked_events.saturating_add(1);
            let outcome = if delta.abs() <= f64::EPSILON {
                TakeoverInputOutcome::IgnoredNoChange
            } else {
                TakeoverInputOutcome::Applied
            };
            return TakeoverStepReport {
                binding,
                output_param_value: hw,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: delta,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        if (hw - previous_param).abs() <= self.config.pickup_tolerance {
            self.phase = PickupPhase::Locked;
            self.param_value = hw;
            self.pickup_catch_events = self.pickup_catch_events.saturating_add(1);
            self.locked_events = self.locked_events.saturating_add(1);
            return TakeoverStepReport {
                binding,
                output_param_value: hw,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: hw - previous_param,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome: TakeoverInputOutcome::Applied,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        let Some(prev_hw) = previous_hw else {
            self.phase = PickupPhase::Scaling;
            self.suppressed_events = self.suppressed_events.saturating_add(1);
            return TakeoverStepReport {
                binding,
                output_param_value: previous_param,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: 0.0,
                phase: PickupPhase::Scaling,
                crossing_hint: self.crossing_direction(hw),
                outcome: TakeoverInputOutcome::SuppressedWaitingPickup,
                jump_guarded: false,
                timestamp_ms,
            };
        };

        let hw_delta = hw - prev_hw;
        if hw_delta.abs() <= f64::EPSILON {
            return TakeoverStepReport {
                binding,
                output_param_value: previous_param,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: 0.0,
                phase: PickupPhase::Scaling,
                crossing_hint: self.crossing_direction(hw),
                outcome: TakeoverInputOutcome::IgnoredNoChange,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        let next_param = if hw_delta > 0.0 {
            let denom = (1.0 - prev_hw).max(0.000_001);
            let ratio = (hw_delta / denom).clamp(0.0, 1.0);
            (previous_param + ratio * (1.0 - previous_param)).clamp(0.0, 1.0)
        } else {
            let denom = prev_hw.max(0.000_001);
            let ratio = ((-hw_delta) / denom).clamp(0.0, 1.0);
            (previous_param - ratio * previous_param).clamp(0.0, 1.0)
        };

        self.param_value = next_param;
        self.scaling_events = self.scaling_events.saturating_add(1);
        let converged = (hw - next_param).abs() <= self.config.pickup_tolerance;
        if converged {
            self.param_value = hw;
            self.phase = PickupPhase::Locked;
            self.pickup_catch_events = self.pickup_catch_events.saturating_add(1);
            self.locked_events = self.locked_events.saturating_add(1);
        } else {
            self.phase = PickupPhase::Scaling;
        }

        TakeoverStepReport {
            binding,
            output_param_value: self.param_value,
            previous_param_value: previous_param,
            hardware_normalized: hw,
            delta_applied: self.param_value - previous_param,
            phase: self.phase,
            crossing_hint: self.crossing_direction(hw),
            outcome: TakeoverInputOutcome::AppliedScaled,
            jump_guarded: false,
            timestamp_ms,
        }
    }

    fn step_immediate_jump(
        &mut self,
        binding: ControlBindingId,
        hw: f64,
        previous_param: f64,
        timestamp_ms: u64,
    ) -> TakeoverStepReport {
        let diff = hw - previous_param;
        let abs_diff = diff.abs();
        if abs_diff <= f64::EPSILON {
            self.phase = PickupPhase::Locked;
            return TakeoverStepReport {
                binding,
                output_param_value: previous_param,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: 0.0,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome: TakeoverInputOutcome::IgnoredNoChange,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        if abs_diff > self.config.jump_guard_threshold && abs_diff > self.config.max_jump_step {
            let step = diff.signum() * self.config.max_jump_step;
            let next_param = (previous_param + step).clamp(0.0, 1.0);
            self.param_value = next_param;
            self.phase = PickupPhase::SlewLimiting;
            self.jump_guard_events = self.jump_guard_events.saturating_add(1);
            return TakeoverStepReport {
                binding,
                output_param_value: next_param,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: next_param - previous_param,
                phase: PickupPhase::SlewLimiting,
                crossing_hint: self.crossing_direction(hw),
                outcome: TakeoverInputOutcome::AppliedSlewLimited,
                jump_guarded: true,
                timestamp_ms,
            };
        }

        self.param_value = hw;
        self.phase = PickupPhase::Locked;
        self.locked_events = self.locked_events.saturating_add(1);
        TakeoverStepReport {
            binding,
            output_param_value: hw,
            previous_param_value: previous_param,
            hardware_normalized: hw,
            delta_applied: diff,
            phase: PickupPhase::Locked,
            crossing_hint: CrossingDirection::Matched,
            outcome: TakeoverInputOutcome::Applied,
            jump_guarded: false,
            timestamp_ms,
        }
    }

    fn step_relative(
        &mut self,
        binding: ControlBindingId,
        hw: f64,
        previous_hw: Option<f64>,
        previous_param: f64,
        timestamp_ms: u64,
    ) -> TakeoverStepReport {
        let Some(prev_hw) = previous_hw else {
            self.phase = PickupPhase::Locked;
            return TakeoverStepReport {
                binding,
                output_param_value: previous_param,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: 0.0,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome: TakeoverInputOutcome::IgnoredNoChange,
                jump_guarded: false,
                timestamp_ms,
            };
        };

        let raw_delta = hw - prev_hw;
        if raw_delta.abs() <= f64::EPSILON {
            self.phase = PickupPhase::Locked;
            return TakeoverStepReport {
                binding,
                output_param_value: previous_param,
                previous_param_value: previous_param,
                hardware_normalized: hw,
                delta_applied: 0.0,
                phase: PickupPhase::Locked,
                crossing_hint: CrossingDirection::Matched,
                outcome: TakeoverInputOutcome::IgnoredNoChange,
                jump_guarded: false,
                timestamp_ms,
            };
        }

        let next_param =
            (previous_param + raw_delta * self.config.relative_sensitivity).clamp(0.0, 1.0);
        self.param_value = next_param;
        self.phase = PickupPhase::Locked;
        self.locked_events = self.locked_events.saturating_add(1);
        TakeoverStepReport {
            binding,
            output_param_value: next_param,
            previous_param_value: previous_param,
            hardware_normalized: hw,
            delta_applied: next_param - previous_param,
            phase: PickupPhase::Locked,
            crossing_hint: CrossingDirection::Matched,
            outcome: TakeoverInputOutcome::Applied,
            jump_guarded: false,
            timestamp_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankSummary {
    pub total_bindings: usize,
    pub locked_count: usize,
    pub disengaged_count: usize,
    pub scaling_count: usize,
    pub slew_limiting_count: usize,
    pub idle_count: usize,
    pub total_suppressed_events: u64,
    pub total_jump_guard_events: u64,
    pub total_pickup_catch_events: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverBank {
    bindings: BTreeMap<ControlBindingId, ControlChannelState>,
    locked_set: BTreeSet<ControlBindingId>,
    audit_log: Vec<TakeoverStepReport>,
    max_audit_entries: usize,
}

impl TakeoverBank {
    pub fn new(max_audit_entries: usize) -> Self {
        Self {
            bindings: BTreeMap::new(),
            locked_set: BTreeSet::new(),
            audit_log: Vec::new(),
            max_audit_entries,
        }
    }

    pub fn register(
        &mut self,
        binding: ControlBindingId,
        config: TakeoverConfig,
        initial_param: f64,
    ) -> Result<(), TakeoverSpecError> {
        if self.bindings.contains_key(&binding) {
            return Err(TakeoverSpecError::DuplicateBinding(binding));
        }
        let state = ControlChannelState::new(config, initial_param)?;
        self.bindings.insert(binding, state);
        Ok(())
    }

    pub fn remove(&mut self, binding: ControlBindingId) -> Result<(), TakeoverSpecError> {
        if self.bindings.remove(&binding).is_none() {
            return Err(TakeoverSpecError::UnknownBinding(binding));
        }
        self.locked_set.remove(&binding);
        Ok(())
    }

    pub fn get(&self, binding: ControlBindingId) -> Option<&ControlChannelState> {
        self.bindings.get(&binding)
    }

    pub fn locked_bindings(&self) -> &BTreeSet<ControlBindingId> {
        &self.locked_set
    }

    pub fn audit_log(&self) -> &[TakeoverStepReport] {
        &self.audit_log
    }

    pub fn process_raw(
        &mut self,
        binding: ControlBindingId,
        raw: u16,
        timestamp_ms: u64,
    ) -> Result<TakeoverStepReport, TakeoverSpecError> {
        let state = self
            .bindings
            .get_mut(&binding)
            .ok_or(TakeoverSpecError::UnknownBinding(binding))?;
        let report = state.process_raw(binding, raw, timestamp_ms)?;
        if report.phase == PickupPhase::Locked {
            self.locked_set.insert(binding);
        } else {
            self.locked_set.remove(&binding);
        }
        self.record_audit(report);
        Ok(report)
    }

    pub fn process_batch_raw(
        &mut self,
        events: &[(ControlBindingId, u16, u64)],
    ) -> Result<Vec<TakeoverStepReport>, TakeoverSpecError> {
        let mut reports = Vec::with_capacity(events.len());
        for &(binding, raw, timestamp_ms) in events {
            reports.push(self.process_raw(binding, raw, timestamp_ms)?);
        }
        Ok(reports)
    }

    pub fn notify_external_param_change(
        &mut self,
        binding: ControlBindingId,
        new_param: f64,
        timestamp_ms: u64,
    ) -> Result<bool, TakeoverSpecError> {
        let state = self
            .bindings
            .get_mut(&binding)
            .ok_or(TakeoverSpecError::UnknownBinding(binding))?;
        let unlocked = state.notify_external_param_change(new_param, timestamp_ms)?;
        if state.phase() == PickupPhase::Locked {
            self.locked_set.insert(binding);
        } else {
            self.locked_set.remove(&binding);
        }
        Ok(unlocked)
    }

    pub fn summary(&self) -> BankSummary {
        let mut locked_count = 0usize;
        let mut disengaged_count = 0usize;
        let mut scaling_count = 0usize;
        let mut slew_limiting_count = 0usize;
        let mut idle_count = 0usize;
        let mut total_suppressed_events = 0u64;
        let mut total_jump_guard_events = 0u64;
        let mut total_pickup_catch_events = 0u64;

        for state in self.bindings.values() {
            match state.phase {
                PickupPhase::Locked => locked_count += 1,
                PickupPhase::Disengaged => disengaged_count += 1,
                PickupPhase::Scaling => scaling_count += 1,
                PickupPhase::SlewLimiting => slew_limiting_count += 1,
                PickupPhase::Idle => idle_count += 1,
            }
            total_suppressed_events =
                total_suppressed_events.saturating_add(state.suppressed_events);
            total_jump_guard_events =
                total_jump_guard_events.saturating_add(state.jump_guard_events);
            total_pickup_catch_events =
                total_pickup_catch_events.saturating_add(state.pickup_catch_events);
        }

        BankSummary {
            total_bindings: self.bindings.len(),
            locked_count,
            disengaged_count,
            scaling_count,
            slew_limiting_count,
            idle_count,
            total_suppressed_events,
            total_jump_guard_events,
            total_pickup_catch_events,
        }
    }

    fn record_audit(&mut self, report: TakeoverStepReport) {
        if self.max_audit_entries == 0 {
            return;
        }
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(report);
    }
}

fn validate_unit_value(value: f64) -> Result<f64, TakeoverSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(TakeoverSpecError::InvalidNormalizedValue(value));
    }
    Ok(value)
}

#[cfg(test)]
mod tests;
