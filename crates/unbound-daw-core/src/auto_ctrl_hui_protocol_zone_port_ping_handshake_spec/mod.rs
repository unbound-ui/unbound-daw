use std::collections::{BTreeMap, BTreeSet};

const MIDI_NOTE_ON_CH1: u8 = 0x90;
const MIDI_CC_CH1: u8 = 0xB0;
const HUI_PING_KEY: u8 = 0x00;
const HUI_PING_REQUEST_VEL: u8 = 0x00;
const HUI_PING_ACK_VEL: u8 = 0x7F;
const HUI_ZONE_CC: u8 = 0x0F;
const HUI_PORT_CC: u8 = 0x2F;
const HUI_PORT_PRESS_MASK: u8 = 0x40;
const HUI_PORT_INDEX_MASK: u8 = 0x0F;
const HUI_FADER_MSB_BASE: u8 = 0x00;
const HUI_FADER_LSB_BASE: u8 = 0x20;
const HUI_CHANNEL_COUNT: u8 = 8;
const HUI_FADER_MAX_14BIT: u16 = 0x3FFF;
const HUI_SYSEX_START: u8 = 0xF0;
const HUI_SYSEX_END: u8 = 0xF7;
const HUI_SYSEX_MFG_0: u8 = 0x00;
const HUI_SYSEX_MFG_1: u8 = 0x00;
const HUI_SYSEX_MFG_2: u8 = 0x66;
const HUI_SYSEX_MODEL: u8 = 0x05;
const HUI_SYSEX_DEVICE_HOST: u8 = 0x00;
const HUI_SYSEX_TEXT_CMD: u8 = 0x10;
const HUI_SCRIBBLE_LEN: usize = 4;
const HUI_TOUCH_PORT: u8 = 0x00;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HuiProtocolError {
    InvalidStatusByte(u8),
    InvalidDataByte(u8),
    InvalidChannel(u8),
    UnexpectedPortWithoutZone,
    InvalidPingMessage([u8; 3]),
    InvalidZonePortMessage([u8; 3]),
    InvalidFaderValue(u16),
    InvalidScribbleLength(usize),
    InvalidSysExFrame,
    InvalidHeartbeatConfig(&'static str),
}

impl HuiProtocolError {
    pub fn to_zh_message(&self) -> String {
        match self {
            Self::InvalidStatusByte(status) => {
                format!("无效的 HUI MIDI 状态字节: 0x{status:02X}")
            }
            Self::InvalidDataByte(data) => {
                format!("无效的 MIDI 7 位数据字节: 0x{data:02X}")
            }
            Self::InvalidChannel(ch) => {
                format!("通道索引超出 HUI 单组范围(0..=7): {ch}")
            }
            Self::UnexpectedPortWithoutZone => {
                String::from("收到 Port(CC 0x2F) 切换消息，但此前未选择有效 Zone(CC 0x0F)")
            }
            Self::InvalidPingMessage(bytes) => {
                format!(
                    "无效的 HUI 心跳握手消息: [{:02X}, {:02X}, {:02X}]",
                    bytes[0], bytes[1], bytes[2]
                )
            }
            Self::InvalidZonePortMessage(bytes) => {
                format!(
                    "无效的 HUI Zone/Port 控制消息: [{:02X}, {:02X}, {:02X}]",
                    bytes[0], bytes[1], bytes[2]
                )
            }
            Self::InvalidFaderValue(value) => {
                format!("双字节推子值超出 14 位范围(0..=16383): {value}")
            }
            Self::InvalidScribbleLength(len) => {
                format!("涂鸦条 SysEx 文本长度必须为 4 字节，实际为 {len} 字节")
            }
            Self::InvalidSysExFrame => String::from("无效的 HUI 涂鸦条 SysEx 帧格式"),
            Self::InvalidHeartbeatConfig(reason) => {
                format!("无效的心跳保活配置: {reason}")
            }
        }
    }
}

impl core::fmt::Display for HuiProtocolError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.to_zh_message())
    }
}

impl std::error::Error for HuiProtocolError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuiHeartbeatState {
    Disconnected,
    WaitingAck,
    Online,
    Reconnecting,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuiHeartbeatConfig {
    pub ping_interval_ms: u64,
    pub timeout_ms: u64,
    pub max_missed_pings: u32,
    pub max_reconnect_attempts: u32,
    pub reconnect_backoff_ms: u64,
}

impl Default for HuiHeartbeatConfig {
    fn default() -> Self {
        Self {
            ping_interval_ms: 1000,
            timeout_ms: 3000,
            max_missed_pings: 3,
            max_reconnect_attempts: 5,
            reconnect_backoff_ms: 500,
        }
    }
}

impl HuiHeartbeatConfig {
    pub fn validate(&self) -> Result<(), HuiProtocolError> {
        if self.ping_interval_ms == 0 {
            return Err(HuiProtocolError::InvalidHeartbeatConfig(
                "心跳发送周期必须大于 0 毫秒",
            ));
        }
        if self.timeout_ms < self.ping_interval_ms {
            return Err(HuiProtocolError::InvalidHeartbeatConfig(
                "心跳超时阈值不得小于发送周期",
            ));
        }
        if self.max_missed_pings == 0 {
            return Err(HuiProtocolError::InvalidHeartbeatConfig(
                "最大允许丢包次数必须大于 0",
            ));
        }
        if self.max_reconnect_attempts == 0 {
            return Err(HuiProtocolError::InvalidHeartbeatConfig(
                "最大重连次数必须大于 0",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuiHeartbeatAction {
    None,
    SendPing([u8; 3]),
    EnterReconnecting { attempt: u32, delay_ms: u64 },
    MarkOnline,
    MarkFaulted { attempts: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuiHeartbeatMonitor {
    config: HuiHeartbeatConfig,
    state: HuiHeartbeatState,
    last_tx_ms: u64,
    last_rx_ms: u64,
    missed_pings: u32,
    reconnect_attempts: u32,
    next_reconnect_at_ms: u64,
}

impl HuiHeartbeatMonitor {
    pub fn new(config: HuiHeartbeatConfig) -> Result<Self, HuiProtocolError> {
        config.validate()?;
        Ok(Self {
            config,
            state: HuiHeartbeatState::Disconnected,
            last_tx_ms: 0,
            last_rx_ms: 0,
            missed_pings: 0,
            reconnect_attempts: 0,
            next_reconnect_at_ms: 0,
        })
    }

    pub fn ping_request_bytes() -> [u8; 3] {
        [MIDI_NOTE_ON_CH1, HUI_PING_KEY, HUI_PING_REQUEST_VEL]
    }

    pub fn ping_ack_bytes() -> [u8; 3] {
        [MIDI_NOTE_ON_CH1, HUI_PING_KEY, HUI_PING_ACK_VEL]
    }

    pub fn parse_ping_packet(bytes: [u8; 3]) -> Result<bool, HuiProtocolError> {
        if bytes[0] != MIDI_NOTE_ON_CH1 || bytes[1] != HUI_PING_KEY {
            return Err(HuiProtocolError::InvalidPingMessage(bytes));
        }
        match bytes[2] {
            HUI_PING_REQUEST_VEL => Ok(false),
            HUI_PING_ACK_VEL => Ok(true),
            _ => Err(HuiProtocolError::InvalidPingMessage(bytes)),
        }
    }

    pub fn state(&self) -> HuiHeartbeatState {
        self.state
    }

    pub fn missed_pings(&self) -> u32 {
        self.missed_pings
    }

    pub fn reconnect_attempts(&self) -> u32 {
        self.reconnect_attempts
    }

    pub fn start_handshake(&mut self, now_ms: u64) -> HuiHeartbeatAction {
        self.state = HuiHeartbeatState::WaitingAck;
        self.last_tx_ms = now_ms;
        self.last_rx_ms = now_ms;
        self.missed_pings = 0;
        self.reconnect_attempts = 0;
        self.next_reconnect_at_ms = 0;
        HuiHeartbeatAction::SendPing(Self::ping_request_bytes())
    }

    pub fn on_inbound_ping(
        &mut self,
        bytes: [u8; 3],
        now_ms: u64,
    ) -> Result<HuiHeartbeatAction, HuiProtocolError> {
        let is_ack = Self::parse_ping_packet(bytes)?;
        if is_ack {
            let was_online = self.state == HuiHeartbeatState::Online;
            self.state = HuiHeartbeatState::Online;
            self.last_rx_ms = now_ms;
            self.missed_pings = 0;
            self.reconnect_attempts = 0;
            if was_online {
                Ok(HuiHeartbeatAction::None)
            } else {
                Ok(HuiHeartbeatAction::MarkOnline)
            }
        } else {
            self.last_rx_ms = now_ms;
            self.missed_pings = 0;
            self.state = HuiHeartbeatState::Online;
            Ok(HuiHeartbeatAction::SendPing(Self::ping_ack_bytes()))
        }
    }

    pub fn tick(&mut self, now_ms: u64) -> HuiHeartbeatAction {
        match self.state {
            HuiHeartbeatState::Disconnected | HuiHeartbeatState::Faulted => {
                HuiHeartbeatAction::None
            }
            HuiHeartbeatState::Reconnecting => {
                if now_ms >= self.next_reconnect_at_ms {
                    self.state = HuiHeartbeatState::WaitingAck;
                    self.last_tx_ms = now_ms;
                    HuiHeartbeatAction::SendPing(Self::ping_request_bytes())
                } else {
                    HuiHeartbeatAction::None
                }
            }
            HuiHeartbeatState::WaitingAck | HuiHeartbeatState::Online => {
                let since_rx = now_ms.saturating_sub(self.last_rx_ms);
                if since_rx >= self.config.timeout_ms {
                    self.missed_pings = self.missed_pings.saturating_add(1);
                    if self.missed_pings >= self.config.max_missed_pings {
                        self.reconnect_attempts = self.reconnect_attempts.saturating_add(1);
                        if self.reconnect_attempts > self.config.max_reconnect_attempts {
                            self.state = HuiHeartbeatState::Faulted;
                            return HuiHeartbeatAction::MarkFaulted {
                                attempts: self.reconnect_attempts,
                            };
                        }
                        self.state = HuiHeartbeatState::Reconnecting;
                        let shift = self.reconnect_attempts.saturating_sub(1).min(4);
                        let delay_ms = self
                            .config
                            .reconnect_backoff_ms
                            .saturating_mul(1_u64 << shift);
                        self.next_reconnect_at_ms = now_ms.saturating_add(delay_ms);
                        self.missed_pings = 0;
                        return HuiHeartbeatAction::EnterReconnecting {
                            attempt: self.reconnect_attempts,
                            delay_ms,
                        };
                    }
                    self.last_tx_ms = now_ms;
                    self.state = HuiHeartbeatState::WaitingAck;
                    return HuiHeartbeatAction::SendPing(Self::ping_request_bytes());
                }
                if now_ms.saturating_sub(self.last_tx_ms) >= self.config.ping_interval_ms {
                    self.last_tx_ms = now_ms;
                    return HuiHeartbeatAction::SendPing(Self::ping_request_bytes());
                }
                HuiHeartbeatAction::None
            }
        }
    }

    pub fn disconnect(&mut self) {
        self.state = HuiHeartbeatState::Disconnected;
        self.missed_pings = 0;
        self.reconnect_attempts = 0;
        self.next_reconnect_at_ms = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HuiZonePortKey {
    pub zone: u8,
    pub port: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuiButtonEvent {
    pub key: HuiZonePortKey,
    pub pressed: bool,
    pub raw_port_value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuiStripFunction {
    FaderTouch,
    Select,
    Mute,
    Solo,
    Auto,
    VSelect,
    Insert,
    RecordArm,
}

impl HuiStripFunction {
    pub fn port_index(self) -> u8 {
        match self {
            Self::FaderTouch => 0x00,
            Self::Select => 0x01,
            Self::Mute => 0x02,
            Self::Solo => 0x03,
            Self::Auto => 0x04,
            Self::VSelect => 0x05,
            Self::Insert => 0x06,
            Self::RecordArm => 0x07,
        }
    }

    pub fn from_port_index(port: u8) -> Option<Self> {
        match port {
            0x00 => Some(Self::FaderTouch),
            0x01 => Some(Self::Select),
            0x02 => Some(Self::Mute),
            0x03 => Some(Self::Solo),
            0x04 => Some(Self::Auto),
            0x05 => Some(Self::VSelect),
            0x06 => Some(Self::Insert),
            0x07 => Some(Self::RecordArm),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HuiZonePortMatrix {
    pending_zone: Option<u8>,
    states: BTreeMap<HuiZonePortKey, bool>,
}

impl HuiZonePortMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn zone_cc() -> u8 {
        HUI_ZONE_CC
    }

    pub fn port_cc() -> u8 {
        HUI_PORT_CC
    }

    pub fn encode_switch_packets(
        zone: u8,
        port: u8,
        pressed: bool,
    ) -> Result<[[u8; 3]; 2], HuiProtocolError> {
        if zone > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(zone));
        }
        if port > HUI_PORT_INDEX_MASK {
            return Err(HuiProtocolError::InvalidDataByte(port));
        }
        let port_byte = if pressed {
            HUI_PORT_PRESS_MASK | port
        } else {
            port
        };
        Ok([
            [MIDI_CC_CH1, HUI_ZONE_CC, zone],
            [MIDI_CC_CH1, HUI_PORT_CC, port_byte],
        ])
    }

    pub fn pending_zone(&self) -> Option<u8> {
        self.pending_zone
    }

    pub fn ingest_cc(
        &mut self,
        bytes: [u8; 3],
    ) -> Result<Option<HuiButtonEvent>, HuiProtocolError> {
        if bytes[0] != MIDI_CC_CH1 {
            return Err(HuiProtocolError::InvalidStatusByte(bytes[0]));
        }
        if bytes[1] > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(bytes[1]));
        }
        if bytes[2] > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(bytes[2]));
        }
        match bytes[1] {
            HUI_ZONE_CC => {
                self.pending_zone = Some(bytes[2]);
                Ok(None)
            }
            HUI_PORT_CC => {
                let Some(zone) = self.pending_zone.take() else {
                    return Err(HuiProtocolError::UnexpectedPortWithoutZone);
                };
                let port = bytes[2] & HUI_PORT_INDEX_MASK;
                let pressed = (bytes[2] & HUI_PORT_PRESS_MASK) != 0;
                let key = HuiZonePortKey { zone, port };
                self.states.insert(key, pressed);
                Ok(Some(HuiButtonEvent {
                    key,
                    pressed,
                    raw_port_value: bytes[2],
                }))
            }
            _ => Err(HuiProtocolError::InvalidZonePortMessage(bytes)),
        }
    }

    pub fn is_pressed(&self, zone: u8, port: u8) -> bool {
        self.states
            .get(&HuiZonePortKey { zone, port })
            .copied()
            .unwrap_or(false)
    }

    pub fn active_keys(&self) -> BTreeSet<HuiZonePortKey> {
        self.states
            .iter()
            .filter_map(|(key, pressed)| if *pressed { Some(*key) } else { None })
            .collect()
    }

    pub fn reset(&mut self) {
        self.pending_zone = None;
        self.states.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuiFaderUpdate {
    pub channel: u8,
    pub position_14bit: u16,
    pub touched: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HuiFaderChannelState {
    pub position_14bit: u16,
    pub touched: bool,
    pending_msb: Option<u8>,
    deferred_host_target: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuiFaderBank {
    channels: BTreeMap<u8, HuiFaderChannelState>,
}

impl Default for HuiFaderBank {
    fn default() -> Self {
        Self::new()
    }
}

impl HuiFaderBank {
    pub fn new() -> Self {
        let mut channels = BTreeMap::new();
        for ch in 0..HUI_CHANNEL_COUNT {
            channels.insert(ch, HuiFaderChannelState::default());
        }
        Self { channels }
    }

    pub fn combine_14bit(msb: u8, lsb: u8) -> Result<u16, HuiProtocolError> {
        if msb > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(msb));
        }
        if lsb > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(lsb));
        }
        Ok(((u16::from(msb)) << 7) | u16::from(lsb))
    }

    pub fn split_14bit(value: u16) -> Result<(u8, u8), HuiProtocolError> {
        if value > HUI_FADER_MAX_14BIT {
            return Err(HuiProtocolError::InvalidFaderValue(value));
        }
        let msb = ((value >> 7) & 0x7F) as u8;
        let lsb = (value & 0x7F) as u8;
        Ok((msb, lsb))
    }

    pub fn encode_fader_packets(channel: u8, value: u16) -> Result<[[u8; 3]; 2], HuiProtocolError> {
        if channel >= HUI_CHANNEL_COUNT {
            return Err(HuiProtocolError::InvalidChannel(channel));
        }
        let (msb, lsb) = Self::split_14bit(value)?;
        Ok([
            [MIDI_CC_CH1, HUI_FADER_MSB_BASE + channel, msb],
            [MIDI_CC_CH1, HUI_FADER_LSB_BASE + channel, lsb],
        ])
    }

    pub fn normalize_14bit(value: u16) -> Result<f32, HuiProtocolError> {
        if value > HUI_FADER_MAX_14BIT {
            return Err(HuiProtocolError::InvalidFaderValue(value));
        }
        Ok(f32::from(value) / f32::from(HUI_FADER_MAX_14BIT))
    }

    pub fn ingest_fader_cc(
        &mut self,
        bytes: [u8; 3],
    ) -> Result<Option<HuiFaderUpdate>, HuiProtocolError> {
        if bytes[0] != MIDI_CC_CH1 {
            return Err(HuiProtocolError::InvalidStatusByte(bytes[0]));
        }
        if bytes[2] > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(bytes[2]));
        }
        let cc = bytes[1];
        if (HUI_FADER_MSB_BASE..HUI_FADER_MSB_BASE + HUI_CHANNEL_COUNT).contains(&cc) {
            let channel = cc - HUI_FADER_MSB_BASE;
            let state = self.channels.entry(channel).or_default();
            state.pending_msb = Some(bytes[2]);
            return Ok(None);
        }
        if (HUI_FADER_LSB_BASE..HUI_FADER_LSB_BASE + HUI_CHANNEL_COUNT).contains(&cc) {
            let channel = cc - HUI_FADER_LSB_BASE;
            let state = self.channels.entry(channel).or_default();
            let msb = state
                .pending_msb
                .take()
                .unwrap_or(((state.position_14bit >> 7) & 0x7F) as u8);
            let value = Self::combine_14bit(msb, bytes[2])?;
            state.position_14bit = value;
            return Ok(Some(HuiFaderUpdate {
                channel,
                position_14bit: value,
                touched: state.touched,
            }));
        }
        Err(HuiProtocolError::InvalidChannel(cc))
    }

    pub fn apply_touch_event(&mut self, event: HuiButtonEvent) -> Option<[[u8; 3]; 2]> {
        if event.key.zone >= HUI_CHANNEL_COUNT || event.key.port != HUI_TOUCH_PORT {
            return None;
        }
        let state = self.channels.entry(event.key.zone).or_default();
        state.touched = event.pressed;
        if !event.pressed {
            if let Some(target) = state.deferred_host_target.take() {
                state.position_14bit = target;
                if let Ok(packets) = Self::encode_fader_packets(event.key.zone, target) {
                    return Some(packets);
                }
            }
        }
        None
    }

    pub fn sync_host_target(
        &mut self,
        channel: u8,
        target: u16,
    ) -> Result<Option<[[u8; 3]; 2]>, HuiProtocolError> {
        if channel >= HUI_CHANNEL_COUNT {
            return Err(HuiProtocolError::InvalidChannel(channel));
        }
        if target > HUI_FADER_MAX_14BIT {
            return Err(HuiProtocolError::InvalidFaderValue(target));
        }
        let state = self.channels.entry(channel).or_default();
        if state.touched {
            state.deferred_host_target = Some(target);
            return Ok(None);
        }
        state.position_14bit = target;
        state.deferred_host_target = None;
        Ok(Some(Self::encode_fader_packets(channel, target)?))
    }

    pub fn channel_state(&self, channel: u8) -> Result<&HuiFaderChannelState, HuiProtocolError> {
        self.channels
            .get(&channel)
            .ok_or(HuiProtocolError::InvalidChannel(channel))
    }
}

pub fn format_scribble_ascii_4(text: &str) -> [u8; HUI_SCRIBBLE_LEN] {
    let mut out = [b' '; HUI_SCRIBBLE_LEN];
    let mut idx = 0_usize;
    for ch in text.chars() {
        if idx >= HUI_SCRIBBLE_LEN {
            break;
        }
        let code = ch as u32;
        if (0x20..=0x7E).contains(&code) {
            out[idx] = code as u8;
        } else {
            out[idx] = b' ';
        }
        idx += 1;
    }
    out
}

pub fn encode_scribble_sysex(channel: u8, text: &str) -> Result<[u8; 13], HuiProtocolError> {
    if channel >= HUI_CHANNEL_COUNT {
        return Err(HuiProtocolError::InvalidChannel(channel));
    }
    let chars = format_scribble_ascii_4(text);
    Ok([
        HUI_SYSEX_START,
        HUI_SYSEX_MFG_0,
        HUI_SYSEX_MFG_1,
        HUI_SYSEX_MFG_2,
        HUI_SYSEX_MODEL,
        HUI_SYSEX_DEVICE_HOST,
        HUI_SYSEX_TEXT_CMD,
        channel,
        chars[0],
        chars[1],
        chars[2],
        chars[3],
        HUI_SYSEX_END,
    ])
}

pub fn decode_scribble_sysex(
    frame: &[u8],
) -> Result<(u8, [u8; HUI_SCRIBBLE_LEN]), HuiProtocolError> {
    if frame.len() != 13 {
        return Err(HuiProtocolError::InvalidScribbleLength(
            frame.len().saturating_sub(9),
        ));
    }
    if frame[0] != HUI_SYSEX_START
        || frame[1] != HUI_SYSEX_MFG_0
        || frame[2] != HUI_SYSEX_MFG_1
        || frame[3] != HUI_SYSEX_MFG_2
        || frame[4] != HUI_SYSEX_MODEL
        || frame[5] != HUI_SYSEX_DEVICE_HOST
        || frame[6] != HUI_SYSEX_TEXT_CMD
        || frame[12] != HUI_SYSEX_END
    {
        return Err(HuiProtocolError::InvalidSysExFrame);
    }
    let channel = frame[7];
    if channel >= HUI_CHANNEL_COUNT {
        return Err(HuiProtocolError::InvalidChannel(channel));
    }
    let mut text = [b' '; HUI_SCRIBBLE_LEN];
    for (idx, byte) in frame[8..12].iter().copied().enumerate() {
        if byte > 0x7F {
            return Err(HuiProtocolError::InvalidDataByte(byte));
        }
        text[idx] = byte;
    }
    Ok((channel, text))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HuiScribbleStripCache {
    strips: BTreeMap<u8, [u8; HUI_SCRIBBLE_LEN]>,
}

impl HuiScribbleStripCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_if_changed(
        &mut self,
        channel: u8,
        text: &str,
    ) -> Result<Option<[u8; 13]>, HuiProtocolError> {
        if channel >= HUI_CHANNEL_COUNT {
            return Err(HuiProtocolError::InvalidChannel(channel));
        }
        let formatted = format_scribble_ascii_4(text);
        if self.strips.get(&channel) == Some(&formatted) {
            return Ok(None);
        }
        self.strips.insert(channel, formatted);
        Ok(Some(encode_scribble_sysex(channel, text)?))
    }

    pub fn get(&self, channel: u8) -> Option<[u8; HUI_SCRIBBLE_LEN]> {
        self.strips.get(&channel).copied()
    }

    pub fn clear(&mut self) {
        self.strips.clear();
    }
}

#[cfg(test)]
mod tests;
