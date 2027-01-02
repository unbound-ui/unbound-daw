use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const PHYSICAL_CHANNELS_PER_PORT: u8 = 8;
const BITS_PER_ADAT_FRAME: u64 = 256;
const MAX_OPTICAL_PORTS: usize = 64;
const MAX_SAMPLE_24BIT: i32 = 8_388_607;
const MIN_SAMPLE_24BIT: i32 = -8_388_608;
const MAX_SAMPLE_20BIT: i32 = 524_287;
const MIN_SAMPLE_20BIT: i32 = -524_288;
const MAX_SAMPLE_16BIT: i32 = 32_767;
const MIN_SAMPLE_16BIT: i32 = -32_768;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdatSpeedMode {
    SingleSpeed,
    DoubleSpeed,
    QuadSpeed,
}

impl AdatSpeedMode {
    pub fn multiplex_factor(self) -> u8 {
        match self {
            Self::SingleSpeed => 1,
            Self::DoubleSpeed => 2,
            Self::QuadSpeed => 4,
        }
    }

    pub fn channels_per_port(self) -> u8 {
        PHYSICAL_CHANNELS_PER_PORT / self.multiplex_factor()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SingleSpeed => "S/MUX-1 (1x)",
            Self::DoubleSpeed => "S/MUX-2 (2x)",
            Self::QuadSpeed => "S/MUX-4 (4x)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdatSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl AdatSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, AdatSmuxError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            _ => Err(AdatSmuxError::UnsupportedSampleRate(hz)),
        }
    }

    pub fn hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn base_rate_hz(self) -> u32 {
        match self {
            Self::Hz44100 | Self::Hz88200 | Self::Hz176400 => 44_100,
            Self::Hz48000 | Self::Hz96000 | Self::Hz192000 => 48_000,
        }
    }

    pub fn speed_mode(self) -> AdatSpeedMode {
        match self {
            Self::Hz44100 | Self::Hz48000 => AdatSpeedMode::SingleSpeed,
            Self::Hz88200 | Self::Hz96000 => AdatSpeedMode::DoubleSpeed,
            Self::Hz176400 | Self::Hz192000 => AdatSpeedMode::QuadSpeed,
        }
    }

    pub fn channel_capacity_per_port(self) -> u8 {
        self.speed_mode().channels_per_port()
    }

    pub fn physical_slots_per_channel(self) -> u8 {
        self.speed_mode().multiplex_factor()
    }

    pub fn nominal_port_bitrate_bps(self) -> u64 {
        u64::from(self.base_rate_hz()) * BITS_PER_ADAT_FRAME
    }

    pub fn frame_period_ns(self) -> u64 {
        1_000_000_000 / u64::from(self.hz())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdatBitDepth {
    Bit16,
    Bit20,
    Bit24,
}

impl AdatBitDepth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Bit16 => 16,
            Self::Bit20 => 20,
            Self::Bit24 => 24,
        }
    }

    pub fn clamp_sample(self, value: i32) -> i32 {
        let (min_val, max_val) = match self {
            Self::Bit16 => (MIN_SAMPLE_16BIT, MAX_SAMPLE_16BIT),
            Self::Bit20 => (MIN_SAMPLE_20BIT, MAX_SAMPLE_20BIT),
            Self::Bit24 => (MIN_SAMPLE_24BIT, MAX_SAMPLE_24BIT),
        };
        value.clamp(min_val, max_val)
    }

    pub fn is_sample_in_range(self, value: i32) -> bool {
        self.clamp_sample(value) == value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmuxMappingOrder {
    InterleavedContiguous,
    SplitBankPair,
}

impl SmuxMappingOrder {
    pub fn physical_sub_channels(
        self,
        speed: AdatSpeedMode,
        local_ch: u8,
    ) -> Result<Vec<u8>, AdatSmuxError> {
        let cap = speed.channels_per_port();
        if local_ch >= cap {
            return Err(AdatSmuxError::LocalChannelOutOfRange {
                channel: local_ch,
                capacity: cap,
            });
        }
        let slots = match (self, speed) {
            (_, AdatSpeedMode::SingleSpeed) => vec![local_ch],
            (Self::InterleavedContiguous, AdatSpeedMode::DoubleSpeed) => {
                let base = local_ch * 2;
                vec![base, base + 1]
            }
            (Self::SplitBankPair, AdatSpeedMode::DoubleSpeed) => {
                vec![local_ch, local_ch + 4]
            }
            (Self::InterleavedContiguous, AdatSpeedMode::QuadSpeed) => {
                let base = local_ch * 4;
                vec![base, base + 1, base + 2, base + 3]
            }
            (Self::SplitBankPair, AdatSpeedMode::QuadSpeed) => {
                vec![local_ch, local_ch + 2, local_ch + 4, local_ch + 6]
            }
        };
        Ok(slots)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdatClockSource {
    Internal,
    OpticalPort(u8),
    WordClockBnc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysicalSlot {
    pub port: u8,
    pub sub_channel: u8,
}

impl PhysicalSlot {
    pub fn new(port: u8, sub_channel: u8) -> Result<Self, AdatSmuxError> {
        if sub_channel >= PHYSICAL_CHANNELS_PER_PORT {
            return Err(AdatSmuxError::SubChannelOutOfRange { port, sub_channel });
        }
        Ok(Self { port, sub_channel })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpticalPortDescriptor {
    pub port_id: u8,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalChannelMapping {
    pub logical_channel: u16,
    pub label: String,
    pub port_id: u8,
    pub slots: Vec<PhysicalSlot>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdatSmuxMapSummary {
    pub sample_rate: AdatSampleRate,
    pub speed_mode: AdatSpeedMode,
    pub bit_depth: AdatBitDepth,
    pub clock_source: AdatClockSource,
    pub port_count: usize,
    pub enabled_port_count: usize,
    pub total_physical_slots: usize,
    pub mapped_physical_slots: usize,
    pub unused_physical_slots: usize,
    pub logical_channel_count: usize,
    pub active_logical_channel_count: usize,
    pub total_nominal_bitrate_bps: u64,
    pub effective_audio_payload_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdatRerateReport {
    pub from_rate: AdatSampleRate,
    pub to_rate: AdatSampleRate,
    pub old_capacity: usize,
    pub new_capacity: usize,
    pub preserved_channels: Vec<u16>,
    pub dropped_channels: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdatSmuxError {
    UnsupportedSampleRate(u32),
    EmptyPortList,
    PortCountExceeded {
        actual: usize,
        limit: usize,
    },
    DuplicatePortId(u8),
    UnregisteredPort(u8),
    ClockSourcePortMissing(u8),
    SubChannelOutOfRange {
        port: u8,
        sub_channel: u8,
    },
    LocalChannelOutOfRange {
        channel: u8,
        capacity: u8,
    },
    DuplicateLogicalChannel(u16),
    DuplicatePhysicalSlot {
        port: u8,
        sub_channel: u8,
        existing_channel: u16,
        new_channel: u16,
    },
    InvalidSlotCount {
        logical_channel: u16,
        expected: usize,
        actual: usize,
    },
    CrossPortSlotSpan {
        logical_channel: u16,
        expected_port: u8,
        actual_port: u8,
    },
    MissingLogicalChannel(u16),
    MissingOpticalFrame(u8),
    SampleOutOfRange {
        logical_channel: u16,
        value: i32,
        bit_depth: u8,
    },
}

impl fmt::Display for AdatSmuxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate(hz) => {
                write!(f, "不支持的 ADAT 采样率：{} Hz", hz)
            }
            Self::EmptyPortList => write!(f, "光纤端口列表不能为空"),
            Self::PortCountExceeded { actual, limit } => {
                write!(f, "光纤端口数量 {} 超过上限 {}", actual, limit)
            }
            Self::DuplicatePortId(port) => {
                write!(f, "检测到重复的光纤端口编号：{}", port)
            }
            Self::UnregisteredPort(port) => {
                write!(f, "引用了未注册的光纤端口：{}", port)
            }
            Self::ClockSourcePortMissing(port) => {
                write!(f, "时钟源指向的光纤端口 {} 未注册或未启用", port)
            }
            Self::SubChannelOutOfRange { port, sub_channel } => {
                write!(
                    f,
                    "端口 {} 的物理子通道编号 {} 越界（有效范围 0..7）",
                    port, sub_channel
                )
            }
            Self::LocalChannelOutOfRange { channel, capacity } => {
                write!(
                    f,
                    "端口内逻辑通道编号 {} 越界（当前倍速容量为 {}）",
                    channel, capacity
                )
            }
            Self::DuplicateLogicalChannel(ch) => {
                write!(f, "检测到重复的逻辑通道编号：{}", ch)
            }
            Self::DuplicatePhysicalSlot {
                port,
                sub_channel,
                existing_channel,
                new_channel,
            } => {
                write!(
                    f,
                    "物理槽位 (端口 {}, 子通道 {}) 冲突：已被逻辑通道 {} 占用，无法分配给 {}",
                    port, sub_channel, existing_channel, new_channel
                )
            }
            Self::InvalidSlotCount {
                logical_channel,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "逻辑通道 {} 的 S/MUX 槽位数量无效：期望 {}，实际 {}",
                    logical_channel, expected, actual
                )
            }
            Self::CrossPortSlotSpan {
                logical_channel,
                expected_port,
                actual_port,
            } => {
                write!(
                    f,
                    "逻辑通道 {} 的 S/MUX 槽位禁止跨端口映射：主端口 {}，实际端口 {}",
                    logical_channel, expected_port, actual_port
                )
            }
            Self::MissingLogicalChannel(ch) => {
                write!(f, "输入采样帧缺少逻辑通道：{}", ch)
            }
            Self::MissingOpticalFrame(port) => {
                write!(f, "输入光纤帧缺少端口：{}", port)
            }
            Self::SampleOutOfRange {
                logical_channel,
                value,
                bit_depth,
            } => {
                write!(
                    f,
                    "逻辑通道 {} 的采样值 {} 超出 {} 位量化范围",
                    logical_channel, value, bit_depth
                )
            }
        }
    }
}

impl std::error::Error for AdatSmuxError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdatSmuxChannelMapSpec {
    sample_rate: AdatSampleRate,
    bit_depth: AdatBitDepth,
    clock_source: AdatClockSource,
    order: SmuxMappingOrder,
    ports: BTreeMap<u8, OpticalPortDescriptor>,
    logical_to_physical: BTreeMap<u16, LogicalChannelMapping>,
    physical_to_logical: BTreeMap<(u8, u8), u16>,
}

impl AdatSmuxChannelMapSpec {
    pub fn build_standard(
        port_count: usize,
        sample_rate: AdatSampleRate,
        order: SmuxMappingOrder,
        bit_depth: AdatBitDepth,
        clock_source: AdatClockSource,
    ) -> Result<Self, AdatSmuxError> {
        if port_count == 0 {
            return Err(AdatSmuxError::EmptyPortList);
        }
        if port_count > MAX_OPTICAL_PORTS {
            return Err(AdatSmuxError::PortCountExceeded {
                actual: port_count,
                limit: MAX_OPTICAL_PORTS,
            });
        }
        let mut ports = Vec::with_capacity(port_count);
        let mut mappings = Vec::new();
        let speed = sample_rate.speed_mode();
        let ch_per_port = speed.channels_per_port();
        let mut next_logical: u16 = 0;

        for p_idx in 0..port_count {
            let port_id = p_idx as u8;
            ports.push(OpticalPortDescriptor {
                port_id,
                name: format!("ADAT-{}", port_id + 1),
                enabled: true,
            });
            for local_ch in 0..ch_per_port {
                let sub_channels = order.physical_sub_channels(speed, local_ch)?;
                let mut slots = Vec::with_capacity(sub_channels.len());
                for sub in sub_channels {
                    slots.push(PhysicalSlot::new(port_id, sub)?);
                }
                mappings.push(LogicalChannelMapping {
                    logical_channel: next_logical,
                    label: format!("ADAT-{}-CH{}", port_id + 1, local_ch + 1),
                    port_id,
                    slots,
                    active: true,
                });
                next_logical = next_logical.saturating_add(1);
            }
        }

        Self::from_parts(sample_rate, bit_depth, clock_source, order, ports, mappings)
    }

    pub fn from_parts(
        sample_rate: AdatSampleRate,
        bit_depth: AdatBitDepth,
        clock_source: AdatClockSource,
        order: SmuxMappingOrder,
        ports: Vec<OpticalPortDescriptor>,
        mappings: Vec<LogicalChannelMapping>,
    ) -> Result<Self, AdatSmuxError> {
        if ports.is_empty() {
            return Err(AdatSmuxError::EmptyPortList);
        }
        if ports.len() > MAX_OPTICAL_PORTS {
            return Err(AdatSmuxError::PortCountExceeded {
                actual: ports.len(),
                limit: MAX_OPTICAL_PORTS,
            });
        }

        let mut port_map = BTreeMap::new();
        for port in ports {
            if port_map.contains_key(&port.port_id) {
                return Err(AdatSmuxError::DuplicatePortId(port.port_id));
            }
            port_map.insert(port.port_id, port);
        }

        if let AdatClockSource::OpticalPort(clock_port) = clock_source {
            match port_map.get(&clock_port) {
                Some(desc) if desc.enabled => {}
                _ => return Err(AdatSmuxError::ClockSourcePortMissing(clock_port)),
            }
        }

        let expected_slots = usize::from(sample_rate.physical_slots_per_channel());
        let mut logical_to_physical = BTreeMap::new();
        let mut physical_to_logical = BTreeMap::new();

        for mapping in mappings {
            if !port_map.contains_key(&mapping.port_id) {
                return Err(AdatSmuxError::UnregisteredPort(mapping.port_id));
            }
            if logical_to_physical.contains_key(&mapping.logical_channel) {
                return Err(AdatSmuxError::DuplicateLogicalChannel(
                    mapping.logical_channel,
                ));
            }
            if mapping.slots.len() != expected_slots {
                return Err(AdatSmuxError::InvalidSlotCount {
                    logical_channel: mapping.logical_channel,
                    expected: expected_slots,
                    actual: mapping.slots.len(),
                });
            }
            for slot in &mapping.slots {
                if slot.port != mapping.port_id {
                    return Err(AdatSmuxError::CrossPortSlotSpan {
                        logical_channel: mapping.logical_channel,
                        expected_port: mapping.port_id,
                        actual_port: slot.port,
                    });
                }
                if slot.sub_channel >= PHYSICAL_CHANNELS_PER_PORT {
                    return Err(AdatSmuxError::SubChannelOutOfRange {
                        port: slot.port,
                        sub_channel: slot.sub_channel,
                    });
                }
                let key = (slot.port, slot.sub_channel);
                if let Some(&existing_ch) = physical_to_logical.get(&key) {
                    return Err(AdatSmuxError::DuplicatePhysicalSlot {
                        port: slot.port,
                        sub_channel: slot.sub_channel,
                        existing_channel: existing_ch,
                        new_channel: mapping.logical_channel,
                    });
                }
                physical_to_logical.insert(key, mapping.logical_channel);
            }
            logical_to_physical.insert(mapping.logical_channel, mapping);
        }

        Ok(Self {
            sample_rate,
            bit_depth,
            clock_source,
            order,
            ports: port_map,
            logical_to_physical,
            physical_to_logical,
        })
    }

    pub fn sample_rate(&self) -> AdatSampleRate {
        self.sample_rate
    }

    pub fn speed_mode(&self) -> AdatSpeedMode {
        self.sample_rate.speed_mode()
    }

    pub fn bit_depth(&self) -> AdatBitDepth {
        self.bit_depth
    }

    pub fn clock_source(&self) -> AdatClockSource {
        self.clock_source
    }

    pub fn mapping_order(&self) -> SmuxMappingOrder {
        self.order
    }

    pub fn lookup_logical(&self, logical_channel: u16) -> Option<&LogicalChannelMapping> {
        self.logical_to_physical.get(&logical_channel)
    }

    pub fn lookup_physical(&self, port_id: u8, sub_channel: u8) -> Option<u16> {
        self.physical_to_logical
            .get(&(port_id, sub_channel))
            .copied()
    }

    pub fn registered_ports(&self) -> BTreeSet<u8> {
        self.ports.keys().copied().collect()
    }

    pub fn set_channel_active(
        &mut self,
        logical_channel: u16,
        active: bool,
    ) -> Result<(), AdatSmuxError> {
        let entry = self
            .logical_to_physical
            .get_mut(&logical_channel)
            .ok_or(AdatSmuxError::MissingLogicalChannel(logical_channel))?;
        entry.active = active;
        Ok(())
    }

    pub fn summary(&self) -> AdatSmuxMapSummary {
        let port_count = self.ports.len();
        let enabled_port_count = self.ports.values().filter(|p| p.enabled).count();
        let total_physical_slots = port_count * usize::from(PHYSICAL_CHANNELS_PER_PORT);
        let mapped_physical_slots = self.physical_to_logical.len();
        let unused_physical_slots = total_physical_slots.saturating_sub(mapped_physical_slots);
        let logical_channel_count = self.logical_to_physical.len();
        let active_logical_channel_count = self
            .logical_to_physical
            .values()
            .filter(|m| m.active)
            .count();
        let total_nominal_bitrate_bps =
            self.sample_rate.nominal_port_bitrate_bps() * (enabled_port_count as u64);
        let effective_audio_payload_bps = (active_logical_channel_count as u64)
            * u64::from(self.sample_rate.hz())
            * u64::from(self.bit_depth.bits());

        AdatSmuxMapSummary {
            sample_rate: self.sample_rate,
            speed_mode: self.speed_mode(),
            bit_depth: self.bit_depth,
            clock_source: self.clock_source,
            port_count,
            enabled_port_count,
            total_physical_slots,
            mapped_physical_slots,
            unused_physical_slots,
            logical_channel_count,
            active_logical_channel_count,
            total_nominal_bitrate_bps,
            effective_audio_payload_bps,
        }
    }

    pub fn evaluate_rerate(&self, target_rate: AdatSampleRate) -> AdatRerateReport {
        let old_capacity =
            self.ports.len() * usize::from(self.sample_rate.channel_capacity_per_port());
        let new_capacity = self.ports.len() * usize::from(target_rate.channel_capacity_per_port());
        let mut preserved_channels = Vec::new();
        let mut dropped_channels = Vec::new();

        for (&ch, _) in &self.logical_to_physical {
            if usize::from(ch) < new_capacity {
                preserved_channels.push(ch);
            } else {
                dropped_channels.push(ch);
            }
        }

        AdatRerateReport {
            from_rate: self.sample_rate,
            to_rate: target_rate,
            old_capacity,
            new_capacity,
            preserved_channels,
            dropped_channels,
        }
    }

    pub fn pack_smux_frame(
        &self,
        logical_samples: &BTreeMap<u16, i32>,
    ) -> Result<BTreeMap<u8, [i32; 8]>, AdatSmuxError> {
        let mut optical_frames: BTreeMap<u8, [i32; 8]> = BTreeMap::new();
        for &port_id in self.ports.keys() {
            optical_frames.insert(port_id, [0; 8]);
        }

        for (&logical_ch, mapping) in &self.logical_to_physical {
            if !mapping.active {
                continue;
            }
            let &sample = logical_samples
                .get(&logical_ch)
                .ok_or(AdatSmuxError::MissingLogicalChannel(logical_ch))?;
            if !self.bit_depth.is_sample_in_range(sample) {
                return Err(AdatSmuxError::SampleOutOfRange {
                    logical_channel: logical_ch,
                    value: sample,
                    bit_depth: self.bit_depth.bits(),
                });
            }
            if let Some(frame) = optical_frames.get_mut(&mapping.port_id) {
                for slot in &mapping.slots {
                    frame[usize::from(slot.sub_channel)] = sample;
                }
            }
        }

        Ok(optical_frames)
    }

    pub fn unpack_smux_frame(
        &self,
        optical_frames: &BTreeMap<u8, [i32; 8]>,
    ) -> Result<BTreeMap<u16, i32>, AdatSmuxError> {
        let mut logical_samples = BTreeMap::new();

        for (&logical_ch, mapping) in &self.logical_to_physical {
            if !mapping.active {
                continue;
            }
            let frame = optical_frames
                .get(&mapping.port_id)
                .ok_or(AdatSmuxError::MissingOpticalFrame(mapping.port_id))?;
            if let Some(first_slot) = mapping.slots.first() {
                let sample = frame[usize::from(first_slot.sub_channel)];
                logical_samples.insert(logical_ch, self.bit_depth.clamp_sample(sample));
            }
        }

        Ok(logical_samples)
    }

    pub fn is_contiguous_logical_numbering(&self) -> bool {
        for (idx, &ch) in self.logical_to_physical.keys().enumerate() {
            if usize::from(ch) != idx {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
