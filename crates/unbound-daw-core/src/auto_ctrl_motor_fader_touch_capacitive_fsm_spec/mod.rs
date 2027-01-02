use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TouchFsmState {
    Idle,
    DebouncePress,
    TouchHeld,
    DebounceRelease,
    ReleaseHold,
    MotorReturn,
    ServoFightGuard,
    CalibrationLock,
}

impl TouchFsmState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::DebouncePress => "按下消抖",
            Self::TouchHeld => "触摸接管",
            Self::DebounceRelease => "松开消抖",
            Self::ReleaseHold => "松开保持",
            Self::MotorReturn => "电机归位",
            Self::ServoFightGuard => "防打架保护",
            Self::CalibrationLock => "校准锁定",
        }
    }

    pub fn is_touch_active(&self) -> bool {
        matches!(self, Self::TouchHeld | Self::DebounceRelease)
    }

    pub fn permits_motor_drive(&self) -> bool {
        matches!(
            self,
            Self::Idle | Self::DebouncePress | Self::MotorReturn | Self::ReleaseHold
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ServoCommand {
    Disabled,
    HoldCurrent,
    TrackAutomation {
        target_norm: f64,
        max_speed_per_sec: f64,
    },
    SmoothReturn {
        target_norm: f64,
        slew_rate_per_sec: f64,
    },
    DampAndRelease {
        duty_limit: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverAction {
    None,
    BeginWrite,
    WriteValue { value_norm: f64 },
    EndWrite { return_to_automation: bool },
    HoldLatched { value_norm: f64 },
    TriggerPunchOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaultKind {
    None,
    ServoFightDetected,
    MotorStallTimeout,
    SensorGlitch,
    BaselineDrift,
}

impl FaultKind {
    pub fn is_fault(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "无故障",
            Self::ServoFightDetected => "检测到伺服打架",
            Self::MotorStallTimeout => "电机堵转超时",
            Self::SensorGlitch => "电容传感器毛刺",
            Self::BaselineDrift => "电容基线漂移超限",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CalibrationStatus {
    Uncalibrated,
    Tracking,
    Locked,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TouchFsmError {
    InvalidConfig { message: String },
    InvalidInput { message: String },
    UnknownChannel { channel_id: u32 },
    ChannelAlreadyRegistered { channel_id: u32 },
    InvalidTransition { from: TouchFsmState, event: String },
    ServoFault { channel_id: u32, reason: String },
}

impl fmt::Display for TouchFsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { message } => write!(f, "状态机配置无效：{message}"),
            Self::InvalidInput { message } => write!(f, "输入采样无效：{message}"),
            Self::UnknownChannel { channel_id } => write!(f, "未找到电动推子通道：{channel_id}"),
            Self::ChannelAlreadyRegistered { channel_id } => {
                write!(f, "电动推子通道已注册：{channel_id}")
            }
            Self::InvalidTransition { from, event } => {
                write!(f, "非法状态转移：从{}触发{}", from.label_zh(), event)
            }
            Self::ServoFault { channel_id, reason } => {
                write!(f, "通道 {channel_id} 伺服故障：{reason}")
            }
        }
    }
}

impl std::error::Error for TouchFsmError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchFsmConfig {
    pub press_debounce_ms: f64,
    pub release_debounce_ms: f64,
    pub release_hold_ms: f64,
    pub press_threshold: f64,
    pub release_threshold: f64,
    pub servo_fight_error_threshold: f64,
    pub servo_fight_duration_ms: f64,
    pub servo_fight_current_limit: f64,
    pub servo_cooldown_ms: f64,
    pub motor_return_tolerance: f64,
    pub motor_return_slew_per_sec: f64,
    pub motor_track_max_speed_per_sec: f64,
    pub max_dt_ms: f64,
    pub baseline_alpha: f64,
    pub max_baseline_drift: f64,
    pub max_audit_entries: usize,
}

impl Default for TouchFsmConfig {
    fn default() -> Self {
        Self {
            press_debounce_ms: 15.0,
            release_debounce_ms: 60.0,
            release_hold_ms: 120.0,
            press_threshold: 0.62,
            release_threshold: 0.38,
            servo_fight_error_threshold: 0.08,
            servo_fight_duration_ms: 45.0,
            servo_fight_current_limit: 0.85,
            servo_cooldown_ms: 200.0,
            motor_return_tolerance: 0.005,
            motor_return_slew_per_sec: 2.4,
            motor_track_max_speed_per_sec: 4.0,
            max_dt_ms: 250.0,
            baseline_alpha: 0.02,
            max_baseline_drift: 0.25,
            max_audit_entries: 512,
        }
    }
}

impl TouchFsmConfig {
    pub fn validate(&self) -> Result<(), TouchFsmError> {
        check_positive_finite(self.press_debounce_ms, "按下消抖时长必须为正有限数")?;
        check_positive_finite(self.release_debounce_ms, "松开消抖时长必须为正有限数")?;
        check_non_negative_finite(self.release_hold_ms, "松开保持时长必须为非负有限数")?;
        check_unit_range(self.press_threshold, "按下电容阈值必须位于 [0.0, 1.0]")?;
        check_unit_range(self.release_threshold, "松开电容阈值必须位于 [0.0, 1.0]")?;
        if self.release_threshold >= self.press_threshold {
            return Err(TouchFsmError::InvalidConfig {
                message: "松开阈值必须严格小于按下阈值以保证滞回区".to_string(),
            });
        }
        check_positive_finite(
            self.servo_fight_error_threshold,
            "伺服打架位置误差阈值必须为正有限数",
        )?;
        check_positive_finite(
            self.servo_fight_duration_ms,
            "伺服打架持续判定时长必须为正有限数",
        )?;
        check_unit_range(
            self.servo_fight_current_limit,
            "伺服打架电流上限必须位于 [0.0, 1.0]",
        )?;
        check_positive_finite(self.servo_cooldown_ms, "伺服保护冷却时长必须为正有限数")?;
        check_positive_finite(self.motor_return_tolerance, "电机归位容差必须为正有限数")?;
        check_positive_finite(self.motor_return_slew_per_sec, "电机归位速率必须为正有限数")?;
        check_positive_finite(
            self.motor_track_max_speed_per_sec,
            "电机跟踪最大速率必须为正有限数",
        )?;
        check_positive_finite(self.max_dt_ms, "单步最大时间步长必须为正有限数")?;
        if !self.baseline_alpha.is_finite()
            || self.baseline_alpha <= 0.0
            || self.baseline_alpha > 0.5
        {
            return Err(TouchFsmError::InvalidConfig {
                message: "基线自适应系数必须位于 (0.0, 0.5]".to_string(),
            });
        }
        check_unit_range(
            self.max_baseline_drift,
            "最大基线漂移阈值必须位于 [0.0, 1.0]",
        )?;
        if self.max_audit_entries == 0 {
            return Err(TouchFsmError::InvalidConfig {
                message: "审计日志容量必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

fn check_positive_finite(val: f64, msg: &str) -> Result<(), TouchFsmError> {
    if !val.is_finite() || val <= 0.0 {
        return Err(TouchFsmError::InvalidConfig {
            message: msg.to_string(),
        });
    }
    Ok(())
}

fn check_non_negative_finite(val: f64, msg: &str) -> Result<(), TouchFsmError> {
    if !val.is_finite() || val < 0.0 {
        return Err(TouchFsmError::InvalidConfig {
            message: msg.to_string(),
        });
    }
    Ok(())
}

fn check_unit_range(val: f64, msg: &str) -> Result<(), TouchFsmError> {
    if !val.is_finite() || !(0.0..=1.0).contains(&val) {
        return Err(TouchFsmError::InvalidConfig {
            message: msg.to_string(),
        });
    }
    Ok(())
}

fn check_input_unit(val: f64, name: &str) -> Result<(), TouchFsmError> {
    if !val.is_finite() || !(0.0..=1.0).contains(&val) {
        return Err(TouchFsmError::InvalidInput {
            message: format!("{name}必须位于 [0.0, 1.0] 且为有限数"),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderFrameInput {
    pub dt_ms: f64,
    pub touch_capacitance: f64,
    pub fader_pos_norm: f64,
    pub automation_target_norm: f64,
    pub motor_current_norm: f64,
    pub automation_mode: AutomationMode,
    pub transport_playing: bool,
}

impl FaderFrameInput {
    pub fn validate(&self, max_dt_ms: f64) -> Result<(), TouchFsmError> {
        if !self.dt_ms.is_finite() || self.dt_ms <= 0.0 || self.dt_ms > max_dt_ms {
            return Err(TouchFsmError::InvalidInput {
                message: format!("采样步长 dt_ms 必须位于 (0.0, {max_dt_ms}]"),
            });
        }
        check_input_unit(self.touch_capacitance, "触摸电容值")?;
        check_input_unit(self.fader_pos_norm, "推子位置")?;
        check_input_unit(self.automation_target_norm, "自动化目标位置")?;
        check_input_unit(self.motor_current_norm, "电机电流")?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderStepOutput {
    pub channel_id: u32,
    pub state: TouchFsmState,
    pub prev_state: TouchFsmState,
    pub touch_confirmed: bool,
    pub motor_enabled: bool,
    pub servo_command: ServoCommand,
    pub takeover_action: TakeoverAction,
    pub fault: FaultKind,
    pub effective_capacitance: f64,
    pub baseline_capacitance: f64,
    pub servo_error_norm: f64,
    pub transition_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateTransitionRecord {
    pub seq: u64,
    pub channel_id: u32,
    pub from: TouchFsmState,
    pub to: TouchFsmState,
    pub reason: String,
    pub at_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMetrics {
    pub channel_id: u32,
    pub state: TouchFsmState,
    pub touch_confirmed: bool,
    pub last_fault: FaultKind,
    pub baseline_capacitance: f64,
    pub calibration_status: CalibrationStatus,
    pub latched_value: Option<f64>,
    pub transition_count: u64,
    pub servo_fight_events: u64,
    pub total_elapsed_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControllerSummary {
    pub total_channels: usize,
    pub active_touch_channels: usize,
    pub faulted_channels: usize,
    pub locked_channels: usize,
    pub total_transitions: u64,
    pub total_servo_fights: u64,
}

#[derive(Debug, Clone)]
pub struct FaderChannelFsm {
    channel_id: u32,
    state: TouchFsmState,
    press_accum_ms: f64,
    release_accum_ms: f64,
    hold_elapsed_ms: f64,
    fight_accum_ms: f64,
    cooldown_elapsed_ms: f64,
    total_elapsed_ms: f64,
    last_pos_norm: f64,
    latched_value: Option<f64>,
    baseline_capacitance: f64,
    calibration_status: CalibrationStatus,
    last_fault: FaultKind,
    transition_count: u64,
    servo_fight_events: u64,
    last_mode: AutomationMode,
}

impl FaderChannelFsm {
    pub fn new(channel_id: u32, initial_pos_norm: f64) -> Result<Self, TouchFsmError> {
        check_input_unit(initial_pos_norm, "初始推子位置")?;
        Ok(Self {
            channel_id,
            state: TouchFsmState::Idle,
            press_accum_ms: 0.0,
            release_accum_ms: 0.0,
            hold_elapsed_ms: 0.0,
            fight_accum_ms: 0.0,
            cooldown_elapsed_ms: 0.0,
            total_elapsed_ms: 0.0,
            last_pos_norm: initial_pos_norm,
            latched_value: None,
            baseline_capacitance: 0.0,
            calibration_status: CalibrationStatus::Uncalibrated,
            last_fault: FaultKind::None,
            transition_count: 0,
            servo_fight_events: 0,
            last_mode: AutomationMode::Read,
        })
    }

    pub fn channel_id(&self) -> u32 {
        self.channel_id
    }

    pub fn state(&self) -> TouchFsmState {
        self.state
    }

    pub fn touch_confirmed(&self) -> bool {
        self.state.is_touch_active()
    }

    pub fn last_fault(&self) -> FaultKind {
        self.last_fault
    }

    pub fn baseline_capacitance(&self) -> f64 {
        self.baseline_capacitance
    }

    pub fn calibration_status(&self) -> CalibrationStatus {
        self.calibration_status
    }

    pub fn latched_value(&self) -> Option<f64> {
        self.latched_value
    }

    pub fn snapshot_metrics(&self) -> ChannelMetrics {
        ChannelMetrics {
            channel_id: self.channel_id,
            state: self.state,
            touch_confirmed: self.touch_confirmed(),
            last_fault: self.last_fault,
            baseline_capacitance: self.baseline_capacitance,
            calibration_status: self.calibration_status,
            latched_value: self.latched_value,
            transition_count: self.transition_count,
            servo_fight_events: self.servo_fight_events,
            total_elapsed_ms: self.total_elapsed_ms,
        }
    }

    pub fn reset(&mut self) {
        self.state = TouchFsmState::Idle;
        self.press_accum_ms = 0.0;
        self.release_accum_ms = 0.0;
        self.hold_elapsed_ms = 0.0;
        self.fight_accum_ms = 0.0;
        self.cooldown_elapsed_ms = 0.0;
        self.latched_value = None;
        self.last_fault = FaultKind::None;
    }

    pub fn begin_calibration_lock(
        &mut self,
    ) -> Result<Option<(TouchFsmState, TouchFsmState, String)>, TouchFsmError> {
        if self.state == TouchFsmState::TouchHeld || self.state == TouchFsmState::DebounceRelease {
            return Err(TouchFsmError::InvalidTransition {
                from: self.state,
                event: "开始校准锁定".to_string(),
            });
        }
        let from = self.state;
        self.state = TouchFsmState::CalibrationLock;
        self.calibration_status = CalibrationStatus::Locked;
        self.press_accum_ms = 0.0;
        self.release_accum_ms = 0.0;
        self.fight_accum_ms = 0.0;
        self.transition_count += 1;
        Ok(Some((
            from,
            TouchFsmState::CalibrationLock,
            "进入电容基线校准锁定".to_string(),
        )))
    }

    pub fn finish_calibration_lock(
        &mut self,
        measured_baseline: f64,
        max_baseline_drift: f64,
    ) -> Result<(TouchFsmState, TouchFsmState, String), TouchFsmError> {
        if self.state != TouchFsmState::CalibrationLock {
            return Err(TouchFsmError::InvalidTransition {
                from: self.state,
                event: "完成校准锁定".to_string(),
            });
        }
        check_input_unit(measured_baseline, "校准测量基线")?;
        if measured_baseline > max_baseline_drift {
            self.last_fault = FaultKind::BaselineDrift;
            return Err(TouchFsmError::ServoFault {
                channel_id: self.channel_id,
                reason: format!(
                    "基线漂移超出阈值：{measured_baseline:.3} > {max_baseline_drift:.3}"
                ),
            });
        }
        self.baseline_capacitance = measured_baseline;
        self.calibration_status = CalibrationStatus::Tracking;
        self.state = TouchFsmState::Idle;
        self.last_fault = FaultKind::None;
        self.transition_count += 1;
        Ok((
            TouchFsmState::CalibrationLock,
            TouchFsmState::Idle,
            "完成电容基线校准并恢复空闲".to_string(),
        ))
    }

    pub fn clear_fault(&mut self) -> Option<(TouchFsmState, TouchFsmState, String)> {
        if self.state == TouchFsmState::ServoFightGuard {
            self.state = TouchFsmState::Idle;
            self.last_fault = FaultKind::None;
            self.fight_accum_ms = 0.0;
            self.cooldown_elapsed_ms = 0.0;
            self.transition_count += 1;
            return Some((
                TouchFsmState::ServoFightGuard,
                TouchFsmState::Idle,
                "手动清除伺服打架保护".to_string(),
            ));
        }
        if self.last_fault.is_fault() {
            self.last_fault = FaultKind::None;
        }
        None
    }

    pub fn step(
        &mut self,
        input: FaderFrameInput,
        cfg: &TouchFsmConfig,
    ) -> Result<(FaderStepOutput, Option<StateTransitionRecord>), TouchFsmError> {
        input.validate(cfg.max_dt_ms)?;
        self.total_elapsed_ms += input.dt_ms;
        let prev_state = self.state;
        let mut reason = String::new();
        let mut takeover_action = TakeoverAction::None;

        if input.automation_mode != self.last_mode {
            if !matches!(input.automation_mode, AutomationMode::Latch) {
                self.latched_value = None;
            }
            self.last_mode = input.automation_mode;
        }

        let effective_cap = (input.touch_capacitance - self.baseline_capacitance).clamp(0.0, 1.0);
        let target_for_error = match input.automation_mode {
            AutomationMode::Latch => self.latched_value.unwrap_or(input.automation_target_norm),
            _ => input.automation_target_norm,
        };
        let servo_error = (input.fader_pos_norm - target_for_error).abs();
        self.last_pos_norm = input.fader_pos_norm;

        match self.state {
            TouchFsmState::CalibrationLock => {
                let output = FaderStepOutput {
                    channel_id: self.channel_id,
                    state: self.state,
                    prev_state,
                    touch_confirmed: false,
                    motor_enabled: false,
                    servo_command: ServoCommand::Disabled,
                    takeover_action: TakeoverAction::None,
                    fault: self.last_fault,
                    effective_capacitance: effective_cap,
                    baseline_capacitance: self.baseline_capacitance,
                    servo_error_norm: servo_error,
                    transition_count: self.transition_count,
                };
                return Ok((output, None));
            }
            TouchFsmState::Idle => {
                self.update_idle_baseline(input.touch_capacitance, cfg);
                if effective_cap >= cfg.press_threshold {
                    self.press_accum_ms = input.dt_ms;
                    self.fight_accum_ms = 0.0;
                    self.state = TouchFsmState::DebouncePress;
                    reason = "电容超过按下阈值，启动按下消抖".to_string();
                } else if self.check_servo_fight(
                    servo_error,
                    input.motor_current_norm,
                    input.dt_ms,
                    input.automation_mode,
                    cfg,
                ) {
                    self.enter_servo_fight_guard();
                    reason = "空闲跟踪阶段检测到伺服打架，强制降载保护".to_string();
                }
            }
            TouchFsmState::DebouncePress => {
                if effective_cap >= cfg.press_threshold {
                    self.press_accum_ms += input.dt_ms;
                    if self.press_accum_ms >= cfg.press_debounce_ms {
                        self.state = TouchFsmState::TouchHeld;
                        self.press_accum_ms = 0.0;
                        self.release_accum_ms = 0.0;
                        self.fight_accum_ms = 0.0;
                        reason = "按下消抖完成，确认触摸并接管推子".to_string();
                        takeover_action = if input.transport_playing
                            && matches!(
                                input.automation_mode,
                                AutomationMode::Touch
                                    | AutomationMode::Latch
                                    | AutomationMode::Write
                            ) {
                            TakeoverAction::BeginWrite
                        } else {
                            TakeoverAction::None
                        };
                    }
                } else if effective_cap <= cfg.release_threshold {
                    self.press_accum_ms = 0.0;
                    self.state = TouchFsmState::Idle;
                    reason = "按下消抖期电容回落，判定为干扰毛刺".to_string();
                }
            }
            TouchFsmState::TouchHeld => {
                takeover_action = self.compute_touch_write_action(input);
                if effective_cap <= cfg.release_threshold {
                    self.release_accum_ms = input.dt_ms;
                    self.state = TouchFsmState::DebounceRelease;
                    reason = "电容低于松开阈值，启动松开消抖".to_string();
                }
            }
            TouchFsmState::DebounceRelease => {
                takeover_action = self.compute_touch_write_action(input);
                if effective_cap >= cfg.press_threshold {
                    self.release_accum_ms = 0.0;
                    self.state = TouchFsmState::TouchHeld;
                    reason = "松开消抖期重新触碰，保持触摸接管".to_string();
                } else if effective_cap <= cfg.release_threshold {
                    self.release_accum_ms += input.dt_ms;
                    if self.release_accum_ms >= cfg.release_debounce_ms {
                        self.release_accum_ms = 0.0;
                        self.hold_elapsed_ms = 0.0;
                        match input.automation_mode {
                            AutomationMode::Latch => {
                                self.latched_value = Some(input.fader_pos_norm);
                                takeover_action = TakeoverAction::HoldLatched {
                                    value_norm: input.fader_pos_norm,
                                };
                                self.state = TouchFsmState::ReleaseHold;
                                reason = "Latch 模式松开，保持锁定值".to_string();
                            }
                            AutomationMode::Touch => {
                                takeover_action = TakeoverAction::EndWrite {
                                    return_to_automation: true,
                                };
                                if cfg.release_hold_ms > 0.0 {
                                    self.state = TouchFsmState::ReleaseHold;
                                    reason = "Touch 模式松开，进入防反弹保持窗口".to_string();
                                } else {
                                    self.state = TouchFsmState::MotorReturn;
                                    reason = "Touch 模式松开，直接启动电机归位".to_string();
                                }
                            }
                            AutomationMode::Write => {
                                takeover_action = TakeoverAction::TriggerPunchOut;
                                self.state = TouchFsmState::ReleaseHold;
                                reason = "Write 模式松开，触发写回结束".to_string();
                            }
                            AutomationMode::Read | AutomationMode::Off => {
                                takeover_action = TakeoverAction::EndWrite {
                                    return_to_automation: matches!(
                                        input.automation_mode,
                                        AutomationMode::Read
                                    ),
                                };
                                self.state = TouchFsmState::Idle;
                                reason = "非写入模式松开，返回空闲".to_string();
                            }
                        }
                    }
                }
            }
            TouchFsmState::ReleaseHold => {
                if effective_cap >= cfg.press_threshold {
                    self.hold_elapsed_ms = 0.0;
                    self.press_accum_ms = input.dt_ms;
                    self.state = TouchFsmState::DebouncePress;
                    reason = "保持窗口内再次触碰，重新进入按下消抖".to_string();
                } else {
                    self.hold_elapsed_ms += input.dt_ms;
                    if let Some(val) = self.latched_value
                        && matches!(input.automation_mode, AutomationMode::Latch)
                    {
                        takeover_action = TakeoverAction::HoldLatched { value_norm: val };
                    }
                    if self.hold_elapsed_ms >= cfg.release_hold_ms {
                        self.hold_elapsed_ms = 0.0;
                        if matches!(input.automation_mode, AutomationMode::Touch)
                            && (input.fader_pos_norm - input.automation_target_norm).abs()
                                > cfg.motor_return_tolerance
                        {
                            self.state = TouchFsmState::MotorReturn;
                            reason = "保持窗口结束，启动电机平滑归位".to_string();
                        } else {
                            self.state = TouchFsmState::Idle;
                            reason = "保持窗口结束，返回空闲".to_string();
                        }
                    }
                }
            }
            TouchFsmState::MotorReturn => {
                if effective_cap >= cfg.press_threshold {
                    self.press_accum_ms = input.dt_ms;
                    self.fight_accum_ms = 0.0;
                    self.state = TouchFsmState::DebouncePress;
                    reason = "归位途中再次触碰，优先让渡人工控制".to_string();
                } else if self.check_servo_fight(
                    servo_error,
                    input.motor_current_norm,
                    input.dt_ms,
                    input.automation_mode,
                    cfg,
                ) {
                    self.enter_servo_fight_guard();
                    reason = "归位阶段检测到伺服打架，进入防打架保护".to_string();
                } else if servo_error <= cfg.motor_return_tolerance {
                    self.fight_accum_ms = 0.0;
                    self.state = TouchFsmState::Idle;
                    reason = "推子已平滑归位到自动化目标".to_string();
                }
            }
            TouchFsmState::ServoFightGuard => {
                self.cooldown_elapsed_ms += input.dt_ms;
                if effective_cap >= cfg.press_threshold {
                    self.cooldown_elapsed_ms = 0.0;
                    self.press_accum_ms = input.dt_ms;
                    self.last_fault = FaultKind::None;
                    self.state = TouchFsmState::DebouncePress;
                    reason = "保护状态下检测到人工触摸，切换至按下消抖".to_string();
                } else if self.cooldown_elapsed_ms >= cfg.servo_cooldown_ms
                    && servo_error <= cfg.servo_fight_error_threshold
                {
                    self.cooldown_elapsed_ms = 0.0;
                    self.fight_accum_ms = 0.0;
                    self.last_fault = FaultKind::None;
                    self.state = TouchFsmState::Idle;
                    reason = "伺服保护冷却完成且误差收敛，恢复空闲".to_string();
                }
            }
        }

        let record = if self.state != prev_state {
            self.transition_count += 1;
            Some(StateTransitionRecord {
                seq: self.transition_count,
                channel_id: self.channel_id,
                from: prev_state,
                to: self.state,
                reason,
                at_ms: self.total_elapsed_ms,
            })
        } else {
            None
        };

        let servo_command = self.compute_servo_command(input, cfg);
        let motor_enabled = !matches!(
            servo_command,
            ServoCommand::Disabled | ServoCommand::DampAndRelease { .. }
        );

        let output = FaderStepOutput {
            channel_id: self.channel_id,
            state: self.state,
            prev_state,
            touch_confirmed: self.touch_confirmed(),
            motor_enabled,
            servo_command,
            takeover_action,
            fault: self.last_fault,
            effective_capacitance: effective_cap,
            baseline_capacitance: self.baseline_capacitance,
            servo_error_norm: servo_error,
            transition_count: self.transition_count,
        };

        Ok((output, record))
    }

    fn update_idle_baseline(&mut self, raw_cap: f64, cfg: &TouchFsmConfig) {
        if raw_cap < cfg.release_threshold {
            let next = self.baseline_capacitance
                + cfg.baseline_alpha * (raw_cap - self.baseline_capacitance);
            if next <= cfg.max_baseline_drift {
                self.baseline_capacitance = next.clamp(0.0, 1.0);
                if self.calibration_status == CalibrationStatus::Uncalibrated {
                    self.calibration_status = CalibrationStatus::Tracking;
                }
            } else {
                self.last_fault = FaultKind::BaselineDrift;
            }
        }
    }

    fn check_servo_fight(
        &mut self,
        servo_error: f64,
        motor_current: f64,
        dt_ms: f64,
        mode: AutomationMode,
        cfg: &TouchFsmConfig,
    ) -> bool {
        if matches!(mode, AutomationMode::Off) {
            self.fight_accum_ms = 0.0;
            return false;
        }
        let over_error = servo_error >= cfg.servo_fight_error_threshold;
        let over_current = motor_current >= cfg.servo_fight_current_limit;
        if over_error && over_current {
            self.fight_accum_ms += dt_ms;
            self.fight_accum_ms >= cfg.servo_fight_duration_ms
        } else {
            self.fight_accum_ms = (self.fight_accum_ms - dt_ms * 0.5).max(0.0);
            false
        }
    }

    fn enter_servo_fight_guard(&mut self) {
        self.state = TouchFsmState::ServoFightGuard;
        self.fight_accum_ms = 0.0;
        self.cooldown_elapsed_ms = 0.0;
        self.last_fault = FaultKind::ServoFightDetected;
        self.servo_fight_events += 1;
    }

    fn compute_touch_write_action(&mut self, input: FaderFrameInput) -> TakeoverAction {
        if !input.transport_playing {
            return TakeoverAction::None;
        }
        match input.automation_mode {
            AutomationMode::Touch | AutomationMode::Write => TakeoverAction::WriteValue {
                value_norm: input.fader_pos_norm,
            },
            AutomationMode::Latch => {
                self.latched_value = Some(input.fader_pos_norm);
                TakeoverAction::WriteValue {
                    value_norm: input.fader_pos_norm,
                }
            }
            AutomationMode::Read | AutomationMode::Off => TakeoverAction::None,
        }
    }

    fn compute_servo_command(&self, input: FaderFrameInput, cfg: &TouchFsmConfig) -> ServoCommand {
        if matches!(input.automation_mode, AutomationMode::Off) {
            return ServoCommand::Disabled;
        }
        match self.state {
            TouchFsmState::TouchHeld
            | TouchFsmState::DebounceRelease
            | TouchFsmState::CalibrationLock => ServoCommand::Disabled,
            TouchFsmState::ServoFightGuard => ServoCommand::DampAndRelease { duty_limit: 0.15 },
            TouchFsmState::MotorReturn => ServoCommand::SmoothReturn {
                target_norm: input.automation_target_norm,
                slew_rate_per_sec: cfg.motor_return_slew_per_sec,
            },
            TouchFsmState::ReleaseHold => {
                if let Some(val) = self.latched_value
                    && matches!(input.automation_mode, AutomationMode::Latch)
                {
                    ServoCommand::TrackAutomation {
                        target_norm: val,
                        max_speed_per_sec: cfg.motor_track_max_speed_per_sec,
                    }
                } else {
                    ServoCommand::HoldCurrent
                }
            }
            TouchFsmState::DebouncePress => ServoCommand::HoldCurrent,
            TouchFsmState::Idle => {
                let target = if matches!(input.automation_mode, AutomationMode::Latch) {
                    self.latched_value.unwrap_or(input.automation_target_norm)
                } else {
                    input.automation_target_norm
                };
                if input.transport_playing
                    || (self.last_pos_norm - target).abs() > cfg.motor_return_tolerance
                {
                    ServoCommand::TrackAutomation {
                        target_norm: target,
                        max_speed_per_sec: cfg.motor_track_max_speed_per_sec,
                    }
                } else {
                    ServoCommand::HoldCurrent
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct MotorFaderTouchController {
    config: TouchFsmConfig,
    channels: BTreeMap<u32, FaderChannelFsm>,
    faulted_channels: BTreeSet<u32>,
    locked_channels: BTreeSet<u32>,
    audit_log: Vec<StateTransitionRecord>,
    global_seq: u64,
}

impl MotorFaderTouchController {
    pub fn new(config: TouchFsmConfig) -> Result<Self, TouchFsmError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            faulted_channels: BTreeSet::new(),
            locked_channels: BTreeSet::new(),
            audit_log: Vec::new(),
            global_seq: 0,
        })
    }

    pub fn config(&self) -> &TouchFsmConfig {
        &self.config
    }

    pub fn register_channel(
        &mut self,
        channel_id: u32,
        initial_pos_norm: f64,
    ) -> Result<(), TouchFsmError> {
        if self.channels.contains_key(&channel_id) {
            return Err(TouchFsmError::ChannelAlreadyRegistered { channel_id });
        }
        let fsm = FaderChannelFsm::new(channel_id, initial_pos_norm)?;
        self.channels.insert(channel_id, fsm);
        Ok(())
    }

    pub fn unregister_channel(&mut self, channel_id: u32) -> Result<(), TouchFsmError> {
        if self.channels.remove(&channel_id).is_none() {
            return Err(TouchFsmError::UnknownChannel { channel_id });
        }
        self.faulted_channels.remove(&channel_id);
        self.locked_channels.remove(&channel_id);
        Ok(())
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn channel_state(&self, channel_id: u32) -> Result<TouchFsmState, TouchFsmError> {
        self.channels
            .get(&channel_id)
            .map(FaderChannelFsm::state)
            .ok_or(TouchFsmError::UnknownChannel { channel_id })
    }

    pub fn channel_metrics(&self, channel_id: u32) -> Result<ChannelMetrics, TouchFsmError> {
        self.channels
            .get(&channel_id)
            .map(FaderChannelFsm::snapshot_metrics)
            .ok_or(TouchFsmError::UnknownChannel { channel_id })
    }

    pub fn faulted_channels(&self) -> &BTreeSet<u32> {
        &self.faulted_channels
    }

    pub fn locked_channels(&self) -> &BTreeSet<u32> {
        &self.locked_channels
    }

    pub fn audit_log(&self) -> &[StateTransitionRecord] {
        &self.audit_log
    }

    pub fn step_channel(
        &mut self,
        channel_id: u32,
        input: FaderFrameInput,
    ) -> Result<FaderStepOutput, TouchFsmError> {
        let cfg = self.config.clone();
        let fsm = self
            .channels
            .get_mut(&channel_id)
            .ok_or(TouchFsmError::UnknownChannel { channel_id })?;
        let (output, record) = fsm.step(input, &cfg)?;
        if output.fault.is_fault() {
            self.faulted_channels.insert(channel_id);
        } else {
            self.faulted_channels.remove(&channel_id);
        }
        if output.state == TouchFsmState::CalibrationLock {
            self.locked_channels.insert(channel_id);
        } else {
            self.locked_channels.remove(&channel_id);
        }
        if let Some(rec) = record {
            self.push_audit(rec);
        }
        Ok(output)
    }

    pub fn step_batch(
        &mut self,
        inputs: &BTreeMap<u32, FaderFrameInput>,
    ) -> Result<BTreeMap<u32, FaderStepOutput>, TouchFsmError> {
        let mut results = BTreeMap::new();
        for (&channel_id, &input) in inputs {
            let out = self.step_channel(channel_id, input)?;
            results.insert(channel_id, out);
        }
        Ok(results)
    }

    pub fn begin_calibration_lock(&mut self, channel_id: u32) -> Result<(), TouchFsmError> {
        let fsm = self
            .channels
            .get_mut(&channel_id)
            .ok_or(TouchFsmError::UnknownChannel { channel_id })?;
        if let Some((from, to, reason)) = fsm.begin_calibration_lock()? {
            self.locked_channels.insert(channel_id);
            let at_ms = fsm.total_elapsed_ms;
            self.push_audit(StateTransitionRecord {
                seq: 0,
                channel_id,
                from,
                to,
                reason,
                at_ms,
            });
        }
        Ok(())
    }

    pub fn finish_calibration_lock(
        &mut self,
        channel_id: u32,
        measured_baseline: f64,
    ) -> Result<(), TouchFsmError> {
        let max_drift = self.config.max_baseline_drift;
        let fsm = self
            .channels
            .get_mut(&channel_id)
            .ok_or(TouchFsmError::UnknownChannel { channel_id })?;
        match fsm.finish_calibration_lock(measured_baseline, max_drift) {
            Ok((from, to, reason)) => {
                self.locked_channels.remove(&channel_id);
                self.faulted_channels.remove(&channel_id);
                let at_ms = fsm.total_elapsed_ms;
                self.push_audit(StateTransitionRecord {
                    seq: 0,
                    channel_id,
                    from,
                    to,
                    reason,
                    at_ms,
                });
                Ok(())
            }
            Err(err) => {
                if fsm.last_fault().is_fault() {
                    self.faulted_channels.insert(channel_id);
                }
                Err(err)
            }
        }
    }

    pub fn clear_channel_fault(&mut self, channel_id: u32) -> Result<(), TouchFsmError> {
        let fsm = self
            .channels
            .get_mut(&channel_id)
            .ok_or(TouchFsmError::UnknownChannel { channel_id })?;
        let transition = fsm.clear_fault();
        let at_ms = fsm.total_elapsed_ms;
        self.faulted_channels.remove(&channel_id);
        if let Some((from, to, reason)) = transition {
            self.push_audit(StateTransitionRecord {
                seq: 0,
                channel_id,
                from,
                to,
                reason,
                at_ms,
            });
        }
        Ok(())
    }

    pub fn reset_all(&mut self) {
        for fsm in self.channels.values_mut() {
            fsm.reset();
        }
        self.faulted_channels.clear();
        self.locked_channels.clear();
    }

    pub fn export_summary(&self) -> ControllerSummary {
        let mut active_touch_channels = 0usize;
        let mut total_transitions = 0u64;
        let mut total_servo_fights = 0u64;
        for fsm in self.channels.values() {
            if fsm.touch_confirmed() {
                active_touch_channels += 1;
            }
            total_transitions += fsm.transition_count;
            total_servo_fights += fsm.servo_fight_events;
        }
        ControllerSummary {
            total_channels: self.channels.len(),
            active_touch_channels,
            faulted_channels: self.faulted_channels.len(),
            locked_channels: self.locked_channels.len(),
            total_transitions,
            total_servo_fights,
        }
    }

    fn push_audit(&mut self, mut rec: StateTransitionRecord) {
        self.global_seq += 1;
        rec.seq = self.global_seq;
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(rec);
    }
}

#[cfg(test)]
mod tests;
