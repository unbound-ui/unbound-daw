use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const ARTNET_HEADER: [u8; 8] = *b"Art-Net\0";
const ARTNET_OPCODE_DMX: u16 = 0x5000;
const ARTNET_PROTOCOL_VERSION: u16 = 14;
const ARTNET_DMX_HEADER_LEN: usize = 18;
const DMX_MIN_CHANNELS: usize = 2;
const DMX_MAX_CHANNELS: usize = 512;
const DMX_MAX_REFRESH_HZ: u32 = 44;
const DMX_DEFAULT_REFRESH_HZ: u32 = 40;
const DMX_DEFAULT_KEEPALIVE_MS: u64 = 1000;
const MAX_NET: u8 = 0x7F;
const MAX_SUBNET: u8 = 0x0F;
const MAX_UNIVERSE: u8 = 0x0F;
const MAX_PORT_ADDRESS: u16 = 0x7FFF;
const MICROS_PER_SEC: u64 = 1_000_000;
const MICROS_PER_MS: u64 = 1_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtNetDmxError {
    InvalidNet { value: u8 },
    InvalidSubNet { value: u8 },
    InvalidUniverse { value: u8 },
    InvalidPortAddress { value: u16 },
    InvalidChannel { channel: u16 },
    InvalidChannelRange { start: u16, count: usize },
    InvalidPayloadLength { length: usize },
    OddPayloadLength { length: usize },
    PacketTooShort { actual: usize, expected_min: usize },
    PacketLengthMismatch { declared: usize, actual: usize },
    InvalidHeader,
    UnsupportedOpCode { opcode: u16 },
    UnsupportedProtocolVersion { version: u16 },
    InvalidRefreshRateHz { hz: u32, max_hz: u32 },
    InvalidKeepaliveMs { keepalive_ms: u64 },
    ClockRegression { previous_us: u64, current_us: u64 },
    UniverseNotRegistered { address: ArtNetPortAddress },
}

impl fmt::Display for ArtNetDmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNet { value } => {
                write!(f, "Art-Net Net 地址超出范围（允许 0..=127）：{value}")
            }
            Self::InvalidSubNet { value } => {
                write!(f, "Art-Net SubNet 地址超出范围（允许 0..=15）：{value}")
            }
            Self::InvalidUniverse { value } => {
                write!(f, "Art-Net Universe 地址超出范围（允许 0..=15）：{value}")
            }
            Self::InvalidPortAddress { value } => {
                write!(
                    f,
                    "Art-Net 端口地址超出 15 位范围（允许 0..=32767）：{value}"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "DMX512 通道号超出范围（允许 1..=512）：{channel}")
            }
            Self::InvalidChannelRange { start, count } => {
                write!(f, "DMX512 通道写入区间越界：起始通道 {start}，数量 {count}")
            }
            Self::InvalidPayloadLength { length } => {
                write!(f, "DMX512 帧载荷长度超出范围（允许 2..=512）：{length}")
            }
            Self::OddPayloadLength { length } => {
                write!(f, "Art-Net OpDmx 载荷长度必须为偶数：{length}")
            }
            Self::PacketTooShort {
                actual,
                expected_min,
            } => {
                write!(
                    f,
                    "Art-Net 数据包过短：实际 {actual} 字节，至少需要 {expected_min} 字节"
                )
            }
            Self::PacketLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "Art-Net OpDmx 载荷长度不匹配：头部声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidHeader => write!(f, "Art-Net 协议头校验失败"),
            Self::UnsupportedOpCode { opcode } => {
                write!(f, "不支持的 Art-Net 操作码：0x{opcode:04X}")
            }
            Self::UnsupportedProtocolVersion { version } => {
                write!(f, "不支持的 Art-Net 协议版本：{version}（需要 14）")
            }
            Self::InvalidRefreshRateHz { hz, max_hz } => {
                write!(f, "DMX512 刷新率无效：{hz} Hz（允许 1..={max_hz} Hz）")
            }
            Self::InvalidKeepaliveMs { keepalive_ms } => {
                write!(
                    f,
                    "DMX512 保活重发周期无效：{keepalive_ms} ms（必须大于 0）"
                )
            }
            Self::ClockRegression {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "单调时钟出现回退：上次 {previous_us} us，当前 {current_us} us"
                )
            }
            Self::UniverseNotRegistered { address } => {
                write!(
                    f,
                    "未注册的目标宇宙：Net={} SubNet={} Universe={}",
                    address.net(),
                    address.subnet(),
                    address.universe()
                )
            }
        }
    }
}

impl Error for ArtNetDmxError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ArtNetPortAddress {
    net: u8,
    subnet: u8,
    universe: u8,
}

impl ArtNetPortAddress {
    pub fn new(net: u8, subnet: u8, universe: u8) -> Result<Self, ArtNetDmxError> {
        if net > MAX_NET {
            return Err(ArtNetDmxError::InvalidNet { value: net });
        }
        if subnet > MAX_SUBNET {
            return Err(ArtNetDmxError::InvalidSubNet { value: subnet });
        }
        if universe > MAX_UNIVERSE {
            return Err(ArtNetDmxError::InvalidUniverse { value: universe });
        }
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn from_raw(port_address: u16) -> Result<Self, ArtNetDmxError> {
        if port_address > MAX_PORT_ADDRESS {
            return Err(ArtNetDmxError::InvalidPortAddress {
                value: port_address,
            });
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

    pub fn from_wire_bytes(sub_uni: u8, net: u8) -> Result<Self, ArtNetDmxError> {
        let subnet = (sub_uni >> 4) & 0x0F;
        let universe = sub_uni & 0x0F;
        Self::new(net, subnet, universe)
    }

    pub fn to_raw(self) -> u16 {
        ((u16::from(self.net) & 0x7F) << 8)
            | ((u16::from(self.subnet) & 0x0F) << 4)
            | (u16::from(self.universe) & 0x0F)
    }

    pub fn sub_uni(self) -> u8 {
        ((self.subnet & 0x0F) << 4) | (self.universe & 0x0F)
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmxFrame512 {
    channels: [u8; DMX_MAX_CHANNELS],
    active_length: usize,
}

impl DmxFrame512 {
    pub fn blank() -> Self {
        Self {
            channels: [0u8; DMX_MAX_CHANNELS],
            active_length: DMX_MAX_CHANNELS,
        }
    }

    pub fn new_with_length(active_length: usize) -> Result<Self, ArtNetDmxError> {
        validate_dmx_length(active_length)?;
        Ok(Self {
            channels: [0u8; DMX_MAX_CHANNELS],
            active_length,
        })
    }

    pub fn from_slice(data: &[u8]) -> Result<Self, ArtNetDmxError> {
        validate_dmx_length(data.len())?;
        let mut channels = [0u8; DMX_MAX_CHANNELS];
        channels[..data.len()].copy_from_slice(data);
        Ok(Self {
            channels,
            active_length: data.len(),
        })
    }

    pub fn set_channel(&mut self, channel: u16, value: u8) -> Result<bool, ArtNetDmxError> {
        if !(1..=DMX_MAX_CHANNELS as u16).contains(&channel) {
            return Err(ArtNetDmxError::InvalidChannel { channel });
        }
        let idx = usize::from(channel - 1);
        let changed = self.channels[idx] != value;
        self.channels[idx] = value;
        let required_even_len = round_up_even(idx + 1);
        if required_even_len > self.active_length {
            self.active_length = required_even_len;
        }
        Ok(changed)
    }

    pub fn get_channel(&self, channel: u16) -> Result<u8, ArtNetDmxError> {
        if !(1..=DMX_MAX_CHANNELS as u16).contains(&channel) {
            return Err(ArtNetDmxError::InvalidChannel { channel });
        }
        Ok(self.channels[usize::from(channel - 1)])
    }

    pub fn set_range(
        &mut self,
        start_channel: u16,
        values: &[u8],
    ) -> Result<usize, ArtNetDmxError> {
        if start_channel == 0 || start_channel > DMX_MAX_CHANNELS as u16 {
            return Err(ArtNetDmxError::InvalidChannel {
                channel: start_channel,
            });
        }
        if values.is_empty() {
            return Ok(0);
        }
        let start_idx = usize::from(start_channel - 1);
        let end_idx =
            start_idx
                .checked_add(values.len())
                .ok_or(ArtNetDmxError::InvalidChannelRange {
                    start: start_channel,
                    count: values.len(),
                })?;
        if end_idx > DMX_MAX_CHANNELS {
            return Err(ArtNetDmxError::InvalidChannelRange {
                start: start_channel,
                count: values.len(),
            });
        }
        let mut changed_count = 0usize;
        for (offset, val) in values.iter().copied().enumerate() {
            let slot = &mut self.channels[start_idx + offset];
            if *slot != val {
                *slot = val;
                changed_count += 1;
            }
        }
        let required_even_len = round_up_even(end_idx);
        if required_even_len > self.active_length {
            self.active_length = required_even_len;
        }
        Ok(changed_count)
    }

    pub fn active_length(&self) -> usize {
        self.active_length
    }

    pub fn active_slice(&self) -> &[u8] {
        &self.channels[..self.active_length]
    }

    pub fn channels(&self) -> &[u8; DMX_MAX_CHANNELS] {
        &self.channels
    }

    pub fn diff_channels(&self, other: &Self) -> BTreeSet<u16> {
        let mut diffs = BTreeSet::new();
        for idx in 0..DMX_MAX_CHANNELS {
            if self.channels[idx] != other.channels[idx] {
                diffs.insert((idx + 1) as u16);
            }
        }
        diffs
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtDmxPacket {
    sequence: u8,
    physical: u8,
    port_address: ArtNetPortAddress,
    frame: DmxFrame512,
}

impl ArtDmxPacket {
    pub fn new(
        sequence: u8,
        physical: u8,
        port_address: ArtNetPortAddress,
        frame: DmxFrame512,
    ) -> Self {
        Self {
            sequence,
            physical,
            port_address,
            frame,
        }
    }

    pub fn sequence(&self) -> u8 {
        self.sequence
    }

    pub fn physical(&self) -> u8 {
        self.physical
    }

    pub fn port_address(&self) -> ArtNetPortAddress {
        self.port_address
    }

    pub fn frame(&self) -> &DmxFrame512 {
        &self.frame
    }

    pub fn encode(&self) -> Vec<u8> {
        let payload = self.frame.active_slice();
        let len_u16 = payload.len() as u16;
        let mut out = Vec::with_capacity(ARTNET_DMX_HEADER_LEN + payload.len());
        out.extend_from_slice(&ARTNET_HEADER);
        out.extend_from_slice(&ARTNET_OPCODE_DMX.to_le_bytes());
        out.extend_from_slice(&ARTNET_PROTOCOL_VERSION.to_be_bytes());
        out.push(self.sequence);
        out.push(self.physical);
        out.push(self.port_address.sub_uni());
        out.push(self.port_address.net());
        out.extend_from_slice(&len_u16.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ArtNetDmxError> {
        let min_len = ARTNET_DMX_HEADER_LEN + DMX_MIN_CHANNELS;
        if bytes.len() < min_len {
            return Err(ArtNetDmxError::PacketTooShort {
                actual: bytes.len(),
                expected_min: min_len,
            });
        }
        if bytes[..8] != ARTNET_HEADER {
            return Err(ArtNetDmxError::InvalidHeader);
        }
        let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
        if opcode != ARTNET_OPCODE_DMX {
            return Err(ArtNetDmxError::UnsupportedOpCode { opcode });
        }
        let version = u16::from_be_bytes([bytes[10], bytes[11]]);
        if version != ARTNET_PROTOCOL_VERSION {
            return Err(ArtNetDmxError::UnsupportedProtocolVersion { version });
        }
        let sequence = bytes[12];
        let physical = bytes[13];
        let port_address = ArtNetPortAddress::from_wire_bytes(bytes[14], bytes[15])?;
        let declared_len = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
        let actual_len = bytes.len() - ARTNET_DMX_HEADER_LEN;
        if declared_len != actual_len {
            return Err(ArtNetDmxError::PacketLengthMismatch {
                declared: declared_len,
                actual: actual_len,
            });
        }
        let frame = DmxFrame512::from_slice(&bytes[ARTNET_DMX_HEADER_LEN..])?;
        Ok(Self {
            sequence,
            physical,
            port_address,
            frame,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefreshPolicy {
    max_refresh_hz: u32,
    keepalive_ms: u64,
    min_interval_us: u64,
    keepalive_us: u64,
    min_changed_channels_for_dirty: usize,
    use_sequence_counter: bool,
}

impl RefreshPolicy {
    pub fn default_live() -> Self {
        Self {
            max_refresh_hz: DMX_DEFAULT_REFRESH_HZ,
            keepalive_ms: DMX_DEFAULT_KEEPALIVE_MS,
            min_interval_us: MICROS_PER_SEC / u64::from(DMX_DEFAULT_REFRESH_HZ),
            keepalive_us: DMX_DEFAULT_KEEPALIVE_MS * MICROS_PER_MS,
            min_changed_channels_for_dirty: 1,
            use_sequence_counter: true,
        }
    }

    pub fn new(
        max_refresh_hz: u32,
        keepalive_ms: u64,
        min_changed_channels_for_dirty: usize,
        use_sequence_counter: bool,
    ) -> Result<Self, ArtNetDmxError> {
        if max_refresh_hz == 0 || max_refresh_hz > DMX_MAX_REFRESH_HZ {
            return Err(ArtNetDmxError::InvalidRefreshRateHz {
                hz: max_refresh_hz,
                max_hz: DMX_MAX_REFRESH_HZ,
            });
        }
        if keepalive_ms == 0 {
            return Err(ArtNetDmxError::InvalidKeepaliveMs { keepalive_ms });
        }
        let min_interval_us = MICROS_PER_SEC.div_ceil(u64::from(max_refresh_hz));
        let keepalive_us = keepalive_ms.saturating_mul(MICROS_PER_MS);
        Ok(Self {
            max_refresh_hz,
            keepalive_ms,
            min_interval_us,
            keepalive_us,
            min_changed_channels_for_dirty: min_changed_channels_for_dirty.max(1),
            use_sequence_counter,
        })
    }

    pub fn max_refresh_hz(self) -> u32 {
        self.max_refresh_hz
    }

    pub fn keepalive_ms(self) -> u64 {
        self.keepalive_ms
    }

    pub fn min_interval_us(self) -> u64 {
        self.min_interval_us
    }

    pub fn keepalive_us(self) -> u64 {
        self.keepalive_us
    }

    pub fn min_changed_channels_for_dirty(self) -> usize {
        self.min_changed_channels_for_dirty
    }

    pub fn use_sequence_counter(self) -> bool {
        self.use_sequence_counter
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchReason {
    InitialSync,
    DirtyFlush,
    KeepaliveResync,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncStats {
    pub tx_packets: u64,
    pub throttled_ticks: u64,
    pub keepalive_packets: u64,
    pub dirty_packets: u64,
    pub total_channel_updates: u64,
}

#[derive(Clone, Debug)]
struct UniverseSyncSlot {
    current_frame: DmxFrame512,
    dirty_channels: BTreeSet<u16>,
    last_sent_us: Option<u64>,
    next_sequence: u8,
    physical: u8,
    stats: SyncStats,
}

impl UniverseSyncSlot {
    fn new(physical: u8) -> Self {
        Self {
            current_frame: DmxFrame512::blank(),
            dirty_channels: BTreeSet::new(),
            last_sent_us: None,
            next_sequence: 1,
            physical,
            stats: SyncStats::default(),
        }
    }

    fn take_sequence(&mut self, use_sequence_counter: bool) -> u8 {
        if !use_sequence_counter {
            return 0;
        }
        let seq = self.next_sequence;
        self.next_sequence = if seq == u8::MAX { 1 } else { seq + 1 };
        seq
    }
}

#[derive(Clone, Debug)]
pub struct ArtNetUniverseSyncState {
    policy: RefreshPolicy,
    universes: BTreeMap<ArtNetPortAddress, UniverseSyncSlot>,
    last_clock_us: Option<u64>,
}

impl ArtNetUniverseSyncState {
    pub fn new(policy: RefreshPolicy) -> Self {
        Self {
            policy,
            universes: BTreeMap::new(),
            last_clock_us: None,
        }
    }

    pub fn policy(&self) -> RefreshPolicy {
        self.policy
    }

    pub fn register_universe(&mut self, address: ArtNetPortAddress, physical: u8) {
        self.universes
            .entry(address)
            .or_insert_with(|| UniverseSyncSlot::new(physical));
    }

    pub fn unregister_universe(&mut self, address: ArtNetPortAddress) -> bool {
        self.universes.remove(&address).is_some()
    }

    pub fn registered_universes(&self) -> Vec<ArtNetPortAddress> {
        self.universes.keys().copied().collect()
    }

    pub fn update_channel(
        &mut self,
        address: ArtNetPortAddress,
        channel: u16,
        value: u8,
    ) -> Result<bool, ArtNetDmxError> {
        let slot = self
            .universes
            .get_mut(&address)
            .ok_or(ArtNetDmxError::UniverseNotRegistered { address })?;
        let changed = slot.current_frame.set_channel(channel, value)?;
        if changed {
            slot.dirty_channels.insert(channel);
            slot.stats.total_channel_updates += 1;
        }
        Ok(changed)
    }

    pub fn update_range(
        &mut self,
        address: ArtNetPortAddress,
        start_channel: u16,
        values: &[u8],
    ) -> Result<usize, ArtNetDmxError> {
        let slot = self
            .universes
            .get_mut(&address)
            .ok_or(ArtNetDmxError::UniverseNotRegistered { address })?;
        let mut changed_count = 0usize;
        if start_channel == 0 || start_channel > DMX_MAX_CHANNELS as u16 {
            return Err(ArtNetDmxError::InvalidChannel {
                channel: start_channel,
            });
        }
        if values.is_empty() {
            return Ok(0);
        }
        let start_idx = usize::from(start_channel - 1);
        let end_idx =
            start_idx
                .checked_add(values.len())
                .ok_or(ArtNetDmxError::InvalidChannelRange {
                    start: start_channel,
                    count: values.len(),
                })?;
        if end_idx > DMX_MAX_CHANNELS {
            return Err(ArtNetDmxError::InvalidChannelRange {
                start: start_channel,
                count: values.len(),
            });
        }
        for (offset, value) in values.iter().copied().enumerate() {
            let channel = start_channel + offset as u16;
            if slot.current_frame.set_channel(channel, value)? {
                slot.dirty_channels.insert(channel);
                changed_count += 1;
            }
        }
        slot.stats.total_channel_updates += changed_count as u64;
        Ok(changed_count)
    }

    pub fn poll_due_packets(
        &mut self,
        now_us: u64,
    ) -> Result<Vec<(ArtNetPortAddress, DispatchReason, ArtDmxPacket)>, ArtNetDmxError> {
        if let Some(prev) = self.last_clock_us {
            if now_us < prev {
                return Err(ArtNetDmxError::ClockRegression {
                    previous_us: prev,
                    current_us: now_us,
                });
            }
        }
        self.last_clock_us = Some(now_us);
        let policy = self.policy;
        let mut due = Vec::new();
        for (&address, slot) in &mut self.universes {
            let reason = match slot.last_sent_us {
                None => Some(DispatchReason::InitialSync),
                Some(last_us) => {
                    let elapsed = now_us.saturating_sub(last_us);
                    let dirty_ready =
                        slot.dirty_channels.len() >= policy.min_changed_channels_for_dirty;
                    if dirty_ready && elapsed >= policy.min_interval_us {
                        Some(DispatchReason::DirtyFlush)
                    } else if elapsed >= policy.keepalive_us {
                        Some(DispatchReason::KeepaliveResync)
                    } else {
                        if dirty_ready {
                            slot.stats.throttled_ticks += 1;
                        }
                        None
                    }
                }
            };
            if let Some(dispatch_reason) = reason {
                let sequence = slot.take_sequence(policy.use_sequence_counter);
                let packet =
                    ArtDmxPacket::new(sequence, slot.physical, address, slot.current_frame.clone());
                slot.dirty_channels.clear();
                slot.last_sent_us = Some(now_us);
                slot.stats.tx_packets += 1;
                match dispatch_reason {
                    DispatchReason::DirtyFlush => slot.stats.dirty_packets += 1,
                    DispatchReason::KeepaliveResync => slot.stats.keepalive_packets += 1,
                    DispatchReason::InitialSync => {}
                }
                due.push((address, dispatch_reason, packet));
            }
        }
        Ok(due)
    }

    pub fn pending_dirty_count(&self, address: ArtNetPortAddress) -> Result<usize, ArtNetDmxError> {
        let slot = self
            .universes
            .get(&address)
            .ok_or(ArtNetDmxError::UniverseNotRegistered { address })?;
        Ok(slot.dirty_channels.len())
    }

    pub fn stats(&self, address: ArtNetPortAddress) -> Result<SyncStats, ArtNetDmxError> {
        let slot = self
            .universes
            .get(&address)
            .ok_or(ArtNetDmxError::UniverseNotRegistered { address })?;
        Ok(slot.stats)
    }

    pub fn reset_clock_anchor(&mut self) {
        self.last_clock_us = None;
    }
}

fn validate_dmx_length(length: usize) -> Result<(), ArtNetDmxError> {
    if !(DMX_MIN_CHANNELS..=DMX_MAX_CHANNELS).contains(&length) {
        return Err(ArtNetDmxError::InvalidPayloadLength { length });
    }
    if !length.is_multiple_of(2) {
        return Err(ArtNetDmxError::OddPayloadLength { length });
    }
    Ok(())
}

fn round_up_even(value: usize) -> usize {
    let clamped = value.max(DMX_MIN_CHANNELS).min(DMX_MAX_CHANNELS);
    if clamped.is_multiple_of(2) {
        clamped
    } else {
        (clamped + 1).min(DMX_MAX_CHANNELS)
    }
}

#[cfg(test)]
mod tests;
