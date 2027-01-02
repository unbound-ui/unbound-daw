use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FADER_COUNT: u8 = 8;
const ZONE_COUNT: u8 = 30;
const PORT_COUNT: u8 = 8;
const FADER_MSB_BASE_CC: u8 = 0x00;
const FADER_LSB_BASE_CC: u8 = 0x20;
const ZONE_SELECT_CC: u8 = 0x0F;
const PORT_SWITCH_CC: u8 = 0x2F;
const PORT_ON_BIT: u8 = 0x40;
const PORT_INDEX_MASK: u8 = 0x0F;
const PING_NOTE: u8 = 0x00;
const MAX_DATA_7BIT: u8 = 0x7F;
const MAX_VALUE_14BIT: u16 = 0x3FFF;
const UNITY_VALUE_14BIT: u16 = 0x3000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaderChannel(u8);

impl FaderChannel {
    pub fn new(index: u8) -> Result<Self, HuiError> {
        if index >= FADER_COUNT {
            return Err(HuiError::InvalidFaderChannel { index });
        }
        Ok(Self(index))
    }

    pub fn index(self) -> u8 {
        self.0
    }

    pub fn msb_cc(self) -> u8 {
        FADER_MSB_BASE_CC + self.0
    }

    pub fn lsb_cc(self) -> u8 {
        FADER_LSB_BASE_CC + self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ZoneId(u8);

impl ZoneId {
    pub fn new(raw: u8) -> Result<Self, HuiError> {
        if raw >= ZONE_COUNT {
            return Err(HuiError::InvalidZoneId { zone: raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u8 {
        self.0
    }

    pub fn kind(self) -> HuiZoneKind {
        match self.0 {
            0..=7 => HuiZoneKind::ChannelStrip(self.0),
            8 => HuiZoneKind::KeyboardShortcuts,
            9 => HuiZoneKind::WindowSelect,
            10 => HuiZoneKind::ChannelSelect,
            11 => HuiZoneKind::Assign,
            12 => HuiZoneKind::CursorMove,
            13 => HuiZoneKind::Transport,
            14 => HuiZoneKind::TransportAlt,
            15 => HuiZoneKind::TransportTime,
            16 => HuiZoneKind::AutoEnable,
            17 => HuiZoneKind::AutoMode,
            18 => HuiZoneKind::StatusGroup,
            19 => HuiZoneKind::Edit,
            20 => HuiZoneKind::FunctionKey,
            21 => HuiZoneKind::ParamEdit,
            22 => HuiZoneKind::SendSelect,
            23 => HuiZoneKind::AuxSelect,
            24 => HuiZoneKind::DspEdit,
            25 => HuiZoneKind::ControlRoom,
            26 => HuiZoneKind::NumPad,
            27 => HuiZoneKind::JogWheel,
            28 => HuiZoneKind::SwitchCtrl,
            _ => HuiZoneKind::Reserved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId(u8);

impl PortId {
    pub fn new(raw: u8) -> Result<Self, HuiError> {
        if raw >= PORT_COUNT {
            return Err(HuiError::InvalidPortId { port: raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u8 {
        self.0
    }

    pub fn as_channel_strip_port(self) -> Option<ChannelStripPort> {
        match self.0 {
            0 => Some(ChannelStripPort::VpotSelect),
            1 => Some(ChannelStripPort::Select),
            2 => Some(ChannelStripPort::Mute),
            3 => Some(ChannelStripPort::Solo),
            4 => Some(ChannelStripPort::Auto),
            5 => Some(ChannelStripPort::Insert),
            6 => Some(ChannelStripPort::RecordArm),
            7 => Some(ChannelStripPort::Touch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HuiZoneKind {
    ChannelStrip(u8),
    KeyboardShortcuts,
    WindowSelect,
    ChannelSelect,
    Assign,
    CursorMove,
    Transport,
    TransportAlt,
    TransportTime,
    AutoEnable,
    AutoMode,
    StatusGroup,
    Edit,
    FunctionKey,
    ParamEdit,
    SendSelect,
    AuxSelect,
    DspEdit,
    ControlRoom,
    NumPad,
    JogWheel,
    SwitchCtrl,
    Reserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStripPort {
    VpotSelect,
    Select,
    Mute,
    Solo,
    Auto,
    Insert,
    RecordArm,
    Touch,
}

impl ChannelStripPort {
    pub fn port_index(self) -> u8 {
        match self {
            Self::VpotSelect => 0,
            Self::Select => 1,
            Self::Mute => 2,
            Self::Solo => 3,
            Self::Auto => 4,
            Self::Insert => 5,
            Self::RecordArm => 6,
            Self::Touch => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HuiSwitchState {
    Off,
    On,
}

impl HuiSwitchState {
    pub fn from_bool(active: bool) -> Self {
        if active { Self::On } else { Self::Off }
    }

    pub fn is_on(self) -> bool {
        matches!(self, Self::On)
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaderValue14(u16);

impl FaderValue14 {
    pub fn new(raw: u16) -> Result<Self, HuiError> {
        if raw > MAX_VALUE_14BIT {
            return Err(HuiError::FaderValueOutOfRange { value: raw });
        }
        Ok(Self(raw))
    }

    pub fn from_msb_lsb(msb: u8, lsb: u8) -> Result<Self, HuiError> {
        if msb > MAX_DATA_7BIT {
            return Err(HuiError::DataByteOutOfRange { byte: msb });
        }
        if lsb > MAX_DATA_7BIT {
            return Err(HuiError::DataByteOutOfRange { byte: lsb });
        }
        let raw = ((u16::from(msb)) << 7) | u16::from(lsb);
        Ok(Self(raw))
    }

    pub fn zero() -> Self {
        Self(0)
    }

    pub fn unity() -> Self {
        Self(UNITY_VALUE_14BIT)
    }

    pub fn max() -> Self {
        Self(MAX_VALUE_14BIT)
    }

    pub fn raw(self) -> u16 {
        self.0
    }

    pub fn msb(self) -> u8 {
        ((self.0 >> 7) & u16::from(MAX_DATA_7BIT)) as u8
    }

    pub fn lsb(self) -> u8 {
        (self.0 & u16::from(MAX_DATA_7BIT)) as u8
    }

    pub fn to_normalized(self) -> f64 {
        f64::from(self.0) / f64::from(MAX_VALUE_14BIT)
    }

    pub fn from_normalized(normalized: f64) -> Result<Self, HuiError> {
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err(HuiError::NormalizedValueOutOfRange { value: normalized });
        }
        let scaled = (normalized * f64::from(MAX_VALUE_14BIT)).round() as u16;
        Ok(Self(scaled.min(MAX_VALUE_14BIT)))
    }

    pub fn approx_db(self) -> f64 {
        if self.0 == 0 {
            return f64::NEG_INFINITY;
        }
        let norm = self.to_normalized();
        let unity_norm = f64::from(UNITY_VALUE_14BIT) / f64::from(MAX_VALUE_14BIT);
        if norm <= unity_norm {
            let ratio = norm / unity_norm;
            40.0 * ratio.log10()
        } else {
            let upper = (norm - unity_norm) / (1.0 - unity_norm);
            upper * 10.0
        }
    }

    pub fn abs_diff(self, other: Self) -> u16 {
        self.0.abs_diff(other.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuiMidiMessage {
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    SysExPing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuiFrameEvent {
    FaderMoved {
        fader: FaderChannel,
        value: FaderValue14,
        msb: u8,
        lsb: u8,
    },
    FaderTouched {
        fader: FaderChannel,
        touched: bool,
    },
    ZoneSelected {
        zone: ZoneId,
    },
    ZonePortChanged {
        zone: ZoneId,
        port: PortId,
        state: HuiSwitchState,
    },
    ActiveSensingPing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HuiError {
    InvalidFaderChannel { index: u8 },
    InvalidZoneId { zone: u8 },
    InvalidPortId { port: u8 },
    InvalidMidiChannel { channel: u8 },
    DataByteOutOfRange { byte: u8 },
    FaderValueOutOfRange { value: u16 },
    NormalizedValueOutOfRange { value: f64 },
    OrphanPortSwitch { raw_value: u8 },
    ReservedPortBits { raw_value: u8 },
    InvalidPingTimeout { timeout_ms: u64 },
    InvalidDeadband { deadband: u16 },
    InvalidHistoryLimit { limit: usize },
}

impl HuiError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidFaderChannel { index } => {
                format!("无效的推子通道索引：{index}，有效范围为 0..=7")
            }
            Self::InvalidZoneId { zone } => {
                format!("无效的分区编号：{zone}，有效范围为 0..=29")
            }
            Self::InvalidPortId { port } => {
                format!("无效的端口编号：{port}，有效范围为 0..=7")
            }
            Self::InvalidMidiChannel { channel } => {
                format!("无效的 MIDI 通道：{channel}，有效范围为 0..=15")
            }
            Self::DataByteOutOfRange { byte } => {
                format!("MIDI 数据字节越界：{byte}，必须小于等于 127")
            }
            Self::FaderValueOutOfRange { value } => {
                format!("14 位推子值越界：{value}，有效范围为 0..=16383")
            }
            Self::NormalizedValueOutOfRange { value } => {
                format!("归一化推子值越界：{value}，必须为 0.0..=1.0 之间的有限浮点数")
            }
            Self::OrphanPortSwitch { raw_value } => {
                format!("收到未先选定分区的孤立端口开关消息：0x{raw_value:02X}")
            }
            Self::ReservedPortBits { raw_value } => {
                format!("端口开关消息包含保留位：0x{raw_value:02X}")
            }
            Self::InvalidPingTimeout { timeout_ms } => {
                format!("无效的心跳超时阈值：{timeout_ms} 毫秒，必须大于 0")
            }
            Self::InvalidDeadband { deadband } => {
                format!("无效的推子死区阈值：{deadband}，必须小于等于 16383")
            }
            Self::InvalidHistoryLimit { limit } => {
                format!("无效的历史事件容量上限：{limit}，必须大于 0")
            }
        }
    }
}

impl fmt::Display for HuiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for HuiError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuiConfig {
    pub midi_channel: u8,
    pub strict_channel: bool,
    pub require_lsb_for_fader: bool,
    pub ping_timeout_ms: u64,
    pub fader_deadband: u16,
    pub max_history_events: usize,
    pub auto_touch_on_fader_move: bool,
}

impl HuiConfig {
    pub fn standard() -> Self {
        Self {
            midi_channel: 0,
            strict_channel: true,
            require_lsb_for_fader: true,
            ping_timeout_ms: 2500,
            fader_deadband: 0,
            max_history_events: 256,
            auto_touch_on_fader_move: false,
        }
    }

    pub fn coarse_msb_only() -> Self {
        Self {
            midi_channel: 0,
            strict_channel: true,
            require_lsb_for_fader: false,
            ping_timeout_ms: 2500,
            fader_deadband: 16,
            max_history_events: 256,
            auto_touch_on_fader_move: true,
        }
    }

    pub fn validate(&self) -> Result<(), HuiError> {
        if self.midi_channel > 15 {
            return Err(HuiError::InvalidMidiChannel {
                channel: self.midi_channel,
            });
        }
        if self.ping_timeout_ms == 0 {
            return Err(HuiError::InvalidPingTimeout {
                timeout_ms: self.ping_timeout_ms,
            });
        }
        if self.fader_deadband > MAX_VALUE_14BIT {
            return Err(HuiError::InvalidDeadband {
                deadband: self.fader_deadband,
            });
        }
        if self.max_history_events == 0 {
            return Err(HuiError::InvalidHistoryLimit {
                limit: self.max_history_events,
            });
        }
        Ok(())
    }
}

impl Default for HuiConfig {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderState {
    pub channel: FaderChannel,
    pub value: FaderValue14,
    pub pending_msb: Option<u8>,
    pub touched: bool,
    pub motor_override: bool,
    pub last_update_ms: u64,
    pub move_count: u64,
}

impl FaderState {
    pub fn new(channel: FaderChannel) -> Self {
        Self {
            channel,
            value: FaderValue14::zero(),
            pending_msb: None,
            touched: false,
            motor_override: false,
            last_update_ms: 0,
            move_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZonePortTable {
    entries: BTreeMap<u8, BTreeMap<u8, HuiSwitchState>>,
    dirty_coords: BTreeSet<(u8, u8)>,
}

impl ZonePortTable {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            dirty_coords: BTreeSet::new(),
        }
    }

    pub fn set(&mut self, zone: ZoneId, port: PortId, state: HuiSwitchState) -> bool {
        let port_map = self.entries.entry(zone.raw()).or_default();
        let prev = port_map
            .insert(port.raw(), state)
            .unwrap_or(HuiSwitchState::Off);
        if prev != state {
            self.dirty_coords.insert((zone.raw(), port.raw()));
            return true;
        }
        false
    }

    pub fn get(&self, zone: ZoneId, port: PortId) -> HuiSwitchState {
        self.entries
            .get(&zone.raw())
            .and_then(|ports| ports.get(&port.raw()))
            .copied()
            .unwrap_or(HuiSwitchState::Off)
    }

    pub fn active_ports_in_zone(&self, zone: ZoneId) -> BTreeSet<u8> {
        let mut active = BTreeSet::new();
        if let Some(ports) = self.entries.get(&zone.raw()) {
            for (&port_idx, &state) in ports {
                if state.is_on() {
                    active.insert(port_idx);
                }
            }
        }
        active
    }

    pub fn total_active_ports(&self) -> usize {
        self.entries
            .values()
            .flat_map(|ports| ports.values())
            .filter(|state| state.is_on())
            .count()
    }

    pub fn zone_count(&self) -> usize {
        self.entries.len()
    }

    pub fn take_dirty_coords(&mut self) -> BTreeSet<(u8, u8)> {
        core::mem::take(&mut self.dirty_coords)
    }

    pub fn dirty_count(&self) -> usize {
        self.dirty_coords.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.dirty_coords.clear();
    }

    pub fn diff(&self, other: &Self) -> Vec<ZonePortDiffEntry> {
        let mut all_zones = BTreeSet::new();
        for &z in self.entries.keys() {
            all_zones.insert(z);
        }
        for &z in other.entries.keys() {
            all_zones.insert(z);
        }
        let mut diffs = Vec::new();
        for z in all_zones {
            for p in 0..PORT_COUNT {
                let left = self
                    .entries
                    .get(&z)
                    .and_then(|m| m.get(&p))
                    .copied()
                    .unwrap_or(HuiSwitchState::Off);
                let right = other
                    .entries
                    .get(&z)
                    .and_then(|m| m.get(&p))
                    .copied()
                    .unwrap_or(HuiSwitchState::Off);
                if left != right {
                    diffs.push(ZonePortDiffEntry {
                        zone: z,
                        port: p,
                        before: left,
                        after: right,
                    });
                }
            }
        }
        diffs
    }
}

impl Default for ZonePortTable {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZonePortDiffEntry {
    pub zone: u8,
    pub port: u8,
    pub before: HuiSwitchState,
    pub after: HuiSwitchState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderDiffEntry {
    pub fader: u8,
    pub before: FaderValue14,
    pub after: FaderValue14,
    pub before_touched: bool,
    pub after_touched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionDiff {
    pub fader_diffs: Vec<FaderDiffEntry>,
    pub zone_port_diffs: Vec<ZonePortDiffEntry>,
    pub active_zone_before: Option<ZoneId>,
    pub active_zone_after: Option<ZoneId>,
}

impl SessionDiff {
    pub fn is_empty(&self) -> bool {
        self.fader_diffs.is_empty()
            && self.zone_port_diffs.is_empty()
            && self.active_zone_before == self.active_zone_after
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelStripSnapshot {
    pub channel: FaderChannel,
    pub value: FaderValue14,
    pub touched: bool,
    pub select: bool,
    pub mute: bool,
    pub solo: bool,
    pub auto_enabled: bool,
    pub vpot_select: bool,
    pub insert_bypassed: bool,
    pub record_armed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HuiStats {
    pub decoded_messages: u64,
    pub fader_events: u64,
    pub touch_events: u64,
    pub zone_select_count: u64,
    pub port_switch_count: u64,
    pub ping_count: u64,
    pub error_count: u64,
    pub orphan_port_count: u64,
    pub ignored_channel_count: u64,
    pub deadband_suppressed_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuiAuditReport {
    pub fader_count: usize,
    pub pending_msb_count: usize,
    pub active_zone: Option<ZoneId>,
    pub tracked_zone_count: usize,
    pub active_port_count: usize,
    pub orphan_port_count: u64,
    pub error_count: u64,
    pub ping_alive: bool,
    pub fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct HuiSession {
    config: HuiConfig,
    faders: BTreeMap<u8, FaderState>,
    zone_ports: ZonePortTable,
    active_zone: Option<ZoneId>,
    last_ping_ms: Option<u64>,
    history: Vec<(u64, HuiFrameEvent)>,
    stats: HuiStats,
}

impl HuiSession {
    pub fn new(config: HuiConfig) -> Result<Self, HuiError> {
        config.validate()?;
        let mut faders = BTreeMap::new();
        for i in 0..FADER_COUNT {
            let ch = FaderChannel::new(i)?;
            faders.insert(i, FaderState::new(ch));
        }
        Ok(Self {
            config,
            faders,
            zone_ports: ZonePortTable::new(),
            active_zone: None,
            last_ping_ms: None,
            history: Vec::new(),
            stats: HuiStats::default(),
        })
    }

    pub fn config(&self) -> HuiConfig {
        self.config
    }

    pub fn stats(&self) -> HuiStats {
        self.stats
    }

    pub fn active_zone(&self) -> Option<ZoneId> {
        self.active_zone
    }

    pub fn last_ping_ms(&self) -> Option<u64> {
        self.last_ping_ms
    }

    pub fn zone_ports(&self) -> &ZonePortTable {
        &self.zone_ports
    }

    pub fn zone_ports_mut(&mut self) -> &mut ZonePortTable {
        &mut self.zone_ports
    }

    pub fn fader_state(&self, fader: FaderChannel) -> Result<FaderState, HuiError> {
        self.faders
            .get(&fader.index())
            .copied()
            .ok_or(HuiError::InvalidFaderChannel {
                index: fader.index(),
            })
    }

    pub fn history(&self) -> &[(u64, HuiFrameEvent)] {
        &self.history
    }

    pub fn is_ping_timed_out(&self, now_ms: u64) -> bool {
        match self.last_ping_ms {
            None => true,
            Some(last) => now_ms.saturating_sub(last) > self.config.ping_timeout_ms,
        }
    }

    pub fn reset(&mut self) {
        self.faders.clear();
        for i in 0..FADER_COUNT {
            self.faders.insert(i, FaderState::new(FaderChannel(i)));
        }
        self.zone_ports.clear();
        self.active_zone = None;
        self.last_ping_ms = None;
        self.history.clear();
        self.stats = HuiStats::default();
    }

    fn push_history(&mut self, timestamp_ms: u64, event: HuiFrameEvent) {
        if self.history.len() >= self.config.max_history_events {
            self.history.remove(0);
        }
        self.history.push((timestamp_ms, event));
    }

    fn check_channel(&mut self, channel: u8) -> Result<bool, HuiError> {
        if channel > 15 {
            self.stats.error_count += 1;
            return Err(HuiError::InvalidMidiChannel { channel });
        }
        if self.config.strict_channel && channel != self.config.midi_channel {
            self.stats.ignored_channel_count += 1;
            return Ok(false);
        }
        Ok(true)
    }

    fn validate_data_byte(&mut self, byte: u8) -> Result<(), HuiError> {
        if byte > MAX_DATA_7BIT {
            self.stats.error_count += 1;
            return Err(HuiError::DataByteOutOfRange { byte });
        }
        Ok(())
    }

    pub fn decode_message(
        &mut self,
        msg: HuiMidiMessage,
        timestamp_ms: u64,
    ) -> Result<Option<HuiFrameEvent>, HuiError> {
        self.stats.decoded_messages += 1;
        match msg {
            HuiMidiMessage::SysExPing => {
                self.last_ping_ms = Some(timestamp_ms);
                self.stats.ping_count += 1;
                let event = HuiFrameEvent::ActiveSensingPing;
                self.push_history(timestamp_ms, event);
                Ok(Some(event))
            }
            HuiMidiMessage::NoteOn {
                channel,
                note,
                velocity,
            } => {
                if !self.check_channel(channel)? {
                    return Ok(None);
                }
                self.validate_data_byte(note)?;
                self.validate_data_byte(velocity)?;
                if note == PING_NOTE {
                    self.last_ping_ms = Some(timestamp_ms);
                    self.stats.ping_count += 1;
                    let event = HuiFrameEvent::ActiveSensingPing;
                    self.push_history(timestamp_ms, event);
                    return Ok(Some(event));
                }
                Ok(None)
            }
            HuiMidiMessage::ControlChange {
                channel,
                controller,
                value,
            } => {
                if !self.check_channel(channel)? {
                    return Ok(None);
                }
                self.validate_data_byte(controller)?;
                self.validate_data_byte(value)?;

                if controller < FADER_COUNT {
                    return self.handle_fader_msb(controller, value, timestamp_ms);
                }
                if (FADER_LSB_BASE_CC..FADER_LSB_BASE_CC + FADER_COUNT).contains(&controller) {
                    return self.handle_fader_lsb(
                        controller - FADER_LSB_BASE_CC,
                        value,
                        timestamp_ms,
                    );
                }
                if controller == ZONE_SELECT_CC {
                    return self.handle_zone_select(value, timestamp_ms);
                }
                if controller == PORT_SWITCH_CC {
                    return self.handle_port_switch(value, timestamp_ms);
                }
                Ok(None)
            }
        }
    }

    pub fn decode_batch(
        &mut self,
        messages: &[(u64, HuiMidiMessage)],
    ) -> Result<Vec<HuiFrameEvent>, HuiError> {
        let mut events = Vec::new();
        for &(ts, msg) in messages {
            if let Some(ev) = self.decode_message(msg, ts)? {
                events.push(ev);
            }
        }
        Ok(events)
    }

    fn handle_fader_msb(
        &mut self,
        fader_idx: u8,
        msb: u8,
        timestamp_ms: u64,
    ) -> Result<Option<HuiFrameEvent>, HuiError> {
        let channel = FaderChannel::new(fader_idx)?;
        if self.config.require_lsb_for_fader {
            if let Some(state) = self.faders.get_mut(&fader_idx) {
                state.pending_msb = Some(msb);
            }
            return Ok(None);
        }
        let val = FaderValue14::from_msb_lsb(msb, 0)?;
        self.apply_fader_value(channel, val, timestamp_ms)
    }

    fn handle_fader_lsb(
        &mut self,
        fader_idx: u8,
        lsb: u8,
        timestamp_ms: u64,
    ) -> Result<Option<HuiFrameEvent>, HuiError> {
        let channel = FaderChannel::new(fader_idx)?;
        let msb = self
            .faders
            .get(&fader_idx)
            .and_then(|s| s.pending_msb.or(Some(s.value.msb())))
            .unwrap_or(0);
        let val = FaderValue14::from_msb_lsb(msb, lsb)?;
        self.apply_fader_value(channel, val, timestamp_ms)
    }

    fn apply_fader_value(
        &mut self,
        channel: FaderChannel,
        new_value: FaderValue14,
        timestamp_ms: u64,
    ) -> Result<Option<HuiFrameEvent>, HuiError> {
        let deadband = self.config.fader_deadband;
        let auto_touch = self.config.auto_touch_on_fader_move;
        let Some(state) = self.faders.get_mut(&channel.index()) else {
            return Err(HuiError::InvalidFaderChannel {
                index: channel.index(),
            });
        };
        state.pending_msb = None;
        if deadband > 0 && state.move_count > 0 && state.value.abs_diff(new_value) < deadband {
            self.stats.deadband_suppressed_count += 1;
            return Ok(None);
        }
        state.value = new_value;
        state.last_update_ms = timestamp_ms;
        state.move_count += 1;
        if auto_touch {
            state.touched = true;
        }
        self.stats.fader_events += 1;
        let event = HuiFrameEvent::FaderMoved {
            fader: channel,
            value: new_value,
            msb: new_value.msb(),
            lsb: new_value.lsb(),
        };
        self.push_history(timestamp_ms, event);
        Ok(Some(event))
    }

    fn handle_zone_select(
        &mut self,
        raw_zone: u8,
        timestamp_ms: u64,
    ) -> Result<Option<HuiFrameEvent>, HuiError> {
        let zone = match ZoneId::new(raw_zone) {
            Ok(z) => z,
            Err(err) => {
                self.stats.error_count += 1;
                return Err(err);
            }
        };
        self.active_zone = Some(zone);
        self.stats.zone_select_count += 1;
        let event = HuiFrameEvent::ZoneSelected { zone };
        self.push_history(timestamp_ms, event);
        Ok(Some(event))
    }

    fn handle_port_switch(
        &mut self,
        raw_value: u8,
        timestamp_ms: u64,
    ) -> Result<Option<HuiFrameEvent>, HuiError> {
        let Some(zone) = self.active_zone else {
            self.stats.error_count += 1;
            self.stats.orphan_port_count += 1;
            return Err(HuiError::OrphanPortSwitch { raw_value });
        };
        let reserved_mask = 0x30u8;
        if (raw_value & reserved_mask) != 0 {
            self.stats.error_count += 1;
            return Err(HuiError::ReservedPortBits { raw_value });
        }
        let port_raw = raw_value & PORT_INDEX_MASK;
        let port = match PortId::new(port_raw) {
            Ok(p) => p,
            Err(err) => {
                self.stats.error_count += 1;
                return Err(err);
            }
        };
        let state = HuiSwitchState::from_bool((raw_value & PORT_ON_BIT) != 0);
        self.zone_ports.set(zone, port, state);
        self.stats.port_switch_count += 1;
        if let HuiZoneKind::ChannelStrip(ch_idx) = zone.kind()
            && port.as_channel_strip_port() == Some(ChannelStripPort::Touch)
            && let Some(fader_state) = self.faders.get_mut(&ch_idx)
        {
            fader_state.touched = state.is_on();
            self.stats.touch_events += 1;
            let touch_ev = HuiFrameEvent::FaderTouched {
                fader: fader_state.channel,
                touched: state.is_on(),
            };
            self.push_history(timestamp_ms, touch_ev);
        }
        let event = HuiFrameEvent::ZonePortChanged { zone, port, state };
        self.push_history(timestamp_ms, event);
        Ok(Some(event))
    }

    pub fn set_fader_motor_override(
        &mut self,
        fader: FaderChannel,
        active: bool,
    ) -> Result<(), HuiError> {
        let state = self
            .faders
            .get_mut(&fader.index())
            .ok_or(HuiError::InvalidFaderChannel {
                index: fader.index(),
            })?;
        state.motor_override = active;
        Ok(())
    }

    pub fn encode_fader_feedback(
        &self,
        fader: FaderChannel,
        value: FaderValue14,
    ) -> [HuiMidiMessage; 2] {
        [
            HuiMidiMessage::ControlChange {
                channel: self.config.midi_channel,
                controller: fader.msb_cc(),
                value: value.msb(),
            },
            HuiMidiMessage::ControlChange {
                channel: self.config.midi_channel,
                controller: fader.lsb_cc(),
                value: value.lsb(),
            },
        ]
    }

    pub fn encode_zone_port_led(
        &self,
        zone: ZoneId,
        port: PortId,
        state: HuiSwitchState,
    ) -> [HuiMidiMessage; 2] {
        let port_val = if state.is_on() {
            PORT_ON_BIT | port.raw()
        } else {
            port.raw()
        };
        [
            HuiMidiMessage::ControlChange {
                channel: self.config.midi_channel,
                controller: ZONE_SELECT_CC,
                value: zone.raw(),
            },
            HuiMidiMessage::ControlChange {
                channel: self.config.midi_channel,
                controller: PORT_SWITCH_CC,
                value: port_val,
            },
        ]
    }

    pub fn encode_ping(&self) -> HuiMidiMessage {
        HuiMidiMessage::NoteOn {
            channel: self.config.midi_channel,
            note: PING_NOTE,
            velocity: MAX_DATA_7BIT,
        }
    }

    pub fn channel_strip_snapshot(
        &self,
        channel: FaderChannel,
    ) -> Result<ChannelStripSnapshot, HuiError> {
        let fader = self.fader_state(channel)?;
        let zone = ZoneId::new(channel.index())?;
        let is_on = |port: ChannelStripPort| -> bool {
            PortId::new(port.port_index())
                .map(|pid| self.zone_ports.get(zone, pid).is_on())
                .unwrap_or(false)
        };
        Ok(ChannelStripSnapshot {
            channel,
            value: fader.value,
            touched: fader.touched,
            select: is_on(ChannelStripPort::Select),
            mute: is_on(ChannelStripPort::Mute),
            solo: is_on(ChannelStripPort::Solo),
            auto_enabled: is_on(ChannelStripPort::Auto),
            vpot_select: is_on(ChannelStripPort::VpotSelect),
            insert_bypassed: is_on(ChannelStripPort::Insert),
            record_armed: is_on(ChannelStripPort::RecordArm),
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let mut mix = |bytes: &[u8]| {
            for &b in bytes {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV1A_PRIME);
            }
        };
        mix(&[self.config.midi_channel]);
        match self.active_zone {
            Some(z) => mix(&[1, z.raw()]),
            None => mix(&[0, 0]),
        }
        for (&idx, state) in &self.faders {
            mix(&[idx]);
            mix(&state.value.raw().to_be_bytes());
            mix(&[u8::from(state.touched), u8::from(state.motor_override)]);
        }
        for (&zone, ports) in &self.zone_ports.entries {
            for (&port, &state) in ports {
                mix(&[zone, port, u8::from(state.is_on())]);
            }
        }
        hash
    }

    pub fn audit_integrity(&self, now_ms: u64) -> HuiAuditReport {
        let pending_msb_count = self
            .faders
            .values()
            .filter(|f| f.pending_msb.is_some())
            .count();
        HuiAuditReport {
            fader_count: self.faders.len(),
            pending_msb_count,
            active_zone: self.active_zone,
            tracked_zone_count: self.zone_ports.zone_count(),
            active_port_count: self.zone_ports.total_active_ports(),
            orphan_port_count: self.stats.orphan_port_count,
            error_count: self.stats.error_count,
            ping_alive: !self.is_ping_timed_out(now_ms),
            fingerprint: self.fingerprint_fnv1a64(),
        }
    }

    pub fn diff(&self, other: &Self) -> SessionDiff {
        let mut fader_diffs = Vec::new();
        for i in 0..FADER_COUNT {
            if let (Some(left), Some(right)) = (self.faders.get(&i), other.faders.get(&i))
                && (left.value != right.value || left.touched != right.touched)
            {
                fader_diffs.push(FaderDiffEntry {
                    fader: i,
                    before: left.value,
                    after: right.value,
                    before_touched: left.touched,
                    after_touched: right.touched,
                });
            }
        }
        SessionDiff {
            fader_diffs,
            zone_port_diffs: self.zone_ports.diff(&other.zone_ports),
            active_zone_before: self.active_zone,
            active_zone_after: other.active_zone,
        }
    }
}

#[cfg(test)]
mod tests;
