use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxArtnetBridgeError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidNet {
        net: u8,
    },
    InvalidSubNet {
        subnet: u8,
    },
    InvalidUniverse {
        universe: u8,
    },
    InvalidPortAddress {
        port_address: u16,
    },
    InvalidDmxChannel {
        channel: u16,
    },
    InvalidFootprint {
        footprint: u16,
    },
    FixtureOutOfBounds {
        fixture_id: String,
        start_channel: u16,
        footprint: u16,
    },
    ChannelOverlap {
        port_address: u16,
        channel: u16,
        existing_fixture_id: String,
        incoming_fixture_id: String,
    },
    DuplicateFixture {
        fixture_id: String,
    },
    UnknownFixture {
        fixture_id: String,
    },
    DuplicateAttributeOffset {
        fixture_id: String,
        offset: u16,
    },
    AttributeOffsetOutOfBounds {
        fixture_id: String,
        offset: u16,
        footprint: u16,
    },
    MissingFixtureAttribute {
        fixture_id: String,
        role: FixtureChannelRole,
    },
    DuplicateCue {
        cue_id: String,
    },
    UnknownCue {
        cue_id: String,
    },
    DuplicateTrigger {
        trigger_id: String,
    },
    UnknownTrigger {
        trigger_id: String,
    },
    InvalidArtNetLength {
        length: usize,
    },
    InvalidArtNetHeader,
    InvalidArtNetOpCode {
        opcode: u16,
    },
    UnsupportedArtNetVersion {
        version: u16,
    },
    PacketLengthMismatch {
        declared: usize,
        actual: usize,
    },
    TimingOverflow {
        context: &'static str,
    },
}

impl fmt::Display for DmxArtnetBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段不能为空：{field}")
            }
            Self::InvalidNet { net } => {
                write!(f, "Art-Net Net 超出范围：{net}，允许范围为 0..=127")
            }
            Self::InvalidSubNet { subnet } => {
                write!(f, "Art-Net Sub-Net 超出范围：{subnet}，允许范围为 0..=15")
            }
            Self::InvalidUniverse { universe } => {
                write!(
                    f,
                    "Art-Net Universe 超出范围：{universe}，允许范围为 0..=15"
                )
            }
            Self::InvalidPortAddress { port_address } => {
                write!(f, "Art-Net Port-Address 超出 15 位范围：{port_address}")
            }
            Self::InvalidDmxChannel { channel } => {
                write!(f, "DMX 通道无效：{channel}，允许范围为 1..=512")
            }
            Self::InvalidFootprint { footprint } => {
                write!(f, "灯具通道占用数无效：{footprint}，允许范围为 1..=512")
            }
            Self::FixtureOutOfBounds {
                fixture_id,
                start_channel,
                footprint,
            } => {
                write!(
                    f,
                    "灯具 {fixture_id} 超出 DMX 宇宙边界：起始通道 {start_channel}，占用 {footprint}"
                )
            }
            Self::ChannelOverlap {
                port_address,
                channel,
                existing_fixture_id,
                incoming_fixture_id,
            } => {
                write!(
                    f,
                    "宇宙 {port_address} 通道 {channel} 冲突：灯具 {incoming_fixture_id} 与 {existing_fixture_id} 重叠"
                )
            }
            Self::DuplicateFixture { fixture_id } => {
                write!(f, "灯具 ID 重复：{fixture_id}")
            }
            Self::UnknownFixture { fixture_id } => {
                write!(f, "未找到灯具 ID：{fixture_id}")
            }
            Self::DuplicateAttributeOffset { fixture_id, offset } => {
                write!(f, "灯具 {fixture_id} 属性偏移重复：{offset}")
            }
            Self::AttributeOffsetOutOfBounds {
                fixture_id,
                offset,
                footprint,
            } => {
                write!(
                    f,
                    "灯具 {fixture_id} 属性偏移 {offset} 越界，总占用为 {footprint}"
                )
            }
            Self::MissingFixtureAttribute { fixture_id, role } => {
                write!(f, "灯具 {fixture_id} 缺少属性映射：{role:?}")
            }
            Self::DuplicateCue { cue_id } => {
                write!(f, "Cue ID 重复：{cue_id}")
            }
            Self::UnknownCue { cue_id } => {
                write!(f, "未找到 Cue ID：{cue_id}")
            }
            Self::DuplicateTrigger { trigger_id } => {
                write!(f, "时间轴触发器 ID 重复：{trigger_id}")
            }
            Self::UnknownTrigger { trigger_id } => {
                write!(f, "未找到时间轴触发器 ID：{trigger_id}")
            }
            Self::InvalidArtNetLength { length } => {
                write!(
                    f,
                    "ArtDmx 数据长度无效：{length}，必须为 2..=512 之间的偶数"
                )
            }
            Self::InvalidArtNetHeader => {
                write!(f, "ArtDmx 报文头标识无效，必须为 Art-Net")
            }
            Self::InvalidArtNetOpCode { opcode } => {
                write!(f, "ArtDmx OpCode 无效：0x{opcode:04x}，预期为 0x5000")
            }
            Self::UnsupportedArtNetVersion { version } => {
                write!(f, "Art-Net 协议版本过低：{version}，最低支持版本 14")
            }
            Self::PacketLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "ArtDmx 报文长度不匹配：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::TimingOverflow { context } => {
                write!(f, "时间轴计算溢出：{context}")
            }
        }
    }
}

impl Error for DmxArtnetBridgeError {}

fn validate_non_empty(value: &str, field: &'static str) -> Result<(), DmxArtnetBridgeError> {
    if value.trim().is_empty() {
        return Err(DmxArtnetBridgeError::EmptyIdentifier { field });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtNetUniverseAddress {
    net: u8,
    subnet: u8,
    universe: u8,
}

impl ArtNetUniverseAddress {
    pub fn new(net: u8, subnet: u8, universe: u8) -> Result<Self, DmxArtnetBridgeError> {
        if net > 127 {
            return Err(DmxArtnetBridgeError::InvalidNet { net });
        }
        if subnet > 15 {
            return Err(DmxArtnetBridgeError::InvalidSubNet { subnet });
        }
        if universe > 15 {
            return Err(DmxArtnetBridgeError::InvalidUniverse { universe });
        }
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn from_port_address(port_address: u16) -> Result<Self, DmxArtnetBridgeError> {
        if port_address > 0x7fff {
            return Err(DmxArtnetBridgeError::InvalidPortAddress { port_address });
        }
        let net = ((port_address >> 8) & 0x7f) as u8;
        let subnet = ((port_address >> 4) & 0x0f) as u8;
        let universe = (port_address & 0x0f) as u8;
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

    pub fn sub_uni(self) -> u8 {
        (self.subnet << 4) | self.universe
    }

    pub fn to_port_address(self) -> u16 {
        ((self.net as u16) << 8) | ((self.subnet as u16) << 4) | (self.universe as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmxChannel(u16);

impl DmxChannel {
    pub fn new(channel: u16) -> Result<Self, DmxArtnetBridgeError> {
        if !(1..=512).contains(&channel) {
            return Err(DmxArtnetBridgeError::InvalidDmxChannel { channel });
        }
        Ok(Self(channel))
    }

    pub fn get(self) -> u16 {
        self.0
    }

    pub fn zero_based_index(self) -> usize {
        (self.0 - 1) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DmxMergeMode {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FixtureChannelRole {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Amber,
    Pan,
    Tilt,
    Strobe,
    Gobo,
    ColorWheel,
    Zoom,
    Focus,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureAttributePatch {
    pub role: FixtureChannelRole,
    pub offset: u16,
    pub default_value: u8,
    pub inverted: bool,
    pub merge_mode: DmxMergeMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingFixturePatch {
    pub fixture_id: String,
    pub label: String,
    pub universe: ArtNetUniverseAddress,
    pub start_channel: DmxChannel,
    pub footprint: u16,
    pub attributes: BTreeMap<FixtureChannelRole, FixtureAttributePatch>,
}

impl LightingFixturePatch {
    pub fn new(
        fixture_id: impl Into<String>,
        label: impl Into<String>,
        universe: ArtNetUniverseAddress,
        start_channel: DmxChannel,
        footprint: u16,
    ) -> Result<Self, DmxArtnetBridgeError> {
        let fixture_id = fixture_id.into();
        let label = label.into();
        validate_non_empty(&fixture_id, "fixture_id")?;
        validate_non_empty(&label, "label")?;
        if !(1..=512).contains(&footprint) {
            return Err(DmxArtnetBridgeError::InvalidFootprint { footprint });
        }
        let end_channel = start_channel
            .get()
            .checked_add(footprint)
            .and_then(|v| v.checked_sub(1));
        if end_channel.is_none_or(|end| end > 512) {
            return Err(DmxArtnetBridgeError::FixtureOutOfBounds {
                fixture_id,
                start_channel: start_channel.get(),
                footprint,
            });
        }
        Ok(Self {
            fixture_id,
            label,
            universe,
            start_channel,
            footprint,
            attributes: BTreeMap::new(),
        })
    }

    pub fn with_attribute(
        mut self,
        attribute: FixtureAttributePatch,
    ) -> Result<Self, DmxArtnetBridgeError> {
        if attribute.offset >= self.footprint {
            return Err(DmxArtnetBridgeError::AttributeOffsetOutOfBounds {
                fixture_id: self.fixture_id,
                offset: attribute.offset,
                footprint: self.footprint,
            });
        }
        if self
            .attributes
            .values()
            .any(|existing| existing.offset == attribute.offset)
        {
            return Err(DmxArtnetBridgeError::DuplicateAttributeOffset {
                fixture_id: self.fixture_id,
                offset: attribute.offset,
            });
        }
        self.attributes.insert(attribute.role.clone(), attribute);
        Ok(self)
    }

    pub fn end_channel(&self) -> u16 {
        self.start_channel.get() + self.footprint - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurveKind {
    Linear,
    EaseInQuad,
    EaseOutQuad,
    SmoothStep,
    Snap,
}

impl FadeCurveKind {
    pub fn evaluate_ppm(self, progress_ppm: u32) -> u32 {
        let scale: u64 = 1_000_000;
        let t = (progress_ppm as u64).min(scale);
        match self {
            Self::Linear => t as u32,
            Self::EaseInQuad => ((t * t) / scale) as u32,
            Self::EaseOutQuad => {
                let inv = scale - t;
                (scale - (inv * inv) / scale) as u32
            }
            Self::SmoothStep => {
                let t2 = (t * t) / scale;
                let term = 3 * scale - 2 * t;
                ((t2 * term) / scale) as u32
            }
            Self::Snap => {
                if t >= scale {
                    scale as u32
                } else {
                    0
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTargetValue {
    pub fixture_id: String,
    pub role: FixtureChannelRole,
    pub value: u8,
    pub override_merge: Option<DmxMergeMode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub cue_id: String,
    pub name: String,
    pub priority: u16,
    pub fade_in_ms: u32,
    pub hold_ms: u32,
    pub fade_out_ms: u32,
    pub curve: FadeCurveKind,
    pub targets: Vec<CueTargetValue>,
}

impl LightingCue {
    pub fn total_duration_ms(&self) -> Result<u64, DmxArtnetBridgeError> {
        (self.fade_in_ms as u64)
            .checked_add(self.hold_ms as u64)
            .and_then(|v| v.checked_add(self.fade_out_ms as u64))
            .ok_or(DmxArtnetBridgeError::TimingOverflow {
                context: "Cue 总时长",
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineCueTrigger {
    pub trigger_id: String,
    pub cue_id: String,
    pub position_samples: u64,
    pub enabled: bool,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerExecutionState {
    Pending,
    FadingIn,
    Holding,
    FadingOut,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtDmxPacket {
    pub sequence: u8,
    pub physical: u8,
    pub universe: ArtNetUniverseAddress,
    pub slots: Vec<u8>,
}

impl ArtDmxPacket {
    pub fn encode(&self) -> Result<Vec<u8>, DmxArtnetBridgeError> {
        let len = self.slots.len();
        if !(2..=512).contains(&len) || len % 2 != 0 {
            return Err(DmxArtnetBridgeError::InvalidArtNetLength { length: len });
        }
        let mut buf = Vec::with_capacity(18 + len);
        buf.extend_from_slice(b"Art-Net\0");
        buf.extend_from_slice(&[0x00, 0x50]);
        buf.extend_from_slice(&[0x00, 0x0e]);
        buf.push(self.sequence);
        buf.push(self.physical);
        buf.push(self.universe.sub_uni());
        buf.push(self.universe.net());
        buf.push(((len >> 8) & 0xff) as u8);
        buf.push((len & 0xff) as u8);
        buf.extend_from_slice(&self.slots);
        Ok(buf)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DmxArtnetBridgeError> {
        if bytes.len() < 18 || &bytes[0..8] != b"Art-Net\0" {
            return Err(DmxArtnetBridgeError::InvalidArtNetHeader);
        }
        let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
        if opcode != 0x5000 {
            return Err(DmxArtnetBridgeError::InvalidArtNetOpCode { opcode });
        }
        let version = u16::from_be_bytes([bytes[10], bytes[11]]);
        if version < 14 {
            return Err(DmxArtnetBridgeError::UnsupportedArtNetVersion { version });
        }
        let sequence = bytes[12];
        let physical = bytes[13];
        let sub_uni = bytes[14];
        let net = bytes[15];
        let universe = ArtNetUniverseAddress::new(net, (sub_uni >> 4) & 0x0f, sub_uni & 0x0f)?;
        let declared = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
        if !(2..=512).contains(&declared) || declared % 2 != 0 {
            return Err(DmxArtnetBridgeError::InvalidArtNetLength { length: declared });
        }
        let actual = bytes.len() - 18;
        if actual != declared {
            return Err(DmxArtnetBridgeError::PacketLengthMismatch { declared, actual });
        }
        Ok(Self {
            sequence,
            physical,
            universe,
            slots: bytes[18..].to_vec(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineFrameReport {
    pub position_samples: u64,
    pub active_triggers: BTreeMap<String, TriggerExecutionState>,
    pub dirty_universes: BTreeSet<u16>,
    pub applied_updates: usize,
}

#[derive(Debug, Clone, Copy)]
struct PendingWrite {
    value: u8,
    priority: u16,
    position_samples: u64,
}

pub struct DmxArtnetCueTimelineBridge {
    sample_rate_hz: u32,
    master_dimmer: u8,
    fixtures: BTreeMap<String, LightingFixturePatch>,
    channel_owners: BTreeMap<u16, BTreeMap<u16, String>>,
    cues: BTreeMap<String, LightingCue>,
    triggers: BTreeMap<String, TimelineCueTrigger>,
    universe_buffers: BTreeMap<u16, [u8; 512]>,
    universe_tx_seq: BTreeMap<u16, u8>,
    last_states: BTreeMap<String, TriggerExecutionState>,
}

impl DmxArtnetCueTimelineBridge {
    pub fn new(sample_rate_hz: u32) -> Result<Self, DmxArtnetBridgeError> {
        if sample_rate_hz == 0 {
            return Err(DmxArtnetBridgeError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            master_dimmer: 255,
            fixtures: BTreeMap::new(),
            channel_owners: BTreeMap::new(),
            cues: BTreeMap::new(),
            triggers: BTreeMap::new(),
            universe_buffers: BTreeMap::new(),
            universe_tx_seq: BTreeMap::new(),
            last_states: BTreeMap::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn master_dimmer(&self) -> u8 {
        self.master_dimmer
    }

    pub fn set_master_dimmer(&mut self, value: u8) {
        self.master_dimmer = value;
    }

    pub fn register_fixture(
        &mut self,
        patch: LightingFixturePatch,
    ) -> Result<(), DmxArtnetBridgeError> {
        validate_non_empty(&patch.fixture_id, "fixture_id")?;
        validate_non_empty(&patch.label, "label")?;
        if self.fixtures.contains_key(&patch.fixture_id) {
            return Err(DmxArtnetBridgeError::DuplicateFixture {
                fixture_id: patch.fixture_id,
            });
        }
        let port = patch.universe.to_port_address();
        let start = patch.start_channel.get();
        let end = patch.end_channel();
        if let Some(owners) = self.channel_owners.get(&port) {
            for ch in start..=end {
                if let Some(existing) = owners.get(&ch) {
                    return Err(DmxArtnetBridgeError::ChannelOverlap {
                        port_address: port,
                        channel: ch,
                        existing_fixture_id: existing.clone(),
                        incoming_fixture_id: patch.fixture_id,
                    });
                }
            }
        }
        let owners = self.channel_owners.entry(port).or_default();
        for ch in start..=end {
            owners.insert(ch, patch.fixture_id.clone());
        }
        let buffer = self.universe_buffers.entry(port).or_insert([0u8; 512]);
        for attr in patch.attributes.values() {
            let ch_index = (start + attr.offset - 1) as usize;
            let raw = apply_inversion(attr.default_value, attr.inverted);
            buffer[ch_index] = raw;
        }
        self.universe_tx_seq.entry(port).or_insert(0);
        self.fixtures.insert(patch.fixture_id.clone(), patch);
        Ok(())
    }

    pub fn register_cue(&mut self, cue: LightingCue) -> Result<(), DmxArtnetBridgeError> {
        validate_non_empty(&cue.cue_id, "cue_id")?;
        validate_non_empty(&cue.name, "cue.name")?;
        if self.cues.contains_key(&cue.cue_id) {
            return Err(DmxArtnetBridgeError::DuplicateCue { cue_id: cue.cue_id });
        }
        let _ = cue.total_duration_ms()?;
        for target in &cue.targets {
            let fixture = self.fixtures.get(&target.fixture_id).ok_or_else(|| {
                DmxArtnetBridgeError::UnknownFixture {
                    fixture_id: target.fixture_id.clone(),
                }
            })?;
            if !fixture.attributes.contains_key(&target.role) {
                return Err(DmxArtnetBridgeError::MissingFixtureAttribute {
                    fixture_id: target.fixture_id.clone(),
                    role: target.role.clone(),
                });
            }
        }
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn schedule_trigger(
        &mut self,
        trigger: TimelineCueTrigger,
    ) -> Result<(), DmxArtnetBridgeError> {
        validate_non_empty(&trigger.trigger_id, "trigger_id")?;
        validate_non_empty(&trigger.label, "trigger.label")?;
        if self.triggers.contains_key(&trigger.trigger_id) {
            return Err(DmxArtnetBridgeError::DuplicateTrigger {
                trigger_id: trigger.trigger_id,
            });
        }
        if !self.cues.contains_key(&trigger.cue_id) {
            return Err(DmxArtnetBridgeError::UnknownCue {
                cue_id: trigger.cue_id,
            });
        }
        self.triggers.insert(trigger.trigger_id.clone(), trigger);
        Ok(())
    }

    pub fn remove_trigger(
        &mut self,
        trigger_id: &str,
    ) -> Result<TimelineCueTrigger, DmxArtnetBridgeError> {
        self.last_states.remove(trigger_id);
        self.triggers
            .remove(trigger_id)
            .ok_or_else(|| DmxArtnetBridgeError::UnknownTrigger {
                trigger_id: trigger_id.to_string(),
            })
    }

    pub fn set_trigger_enabled(
        &mut self,
        trigger_id: &str,
        enabled: bool,
    ) -> Result<(), DmxArtnetBridgeError> {
        let trigger = self.triggers.get_mut(trigger_id).ok_or_else(|| {
            DmxArtnetBridgeError::UnknownTrigger {
                trigger_id: trigger_id.to_string(),
            }
        })?;
        trigger.enabled = enabled;
        Ok(())
    }

    pub fn occupied_channels(&self, address: ArtNetUniverseAddress) -> BTreeSet<u16> {
        self.channel_owners
            .get(&address.to_port_address())
            .map(|owners| owners.keys().copied().collect())
            .unwrap_or_default()
    }

    pub fn universe_snapshot(&self, address: ArtNetUniverseAddress) -> Option<&[u8; 512]> {
        self.universe_buffers.get(&address.to_port_address())
    }

    pub fn last_trigger_states(&self) -> &BTreeMap<String, TriggerExecutionState> {
        &self.last_states
    }

    pub fn evaluate_at_sample(
        &mut self,
        position_samples: u64,
    ) -> Result<TimelineFrameReport, DmxArtnetBridgeError> {
        let mut next_buffers: BTreeMap<u16, [u8; 512]> = BTreeMap::new();
        for (&port, existing) in &self.universe_buffers {
            next_buffers.insert(port, [0u8; 512]);
            let _ = existing;
        }
        for fixture in self.fixtures.values() {
            let port = fixture.universe.to_port_address();
            let buf = next_buffers.entry(port).or_insert([0u8; 512]);
            let start = fixture.start_channel.get();
            for attr in fixture.attributes.values() {
                let idx = (start + attr.offset - 1) as usize;
                let base = scale_role_value(&attr.role, attr.default_value, self.master_dimmer);
                buf[idx] = apply_inversion(base, attr.inverted);
            }
        }

        let mut merged_htp: BTreeMap<(u16, usize), u8> = BTreeMap::new();
        let mut merged_ltp: BTreeMap<(u16, usize), PendingWrite> = BTreeMap::new();
        let mut active_triggers: BTreeMap<String, TriggerExecutionState> = BTreeMap::new();
        let mut applied_updates = 0usize;

        for trigger in self.triggers.values() {
            if !trigger.enabled {
                active_triggers
                    .insert(trigger.trigger_id.clone(), TriggerExecutionState::Cancelled);
                continue;
            }
            let cue =
                self.cues
                    .get(&trigger.cue_id)
                    .ok_or_else(|| DmxArtnetBridgeError::UnknownCue {
                        cue_id: trigger.cue_id.clone(),
                    })?;
            if position_samples < trigger.position_samples {
                active_triggers.insert(trigger.trigger_id.clone(), TriggerExecutionState::Pending);
                continue;
            }
            let delta_samples = position_samples - trigger.position_samples;
            let elapsed_ms = delta_samples
                .checked_mul(1000)
                .map(|v| v / self.sample_rate_hz as u64)
                .ok_or(DmxArtnetBridgeError::TimingOverflow {
                    context: "样本转毫秒计算",
                })?;
            let fade_in = cue.fade_in_ms as u64;
            let hold_end = fade_in.checked_add(cue.hold_ms as u64).ok_or(
                DmxArtnetBridgeError::TimingOverflow {
                    context: "保持阶段边界",
                },
            )?;
            let total_end = hold_end.checked_add(cue.fade_out_ms as u64).ok_or(
                DmxArtnetBridgeError::TimingOverflow {
                    context: "淡出阶段边界",
                },
            )?;

            let (state, factor_ppm): (TriggerExecutionState, u32) = if elapsed_ms < fade_in {
                let raw = ((elapsed_ms * 1_000_000) / fade_in) as u32;
                (TriggerExecutionState::FadingIn, cue.curve.evaluate_ppm(raw))
            } else if elapsed_ms <= hold_end
                && (cue.hold_ms > 0 || elapsed_ms == hold_end && cue.fade_out_ms == 0)
            {
                (TriggerExecutionState::Holding, 1_000_000)
            } else if elapsed_ms < total_end {
                let out_elapsed = elapsed_ms - hold_end;
                let out_dur = cue.fade_out_ms as u64;
                let raw = 1_000_000u32.saturating_sub(((out_elapsed * 1_000_000) / out_dur) as u32);
                (
                    TriggerExecutionState::FadingOut,
                    cue.curve.evaluate_ppm(raw),
                )
            } else {
                (TriggerExecutionState::Completed, 0)
            };

            active_triggers.insert(trigger.trigger_id.clone(), state);
            if matches!(
                state,
                TriggerExecutionState::Completed | TriggerExecutionState::Pending
            ) {
                continue;
            }

            for target in &cue.targets {
                let fixture = self.fixtures.get(&target.fixture_id).ok_or_else(|| {
                    DmxArtnetBridgeError::UnknownFixture {
                        fixture_id: target.fixture_id.clone(),
                    }
                })?;
                let attr = fixture.attributes.get(&target.role).ok_or_else(|| {
                    DmxArtnetBridgeError::MissingFixtureAttribute {
                        fixture_id: target.fixture_id.clone(),
                        role: target.role.clone(),
                    }
                })?;
                let interp = interpolate_u8(attr.default_value, target.value, factor_ppm);
                let scaled = scale_role_value(&attr.role, interp, self.master_dimmer);
                let final_value = apply_inversion(scaled, attr.inverted);
                let port = fixture.universe.to_port_address();
                let ch_idx = (fixture.start_channel.get() + attr.offset - 1) as usize;
                let mode = target.override_merge.unwrap_or(attr.merge_mode);
                match mode {
                    DmxMergeMode::Htp => {
                        let entry = merged_htp.entry((port, ch_idx)).or_insert(0);
                        if final_value > *entry {
                            *entry = final_value;
                        }
                    }
                    DmxMergeMode::Ltp => {
                        let candidate = PendingWrite {
                            value: final_value,
                            priority: cue.priority,
                            position_samples: trigger.position_samples,
                        };
                        match merged_ltp.get(&(port, ch_idx)) {
                            Some(existing)
                                if (existing.priority, existing.position_samples)
                                    > (candidate.priority, candidate.position_samples) => {}
                            _ => {
                                merged_ltp.insert((port, ch_idx), candidate);
                            }
                        }
                    }
                }
                applied_updates += 1;
            }
        }

        for ((port, ch_idx), value) in merged_htp {
            let buf = next_buffers.entry(port).or_insert([0u8; 512]);
            buf[ch_idx] = value;
        }
        for ((port, ch_idx), pending) in merged_ltp {
            let buf = next_buffers.entry(port).or_insert([0u8; 512]);
            buf[ch_idx] = pending.value;
        }

        let mut dirty_universes = BTreeSet::new();
        for (port, next_buf) in next_buffers {
            let changed = self
                .universe_buffers
                .get(&port)
                .is_none_or(|prev| prev != &next_buf);
            if changed {
                dirty_universes.insert(port);
            }
            self.universe_buffers.insert(port, next_buf);
        }

        self.last_states = active_triggers.clone();
        Ok(TimelineFrameReport {
            position_samples,
            active_triggers,
            dirty_universes,
            applied_updates,
        })
    }

    pub fn build_artdmx_packets(&mut self) -> Result<Vec<ArtDmxPacket>, DmxArtnetBridgeError> {
        let mut packets = Vec::with_capacity(self.universe_buffers.len());
        for (&port, buffer) in &self.universe_buffers {
            let universe = ArtNetUniverseAddress::from_port_address(port)?;
            let seq_entry = self.universe_tx_seq.entry(port).or_insert(0);
            *seq_entry = if *seq_entry == 255 { 1 } else { *seq_entry + 1 };
            packets.push(ArtDmxPacket {
                sequence: *seq_entry,
                physical: 0,
                universe,
                slots: buffer.to_vec(),
            });
        }
        Ok(packets)
    }

    pub fn encode_artdmx_frames(&mut self) -> Result<Vec<Vec<u8>>, DmxArtnetBridgeError> {
        let packets = self.build_artdmx_packets()?;
        let mut frames = Vec::with_capacity(packets.len());
        for packet in packets {
            frames.push(packet.encode()?);
        }
        Ok(frames)
    }
}

fn interpolate_u8(from: u8, to: u8, factor_ppm: u32) -> u8 {
    let f = from as i64;
    let t = to as i64;
    let factor = (factor_ppm as i64).clamp(0, 1_000_000);
    let value = f + ((t - f) * factor) / 1_000_000;
    value.clamp(0, 255) as u8
}

fn scale_role_value(role: &FixtureChannelRole, value: u8, master_dimmer: u8) -> u8 {
    if matches!(role, FixtureChannelRole::Dimmer) {
        ((value as u16 * master_dimmer as u16) / 255) as u8
    } else {
        value
    }
}

fn apply_inversion(value: u8, inverted: bool) -> u8 {
    if inverted { 255 - value } else { value }
}

#[cfg(test)]
mod tests;
