use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FADER_RAW_MIN: u16 = 0;
const FADER_RAW_MAX: u16 = 16383;
const MIDI_DATA_MAX: u8 = 127;
const MAX_CHANNEL_INDEX: u8 = 8;
const MCU_TOUCH_NOTE_BASE: u8 = 0x68;
const MCU_TOUCH_NOTE_END: u8 = 0x70;
const DEFAULT_PICKUP_TOLERANCE: u16 = 128;
const DEFAULT_DEADBAND: u16 = 16;
const DEFAULT_TOUCH_DEBOUNCE_MS: u64 = 15;
const DEFAULT_RELEASE_GUARD_MS: u64 = 40;
const DEFAULT_MOTOR_SUPPRESS_MS: u64 = 60;
const DEFAULT_PICKUP_TIMEOUT_MS: u64 = 5000;
const DEFAULT_UNITY_RAW: u16 = 12400;
const DEFAULT_UNITY_SNAP_WINDOW: u16 = 96;
const DEFAULT_MAX_STEP_PER_TICK: u16 = 1024;
const MAX_PICKUP_TOLERANCE: u16 = 4096;
const MAX_DEADBAND: u16 = 1024;
const MAX_BANK_OFFSET: u16 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuFaderSpecError {
    InvalidChannel { channel: u8 },
    RawOutOfRange { value: u16 },
    InvalidDataByte { label: &'static str, value: u8 },
    NormalizedNotFinite,
    NormalizedOutOfRange { bits: u64 },
    InvalidTouchNote { note: u8 },
    InvalidThreshold { name: &'static str, value: u16 },
    InvalidTimeout { name: &'static str, value: u64 },
    InvalidTimestamp { previous_ms: u64, current_ms: u64 },
    DuplicateChannelConfig { channel: u8 },
    ChannelNotConfigured { channel: u8 },
    InvalidBankOffset { bank: u16 },
}

impl fmt::Display for McuFaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MCU 推子通道编号：{channel}，允许范围为 0..=8")
            }
            Self::RawOutOfRange { value } => {
                write!(f, "推子原始值超出 14 位范围：{value}，允许范围为 0..=16383")
            }
            Self::InvalidDataByte { label, value } => {
                write!(
                    f,
                    "MIDI 数据字节 {label} 超出范围：{value}，允许范围为 0..=127"
                )
            }
            Self::NormalizedNotFinite => write!(f, "归一化推子值必须为有限实数"),
            Self::NormalizedOutOfRange { bits } => {
                let value = f64::from_bits(*bits);
                write!(f, "归一化推子值超出范围：{value:.6}，允许范围为 0.0..=1.0")
            }
            Self::InvalidTouchNote { note } => {
                write!(f, "无效的 MCU 触摸音符编号：{note}，允许范围为 104..=112")
            }
            Self::InvalidThreshold { name, value } => {
                write!(f, "配置阈值 {name} 非法：{value}")
            }
            Self::InvalidTimeout { name, value } => {
                write!(f, "配置时间参数 {name} 非法：{value} 毫秒")
            }
            Self::InvalidTimestamp {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "事件时间戳发生回退：上一时刻 {previous_ms} 毫秒，当前时刻 {current_ms} 毫秒"
            ),
            Self::DuplicateChannelConfig { channel } => {
                write!(f, "推子通道 {channel} 已注册，禁止重复配置")
            }
            Self::ChannelNotConfigured { channel } => {
                write!(f, "推子通道 {channel} 尚未注册配置")
            }
            Self::InvalidBankOffset { bank } => {
                write!(f, "推子组偏移量 {bank} 超出上限 {MAX_BANK_OFFSET}")
            }
        }
    }
}

impl Error for McuFaderSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FaderRawValue(u16);

impl FaderRawValue {
    pub fn new(value: u16) -> Result<Self, McuFaderSpecError> {
        if value > FADER_RAW_MAX {
            return Err(McuFaderSpecError::RawOutOfRange { value });
        }
        Ok(Self(value))
    }

    pub fn from_pitch_bend(lsb: u8, msb: u8) -> Result<Self, McuFaderSpecError> {
        if lsb > MIDI_DATA_MAX {
            return Err(McuFaderSpecError::InvalidDataByte {
                label: "LSB",
                value: lsb,
            });
        }
        if msb > MIDI_DATA_MAX {
            return Err(McuFaderSpecError::InvalidDataByte {
                label: "MSB",
                value: msb,
            });
        }
        let combined = ((msb as u16) << 7) | (lsb as u16);
        Ok(Self(combined))
    }

    pub fn to_pitch_bend(self) -> (u8, u8) {
        let lsb = (self.0 & 0x7f) as u8;
        let msb = ((self.0 >> 7) & 0x7f) as u8;
        (lsb, msb)
    }

    pub fn from_normalized(value: f64) -> Result<Self, McuFaderSpecError> {
        if !value.is_finite() {
            return Err(McuFaderSpecError::NormalizedNotFinite);
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(McuFaderSpecError::NormalizedOutOfRange {
                bits: value.to_bits(),
            });
        }
        let scaled = (value * (FADER_RAW_MAX as f64)).round();
        let raw = scaled.clamp(FADER_RAW_MIN as f64, FADER_RAW_MAX as f64) as u16;
        Ok(Self(raw))
    }

    pub fn to_normalized(self) -> f64 {
        (self.0 as f64) / (FADER_RAW_MAX as f64)
    }

    pub fn get(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchEventKind {
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderPickupMode {
    MotorFollow,
    ValuePickup,
    RelativeScale,
    ImmediateJump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderPickupPhase {
    IdleMotorTracking,
    TouchedArmedPickup,
    TouchedLatched,
    ReleasedReturning,
    SuppressedEcho,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDirection {
    Up,
    Down,
    Stationary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuFaderConfig {
    pub pickup_mode: FaderPickupMode,
    pub automation_mode: AutomationMode,
    pub pickup_tolerance_raw: u16,
    pub deadband_raw: u16,
    pub touch_debounce_ms: u64,
    pub release_guard_ms: u64,
    pub motor_suppress_ms: u64,
    pub pickup_timeout_ms: u64,
    pub unity_raw: u16,
    pub unity_snap_window_raw: u16,
    pub max_step_per_tick_raw: u16,
}

impl Default for McuFaderConfig {
    fn default() -> Self {
        Self {
            pickup_mode: FaderPickupMode::ValuePickup,
            automation_mode: AutomationMode::Touch,
            pickup_tolerance_raw: DEFAULT_PICKUP_TOLERANCE,
            deadband_raw: DEFAULT_DEADBAND,
            touch_debounce_ms: DEFAULT_TOUCH_DEBOUNCE_MS,
            release_guard_ms: DEFAULT_RELEASE_GUARD_MS,
            motor_suppress_ms: DEFAULT_MOTOR_SUPPRESS_MS,
            pickup_timeout_ms: DEFAULT_PICKUP_TIMEOUT_MS,
            unity_raw: DEFAULT_UNITY_RAW,
            unity_snap_window_raw: DEFAULT_UNITY_SNAP_WINDOW,
            max_step_per_tick_raw: DEFAULT_MAX_STEP_PER_TICK,
        }
    }
}

impl McuFaderConfig {
    pub fn validate(&self) -> Result<(), McuFaderSpecError> {
        if self.pickup_tolerance_raw == 0 || self.pickup_tolerance_raw > MAX_PICKUP_TOLERANCE {
            return Err(McuFaderSpecError::InvalidThreshold {
                name: "pickup_tolerance_raw",
                value: self.pickup_tolerance_raw,
            });
        }
        if self.deadband_raw > MAX_DEADBAND {
            return Err(McuFaderSpecError::InvalidThreshold {
                name: "deadband_raw",
                value: self.deadband_raw,
            });
        }
        if self.unity_raw > FADER_RAW_MAX {
            return Err(McuFaderSpecError::InvalidThreshold {
                name: "unity_raw",
                value: self.unity_raw,
            });
        }
        if self.unity_snap_window_raw > MAX_PICKUP_TOLERANCE {
            return Err(McuFaderSpecError::InvalidThreshold {
                name: "unity_snap_window_raw",
                value: self.unity_snap_window_raw,
            });
        }
        if self.max_step_per_tick_raw == 0 || self.max_step_per_tick_raw > FADER_RAW_MAX {
            return Err(McuFaderSpecError::InvalidThreshold {
                name: "max_step_per_tick_raw",
                value: self.max_step_per_tick_raw,
            });
        }
        if self.pickup_timeout_ms == 0 {
            return Err(McuFaderSpecError::InvalidTimeout {
                name: "pickup_timeout_ms",
                value: self.pickup_timeout_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FaderOutputCommand {
    WriteHostValue {
        channel: u8,
        raw: u16,
        normalized: f64,
    },
    SendMotorTarget {
        channel: u8,
        raw: u16,
        pitch_bend_lsb: u8,
        pitch_bend_msb: u8,
    },
    SetAutomationWrite {
        channel: u8,
        writing: bool,
    },
    RecordPickupLocked {
        channel: u8,
        physical_raw: u16,
        host_raw: u16,
    },
    RecordPickupAcquired {
        channel: u8,
        raw: u16,
    },
    SuppressMotorEcho {
        channel: u8,
        until_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderAuditKind {
    TouchPressed,
    TouchReleased,
    PickupArmed,
    PickupAcquired,
    HostUpdated,
    MotorDispatched,
    EchoSuppressed,
    BankSwitched,
    ReturnCompleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaderAuditRecord {
    pub channel: u8,
    pub timestamp_ms: u64,
    pub kind: FaderAuditKind,
    pub raw_value: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelFaderState {
    pub channel: u8,
    pub config: McuFaderConfig,
    pub phase: FaderPickupPhase,
    pub physical_raw: u16,
    pub host_raw: u16,
    pub motor_target_raw: u16,
    pub touched: bool,
    pub pickup_armed: bool,
    pub automation_writing: bool,
    pub last_event_ms: u64,
    pub touch_start_ms: Option<u64>,
    pub release_ms: Option<u64>,
    pub suppress_until_ms: Option<u64>,
    pub pickup_armed_ms: Option<u64>,
    pub last_direction: MoveDirection,
    pub last_relative_anchor_raw: Option<u16>,
    pub touch_count: u64,
    pub takeover_count: u64,
    pub echo_suppressed_count: u64,
    pub motor_command_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuBankSnapshot {
    pub active_bank: u16,
    pub channel_count: usize,
    pub touched_channels: BTreeSet<u8>,
    pub writing_channels: BTreeSet<u8>,
    pub pending_pickup_channels: BTreeSet<u8>,
    pub audit_count: usize,
    pub channels: BTreeMap<u8, ChannelFaderState>,
}

#[derive(Debug, Clone)]
pub struct McuFaderBankSpec {
    active_bank: u16,
    last_global_ms: u64,
    channels: BTreeMap<u8, ChannelFaderState>,
    touched_channels: BTreeSet<u8>,
    writing_channels: BTreeSet<u8>,
    pending_pickup_channels: BTreeSet<u8>,
    audit_log: Vec<FaderAuditRecord>,
}

impl Default for McuFaderBankSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl McuFaderBankSpec {
    pub fn new() -> Self {
        Self {
            active_bank: 0,
            last_global_ms: 0,
            channels: BTreeMap::new(),
            touched_channels: BTreeSet::new(),
            writing_channels: BTreeSet::new(),
            pending_pickup_channels: BTreeSet::new(),
            audit_log: Vec::new(),
        }
    }

    pub fn active_bank(&self) -> u16 {
        self.active_bank
    }

    pub fn audit_log(&self) -> &[FaderAuditRecord] {
        &self.audit_log
    }

    pub fn channel_state(&self, channel: u8) -> Result<&ChannelFaderState, McuFaderSpecError> {
        validate_channel(channel)?;
        self.channels
            .get(&channel)
            .ok_or(McuFaderSpecError::ChannelNotConfigured { channel })
    }

    pub fn register_channel(
        &mut self,
        channel: u8,
        config: McuFaderConfig,
        initial_host_raw: u16,
    ) -> Result<(), McuFaderSpecError> {
        validate_channel(channel)?;
        config.validate()?;
        let valid_raw = FaderRawValue::new(initial_host_raw)?.get();
        if self.channels.contains_key(&channel) {
            return Err(McuFaderSpecError::DuplicateChannelConfig { channel });
        }
        let state = ChannelFaderState {
            channel,
            config,
            phase: FaderPickupPhase::IdleMotorTracking,
            physical_raw: valid_raw,
            host_raw: valid_raw,
            motor_target_raw: valid_raw,
            touched: false,
            pickup_armed: false,
            automation_writing: false,
            last_event_ms: self.last_global_ms,
            touch_start_ms: None,
            release_ms: None,
            suppress_until_ms: None,
            pickup_armed_ms: None,
            last_direction: MoveDirection::Stationary,
            last_relative_anchor_raw: None,
            touch_count: 0,
            takeover_count: 0,
            echo_suppressed_count: 0,
            motor_command_count: 0,
        };
        self.channels.insert(channel, state);
        Ok(())
    }

    pub fn register_default_bank(&mut self) -> Result<(), McuFaderSpecError> {
        for channel in 0..=MAX_CHANNEL_INDEX {
            self.register_channel(channel, McuFaderConfig::default(), 0)?;
        }
        Ok(())
    }

    pub fn map_touch_note(note: u8) -> Result<u8, McuFaderSpecError> {
        if !(MCU_TOUCH_NOTE_BASE..=MCU_TOUCH_NOTE_END).contains(&note) {
            return Err(McuFaderSpecError::InvalidTouchNote { note });
        }
        Ok(note - MCU_TOUCH_NOTE_BASE)
    }

    pub fn handle_touch_note(
        &mut self,
        note: u8,
        velocity: u8,
        now_ms: u64,
    ) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        let channel = Self::map_touch_note(note)?;
        if velocity > MIDI_DATA_MAX {
            return Err(McuFaderSpecError::InvalidDataByte {
                label: "velocity",
                value: velocity,
            });
        }
        let kind = if velocity == 0 {
            TouchEventKind::Release
        } else {
            TouchEventKind::Press
        };
        self.handle_touch_event(channel, kind, now_ms)
    }

    pub fn handle_touch_event(
        &mut self,
        channel: u8,
        kind: TouchEventKind,
        now_ms: u64,
    ) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        validate_channel(channel)?;
        self.advance_timestamp(now_ms)?;
        let mut commands = Vec::new();
        let mut audits = Vec::new();

        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(McuFaderSpecError::ChannelNotConfigured { channel })?;
        state.last_event_ms = now_ms;

        match kind {
            TouchEventKind::Press => {
                if let Some(release_ms) = state.release_ms
                    && now_ms.saturating_sub(release_ms) < state.config.touch_debounce_ms
                {
                    state.echo_suppressed_count += 1;
                    audits.push(FaderAuditRecord {
                        channel,
                        timestamp_ms: now_ms,
                        kind: FaderAuditKind::EchoSuppressed,
                        raw_value: state.physical_raw,
                    });
                    self.audit_log.extend(audits);
                    return Ok(commands);
                }
                state.touched = true;
                state.touch_start_ms = Some(now_ms);
                state.suppress_until_ms = None;
                state.touch_count += 1;
                state.last_relative_anchor_raw = Some(state.physical_raw);
                self.touched_channels.insert(channel);

                audits.push(FaderAuditRecord {
                    channel,
                    timestamp_ms: now_ms,
                    kind: FaderAuditKind::TouchPressed,
                    raw_value: state.physical_raw,
                });

                let diff = abs_diff_u16(state.physical_raw, state.host_raw);
                let requires_pickup =
                    matches!(state.config.pickup_mode, FaderPickupMode::ValuePickup)
                        && diff > state.config.pickup_tolerance_raw;

                if requires_pickup {
                    state.phase = FaderPickupPhase::TouchedArmedPickup;
                    state.pickup_armed = true;
                    state.pickup_armed_ms = Some(now_ms);
                    self.pending_pickup_channels.insert(channel);
                    commands.push(FaderOutputCommand::RecordPickupLocked {
                        channel,
                        physical_raw: state.physical_raw,
                        host_raw: state.host_raw,
                    });
                    audits.push(FaderAuditRecord {
                        channel,
                        timestamp_ms: now_ms,
                        kind: FaderAuditKind::PickupArmed,
                        raw_value: state.physical_raw,
                    });
                } else {
                    state.phase = FaderPickupPhase::TouchedLatched;
                    state.pickup_armed = false;
                    state.pickup_armed_ms = None;
                    state.takeover_count += 1;
                    self.pending_pickup_channels.remove(&channel);
                    if should_write_on_touch(state.config.automation_mode) {
                        state.automation_writing = true;
                        self.writing_channels.insert(channel);
                        commands.push(FaderOutputCommand::SetAutomationWrite {
                            channel,
                            writing: true,
                        });
                    }
                    audits.push(FaderAuditRecord {
                        channel,
                        timestamp_ms: now_ms,
                        kind: FaderAuditKind::PickupAcquired,
                        raw_value: state.physical_raw,
                    });
                }
            }
            TouchEventKind::Release => {
                state.touched = false;
                state.release_ms = Some(now_ms);
                state.last_relative_anchor_raw = None;
                state.pickup_armed = false;
                state.pickup_armed_ms = None;
                self.touched_channels.remove(&channel);
                self.pending_pickup_channels.remove(&channel);

                let suppress_until = now_ms.saturating_add(state.config.motor_suppress_ms);
                state.suppress_until_ms = Some(suppress_until);
                commands.push(FaderOutputCommand::SuppressMotorEcho {
                    channel,
                    until_ms: suppress_until,
                });
                audits.push(FaderAuditRecord {
                    channel,
                    timestamp_ms: now_ms,
                    kind: FaderAuditKind::TouchReleased,
                    raw_value: state.physical_raw,
                });

                match state.config.automation_mode {
                    AutomationMode::Touch | AutomationMode::Trim => {
                        if state.automation_writing {
                            state.automation_writing = false;
                            self.writing_channels.remove(&channel);
                            commands.push(FaderOutputCommand::SetAutomationWrite {
                                channel,
                                writing: false,
                            });
                        }
                        if abs_diff_u16(state.physical_raw, state.host_raw)
                            > state.config.deadband_raw
                        {
                            state.phase = FaderPickupPhase::ReleasedReturning;
                            state.motor_target_raw = state.host_raw;
                        } else {
                            state.phase = FaderPickupPhase::SuppressedEcho;
                        }
                    }
                    AutomationMode::Latch | AutomationMode::Write => {
                        state.phase = FaderPickupPhase::SuppressedEcho;
                    }
                    AutomationMode::Read | AutomationMode::Off => {
                        state.automation_writing = false;
                        self.writing_channels.remove(&channel);
                        if abs_diff_u16(state.physical_raw, state.host_raw)
                            > state.config.deadband_raw
                            && state.config.pickup_mode == FaderPickupMode::MotorFollow
                        {
                            state.phase = FaderPickupPhase::ReleasedReturning;
                            state.motor_target_raw = state.host_raw;
                        } else {
                            state.phase = FaderPickupPhase::SuppressedEcho;
                        }
                    }
                }
            }
        }

        self.audit_log.extend(audits);
        Ok(commands)
    }

    pub fn handle_physical_pitch_bend(
        &mut self,
        channel: u8,
        lsb: u8,
        msb: u8,
        now_ms: u64,
    ) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        let raw = FaderRawValue::from_pitch_bend(lsb, msb)?;
        self.handle_physical_fader(channel, raw.get(), now_ms)
    }

    pub fn handle_physical_fader(
        &mut self,
        channel: u8,
        raw: u16,
        now_ms: u64,
    ) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        validate_channel(channel)?;
        let valid_raw = FaderRawValue::new(raw)?.get();
        self.advance_timestamp(now_ms)?;

        let mut commands = Vec::new();
        let mut audits = Vec::new();
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(McuFaderSpecError::ChannelNotConfigured { channel })?;
        state.last_event_ms = now_ms;

        if !state.touched
            && let Some(until_ms) = state.suppress_until_ms
            && now_ms <= until_ms
        {
            state.echo_suppressed_count += 1;
            audits.push(FaderAuditRecord {
                channel,
                timestamp_ms: now_ms,
                kind: FaderAuditKind::EchoSuppressed,
                raw_value: valid_raw,
            });
            self.audit_log.extend(audits);
            return Ok(commands);
        }

        let snapped_raw = apply_unity_snap_internal(
            valid_raw,
            state.config.unity_raw,
            state.config.unity_snap_window_raw,
        );
        let prev_physical = state.physical_raw;
        let movement = abs_diff_u16(snapped_raw, prev_physical);
        if movement <= state.config.deadband_raw && snapped_raw != state.config.unity_raw {
            return Ok(commands);
        }

        state.last_direction = if snapped_raw > prev_physical {
            MoveDirection::Up
        } else if snapped_raw < prev_physical {
            MoveDirection::Down
        } else {
            MoveDirection::Stationary
        };
        state.physical_raw = snapped_raw;

        if !state.touched {
            if state.config.pickup_mode == FaderPickupMode::MotorFollow {
                state.echo_suppressed_count += 1;
                audits.push(FaderAuditRecord {
                    channel,
                    timestamp_ms: now_ms,
                    kind: FaderAuditKind::EchoSuppressed,
                    raw_value: snapped_raw,
                });
                self.audit_log.extend(audits);
                return Ok(commands);
            }
            if state.config.pickup_mode == FaderPickupMode::ValuePickup
                && !crossed_or_within(
                    prev_physical,
                    snapped_raw,
                    state.host_raw,
                    state.config.pickup_tolerance_raw,
                )
            {
                state.phase = FaderPickupPhase::TouchedArmedPickup;
                state.pickup_armed = true;
                self.pending_pickup_channels.insert(channel);
                commands.push(FaderOutputCommand::RecordPickupLocked {
                    channel,
                    physical_raw: snapped_raw,
                    host_raw: state.host_raw,
                });
                self.audit_log.extend(audits);
                return Ok(commands);
            }
        }

        match state.config.pickup_mode {
            FaderPickupMode::ValuePickup => {
                if state.pickup_armed {
                    let acquired = crossed_or_within(
                        prev_physical,
                        snapped_raw,
                        state.host_raw,
                        state.config.pickup_tolerance_raw,
                    );
                    if !acquired {
                        commands.push(FaderOutputCommand::RecordPickupLocked {
                            channel,
                            physical_raw: snapped_raw,
                            host_raw: state.host_raw,
                        });
                        self.audit_log.extend(audits);
                        return Ok(commands);
                    }
                    state.pickup_armed = false;
                    state.pickup_armed_ms = None;
                    state.phase = FaderPickupPhase::TouchedLatched;
                    state.takeover_count += 1;
                    self.pending_pickup_channels.remove(&channel);
                    commands.push(FaderOutputCommand::RecordPickupAcquired {
                        channel,
                        raw: snapped_raw,
                    });
                    if state.touched && should_write_on_touch(state.config.automation_mode) {
                        state.automation_writing = true;
                        self.writing_channels.insert(channel);
                        commands.push(FaderOutputCommand::SetAutomationWrite {
                            channel,
                            writing: true,
                        });
                    }
                    audits.push(FaderAuditRecord {
                        channel,
                        timestamp_ms: now_ms,
                        kind: FaderAuditKind::PickupAcquired,
                        raw_value: snapped_raw,
                    });
                }
                emit_host_write(state, snapped_raw, &mut commands);
            }
            FaderPickupMode::RelativeScale => {
                let anchor = state.last_relative_anchor_raw.unwrap_or(prev_physical);
                let next_host = compute_relative_target(anchor, snapped_raw, state.host_raw);
                state.last_relative_anchor_raw = Some(snapped_raw);
                state.phase = FaderPickupPhase::TouchedLatched;
                state.pickup_armed = false;
                self.pending_pickup_channels.remove(&channel);
                emit_host_write(state, next_host, &mut commands);
            }
            FaderPickupMode::MotorFollow | FaderPickupMode::ImmediateJump => {
                state.phase = FaderPickupPhase::TouchedLatched;
                state.pickup_armed = false;
                self.pending_pickup_channels.remove(&channel);
                emit_host_write(state, snapped_raw, &mut commands);
            }
        }

        self.audit_log.extend(audits);
        Ok(commands)
    }

    pub fn handle_host_automation_update(
        &mut self,
        channel: u8,
        host_raw: u16,
        now_ms: u64,
    ) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        validate_channel(channel)?;
        let valid_raw = FaderRawValue::new(host_raw)?.get();
        self.advance_timestamp(now_ms)?;

        let mut commands = Vec::new();
        let mut audits = Vec::new();
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(McuFaderSpecError::ChannelNotConfigured { channel })?;
        state.last_event_ms = now_ms;
        state.host_raw = valid_raw;

        audits.push(FaderAuditRecord {
            channel,
            timestamp_ms: now_ms,
            kind: FaderAuditKind::HostUpdated,
            raw_value: valid_raw,
        });

        if state.touched || state.automation_writing {
            self.audit_log.extend(audits);
            return Ok(commands);
        }

        state.motor_target_raw = valid_raw;
        if state.config.pickup_mode == FaderPickupMode::MotorFollow {
            let next_pos = step_towards(
                state.physical_raw,
                state.motor_target_raw,
                state.config.max_step_per_tick_raw,
            );
            if next_pos != state.physical_raw {
                state.physical_raw = next_pos;
                let (lsb, msb) = FaderRawValue(next_pos).to_pitch_bend();
                state.motor_command_count += 1;
                let suppress_until = now_ms.saturating_add(state.config.motor_suppress_ms);
                state.suppress_until_ms = Some(suppress_until);
                commands.push(FaderOutputCommand::SendMotorTarget {
                    channel,
                    raw: next_pos,
                    pitch_bend_lsb: lsb,
                    pitch_bend_msb: msb,
                });
                audits.push(FaderAuditRecord {
                    channel,
                    timestamp_ms: now_ms,
                    kind: FaderAuditKind::MotorDispatched,
                    raw_value: next_pos,
                });
            }
        }

        self.audit_log.extend(audits);
        Ok(commands)
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        self.advance_timestamp(now_ms)?;
        let mut commands = Vec::new();
        let mut audits = Vec::new();

        for (channel, state) in &mut self.channels {
            if state.phase == FaderPickupPhase::TouchedArmedPickup
                && let Some(armed_ms) = state.pickup_armed_ms
                && now_ms.saturating_sub(armed_ms) >= state.config.pickup_timeout_ms
            {
                state.pickup_armed = false;
                state.pickup_armed_ms = None;
                self.pending_pickup_channels.remove(channel);
            }

            if state.phase == FaderPickupPhase::SuppressedEcho
                && let Some(until_ms) = state.suppress_until_ms
                && now_ms > until_ms
            {
                state.suppress_until_ms = None;
                state.phase = FaderPickupPhase::IdleMotorTracking;
            }

            if state.phase == FaderPickupPhase::ReleasedReturning && !state.touched {
                let next_pos = step_towards(
                    state.physical_raw,
                    state.motor_target_raw,
                    state.config.max_step_per_tick_raw,
                );
                state.physical_raw = next_pos;
                let (lsb, msb) = FaderRawValue(next_pos).to_pitch_bend();
                state.motor_command_count += 1;
                let suppress_until = now_ms.saturating_add(state.config.release_guard_ms);
                state.suppress_until_ms = Some(suppress_until);
                commands.push(FaderOutputCommand::SendMotorTarget {
                    channel: *channel,
                    raw: next_pos,
                    pitch_bend_lsb: lsb,
                    pitch_bend_msb: msb,
                });
                audits.push(FaderAuditRecord {
                    channel: *channel,
                    timestamp_ms: now_ms,
                    kind: FaderAuditKind::MotorDispatched,
                    raw_value: next_pos,
                });
                if next_pos == state.motor_target_raw {
                    state.phase = FaderPickupPhase::IdleMotorTracking;
                    audits.push(FaderAuditRecord {
                        channel: *channel,
                        timestamp_ms: now_ms,
                        kind: FaderAuditKind::ReturnCompleted,
                        raw_value: next_pos,
                    });
                }
            }
        }

        self.audit_log.extend(audits);
        Ok(commands)
    }

    pub fn switch_bank(
        &mut self,
        bank_offset: u16,
        host_values: &BTreeMap<u8, u16>,
        now_ms: u64,
    ) -> Result<Vec<FaderOutputCommand>, McuFaderSpecError> {
        if bank_offset > MAX_BANK_OFFSET {
            return Err(McuFaderSpecError::InvalidBankOffset { bank: bank_offset });
        }
        self.advance_timestamp(now_ms)?;

        let mut commands = Vec::new();
        let mut audits = Vec::new();
        self.active_bank = bank_offset;
        self.touched_channels.clear();
        self.writing_channels.clear();
        self.pending_pickup_channels.clear();

        for (channel, raw) in host_values {
            validate_channel(*channel)?;
            FaderRawValue::new(*raw)?;
        }

        for (channel, state) in &mut self.channels {
            let target_raw = host_values.get(channel).copied().unwrap_or(0);
            state.touched = false;
            state.pickup_armed = false;
            state.pickup_armed_ms = None;
            state.automation_writing = false;
            state.last_relative_anchor_raw = None;
            state.host_raw = target_raw;
            state.motor_target_raw = target_raw;
            state.physical_raw = target_raw;
            state.phase = FaderPickupPhase::SuppressedEcho;
            let suppress_until = now_ms.saturating_add(state.config.motor_suppress_ms);
            state.suppress_until_ms = Some(suppress_until);
            state.last_event_ms = now_ms;
            state.motor_command_count += 1;

            let (lsb, msb) = FaderRawValue(target_raw).to_pitch_bend();
            commands.push(FaderOutputCommand::SendMotorTarget {
                channel: *channel,
                raw: target_raw,
                pitch_bend_lsb: lsb,
                pitch_bend_msb: msb,
            });
            audits.push(FaderAuditRecord {
                channel: *channel,
                timestamp_ms: now_ms,
                kind: FaderAuditKind::BankSwitched,
                raw_value: target_raw,
            });
        }

        self.audit_log.extend(audits);
        Ok(commands)
    }

    pub fn apply_unity_snap(&self, channel: u8, raw: u16) -> Result<u16, McuFaderSpecError> {
        let state = self.channel_state(channel)?;
        let valid_raw = FaderRawValue::new(raw)?.get();
        Ok(apply_unity_snap_internal(
            valid_raw,
            state.config.unity_raw,
            state.config.unity_snap_window_raw,
        ))
    }

    pub fn snapshot(&self) -> McuBankSnapshot {
        McuBankSnapshot {
            active_bank: self.active_bank,
            channel_count: self.channels.len(),
            touched_channels: self.touched_channels.clone(),
            writing_channels: self.writing_channels.clone(),
            pending_pickup_channels: self.pending_pickup_channels.clone(),
            audit_count: self.audit_log.len(),
            channels: self.channels.clone(),
        }
    }

    fn advance_timestamp(&mut self, now_ms: u64) -> Result<(), McuFaderSpecError> {
        if now_ms < self.last_global_ms {
            return Err(McuFaderSpecError::InvalidTimestamp {
                previous_ms: self.last_global_ms,
                current_ms: now_ms,
            });
        }
        self.last_global_ms = now_ms;
        Ok(())
    }
}

fn validate_channel(channel: u8) -> Result<(), McuFaderSpecError> {
    if channel > MAX_CHANNEL_INDEX {
        return Err(McuFaderSpecError::InvalidChannel { channel });
    }
    Ok(())
}

fn abs_diff_u16(a: u16, b: u16) -> u16 {
    a.abs_diff(b)
}

fn should_write_on_touch(mode: AutomationMode) -> bool {
    matches!(
        mode,
        AutomationMode::Touch
            | AutomationMode::Latch
            | AutomationMode::Write
            | AutomationMode::Trim
    )
}

fn apply_unity_snap_internal(raw: u16, unity_raw: u16, window: u16) -> u16 {
    if abs_diff_u16(raw, unity_raw) <= window {
        unity_raw
    } else {
        raw
    }
}

fn crossed_or_within(prev: u16, current: u16, target: u16, tolerance: u16) -> bool {
    if abs_diff_u16(current, target) <= tolerance {
        return true;
    }
    let crossed_up = prev < target && current > target;
    let crossed_down = prev > target && current < target;
    crossed_up || crossed_down
}

fn step_towards(current: u16, target: u16, max_step: u16) -> u16 {
    if current == target {
        return current;
    }
    let delta = abs_diff_u16(current, target);
    let step = delta.min(max_step);
    if current < target {
        current.saturating_add(step)
    } else {
        current.saturating_sub(step)
    }
}

fn compute_relative_target(anchor: u16, current: u16, host: u16) -> u16 {
    if current == anchor {
        return host;
    }
    if current > anchor {
        let physical_rem = (FADER_RAW_MAX - anchor) as f64;
        if physical_rem <= 0.0 {
            return FADER_RAW_MAX;
        }
        let ratio = ((current - anchor) as f64) / physical_rem;
        let host_rem = (FADER_RAW_MAX - host) as f64;
        let next = (host as f64) + ratio * host_rem;
        next.round().clamp(0.0, FADER_RAW_MAX as f64) as u16
    } else {
        let physical_rem = anchor as f64;
        if physical_rem <= 0.0 {
            return FADER_RAW_MIN;
        }
        let ratio = ((anchor - current) as f64) / physical_rem;
        let host_rem = host as f64;
        let next = (host as f64) - ratio * host_rem;
        next.round().clamp(0.0, FADER_RAW_MAX as f64) as u16
    }
}

fn emit_host_write(
    state: &mut ChannelFaderState,
    raw: u16,
    commands: &mut Vec<FaderOutputCommand>,
) {
    let clamped = raw.min(FADER_RAW_MAX);
    state.host_raw = clamped;
    state.motor_target_raw = clamped;
    commands.push(FaderOutputCommand::WriteHostValue {
        channel: state.channel,
        raw: clamped,
        normalized: FaderRawValue(clamped).to_normalized(),
    });
}

#[cfg(test)]
mod tests;
