use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_STATUS_NOTE_ON_CH0: u8 = 0x90;
const MIDI_STATUS_CC_CH0: u8 = 0xB0;
const HUI_PING_NOTE: u8 = 0x00;
const HUI_PING_VELOCITY: u8 = 0x00;
const HUI_ZONE_SELECT_CC: u8 = 0x0F;
const HUI_PORT_SWITCH_CC: u8 = 0x2F;
const HUI_LED_ZONE_CC: u8 = 0x0C;
const HUI_LED_PORT_CC: u8 = 0x2C;
const HUI_PORT_ACTIVE_BIT: u8 = 0x40;
const HUI_PORT_INDEX_MASK: u8 = 0x0F;
const HUI_CHANNEL_COUNT: u8 = 8;
const HUI_MAX_PORT_INDEX: u8 = 7;
const HUI_MAX_DATA_BYTE: u8 = 0x7F;
const HUI_MAX_ZONE_BYTE: u8 = 0x1F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HuiSpecError {
    InvalidMidiByte { byte: u8 },
    InvalidStatusByte { status: u8 },
    InvalidChannel { channel: u8 },
    InvalidZone { zone: u8 },
    InvalidPort { port: u8 },
    InvalidSwitchPair { first_cc: u8, second_cc: u8 },
    InvalidLedByte { zone: u8, raw_port_byte: u8 },
    InvalidTimestamp { previous_ms: u64, current_ms: u64 },
    InvalidTimeout { timeout_ms: u64 },
    InvalidPingInterval { interval_ms: u64 },
    InvalidMaxMissedPings { max_missed_pings: u32 },
    OrphanPortWithoutZone { cc: u8, data: u8 },
    ZoneRangeOverflow { zone: u8 },
}

impl fmt::Display for HuiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiByte { byte } => {
                write!(
                    f,
                    "非法的 MIDI 数据字节：0x{byte:02X}（必须小于或等于 0x7F）"
                )
            }
            Self::InvalidStatusByte { status } => {
                write!(f, "不支持的 HUI 状态字节：0x{status:02X}")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "非法的 HUI 通道索引：{channel}（有效范围为 0..=7）")
            }
            Self::InvalidZone { zone } => {
                write!(
                    f,
                    "非法的 HUI Zone 编号：0x{zone:02X}（有效范围为 0x00..=0x1F）"
                )
            }
            Self::InvalidPort { port } => {
                write!(f, "非法的 HUI Port 索引：{port}（有效范围为 0..=7）")
            }
            Self::InvalidSwitchPair {
                first_cc,
                second_cc,
            } => {
                write!(
                    f,
                    "非法的 HUI 双字节开关 CC 配对：0x{first_cc:02X} -> 0x{second_cc:02X}"
                )
            }
            Self::InvalidLedByte {
                zone,
                raw_port_byte,
            } => {
                write!(
                    f,
                    "非法的 HUI LED 状态字节：zone=0x{zone:02X}, port_byte=0x{raw_port_byte:02X}"
                )
            }
            Self::InvalidTimestamp {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "心跳时间戳未单调递增：上次 {previous_ms} 毫秒，当前 {current_ms} 毫秒"
                )
            }
            Self::InvalidTimeout { timeout_ms } => {
                write!(f, "非法的心跳超时阈值：{timeout_ms} 毫秒（必须大于 0）")
            }
            Self::InvalidPingInterval { interval_ms } => {
                write!(f, "非法的心跳发送间隔：{interval_ms} 毫秒（必须大于 0）")
            }
            Self::InvalidMaxMissedPings { max_missed_pings } => {
                write!(
                    f,
                    "非法的心跳允许丢失次数：{max_missed_pings}（必须大于 0）"
                )
            }
            Self::OrphanPortWithoutZone { cc, data } => {
                write!(
                    f,
                    "收到孤立的 HUI Port 开关消息（缺少前置 Zone 选择）：cc=0x{cc:02X}, data=0x{data:02X}"
                )
            }
            Self::ZoneRangeOverflow { zone } => {
                write!(f, "HUI Zone 编号超出通道条范围：0x{zone:02X}")
            }
        }
    }
}

impl Error for HuiSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchAction {
    Released,
    Pressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedState {
    Off,
    On,
}

impl LedState {
    pub fn from_bool(active: bool) -> Self {
        if active { Self::On } else { Self::Off }
    }

    pub fn is_on(self) -> bool {
        matches!(self, Self::On)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelStripControl {
    FaderTouch,
    Select,
    Mute,
    Solo,
    Auto,
    VpotSelect,
    Insert,
    RecordArm,
}

impl ChannelStripControl {
    pub fn to_port(self) -> u8 {
        match self {
            Self::FaderTouch => 0,
            Self::Select => 1,
            Self::Mute => 2,
            Self::Solo => 3,
            Self::Auto => 4,
            Self::VpotSelect => 5,
            Self::Insert => 6,
            Self::RecordArm => 7,
        }
    }

    pub fn from_port(port: u8) -> Result<Self, HuiSpecError> {
        match port {
            0 => Ok(Self::FaderTouch),
            1 => Ok(Self::Select),
            2 => Ok(Self::Mute),
            3 => Ok(Self::Solo),
            4 => Ok(Self::Auto),
            5 => Ok(Self::VpotSelect),
            6 => Ok(Self::Insert),
            7 => Ok(Self::RecordArm),
            _ => Err(HuiSpecError::InvalidPort { port }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneKind {
    ChannelStrip(u8),
    KeyboardShortcuts,
    EditMode,
    BankChannelSelect,
    ParameterSelect,
    Assign,
    Cursor,
    Transport,
    TransportAlt,
    Window,
    Status,
    FunctionKeys,
    Other(u8),
}

impl ZoneKind {
    pub fn from_zone_byte(zone: u8) -> Result<Self, HuiSpecError> {
        validate_zone(zone)?;
        let kind = match zone {
            0x00..=0x07 => Self::ChannelStrip(zone),
            0x08 => Self::KeyboardShortcuts,
            0x09 => Self::EditMode,
            0x0A => Self::BankChannelSelect,
            0x0B => Self::ParameterSelect,
            0x0C => Self::Assign,
            0x0D => Self::Cursor,
            0x0E => Self::Transport,
            0x0F => Self::TransportAlt,
            0x10 => Self::Window,
            0x11 => Self::Status,
            0x1B => Self::FunctionKeys,
            _ => Self::Other(zone),
        };
        Ok(kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LedTarget {
    pub zone: u8,
    pub port: u8,
}

impl LedTarget {
    pub fn new(zone: u8, port: u8) -> Result<Self, HuiSpecError> {
        validate_zone(zone)?;
        validate_port(port)?;
        Ok(Self { zone, port })
    }

    pub fn channel_strip(channel: u8, control: ChannelStripControl) -> Result<Self, HuiSpecError> {
        validate_channel(channel)?;
        Ok(Self {
            zone: channel,
            port: control.to_port(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZonePortEvent {
    pub zone: u8,
    pub port: u8,
    pub action: SwitchAction,
    pub zone_kind: ZoneKind,
    pub strip_control: Option<ChannelStripControl>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedSyncCommand {
    pub target: LedTarget,
    pub state: LedState,
    pub cc_pair: [[u8; 3]; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChannelLedState {
    pub select: bool,
    pub mute: bool,
    pub solo: bool,
    pub auto_mode: bool,
    pub vpot_select: bool,
    pub insert: bool,
    pub record_arm: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatState {
    Disconnected,
    Healthy,
    AwaitingAck,
    TimedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatAction {
    None,
    SendPing([u8; 3]),
    ConnectionLost { missed_pings: u32, elapsed_ms: u64 },
    Reconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeartbeatConfig {
    pub ping_interval_ms: u64,
    pub timeout_ms: u64,
    pub max_missed_pings: u32,
}

impl HeartbeatConfig {
    pub fn new(
        ping_interval_ms: u64,
        timeout_ms: u64,
        max_missed_pings: u32,
    ) -> Result<Self, HuiSpecError> {
        if ping_interval_ms == 0 {
            return Err(HuiSpecError::InvalidPingInterval {
                interval_ms: ping_interval_ms,
            });
        }
        if timeout_ms == 0 {
            return Err(HuiSpecError::InvalidTimeout { timeout_ms });
        }
        if max_missed_pings == 0 {
            return Err(HuiSpecError::InvalidMaxMissedPings { max_missed_pings });
        }
        Ok(Self {
            ping_interval_ms,
            timeout_ms,
            max_missed_pings,
        })
    }

    pub fn standard() -> Self {
        Self {
            ping_interval_ms: 1000,
            timeout_ms: 2500,
            max_missed_pings: 3,
        }
    }
}

pub fn validate_midi_data_byte(byte: u8) -> Result<(), HuiSpecError> {
    if byte > HUI_MAX_DATA_BYTE {
        return Err(HuiSpecError::InvalidMidiByte { byte });
    }
    Ok(())
}

pub fn validate_channel(channel: u8) -> Result<(), HuiSpecError> {
    if channel >= HUI_CHANNEL_COUNT {
        return Err(HuiSpecError::InvalidChannel { channel });
    }
    Ok(())
}

pub fn validate_zone(zone: u8) -> Result<(), HuiSpecError> {
    if zone > HUI_MAX_ZONE_BYTE {
        return Err(HuiSpecError::InvalidZone { zone });
    }
    Ok(())
}

pub fn validate_port(port: u8) -> Result<(), HuiSpecError> {
    if port > HUI_MAX_PORT_INDEX {
        return Err(HuiSpecError::InvalidPort { port });
    }
    Ok(())
}

pub fn encode_ping_message() -> [u8; 3] {
    [MIDI_STATUS_NOTE_ON_CH0, HUI_PING_NOTE, HUI_PING_VELOCITY]
}

pub fn is_ping_message(msg: [u8; 3]) -> bool {
    msg[0] == MIDI_STATUS_NOTE_ON_CH0 && msg[1] == HUI_PING_NOTE && msg[2] == HUI_PING_VELOCITY
}

pub fn encode_zone_port_switch_pair(
    zone: u8,
    port: u8,
    action: SwitchAction,
) -> Result<[[u8; 3]; 2], HuiSpecError> {
    validate_zone(zone)?;
    validate_port(port)?;
    let port_byte = match action {
        SwitchAction::Released => port & HUI_PORT_INDEX_MASK,
        SwitchAction::Pressed => HUI_PORT_ACTIVE_BIT | (port & HUI_PORT_INDEX_MASK),
    };
    Ok([
        [MIDI_STATUS_CC_CH0, HUI_ZONE_SELECT_CC, zone],
        [MIDI_STATUS_CC_CH0, HUI_PORT_SWITCH_CC, port_byte],
    ])
}

pub fn decode_zone_port_switch_pair(
    zone_msg: [u8; 3],
    port_msg: [u8; 3],
) -> Result<ZonePortEvent, HuiSpecError> {
    if zone_msg[0] != MIDI_STATUS_CC_CH0 {
        return Err(HuiSpecError::InvalidStatusByte {
            status: zone_msg[0],
        });
    }
    if port_msg[0] != MIDI_STATUS_CC_CH0 {
        return Err(HuiSpecError::InvalidStatusByte {
            status: port_msg[0],
        });
    }
    validate_midi_data_byte(zone_msg[1])?;
    validate_midi_data_byte(zone_msg[2])?;
    validate_midi_data_byte(port_msg[1])?;
    validate_midi_data_byte(port_msg[2])?;
    if zone_msg[1] != HUI_ZONE_SELECT_CC || port_msg[1] != HUI_PORT_SWITCH_CC {
        return Err(HuiSpecError::InvalidSwitchPair {
            first_cc: zone_msg[1],
            second_cc: port_msg[1],
        });
    }
    let zone = zone_msg[2];
    let raw_port = port_msg[2];
    let zone_kind = ZoneKind::from_zone_byte(zone)?;
    let port = raw_port & HUI_PORT_INDEX_MASK;
    validate_port(port)?;
    let action = if (raw_port & HUI_PORT_ACTIVE_BIT) != 0 {
        SwitchAction::Pressed
    } else {
        SwitchAction::Released
    };
    let strip_control = if matches!(zone_kind, ZoneKind::ChannelStrip(_)) {
        Some(ChannelStripControl::from_port(port)?)
    } else {
        None
    };
    Ok(ZonePortEvent {
        zone,
        port,
        action,
        zone_kind,
        strip_control,
    })
}

pub fn encode_led_pair(target: LedTarget, state: LedState) -> Result<[[u8; 3]; 2], HuiSpecError> {
    validate_zone(target.zone)?;
    validate_port(target.port)?;
    let port_byte = match state {
        LedState::Off => target.port & HUI_PORT_INDEX_MASK,
        LedState::On => HUI_PORT_ACTIVE_BIT | (target.port & HUI_PORT_INDEX_MASK),
    };
    Ok([
        [MIDI_STATUS_CC_CH0, HUI_LED_ZONE_CC, target.zone],
        [MIDI_STATUS_CC_CH0, HUI_LED_PORT_CC, port_byte],
    ])
}

pub fn decode_led_pair(
    zone_msg: [u8; 3],
    port_msg: [u8; 3],
) -> Result<(LedTarget, LedState), HuiSpecError> {
    if zone_msg[0] != MIDI_STATUS_CC_CH0 {
        return Err(HuiSpecError::InvalidStatusByte {
            status: zone_msg[0],
        });
    }
    if port_msg[0] != MIDI_STATUS_CC_CH0 {
        return Err(HuiSpecError::InvalidStatusByte {
            status: port_msg[0],
        });
    }
    validate_midi_data_byte(zone_msg[1])?;
    validate_midi_data_byte(zone_msg[2])?;
    validate_midi_data_byte(port_msg[1])?;
    validate_midi_data_byte(port_msg[2])?;
    if zone_msg[1] != HUI_LED_ZONE_CC || port_msg[1] != HUI_LED_PORT_CC {
        return Err(HuiSpecError::InvalidSwitchPair {
            first_cc: zone_msg[1],
            second_cc: port_msg[1],
        });
    }
    let zone = zone_msg[2];
    let raw_port = port_msg[2];
    let reserved_bits = raw_port & !HUI_PORT_ACTIVE_BIT & !HUI_PORT_INDEX_MASK;
    if reserved_bits != 0 {
        return Err(HuiSpecError::InvalidLedByte {
            zone,
            raw_port_byte: raw_port,
        });
    }
    let port = raw_port & HUI_PORT_INDEX_MASK;
    let target = LedTarget::new(zone, port)?;
    let state = if (raw_port & HUI_PORT_ACTIVE_BIT) != 0 {
        LedState::On
    } else {
        LedState::Off
    };
    Ok((target, state))
}

#[derive(Debug, Default)]
pub struct SwitchPairDecoder {
    pending_switch_zone: Option<u8>,
    pending_led_zone: Option<u8>,
    overwritten_zone_count: u64,
}

impl SwitchPairDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.pending_switch_zone = None;
        self.pending_led_zone = None;
    }

    pub fn overwritten_zone_count(&self) -> u64 {
        self.overwritten_zone_count
    }

    pub fn feed_cc(&mut self, msg: [u8; 3]) -> Result<Option<HuiMessage>, HuiSpecError> {
        if msg[0] != MIDI_STATUS_CC_CH0 {
            return Err(HuiSpecError::InvalidStatusByte { status: msg[0] });
        }
        let cc = msg[1];
        let data = msg[2];
        validate_midi_data_byte(cc)?;
        validate_midi_data_byte(data)?;
        match cc {
            HUI_ZONE_SELECT_CC => {
                validate_zone(data)?;
                if self.pending_switch_zone.is_some() {
                    self.overwritten_zone_count = self.overwritten_zone_count.saturating_add(1);
                }
                self.pending_switch_zone = Some(data);
                Ok(None)
            }
            HUI_PORT_SWITCH_CC => {
                let zone = self
                    .pending_switch_zone
                    .take()
                    .ok_or(HuiSpecError::OrphanPortWithoutZone { cc, data })?;
                let event = decode_zone_port_switch_pair(
                    [MIDI_STATUS_CC_CH0, HUI_ZONE_SELECT_CC, zone],
                    msg,
                )?;
                Ok(Some(HuiMessage::ZonePortSwitch(event)))
            }
            HUI_LED_ZONE_CC => {
                validate_zone(data)?;
                if self.pending_led_zone.is_some() {
                    self.overwritten_zone_count = self.overwritten_zone_count.saturating_add(1);
                }
                self.pending_led_zone = Some(data);
                Ok(None)
            }
            HUI_LED_PORT_CC => {
                let zone = self
                    .pending_led_zone
                    .take()
                    .ok_or(HuiSpecError::OrphanPortWithoutZone { cc, data })?;
                let (target, state) =
                    decode_led_pair([MIDI_STATUS_CC_CH0, HUI_LED_ZONE_CC, zone], msg)?;
                Ok(Some(HuiMessage::LedUpdate { target, state }))
            }
            _ => Ok(Some(HuiMessage::Ignored)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuiMessage {
    ZonePortSwitch(ZonePortEvent),
    LedUpdate { target: LedTarget, state: LedState },
    HeartbeatPing,
    Ignored,
}

#[derive(Debug)]
pub struct HuiHeartbeatMonitor {
    config: HeartbeatConfig,
    state: HeartbeatState,
    last_rx_ms: Option<u64>,
    last_tx_ms: Option<u64>,
    last_tick_ms: Option<u64>,
    missed_pings: u32,
}

impl HuiHeartbeatMonitor {
    pub fn new(config: HeartbeatConfig) -> Self {
        Self {
            config,
            state: HeartbeatState::Disconnected,
            last_rx_ms: None,
            last_tx_ms: None,
            last_tick_ms: None,
            missed_pings: 0,
        }
    }

    pub fn state(&self) -> HeartbeatState {
        self.state
    }

    pub fn missed_pings(&self) -> u32 {
        self.missed_pings
    }

    pub fn last_rx_ms(&self) -> Option<u64> {
        self.last_rx_ms
    }

    pub fn record_ping_received(&mut self, now_ms: u64) -> Result<HeartbeatAction, HuiSpecError> {
        self.advance_clock(now_ms)?;
        let was_offline = matches!(
            self.state,
            HeartbeatState::Disconnected | HeartbeatState::TimedOut
        );
        self.last_rx_ms = Some(now_ms);
        self.missed_pings = 0;
        self.state = HeartbeatState::Healthy;
        if was_offline {
            Ok(HeartbeatAction::Reconnected)
        } else {
            Ok(HeartbeatAction::None)
        }
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<HeartbeatAction, HuiSpecError> {
        self.advance_clock(now_ms)?;
        if let Some(last_rx) = self.last_rx_ms {
            let elapsed_ms = now_ms.saturating_sub(last_rx);
            if elapsed_ms >= self.config.timeout_ms
                && self.missed_pings >= self.config.max_missed_pings
                && self.state != HeartbeatState::TimedOut
            {
                self.state = HeartbeatState::TimedOut;
                return Ok(HeartbeatAction::ConnectionLost {
                    missed_pings: self.missed_pings,
                    elapsed_ms,
                });
            }
        }

        let should_send_ping = match self.last_tx_ms {
            None => true,
            Some(last_tx) => now_ms.saturating_sub(last_tx) >= self.config.ping_interval_ms,
        };
        if should_send_ping {
            self.last_tx_ms = Some(now_ms);
            if matches!(
                self.state,
                HeartbeatState::Healthy | HeartbeatState::AwaitingAck
            ) {
                self.missed_pings = self.missed_pings.saturating_add(1);
                self.state = HeartbeatState::AwaitingAck;
            }
            if let Some(last_rx) = self.last_rx_ms {
                let elapsed_ms = now_ms.saturating_sub(last_rx);
                if self.missed_pings >= self.config.max_missed_pings
                    && elapsed_ms >= self.config.timeout_ms
                {
                    self.state = HeartbeatState::TimedOut;
                    return Ok(HeartbeatAction::ConnectionLost {
                        missed_pings: self.missed_pings,
                        elapsed_ms,
                    });
                }
            }
            return Ok(HeartbeatAction::SendPing(encode_ping_message()));
        }
        Ok(HeartbeatAction::None)
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), HuiSpecError> {
        if let Some(prev) = self.last_tick_ms
            && now_ms < prev
        {
            return Err(HuiSpecError::InvalidTimestamp {
                previous_ms: prev,
                current_ms: now_ms,
            });
        }
        self.last_tick_ms = Some(now_ms);
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct HuiLedBank {
    desired: BTreeMap<LedTarget, LedState>,
    hardware: BTreeMap<LedTarget, LedState>,
    dirty: BTreeSet<LedTarget>,
}

impl HuiLedBank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_channel_led(
        &mut self,
        channel: u8,
        control: ChannelStripControl,
        state: LedState,
    ) -> Result<(), HuiSpecError> {
        let target = LedTarget::channel_strip(channel, control)?;
        self.set_target_led(target, state);
        Ok(())
    }

    pub fn set_zone_port_led(
        &mut self,
        zone: u8,
        port: u8,
        state: LedState,
    ) -> Result<(), HuiSpecError> {
        let target = LedTarget::new(zone, port)?;
        self.set_target_led(target, state);
        Ok(())
    }

    pub fn set_target_led(&mut self, target: LedTarget, state: LedState) {
        self.desired.insert(target, state);
        let current_hw = match self.hardware.get(&target) {
            Some(&s) => s,
            None => LedState::Off,
        };
        if current_hw != state {
            self.dirty.insert(target);
        } else {
            self.dirty.remove(&target);
        }
    }

    pub fn apply_hardware_feedback(&mut self, target: LedTarget, state: LedState) {
        self.hardware.insert(target, state);
        let desired = match self.desired.get(&target) {
            Some(&s) => s,
            None => LedState::Off,
        };
        if desired == state {
            self.dirty.remove(&target);
        } else {
            self.dirty.insert(target);
        }
    }

    pub fn get_desired(&self, target: LedTarget) -> LedState {
        match self.desired.get(&target) {
            Some(&s) => s,
            None => LedState::Off,
        }
    }

    pub fn get_hardware(&self, target: LedTarget) -> LedState {
        match self.hardware.get(&target) {
            Some(&s) => s,
            None => LedState::Off,
        }
    }

    pub fn dirty_count(&self) -> usize {
        self.dirty.len()
    }

    pub fn mark_all_dirty(&mut self) {
        for (&target, _) in &self.desired {
            self.dirty.insert(target);
        }
    }

    pub fn flush_dirty_commands(&mut self) -> Result<Vec<LedSyncCommand>, HuiSpecError> {
        let mut commands = Vec::with_capacity(self.dirty.len());
        let pending: Vec<LedTarget> = self.dirty.iter().copied().collect();
        for target in pending {
            let state = self.get_desired(target);
            let cc_pair = encode_led_pair(target, state)?;
            self.hardware.insert(target, state);
            self.dirty.remove(&target);
            commands.push(LedSyncCommand {
                target,
                state,
                cc_pair,
            });
        }
        Ok(commands)
    }

    pub fn full_resync_commands(&mut self) -> Result<Vec<LedSyncCommand>, HuiSpecError> {
        let mut commands = Vec::with_capacity(self.desired.len());
        for (&target, &state) in &self.desired {
            let cc_pair = encode_led_pair(target, state)?;
            self.hardware.insert(target, state);
            commands.push(LedSyncCommand {
                target,
                state,
                cc_pair,
            });
        }
        self.dirty.clear();
        Ok(commands)
    }

    pub fn channel_snapshot(&self, channel: u8) -> Result<ChannelLedState, HuiSpecError> {
        validate_channel(channel)?;
        let read = |control: ChannelStripControl| {
            let target = LedTarget {
                zone: channel,
                port: control.to_port(),
            };
            self.get_desired(target).is_on()
        };
        Ok(ChannelLedState {
            select: read(ChannelStripControl::Select),
            mute: read(ChannelStripControl::Mute),
            solo: read(ChannelStripControl::Solo),
            auto_mode: read(ChannelStripControl::Auto),
            vpot_select: read(ChannelStripControl::VpotSelect),
            insert: read(ChannelStripControl::Insert),
            record_arm: read(ChannelStripControl::RecordArm),
        })
    }
}

#[derive(Debug)]
pub struct HuiSessionEngine {
    decoder: SwitchPairDecoder,
    heartbeat: HuiHeartbeatMonitor,
    leds: HuiLedBank,
}

impl HuiSessionEngine {
    pub fn new(config: HeartbeatConfig) -> Self {
        Self {
            decoder: SwitchPairDecoder::new(),
            heartbeat: HuiHeartbeatMonitor::new(config),
            leds: HuiLedBank::new(),
        }
    }

    pub fn decoder(&self) -> &SwitchPairDecoder {
        &self.decoder
    }

    pub fn heartbeat(&self) -> &HuiHeartbeatMonitor {
        &self.heartbeat
    }

    pub fn leds(&self) -> &HuiLedBank {
        &self.leds
    }

    pub fn leds_mut(&mut self) -> &mut HuiLedBank {
        &mut self.leds
    }

    pub fn ingest_midi_3byte(
        &mut self,
        msg: [u8; 3],
        now_ms: u64,
    ) -> Result<(Option<HuiMessage>, HeartbeatAction), HuiSpecError> {
        if is_ping_message(msg) {
            let action = self.heartbeat.record_ping_received(now_ms)?;
            if matches!(action, HeartbeatAction::Reconnected) {
                self.leds.mark_all_dirty();
            }
            return Ok((Some(HuiMessage::HeartbeatPing), action));
        }
        if msg[0] == MIDI_STATUS_CC_CH0 {
            let decoded = self.decoder.feed_cc(msg)?;
            if let Some(HuiMessage::LedUpdate { target, state }) = decoded {
                self.leds.apply_hardware_feedback(target, state);
            }
            return Ok((decoded, HeartbeatAction::None));
        }
        Err(HuiSpecError::InvalidStatusByte { status: msg[0] })
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<HeartbeatAction, HuiSpecError> {
        self.heartbeat.tick(now_ms)
    }

    pub fn flush_led_sync(&mut self) -> Result<Vec<LedSyncCommand>, HuiSpecError> {
        self.leds.flush_dirty_commands()
    }
}

#[cfg(test)]
mod tests;
