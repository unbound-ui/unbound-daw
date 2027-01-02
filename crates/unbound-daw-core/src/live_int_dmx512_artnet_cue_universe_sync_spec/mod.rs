use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_DMX_CHANNELS: usize = 512;
const MAX_ARTNET_NET: u8 = 127;
const MAX_ARTNET_SUBNET: u8 = 15;
const MAX_ARTNET_UNIVERSE: u8 = 15;
const MAX_PORT_ADDRESS: u16 = 32767;
const ARTNET_HEADER: [u8; 8] = [b'A', b'r', b't', b'-', b'N', b'e', b't', 0];
const ARTNET_OPCODE_DMX: u16 = 0x5000;
const ARTNET_PROTOCOL_VERSION: u16 = 14;
const ARTNET_HEADER_LEN: usize = 18;
const MAX_AUDIT_EVENTS: usize = 256;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const SNAPSHOT_MAGIC: &str = "LIVE-INT-DMX512-ARTNET-V1";
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxSyncError {
    EmptyIdentifier { field: String },
    InvalidArtNetNet { value: u8 },
    InvalidArtNetSubnet { value: u8 },
    InvalidArtNetUniverse { value: u8 },
    InvalidPortAddress { value: u16 },
    InvalidDmxChannel { value: u16 },
    InvalidChannelLength { length: u16 },
    ChannelSpanOverflow { start: u16, length: u16 },
    DuplicateUniverse { port_address: u16 },
    UnknownUniverse { port_address: u16 },
    UniverseLimitExceeded { limit: usize },
    DuplicateFixture { fixture_id: String },
    UnknownFixture { fixture_id: String },
    DuplicateChannelOffset { fixture_id: String, offset: u16 },
    EmptyFixtureSpec { fixture_id: String },
    ChannelOverlap { port_address: u16, channel: u16 },
    InvalidChannelOffset { fixture_id: String, offset: u16 },
    DuplicateNode { node_id: String },
    UnknownNode { node_id: String },
    InvalidRefreshRate { hz: u16 },
    InvalidLossPermille { permille: u16 },
    DuplicateCue { cue_id: String },
    DuplicateCueNumber { cue_number: u32 },
    UnknownCue { cue_id: String },
    StackLocked { action: String },
    NonMonotonicClock { previous_us: u64, current_us: u64 },
    InvalidTempoBpm { bpm_x100: u32 },
    InvalidPpq { ppq: u16 },
    InvalidArtDmxHeader,
    InvalidArtDmxOpcode { opcode: u16 },
    UnsupportedProtocolVersion { version: u16 },
    InvalidArtDmxLength { length: u16 },
    ArtDmxPacketTruncated { expected: usize, actual: usize },
    InvalidPacketBufferSize { expected: usize, actual: usize },
    InvalidSourceId { source_id: String },
    SnapshotMagicMismatch { actual: String },
    SnapshotVersionMismatch { expected: u32, actual: u32 },
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    ParkValueLengthMismatch { expected: usize, actual: usize },
    EmptyCueStack,
}

impl DmxSyncError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyIdentifier { field } => {
                format!("字段“{field}”不能为空或仅包含空白字符。")
            }
            Self::InvalidArtNetNet { value } => {
                format!("Art-Net Net 地址超出范围：{value}（允许 0..=127）。")
            }
            Self::InvalidArtNetSubnet { value } => {
                format!("Art-Net SubNet 地址超出范围：{value}（允许 0..=15）。")
            }
            Self::InvalidArtNetUniverse { value } => {
                format!("Art-Net Universe 地址超出范围：{value}（允许 0..=15）。")
            }
            Self::InvalidPortAddress { value } => {
                format!("Art-Net 端口地址超出范围：{value}（允许 0..=32767）。")
            }
            Self::InvalidDmxChannel { value } => {
                format!("DMX512 通道号无效：{value}（允许 1..=512）。")
            }
            Self::InvalidChannelLength { length } => {
                format!("通道长度无效：{length}（允许 1..=512）。")
            }
            Self::ChannelSpanOverflow { start, length } => {
                format!("通道区间越界：起始 {start}、长度 {length} 超出 512 通道上限。")
            }
            Self::DuplicateUniverse { port_address } => {
                format!("宇宙地址 {port_address} 已存在，不能重复注册。")
            }
            Self::UnknownUniverse { port_address } => {
                format!("未找到宇宙地址 {port_address}。")
            }
            Self::UniverseLimitExceeded { limit } => {
                format!("宇宙数量已达上限 {limit}，无法继续添加。")
            }
            Self::DuplicateFixture { fixture_id } => {
                format!("灯具标识“{fixture_id}”重复，无法注册。")
            }
            Self::UnknownFixture { fixture_id } => {
                format!("未找到灯具标识“{fixture_id}”。")
            }
            Self::DuplicateChannelOffset { fixture_id, offset } => {
                format!("灯具“{fixture_id}”存在重复通道偏移 {offset}。")
            }
            Self::EmptyFixtureSpec { fixture_id } => {
                format!("灯具“{fixture_id}”的通道定义不能为空。")
            }
            Self::ChannelOverlap {
                port_address,
                channel,
            } => {
                format!("宇宙 {port_address} 的通道 {channel} 存在配接重叠冲突。")
            }
            Self::InvalidChannelOffset { fixture_id, offset } => {
                format!("灯具“{fixture_id}”不包含通道偏移 {offset}。")
            }
            Self::DuplicateNode { node_id } => {
                format!("Art-Net 节点“{node_id}”已注册。")
            }
            Self::UnknownNode { node_id } => {
                format!("未找到 Art-Net 节点“{node_id}”。")
            }
            Self::InvalidRefreshRate { hz } => {
                format!("刷新率无效：{hz} Hz（允许 1..=44 Hz）。")
            }
            Self::InvalidLossPermille { permille } => {
                format!("丢包率千分比无效：{permille}（允许 0..=1000）。")
            }
            Self::DuplicateCue { cue_id } => {
                format!("场景标识“{cue_id}”已存在。")
            }
            Self::DuplicateCueNumber { cue_number } => {
                format!("场景编号 {cue_number} 重复。")
            }
            Self::UnknownCue { cue_id } => {
                format!("未找到场景标识“{cue_id}”。")
            }
            Self::StackLocked { action } => {
                format!("场景队列当前已锁定，拒绝执行操作：{action}。")
            }
            Self::NonMonotonicClock {
                previous_us,
                current_us,
            } => {
                format!("同步时钟非单调递增：上次 {previous_us} 微秒，当前 {current_us} 微秒。")
            }
            Self::InvalidTempoBpm { bpm_x100 } => {
                format!("速度 BPM 无效：{bpm_x100}（百分之一 BPM 单位，必须大于 0）。")
            }
            Self::InvalidPpq { ppq } => {
                format!("每拍脉冲数 PPQ 无效：{ppq}（必须大于 0）。")
            }
            Self::InvalidArtDmxHeader => "ArtDmx 数据包协议头校验失败。".to_string(),
            Self::InvalidArtDmxOpcode { opcode } => {
                format!("ArtDmx 操作码无效：0x{opcode:04x}（期望 0x5000）。")
            }
            Self::UnsupportedProtocolVersion { version } => {
                format!("不支持的 Art-Net 协议版本：{version}（需要 >= 14）。")
            }
            Self::InvalidArtDmxLength { length } => {
                format!("ArtDmx 负载长度无效：{length}（必须为 2..=512 之间的偶数）。")
            }
            Self::ArtDmxPacketTruncated { expected, actual } => {
                format!("ArtDmx 数据包长度不足：期望至少 {expected} 字节，实际 {actual} 字节。")
            }
            Self::InvalidPacketBufferSize { expected, actual } => {
                format!("ArtDmx 数据包缓冲长度不匹配：期望 {expected} 字节，实际 {actual} 字节。")
            }
            Self::InvalidSourceId { source_id } => {
                format!("输入源标识“{source_id}”无效。")
            }
            Self::SnapshotMagicMismatch { actual } => {
                format!("快照魔数不匹配：期望“{SNAPSHOT_MAGIC}”，实际“{actual}”。")
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照架构版本不兼容：期望 {expected}，实际 {actual}。")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!("快照校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}。")
            }
            Self::ParkValueLengthMismatch { expected, actual } => {
                format!("锁定值数量与通道数不一致：期望 {expected}，实际 {actual}。")
            }
            Self::EmptyCueStack => "场景队列为空，无法触发场景切换。".to_string(),
        }
    }
}

impl fmt::Display for DmxSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for DmxSyncError {}

fn validate_non_empty(field: &str, value: &str) -> Result<String, DmxSyncError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DmxSyncError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_str(hash: &mut u64, value: &str) {
    let len_bytes = (value.len() as u64).to_le_bytes();
    fnv1a_update(hash, &len_bytes);
    fnv1a_update(hash, value.as_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtNetAddress {
    net: u8,
    subnet: u8,
    universe: u8,
}

impl ArtNetAddress {
    pub fn new(net: u8, subnet: u8, universe: u8) -> Result<Self, DmxSyncError> {
        if net > MAX_ARTNET_NET {
            return Err(DmxSyncError::InvalidArtNetNet { value: net });
        }
        if subnet > MAX_ARTNET_SUBNET {
            return Err(DmxSyncError::InvalidArtNetSubnet { value: subnet });
        }
        if universe > MAX_ARTNET_UNIVERSE {
            return Err(DmxSyncError::InvalidArtNetUniverse { value: universe });
        }
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn from_port_address(port_address: u16) -> Result<Self, DmxSyncError> {
        if port_address > MAX_PORT_ADDRESS {
            return Err(DmxSyncError::InvalidPortAddress {
                value: port_address,
            });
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

    pub fn net(&self) -> u8 {
        self.net
    }

    pub fn subnet(&self) -> u8 {
        self.subnet
    }

    pub fn universe(&self) -> u8 {
        self.universe
    }

    pub fn port_address(&self) -> u16 {
        (u16::from(self.net) << 8) | (u16::from(self.subnet) << 4) | u16::from(self.universe)
    }

    pub fn sub_uni_byte(&self) -> u8 {
        (self.subnet << 4) | self.universe
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmxChannel(u16);

impl DmxChannel {
    pub fn new(channel: u16) -> Result<Self, DmxSyncError> {
        if channel == 0 || channel > MAX_DMX_CHANNELS as u16 {
            return Err(DmxSyncError::InvalidDmxChannel { value: channel });
        }
        Ok(Self(channel))
    }

    pub fn value(&self) -> u16 {
        self.0
    }

    pub fn zero_based_index(&self) -> usize {
        (self.0 - 1) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelRange {
    start: DmxChannel,
    length: u16,
}

impl ChannelRange {
    pub fn new(start: DmxChannel, length: u16) -> Result<Self, DmxSyncError> {
        if length == 0 || length > MAX_DMX_CHANNELS as u16 {
            return Err(DmxSyncError::InvalidChannelLength { length });
        }
        let end = start.value().saturating_add(length - 1);
        if end > MAX_DMX_CHANNELS as u16 {
            return Err(DmxSyncError::ChannelSpanOverflow {
                start: start.value(),
                length,
            });
        }
        Ok(Self { start, length })
    }

    pub fn start(&self) -> DmxChannel {
        self.start
    }

    pub fn length(&self) -> u16 {
        self.length
    }

    pub fn end_inclusive(&self) -> u16 {
        self.start.value() + self.length - 1
    }

    pub fn contains(&self, channel: DmxChannel) -> bool {
        let v = channel.value();
        v >= self.start.value() && v <= self.end_inclusive()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start.value() <= other.end_inclusive() && other.start.value() <= self.end_inclusive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxUniverseFrame {
    pub port_address: u16,
    pub start_code: u8,
    pub sequence: u8,
    pub timestamp_us: u64,
    pub values: [u8; MAX_DMX_CHANNELS],
}

impl DmxUniverseFrame {
    pub fn new_blackout(
        port_address: u16,
        sequence: u8,
        timestamp_us: u64,
    ) -> Result<Self, DmxSyncError> {
        let _ = ArtNetAddress::from_port_address(port_address)?;
        Ok(Self {
            port_address,
            start_code: 0,
            sequence,
            timestamp_us,
            values: [0; MAX_DMX_CHANNELS],
        })
    }

    pub fn get(&self, channel: DmxChannel) -> u8 {
        self.values[channel.zero_based_index()]
    }

    pub fn set(&mut self, channel: DmxChannel, value: u8) {
        self.values[channel.zero_based_index()] = value;
    }

    pub fn apply_range(&mut self, start: DmxChannel, data: &[u8]) -> Result<(), DmxSyncError> {
        let length = u16::try_from(data.len()).unwrap_or(u16::MAX);
        let _ = ChannelRange::new(start, length)?;
        let base = start.zero_based_index();
        self.values[base..base + data.len()].copy_from_slice(data);
        Ok(())
    }

    pub fn active_channel_count(&self) -> usize {
        self.values.iter().filter(|v| **v > 0).count()
    }

    pub fn is_blackout(&self) -> bool {
        self.values.iter().all(|v| *v == 0)
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update(&mut hash, &self.port_address.to_le_bytes());
        fnv1a_update(&mut hash, &[self.start_code, self.sequence]);
        fnv1a_update(&mut hash, &self.values);
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelDelta {
    pub channel: u16,
    pub previous: u8,
    pub current: u8,
}

pub fn diff_frames(previous: &DmxUniverseFrame, current: &DmxUniverseFrame) -> Vec<ChannelDelta> {
    let mut deltas = Vec::new();
    for idx in 0..MAX_DMX_CHANNELS {
        if previous.values[idx] != current.values[idx] {
            deltas.push(ChannelDelta {
                channel: (idx + 1) as u16,
                previous: previous.values[idx],
                current: current.values[idx],
            });
        }
    }
    deltas
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMode {
    Htp,
    Ltp,
    PriorityLtp,
    Override,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Amber,
    Uv,
    Pan,
    Tilt,
    Gobo,
    Strobe,
    Shutter,
    Fog,
    Zoom,
    Focus,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureChannelSpec {
    pub offset: u16,
    pub role: ChannelRole,
    pub default_value: u8,
    pub htp_preferred: bool,
    pub fine_channel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatch {
    pub fixture_id: String,
    pub name: String,
    pub port_address: u16,
    pub start_channel: DmxChannel,
    pub channel_specs: Vec<FixtureChannelSpec>,
    pub group_id: Option<String>,
    pub parked: bool,
    pub park_values: Vec<u8>,
    pub inverted_offsets: BTreeSet<u16>,
}

impl FixturePatch {
    pub fn new(
        fixture_id: &str,
        name: &str,
        port_address: u16,
        start_channel: DmxChannel,
        channel_specs: Vec<FixtureChannelSpec>,
        group_id: Option<String>,
    ) -> Result<Self, DmxSyncError> {
        let fixture_id = validate_non_empty("fixture_id", fixture_id)?;
        let name = validate_non_empty("name", name)?;
        let _ = ArtNetAddress::from_port_address(port_address)?;
        if channel_specs.is_empty() {
            return Err(DmxSyncError::EmptyFixtureSpec { fixture_id });
        }
        let mut seen_offsets = BTreeSet::new();
        let mut max_offset: u16 = 0;
        for spec in &channel_specs {
            if !seen_offsets.insert(spec.offset) {
                return Err(DmxSyncError::DuplicateChannelOffset {
                    fixture_id,
                    offset: spec.offset,
                });
            }
            if spec.offset > max_offset {
                max_offset = spec.offset;
            }
        }
        let span_len = max_offset.saturating_add(1);
        let _ = ChannelRange::new(start_channel, span_len)?;
        let park_values = channel_specs.iter().map(|s| s.default_value).collect();
        Ok(Self {
            fixture_id,
            name,
            port_address,
            start_channel,
            channel_specs,
            group_id,
            parked: false,
            park_values,
            inverted_offsets: BTreeSet::new(),
        })
    }

    pub fn channel_range(&self) -> Result<ChannelRange, DmxSyncError> {
        let max_offset = self
            .channel_specs
            .iter()
            .map(|s| s.offset)
            .max()
            .unwrap_or(0);
        ChannelRange::new(self.start_channel, max_offset.saturating_add(1))
    }

    pub fn absolute_channel(&self, offset: u16) -> Result<DmxChannel, DmxSyncError> {
        if !self.channel_specs.iter().any(|s| s.offset == offset) {
            return Err(DmxSyncError::InvalidChannelOffset {
                fixture_id: self.fixture_id.clone(),
                offset,
            });
        }
        DmxChannel::new(self.start_channel.value() + offset)
    }

    pub fn set_parked(
        &mut self,
        parked: bool,
        values: Option<Vec<u8>>,
    ) -> Result<(), DmxSyncError> {
        if let Some(vals) = values {
            if vals.len() != self.channel_specs.len() {
                return Err(DmxSyncError::ParkValueLengthMismatch {
                    expected: self.channel_specs.len(),
                    actual: vals.len(),
                });
            }
            self.park_values = vals;
        }
        self.parked = parked;
        Ok(())
    }

    pub fn set_inverted(&mut self, offset: u16, inverted: bool) -> Result<(), DmxSyncError> {
        if !self.channel_specs.iter().any(|s| s.offset == offset) {
            return Err(DmxSyncError::InvalidChannelOffset {
                fixture_id: self.fixture_id.clone(),
                offset,
            });
        }
        if inverted {
            self.inverted_offsets.insert(offset);
        } else {
            self.inverted_offsets.remove(&offset);
        }
        Ok(())
    }

    pub fn spec_by_offset(&self, offset: u16) -> Option<&FixtureChannelSpec> {
        self.channel_specs.iter().find(|s| s.offset == offset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStatus {
    Online,
    Degraded,
    Offline,
    Isolated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtNetNode {
    pub node_id: String,
    pub name: String,
    pub unicast_ip: [u8; 4],
    pub port_addresses: BTreeSet<u16>,
    pub priority: u8,
    pub refresh_hz: u16,
    pub status: NodeStatus,
    pub last_heartbeat_us: u64,
    pub loss_permille: u16,
}

impl ArtNetNode {
    pub fn new(
        node_id: &str,
        name: &str,
        unicast_ip: [u8; 4],
        port_addresses: BTreeSet<u16>,
        priority: u8,
        refresh_hz: u16,
    ) -> Result<Self, DmxSyncError> {
        let node_id = validate_non_empty("node_id", node_id)?;
        let name = validate_non_empty("name", name)?;
        if refresh_hz == 0 || refresh_hz > 44 {
            return Err(DmxSyncError::InvalidRefreshRate { hz: refresh_hz });
        }
        for addr in &port_addresses {
            let _ = ArtNetAddress::from_port_address(*addr)?;
        }
        Ok(Self {
            node_id,
            name,
            unicast_ip,
            port_addresses,
            priority,
            refresh_hz,
            status: NodeStatus::Online,
            last_heartbeat_us: 0,
            loss_permille: 0,
        })
    }

    pub fn record_heartbeat(
        &mut self,
        now_us: u64,
        loss_permille: u16,
    ) -> Result<(), DmxSyncError> {
        if loss_permille > 1000 {
            return Err(DmxSyncError::InvalidLossPermille {
                permille: loss_permille,
            });
        }
        if now_us < self.last_heartbeat_us {
            return Err(DmxSyncError::NonMonotonicClock {
                previous_us: self.last_heartbeat_us,
                current_us: now_us,
            });
        }
        self.last_heartbeat_us = now_us;
        self.loss_permille = loss_permille;
        if loss_permille >= 300 {
            self.status = NodeStatus::Isolated;
        } else if loss_permille >= 50 {
            self.status = NodeStatus::Degraded;
        } else {
            self.status = NodeStatus::Online;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u16,
    pub tick: u16,
}

impl MusicalPosition {
    pub fn to_microseconds(
        &self,
        beats_per_bar: u16,
        bpm_x100: u32,
        ppq: u16,
    ) -> Result<u64, DmxSyncError> {
        if bpm_x100 == 0 {
            return Err(DmxSyncError::InvalidTempoBpm { bpm_x100 });
        }
        if ppq == 0 {
            return Err(DmxSyncError::InvalidPpq { ppq });
        }
        let bar_idx = u64::from(self.bar.saturating_sub(1));
        let beat_idx = u64::from(self.beat.saturating_sub(1));
        let total_beats = bar_idx.saturating_mul(u64::from(beats_per_bar)) + beat_idx;
        let total_ticks = total_beats.saturating_mul(u64::from(ppq)) + u64::from(self.tick);
        let numerator = total_ticks.saturating_mul(60_000_000).saturating_mul(100);
        let denominator = u64::from(ppq).saturating_mul(u64::from(bpm_x100));
        Ok(numerator / denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
    SnapStart,
    SnapEnd,
}

pub fn eval_fade_permille(curve: FadeCurve, progress_permille: u16) -> u16 {
    let t = u64::from(progress_permille.min(1000));
    match curve {
        FadeCurve::Linear => t as u16,
        FadeCurve::EaseIn => ((t * t) / 1000) as u16,
        FadeCurve::EaseOut => {
            let inv = 1000 - t;
            (1000 - (inv * inv) / 1000) as u16
        }
        FadeCurve::SCurve => {
            let t2 = t * t;
            let val = (t2 * (3000 - 2 * t)) / 1_000_000;
            val.min(1000) as u16
        }
        FadeCurve::SnapStart => {
            if t == 0 {
                0
            } else {
                1000
            }
        }
        FadeCurve::SnapEnd => {
            if t >= 1000 {
                1000
            } else {
                0
            }
        }
    }
}

fn interpolate_u8(from: u8, to: u8, weight_permille: u16) -> u8 {
    let w = i64::from(weight_permille.min(1000));
    let start = i64::from(from);
    let end = i64::from(to);
    let delta = end - start;
    let blended = start + (delta * w + if delta >= 0 { 500 } else { -500 }) / 1000;
    blended.clamp(0, 255) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTriggerMode {
    ManualGo,
    FollowAfterPrevious,
    BarBeatQuantized,
    TimecodeLocked,
    SectionMarker,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelValueTarget {
    pub fixture_id: String,
    pub offset: u16,
    pub value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub cue_id: String,
    pub cue_number: u32,
    pub label: String,
    pub trigger_mode: CueTriggerMode,
    pub musical_pos: Option<MusicalPosition>,
    pub timecode_us: Option<u64>,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    pub delay_ms: u32,
    pub hold_ms: u32,
    pub curve: FadeCurve,
    pub targets: Vec<ChannelValueTarget>,
    pub linked_section_id: Option<String>,
    pub release_on_end: bool,
}

impl LightingCue {
    pub fn new(
        cue_id: &str,
        cue_number: u32,
        label: &str,
        trigger_mode: CueTriggerMode,
        fade_in_ms: u32,
        curve: FadeCurve,
        targets: Vec<ChannelValueTarget>,
    ) -> Result<Self, DmxSyncError> {
        let cue_id = validate_non_empty("cue_id", cue_id)?;
        let label = validate_non_empty("label", label)?;
        Ok(Self {
            cue_id,
            cue_number,
            label,
            trigger_mode,
            musical_pos: None,
            timecode_us: None,
            fade_in_ms,
            fade_out_ms: fade_in_ms,
            delay_ms: 0,
            hold_ms: 0,
            curve,
            targets,
            linked_section_id: None,
            release_on_end: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueStack {
    cues_by_id: BTreeMap<String, LightingCue>,
    id_by_number: BTreeMap<u32, String>,
    active_cue_id: Option<String>,
    locked: bool,
}

impl CueStack {
    pub fn new() -> Self {
        Self {
            cues_by_id: BTreeMap::new(),
            id_by_number: BTreeMap::new(),
            active_cue_id: None,
            locked: false,
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn add_cue(&mut self, cue: LightingCue) -> Result<(), DmxSyncError> {
        if self.locked {
            return Err(DmxSyncError::StackLocked {
                action: "添加场景".to_string(),
            });
        }
        if self.cues_by_id.contains_key(&cue.cue_id) {
            return Err(DmxSyncError::DuplicateCue { cue_id: cue.cue_id });
        }
        if self.id_by_number.contains_key(&cue.cue_number) {
            return Err(DmxSyncError::DuplicateCueNumber {
                cue_number: cue.cue_number,
            });
        }
        self.id_by_number.insert(cue.cue_number, cue.cue_id.clone());
        self.cues_by_id.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn get_cue(&self, cue_id: &str) -> Option<&LightingCue> {
        self.cues_by_id.get(cue_id)
    }

    pub fn active_cue_id(&self) -> Option<&str> {
        self.active_cue_id.as_deref()
    }

    pub fn next_cue_id(&self) -> Option<String> {
        let Some(active_id) = self.active_cue_id.as_deref() else {
            return self.id_by_number.values().next().cloned();
        };
        let active_num = self.cues_by_id.get(active_id)?.cue_number;
        self.id_by_number
            .range((active_num.saturating_add(1))..)
            .next()
            .map(|(_, id)| id.clone())
    }

    pub fn len(&self) -> usize {
        self.cues_by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues_by_id.is_empty()
    }

    pub fn ordered_cues(&self) -> Vec<&LightingCue> {
        self.id_by_number
            .values()
            .filter_map(|id| self.cues_by_id.get(id))
            .collect()
    }
}

impl Default for CueStack {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtDmxPacket {
    pub protocol_version: u16,
    pub sequence: u8,
    pub physical: u8,
    pub port_address: u16,
    pub data: Vec<u8>,
}

impl ArtDmxPacket {
    pub fn from_frame(frame: &DmxUniverseFrame, physical: u8) -> Result<Self, DmxSyncError> {
        let _ = ArtNetAddress::from_port_address(frame.port_address)?;
        Ok(Self {
            protocol_version: ARTNET_PROTOCOL_VERSION,
            sequence: frame.sequence,
            physical,
            port_address: frame.port_address,
            data: frame.values.to_vec(),
        })
    }
}

pub fn encode_art_dmx(packet: &ArtDmxPacket) -> Result<Vec<u8>, DmxSyncError> {
    let addr = ArtNetAddress::from_port_address(packet.port_address)?;
    if packet.protocol_version < ARTNET_PROTOCOL_VERSION {
        return Err(DmxSyncError::UnsupportedProtocolVersion {
            version: packet.protocol_version,
        });
    }
    let len = packet.data.len();
    if !(2..=MAX_DMX_CHANNELS).contains(&len) || len % 2 != 0 {
        return Err(DmxSyncError::InvalidArtDmxLength {
            length: u16::try_from(len).unwrap_or(u16::MAX),
        });
    }
    let mut out = Vec::with_capacity(ARTNET_HEADER_LEN + len);
    out.extend_from_slice(&ARTNET_HEADER);
    out.extend_from_slice(&ARTNET_OPCODE_DMX.to_le_bytes());
    out.extend_from_slice(&packet.protocol_version.to_be_bytes());
    out.push(packet.sequence);
    out.push(packet.physical);
    out.push(addr.sub_uni_byte());
    out.push(addr.net());
    out.extend_from_slice(&(len as u16).to_be_bytes());
    out.extend_from_slice(&packet.data);
    Ok(out)
}

pub fn decode_art_dmx(bytes: &[u8]) -> Result<ArtDmxPacket, DmxSyncError> {
    if bytes.len() < ARTNET_HEADER_LEN {
        return Err(DmxSyncError::ArtDmxPacketTruncated {
            expected: ARTNET_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    if bytes[0..8] != ARTNET_HEADER {
        return Err(DmxSyncError::InvalidArtDmxHeader);
    }
    let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
    if opcode != ARTNET_OPCODE_DMX {
        return Err(DmxSyncError::InvalidArtDmxOpcode { opcode });
    }
    let protocol_version = u16::from_be_bytes([bytes[10], bytes[11]]);
    if protocol_version < ARTNET_PROTOCOL_VERSION {
        return Err(DmxSyncError::UnsupportedProtocolVersion {
            version: protocol_version,
        });
    }
    let sequence = bytes[12];
    let physical = bytes[13];
    let sub_uni = bytes[14];
    let net = bytes[15];
    if net > MAX_ARTNET_NET {
        return Err(DmxSyncError::InvalidArtNetNet { value: net });
    }
    let port_address = (u16::from(net) << 8) | u16::from(sub_uni);
    let length = u16::from_be_bytes([bytes[16], bytes[17]]);
    if !(2..=MAX_DMX_CHANNELS as u16).contains(&length) || length % 2 != 0 {
        return Err(DmxSyncError::InvalidArtDmxLength { length });
    }
    let expected_total = ARTNET_HEADER_LEN + length as usize;
    if bytes.len() != expected_total {
        return Err(DmxSyncError::InvalidPacketBufferSize {
            expected: expected_total,
            actual: bytes.len(),
        });
    }
    Ok(ArtDmxPacket {
        protocol_version,
        sequence,
        physical,
        port_address,
        data: bytes[ARTNET_HEADER_LEN..expected_total].to_vec(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseSourceContribution {
    pub source_id: String,
    pub priority: u8,
    pub timestamp_us: u64,
    pub frame: DmxUniverseFrame,
    pub mode: MergeMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveChannelFade {
    pub port_address: u16,
    pub channel: DmxChannel,
    pub start_value: u8,
    pub target_value: u8,
    pub start_us: u64,
    pub delay_us: u64,
    pub duration_us: u64,
    pub curve: FadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseRuntimeState {
    pub port_address: u16,
    pub label: String,
    pub merge_mode: MergeMode,
    pub sequence: u8,
    pub cue_layer: [u8; MAX_DMX_CHANNELS],
    pub last_output: DmxUniverseFrame,
    pub source_contributions: BTreeMap<String, UniverseSourceContribution>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncConflictKind {
    OfflineNodeForUniverse {
        node_id: String,
        port_address: u16,
    },
    DegradedNodePacketLoss {
        node_id: String,
        loss_permille: u16,
    },
    StaleNodeHeartbeat {
        node_id: String,
        elapsed_us: u64,
    },
    UnpatchedCueTarget {
        cue_id: String,
        fixture_id: String,
    },
    InvalidCueTargetOffset {
        cue_id: String,
        fixture_id: String,
        offset: u16,
    },
    UniverseWithoutNode {
        port_address: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditEvent {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditReport {
    pub schema_magic: String,
    pub schema_version: u32,
    pub universe_count: usize,
    pub fixture_count: usize,
    pub node_count: usize,
    pub cue_count: usize,
    pub active_fade_count: usize,
    pub conflict_count: usize,
    pub conflicts: Vec<SyncConflictKind>,
    pub health_score_bps: u16,
    pub checksum: u64,
}

impl SyncAuditReport {
    pub fn render_summary_zh(&self) -> String {
        format!(
            "宇宙={}，灯具={}，节点={}，场景={}，活跃渐变={}，冲突={}，健康度={} bps，校验和=0x{:016x}",
            self.universe_count,
            self.fixture_count,
            self.node_count,
            self.cue_count,
            self.active_fade_count,
            self.conflict_count,
            self.health_score_bps,
            self.checksum
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncSnapshot {
    pub magic: String,
    pub schema_version: u32,
    pub clock_us: u64,
    pub grand_master: u8,
    pub blackout_active: bool,
    pub active_cue_id: Option<String>,
    pub universe_checksums: BTreeMap<u16, u64>,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxUniverseSyncEngine {
    max_universes: usize,
    heartbeat_timeout_us: u64,
    clock_us: u64,
    grand_master: u8,
    blackout_active: bool,
    next_event_seq: u64,
    universes: BTreeMap<u16, UniverseRuntimeState>,
    patches: BTreeMap<String, FixturePatch>,
    nodes: BTreeMap<String, ArtNetNode>,
    cue_stack: CueStack,
    active_fades: BTreeMap<(u16, u16), ActiveChannelFade>,
    audit_events: Vec<SyncAuditEvent>,
}

impl DmxUniverseSyncEngine {
    pub fn new(max_universes: usize, heartbeat_timeout_us: u64) -> Self {
        Self {
            max_universes: max_universes.max(1),
            heartbeat_timeout_us,
            clock_us: 0,
            grand_master: 255,
            blackout_active: false,
            next_event_seq: 1,
            universes: BTreeMap::new(),
            patches: BTreeMap::new(),
            nodes: BTreeMap::new(),
            cue_stack: CueStack::new(),
            active_fades: BTreeMap::new(),
            audit_events: Vec::new(),
        }
    }

    fn push_event(&mut self, message_zh: String) {
        if self.audit_events.len() >= MAX_AUDIT_EVENTS {
            self.audit_events.remove(0);
        }
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.audit_events.push(SyncAuditEvent {
            sequence: seq,
            timestamp_us: self.clock_us,
            message_zh,
        });
    }

    pub fn clock_us(&self) -> u64 {
        self.clock_us
    }

    pub fn grand_master(&self) -> u8 {
        self.grand_master
    }

    pub fn set_grand_master(&mut self, level: u8) {
        self.grand_master = level;
        self.push_event(format!("总控亮度调整为 {level}。"));
    }

    pub fn is_blackout_active(&self) -> bool {
        self.blackout_active
    }

    pub fn set_blackout(&mut self, active: bool) {
        self.blackout_active = active;
        let msg = if active {
            "全局黑场已激活。"
        } else {
            "全局黑场已解除。"
        };
        self.push_event(msg.to_string());
    }

    pub fn cue_stack(&self) -> &CueStack {
        &self.cue_stack
    }

    pub fn cue_stack_mut(&mut self) -> &mut CueStack {
        &mut self.cue_stack
    }

    pub fn audit_events(&self) -> &[SyncAuditEvent] {
        &self.audit_events
    }

    pub fn active_fade_count(&self) -> usize {
        self.active_fades.len()
    }

    pub fn register_universe(
        &mut self,
        address: ArtNetAddress,
        label: &str,
        merge_mode: MergeMode,
    ) -> Result<(), DmxSyncError> {
        let label = validate_non_empty("label", label)?;
        let port_address = address.port_address();
        if self.universes.contains_key(&port_address) {
            return Err(DmxSyncError::DuplicateUniverse { port_address });
        }
        if self.universes.len() >= self.max_universes {
            return Err(DmxSyncError::UniverseLimitExceeded {
                limit: self.max_universes,
            });
        }
        let blackout = DmxUniverseFrame::new_blackout(port_address, 0, self.clock_us)?;
        self.universes.insert(
            port_address,
            UniverseRuntimeState {
                port_address,
                label: label.clone(),
                merge_mode,
                sequence: 0,
                cue_layer: [0; MAX_DMX_CHANNELS],
                last_output: blackout,
                source_contributions: BTreeMap::new(),
            },
        );
        self.push_event(format!("注册宇宙 {port_address}（{label}）。"));
        Ok(())
    }

    pub fn patch_fixture(&mut self, patch: FixturePatch) -> Result<(), DmxSyncError> {
        if !self.universes.contains_key(&patch.port_address) {
            return Err(DmxSyncError::UnknownUniverse {
                port_address: patch.port_address,
            });
        }
        if self.patches.contains_key(&patch.fixture_id) {
            return Err(DmxSyncError::DuplicateFixture {
                fixture_id: patch.fixture_id,
            });
        }
        let new_range = patch.channel_range()?;
        for existing in self.patches.values() {
            if existing.port_address == patch.port_address {
                let existing_range = existing.channel_range()?;
                if new_range.overlaps(&existing_range) {
                    let overlap_ch = new_range
                        .start()
                        .value()
                        .max(existing_range.start().value());
                    return Err(DmxSyncError::ChannelOverlap {
                        port_address: patch.port_address,
                        channel: overlap_ch,
                    });
                }
            }
        }
        let state =
            self.universes
                .get_mut(&patch.port_address)
                .ok_or(DmxSyncError::UnknownUniverse {
                    port_address: patch.port_address,
                })?;
        for spec in &patch.channel_specs {
            let ch = DmxChannel::new(patch.start_channel.value() + spec.offset)?;
            state.cue_layer[ch.zero_based_index()] = spec.default_value;
        }
        let fid = patch.fixture_id.clone();
        let addr = patch.port_address;
        self.patches.insert(fid.clone(), patch);
        self.push_event(format!("配接灯具“{fid}”至宇宙 {addr}。"));
        Ok(())
    }

    pub fn get_fixture(&self, fixture_id: &str) -> Option<&FixturePatch> {
        self.patches.get(fixture_id)
    }

    pub fn get_fixture_mut(&mut self, fixture_id: &str) -> Option<&mut FixturePatch> {
        self.patches.get_mut(fixture_id)
    }

    pub fn register_node(&mut self, node: ArtNetNode) -> Result<(), DmxSyncError> {
        if self.nodes.contains_key(&node.node_id) {
            return Err(DmxSyncError::DuplicateNode {
                node_id: node.node_id,
            });
        }
        let nid = node.node_id.clone();
        self.nodes.insert(nid.clone(), node);
        self.push_event(format!("注册 Art-Net 节点“{nid}”。"));
        Ok(())
    }

    pub fn record_node_heartbeat(
        &mut self,
        node_id: &str,
        now_us: u64,
        loss_permille: u16,
    ) -> Result<(), DmxSyncError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| DmxSyncError::UnknownNode {
                node_id: node_id.to_string(),
            })?;
        node.record_heartbeat(now_us, loss_permille)?;
        Ok(())
    }

    pub fn add_cue(&mut self, cue: LightingCue) -> Result<(), DmxSyncError> {
        let cue_id = cue.cue_id.clone();
        self.cue_stack.add_cue(cue)?;
        self.push_event(format!("添加灯光场景“{cue_id}”。"));
        Ok(())
    }

    pub fn go_to_cue(&mut self, cue_id: &str) -> Result<(), DmxSyncError> {
        let cue = self
            .cue_stack
            .get_cue(cue_id)
            .ok_or_else(|| DmxSyncError::UnknownCue {
                cue_id: cue_id.to_string(),
            })?
            .clone();
        let delay_us = u64::from(cue.delay_ms).saturating_mul(1000);
        let duration_us = u64::from(cue.fade_in_ms).saturating_mul(1000);
        for target in &cue.targets {
            let patch = self.patches.get(&target.fixture_id).ok_or_else(|| {
                DmxSyncError::UnknownFixture {
                    fixture_id: target.fixture_id.clone(),
                }
            })?;
            let ch = patch.absolute_channel(target.offset)?;
            let current_val = self
                .universes
                .get(&patch.port_address)
                .map(|u| u.cue_layer[ch.zero_based_index()])
                .unwrap_or(0);
            if duration_us == 0 && delay_us == 0 {
                if let Some(u) = self.universes.get_mut(&patch.port_address) {
                    u.cue_layer[ch.zero_based_index()] = target.value;
                }
                self.active_fades.remove(&(patch.port_address, ch.value()));
            } else {
                self.active_fades.insert(
                    (patch.port_address, ch.value()),
                    ActiveChannelFade {
                        port_address: patch.port_address,
                        channel: ch,
                        start_value: current_val,
                        target_value: target.value,
                        start_us: self.clock_us,
                        delay_us,
                        duration_us,
                        curve: cue.curve,
                    },
                );
            }
        }
        self.cue_stack.active_cue_id = Some(cue.cue_id.clone());
        self.push_event(format!("切换至灯光场景“{}”（{}）。", cue.cue_id, cue.label));
        Ok(())
    }

    pub fn go_next_cue(&mut self) -> Result<String, DmxSyncError> {
        let next_id = self
            .cue_stack
            .next_cue_id()
            .ok_or(DmxSyncError::EmptyCueStack)?;
        self.go_to_cue(&next_id)?;
        Ok(next_id)
    }

    pub fn advance_clock_us(&mut self, now_us: u64) -> Result<usize, DmxSyncError> {
        if now_us < self.clock_us {
            return Err(DmxSyncError::NonMonotonicClock {
                previous_us: self.clock_us,
                current_us: now_us,
            });
        }
        self.clock_us = now_us;
        let mut completed = Vec::new();
        for (key, fade) in &self.active_fades {
            let elapsed = now_us.saturating_sub(fade.start_us);
            if elapsed < fade.delay_us {
                continue;
            }
            let fade_elapsed = elapsed - fade.delay_us;
            let progress_permille = if fade.duration_us == 0 {
                1000
            } else {
                fade_elapsed
                    .saturating_mul(1000)
                    .checked_div(fade.duration_us)
                    .unwrap_or(1000)
                    .min(1000) as u16
            };
            let weight = eval_fade_permille(fade.curve, progress_permille);
            let value = interpolate_u8(fade.start_value, fade.target_value, weight);
            if let Some(u) = self.universes.get_mut(&fade.port_address) {
                u.cue_layer[fade.channel.zero_based_index()] = value;
            }
            if progress_permille >= 1000 {
                completed.push(*key);
            }
        }
        let finished_count = completed.len();
        for key in completed {
            self.active_fades.remove(&key);
        }
        Ok(finished_count)
    }

    pub fn submit_source_frame(
        &mut self,
        source_id: &str,
        priority: u8,
        mode: MergeMode,
        frame: DmxUniverseFrame,
    ) -> Result<(), DmxSyncError> {
        let source_id = validate_non_empty("source_id", source_id).map_err(|_| {
            DmxSyncError::InvalidSourceId {
                source_id: source_id.to_string(),
            }
        })?;
        let state =
            self.universes
                .get_mut(&frame.port_address)
                .ok_or(DmxSyncError::UnknownUniverse {
                    port_address: frame.port_address,
                })?;
        state.source_contributions.insert(
            source_id.clone(),
            UniverseSourceContribution {
                source_id,
                priority,
                timestamp_us: frame.timestamp_us,
                frame,
                mode,
            },
        );
        Ok(())
    }

    pub fn clear_source(&mut self, port_address: u16, source_id: &str) -> Result<(), DmxSyncError> {
        let state = self
            .universes
            .get_mut(&port_address)
            .ok_or(DmxSyncError::UnknownUniverse { port_address })?;
        state.source_contributions.remove(source_id);
        Ok(())
    }

    pub fn resolve_universe_frame(
        &mut self,
        port_address: u16,
    ) -> Result<DmxUniverseFrame, DmxSyncError> {
        let state = self
            .universes
            .get_mut(&port_address)
            .ok_or(DmxSyncError::UnknownUniverse { port_address })?;
        let mut merged = state.cue_layer;
        if !state.source_contributions.is_empty() {
            let mut override_source: Option<&UniverseSourceContribution> = None;
            for src in state.source_contributions.values() {
                if src.mode == MergeMode::Override {
                    let take = match override_source {
                        None => true,
                        Some(prev) => {
                            src.priority > prev.priority
                                || (src.priority == prev.priority
                                    && src.timestamp_us >= prev.timestamp_us)
                        }
                    };
                    if take {
                        override_source = Some(src);
                    }
                }
            }
            if let Some(ov) = override_source {
                merged = ov.frame.values;
            } else {
                match state.merge_mode {
                    MergeMode::Htp => {
                        for src in state.source_contributions.values() {
                            for idx in 0..MAX_DMX_CHANNELS {
                                if src.frame.values[idx] > merged[idx] {
                                    merged[idx] = src.frame.values[idx];
                                }
                            }
                        }
                    }
                    MergeMode::Ltp => {
                        let mut latest: Option<&UniverseSourceContribution> = None;
                        for src in state.source_contributions.values() {
                            let take = match latest {
                                None => true,
                                Some(prev) => src.timestamp_us >= prev.timestamp_us,
                            };
                            if take {
                                latest = Some(src);
                            }
                        }
                        if let Some(src) = latest {
                            merged = src.frame.values;
                        }
                    }
                    MergeMode::PriorityLtp | MergeMode::Override => {
                        let mut best: Option<&UniverseSourceContribution> = None;
                        for src in state.source_contributions.values() {
                            let take = match best {
                                None => true,
                                Some(prev) => {
                                    src.priority > prev.priority
                                        || (src.priority == prev.priority
                                            && src.timestamp_us >= prev.timestamp_us)
                                }
                            };
                            if take {
                                best = Some(src);
                            }
                        }
                        if let Some(src) = best {
                            merged = src.frame.values;
                        }
                    }
                }
            }
        }
        for patch in self.patches.values() {
            if patch.port_address != port_address {
                continue;
            }
            for (pos, spec) in patch.channel_specs.iter().enumerate() {
                let abs_idx = (patch.start_channel.value() + spec.offset - 1) as usize;
                let mut val = if patch.parked {
                    patch.park_values[pos]
                } else {
                    merged[abs_idx]
                };
                if !patch.parked && patch.inverted_offsets.contains(&spec.offset) {
                    val = 255 - val;
                }
                if !patch.parked && self.blackout_active {
                    val = 0;
                } else if !patch.parked && (spec.role == ChannelRole::Dimmer || spec.htp_preferred)
                {
                    let scaled = (u16::from(val) * u16::from(self.grand_master) + 127) / 255;
                    val = scaled as u8;
                }
                merged[abs_idx] = val;
            }
        }
        state.sequence = state.sequence.wrapping_add(1);
        let frame = DmxUniverseFrame {
            port_address,
            start_code: 0,
            sequence: state.sequence,
            timestamp_us: self.clock_us,
            values: merged,
        };
        state.last_output = frame.clone();
        Ok(frame)
    }

    pub fn export_art_dmx_bytes(
        &mut self,
        port_address: u16,
        physical: u8,
    ) -> Result<Vec<u8>, DmxSyncError> {
        let frame = self.resolve_universe_frame(port_address)?;
        let packet = ArtDmxPacket::from_frame(&frame, physical)?;
        encode_art_dmx(&packet)
    }

    pub fn detect_conflicts(&self) -> Vec<SyncConflictKind> {
        let mut conflicts = Vec::new();
        for addr in self.universes.keys() {
            let mut covered = false;
            for node in self.nodes.values() {
                if node.port_addresses.contains(addr) {
                    covered = true;
                    if node.status == NodeStatus::Offline || node.status == NodeStatus::Isolated {
                        conflicts.push(SyncConflictKind::OfflineNodeForUniverse {
                            node_id: node.node_id.clone(),
                            port_address: *addr,
                        });
                    }
                }
            }
            if !covered {
                conflicts.push(SyncConflictKind::UniverseWithoutNode {
                    port_address: *addr,
                });
            }
        }
        for node in self.nodes.values() {
            if node.status == NodeStatus::Degraded {
                conflicts.push(SyncConflictKind::DegradedNodePacketLoss {
                    node_id: node.node_id.clone(),
                    loss_permille: node.loss_permille,
                });
            }
            if self.heartbeat_timeout_us > 0 {
                let elapsed = self.clock_us.saturating_sub(node.last_heartbeat_us);
                if elapsed > self.heartbeat_timeout_us {
                    conflicts.push(SyncConflictKind::StaleNodeHeartbeat {
                        node_id: node.node_id.clone(),
                        elapsed_us: elapsed,
                    });
                }
            }
        }
        for cue in self.cue_stack.ordered_cues() {
            for target in &cue.targets {
                match self.patches.get(&target.fixture_id) {
                    None => {
                        conflicts.push(SyncConflictKind::UnpatchedCueTarget {
                            cue_id: cue.cue_id.clone(),
                            fixture_id: target.fixture_id.clone(),
                        });
                    }
                    Some(patch) => {
                        if patch.spec_by_offset(target.offset).is_none() {
                            conflicts.push(SyncConflictKind::InvalidCueTargetOffset {
                                cue_id: cue.cue_id.clone(),
                                fixture_id: target.fixture_id.clone(),
                                offset: target.offset,
                            });
                        }
                    }
                }
            }
        }
        conflicts
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_str(&mut hash, SNAPSHOT_MAGIC);
        fnv1a_update(&mut hash, &SNAPSHOT_SCHEMA_VERSION.to_le_bytes());
        fnv1a_update(&mut hash, &self.clock_us.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &[self.grand_master, u8::from(self.blackout_active)],
        );
        if let Some(active_id) = self.cue_stack.active_cue_id() {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_str(&mut hash, active_id);
        } else {
            fnv1a_update(&mut hash, &[0]);
        }
        for (addr, state) in &self.universes {
            fnv1a_update(&mut hash, &addr.to_le_bytes());
            fnv1a_update(
                &mut hash,
                &state.last_output.checksum_fnv1a64().to_le_bytes(),
            );
        }
        hash
    }

    pub fn audit_health(&self) -> SyncAuditReport {
        let conflicts = self.detect_conflicts();
        let penalty = (conflicts.len() as u16).saturating_mul(1500);
        let health_score_bps = 10000u16.saturating_sub(penalty);
        SyncAuditReport {
            schema_magic: SNAPSHOT_MAGIC.to_string(),
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            universe_count: self.universes.len(),
            fixture_count: self.patches.len(),
            node_count: self.nodes.len(),
            cue_count: self.cue_stack.len(),
            active_fade_count: self.active_fades.len(),
            conflict_count: conflicts.len(),
            conflicts,
            health_score_bps,
            checksum: self.compute_checksum(),
        }
    }

    pub fn export_snapshot(&self) -> SyncSnapshot {
        let mut universe_checksums = BTreeMap::new();
        for (addr, state) in &self.universes {
            universe_checksums.insert(*addr, state.last_output.checksum_fnv1a64());
        }
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_str(&mut hash, SNAPSHOT_MAGIC);
        fnv1a_update(&mut hash, &SNAPSHOT_SCHEMA_VERSION.to_le_bytes());
        fnv1a_update(&mut hash, &self.clock_us.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &[self.grand_master, u8::from(self.blackout_active)],
        );
        if let Some(active) = self.cue_stack.active_cue_id() {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_str(&mut hash, active);
        } else {
            fnv1a_update(&mut hash, &[0]);
        }
        for (addr, sum) in &universe_checksums {
            fnv1a_update(&mut hash, &addr.to_le_bytes());
            fnv1a_update(&mut hash, &sum.to_le_bytes());
        }
        SyncSnapshot {
            magic: SNAPSHOT_MAGIC.to_string(),
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            clock_us: self.clock_us,
            grand_master: self.grand_master,
            blackout_active: self.blackout_active,
            active_cue_id: self.cue_stack.active_cue_id().map(ToString::to_string),
            universe_checksums,
            checksum: hash,
        }
    }

    pub fn verify_snapshot(snapshot: &SyncSnapshot) -> Result<(), DmxSyncError> {
        if snapshot.magic != SNAPSHOT_MAGIC {
            return Err(DmxSyncError::SnapshotMagicMismatch {
                actual: snapshot.magic.clone(),
            });
        }
        if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(DmxSyncError::SnapshotVersionMismatch {
                expected: SNAPSHOT_SCHEMA_VERSION,
                actual: snapshot.schema_version,
            });
        }
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_str(&mut hash, &snapshot.magic);
        fnv1a_update(&mut hash, &snapshot.schema_version.to_le_bytes());
        fnv1a_update(&mut hash, &snapshot.clock_us.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &[snapshot.grand_master, u8::from(snapshot.blackout_active)],
        );
        if let Some(active) = snapshot.active_cue_id.as_deref() {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_str(&mut hash, active);
        } else {
            fnv1a_update(&mut hash, &[0]);
        }
        for (addr, sum) in &snapshot.universe_checksums {
            fnv1a_update(&mut hash, &addr.to_le_bytes());
            fnv1a_update(&mut hash, &sum.to_le_bytes());
        }
        if hash != snapshot.checksum {
            return Err(DmxSyncError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual: hash,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
