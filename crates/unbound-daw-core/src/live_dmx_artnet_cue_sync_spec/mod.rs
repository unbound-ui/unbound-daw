use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DMX_CHANNEL_COUNT: usize = 512;
const DMX_MAX_REFRESH_HZ: u32 = 44;
const ARTNET_UDP_PORT: u16 = 6454;
const ARTNET_PROTOCOL_VERSION: u16 = 14;
const ARTNET_OPCODE_DMX: u16 = 0x5000;
const ARTNET_OPCODE_SYNC: u16 = 0x5200;
const ARTNET_HEADER_ID: &[u8; 8] = b"Art-Net\0";
const ARTNET_DMX_HEADER_LEN: usize = 18;
const ARTNET_SYNC_PACKET_LEN: usize = 14;
const ARTNET_MAX_NET: u8 = 127;
const ARTNET_MAX_SUBNET: u8 = 15;
const ARTNET_MAX_UNIVERSE: u8 = 15;
const ARTNET_MAX_PORT_ADDRESS: u16 = 0x7FFF;
const DEFAULT_SYNC_TOLERANCE_US: u64 = 2_000;
const DEFAULT_RESYNC_THRESHOLD_US: u64 = 20_000;

pub fn dmx_channel_count() -> usize {
    DMX_CHANNEL_COUNT
}

pub fn dmx_max_refresh_hz() -> u32 {
    DMX_MAX_REFRESH_HZ
}

pub fn artnet_udp_port() -> u16 {
    ARTNET_UDP_PORT
}

pub fn artnet_protocol_version() -> u16 {
    ARTNET_PROTOCOL_VERSION
}

pub fn default_sync_tolerance_us() -> u64 {
    DEFAULT_SYNC_TOLERANCE_US
}

pub fn default_resync_threshold_us() -> u64 {
    DEFAULT_RESYNC_THRESHOLD_US
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueSyncError {
    InvalidArtNetNet(u8),
    InvalidArtNetSubNet(u8),
    InvalidArtNetUniverse(u8),
    InvalidPortAddress(u16),
    InvalidDmxChannel(u16),
    InvalidDmxRange {
        start: u16,
        count: u16,
    },
    DuplicateDmxChannel {
        cue_id: u32,
        channel: u16,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u8,
    },
    InvalidDropFrameTimecode {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidCueName(u32),
    DuplicateCueId(u32),
    InvalidMidiField {
        field: &'static str,
        value: u8,
    },
    InvalidBeatGrid {
        beat: u8,
        tick: u16,
    },
    InvalidFadeProgress(u16),
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidArtNetHeader,
    UnsupportedArtNetOpCode(u16),
    UnsupportedProtocolVersion(u16),
    InvalidDmxDataLength(usize),
    UniverseMismatch,
}

impl fmt::Display for CueSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArtNetNet(v) => write!(f, "Art-Net 网络号超出范围（0..=127）：{v}"),
            Self::InvalidArtNetSubNet(v) => write!(f, "Art-Net 子网号超出范围（0..=15）：{v}"),
            Self::InvalidArtNetUniverse(v) => write!(f, "Art-Net 宇宙号超出范围（0..=15）：{v}"),
            Self::InvalidPortAddress(v) => write!(f, "Art-Net 端口地址超出 15 位范围：{v}"),
            Self::InvalidDmxChannel(v) => write!(f, "DMX512 通道号超出范围（1..=512）：{v}"),
            Self::InvalidDmxRange { start, count } => {
                write!(f, "DMX512 通道区间无效：起始 {start}，数量 {count}")
            }
            Self::DuplicateDmxChannel { cue_id, channel } => {
                write!(f, "灯光场景 {cue_id} 存在重复的 DMX512 通道：{channel}")
            }
            Self::InvalidTimecodeField { field, value } => {
                write!(f, "时间码字段无效：{field} = {value}")
            }
            Self::InvalidDropFrameTimecode {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "丢帧时间码（29.97 DF）非法跳帧点：{minutes:02}:{seconds:02};{frames:02}"
                )
            }
            Self::InvalidCueName(id) => write!(f, "灯光场景 {id} 的名称不能为空"),
            Self::DuplicateCueId(id) => write!(f, "存在重复的灯光场景编号：{id}"),
            Self::InvalidMidiField { field, value } => {
                write!(f, "MIDI 触发字段无效：{field} = {value}")
            }
            Self::InvalidBeatGrid { beat, tick } => {
                write!(f, "节拍网格触发参数无效：拍号 {beat}，细分刻 {tick}")
            }
            Self::InvalidFadeProgress(v) => {
                write!(f, "渐变进度千分比超出范围（0..=1000）：{v}")
            }
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "Art-Net 数据包长度不足：需要至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidArtNetHeader => write!(f, "Art-Net 数据包协议头签名无效"),
            Self::UnsupportedArtNetOpCode(op) => {
                write!(f, "不支持的 Art-Net 操作码：0x{op:04X}")
            }
            Self::UnsupportedProtocolVersion(ver) => {
                write!(f, "不支持的 Art-Net 协议版本：{ver}")
            }
            Self::InvalidDmxDataLength(len) => {
                write!(f, "Art-Net DMX 数据长度无效（需为 2..=512 的偶数）：{len}")
            }
            Self::UniverseMismatch => write!(f, "灯光场景与目标 Art-Net 宇宙地址不匹配"),
        }
    }
}

impl Error for CueSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl TimecodeRate {
    pub fn max_frames_per_sec(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn frame_duration_us(self) -> u64 {
        match self {
            Self::Fps24 => 41_667,
            Self::Fps25 => 40_000,
            Self::Fps2997Drop => 33_367,
            Self::Fps30 => 33_333,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: TimecodeRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: TimecodeRate,
    ) -> Result<Self, CueSyncError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), CueSyncError> {
        if self.hours > 23 {
            return Err(CueSyncError::InvalidTimecodeField {
                field: "小时",
                value: self.hours,
            });
        }
        if self.minutes > 59 {
            return Err(CueSyncError::InvalidTimecodeField {
                field: "分钟",
                value: self.minutes,
            });
        }
        if self.seconds > 59 {
            return Err(CueSyncError::InvalidTimecodeField {
                field: "秒",
                value: self.seconds,
            });
        }
        if self.frames >= self.rate.max_frames_per_sec() {
            return Err(CueSyncError::InvalidTimecodeField {
                field: "帧",
                value: self.frames,
            });
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && self.minutes % 10 != 0
            && self.frames < 2
        {
            return Err(CueSyncError::InvalidDropFrameTimecode {
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, CueSyncError> {
        self.validate()?;
        let fps = u64::from(self.rate.max_frames_per_sec());
        let hours = u64::from(self.hours);
        let minutes = u64::from(self.minutes);
        let seconds = u64::from(self.seconds);
        let frames = u64::from(self.frames);
        let raw = ((hours * 3600) + (minutes * 60) + seconds) * fps + frames;
        if self.rate.is_drop_frame() {
            let total_minutes = hours * 60 + minutes;
            let dropped = 2 * (total_minutes - total_minutes / 10);
            Ok(raw.saturating_sub(dropped))
        } else {
            Ok(raw)
        }
    }

    pub fn from_total_frames(total: u64, rate: TimecodeRate) -> Result<Self, CueSyncError> {
        let fps = u64::from(rate.max_frames_per_sec());
        let adjusted = if rate.is_drop_frame() {
            let frames_per_10_min = 17_982u64;
            let frames_per_min = 1_798u64;
            let d = total / frames_per_10_min;
            let m = total % frames_per_10_min;
            let added = if m < 2 {
                18 * d
            } else {
                18 * d + 2 * ((m - 2) / frames_per_min)
            };
            total.saturating_add(added)
        } else {
            total
        };
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn to_microseconds(&self) -> Result<u64, CueSyncError> {
        let total_frames = self.to_total_frames()?;
        match self.rate {
            TimecodeRate::Fps2997Drop => Ok(total_frames * 1_001_000 / 30),
            _ => Ok(total_frames * 1_000_000 / u64::from(self.rate.max_frames_per_sec())),
        }
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtNetAddress {
    pub net: u8,
    pub subnet: u8,
    pub universe: u8,
}

impl ArtNetAddress {
    pub fn new(net: u8, subnet: u8, universe: u8) -> Result<Self, CueSyncError> {
        if net > ARTNET_MAX_NET {
            return Err(CueSyncError::InvalidArtNetNet(net));
        }
        if subnet > ARTNET_MAX_SUBNET {
            return Err(CueSyncError::InvalidArtNetSubNet(subnet));
        }
        if universe > ARTNET_MAX_UNIVERSE {
            return Err(CueSyncError::InvalidArtNetUniverse(universe));
        }
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn port_address(&self) -> u16 {
        (u16::from(self.net) << 8) | (u16::from(self.subnet) << 4) | u16::from(self.universe)
    }

    pub fn from_port_address(addr: u16) -> Result<Self, CueSyncError> {
        if addr > ARTNET_MAX_PORT_ADDRESS {
            return Err(CueSyncError::InvalidPortAddress(addr));
        }
        let net = ((addr >> 8) & 0x7F) as u8;
        let subnet = ((addr >> 4) & 0x0F) as u8;
        let universe = (addr & 0x0F) as u8;
        Self::new(net, subnet, universe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxChannelRange {
    pub start: u16,
    pub count: u16,
}

impl DmxChannelRange {
    pub fn new(start: u16, count: u16) -> Result<Self, CueSyncError> {
        if start == 0 || count == 0 || start.saturating_add(count).saturating_sub(1) > 512 {
            return Err(CueSyncError::InvalidDmxRange { start, count });
        }
        Ok(Self { start, count })
    }

    pub fn end_inclusive(&self) -> u16 {
        self.start + self.count - 1
    }

    pub fn contains(&self, channel: u16) -> bool {
        channel >= self.start && channel <= self.end_inclusive()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start <= other.end_inclusive() && other.start <= self.end_inclusive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmxFadeCurve {
    Linear,
    QuadraticIn,
    QuadraticOut,
    SCurve,
    SnapStart,
    SnapEnd,
}

impl DmxFadeCurve {
    pub fn apply(self, progress_permille: u16) -> Result<u16, CueSyncError> {
        if progress_permille > 1000 {
            return Err(CueSyncError::InvalidFadeProgress(progress_permille));
        }
        let p = u32::from(progress_permille);
        let mapped = match self {
            Self::Linear => p,
            Self::QuadraticIn => (p * p) / 1000,
            Self::QuadraticOut => {
                let inv = 1000 - p;
                1000 - (inv * inv) / 1000
            }
            Self::SCurve => (p * p * (3000 - 2 * p)) / 1_000_000,
            Self::SnapStart => {
                if p == 0 {
                    0
                } else {
                    1000
                }
            }
            Self::SnapEnd => {
                if p >= 1000 {
                    1000
                } else {
                    0
                }
            }
        };
        Ok(mapped as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmxMergeMode {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxChannelValue {
    pub channel: u16,
    pub value: u8,
    pub merge: DmxMergeMode,
}

impl DmxChannelValue {
    pub fn new(channel: u16, value: u8, merge: DmxMergeMode) -> Result<Self, CueSyncError> {
        if channel == 0 || channel > 512 {
            return Err(CueSyncError::InvalidDmxChannel(channel));
        }
        Ok(Self {
            channel,
            value,
            merge,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CuePriority {
    Background = 0,
    Normal = 1,
    High = 2,
    Blackout = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTriggerSource {
    Timecode(SmpteTimecode),
    BeatGrid { bar: u32, beat: u8, tick: u16 },
    ManualFollow { delay_ms: u32 },
    MidiNote { channel: u8, note: u8 },
}

impl CueTriggerSource {
    pub fn validate(&self) -> Result<(), CueSyncError> {
        match *self {
            Self::Timecode(tc) => tc.validate(),
            Self::BeatGrid { beat, tick, .. } => {
                if beat == 0 || tick >= 960 {
                    return Err(CueSyncError::InvalidBeatGrid { beat, tick });
                }
                Ok(())
            }
            Self::ManualFollow { .. } => Ok(()),
            Self::MidiNote { channel, note } => {
                if channel == 0 || channel > 16 {
                    return Err(CueSyncError::InvalidMidiField {
                        field: "通道",
                        value: channel,
                    });
                }
                if note > 127 {
                    return Err(CueSyncError::InvalidMidiField {
                        field: "音符",
                        value: note,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub id: u32,
    pub name: String,
    pub trigger: CueTriggerSource,
    pub universe: ArtNetAddress,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    pub curve: DmxFadeCurve,
    pub priority: CuePriority,
    pub channels: Vec<DmxChannelValue>,
}

impl LightingCue {
    pub fn validate(&self) -> Result<(), CueSyncError> {
        if self.name.trim().is_empty() {
            return Err(CueSyncError::InvalidCueName(self.id));
        }
        self.trigger.validate()?;
        let mut seen = BTreeSet::new();
        for ch in &self.channels {
            if ch.channel == 0 || ch.channel > 512 {
                return Err(CueSyncError::InvalidDmxChannel(ch.channel));
            }
            if !seen.insert(ch.channel) {
                return Err(CueSyncError::DuplicateDmxChannel {
                    cue_id: self.id,
                    channel: ch.channel,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtNetDmxPacket {
    pub sequence: u8,
    pub physical: u8,
    pub address: ArtNetAddress,
    pub data: Vec<u8>,
}

impl ArtNetDmxPacket {
    pub fn new(
        sequence: u8,
        physical: u8,
        address: ArtNetAddress,
        data: Vec<u8>,
    ) -> Result<Self, CueSyncError> {
        if data.len() < 2 || data.len() > DMX_CHANNEL_COUNT || !data.len().is_multiple_of(2) {
            return Err(CueSyncError::InvalidDmxDataLength(data.len()));
        }
        Ok(Self {
            sequence,
            physical,
            address,
            data,
        })
    }

    pub fn from_universe_slots(
        sequence: u8,
        physical: u8,
        address: ArtNetAddress,
        slots: &[u8; DMX_CHANNEL_COUNT],
    ) -> Self {
        Self {
            sequence,
            physical,
            address,
            data: slots.to_vec(),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, CueSyncError> {
        if self.data.len() < 2
            || self.data.len() > DMX_CHANNEL_COUNT
            || !self.data.len().is_multiple_of(2)
        {
            return Err(CueSyncError::InvalidDmxDataLength(self.data.len()));
        }
        let port_addr = self.address.port_address();
        let data_len = self.data.len() as u16;
        let mut buf = Vec::with_capacity(ARTNET_DMX_HEADER_LEN + self.data.len());
        buf.extend_from_slice(ARTNET_HEADER_ID);
        buf.extend_from_slice(&ARTNET_OPCODE_DMX.to_le_bytes());
        buf.extend_from_slice(&ARTNET_PROTOCOL_VERSION.to_be_bytes());
        buf.push(self.sequence);
        buf.push(self.physical);
        buf.extend_from_slice(&port_addr.to_le_bytes());
        buf.extend_from_slice(&data_len.to_be_bytes());
        buf.extend_from_slice(&self.data);
        Ok(buf)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CueSyncError> {
        if bytes.len() < ARTNET_DMX_HEADER_LEN {
            return Err(CueSyncError::BufferTooShort {
                expected: ARTNET_DMX_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        if &bytes[0..8] != ARTNET_HEADER_ID {
            return Err(CueSyncError::InvalidArtNetHeader);
        }
        let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
        if opcode != ARTNET_OPCODE_DMX {
            return Err(CueSyncError::UnsupportedArtNetOpCode(opcode));
        }
        let version = u16::from_be_bytes([bytes[10], bytes[11]]);
        if version != ARTNET_PROTOCOL_VERSION {
            return Err(CueSyncError::UnsupportedProtocolVersion(version));
        }
        let sequence = bytes[12];
        let physical = bytes[13];
        let port_addr = u16::from_le_bytes([bytes[14], bytes[15]]);
        let address = ArtNetAddress::from_port_address(port_addr)?;
        let data_len = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
        if data_len < 2 || data_len > DMX_CHANNEL_COUNT || !data_len.is_multiple_of(2) {
            return Err(CueSyncError::InvalidDmxDataLength(data_len));
        }
        let required = ARTNET_DMX_HEADER_LEN + data_len;
        if bytes.len() < required {
            return Err(CueSyncError::BufferTooShort {
                expected: required,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            sequence,
            physical,
            address,
            data: bytes[ARTNET_DMX_HEADER_LEN..required].to_vec(),
        })
    }
}

pub fn encode_artnet_sync_packet() -> [u8; ARTNET_SYNC_PACKET_LEN] {
    let mut buf = [0u8; ARTNET_SYNC_PACKET_LEN];
    buf[0..8].copy_from_slice(ARTNET_HEADER_ID);
    buf[8..10].copy_from_slice(&ARTNET_OPCODE_SYNC.to_le_bytes());
    buf[10..12].copy_from_slice(&ARTNET_PROTOCOL_VERSION.to_be_bytes());
    buf[12] = 0;
    buf[13] = 0;
    buf
}

pub fn decode_artnet_sync_packet(bytes: &[u8]) -> Result<(), CueSyncError> {
    if bytes.len() < ARTNET_SYNC_PACKET_LEN {
        return Err(CueSyncError::BufferTooShort {
            expected: ARTNET_SYNC_PACKET_LEN,
            actual: bytes.len(),
        });
    }
    if &bytes[0..8] != ARTNET_HEADER_ID {
        return Err(CueSyncError::InvalidArtNetHeader);
    }
    let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
    if opcode != ARTNET_OPCODE_SYNC {
        return Err(CueSyncError::UnsupportedArtNetOpCode(opcode));
    }
    let version = u16::from_be_bytes([bytes[10], bytes[11]]);
    if version != ARTNET_PROTOCOL_VERSION {
        return Err(CueSyncError::UnsupportedProtocolVersion(version));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxUniverseState {
    pub address: ArtNetAddress,
    pub slots: [u8; DMX_CHANNEL_COUNT],
}

impl DmxUniverseState {
    pub fn new(address: ArtNetAddress) -> Self {
        Self {
            address,
            slots: [0u8; DMX_CHANNEL_COUNT],
        }
    }

    pub fn apply_channel(&mut self, value: DmxChannelValue) -> Result<(), CueSyncError> {
        if value.channel == 0 || value.channel > 512 {
            return Err(CueSyncError::InvalidDmxChannel(value.channel));
        }
        let idx = usize::from(value.channel - 1);
        match value.merge {
            DmxMergeMode::Htp => {
                if value.value > self.slots[idx] {
                    self.slots[idx] = value.value;
                }
            }
            DmxMergeMode::Ltp => {
                self.slots[idx] = value.value;
            }
        }
        Ok(())
    }

    pub fn blackout(&mut self) {
        self.slots = [0u8; DMX_CHANNEL_COUNT];
    }

    pub fn apply_cue_frame(
        &mut self,
        cue: &LightingCue,
        progress_permille: u16,
    ) -> Result<(), CueSyncError> {
        if cue.universe != self.address {
            return Err(CueSyncError::UniverseMismatch);
        }
        let shaped = u32::from(cue.curve.apply(progress_permille)?);
        for ch in &cue.channels {
            if ch.channel == 0 || ch.channel > 512 {
                return Err(CueSyncError::InvalidDmxChannel(ch.channel));
            }
            let idx = usize::from(ch.channel - 1);
            let start = u32::from(self.slots[idx]);
            let target = u32::from(ch.value);
            let blended = if target >= start {
                start + ((target - start) * shaped + 500) / 1000
            } else {
                start - ((start - target) * shaped + 500) / 1000
            } as u8;
            match ch.merge {
                DmxMergeMode::Htp => {
                    if blended > self.slots[idx] {
                        self.slots[idx] = blended;
                    }
                }
                DmxMergeMode::Ltp => {
                    self.slots[idx] = blended;
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeSyncReport {
    pub target_us: u64,
    pub actual_us: u64,
    pub drift_us: i64,
    pub in_sync: bool,
    pub needs_resync: bool,
}

impl TimecodeSyncReport {
    pub fn evaluate(
        target_us: u64,
        actual_us: u64,
        tolerance_us: u64,
        resync_threshold_us: u64,
    ) -> Self {
        let drift_us = if actual_us >= target_us {
            i64::try_from(actual_us - target_us).unwrap_or(i64::MAX)
        } else {
            let delta = i64::try_from(target_us - actual_us).unwrap_or(i64::MAX);
            delta.saturating_neg()
        };
        let abs_drift = drift_us.unsigned_abs();
        Self {
            target_us,
            actual_us,
            drift_us,
            in_sync: abs_drift <= tolerance_us,
            needs_resync: abs_drift > resync_threshold_us,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSyncMetrics {
    pub total_cues: usize,
    pub universe_count: usize,
    pub conflict_count: usize,
    pub max_frame_rate_hz: u32,
}

#[derive(Debug, Clone, Default)]
pub struct CueListSpec {
    cues: Vec<LightingCue>,
}

impl CueListSpec {
    pub fn new() -> Self {
        Self { cues: Vec::new() }
    }

    pub fn add_cue(&mut self, cue: LightingCue) -> Result<(), CueSyncError> {
        cue.validate()?;
        if self.cues.iter().any(|existing| existing.id == cue.id) {
            return Err(CueSyncError::DuplicateCueId(cue.id));
        }
        self.cues.push(cue);
        Ok(())
    }

    pub fn cues(&self) -> &[LightingCue] {
        &self.cues
    }

    pub fn due_cues_at_timecode(
        &self,
        current: SmpteTimecode,
        tolerance_us: u64,
    ) -> Result<Vec<u32>, CueSyncError> {
        let now_us = current.to_microseconds()?;
        let mut matched: Vec<(CuePriority, u32)> = Vec::new();
        for cue in &self.cues {
            if let CueTriggerSource::Timecode(target) = cue.trigger {
                let target_us = target.to_microseconds()?;
                let abs_delta = now_us.abs_diff(target_us);
                if abs_delta <= tolerance_us {
                    matched.push((cue.priority, cue.id));
                }
            }
        }
        matched.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        Ok(matched.into_iter().map(|(_, id)| id).collect())
    }

    pub fn detect_channel_conflicts(&self) -> Vec<(u32, u32, ArtNetAddress, u16)> {
        let mut conflicts = Vec::new();
        for i in 0..self.cues.len() {
            for j in (i + 1)..self.cues.len() {
                let a = &self.cues[i];
                let b = &self.cues[j];
                if a.universe != b.universe || a.trigger != b.trigger {
                    continue;
                }
                let channels_a: BTreeSet<u16> = a.channels.iter().map(|c| c.channel).collect();
                for ch_b in &b.channels {
                    if channels_a.contains(&ch_b.channel) {
                        conflicts.push((a.id, b.id, a.universe, ch_b.channel));
                    }
                }
            }
        }
        conflicts
    }

    pub fn render_universe_frame(
        &self,
        universe: ArtNetAddress,
        now_us: u64,
        triggered_at_us: &BTreeMap<u32, u64>,
        blackout: bool,
    ) -> Result<DmxUniverseState, CueSyncError> {
        let mut state = DmxUniverseState::new(universe);
        if blackout {
            state.blackout();
            return Ok(state);
        }
        let mut active: Vec<(CuePriority, u64, &LightingCue)> = Vec::new();
        for cue in &self.cues {
            if cue.universe != universe {
                continue;
            }
            if let Some(&start_us) = triggered_at_us.get(&cue.id)
                && now_us >= start_us
            {
                active.push((cue.priority, start_us, cue));
            }
        }
        active.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_, start_us, cue) in active {
            let elapsed_ms = (now_us - start_us) / 1000;
            let progress = if cue.fade_in_ms == 0 || elapsed_ms >= u64::from(cue.fade_in_ms) {
                1000
            } else {
                ((elapsed_ms * 1000) / u64::from(cue.fade_in_ms)) as u16
            };
            state.apply_cue_frame(cue, progress)?;
        }
        Ok(state)
    }

    pub fn metrics(&self) -> CueSyncMetrics {
        let universes: BTreeSet<ArtNetAddress> = self.cues.iter().map(|c| c.universe).collect();
        CueSyncMetrics {
            total_cues: self.cues.len(),
            universe_count: universes.len(),
            conflict_count: self.detect_channel_conflicts().len(),
            max_frame_rate_hz: DMX_MAX_REFRESH_HZ,
        }
    }
}

#[cfg(test)]
mod tests;
