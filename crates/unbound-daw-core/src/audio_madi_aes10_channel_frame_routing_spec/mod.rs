use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const AUDIO_24BIT_MIN: i32 = -8_388_608;
const AUDIO_24BIT_MAX: i32 = 8_388_607;
const AUDIO_24BIT_MASK: u32 = 0x00FF_FFFF;

const BIT_ACTIVE: u32 = 1 << 31;
const BIT_VALID: u32 = 1 << 30;
const BIT_USER: u32 = 1 << 29;
const BIT_CHANNEL_STATUS: u32 = 1 << 28;
const BIT_PARITY: u32 = 1 << 27;
const BIT_RESERVED_MASK: u32 = (1 << 26) | (1 << 25) | (1 << 24);

const SYMBOL_J: u8 = 0b11000;
const SYMBOL_K: u8 = 0b10001;
const SYNC_JK_10BIT: u16 = ((SYMBOL_J as u16) << 5) | (SYMBOL_K as u16);

const ENCODE_4B5B: [u8; 16] = [
    0b11110, 0b01001, 0b10100, 0b10101, 0b01010, 0b01011, 0b01110, 0b01111, 0b10010, 0b10011,
    0b10110, 0b10111, 0b11010, 0b11011, 0b11100, 0b11101,
];

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

pub fn sync_jk_pattern() -> u16 {
    SYNC_JK_10BIT
}

pub fn audio_24bit_bounds() -> (i32, i32) {
    (AUDIO_24BIT_MIN, AUDIO_24BIT_MAX)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiError {
    SampleOutOfRange {
        value: i32,
    },
    ReservedBitsNonZero {
        bits: u32,
    },
    InvalidParity {
        channel: usize,
        word: u32,
    },
    InvalidSymbol5b {
        symbol: u8,
        position: usize,
    },
    MissingSyncSymbol,
    CorruptedFrame {
        reason: String,
    },
    ChannelCountMismatch {
        required: usize,
        actual: usize,
    },
    ChannelOutOfBounds {
        channel: usize,
        limit: usize,
    },
    SubSampleOutOfBounds {
        sub_sample: usize,
        limit: usize,
    },
    UnsupportedModeCombination {
        sample_rate: MadiSampleRate,
        frame_mode: MadiFrameMode,
    },
    SampleRateSwitchDenied {
        from: MadiSampleRate,
        to: MadiSampleRate,
        active_routes: usize,
    },
    RouteConflict {
        destination: MadiPortEndpoint,
        existing_source: MadiPortEndpoint,
        incoming_source: MadiPortEndpoint,
    },
    LoopbackDetected {
        port_id: u16,
    },
    PortNotFound {
        port_id: u16,
    },
    InvalidClockTransition {
        from: MadiClockState,
        event: MadiClockEvent,
    },
    NoHealthyLinkAvailable {
        group_id: u16,
    },
}

impl fmt::Display for MadiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SampleOutOfRange { value } => {
                write!(f, "采样值 {value} 超出 24 位有符号音频字范围")
            }
            Self::ReservedBitsNonZero { bits } => {
                write!(f, "AES10 子帧保留位非零：0x{bits:08X}")
            }
            Self::InvalidParity { channel, word } => {
                write!(f, "通道 {channel} 偶校验失败，子帧字：0x{word:08X}")
            }
            Self::InvalidSymbol5b { symbol, position } => {
                write!(f, "位置 {position} 检测到非法 4B5B 符号：0b{symbol:05b}")
            }
            Self::MissingSyncSymbol => write!(f, "未检测到合法的 JK 前导同步符号"),
            Self::CorruptedFrame { reason } => write!(f, "MADI 帧损坏：{reason}"),
            Self::ChannelCountMismatch { required, actual } => {
                write!(f, "帧通道数不匹配：要求 {required}，实际 {actual}")
            }
            Self::ChannelOutOfBounds { channel, limit } => {
                write!(f, "通道索引 {channel} 越界，当前上限为 {limit}")
            }
            Self::SubSampleOutOfBounds { sub_sample, limit } => {
                write!(f, "子采样索引 {sub_sample} 越界，当前上限为 {limit}")
            }
            Self::UnsupportedModeCombination {
                sample_rate,
                frame_mode,
            } => write!(
                f,
                "不支持采样率 {:?} 与帧模式 {:?} 的组合",
                sample_rate, frame_mode
            ),
            Self::SampleRateSwitchDenied {
                from,
                to,
                active_routes,
            } => write!(
                f,
                "拒绝从 {:?} 切换至 {:?}：当前存在 {active_routes} 条活动路由",
                from, to
            ),
            Self::RouteConflict {
                destination,
                existing_source,
                incoming_source,
            } => write!(
                f,
                "目标端点端口 {} 通道 {} 发生冲突：已绑定端口 {} 通道 {}，拒绝来自端口 {} 通道 {} 的路由",
                destination.port_id,
                destination.channel,
                existing_source.port_id,
                existing_source.channel,
                incoming_source.port_id,
                incoming_source.channel
            ),
            Self::LoopbackDetected { port_id } => {
                write!(f, "检测到端口 {port_id} 存在环回路由")
            }
            Self::PortNotFound { port_id } => write!(f, "未找到 MADI 端口 {port_id}"),
            Self::InvalidClockTransition { from, event } => {
                write!(f, "锁相状态 {:?} 不允许执行事件 {:?}", from, event)
            }
            Self::NoHealthyLinkAvailable { group_id } => {
                write!(f, "冗余链路组 {group_id} 当前无可用健康链路")
            }
        }
    }
}

impl std::error::Error for MadiError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiChannelMode {
    Channels56,
    Channels64,
}

impl MadiChannelMode {
    pub fn base_channel_count(self) -> usize {
        match self {
            Self::Channels56 => 56,
            Self::Channels64 => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiSampleRate {
    Rate48k,
    Rate96k,
    Rate192k,
}

impl MadiSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Rate48k => 48_000,
            Self::Rate96k => 96_000,
            Self::Rate192k => 192_000,
        }
    }

    pub fn multiplier(self) -> usize {
        match self {
            Self::Rate48k => 1,
            Self::Rate96k => 2,
            Self::Rate192k => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFrameMode {
    Legacy48k,
    HighSpeed,
    Smux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiChannelCapacity {
    pub channel_mode: MadiChannelMode,
    pub sample_rate: MadiSampleRate,
    pub frame_mode: MadiFrameMode,
    pub physical_slots: usize,
    pub logical_channels: usize,
    pub sub_samples_per_channel: usize,
}

pub fn calculate_channel_capacity(
    channel_mode: MadiChannelMode,
    sample_rate: MadiSampleRate,
    frame_mode: MadiFrameMode,
) -> Result<MadiChannelCapacity, MadiError> {
    let valid = matches!(
        (sample_rate, frame_mode),
        (MadiSampleRate::Rate48k, MadiFrameMode::Legacy48k)
            | (MadiSampleRate::Rate96k, MadiFrameMode::HighSpeed)
            | (MadiSampleRate::Rate96k, MadiFrameMode::Smux)
            | (MadiSampleRate::Rate192k, MadiFrameMode::Smux)
            | (MadiSampleRate::Rate192k, MadiFrameMode::HighSpeed)
    );
    if !valid {
        return Err(MadiError::UnsupportedModeCombination {
            sample_rate,
            frame_mode,
        });
    }
    let physical_slots = channel_mode.base_channel_count();
    let multiplier = sample_rate.multiplier();
    let logical_channels = physical_slots / multiplier;
    Ok(MadiChannelCapacity {
        channel_mode,
        sample_rate,
        frame_mode,
        physical_slots,
        logical_channels,
        sub_samples_per_channel: multiplier,
    })
}

pub fn map_smux_to_physical_slot(
    capacity: &MadiChannelCapacity,
    logical_channel: usize,
    sub_sample: usize,
) -> Result<usize, MadiError> {
    if logical_channel >= capacity.logical_channels {
        return Err(MadiError::ChannelOutOfBounds {
            channel: logical_channel,
            limit: capacity.logical_channels,
        });
    }
    if sub_sample >= capacity.sub_samples_per_channel {
        return Err(MadiError::SubSampleOutOfBounds {
            sub_sample,
            limit: capacity.sub_samples_per_channel,
        });
    }
    Ok(logical_channel * capacity.sub_samples_per_channel + sub_sample)
}

pub fn map_physical_slot_to_smux(
    capacity: &MadiChannelCapacity,
    physical_slot: usize,
) -> Result<(usize, usize), MadiError> {
    if physical_slot >= capacity.physical_slots {
        return Err(MadiError::ChannelOutOfBounds {
            channel: physical_slot,
            limit: capacity.physical_slots,
        });
    }
    let m = capacity.sub_samples_per_channel;
    Ok((physical_slot / m, physical_slot % m))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiStatusBits {
    pub active: bool,
    pub valid: bool,
    pub user: bool,
    pub channel_status: bool,
}

impl Default for MadiStatusBits {
    fn default() -> Self {
        Self {
            active: true,
            valid: true,
            user: false,
            channel_status: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiSampleWord {
    pub audio_24bit: i32,
    pub status: MadiStatusBits,
}

impl MadiSampleWord {
    pub fn new(audio_24bit: i32, status: MadiStatusBits) -> Result<Self, MadiError> {
        if !(AUDIO_24BIT_MIN..=AUDIO_24BIT_MAX).contains(&audio_24bit) {
            return Err(MadiError::SampleOutOfRange { value: audio_24bit });
        }
        Ok(Self {
            audio_24bit,
            status,
        })
    }

    pub fn encode_subframe(self) -> Result<u32, MadiError> {
        if !(AUDIO_24BIT_MIN..=AUDIO_24BIT_MAX).contains(&self.audio_24bit) {
            return Err(MadiError::SampleOutOfRange {
                value: self.audio_24bit,
            });
        }
        let mut word = (self.audio_24bit as u32) & AUDIO_24BIT_MASK;
        if self.status.active {
            word |= BIT_ACTIVE;
        }
        if self.status.valid {
            word |= BIT_VALID;
        }
        if self.status.user {
            word |= BIT_USER;
        }
        if self.status.channel_status {
            word |= BIT_CHANNEL_STATUS;
        }
        if (word.count_ones() % 2) != 0 {
            word |= BIT_PARITY;
        }
        Ok(word)
    }

    pub fn decode_subframe(channel: usize, word: u32) -> Result<Self, MadiError> {
        let reserved = word & BIT_RESERVED_MASK;
        if reserved != 0 {
            return Err(MadiError::ReservedBitsNonZero { bits: reserved });
        }
        if (word.count_ones() % 2) != 0 {
            return Err(MadiError::InvalidParity { channel, word });
        }
        let raw_audio = word & AUDIO_24BIT_MASK;
        let audio_24bit = if (raw_audio & 0x0080_0000) != 0 {
            (raw_audio | 0xFF00_0000) as i32
        } else {
            raw_audio as i32
        };
        let status = MadiStatusBits {
            active: (word & BIT_ACTIVE) != 0,
            valid: (word & BIT_VALID) != 0,
            user: (word & BIT_USER) != 0,
            channel_status: (word & BIT_CHANNEL_STATUS) != 0,
        };
        Ok(Self {
            audio_24bit,
            status,
        })
    }
}

pub fn encode_4b5b_nibble(nibble: u8) -> u8 {
    ENCODE_4B5B[(nibble & 0x0F) as usize]
}

pub fn decode_4b5b_symbol(symbol: u8, position: usize) -> Result<u8, MadiError> {
    let masked = symbol & 0b1_1111;
    for (idx, candidate) in ENCODE_4B5B.iter().enumerate() {
        if *candidate == masked {
            return Ok(idx as u8);
        }
    }
    Err(MadiError::InvalidSymbol5b {
        symbol: masked,
        position,
    })
}

pub fn encode_nrzi(bits: &[bool], initial_level: bool) -> Vec<bool> {
    let mut out = Vec::with_capacity(bits.len());
    let mut level = initial_level;
    for &bit in bits {
        if bit {
            level = !level;
        }
        out.push(level);
    }
    out
}

pub fn decode_nrzi(line: &[bool], initial_level: bool) -> Vec<bool> {
    let mut out = Vec::with_capacity(line.len());
    let mut prev = initial_level;
    for &level in line {
        out.push(level != prev);
        prev = level;
    }
    out
}

fn push_bits_msb(out: &mut Vec<bool>, value: u16, width: usize) {
    for shift in (0..width).rev() {
        out.push(((value >> shift) & 1) != 0);
    }
}

fn read_bits_msb(bits: &[bool], offset: usize, width: usize) -> Result<u16, MadiError> {
    if offset + width > bits.len() {
        return Err(MadiError::CorruptedFrame {
            reason: format!(
                "位流长度不足：需要 {} 位，实际仅剩 {} 位",
                width,
                bits.len().saturating_sub(offset)
            ),
        });
    }
    let mut acc: u16 = 0;
    for i in 0..width {
        acc = (acc << 1) | u16::from(bits[offset + i]);
    }
    Ok(acc)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiFrame {
    pub mode: MadiChannelMode,
    pub sample_rate: MadiSampleRate,
    pub frame_mode: MadiFrameMode,
    pub sequence: u64,
    pub words: Vec<MadiSampleWord>,
}

impl MadiFrame {
    pub fn new(
        mode: MadiChannelMode,
        sample_rate: MadiSampleRate,
        frame_mode: MadiFrameMode,
        sequence: u64,
        words: Vec<MadiSampleWord>,
    ) -> Result<Self, MadiError> {
        let _ = calculate_channel_capacity(mode, sample_rate, frame_mode)?;
        let required = mode.base_channel_count();
        if words.len() != required {
            return Err(MadiError::ChannelCountMismatch {
                required,
                actual: words.len(),
            });
        }
        Ok(Self {
            mode,
            sample_rate,
            frame_mode,
            sequence,
            words,
        })
    }

    pub fn encode_wire_nrzi(&self, initial_level: bool) -> Result<Vec<bool>, MadiError> {
        let required = self.mode.base_channel_count();
        if self.words.len() != required {
            return Err(MadiError::ChannelCountMismatch {
                required,
                actual: self.words.len(),
            });
        }
        let mut raw_bits = Vec::with_capacity(10 + required * 40);
        push_bits_msb(&mut raw_bits, SYNC_JK_10BIT, 10);
        for word in &self.words {
            let subframe = word.encode_subframe()?;
            for shift in (0..8).rev() {
                let nibble = ((subframe >> (shift * 4)) & 0x0F) as u8;
                let sym = encode_4b5b_nibble(nibble);
                push_bits_msb(&mut raw_bits, sym as u16, 5);
            }
        }
        Ok(encode_nrzi(&raw_bits, initial_level))
    }

    pub fn decode_wire_nrzi(
        line: &[bool],
        initial_level: bool,
        mode: MadiChannelMode,
        sample_rate: MadiSampleRate,
        frame_mode: MadiFrameMode,
        sequence: u64,
    ) -> Result<Self, MadiError> {
        let _ = calculate_channel_capacity(mode, sample_rate, frame_mode)?;
        let raw_bits = decode_nrzi(line, initial_level);
        if raw_bits.len() < 10 {
            return Err(MadiError::MissingSyncSymbol);
        }
        let sync = read_bits_msb(&raw_bits, 0, 10)?;
        if sync != SYNC_JK_10BIT {
            return Err(MadiError::MissingSyncSymbol);
        }
        let target_channels = mode.base_channel_count();
        let target_bits = 10 + target_channels * 40;
        if raw_bits.len() != target_bits {
            return Err(MadiError::CorruptedFrame {
                reason: format!(
                    "位流长度与模式不符：要求 {target_bits} 位，实际 {} 位",
                    raw_bits.len()
                ),
            });
        }
        let mut words = Vec::with_capacity(target_channels);
        let mut offset = 10;
        let mut sym_pos = 0;
        for ch in 0..target_channels {
            let mut subframe: u32 = 0;
            for _ in 0..8 {
                let sym = read_bits_msb(&raw_bits, offset, 5)? as u8;
                let nibble = decode_4b5b_symbol(sym, sym_pos)?;
                subframe = (subframe << 4) | (nibble as u32);
                offset += 5;
                sym_pos += 1;
            }
            let word = MadiSampleWord::decode_subframe(ch, subframe)?;
            words.push(word);
        }
        Ok(Self {
            mode,
            sample_rate,
            frame_mode,
            sequence,
            words,
        })
    }
}

pub fn validate_sample_rate_switch(
    from: MadiSampleRate,
    to: MadiSampleRate,
    active_routes: usize,
) -> Result<(), MadiError> {
    if from != to && active_routes > 0 {
        return Err(MadiError::SampleRateSwitchDenied {
            from,
            to,
            active_routes,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiPortKind {
    Optical,
    Coaxial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiLinkRole {
    Primary,
    Backup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MadiPortEndpoint {
    pub port_id: u16,
    pub channel: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiClockState {
    Unlocked,
    Syncing,
    Locked,
    Holdover,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiClockEvent {
    DetectSignal,
    AcquireLock,
    SignalLost,
    RecoverLock,
    HardwareFault,
    Reset,
}

impl MadiClockState {
    pub fn transition(self, event: MadiClockEvent) -> Result<Self, MadiError> {
        let next = match (self, event) {
            (Self::Unlocked, MadiClockEvent::DetectSignal) => Self::Syncing,
            (Self::Syncing, MadiClockEvent::AcquireLock) => Self::Locked,
            (Self::Syncing, MadiClockEvent::SignalLost) => Self::Unlocked,
            (Self::Locked, MadiClockEvent::SignalLost) => Self::Holdover,
            (Self::Holdover, MadiClockEvent::RecoverLock) => Self::Locked,
            (Self::Holdover, MadiClockEvent::SignalLost) => Self::Unlocked,
            (_, MadiClockEvent::HardwareFault) => Self::Fault,
            (Self::Fault, MadiClockEvent::Reset) => Self::Unlocked,
            (Self::Unlocked, MadiClockEvent::Reset) => Self::Unlocked,
            _ => {
                return Err(MadiError::InvalidClockTransition { from: self, event });
            }
        };
        Ok(next)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiPortState {
    pub port_id: u16,
    pub kind: MadiPortKind,
    pub channel_mode: MadiChannelMode,
    pub sample_rate: MadiSampleRate,
    pub frame_mode: MadiFrameMode,
    pub redundancy_group: Option<(u16, MadiLinkRole)>,
    pub clock_state: MadiClockState,
    pub parity_errors: u64,
    pub corrupted_frames: u64,
    pub frames_processed: u64,
}

impl MadiPortState {
    pub fn new(
        port_id: u16,
        kind: MadiPortKind,
        channel_mode: MadiChannelMode,
        sample_rate: MadiSampleRate,
        frame_mode: MadiFrameMode,
    ) -> Result<Self, MadiError> {
        let _ = calculate_channel_capacity(channel_mode, sample_rate, frame_mode)?;
        Ok(Self {
            port_id,
            kind,
            channel_mode,
            sample_rate,
            frame_mode,
            redundancy_group: None,
            clock_state: MadiClockState::Unlocked,
            parity_errors: 0,
            corrupted_frames: 0,
            frames_processed: 0,
        })
    }

    pub fn is_healthy(&self) -> bool {
        matches!(
            self.clock_state,
            MadiClockState::Locked | MadiClockState::Holdover
        )
    }

    pub fn apply_clock_event(
        &mut self,
        event: MadiClockEvent,
    ) -> Result<MadiClockState, MadiError> {
        let next = self.clock_state.transition(event)?;
        self.clock_state = next;
        Ok(next)
    }

    pub fn record_decode_result(&mut self, err: Option<&MadiError>) {
        self.frames_processed += 1;
        match err {
            None => {}
            Some(MadiError::InvalidParity { .. }) => {
                self.parity_errors += 1;
            }
            Some(MadiError::CorruptedFrame { .. })
            | Some(MadiError::MissingSyncSymbol)
            | Some(MadiError::InvalidSymbol5b { .. })
            | Some(MadiError::ReservedBitsNonZero { .. }) => {
                self.corrupted_frames += 1;
            }
            Some(_) => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiRoutingMatrix {
    ports: BTreeMap<u16, MadiPortState>,
    routes_by_dest: BTreeMap<MadiPortEndpoint, MadiPortEndpoint>,
}

impl Default for MadiRoutingMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl MadiRoutingMatrix {
    pub fn new() -> Self {
        Self {
            ports: BTreeMap::new(),
            routes_by_dest: BTreeMap::new(),
        }
    }

    pub fn register_port(&mut self, port: MadiPortState) {
        self.ports.insert(port.port_id, port);
    }

    pub fn port(&self, port_id: u16) -> Option<&MadiPortState> {
        self.ports.get(&port_id)
    }

    pub fn port_mut(&mut self, port_id: u16) -> Option<&mut MadiPortState> {
        self.ports.get_mut(&port_id)
    }

    pub fn route_count(&self) -> usize {
        self.routes_by_dest.len()
    }

    fn validate_endpoint(&self, endpoint: MadiPortEndpoint) -> Result<(), MadiError> {
        let port = self
            .ports
            .get(&endpoint.port_id)
            .ok_or(MadiError::PortNotFound {
                port_id: endpoint.port_id,
            })?;
        let capacity =
            calculate_channel_capacity(port.channel_mode, port.sample_rate, port.frame_mode)?;
        if endpoint.channel >= capacity.logical_channels {
            return Err(MadiError::ChannelOutOfBounds {
                channel: endpoint.channel,
                limit: capacity.logical_channels,
            });
        }
        Ok(())
    }

    fn has_port_cycle(&self, src_port: u16, dst_port: u16) -> bool {
        if src_port == dst_port {
            return true;
        }
        let mut adj: BTreeMap<u16, BTreeSet<u16>> = BTreeMap::new();
        for (dst, src) in &self.routes_by_dest {
            adj.entry(src.port_id).or_default().insert(dst.port_id);
        }
        adj.entry(src_port).or_default().insert(dst_port);

        let mut stack = vec![dst_port];
        let mut visited = BTreeSet::new();
        while let Some(node) = stack.pop() {
            if node == src_port {
                return true;
            }
            if !visited.insert(node) {
                continue;
            }
            if let Some(next_nodes) = adj.get(&node) {
                for next in next_nodes {
                    stack.push(*next);
                }
            }
        }
        false
    }

    pub fn add_route(
        &mut self,
        source: MadiPortEndpoint,
        destination: MadiPortEndpoint,
    ) -> Result<(), MadiError> {
        self.validate_endpoint(source)?;
        self.validate_endpoint(destination)?;
        if self.has_port_cycle(source.port_id, destination.port_id) {
            return Err(MadiError::LoopbackDetected {
                port_id: destination.port_id,
            });
        }
        if let Some(existing) = self.routes_by_dest.get(&destination) {
            if *existing != source {
                return Err(MadiError::RouteConflict {
                    destination,
                    existing_source: *existing,
                    incoming_source: source,
                });
            }
            return Ok(());
        }
        self.routes_by_dest.insert(destination, source);
        Ok(())
    }

    pub fn add_bidirectional_pair(
        &mut self,
        a: MadiPortEndpoint,
        b: MadiPortEndpoint,
    ) -> Result<(), MadiError> {
        self.validate_endpoint(a)?;
        self.validate_endpoint(b)?;
        if a.port_id == b.port_id {
            return Err(MadiError::LoopbackDetected { port_id: a.port_id });
        }
        if let Some(existing) = self.routes_by_dest.get(&b) {
            if *existing != a {
                return Err(MadiError::RouteConflict {
                    destination: b,
                    existing_source: *existing,
                    incoming_source: a,
                });
            }
        }
        if let Some(existing) = self.routes_by_dest.get(&a) {
            if *existing != b {
                return Err(MadiError::RouteConflict {
                    destination: a,
                    existing_source: *existing,
                    incoming_source: b,
                });
            }
        }
        self.routes_by_dest.insert(b, a);
        self.routes_by_dest.insert(a, b);
        Ok(())
    }

    pub fn remove_route(&mut self, destination: MadiPortEndpoint) -> Option<MadiPortEndpoint> {
        self.routes_by_dest.remove(&destination)
    }

    pub fn source_for(&self, destination: MadiPortEndpoint) -> Option<MadiPortEndpoint> {
        self.routes_by_dest.get(&destination).copied()
    }

    pub fn select_active_redundant_port(&self, group_id: u16) -> Result<u16, MadiError> {
        let mut primary: Option<&MadiPortState> = None;
        let mut backup: Option<&MadiPortState> = None;
        for port in self.ports.values() {
            if let Some((gid, role)) = port.redundancy_group {
                if gid == group_id {
                    match role {
                        MadiLinkRole::Primary => primary = Some(port),
                        MadiLinkRole::Backup => backup = Some(port),
                    }
                }
            }
        }
        if let Some(p) = primary {
            if p.is_healthy() {
                return Ok(p.port_id);
            }
        }
        if let Some(b) = backup {
            if b.is_healthy() {
                return Ok(b.port_id);
            }
        }
        Err(MadiError::NoHealthyLinkAvailable { group_id })
    }

    pub fn switch_port_sample_rate(
        &mut self,
        port_id: u16,
        target_rate: MadiSampleRate,
        target_frame_mode: MadiFrameMode,
    ) -> Result<MadiChannelCapacity, MadiError> {
        let active_routes = self
            .routes_by_dest
            .iter()
            .filter(|(dst, src)| dst.port_id == port_id || src.port_id == port_id)
            .count();
        let port = self
            .ports
            .get_mut(&port_id)
            .ok_or(MadiError::PortNotFound { port_id })?;
        validate_sample_rate_switch(port.sample_rate, target_rate, active_routes)?;
        let cap = calculate_channel_capacity(port.channel_mode, target_rate, target_frame_mode)?;
        port.sample_rate = target_rate;
        port.frame_mode = target_frame_mode;
        Ok(cap)
    }

    pub fn audit_health(&self) -> MadiLinkHealthReport {
        let mut port_summaries = BTreeMap::new();
        let mut total_parity_errors = 0u64;
        let mut total_corrupted_frames = 0u64;
        let mut healthy_ports = 0usize;

        for (port_id, port) in &self.ports {
            total_parity_errors = total_parity_errors.saturating_add(port.parity_errors);
            total_corrupted_frames = total_corrupted_frames.saturating_add(port.corrupted_frames);
            if port.is_healthy() {
                healthy_ports += 1;
            }
            port_summaries.insert(
                *port_id,
                MadiPortHealthSummary {
                    port_id: *port_id,
                    clock_state: port.clock_state,
                    parity_errors: port.parity_errors,
                    corrupted_frames: port.corrupted_frames,
                    frames_processed: port.frames_processed,
                    healthy: port.is_healthy(),
                },
            );
        }

        let digest_fnv1a64 = compute_report_digest(
            &port_summaries,
            &self.routes_by_dest,
            total_parity_errors,
            total_corrupted_frames,
        );

        MadiLinkHealthReport {
            total_ports: self.ports.len(),
            healthy_ports,
            total_routes: self.routes_by_dest.len(),
            total_parity_errors,
            total_corrupted_frames,
            port_summaries,
            digest_fnv1a64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiPortHealthSummary {
    pub port_id: u16,
    pub clock_state: MadiClockState,
    pub parity_errors: u64,
    pub corrupted_frames: u64,
    pub frames_processed: u64,
    pub healthy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiLinkHealthReport {
    pub total_ports: usize,
    pub healthy_ports: usize,
    pub total_routes: usize,
    pub total_parity_errors: u64,
    pub total_corrupted_frames: u64,
    pub port_summaries: BTreeMap<u16, MadiPortHealthSummary>,
    pub digest_fnv1a64: u64,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_report_digest(
    ports: &BTreeMap<u16, MadiPortHealthSummary>,
    routes: &BTreeMap<MadiPortEndpoint, MadiPortEndpoint>,
    total_parity_errors: u64,
    total_corrupted_frames: u64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, &total_parity_errors.to_le_bytes());
    hash = fnv1a_update(hash, &total_corrupted_frames.to_le_bytes());
    for (id, summary) in ports {
        hash = fnv1a_update(hash, &id.to_le_bytes());
        let state_tag: u8 = match summary.clock_state {
            MadiClockState::Unlocked => 0,
            MadiClockState::Syncing => 1,
            MadiClockState::Locked => 2,
            MadiClockState::Holdover => 3,
            MadiClockState::Fault => 4,
        };
        hash = fnv1a_update(hash, &[state_tag, u8::from(summary.healthy)]);
        hash = fnv1a_update(hash, &summary.parity_errors.to_le_bytes());
        hash = fnv1a_update(hash, &summary.corrupted_frames.to_le_bytes());
        hash = fnv1a_update(hash, &summary.frames_processed.to_le_bytes());
    }
    for (dst, src) in routes {
        hash = fnv1a_update(hash, &dst.port_id.to_le_bytes());
        hash = fnv1a_update(hash, &(dst.channel as u64).to_le_bytes());
        hash = fnv1a_update(hash, &src.port_id.to_le_bytes());
        hash = fnv1a_update(hash, &(src.channel as u64).to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
