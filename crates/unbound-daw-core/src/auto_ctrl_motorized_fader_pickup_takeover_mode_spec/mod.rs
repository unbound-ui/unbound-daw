use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TakeoverMode {
    Jump,
    Pickup,
    ValueScaling,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareControlKind {
    MotorizedFader,
    NonMotorizedFader,
    AbsoluteKnob,
    RelativeEncoder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverLockState {
    Locked,
    AwaitingPickup { last_hardware_bits: Option<u64> },
    Scaling { anchor_hardware_bits: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockReason {
    BankSwitch,
    AutomationWriteInterrupt,
    ModeChanged,
    ParameterRecalled,
    InitialMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchState {
    Released,
    Touched,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotorServoState {
    Idle,
    Seeking { target: f64 },
    Arrived { target: f64 },
    SuspendedByTouch { pending_target: Option<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorDriveCommand {
    pub drive_enabled: bool,
    pub target_position: f64,
    pub next_position: f64,
    pub drive_velocity: f64,
    pub blocked_by_touch: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverConfig {
    pub mode: TakeoverMode,
    pub hardware_kind: HardwareControlKind,
    pub pickup_tolerance: f64,
    pub servo_deadband: f64,
    pub max_servo_step: f64,
    pub relative_sensitivity: f64,
}

impl TakeoverConfig {
    pub fn new(
        mode: TakeoverMode,
        hardware_kind: HardwareControlKind,
        pickup_tolerance: f64,
        servo_deadband: f64,
        max_servo_step: f64,
        relative_sensitivity: f64,
    ) -> Result<Self, TakeoverError> {
        let cfg = Self {
            mode,
            hardware_kind,
            pickup_tolerance,
            servo_deadband,
            max_servo_step,
            relative_sensitivity,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TakeoverError> {
        if !self.pickup_tolerance.is_finite()
            || self.pickup_tolerance < 0.0
            || self.pickup_tolerance > 0.25
        {
            return Err(TakeoverError::InvalidTolerance {
                value: self.pickup_tolerance,
            });
        }
        if !self.servo_deadband.is_finite()
            || self.servo_deadband < 0.0
            || self.servo_deadband > 0.25
        {
            return Err(TakeoverError::InvalidServoDeadband {
                value: self.servo_deadband,
            });
        }
        if !self.max_servo_step.is_finite()
            || self.max_servo_step <= 0.0
            || self.max_servo_step > 1.0
        {
            return Err(TakeoverError::InvalidServoStep {
                value: self.max_servo_step,
            });
        }
        if !self.relative_sensitivity.is_finite()
            || self.relative_sensitivity <= 0.0
            || self.relative_sensitivity > 4.0
        {
            return Err(TakeoverError::InvalidRelativeSensitivity {
                value: self.relative_sensitivity,
            });
        }
        if self.hardware_kind == HardwareControlKind::RelativeEncoder
            && self.mode != TakeoverMode::Relative
        {
            return Err(TakeoverError::IncompatibleHardwareMode {
                hardware_kind: self.hardware_kind,
                mode: self.mode,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TakeoverError {
    InvalidTolerance {
        value: f64,
    },
    InvalidServoDeadband {
        value: f64,
    },
    InvalidServoStep {
        value: f64,
    },
    InvalidRelativeSensitivity {
        value: f64,
    },
    NonFiniteNormalizedValue {
        value: f64,
    },
    NormalizedValueOutOfRange {
        value: f64,
    },
    IncompatibleHardwareMode {
        hardware_kind: HardwareControlKind,
        mode: TakeoverMode,
    },
    ChannelNotFound {
        channel_id: u32,
    },
    ChannelAlreadyExists {
        channel_id: u32,
    },
    BankNotFound {
        bank_id: u32,
    },
    RelativeDeltaNotSupported {
        mode: TakeoverMode,
    },
    AbsoluteInputNotSupported {
        mode: TakeoverMode,
    },
}

impl fmt::Display for TakeoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTolerance { value } => {
                write!(f, "拾取容差带超出合法范围 [0.0, 0.25]：{value}")
            }
            Self::InvalidServoDeadband { value } => {
                write!(f, "马达伺服死区超出合法范围 [0.0, 0.25]：{value}")
            }
            Self::InvalidServoStep { value } => {
                write!(f, "马达伺服单步最大行程超出合法范围 (0.0, 1.0]：{value}")
            }
            Self::InvalidRelativeSensitivity { value } => {
                write!(f, "相对编码器灵敏度超出合法范围 (0.0, 4.0]：{value}")
            }
            Self::NonFiniteNormalizedValue { value } => {
                write!(f, "归一化参数值必须为有限浮点数：{value}")
            }
            Self::NormalizedValueOutOfRange { value } => {
                write!(f, "归一化参数值超出范围 [0.0, 1.0]：{value}")
            }
            Self::IncompatibleHardwareMode {
                hardware_kind,
                mode,
            } => {
                write!(
                    f,
                    "硬件控件类型 {hardware_kind:?} 与接管模式 {mode:?} 不兼容"
                )
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到通道编号：{channel_id}")
            }
            Self::ChannelAlreadyExists { channel_id } => {
                write!(f, "通道编号已存在：{channel_id}")
            }
            Self::BankNotFound { bank_id } => {
                write!(f, "未找到通道库编号：{bank_id}")
            }
            Self::RelativeDeltaNotSupported { mode } => {
                write!(f, "当前接管模式 {mode:?} 不支持相对增量输入")
            }
            Self::AbsoluteInputNotSupported { mode } => {
                write!(f, "当前接管模式 {mode:?} 不支持绝对位置输入")
            }
        }
    }
}

impl Error for TakeoverError {}

#[derive(Debug, Clone, PartialEq)]
pub enum TakeoverEvent {
    ParameterUpdated {
        channel_id: u32,
        previous_value: f64,
        new_value: f64,
        mode: TakeoverMode,
    },
    PickupBlocked {
        channel_id: u32,
        hardware_value: f64,
        target_value: f64,
        distance: f64,
    },
    TakeoverLocked {
        channel_id: u32,
        hardware_value: f64,
        parameter_value: f64,
        crossed_target: bool,
    },
    TakeoverUnlocked {
        channel_id: u32,
        reason: UnlockReason,
        parameter_value: f64,
    },
    ServoUpdated {
        channel_id: u32,
        command: MotorDriveCommand,
    },
    TouchChanged {
        channel_id: u32,
        touch_state: TouchState,
        servo_state: MotorServoState,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderChannelState {
    channel_id: u32,
    config: TakeoverConfig,
    parameter_value: f64,
    hardware_position: f64,
    lock_state: TakeoverLockState,
    touch_state: TouchState,
    servo_state: MotorServoState,
    last_unlock_reason: Option<UnlockReason>,
}

fn validate_normalized(value: f64) -> Result<f64, TakeoverError> {
    if !value.is_finite() {
        return Err(TakeoverError::NonFiniteNormalizedValue { value });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(TakeoverError::NormalizedValueOutOfRange { value });
    }
    Ok(value)
}

fn clamp_unit(value: f64) -> f64 {
    if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn is_crossed(prev_hw: f64, next_hw: f64, target: f64) -> bool {
    (prev_hw < target && next_hw >= target) || (prev_hw > target && next_hw <= target)
}

impl FaderChannelState {
    pub fn new(
        channel_id: u32,
        config: TakeoverConfig,
        initial_parameter_value: f64,
        initial_hardware_position: f64,
    ) -> Result<Self, TakeoverError> {
        config.validate()?;
        let parameter_value = validate_normalized(initial_parameter_value)?;
        let hardware_position = validate_normalized(initial_hardware_position)?;
        let mismatch = (hardware_position - parameter_value).abs() > config.pickup_tolerance;
        let lock_state = match config.mode {
            TakeoverMode::Jump | TakeoverMode::Relative => TakeoverLockState::Locked,
            TakeoverMode::Pickup => {
                if mismatch {
                    TakeoverLockState::AwaitingPickup {
                        last_hardware_bits: Some(hardware_position.to_bits()),
                    }
                } else {
                    TakeoverLockState::Locked
                }
            }
            TakeoverMode::ValueScaling => {
                if mismatch {
                    TakeoverLockState::Scaling {
                        anchor_hardware_bits: hardware_position.to_bits(),
                    }
                } else {
                    TakeoverLockState::Locked
                }
            }
        };
        let servo_state = if config.hardware_kind == HardwareControlKind::MotorizedFader
            && (hardware_position - parameter_value).abs() > config.servo_deadband
        {
            MotorServoState::Seeking {
                target: parameter_value,
            }
        } else {
            MotorServoState::Idle
        };
        let last_unlock_reason = if matches!(lock_state, TakeoverLockState::Locked) {
            None
        } else {
            Some(UnlockReason::InitialMismatch)
        };
        Ok(Self {
            channel_id,
            config,
            parameter_value,
            hardware_position,
            lock_state,
            touch_state: TouchState::Released,
            servo_state,
            last_unlock_reason,
        })
    }

    pub fn channel_id(&self) -> u32 {
        self.channel_id
    }

    pub fn config(&self) -> TakeoverConfig {
        self.config
    }

    pub fn parameter_value(&self) -> f64 {
        self.parameter_value
    }

    pub fn hardware_position(&self) -> f64 {
        self.hardware_position
    }

    pub fn lock_state(&self) -> TakeoverLockState {
        self.lock_state
    }

    pub fn touch_state(&self) -> TouchState {
        self.touch_state
    }

    pub fn servo_state(&self) -> MotorServoState {
        self.servo_state
    }

    pub fn last_unlock_reason(&self) -> Option<UnlockReason> {
        self.last_unlock_reason
    }

    pub fn is_locked(&self) -> bool {
        matches!(self.lock_state, TakeoverLockState::Locked)
    }

    pub fn set_mode(&mut self, mode: TakeoverMode) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let mut next_config = self.config;
        next_config.mode = mode;
        next_config.validate()?;
        self.config = next_config;
        Ok(self.unlock_with_reason(UnlockReason::ModeChanged))
    }

    pub fn apply_absolute_input(
        &mut self,
        hardware_value: f64,
    ) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        if self.config.mode == TakeoverMode::Relative {
            return Err(TakeoverError::AbsoluteInputNotSupported {
                mode: self.config.mode,
            });
        }
        let next_hw = validate_normalized(hardware_value)?;
        let prev_hw = self.hardware_position;
        self.hardware_position = next_hw;

        if self.config.hardware_kind == HardwareControlKind::MotorizedFader
            && self.touch_state == TouchState::Touched
        {
            self.servo_state = MotorServoState::SuspendedByTouch {
                pending_target: Some(self.parameter_value),
            };
        }

        let mut events = Vec::new();
        match self.config.mode {
            TakeoverMode::Jump => {
                let prev_param = self.parameter_value;
                self.parameter_value = next_hw;
                self.lock_state = TakeoverLockState::Locked;
                self.last_unlock_reason = None;
                self.sync_servo_after_user_move();
                events.push(TakeoverEvent::ParameterUpdated {
                    channel_id: self.channel_id,
                    previous_value: prev_param,
                    new_value: next_hw,
                    mode: TakeoverMode::Jump,
                });
            }
            TakeoverMode::Pickup => {
                self.handle_pickup_input(prev_hw, next_hw, &mut events);
            }
            TakeoverMode::ValueScaling => {
                self.handle_value_scaling_input(prev_hw, next_hw, &mut events);
            }
            TakeoverMode::Relative => {
                return Err(TakeoverError::AbsoluteInputNotSupported {
                    mode: TakeoverMode::Relative,
                });
            }
        }
        Ok(events)
    }

    pub fn apply_relative_delta(
        &mut self,
        delta: f64,
    ) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        if self.config.mode != TakeoverMode::Relative {
            return Err(TakeoverError::RelativeDeltaNotSupported {
                mode: self.config.mode,
            });
        }
        if !delta.is_finite() {
            return Err(TakeoverError::NonFiniteNormalizedValue { value: delta });
        }
        let prev_param = self.parameter_value;
        let scaled = delta * self.config.relative_sensitivity;
        let next_param = clamp_unit(prev_param + scaled);
        self.parameter_value = next_param;
        self.lock_state = TakeoverLockState::Locked;
        self.last_unlock_reason = None;
        Ok(vec![TakeoverEvent::ParameterUpdated {
            channel_id: self.channel_id,
            previous_value: prev_param,
            new_value: next_param,
            mode: TakeoverMode::Relative,
        }])
    }

    pub fn interrupt_by_automation(
        &mut self,
        automation_value: f64,
    ) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let target = validate_normalized(automation_value)?;
        self.parameter_value = target;
        let mut events = self.unlock_with_reason(UnlockReason::AutomationWriteInterrupt);
        if self.config.hardware_kind == HardwareControlKind::MotorizedFader {
            let cmd = self.schedule_servo_target(target);
            events.push(TakeoverEvent::ServoUpdated {
                channel_id: self.channel_id,
                command: cmd,
            });
        }
        Ok(events)
    }

    pub fn recall_parameter(
        &mut self,
        recalled_value: f64,
    ) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let target = validate_normalized(recalled_value)?;
        self.parameter_value = target;
        let mut events = self.unlock_with_reason(UnlockReason::ParameterRecalled);
        if self.config.hardware_kind == HardwareControlKind::MotorizedFader {
            let cmd = self.schedule_servo_target(target);
            events.push(TakeoverEvent::ServoUpdated {
                channel_id: self.channel_id,
                command: cmd,
            });
        }
        Ok(events)
    }

    pub fn notify_bank_switched(
        &mut self,
        bank_parameter_value: f64,
    ) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let target = validate_normalized(bank_parameter_value)?;
        self.parameter_value = target;
        let mut events = self.unlock_with_reason(UnlockReason::BankSwitch);
        if self.config.hardware_kind == HardwareControlKind::MotorizedFader {
            let cmd = self.schedule_servo_target(target);
            events.push(TakeoverEvent::ServoUpdated {
                channel_id: self.channel_id,
                command: cmd,
            });
        }
        Ok(events)
    }

    pub fn touch_down(&mut self) -> Vec<TakeoverEvent> {
        if self.touch_state == TouchState::Touched {
            return Vec::new();
        }
        self.touch_state = TouchState::Touched;
        if self.config.hardware_kind == HardwareControlKind::MotorizedFader {
            let pending = match self.servo_state {
                MotorServoState::Seeking { target } => Some(target),
                MotorServoState::SuspendedByTouch { pending_target } => pending_target,
                MotorServoState::Idle | MotorServoState::Arrived { .. } => None,
            };
            self.servo_state = MotorServoState::SuspendedByTouch {
                pending_target: pending,
            };
        }
        vec![TakeoverEvent::TouchChanged {
            channel_id: self.channel_id,
            touch_state: self.touch_state,
            servo_state: self.servo_state,
        }]
    }

    pub fn touch_up(&mut self) -> Vec<TakeoverEvent> {
        if self.touch_state == TouchState::Released {
            return Vec::new();
        }
        self.touch_state = TouchState::Released;
        let mut events = Vec::new();
        if self.config.hardware_kind == HardwareControlKind::MotorizedFader {
            let target = match self.servo_state {
                MotorServoState::SuspendedByTouch {
                    pending_target: Some(t),
                } => t,
                _ => self.parameter_value,
            };
            let diff = (target - self.hardware_position).abs();
            if diff > self.config.servo_deadband {
                self.servo_state = MotorServoState::Seeking { target };
            } else {
                self.servo_state = MotorServoState::Arrived { target };
            }
        }
        events.push(TakeoverEvent::TouchChanged {
            channel_id: self.channel_id,
            touch_state: self.touch_state,
            servo_state: self.servo_state,
        });
        events
    }

    pub fn step_servo(&mut self) -> MotorDriveCommand {
        if self.config.hardware_kind != HardwareControlKind::MotorizedFader {
            return MotorDriveCommand {
                drive_enabled: false,
                target_position: self.parameter_value,
                next_position: self.hardware_position,
                drive_velocity: 0.0,
                blocked_by_touch: false,
            };
        }
        if self.touch_state == TouchState::Touched {
            let target = match self.servo_state {
                MotorServoState::Seeking { target } => target,
                MotorServoState::SuspendedByTouch {
                    pending_target: Some(t),
                } => t,
                _ => self.parameter_value,
            };
            self.servo_state = MotorServoState::SuspendedByTouch {
                pending_target: Some(target),
            };
            return MotorDriveCommand {
                drive_enabled: false,
                target_position: target,
                next_position: self.hardware_position,
                drive_velocity: 0.0,
                blocked_by_touch: true,
            };
        }
        let target = match self.servo_state {
            MotorServoState::Seeking { target } => target,
            MotorServoState::Idle
            | MotorServoState::Arrived { .. }
            | MotorServoState::SuspendedByTouch { .. } => {
                return MotorDriveCommand {
                    drive_enabled: false,
                    target_position: self.parameter_value,
                    next_position: self.hardware_position,
                    drive_velocity: 0.0,
                    blocked_by_touch: false,
                };
            }
        };
        let error = target - self.hardware_position;
        if error.abs() <= self.config.servo_deadband {
            self.hardware_position = target;
            self.servo_state = MotorServoState::Arrived { target };
            if (self.hardware_position - self.parameter_value).abs() <= self.config.pickup_tolerance
            {
                self.lock_state = TakeoverLockState::Locked;
                self.last_unlock_reason = None;
            }
            return MotorDriveCommand {
                drive_enabled: false,
                target_position: target,
                next_position: self.hardware_position,
                drive_velocity: 0.0,
                blocked_by_touch: false,
            };
        }
        let step = if error.abs() <= self.config.max_servo_step {
            error
        } else if error > 0.0 {
            self.config.max_servo_step
        } else {
            -self.config.max_servo_step
        };
        let next_pos = clamp_unit(self.hardware_position + step);
        self.hardware_position = next_pos;
        let remaining = (target - next_pos).abs();
        if remaining <= self.config.servo_deadband {
            self.hardware_position = target;
            self.servo_state = MotorServoState::Arrived { target };
            if (self.hardware_position - self.parameter_value).abs() <= self.config.pickup_tolerance
            {
                self.lock_state = TakeoverLockState::Locked;
                self.last_unlock_reason = None;
            }
        }
        MotorDriveCommand {
            drive_enabled: true,
            target_position: target,
            next_position: self.hardware_position,
            drive_velocity: step,
            blocked_by_touch: false,
        }
    }

    fn handle_pickup_input(&mut self, prev_hw: f64, next_hw: f64, events: &mut Vec<TakeoverEvent>) {
        match self.lock_state {
            TakeoverLockState::Locked => {
                let prev_param = self.parameter_value;
                self.parameter_value = next_hw;
                self.sync_servo_after_user_move();
                events.push(TakeoverEvent::ParameterUpdated {
                    channel_id: self.channel_id,
                    previous_value: prev_param,
                    new_value: next_hw,
                    mode: TakeoverMode::Pickup,
                });
            }
            TakeoverLockState::AwaitingPickup { last_hardware_bits } => {
                let ref_hw = match last_hardware_bits {
                    Some(bits) => f64::from_bits(bits),
                    None => prev_hw,
                };
                let distance = (next_hw - self.parameter_value).abs();
                let within_band = distance <= self.config.pickup_tolerance;
                let crossed = is_crossed(ref_hw, next_hw, self.parameter_value);
                if within_band || crossed {
                    let prev_param = self.parameter_value;
                    self.lock_state = TakeoverLockState::Locked;
                    self.last_unlock_reason = None;
                    self.parameter_value = next_hw;
                    self.sync_servo_after_user_move();
                    events.push(TakeoverEvent::TakeoverLocked {
                        channel_id: self.channel_id,
                        hardware_value: next_hw,
                        parameter_value: next_hw,
                        crossed_target: crossed && !within_band,
                    });
                    events.push(TakeoverEvent::ParameterUpdated {
                        channel_id: self.channel_id,
                        previous_value: prev_param,
                        new_value: next_hw,
                        mode: TakeoverMode::Pickup,
                    });
                } else {
                    self.lock_state = TakeoverLockState::AwaitingPickup {
                        last_hardware_bits: Some(next_hw.to_bits()),
                    };
                    events.push(TakeoverEvent::PickupBlocked {
                        channel_id: self.channel_id,
                        hardware_value: next_hw,
                        target_value: self.parameter_value,
                        distance,
                    });
                }
            }
            TakeoverLockState::Scaling { .. } => {
                self.lock_state = TakeoverLockState::AwaitingPickup {
                    last_hardware_bits: Some(next_hw.to_bits()),
                };
                events.push(TakeoverEvent::PickupBlocked {
                    channel_id: self.channel_id,
                    hardware_value: next_hw,
                    target_value: self.parameter_value,
                    distance: (next_hw - self.parameter_value).abs(),
                });
            }
        }
    }

    fn handle_value_scaling_input(
        &mut self,
        prev_hw: f64,
        next_hw: f64,
        events: &mut Vec<TakeoverEvent>,
    ) {
        match self.lock_state {
            TakeoverLockState::Locked => {
                let prev_param = self.parameter_value;
                self.parameter_value = next_hw;
                self.sync_servo_after_user_move();
                events.push(TakeoverEvent::ParameterUpdated {
                    channel_id: self.channel_id,
                    previous_value: prev_param,
                    new_value: next_hw,
                    mode: TakeoverMode::ValueScaling,
                });
            }
            TakeoverLockState::Scaling { .. } | TakeoverLockState::AwaitingPickup { .. } => {
                let hw_delta = next_hw - prev_hw;
                let prev_param = self.parameter_value;
                let min_span = 1e-9;
                let next_param = if hw_delta > 0.0 {
                    let hw_rem = 1.0 - prev_hw;
                    let param_rem = 1.0 - prev_param;
                    if hw_rem <= min_span {
                        next_hw
                    } else {
                        clamp_unit(prev_param + hw_delta * (param_rem / hw_rem))
                    }
                } else if hw_delta < 0.0 {
                    let hw_rem = prev_hw;
                    let param_rem = prev_param;
                    if hw_rem <= min_span {
                        next_hw
                    } else {
                        clamp_unit(prev_param + hw_delta * (param_rem / hw_rem))
                    }
                } else {
                    prev_param
                };
                self.parameter_value = next_param;
                let dist = (next_hw - next_param).abs();
                if dist <= self.config.pickup_tolerance {
                    self.lock_state = TakeoverLockState::Locked;
                    self.last_unlock_reason = None;
                    events.push(TakeoverEvent::TakeoverLocked {
                        channel_id: self.channel_id,
                        hardware_value: next_hw,
                        parameter_value: next_param,
                        crossed_target: false,
                    });
                } else {
                    self.lock_state = TakeoverLockState::Scaling {
                        anchor_hardware_bits: next_hw.to_bits(),
                    };
                }
                if (next_param - prev_param).abs() > 0.0 {
                    events.push(TakeoverEvent::ParameterUpdated {
                        channel_id: self.channel_id,
                        previous_value: prev_param,
                        new_value: next_param,
                        mode: TakeoverMode::ValueScaling,
                    });
                }
            }
        }
    }

    fn unlock_with_reason(&mut self, reason: UnlockReason) -> Vec<TakeoverEvent> {
        let mismatch =
            (self.hardware_position - self.parameter_value).abs() > self.config.pickup_tolerance;
        self.last_unlock_reason = Some(reason);
        match self.config.mode {
            TakeoverMode::Jump | TakeoverMode::Relative => {
                self.lock_state = TakeoverLockState::Locked;
                Vec::new()
            }
            TakeoverMode::Pickup => {
                if mismatch {
                    self.lock_state = TakeoverLockState::AwaitingPickup {
                        last_hardware_bits: Some(self.hardware_position.to_bits()),
                    };
                    vec![TakeoverEvent::TakeoverUnlocked {
                        channel_id: self.channel_id,
                        reason,
                        parameter_value: self.parameter_value,
                    }]
                } else {
                    self.lock_state = TakeoverLockState::Locked;
                    Vec::new()
                }
            }
            TakeoverMode::ValueScaling => {
                if mismatch {
                    self.lock_state = TakeoverLockState::Scaling {
                        anchor_hardware_bits: self.hardware_position.to_bits(),
                    };
                    vec![TakeoverEvent::TakeoverUnlocked {
                        channel_id: self.channel_id,
                        reason,
                        parameter_value: self.parameter_value,
                    }]
                } else {
                    self.lock_state = TakeoverLockState::Locked;
                    Vec::new()
                }
            }
        }
    }

    fn sync_servo_after_user_move(&mut self) {
        if self.config.hardware_kind != HardwareControlKind::MotorizedFader {
            return;
        }
        if self.touch_state == TouchState::Touched {
            self.servo_state = MotorServoState::SuspendedByTouch {
                pending_target: None,
            };
        } else {
            self.servo_state = MotorServoState::Arrived {
                target: self.parameter_value,
            };
        }
    }

    fn schedule_servo_target(&mut self, target: f64) -> MotorDriveCommand {
        if self.touch_state == TouchState::Touched {
            self.servo_state = MotorServoState::SuspendedByTouch {
                pending_target: Some(target),
            };
            return MotorDriveCommand {
                drive_enabled: false,
                target_position: target,
                next_position: self.hardware_position,
                drive_velocity: 0.0,
                blocked_by_touch: true,
            };
        }
        if (target - self.hardware_position).abs() <= self.config.servo_deadband {
            self.servo_state = MotorServoState::Arrived { target };
            return MotorDriveCommand {
                drive_enabled: false,
                target_position: target,
                next_position: self.hardware_position,
                drive_velocity: 0.0,
                blocked_by_touch: false,
            };
        }
        self.servo_state = MotorServoState::Seeking { target };
        MotorDriveCommand {
            drive_enabled: true,
            target_position: target,
            next_position: self.hardware_position,
            drive_velocity: 0.0,
            blocked_by_touch: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TakeoverController {
    active_bank_id: u32,
    channels: BTreeMap<u32, FaderChannelState>,
    bank_snapshots: BTreeMap<u32, BTreeMap<u32, f64>>,
    touched_channels: BTreeSet<u32>,
}

impl TakeoverController {
    pub fn new(initial_bank_id: u32) -> Self {
        let mut bank_snapshots = BTreeMap::new();
        bank_snapshots.insert(initial_bank_id, BTreeMap::new());
        Self {
            active_bank_id: initial_bank_id,
            channels: BTreeMap::new(),
            bank_snapshots,
            touched_channels: BTreeSet::new(),
        }
    }

    pub fn active_bank_id(&self) -> u32 {
        self.active_bank_id
    }

    pub fn channel(&self, channel_id: u32) -> Result<&FaderChannelState, TakeoverError> {
        self.channels
            .get(&channel_id)
            .ok_or(TakeoverError::ChannelNotFound { channel_id })
    }

    pub fn channel_mut(
        &mut self,
        channel_id: u32,
    ) -> Result<&mut FaderChannelState, TakeoverError> {
        self.channels
            .get_mut(&channel_id)
            .ok_or(TakeoverError::ChannelNotFound { channel_id })
    }

    pub fn touched_channels(&self) -> &BTreeSet<u32> {
        &self.touched_channels
    }

    pub fn register_channel(
        &mut self,
        channel_id: u32,
        config: TakeoverConfig,
        initial_parameter_value: f64,
        initial_hardware_position: f64,
    ) -> Result<(), TakeoverError> {
        if self.channels.contains_key(&channel_id) {
            return Err(TakeoverError::ChannelAlreadyExists { channel_id });
        }
        let state = FaderChannelState::new(
            channel_id,
            config,
            initial_parameter_value,
            initial_hardware_position,
        )?;
        self.channels.insert(channel_id, state);
        if let Some(bank_map) = self.bank_snapshots.get_mut(&self.active_bank_id) {
            bank_map.insert(channel_id, initial_parameter_value);
        }
        Ok(())
    }

    pub fn define_bank_values(
        &mut self,
        bank_id: u32,
        values: BTreeMap<u32, f64>,
    ) -> Result<(), TakeoverError> {
        for value in values.values() {
            validate_normalized(*value)?;
        }
        self.bank_snapshots.insert(bank_id, values);
        Ok(())
    }

    pub fn switch_bank(
        &mut self,
        target_bank_id: u32,
    ) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let target_map = self.bank_snapshots.get(&target_bank_id).cloned().ok_or(
            TakeoverError::BankNotFound {
                bank_id: target_bank_id,
            },
        )?;

        let mut current_snapshot = BTreeMap::new();
        for (channel_id, state) in &self.channels {
            current_snapshot.insert(*channel_id, state.parameter_value());
        }
        self.bank_snapshots
            .insert(self.active_bank_id, current_snapshot);
        self.active_bank_id = target_bank_id;

        let mut events = Vec::new();
        for (channel_id, state) in &mut self.channels {
            if let Some(next_value) = target_map.get(channel_id) {
                let mut channel_events = state.notify_bank_switched(*next_value)?;
                events.append(&mut channel_events);
            }
        }
        Ok(events)
    }

    pub fn touch_down(&mut self, channel_id: u32) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let state = self
            .channels
            .get_mut(&channel_id)
            .ok_or(TakeoverError::ChannelNotFound { channel_id })?;
        let events = state.touch_down();
        self.touched_channels.insert(channel_id);
        Ok(events)
    }

    pub fn touch_up(&mut self, channel_id: u32) -> Result<Vec<TakeoverEvent>, TakeoverError> {
        let state = self
            .channels
            .get_mut(&channel_id)
            .ok_or(TakeoverError::ChannelNotFound { channel_id })?;
        let events = state.touch_up();
        self.touched_channels.remove(&channel_id);
        Ok(events)
    }

    pub fn step_all_servos(&mut self) -> BTreeMap<u32, MotorDriveCommand> {
        let mut commands = BTreeMap::new();
        for (channel_id, state) in &mut self.channels {
            let cmd = state.step_servo();
            commands.insert(*channel_id, cmd);
        }
        commands
    }
}

#[cfg(test)]
mod tests;
