use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum DmxError {
    NetOutOfRange(u8),
    SubnetOutOfRange(u8),
    UniverseOutOfRange(u8),
    PortAddressOutOfRange(u16),
    ChannelOutOfRange(u16),
    FixtureRangeOverflow {
        fixture_id: String,
        start_channel: u16,
        footprint: u16,
    },
    FixtureOverlap {
        existing_id: String,
        new_id: String,
        channel: u16,
    },
    DuplicateFixtureId(String),
    InvalidFrameLength(usize),
    InvalidArtNetHeader,
    UnsupportedOpCode(u16),
    UnsupportedProtocolVersion(u16),
    PacketTooShort {
        expected: usize,
        actual: usize,
    },
    PacketLengthMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidBpm(f64),
    InvalidBeat(f64),
    InvalidIntensity(f64),
    DuplicateCueId(String),
    EmptyCueName(String),
    InvalidFadeDuration(String),
}

impl fmt::Display for DmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NetOutOfRange(v) => write!(f, "Art-Net Net 超出有效范围 0..=127：{v}"),
            Self::SubnetOutOfRange(v) => write!(f, "Art-Net Subnet 超出有效范围 0..=15：{v}"),
            Self::UniverseOutOfRange(v) => write!(f, "Art-Net Universe 超出有效范围 0..=15：{v}"),
            Self::PortAddressOutOfRange(v) => {
                write!(f, "Art-Net 端口地址超出 15 位范围 0..=32767：{v}")
            }
            Self::ChannelOutOfRange(v) => write!(f, "DMX 通道号超出有效范围 1..=512：{v}"),
            Self::FixtureRangeOverflow {
                fixture_id,
                start_channel,
                footprint,
            } => write!(
                f,
                "灯具 {fixture_id} 地址范围溢出：起始通道 {start_channel}，占用通道数 {footprint}"
            ),
            Self::FixtureOverlap {
                existing_id,
                new_id,
                channel,
            } => write!(
                f,
                "灯具 {new_id} 与既有灯具 {existing_id} 在通道 {channel} 发生地址冲突"
            ),
            Self::DuplicateFixtureId(id) => write!(f, "灯具标识重复：{id}"),
            Self::InvalidFrameLength(len) => {
                write!(f, "ArtDmx 数据长度无效，必须为 2..=512：{len}")
            }
            Self::InvalidArtNetHeader => write!(f, "Art-Net 数据包头签名无效"),
            Self::UnsupportedOpCode(code) => write!(f, "不支持的 Art-Net 操作码：0x{code:04X}"),
            Self::UnsupportedProtocolVersion(ver) => {
                write!(f, "不支持的 Art-Net 协议版本：{ver}")
            }
            Self::PacketTooShort { expected, actual } => {
                write!(
                    f,
                    "ArtDmx 数据包长度不足：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::PacketLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "ArtDmx 数据长度字段与载荷不匹配：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidBpm(bpm) => write!(f, "BPM 必须为正有限数值：{bpm}"),
            Self::InvalidBeat(beat) => write!(f, "节拍位置必须为非负有限数值：{beat}"),
            Self::InvalidIntensity(v) => write!(f, "总控亮度必须在 0.0..=1.0 范围内：{v}"),
            Self::DuplicateCueId(id) => write!(f, "触发点标识重复：{id}"),
            Self::EmptyCueName(id) => write!(f, "触发点名称不能为空：{id}"),
            Self::InvalidFadeDuration(id) => {
                write!(f, "触发点淡变时长无效（必须为非负有限数值）：{id}")
            }
        }
    }
}

impl std::error::Error for DmxError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmxUniverseAddress {
    net: u8,
    subnet: u8,
    universe: u8,
}

impl DmxUniverseAddress {
    pub fn new(net: u8, subnet: u8, universe: u8) -> Result<Self, DmxError> {
        if net > 127 {
            return Err(DmxError::NetOutOfRange(net));
        }
        if subnet > 15 {
            return Err(DmxError::SubnetOutOfRange(subnet));
        }
        if universe > 15 {
            return Err(DmxError::UniverseOutOfRange(universe));
        }
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn from_port_address(port_address: u16) -> Result<Self, DmxError> {
        if port_address > 0x7FFF {
            return Err(DmxError::PortAddressOutOfRange(port_address));
        }
        let net = ((port_address >> 8) & 0x7F) as u8;
        let subnet = ((port_address >> 4) & 0x0F) as u8;
        let universe = (port_address & 0x0F) as u8;
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn net(self) -> u8 {
        self.net
    }

    pub fn subnet(self) -> u8 {
        self.subnet
    }

    pub fn universe(self) -> u8 {
        self.universe
    }

    pub fn port_address(self) -> u16 {
        ((self.net as u16) << 8) | ((self.subnet as u16) << 4) | (self.universe as u16)
    }

    pub fn sub_uni_byte(self) -> u8 {
        (self.subnet << 4) | self.universe
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmxChannel(u16);

impl DmxChannel {
    pub fn new(slot: u16) -> Result<Self, DmxError> {
        if slot == 0 || slot > 512 {
            return Err(DmxError::ChannelOutOfRange(slot));
        }
        Ok(Self(slot))
    }

    pub fn slot(self) -> u16 {
        self.0
    }

    pub fn zero_based(self) -> usize {
        (self.0 - 1) as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxFrame {
    slots: [u8; 512],
}

impl Default for DmxFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl DmxFrame {
    pub fn new() -> Self {
        Self { slots: [0; 512] }
    }

    pub fn set_channel(&mut self, channel: DmxChannel, value: u8) {
        self.slots[channel.zero_based()] = value;
    }

    pub fn get_channel(&self, channel: DmxChannel) -> u8 {
        self.slots[channel.zero_based()]
    }

    pub fn set_slot(&mut self, slot: u16, value: u8) -> Result<(), DmxError> {
        let ch = DmxChannel::new(slot)?;
        self.set_channel(ch, value);
        Ok(())
    }

    pub fn get_slot(&self, slot: u16) -> Result<u8, DmxError> {
        let ch = DmxChannel::new(slot)?;
        Ok(self.get_channel(ch))
    }

    pub fn as_slice(&self) -> &[u8; 512] {
        &self.slots
    }

    pub fn active_channel_count(&self) -> usize {
        self.slots.iter().filter(|&&v| v > 0).count()
    }

    pub fn clear(&mut self) {
        self.slots = [0; 512];
    }

    pub fn from_sparse(values: &BTreeMap<u16, u8>) -> Result<Self, DmxError> {
        let mut frame = Self::new();
        for (&slot, &value) in values {
            frame.set_slot(slot, value)?;
        }
        Ok(frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatch {
    pub fixture_id: String,
    pub start_channel: DmxChannel,
    pub footprint: u16,
    pub dimmer_channels: BTreeSet<u16>,
}

#[derive(Debug, Clone, Default)]
pub struct UniversePatchMap {
    fixtures: BTreeMap<String, FixturePatch>,
    owner_by_slot: BTreeMap<u16, String>,
}

impl UniversePatchMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_fixture(&mut self, patch: FixturePatch) -> Result<(), DmxError> {
        if self.fixtures.contains_key(&patch.fixture_id) {
            return Err(DmxError::DuplicateFixtureId(patch.fixture_id));
        }
        if patch.footprint == 0 {
            return Err(DmxError::FixtureRangeOverflow {
                fixture_id: patch.fixture_id,
                start_channel: patch.start_channel.slot(),
                footprint: patch.footprint,
            });
        }
        let end_slot = patch
            .start_channel
            .slot()
            .checked_add(patch.footprint - 1)
            .ok_or_else(|| DmxError::FixtureRangeOverflow {
                fixture_id: patch.fixture_id.clone(),
                start_channel: patch.start_channel.slot(),
                footprint: patch.footprint,
            })?;
        if end_slot > 512 {
            return Err(DmxError::FixtureRangeOverflow {
                fixture_id: patch.fixture_id,
                start_channel: patch.start_channel.slot(),
                footprint: patch.footprint,
            });
        }
        for slot in patch.start_channel.slot()..=end_slot {
            if let Some(existing) = self.owner_by_slot.get(&slot) {
                return Err(DmxError::FixtureOverlap {
                    existing_id: existing.clone(),
                    new_id: patch.fixture_id,
                    channel: slot,
                });
            }
        }
        for &dim_ch in &patch.dimmer_channels {
            if dim_ch < patch.start_channel.slot() || dim_ch > end_slot {
                return Err(DmxError::ChannelOutOfRange(dim_ch));
            }
        }
        for slot in patch.start_channel.slot()..=end_slot {
            self.owner_by_slot.insert(slot, patch.fixture_id.clone());
        }
        self.fixtures.insert(patch.fixture_id.clone(), patch);
        Ok(())
    }

    pub fn owner_of(&self, slot: u16) -> Option<&str> {
        self.owner_by_slot.get(&slot).map(String::as_str)
    }

    pub fn fixture_count(&self) -> usize {
        self.fixtures.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtDmxPacket {
    pub sequence: u8,
    pub physical: u8,
    pub address: DmxUniverseAddress,
    pub data: Vec<u8>,
}

impl ArtDmxPacket {
    fn artnet_signature() -> &'static [u8; 8] {
        b"Art-Net\0"
    }

    fn op_dmx() -> u16 {
        0x5000
    }

    fn protocol_version() -> u16 {
        14
    }

    pub fn from_frame(
        address: DmxUniverseAddress,
        sequence: u8,
        physical: u8,
        frame: &DmxFrame,
        length: usize,
    ) -> Result<Self, DmxError> {
        if !(2..=512).contains(&length) {
            return Err(DmxError::InvalidFrameLength(length));
        }
        let mut data = frame.as_slice()[..length].to_vec();
        if length % 2 == 1 && data.len() < 512 {
            data.push(0);
        }
        Ok(Self {
            sequence,
            physical,
            address,
            data,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, DmxError> {
        let raw_len = self.data.len();
        if !(2..=512).contains(&raw_len) {
            return Err(DmxError::InvalidFrameLength(raw_len));
        }
        let padded_len = if raw_len % 2 == 1 {
            raw_len + 1
        } else {
            raw_len
        };
        if padded_len > 512 {
            return Err(DmxError::InvalidFrameLength(padded_len));
        }
        let mut bytes = Vec::with_capacity(18 + padded_len);
        bytes.extend_from_slice(Self::artnet_signature());
        bytes.extend_from_slice(&Self::op_dmx().to_le_bytes());
        bytes.extend_from_slice(&Self::protocol_version().to_be_bytes());
        bytes.push(self.sequence);
        bytes.push(self.physical);
        bytes.push(self.address.sub_uni_byte());
        bytes.push(self.address.net());
        bytes.extend_from_slice(&(padded_len as u16).to_be_bytes());
        bytes.extend_from_slice(&self.data);
        if raw_len % 2 == 1 {
            bytes.push(0);
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DmxError> {
        if bytes.len() < 18 {
            return Err(DmxError::PacketTooShort {
                expected: 18,
                actual: bytes.len(),
            });
        }
        if &bytes[0..8] != Self::artnet_signature() {
            return Err(DmxError::InvalidArtNetHeader);
        }
        let op_code = u16::from_le_bytes([bytes[8], bytes[9]]);
        if op_code != Self::op_dmx() {
            return Err(DmxError::UnsupportedOpCode(op_code));
        }
        let prot_ver = u16::from_be_bytes([bytes[10], bytes[11]]);
        if prot_ver < Self::protocol_version() {
            return Err(DmxError::UnsupportedProtocolVersion(prot_ver));
        }
        let sequence = bytes[12];
        let physical = bytes[13];
        let sub_uni = bytes[14];
        let net = bytes[15];
        let address = DmxUniverseAddress::new(net, (sub_uni >> 4) & 0x0F, sub_uni & 0x0F)?;
        let declared = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
        if !(2..=512).contains(&declared) {
            return Err(DmxError::InvalidFrameLength(declared));
        }
        let payload = &bytes[18..];
        if payload.len() < declared {
            return Err(DmxError::PacketLengthMismatch {
                declared,
                actual: payload.len(),
            });
        }
        Ok(Self {
            sequence,
            physical,
            address,
            data: payload[..declared].to_vec(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMode {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxLayer {
    pub source_id: String,
    pub priority: u8,
    pub timestamp_us: u64,
    pub values: BTreeMap<u16, u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelArbitration {
    pub channel: u16,
    pub mode: MergeMode,
    pub value: u8,
    pub winning_source: String,
}

#[derive(Debug, Clone)]
pub struct MergeArbiter {
    default_mode: MergeMode,
    channel_modes: BTreeMap<u16, MergeMode>,
}

impl MergeArbiter {
    pub fn new(default_mode: MergeMode) -> Self {
        Self {
            default_mode,
            channel_modes: BTreeMap::new(),
        }
    }

    pub fn set_channel_mode(&mut self, slot: u16, mode: MergeMode) -> Result<(), DmxError> {
        let _ = DmxChannel::new(slot)?;
        self.channel_modes.insert(slot, mode);
        Ok(())
    }

    pub fn mode_for(&self, slot: u16) -> MergeMode {
        self.channel_modes
            .get(&slot)
            .copied()
            .unwrap_or(self.default_mode)
    }

    pub fn merge_layers(
        &self,
        layers: &[DmxLayer],
    ) -> Result<(DmxFrame, BTreeMap<u16, ChannelArbitration>), DmxError> {
        let mut frame = DmxFrame::new();
        let mut traces: BTreeMap<u16, ChannelArbitration> = BTreeMap::new();
        let mut latest_key: BTreeMap<u16, (u8, u64, &str)> = BTreeMap::new();

        for layer in layers {
            for (&slot, &value) in &layer.values {
                let ch = DmxChannel::new(slot)?;
                let mode = self.mode_for(slot);
                match mode {
                    MergeMode::Htp => {
                        let current = frame.get_channel(ch);
                        let should_replace = match traces.get(&slot) {
                            None => true,
                            Some(existing) => {
                                let (prev_prio, prev_ts) = match latest_key.get(&slot) {
                                    Some(k) => (k.0, k.1),
                                    None => (0, 0),
                                };
                                value > current
                                    || (value == current
                                        && (
                                            layer.priority,
                                            layer.timestamp_us,
                                            layer.source_id.as_str(),
                                        ) > (
                                            prev_prio,
                                            prev_ts,
                                            existing.winning_source.as_str(),
                                        ))
                            }
                        };
                        if should_replace {
                            frame.set_channel(ch, value);
                            latest_key.insert(
                                slot,
                                (layer.priority, layer.timestamp_us, layer.source_id.as_str()),
                            );
                            traces.insert(
                                slot,
                                ChannelArbitration {
                                    channel: slot,
                                    mode,
                                    value,
                                    winning_source: layer.source_id.clone(),
                                },
                            );
                        }
                    }
                    MergeMode::Ltp => {
                        let candidate =
                            (layer.priority, layer.timestamp_us, layer.source_id.as_str());
                        let should_replace = match latest_key.get(&slot) {
                            None => true,
                            Some(&prev) => candidate >= prev,
                        };
                        if should_replace {
                            frame.set_channel(ch, value);
                            latest_key.insert(slot, candidate);
                            traces.insert(
                                slot,
                                ChannelArbitration {
                                    channel: slot,
                                    mode,
                                    value,
                                    winning_source: layer.source_id.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }

        Ok((frame, traces))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrandMaster {
    intensity: f64,
}

impl GrandMaster {
    pub fn new(intensity: f64) -> Result<Self, DmxError> {
        if !intensity.is_finite() || !(0.0..=1.0).contains(&intensity) {
            return Err(DmxError::InvalidIntensity(intensity));
        }
        Ok(Self { intensity })
    }

    pub fn full() -> Self {
        Self { intensity: 1.0 }
    }

    pub fn intensity(self) -> f64 {
        self.intensity
    }

    pub fn apply_to_frame(self, frame: &mut DmxFrame, dimmer_channels: &BTreeSet<u16>) {
        if dimmer_channels.is_empty() {
            for slot in 1..=512u16 {
                if let Ok(ch) = DmxChannel::new(slot) {
                    let scaled = ((frame.get_channel(ch) as f64) * self.intensity)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    frame.set_channel(ch, scaled);
                }
            }
        } else {
            for &slot in dimmer_channels {
                if let Ok(ch) = DmxChannel::new(slot) {
                    let scaled = ((frame.get_channel(ch) as f64) * self.intensity)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    frame.set_channel(ch, scaled);
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlackoutState {
    Normal,
    EmergencyActive,
    FadingOut {
        start_beat: f64,
        duration_beats: f64,
    },
}

#[derive(Debug, Clone)]
pub struct BlackoutController {
    state: BlackoutState,
    protected_channels: BTreeSet<u16>,
    last_safe_frame: Option<DmxFrame>,
}

impl Default for BlackoutController {
    fn default() -> Self {
        Self::new()
    }
}

impl BlackoutController {
    pub fn new() -> Self {
        Self {
            state: BlackoutState::Normal,
            protected_channels: BTreeSet::new(),
            last_safe_frame: None,
        }
    }

    pub fn protect_channel(&mut self, slot: u16) -> Result<(), DmxError> {
        let _ = DmxChannel::new(slot)?;
        self.protected_channels.insert(slot);
        Ok(())
    }

    pub fn state(&self) -> &BlackoutState {
        &self.state
    }

    pub fn trigger_emergency(&mut self, snapshot: &DmxFrame) {
        self.last_safe_frame = Some(snapshot.clone());
        self.state = BlackoutState::EmergencyActive;
    }

    pub fn trigger_fade_out(
        &mut self,
        start_beat: f64,
        duration_beats: f64,
        snapshot: &DmxFrame,
    ) -> Result<(), DmxError> {
        if !start_beat.is_finite() || start_beat < 0.0 {
            return Err(DmxError::InvalidBeat(start_beat));
        }
        if !duration_beats.is_finite() || duration_beats <= 0.0 {
            return Err(DmxError::InvalidFadeDuration("黑场淡变".to_string()));
        }
        self.last_safe_frame = Some(snapshot.clone());
        self.state = BlackoutState::FadingOut {
            start_beat,
            duration_beats,
        };
        Ok(())
    }

    pub fn release(&mut self) -> Option<DmxFrame> {
        self.state = BlackoutState::Normal;
        self.last_safe_frame.take()
    }

    pub fn apply(&self, frame: &mut DmxFrame, beat: f64) {
        let factor = match self.state {
            BlackoutState::Normal => 1.0,
            BlackoutState::EmergencyActive => 0.0,
            BlackoutState::FadingOut {
                start_beat,
                duration_beats,
            } => {
                if beat <= start_beat {
                    1.0
                } else {
                    let progress = ((beat - start_beat) / duration_beats).clamp(0.0, 1.0);
                    1.0 - progress
                }
            }
        };
        if (factor - 1.0).abs() < f64::EPSILON {
            return;
        }
        for slot in 1..=512u16 {
            if self.protected_channels.contains(&slot) {
                continue;
            }
            if let Ok(ch) = DmxChannel::new(slot) {
                let scaled = ((frame.get_channel(ch) as f64) * factor)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                frame.set_channel(ch, scaled);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutSmoothstep,
    SCurveLog,
    Snap,
}

impl FadeCurve {
    pub fn evaluate(self, raw_t: f64) -> f64 {
        let t = raw_t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseInQuad => t * t,
            Self::EaseOutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Self::EaseInOutSmoothstep => t * t * (3.0 - 2.0 * t),
            Self::SCurveLog => {
                let k = 10.0;
                let s = |x: f64| 1.0 / (1.0 + (-k * (x - 0.5)).exp());
                let lo = s(0.0);
                let hi = s(1.0);
                ((s(t) - lo) / (hi - lo)).clamp(0.0, 1.0)
            }
            Self::Snap => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

pub fn beats_to_seconds(beats: f64, bpm: f64) -> Result<f64, DmxError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(DmxError::InvalidBpm(bpm));
    }
    if !beats.is_finite() || beats < 0.0 {
        return Err(DmxError::InvalidBeat(beats));
    }
    Ok(beats * (60.0 / bpm))
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuePoint {
    pub cue_id: String,
    pub name: String,
    pub universe: DmxUniverseAddress,
    pub trigger_beat: f64,
    pub fade_in_beats: f64,
    pub hold_beats: f64,
    pub priority: u8,
    pub curve: FadeCurve,
    pub targets: BTreeMap<u16, u8>,
}

impl CuePoint {
    pub fn validate(&self) -> Result<(), DmxError> {
        if self.name.trim().is_empty() {
            return Err(DmxError::EmptyCueName(self.cue_id.clone()));
        }
        if !self.trigger_beat.is_finite() || self.trigger_beat < 0.0 {
            return Err(DmxError::InvalidBeat(self.trigger_beat));
        }
        if !self.fade_in_beats.is_finite() || self.fade_in_beats < 0.0 {
            return Err(DmxError::InvalidFadeDuration(self.cue_id.clone()));
        }
        if !self.hold_beats.is_finite() || self.hold_beats < 0.0 {
            return Err(DmxError::InvalidFadeDuration(self.cue_id.clone()));
        }
        for &slot in self.targets.keys() {
            let _ = DmxChannel::new(slot)?;
        }
        Ok(())
    }

    pub fn progress_at_beat(&self, beat: f64) -> Option<f64> {
        if beat < self.trigger_beat {
            return None;
        }
        if self.fade_in_beats == 0.0 {
            return Some(1.0);
        }
        let elapsed = beat - self.trigger_beat;
        let raw_t = (elapsed / self.fade_in_beats).clamp(0.0, 1.0);
        Some(self.curve.evaluate(raw_t))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineEvaluation {
    pub beat: f64,
    pub time_seconds: f64,
    pub frames: BTreeMap<DmxUniverseAddress, DmxFrame>,
    pub packets: Vec<ArtDmxPacket>,
    pub active_cues: BTreeSet<String>,
    pub traces: BTreeMap<DmxUniverseAddress, BTreeMap<u16, ChannelArbitration>>,
}

#[derive(Debug, Clone, Default)]
pub struct CueListTimeline {
    cues: BTreeMap<String, CuePoint>,
}

impl CueListTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_cue(&mut self, cue: CuePoint) -> Result<(), DmxError> {
        cue.validate()?;
        if self.cues.contains_key(&cue.cue_id) {
            return Err(DmxError::DuplicateCueId(cue.cue_id));
        }
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn cue_count(&self) -> usize {
        self.cues.len()
    }

    pub fn sorted_cues(&self) -> Vec<&CuePoint> {
        let mut list: Vec<&CuePoint> = self.cues.values().collect();
        list.sort_by(|a, b| {
            a.trigger_beat
                .total_cmp(&b.trigger_beat)
                .then_with(|| a.cue_id.cmp(&b.cue_id))
        });
        list
    }

    pub fn evaluate_at_beat(
        &self,
        beat: f64,
        bpm: f64,
        sequence: u8,
        arbiter: &MergeArbiter,
        grand_master: GrandMaster,
        dimmer_channels: &BTreeSet<u16>,
        blackout: &BlackoutController,
    ) -> Result<TimelineEvaluation, DmxError> {
        let time_seconds = beats_to_seconds(beat, bpm)?;
        let mut layers_by_universe: BTreeMap<DmxUniverseAddress, Vec<DmxLayer>> = BTreeMap::new();
        let mut active_cues = BTreeSet::new();

        for cue in self.sorted_cues() {
            if let Some(progress) = cue.progress_at_beat(beat) {
                active_cues.insert(cue.cue_id.clone());
                let mut scaled = BTreeMap::new();
                for (&slot, &target) in &cue.targets {
                    let v = ((target as f64) * progress).round().clamp(0.0, 255.0) as u8;
                    scaled.insert(slot, v);
                }
                let trigger_us = (beats_to_seconds(cue.trigger_beat, bpm)? * 1_000_000.0) as u64;
                layers_by_universe
                    .entry(cue.universe)
                    .or_default()
                    .push(DmxLayer {
                        source_id: cue.cue_id.clone(),
                        priority: cue.priority,
                        timestamp_us: trigger_us,
                        values: scaled,
                    });
            }
        }

        let mut frames = BTreeMap::new();
        let mut traces = BTreeMap::new();
        let mut packets = Vec::new();

        for (address, layers) in layers_by_universe {
            let (mut frame, universe_trace) = arbiter.merge_layers(&layers)?;
            grand_master.apply_to_frame(&mut frame, dimmer_channels);
            blackout.apply(&mut frame, beat);
            let packet = ArtDmxPacket::from_frame(address, sequence, 0, &frame, 512)?;
            frames.insert(address, frame);
            traces.insert(address, universe_trace);
            packets.push(packet);
        }

        Ok(TimelineEvaluation {
            beat,
            time_seconds,
            frames,
            packets,
            active_cues,
            traces,
        })
    }
}

#[cfg(test)]
mod tests;
