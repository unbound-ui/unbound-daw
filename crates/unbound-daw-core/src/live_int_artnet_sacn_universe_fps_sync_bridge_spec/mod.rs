use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DMX_CHANNEL_COUNT: usize = 512;
const ARTNET_MAX_PORT_ADDRESS: u16 = 32767;
const ARTNET_OP_DMX: u16 = 0x5000;
const ARTNET_OP_SYNC: u16 = 0x5200;
const ARTNET_MIN_PROTOCOL_VERSION: u16 = 14;
const SACN_MIN_UNIVERSE: u16 = 1;
const SACN_MAX_UNIVERSE: u16 = 63999;
const SACN_DISCOVERY_UNIVERSE: u16 = 64214;
const SACN_MAX_PRIORITY: u8 = 200;
const SACN_DEFAULT_PRIORITY: u8 = 100;
const MAX_DMX_REFRESH_HZ: u16 = 44;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingBridgeError {
    InvalidArtNetNet(u8),
    InvalidArtNetSubNet(u8),
    InvalidArtNetUniverse(u8),
    InvalidArtNetPortAddress(u16),
    InvalidArtNetOpCode(u16),
    UnsupportedArtNetVersion(u16),
    InvalidDmxLength(u16),
    InvalidSacnUniverse(u16),
    SacnDiscoveryUniverseReserved,
    InvalidSacnPriority(u8),
    EmptySourceId,
    InvalidDmxSlot(u16),
    InvalidDmxRange { start: u16, count: u16 },
    OverlappingPatchSlot(u16),
    InvalidRefreshHz(u16),
    InvalidTimeout(u64),
    InvalidGamma(String),
    InvalidEnvelopeValue(String),
    InvalidDecayFactor(String),
    InvalidLevelBounds { min_level: u8, max_level: u8 },
    InvalidBpm(String),
    EmptySyncTargets,
    TimestampRegression { previous: u64, current: u64 },
}

impl fmt::Display for LightingBridgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArtNetNet(value) => {
                write!(formatter, "Art-Net Net 超出 7 位范围 (0..=127): {value}")
            }
            Self::InvalidArtNetSubNet(value) => {
                write!(formatter, "Art-Net SubNet 超出 4 位范围 (0..=15): {value}")
            }
            Self::InvalidArtNetUniverse(value) => {
                write!(
                    formatter,
                    "Art-Net Universe 超出 4 位范围 (0..=15): {value}"
                )
            }
            Self::InvalidArtNetPortAddress(value) => {
                write!(
                    formatter,
                    "Art-Net 15 位端口地址超出范围 (0..=32767): {value}"
                )
            }
            Self::InvalidArtNetOpCode(value) => {
                write!(formatter, "不支持的 Art-Net 操作码: 0x{value:04X}")
            }
            Self::UnsupportedArtNetVersion(value) => {
                write!(
                    formatter,
                    "Art-Net 协议版本过低，要求至少 {ARTNET_MIN_PROTOCOL_VERSION}，实际为 {value}"
                )
            }
            Self::InvalidDmxLength(value) => {
                write!(formatter, "DMX 帧长度必须为 2..=512 的偶数，实际为 {value}")
            }
            Self::InvalidSacnUniverse(value) => {
                write!(
                    formatter,
                    "sACN (E1.31) 宇宙编号超出范围 (1..=63999): {value}"
                )
            }
            Self::SacnDiscoveryUniverseReserved => {
                write!(
                    formatter,
                    "sACN 宇宙 64214 为发现协议保留宇宙，禁止用于 DMX 输出"
                )
            }
            Self::InvalidSacnPriority(value) => {
                write!(
                    formatter,
                    "sACN 优先级超出范围 (0..={SACN_MAX_PRIORITY}): {value}"
                )
            }
            Self::EmptySourceId => write!(formatter, "灯光数据源标识不能为空"),
            Self::InvalidDmxSlot(slot) => {
                write!(formatter, "DMX 通道槽位超出范围 (1..=512): {slot}")
            }
            Self::InvalidDmxRange { start, count } => {
                write!(
                    formatter,
                    "DMX 通道区间非法: 起始槽位 {start}，数量 {count}（必须在 1..=512 内）"
                )
            }
            Self::OverlappingPatchSlot(slot) => {
                write!(formatter, "音频映射规则存在重叠 DMX 通道槽位: {slot}")
            }
            Self::InvalidRefreshHz(hz) => {
                write!(
                    formatter,
                    "DMX 刷新率超出范围 (1..={MAX_DMX_REFRESH_HZ} Hz): {hz}"
                )
            }
            Self::InvalidTimeout(value) => {
                write!(formatter, "超时时间或保持时长必须大于 0 微秒: {value}")
            }
            Self::InvalidGamma(raw) => {
                write!(formatter, "调光曲线伽马系数必须为大于 0 的有限值: {raw}")
            }
            Self::InvalidEnvelopeValue(raw) => {
                write!(
                    formatter,
                    "音频包络或相位值必须为 0.0..=1.0 的有限值: {raw}"
                )
            }
            Self::InvalidDecayFactor(raw) => {
                write!(formatter, "拍点衰减系数必须为 0.0..=1.0 的有限值: {raw}")
            }
            Self::InvalidLevelBounds {
                min_level,
                max_level,
            } => {
                write!(
                    formatter,
                    "通道输出上下限非法: 最小值 {min_level} 大于最大值 {max_level}"
                )
            }
            Self::InvalidBpm(raw) => {
                write!(formatter, "BPM 必须为大于 0 的有限值: {raw}")
            }
            Self::EmptySyncTargets => {
                write!(formatter, "ArtSync 帧同步目标宇宙集合不能为空")
            }
            Self::TimestampRegression { previous, current } => {
                write!(
                    formatter,
                    "时间戳回退: 上一时刻 {previous} 微秒，当前时刻 {current} 微秒"
                )
            }
        }
    }
}

impl std::error::Error for LightingBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LightingProtocol {
    ArtNet4,
    SacnE131,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ArtNetAddress {
    net: u8,
    sub_net: u8,
    universe: u8,
}

impl ArtNetAddress {
    pub fn new(net: u8, sub_net: u8, universe: u8) -> Result<Self, LightingBridgeError> {
        if net > 127 {
            return Err(LightingBridgeError::InvalidArtNetNet(net));
        }
        if sub_net > 15 {
            return Err(LightingBridgeError::InvalidArtNetSubNet(sub_net));
        }
        if universe > 15 {
            return Err(LightingBridgeError::InvalidArtNetUniverse(universe));
        }
        Ok(Self {
            net,
            sub_net,
            universe,
        })
    }

    pub fn from_port_address(port_address: u16) -> Result<Self, LightingBridgeError> {
        if port_address > ARTNET_MAX_PORT_ADDRESS {
            return Err(LightingBridgeError::InvalidArtNetPortAddress(port_address));
        }
        let net = ((port_address >> 8) & 0x7F) as u8;
        let sub_net = ((port_address >> 4) & 0x0F) as u8;
        let universe = (port_address & 0x0F) as u8;
        Ok(Self {
            net,
            sub_net,
            universe,
        })
    }

    pub fn net(self) -> u8 {
        self.net
    }

    pub fn sub_net(self) -> u8 {
        self.sub_net
    }

    pub fn universe(self) -> u8 {
        self.universe
    }

    pub fn port_address(self) -> u16 {
        ((u16::from(self.net)) << 8) | ((u16::from(self.sub_net)) << 4) | u16::from(self.universe)
    }

    pub fn to_sacn_universe(self) -> Result<SacnUniverse, LightingBridgeError> {
        SacnUniverse::new(self.port_address().saturating_add(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtNetDmxHeader {
    pub op_code: u16,
    pub protocol_version: u16,
    pub sequence: u8,
    pub physical: u8,
    pub address: ArtNetAddress,
    pub data_length: u16,
}

impl ArtNetDmxHeader {
    pub fn validate(self) -> Result<Self, LightingBridgeError> {
        if self.op_code != ARTNET_OP_DMX {
            return Err(LightingBridgeError::InvalidArtNetOpCode(self.op_code));
        }
        if self.protocol_version < ARTNET_MIN_PROTOCOL_VERSION {
            return Err(LightingBridgeError::UnsupportedArtNetVersion(
                self.protocol_version,
            ));
        }
        if self.data_length < 2
            || self.data_length > DMX_CHANNEL_COUNT as u16
            || !self.data_length.is_multiple_of(2)
        {
            return Err(LightingBridgeError::InvalidDmxLength(self.data_length));
        }
        Ok(self)
    }

    pub fn is_art_sync_opcode(op_code: u16) -> bool {
        op_code == ARTNET_OP_SYNC
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SacnUniverse(u16);

impl SacnUniverse {
    pub fn new(value: u16) -> Result<Self, LightingBridgeError> {
        if value == SACN_DISCOVERY_UNIVERSE {
            return Err(LightingBridgeError::SacnDiscoveryUniverseReserved);
        }
        if !(SACN_MIN_UNIVERSE..=SACN_MAX_UNIVERSE).contains(&value) {
            return Err(LightingBridgeError::InvalidSacnUniverse(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u16 {
        self.0
    }

    pub fn to_artnet_address(self) -> Result<ArtNetAddress, LightingBridgeError> {
        ArtNetAddress::from_port_address(self.0 - 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SacnPriority(u8);

impl SacnPriority {
    pub fn new(value: u8) -> Result<Self, LightingBridgeError> {
        if value > SACN_MAX_PRIORITY {
            return Err(LightingBridgeError::InvalidSacnPriority(value));
        }
        Ok(Self(value))
    }

    pub fn default_priority() -> Self {
        Self(SACN_DEFAULT_PRIORITY)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMode {
    Htp,
    Ltp,
    BackupOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePacket {
    pub source_id: String,
    pub protocol: LightingProtocol,
    pub priority: SacnPriority,
    pub timestamp_us: u64,
    pub sequence: u8,
    pub channels: [u8; DMX_CHANNEL_COUNT],
    pub active_channel_count: u16,
}

impl SourcePacket {
    pub fn new(
        source_id: String,
        protocol: LightingProtocol,
        priority: SacnPriority,
        timestamp_us: u64,
        sequence: u8,
        channels: [u8; DMX_CHANNEL_COUNT],
        active_channel_count: u16,
    ) -> Result<Self, LightingBridgeError> {
        if source_id.trim().is_empty() {
            return Err(LightingBridgeError::EmptySourceId);
        }
        if active_channel_count == 0 || active_channel_count > DMX_CHANNEL_COUNT as u16 {
            return Err(LightingBridgeError::InvalidDmxRange {
                start: 1,
                count: active_channel_count,
            });
        }
        Ok(Self {
            source_id,
            protocol,
            priority,
            timestamp_us,
            sequence,
            channels,
            active_channel_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceEntry {
    packet: SourcePacket,
    out_of_order_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedUniverseFrame {
    pub universe: SacnUniverse,
    pub channels: [u8; DMX_CHANNEL_COUNT],
    pub winning_priority: Option<u8>,
    pub active_sources: BTreeSet<String>,
    pub dirty_channel_count: usize,
    pub fingerprint: String,
}

#[derive(Debug, Clone)]
pub struct UniverseArbiter {
    universe: SacnUniverse,
    default_mode: MergeMode,
    channel_mode_overrides: BTreeMap<u16, MergeMode>,
    sources: BTreeMap<String, SourceEntry>,
    last_merged: [u8; DMX_CHANNEL_COUNT],
}

impl UniverseArbiter {
    pub fn new(universe: SacnUniverse, default_mode: MergeMode) -> Self {
        Self {
            universe,
            default_mode,
            channel_mode_overrides: BTreeMap::new(),
            sources: BTreeMap::new(),
            last_merged: [0u8; DMX_CHANNEL_COUNT],
        }
    }

    pub fn set_channel_merge_mode(
        &mut self,
        slot: u16,
        mode: MergeMode,
    ) -> Result<(), LightingBridgeError> {
        if slot == 0 || slot > DMX_CHANNEL_COUNT as u16 {
            return Err(LightingBridgeError::InvalidDmxSlot(slot));
        }
        self.channel_mode_overrides.insert(slot, mode);
        Ok(())
    }

    pub fn submit_packet(&mut self, packet: SourcePacket) -> Result<bool, LightingBridgeError> {
        if packet.source_id.trim().is_empty() {
            return Err(LightingBridgeError::EmptySourceId);
        }
        let mut sequence_warning = false;
        if let Some(existing) = self.sources.get_mut(&packet.source_id) {
            let delta = packet.sequence.wrapping_sub(existing.packet.sequence);
            if packet.sequence != 0 && existing.packet.sequence != 0 && delta > 127 {
                existing.out_of_order_count = existing.out_of_order_count.saturating_add(1);
                sequence_warning = true;
            }
            existing.packet = packet;
        } else {
            let source_id = packet.source_id.clone();
            self.sources.insert(
                source_id,
                SourceEntry {
                    packet,
                    out_of_order_count: 0,
                },
            );
        }
        Ok(sequence_warning)
    }

    pub fn evict_expired(&mut self, now_us: u64, timeout_us: u64) -> Vec<String> {
        let mut removed = Vec::new();
        for (source_id, entry) in &self.sources {
            if now_us.saturating_sub(entry.packet.timestamp_us) > timeout_us {
                removed.push(source_id.clone());
            }
        }
        for source_id in &removed {
            self.sources.remove(source_id);
        }
        removed
    }

    pub fn out_of_order_count(&self, source_id: &str) -> u64 {
        self.sources
            .get(source_id)
            .map_or(0, |entry| entry.out_of_order_count)
    }

    pub fn resolve_frame(&mut self) -> MergedUniverseFrame {
        let mut merged = [0u8; DMX_CHANNEL_COUNT];
        let mut active_sources = BTreeSet::new();

        let winning_priority = self
            .sources
            .values()
            .map(|entry| entry.packet.priority.get())
            .max();

        if let Some(top_priority) = winning_priority {
            let contenders: Vec<&SourcePacket> = self
                .sources
                .values()
                .filter(|entry| entry.packet.priority.get() == top_priority)
                .map(|entry| &entry.packet)
                .collect();

            for packet in &contenders {
                active_sources.insert(packet.source_id.clone());
            }

            let mut backup_choice: Option<&SourcePacket> = None;
            for packet in &contenders {
                let replace = match backup_choice {
                    None => true,
                    Some(prev) => {
                        packet.timestamp_us > prev.timestamp_us
                            || (packet.timestamp_us == prev.timestamp_us
                                && packet.source_id < prev.source_id)
                    }
                };
                if replace {
                    backup_choice = Some(packet);
                }
            }

            for index in 0..DMX_CHANNEL_COUNT {
                let slot = (index + 1) as u16;
                let mode = self
                    .channel_mode_overrides
                    .get(&slot)
                    .copied()
                    .unwrap_or(self.default_mode);

                let value = match mode {
                    MergeMode::Htp => {
                        let mut highest = 0u8;
                        for packet in &contenders {
                            if index < packet.active_channel_count as usize
                                && packet.channels[index] > highest
                            {
                                highest = packet.channels[index];
                            }
                        }
                        highest
                    }
                    MergeMode::Ltp => {
                        let mut winner: Option<&SourcePacket> = None;
                        for packet in &contenders {
                            if index >= packet.active_channel_count as usize {
                                continue;
                            }
                            let replace = match winner {
                                None => true,
                                Some(prev) => {
                                    (packet.timestamp_us, packet.sequence, &packet.source_id)
                                        > (prev.timestamp_us, prev.sequence, &prev.source_id)
                                }
                            };
                            if replace {
                                winner = Some(packet);
                            }
                        }
                        winner.map_or(0, |packet| packet.channels[index])
                    }
                    MergeMode::BackupOnly => backup_choice
                        .filter(|packet| index < packet.active_channel_count as usize)
                        .map_or(0, |packet| packet.channels[index]),
                };
                merged[index] = value;
            }
        }

        let mut dirty_channel_count = 0usize;
        for index in 0..DMX_CHANNEL_COUNT {
            if merged[index] != self.last_merged[index] {
                dirty_channel_count += 1;
            }
        }
        self.last_merged = merged;

        let fingerprint = compute_frame_fingerprint(self.universe.get(), &merged);
        MergedUniverseFrame {
            universe: self.universe,
            channels: merged,
            winning_priority,
            active_sources,
            dirty_channel_count,
            fingerprint,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmxRefreshRate {
    Hz40,
    Hz44,
    CustomHz(u16),
}

impl DmxRefreshRate {
    pub fn validate(self) -> Result<Self, LightingBridgeError> {
        let hz = self.hz()?;
        if hz == 0 || hz > MAX_DMX_REFRESH_HZ {
            return Err(LightingBridgeError::InvalidRefreshHz(hz));
        }
        Ok(self)
    }

    pub fn hz(self) -> Result<u16, LightingBridgeError> {
        match self {
            Self::Hz40 => Ok(40),
            Self::Hz44 => Ok(44),
            Self::CustomHz(hz) => {
                if hz == 0 || hz > MAX_DMX_REFRESH_HZ {
                    Err(LightingBridgeError::InvalidRefreshHz(hz))
                } else {
                    Ok(hz)
                }
            }
        }
    }

    pub fn min_interval_us(self) -> Result<u64, LightingBridgeError> {
        let hz = u64::from(self.hz()?);
        Ok(1_000_000 / hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceDecision {
    Emit,
    KeepaliveEmit,
    Throttle { wait_us: u64 },
}

#[derive(Debug, Clone)]
pub struct FramePacer {
    min_interval_us: u64,
    keepalive_interval_us: u64,
    last_emit_us: Option<u64>,
    last_clock_us: Option<u64>,
}

impl FramePacer {
    pub fn new(
        rate: DmxRefreshRate,
        keepalive_interval_us: u64,
    ) -> Result<Self, LightingBridgeError> {
        if keepalive_interval_us == 0 {
            return Err(LightingBridgeError::InvalidTimeout(keepalive_interval_us));
        }
        Ok(Self {
            min_interval_us: rate.min_interval_us()?,
            keepalive_interval_us,
            last_emit_us: None,
            last_clock_us: None,
        })
    }

    pub fn evaluate(
        &mut self,
        now_us: u64,
        has_changes: bool,
    ) -> Result<PaceDecision, LightingBridgeError> {
        if let Some(previous) = self.last_clock_us
            && now_us < previous
        {
            return Err(LightingBridgeError::TimestampRegression {
                previous,
                current: now_us,
            });
        }
        self.last_clock_us = Some(now_us);

        let Some(last_emit) = self.last_emit_us else {
            self.last_emit_us = Some(now_us);
            return Ok(PaceDecision::Emit);
        };

        let elapsed = now_us.saturating_sub(last_emit);
        if has_changes {
            if elapsed >= self.min_interval_us {
                self.last_emit_us = Some(now_us);
                Ok(PaceDecision::Emit)
            } else {
                Ok(PaceDecision::Throttle {
                    wait_us: self.min_interval_us - elapsed,
                })
            }
        } else if elapsed >= self.keepalive_interval_us {
            self.last_emit_us = Some(now_us);
            Ok(PaceDecision::KeepaliveEmit)
        } else {
            Ok(PaceDecision::Throttle {
                wait_us: self.min_interval_us.saturating_sub(elapsed),
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncBatch {
    pub released_at_us: u64,
    pub forced_by_timeout: bool,
    pub frames: BTreeMap<u16, [u8; DMX_CHANNEL_COUNT]>,
    pub missing_universes: BTreeSet<u16>,
}

#[derive(Debug, Clone)]
pub struct ArtSyncCoordinator {
    targets: BTreeSet<u16>,
    max_hold_us: u64,
    staged: BTreeMap<u16, [u8; DMX_CHANNEL_COUNT]>,
    first_staged_at_us: Option<u64>,
}

impl ArtSyncCoordinator {
    pub fn new(
        targets: BTreeSet<SacnUniverse>,
        max_hold_us: u64,
    ) -> Result<Self, LightingBridgeError> {
        if targets.is_empty() {
            return Err(LightingBridgeError::EmptySyncTargets);
        }
        if max_hold_us == 0 {
            return Err(LightingBridgeError::InvalidTimeout(max_hold_us));
        }
        let target_ids = targets.into_iter().map(SacnUniverse::get).collect();
        Ok(Self {
            targets: target_ids,
            max_hold_us,
            staged: BTreeMap::new(),
            first_staged_at_us: None,
        })
    }

    pub fn stage_frame(
        &mut self,
        universe: SacnUniverse,
        channels: [u8; DMX_CHANNEL_COUNT],
        now_us: u64,
    ) -> Option<SyncBatch> {
        let id = universe.get();
        if !self.targets.contains(&id) {
            return None;
        }
        if self.first_staged_at_us.is_none() {
            self.first_staged_at_us = Some(now_us);
        }
        self.staged.insert(id, channels);
        if self.staged.len() == self.targets.len() {
            self.flush(now_us, false)
        } else {
            None
        }
    }

    pub fn poll_timeout(&mut self, now_us: u64) -> Option<SyncBatch> {
        let first = self.first_staged_at_us?;
        if now_us.saturating_sub(first) >= self.max_hold_us && !self.staged.is_empty() {
            self.flush(now_us, true)
        } else {
            None
        }
    }

    fn flush(&mut self, now_us: u64, forced_by_timeout: bool) -> Option<SyncBatch> {
        let mut missing = BTreeSet::new();
        for target in &self.targets {
            if !self.staged.contains_key(target) {
                missing.insert(*target);
            }
        }
        let frames = std::mem::take(&mut self.staged);
        self.first_staged_at_us = None;
        Some(SyncBatch {
            released_at_us: now_us,
            forced_by_timeout,
            frames,
            missing_universes: missing,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DimmerCurve {
    Linear,
    Quadratic,
    Cubic,
    InverseSquare,
    SCurve,
    Logarithmic,
    Gamma(f64),
}

impl DimmerCurve {
    pub fn validate(self) -> Result<Self, LightingBridgeError> {
        if let Self::Gamma(value) = self
            && (!value.is_finite() || value <= 0.0)
        {
            return Err(LightingBridgeError::InvalidGamma(format!("{value}")));
        }
        Ok(self)
    }

    pub fn apply(self, normalized: f64) -> Result<f64, LightingBridgeError> {
        self.validate()?;
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err(LightingBridgeError::InvalidEnvelopeValue(format!(
                "{normalized}"
            )));
        }
        let shaped = match self {
            Self::Linear => normalized,
            Self::Quadratic => normalized * normalized,
            Self::Cubic => normalized * normalized * normalized,
            Self::InverseSquare => {
                let inverted = 1.0 - normalized;
                1.0 - inverted * inverted
            }
            Self::SCurve => normalized * normalized * (3.0 - 2.0 * normalized),
            Self::Logarithmic => ((1.0 + 9.0 * normalized).ln()) / (10.0_f64.ln()),
            Self::Gamma(gamma) => normalized.powf(gamma),
        };
        Ok(shaped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSourceMode {
    Envelope,
    BeatPulse,
    BpmPhaseSaw,
    TransientFlash,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPatchRule {
    pub slot_start: u16,
    pub slot_count: u16,
    pub source_mode: AudioSourceMode,
    pub curve: DimmerCurve,
    pub min_level: u8,
    pub max_level: u8,
    pub invert: bool,
    pub decay_per_frame: f64,
}

impl ChannelPatchRule {
    pub fn validate(&self) -> Result<(), LightingBridgeError> {
        if self.slot_start == 0
            || self.slot_count == 0
            || usize::from(self.slot_start) + usize::from(self.slot_count) - 1 > DMX_CHANNEL_COUNT
        {
            return Err(LightingBridgeError::InvalidDmxRange {
                start: self.slot_start,
                count: self.slot_count,
            });
        }
        self.curve.validate()?;
        if self.min_level > self.max_level {
            return Err(LightingBridgeError::InvalidLevelBounds {
                min_level: self.min_level,
                max_level: self.max_level,
            });
        }
        if !self.decay_per_frame.is_finite() || !(0.0..=1.0).contains(&self.decay_per_frame) {
            return Err(LightingBridgeError::InvalidDecayFactor(format!(
                "{}",
                self.decay_per_frame
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioBeatFrame {
    pub rms_envelope: f64,
    pub peak_envelope: f64,
    pub beat_triggered: bool,
    pub beat_phase: f64,
    pub transient_strength: f64,
    pub bpm: f64,
}

impl AudioBeatFrame {
    pub fn validate(&self) -> Result<(), LightingBridgeError> {
        for value in [
            self.rms_envelope,
            self.peak_envelope,
            self.beat_phase,
            self.transient_strength,
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(LightingBridgeError::InvalidEnvelopeValue(format!(
                    "{value}"
                )));
            }
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(LightingBridgeError::InvalidBpm(format!("{}", self.bpm)));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct AudioLightingMapper {
    rules: Vec<ChannelPatchRule>,
    pulse_states: Vec<f64>,
}

impl AudioLightingMapper {
    pub fn new(rules: Vec<ChannelPatchRule>) -> Result<Self, LightingBridgeError> {
        let mut occupied = BTreeSet::new();
        for rule in &rules {
            rule.validate()?;
            for offset in 0..rule.slot_count {
                let slot = rule.slot_start + offset;
                if !occupied.insert(slot) {
                    return Err(LightingBridgeError::OverlappingPatchSlot(slot));
                }
            }
        }
        let pulse_states = vec![0.0; rules.len()];
        Ok(Self {
            rules,
            pulse_states,
        })
    }

    pub fn map_frame(
        &mut self,
        audio: &AudioBeatFrame,
        base_channels: [u8; DMX_CHANNEL_COUNT],
    ) -> Result<[u8; DMX_CHANNEL_COUNT], LightingBridgeError> {
        audio.validate()?;
        let mut out = base_channels;

        for (rule_index, rule) in self.rules.iter().enumerate() {
            let raw_input = match rule.source_mode {
                AudioSourceMode::Envelope => audio.rms_envelope,
                AudioSourceMode::BeatPulse => {
                    if audio.beat_triggered {
                        self.pulse_states[rule_index] = 1.0;
                    } else {
                        self.pulse_states[rule_index] =
                            (self.pulse_states[rule_index] * rule.decay_per_frame).clamp(0.0, 1.0);
                    }
                    self.pulse_states[rule_index]
                }
                AudioSourceMode::BpmPhaseSaw => 1.0 - audio.beat_phase,
                AudioSourceMode::TransientFlash => {
                    let candidate = audio.transient_strength.max(if audio.beat_triggered {
                        audio.peak_envelope
                    } else {
                        0.0
                    });
                    if candidate > self.pulse_states[rule_index] {
                        self.pulse_states[rule_index] = candidate;
                    } else {
                        self.pulse_states[rule_index] =
                            (self.pulse_states[rule_index] * rule.decay_per_frame).clamp(0.0, 1.0);
                    }
                    self.pulse_states[rule_index]
                }
            };

            let curved = rule.curve.apply(raw_input.clamp(0.0, 1.0))?;
            let directed = if rule.invert { 1.0 - curved } else { curved };
            let span = f64::from(rule.max_level - rule.min_level);
            let mapped = (f64::from(rule.min_level) + directed * span)
                .round()
                .clamp(f64::from(rule.min_level), f64::from(rule.max_level))
                as u8;

            for offset in 0..rule.slot_count {
                let index = usize::from(rule.slot_start + offset - 1);
                out[index] = mapped;
            }
        }

        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlackoutPolicy {
    ImmediateBlackout,
    HoldThenBlackout {
        hold_duration_us: u64,
        fade_duration_us: u64,
    },
    FadeToBlack {
        fade_duration_us: u64,
    },
    SafeScene {
        scene: BTreeMap<u16, u8>,
        fade_duration_us: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailSafeState {
    Online,
    HoldingLast,
    FadingToBlack,
    Blackout,
    SafeSceneActive,
}

#[derive(Debug, Clone)]
pub struct BlackoutGuard {
    policy: BlackoutPolicy,
    timeout_us: u64,
    last_packet_us: Option<u64>,
    snapshot_channels: [u8; DMX_CHANNEL_COUNT],
    state: FailSafeState,
}

impl BlackoutGuard {
    pub fn new(policy: BlackoutPolicy, timeout_us: u64) -> Result<Self, LightingBridgeError> {
        if timeout_us == 0 {
            return Err(LightingBridgeError::InvalidTimeout(timeout_us));
        }
        if let BlackoutPolicy::SafeScene { scene, .. } = &policy {
            for slot in scene.keys() {
                if *slot == 0 || *slot > DMX_CHANNEL_COUNT as u16 {
                    return Err(LightingBridgeError::InvalidDmxSlot(*slot));
                }
            }
        }
        Ok(Self {
            policy,
            timeout_us,
            last_packet_us: None,
            snapshot_channels: [0u8; DMX_CHANNEL_COUNT],
            state: FailSafeState::Online,
        })
    }

    pub fn state(&self) -> FailSafeState {
        self.state
    }

    pub fn tick(
        &mut self,
        now_us: u64,
        has_live_packet: bool,
        live_channels: [u8; DMX_CHANNEL_COUNT],
    ) -> (FailSafeState, [u8; DMX_CHANNEL_COUNT]) {
        if has_live_packet {
            self.last_packet_us = Some(now_us);
            self.snapshot_channels = live_channels;
            self.state = FailSafeState::Online;
            return (self.state, live_channels);
        }

        let Some(last_us) = self.last_packet_us else {
            self.state = FailSafeState::Blackout;
            return (self.state, [0u8; DMX_CHANNEL_COUNT]);
        };

        let silent_us = now_us.saturating_sub(last_us);
        if silent_us < self.timeout_us {
            self.state = FailSafeState::Online;
            return (self.state, self.snapshot_channels);
        }

        let overdue_us = silent_us - self.timeout_us;
        match &self.policy {
            BlackoutPolicy::ImmediateBlackout => {
                self.state = FailSafeState::Blackout;
                (self.state, [0u8; DMX_CHANNEL_COUNT])
            }
            BlackoutPolicy::HoldThenBlackout {
                hold_duration_us,
                fade_duration_us,
            } => {
                if overdue_us < *hold_duration_us {
                    self.state = FailSafeState::HoldingLast;
                    (self.state, self.snapshot_channels)
                } else {
                    let fade_elapsed = overdue_us - *hold_duration_us;
                    let (next_state, frame) = fade_towards(
                        &self.snapshot_channels,
                        &[0u8; DMX_CHANNEL_COUNT],
                        fade_elapsed,
                        *fade_duration_us,
                        FailSafeState::FadingToBlack,
                        FailSafeState::Blackout,
                    );
                    self.state = next_state;
                    (self.state, frame)
                }
            }
            BlackoutPolicy::FadeToBlack { fade_duration_us } => {
                let (next_state, frame) = fade_towards(
                    &self.snapshot_channels,
                    &[0u8; DMX_CHANNEL_COUNT],
                    overdue_us,
                    *fade_duration_us,
                    FailSafeState::FadingToBlack,
                    FailSafeState::Blackout,
                );
                self.state = next_state;
                (self.state, frame)
            }
            BlackoutPolicy::SafeScene {
                scene,
                fade_duration_us,
            } => {
                let mut target = [0u8; DMX_CHANNEL_COUNT];
                for (slot, value) in scene {
                    target[usize::from(*slot - 1)] = *value;
                }
                let (next_state, frame) = fade_towards(
                    &self.snapshot_channels,
                    &target,
                    overdue_us,
                    *fade_duration_us,
                    FailSafeState::SafeSceneActive,
                    FailSafeState::SafeSceneActive,
                );
                self.state = next_state;
                (self.state, frame)
            }
        }
    }
}

fn fade_towards(
    from: &[u8; DMX_CHANNEL_COUNT],
    to: &[u8; DMX_CHANNEL_COUNT],
    elapsed_us: u64,
    duration_us: u64,
    fading_state: FailSafeState,
    settled_state: FailSafeState,
) -> (FailSafeState, [u8; DMX_CHANNEL_COUNT]) {
    if duration_us == 0 || elapsed_us >= duration_us {
        return (settled_state, *to);
    }
    let ratio = (elapsed_us as f64) / (duration_us as f64);
    let mut output = [0u8; DMX_CHANNEL_COUNT];
    for index in 0..DMX_CHANNEL_COUNT {
        let start = f64::from(from[index]);
        let end = f64::from(to[index]);
        output[index] = (start + (end - start) * ratio).round().clamp(0.0, 255.0) as u8;
    }
    (fading_state, output)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeTickOutput {
    pub universe: SacnUniverse,
    pub decision: PaceDecision,
    pub fail_safe_state: FailSafeState,
    pub channels: [u8; DMX_CHANNEL_COUNT],
    pub active_sources: BTreeSet<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone)]
pub struct LightingBridgeEngine {
    universe: SacnUniverse,
    arbiter: UniverseArbiter,
    pacer: FramePacer,
    mapper: AudioLightingMapper,
    guard: BlackoutGuard,
    audit_log: Vec<String>,
    max_audit_entries: usize,
}

impl LightingBridgeEngine {
    pub fn new(
        universe: SacnUniverse,
        merge_mode: MergeMode,
        refresh_rate: DmxRefreshRate,
        keepalive_interval_us: u64,
        rules: Vec<ChannelPatchRule>,
        blackout_policy: BlackoutPolicy,
        network_timeout_us: u64,
    ) -> Result<Self, LightingBridgeError> {
        Ok(Self {
            universe,
            arbiter: UniverseArbiter::new(universe, merge_mode),
            pacer: FramePacer::new(refresh_rate, keepalive_interval_us)?,
            mapper: AudioLightingMapper::new(rules)?,
            guard: BlackoutGuard::new(blackout_policy, network_timeout_us)?,
            audit_log: Vec::new(),
            max_audit_entries: 64,
        })
    }

    pub fn submit_source_packet(
        &mut self,
        packet: SourcePacket,
    ) -> Result<(), LightingBridgeError> {
        let source_id = packet.source_id.clone();
        let warned = self.arbiter.submit_packet(packet)?;
        if warned {
            self.record_audit(format!("检测到数据源 {source_id} 序号乱序"));
        }
        Ok(())
    }

    pub fn tick(
        &mut self,
        now_us: u64,
        evict_timeout_us: u64,
        audio: &AudioBeatFrame,
    ) -> Result<BridgeTickOutput, LightingBridgeError> {
        let evicted = self.arbiter.evict_expired(now_us, evict_timeout_us);
        for source_id in evicted {
            self.record_audit(format!("已摘除超时数据源: {source_id}"));
        }

        let merged = self.arbiter.resolve_frame();
        let has_live_packet = !merged.active_sources.is_empty();
        let mapped = self.mapper.map_frame(audio, merged.channels)?;
        let (fail_safe_state, safe_channels) = self.guard.tick(now_us, has_live_packet, mapped);
        let has_changes = merged.dirty_channel_count > 0 || !has_live_packet;
        let decision = self.pacer.evaluate(now_us, has_changes)?;
        let fingerprint = compute_frame_fingerprint(self.universe.get(), &safe_channels);

        Ok(BridgeTickOutput {
            universe: self.universe,
            decision,
            fail_safe_state,
            channels: safe_channels,
            active_sources: merged.active_sources,
            fingerprint,
        })
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    fn record_audit(&mut self, message: String) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(message);
    }
}

pub fn compute_frame_fingerprint(universe: u16, channels: &[u8; DMX_CHANNEL_COUNT]) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in universe.to_be_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in channels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("artnet-sacn-v1:{hash:016x}")
}

#[cfg(test)]
mod tests;
