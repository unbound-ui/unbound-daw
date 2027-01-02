use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DMX_CHANNEL_COUNT: usize = 512;
const DMX_MAX_CHANNEL: u16 = 512;
const DMX_START_CODE_DIMMER: u8 = 0x00;
const RDM_START_CODE: u8 = 0xCC;
const RDM_SUB_START_CODE: u8 = 0x01;
const DMX_MIN_BREAK_US: u32 = 92;
const DMX_MIN_MAB_US: u32 = 12;
const DMX_SLOT_TIME_US: u32 = 44;
const DMX_MIN_PERIOD_US: u32 = 1204;
const DMX_MAX_REFRESH_HZ: f64 = 44.0;
const RDM_DISCOVERY_PREAMBLE_LEN: usize = 7;
const RDM_PREAMBLE_BYTE: u8 = 0xFE;
const RDM_PREAMBLE_SEPARATOR: u8 = 0xAA;
const RDM_DISCOVERY_RESPONSE_LEN: usize = 24;
const RDM_HEADER_MIN_LEN: usize = 26;
const RDM_MAX_PDL: usize = 231;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxRdmError {
    InvalidUniverse(u16),
    InvalidChannel(u16),
    InvalidStartCode(u8),
    InvalidFrameTiming(&'static str),
    InvalidRefreshRate(String),
    InvalidChecksum {
        expected: u16,
        actual: u16,
    },
    InvalidPacketLength {
        expected: usize,
        actual: usize,
    },
    InvalidRdmSubStartCode(u8),
    InvalidRdmCommandClass(u8),
    InvalidRdmSubDevice(u16),
    InvalidRdmParameterDataLength(usize),
    InvalidRdmUid(String),
    InvalidDiscoveryRange,
    InvalidPatchFootprint(u16),
    PatchChannelOverflow {
        universe: u16,
        start_channel: u16,
        footprint: u16,
    },
    DuplicateFixtureId(String),
    FixtureNotFound(String),
    ProfileNotFound(String),
    InvalidProfile(String),
    PatchConflict(String),
    ValueLengthMismatch {
        expected: usize,
        actual: usize,
    },
}

impl DmxRdmError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidUniverse(universe) => {
                format!("无效的 DMX 域编号：{universe}，允许范围为 1..=63999")
            }
            Self::InvalidChannel(channel) => {
                format!("无效的 DMX 通道号：{channel}，允许范围为 1..=512")
            }
            Self::InvalidStartCode(code) => {
                format!("无效的 DMX 起始码：0x{code:02X}")
            }
            Self::InvalidFrameTiming(reason) => {
                format!("DMX512 帧时序参数不合法：{reason}")
            }
            Self::InvalidRefreshRate(reason) => {
                format!("DMX512 刷新率配置不合法：{reason}")
            }
            Self::InvalidChecksum { expected, actual } => {
                format!("RDM 校验和不匹配：期望 0x{expected:04X}，实际 0x{actual:04X}")
            }
            Self::InvalidPacketLength { expected, actual } => {
                format!("数据包长度不合法：期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::InvalidRdmSubStartCode(code) => {
                format!("无效的 RDM 子起始码：0x{code:02X}，应为 0x01")
            }
            Self::InvalidRdmCommandClass(cc) => {
                format!("无效的 RDM 命令类别：0x{cc:02X}")
            }
            Self::InvalidRdmSubDevice(sub) => {
                format!("无效的 RDM 子设备编号：{sub}，允许范围为 0..=512 或 0xFFFF")
            }
            Self::InvalidRdmParameterDataLength(len) => {
                format!("RDM 参数数据长度超限：{len} 字节，最大允许 231 字节")
            }
            Self::InvalidRdmUid(text) => {
                format!("无效的 RDM UID 格式：{text}")
            }
            Self::InvalidDiscoveryRange => "RDM 发现区间下界大于上界".to_string(),
            Self::InvalidPatchFootprint(footprint) => {
                format!("灯具占用通道数不合法：{footprint}，允许范围为 1..=512")
            }
            Self::PatchChannelOverflow {
                universe,
                start_channel,
                footprint,
            } => format!(
                "域 {universe} 中起始通道 {start_channel} 占用 {footprint} 个通道超出 512 上限"
            ),
            Self::DuplicateFixtureId(id) => format!("灯具编号重复：{id}"),
            Self::FixtureNotFound(id) => format!("未找到灯具：{id}"),
            Self::ProfileNotFound(id) => format!("未找到灯具通道模板：{id}"),
            Self::InvalidProfile(reason) => format!("灯具通道模板不合法：{reason}"),
            Self::PatchConflict(reason) => format!("灯光配接冲突：{reason}"),
            Self::ValueLengthMismatch { expected, actual } => {
                format!("灯具通道值数量不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl fmt::Display for DmxRdmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for DmxRdmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxFrameTiming {
    pub break_us: u32,
    pub mark_after_break_us: u32,
    pub mark_between_frames_us: u32,
    pub mark_time_between_packets_us: u32,
    pub slot_count: u16,
}

impl DmxFrameTiming {
    pub fn standard_512() -> Self {
        Self {
            break_us: 176,
            mark_after_break_us: 12,
            mark_between_frames_us: 0,
            mark_time_between_packets_us: 0,
            slot_count: DMX_MAX_CHANNEL,
        }
    }

    pub fn validate(&self) -> Result<(), DmxRdmError> {
        if self.break_us < DMX_MIN_BREAK_US {
            return Err(DmxRdmError::InvalidFrameTiming(
                "Break 低电平宽度不能小于 92 微秒",
            ));
        }
        if self.mark_after_break_us < DMX_MIN_MAB_US {
            return Err(DmxRdmError::InvalidFrameTiming(
                "MAB 高电平宽度不能小于 12 微秒",
            ));
        }
        if self.slot_count == 0 || self.slot_count > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::InvalidFrameTiming(
                "通道槽数量必须在 1..=512 范围内",
            ));
        }
        if self.packet_duration_us() < DMX_MIN_PERIOD_US {
            return Err(DmxRdmError::InvalidFrameTiming(
                "整帧周期小于 ANSI E1.11 最小要求 1204 微秒",
            ));
        }
        Ok(())
    }

    pub fn packet_duration_us(&self) -> u32 {
        let slots = u32::from(self.slot_count);
        let data_slots_us = slots.saturating_add(1).saturating_mul(DMX_SLOT_TIME_US);
        let mtbf_us = slots.saturating_mul(self.mark_between_frames_us);
        self.break_us
            .saturating_add(self.mark_after_break_us)
            .saturating_add(data_slots_us)
            .saturating_add(mtbf_us)
            .saturating_add(self.mark_time_between_packets_us)
    }

    pub fn max_refresh_rate_hz(&self) -> f64 {
        let period = self.packet_duration_us();
        if period == 0 {
            return 0.0;
        }
        1_000_000.0 / f64::from(period)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxFrame {
    pub universe: u16,
    pub start_code: u8,
    pub slots: [u8; DMX_CHANNEL_COUNT],
    pub sequence: u64,
    pub timestamp_us: u64,
}

impl DmxFrame {
    pub fn new(universe: u16, start_code: u8) -> Result<Self, DmxRdmError> {
        validate_universe(universe)?;
        if start_code != DMX_START_CODE_DIMMER && start_code != RDM_START_CODE {
            return Err(DmxRdmError::InvalidStartCode(start_code));
        }
        Ok(Self {
            universe,
            start_code,
            slots: [0u8; DMX_CHANNEL_COUNT],
            sequence: 0,
            timestamp_us: 0,
        })
    }

    pub fn dimmer(universe: u16) -> Result<Self, DmxRdmError> {
        Self::new(universe, DMX_START_CODE_DIMMER)
    }

    pub fn set_channel(&mut self, channel: u16, value: u8) -> Result<(), DmxRdmError> {
        let idx = channel_to_index(channel)?;
        if let Some(slot) = self.slots.get_mut(idx) {
            *slot = value;
            return Ok(());
        }
        Err(DmxRdmError::InvalidChannel(channel))
    }

    pub fn get_channel(&self, channel: u16) -> Result<u8, DmxRdmError> {
        let idx = channel_to_index(channel)?;
        self.slots
            .get(idx)
            .copied()
            .ok_or(DmxRdmError::InvalidChannel(channel))
    }

    pub fn set_channel_range(
        &mut self,
        start_channel: u16,
        values: &[u8],
    ) -> Result<(), DmxRdmError> {
        if values.is_empty() {
            return Ok(());
        }
        let start_idx = channel_to_index(start_channel)?;
        let end_idx = start_idx.saturating_add(values.len());
        if end_idx > DMX_CHANNEL_COUNT {
            return Err(DmxRdmError::PatchChannelOverflow {
                universe: self.universe,
                start_channel,
                footprint: match u16::try_from(values.len()) {
                    Ok(v) => v,
                    Err(_) => u16::MAX,
                },
            });
        }
        if let Some(dest) = self.slots.get_mut(start_idx..end_idx) {
            dest.copy_from_slice(values);
            return Ok(());
        }
        Err(DmxRdmError::InvalidChannel(start_channel))
    }

    pub fn blackout(&mut self) {
        self.slots.fill(0);
    }

    pub fn to_wire_bytes(&self, active_slots: usize) -> Result<Vec<u8>, DmxRdmError> {
        if active_slots == 0 || active_slots > DMX_CHANNEL_COUNT {
            return Err(DmxRdmError::InvalidPacketLength {
                expected: DMX_CHANNEL_COUNT,
                actual: active_slots,
            });
        }
        let mut out = Vec::with_capacity(active_slots.saturating_add(1));
        out.push(self.start_code);
        if let Some(slice) = self.slots.get(..active_slots) {
            out.extend_from_slice(slice);
        }
        Ok(out)
    }

    pub fn from_wire_bytes(universe: u16, bytes: &[u8]) -> Result<Self, DmxRdmError> {
        let Some((&start_code, payload)) = bytes.split_first() else {
            return Err(DmxRdmError::InvalidPacketLength {
                expected: 2,
                actual: 0,
            });
        };
        if payload.is_empty() || payload.len() > DMX_CHANNEL_COUNT {
            return Err(DmxRdmError::InvalidPacketLength {
                expected: DMX_CHANNEL_COUNT.saturating_add(1),
                actual: bytes.len(),
            });
        }
        let mut frame = Self::new(universe, start_code)?;
        if let Some(dest) = frame.slots.get_mut(..payload.len()) {
            dest.copy_from_slice(payload);
        }
        Ok(frame)
    }

    pub fn diff_channels(&self, other: &Self) -> BTreeMap<u16, (u8, u8)> {
        let mut diffs = BTreeMap::new();
        for idx in 0..DMX_CHANNEL_COUNT {
            let lhs = match self.slots.get(idx) {
                Some(&v) => v,
                None => 0,
            };
            let rhs = match other.slots.get(idx) {
                Some(&v) => v,
                None => 0,
            };
            if lhs != rhs {
                let channel = match u16::try_from(idx.saturating_add(1)) {
                    Ok(v) => v,
                    Err(_) => DMX_MAX_CHANNEL,
                };
                diffs.insert(channel, (lhs, rhs));
            }
        }
        diffs
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DmxRefreshPolicy {
    pub target_hz: f64,
    pub min_interval_us: u64,
    pub idle_keepalive_us: u64,
    pub timing: DmxFrameTiming,
}

impl DmxRefreshPolicy {
    pub fn new(
        target_hz: f64,
        idle_keepalive_us: u64,
        timing: DmxFrameTiming,
    ) -> Result<Self, DmxRdmError> {
        timing.validate()?;
        if !target_hz.is_finite() || target_hz <= 0.0 || target_hz > DMX_MAX_REFRESH_HZ {
            return Err(DmxRdmError::InvalidRefreshRate(
                "目标刷新率必须在 (0.0, 44.0] Hz 范围内".to_string(),
            ));
        }
        let max_by_timing = timing.max_refresh_rate_hz();
        if target_hz > max_by_timing {
            return Err(DmxRdmError::InvalidRefreshRate(format!(
                "目标刷新率 {target_hz:.2} Hz 超过当前帧时序上限 {max_by_timing:.2} Hz"
            )));
        }
        let min_interval_us = (1_000_000.0 / target_hz).ceil() as u64;
        if idle_keepalive_us < min_interval_us {
            return Err(DmxRdmError::InvalidRefreshRate(
                "空闲保活周期不能小于最小帧发送间隔".to_string(),
            ));
        }
        Ok(Self {
            target_hz,
            min_interval_us,
            idle_keepalive_us,
            timing,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxRefreshStats {
    pub frames_sent: u64,
    pub keepalive_frames: u64,
    pub dirty_count: usize,
    pub last_tx_us: Option<u64>,
    pub sequence: u64,
}

#[derive(Debug, Clone)]
pub struct DmxUniverseScheduler {
    pub universe: u16,
    pub policy: DmxRefreshPolicy,
    current: DmxFrame,
    last_sent: Option<DmxFrame>,
    last_tx_us: Option<u64>,
    dirty_channels: BTreeSet<u16>,
    frames_sent: u64,
    keepalive_frames: u64,
}

impl DmxUniverseScheduler {
    pub fn new(universe: u16, policy: DmxRefreshPolicy) -> Result<Self, DmxRdmError> {
        let current = DmxFrame::dimmer(universe)?;
        Ok(Self {
            universe,
            policy,
            current,
            last_sent: None,
            last_tx_us: None,
            dirty_channels: BTreeSet::new(),
            frames_sent: 0,
            keepalive_frames: 0,
        })
    }

    pub fn stage_channel(&mut self, channel: u16, value: u8) -> Result<(), DmxRdmError> {
        let previous = self.current.get_channel(channel)?;
        self.current.set_channel(channel, value)?;
        if previous != value {
            self.dirty_channels.insert(channel);
        }
        Ok(())
    }

    pub fn stage_slice(&mut self, start_channel: u16, values: &[u8]) -> Result<(), DmxRdmError> {
        if values.is_empty() {
            return Ok(());
        }
        let len_u16 = match u16::try_from(values.len()) {
            Ok(v) => v,
            Err(_) => u16::MAX,
        };
        let end = start_channel.saturating_add(len_u16.saturating_sub(1));
        if start_channel == 0 || end > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::PatchChannelOverflow {
                universe: self.universe,
                start_channel,
                footprint: match u16::try_from(values.len()) {
                    Ok(v) => v,
                    Err(_) => u16::MAX,
                },
            });
        }
        for (offset, &val) in values.iter().enumerate() {
            let ch_off = match u16::try_from(offset) {
                Ok(v) => v,
                Err(_) => 0,
            };
            let ch = start_channel.saturating_add(ch_off);
            self.stage_channel(ch, val)?;
        }
        Ok(())
    }

    pub fn should_transmit(&self, now_us: u64) -> bool {
        match self.last_tx_us {
            None => true,
            Some(last_tx) => {
                let elapsed = now_us.saturating_sub(last_tx);
                if !self.dirty_channels.is_empty() {
                    elapsed >= self.policy.min_interval_us
                } else {
                    elapsed >= self.policy.idle_keepalive_us
                }
            }
        }
    }

    pub fn poll_frame(&mut self, now_us: u64) -> Option<DmxFrame> {
        if !self.should_transmit(now_us) {
            return None;
        }
        let is_keepalive = self.dirty_channels.is_empty() && self.last_sent.is_some();
        self.frames_sent = self.frames_sent.saturating_add(1);
        if is_keepalive {
            self.keepalive_frames = self.keepalive_frames.saturating_add(1);
        }
        self.current.sequence = self.frames_sent;
        self.current.timestamp_us = now_us;
        self.last_tx_us = Some(now_us);
        self.dirty_channels.clear();
        let snapshot = self.current.clone();
        self.last_sent = Some(snapshot.clone());
        Some(snapshot)
    }

    pub fn stats(&self) -> DmxRefreshStats {
        DmxRefreshStats {
            frames_sent: self.frames_sent,
            keepalive_frames: self.keepalive_frames,
            dirty_count: self.dirty_channels.len(),
            last_tx_us: self.last_tx_us,
            sequence: self.current.sequence,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RdmUid {
    pub manufacturer_id: u16,
    pub device_id: u32,
}

impl RdmUid {
    pub fn new(manufacturer_id: u16, device_id: u32) -> Self {
        Self {
            manufacturer_id,
            device_id,
        }
    }

    pub fn broadcast_all() -> Self {
        Self {
            manufacturer_id: 0xFFFF,
            device_id: 0xFFFF_FFFF,
        }
    }

    pub fn to_u48(self) -> u64 {
        (u64::from(self.manufacturer_id) << 32) | u64::from(self.device_id)
    }

    pub fn from_u48(raw: u64) -> Result<Self, DmxRdmError> {
        if raw > 0xFFFF_FFFF_FFFF {
            return Err(DmxRdmError::InvalidRdmUid(format!(
                "0x{raw:X} 超出 48 位范围"
            )));
        }
        let manufacturer_id = ((raw >> 32) & 0xFFFF) as u16;
        let device_id = (raw & 0xFFFF_FFFF) as u32;
        Ok(Self {
            manufacturer_id,
            device_id,
        })
    }

    pub fn to_bytes(self) -> [u8; 6] {
        let m = self.manufacturer_id.to_be_bytes();
        let d = self.device_id.to_be_bytes();
        [m[0], m[1], d[0], d[1], d[2], d[3]]
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DmxRdmError> {
        if bytes.len() != 6 {
            return Err(DmxRdmError::InvalidPacketLength {
                expected: 6,
                actual: bytes.len(),
            });
        }
        let manufacturer_id = u16::from_be_bytes([bytes[0], bytes[1]]);
        let device_id = u32::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
        Ok(Self {
            manufacturer_id,
            device_id,
        })
    }

    pub fn is_broadcast(self) -> bool {
        self.manufacturer_id == 0xFFFF && self.device_id == 0xFFFF_FFFF
    }

    pub fn is_vendorcast(self) -> bool {
        self.manufacturer_id != 0xFFFF && self.device_id == 0xFFFF_FFFF
    }

    pub fn parse_colon_hex(text: &str) -> Result<Self, DmxRdmError> {
        let Some((mfg_str, dev_str)) = text.split_once(':') else {
            return Err(DmxRdmError::InvalidRdmUid(text.to_string()));
        };
        if mfg_str.len() != 4 || dev_str.len() != 8 {
            return Err(DmxRdmError::InvalidRdmUid(text.to_string()));
        }
        let manufacturer_id = u16::from_str_radix(mfg_str, 16)
            .map_err(|_| DmxRdmError::InvalidRdmUid(text.to_string()))?;
        let device_id = u32::from_str_radix(dev_str, 16)
            .map_err(|_| DmxRdmError::InvalidRdmUid(text.to_string()))?;
        Ok(Self {
            manufacturer_id,
            device_id,
        })
    }
}

impl fmt::Display for RdmUid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}:{:08X}", self.manufacturer_id, self.device_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RdmCommandClass {
    DiscoveryCommand,
    DiscoveryCommandResponse,
    GetCommand,
    GetCommandResponse,
    SetCommand,
    SetCommandResponse,
}

impl RdmCommandClass {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::DiscoveryCommand => 0x10,
            Self::DiscoveryCommandResponse => 0x11,
            Self::GetCommand => 0x20,
            Self::GetCommandResponse => 0x21,
            Self::SetCommand => 0x30,
            Self::SetCommandResponse => 0x31,
        }
    }

    pub fn from_u8(value: u8) -> Result<Self, DmxRdmError> {
        match value {
            0x10 => Ok(Self::DiscoveryCommand),
            0x11 => Ok(Self::DiscoveryCommandResponse),
            0x20 => Ok(Self::GetCommand),
            0x21 => Ok(Self::GetCommandResponse),
            0x30 => Ok(Self::SetCommand),
            0x31 => Ok(Self::SetCommandResponse),
            other => Err(DmxRdmError::InvalidRdmCommandClass(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RdmPacket {
    pub destination_uid: RdmUid,
    pub source_uid: RdmUid,
    pub transaction_number: u8,
    pub port_id_or_response_type: u8,
    pub message_count: u8,
    pub sub_device: u16,
    pub command_class: RdmCommandClass,
    pub pid: u16,
    pub parameter_data: Vec<u8>,
}

impl RdmPacket {
    pub fn compute_checksum(data: &[u8]) -> u16 {
        let mut sum = 0u32;
        for &byte in data {
            sum = sum.saturating_add(u32::from(byte));
        }
        (sum & 0xFFFF) as u16
    }

    pub fn encode(&self) -> Result<Vec<u8>, DmxRdmError> {
        if self.sub_device > 512 && self.sub_device != 0xFFFF {
            return Err(DmxRdmError::InvalidRdmSubDevice(self.sub_device));
        }
        if self.parameter_data.len() > RDM_MAX_PDL {
            return Err(DmxRdmError::InvalidRdmParameterDataLength(
                self.parameter_data.len(),
            ));
        }
        let message_length = 24usize.saturating_add(self.parameter_data.len());
        let mut buf = Vec::with_capacity(message_length.saturating_add(2));
        buf.push(RDM_START_CODE);
        buf.push(RDM_SUB_START_CODE);
        buf.push(match u8::try_from(message_length) {
            Ok(v) => v,
            Err(_) => 24,
        });
        buf.extend_from_slice(&self.destination_uid.to_bytes());
        buf.extend_from_slice(&self.source_uid.to_bytes());
        buf.push(self.transaction_number);
        buf.push(self.port_id_or_response_type);
        buf.push(self.message_count);
        buf.extend_from_slice(&self.sub_device.to_be_bytes());
        buf.push(self.command_class.as_u8());
        buf.extend_from_slice(&self.pid.to_be_bytes());
        buf.push(match u8::try_from(self.parameter_data.len()) {
            Ok(v) => v,
            Err(_) => 0,
        });
        buf.extend_from_slice(&self.parameter_data);
        let checksum = Self::compute_checksum(&buf);
        buf.extend_from_slice(&checksum.to_be_bytes());
        Ok(buf)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DmxRdmError> {
        if bytes.len() < RDM_HEADER_MIN_LEN {
            return Err(DmxRdmError::InvalidPacketLength {
                expected: RDM_HEADER_MIN_LEN,
                actual: bytes.len(),
            });
        }
        if bytes[0] != RDM_START_CODE {
            return Err(DmxRdmError::InvalidStartCode(bytes[0]));
        }
        if bytes[1] != RDM_SUB_START_CODE {
            return Err(DmxRdmError::InvalidRdmSubStartCode(bytes[1]));
        }
        let msg_len = usize::from(bytes[2]);
        let expected_total = msg_len.saturating_add(2);
        if bytes.len() != expected_total {
            return Err(DmxRdmError::InvalidPacketLength {
                expected: expected_total,
                actual: bytes.len(),
            });
        }
        let pdl = usize::from(bytes[23]);
        if pdl > RDM_MAX_PDL || msg_len != 24usize.saturating_add(pdl) {
            return Err(DmxRdmError::InvalidRdmParameterDataLength(pdl));
        }
        let payload_end = msg_len;
        let expected_checksum = Self::compute_checksum(&bytes[..payload_end]);
        let actual_checksum = u16::from_be_bytes([bytes[payload_end], bytes[payload_end + 1]]);
        if expected_checksum != actual_checksum {
            return Err(DmxRdmError::InvalidChecksum {
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }
        let destination_uid = RdmUid::from_bytes(&bytes[3..9])?;
        let source_uid = RdmUid::from_bytes(&bytes[9..15])?;
        let transaction_number = bytes[15];
        let port_id_or_response_type = bytes[16];
        let message_count = bytes[17];
        let sub_device = u16::from_be_bytes([bytes[18], bytes[19]]);
        if sub_device > 512 && sub_device != 0xFFFF {
            return Err(DmxRdmError::InvalidRdmSubDevice(sub_device));
        }
        let command_class = RdmCommandClass::from_u8(bytes[20])?;
        let pid = u16::from_be_bytes([bytes[21], bytes[22]]);
        let parameter_data = bytes[24..payload_end].to_vec();
        Ok(Self {
            destination_uid,
            source_uid,
            transaction_number,
            port_id_or_response_type,
            message_count,
            sub_device,
            command_class,
            pid,
            parameter_data,
        })
    }
}

pub fn encode_discovery_response(uid: RdmUid) -> [u8; RDM_DISCOVERY_RESPONSE_LEN] {
    let mut out = [0u8; RDM_DISCOVERY_RESPONSE_LEN];
    for slot in &mut out[..RDM_DISCOVERY_PREAMBLE_LEN] {
        *slot = RDM_PREAMBLE_BYTE;
    }
    out[RDM_DISCOVERY_PREAMBLE_LEN] = RDM_PREAMBLE_SEPARATOR;
    let uid_bytes = uid.to_bytes();
    let mut checksum = 0u32;
    for (idx, &b) in uid_bytes.iter().enumerate() {
        let base = 8 + idx * 2;
        out[base] = b | 0xAA;
        out[base + 1] = b | 0x55;
        checksum = checksum.saturating_add(u32::from(out[base]));
        checksum = checksum.saturating_add(u32::from(out[base + 1]));
    }
    let cs_bytes = ((checksum & 0xFFFF) as u16).to_be_bytes();
    out[20] = cs_bytes[0] | 0xAA;
    out[21] = cs_bytes[0] | 0x55;
    out[22] = cs_bytes[1] | 0xAA;
    out[23] = cs_bytes[1] | 0x55;
    out
}

pub fn decode_discovery_response(bytes: &[u8]) -> Result<RdmUid, DmxRdmError> {
    let Some(sep_pos) = bytes.iter().position(|&b| b == RDM_PREAMBLE_SEPARATOR) else {
        return Err(DmxRdmError::InvalidPacketLength {
            expected: RDM_DISCOVERY_RESPONSE_LEN,
            actual: bytes.len(),
        });
    };
    let start = sep_pos.saturating_add(1);
    if bytes.len() < start.saturating_add(16) {
        return Err(DmxRdmError::InvalidPacketLength {
            expected: start.saturating_add(16),
            actual: bytes.len(),
        });
    }
    let body = &bytes[start..start.saturating_add(16)];
    let mut sum = 0u32;
    for &b in &body[..12] {
        sum = sum.saturating_add(u32::from(b));
    }
    let expected = (sum & 0xFFFF) as u16;
    let cs_hi = body[12] & body[13];
    let cs_lo = body[14] & body[15];
    let actual = u16::from_be_bytes([cs_hi, cs_lo]);
    if expected != actual {
        return Err(DmxRdmError::InvalidChecksum { expected, actual });
    }
    let mut uid_bytes = [0u8; 6];
    for idx in 0..6 {
        uid_bytes[idx] = body[idx * 2] & body[idx * 2 + 1];
    }
    RdmUid::from_bytes(&uid_bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RdmDiscoveryRange {
    pub lower: RdmUid,
    pub upper: RdmUid,
}

impl RdmDiscoveryRange {
    pub fn full() -> Self {
        Self {
            lower: RdmUid::new(0x0000, 0x0000_0000),
            upper: RdmUid::new(0xFFFF, 0xFFFF_FFFE),
        }
    }

    pub fn new(lower: RdmUid, upper: RdmUid) -> Result<Self, DmxRdmError> {
        if lower > upper {
            return Err(DmxRdmError::InvalidDiscoveryRange);
        }
        Ok(Self { lower, upper })
    }

    pub fn contains(self, uid: RdmUid) -> bool {
        uid >= self.lower && uid <= self.upper
    }

    pub fn split(self) -> Result<Option<(Self, Self)>, DmxRdmError> {
        let lo = self.lower.to_u48();
        let hi = self.upper.to_u48();
        if lo >= hi {
            return Ok(None);
        }
        let mid = lo + (hi - lo) / 2;
        let left_upper = RdmUid::from_u48(mid)?;
        let right_lower = RdmUid::from_u48(mid.saturating_add(1))?;
        Ok(Some((
            Self::new(self.lower, left_upper)?,
            Self::new(right_lower, self.upper)?,
        )))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RdmDiscoveredDevice {
    pub uid: RdmUid,
    pub dmx_start_address: Option<u16>,
    pub footprint: u16,
    pub label: String,
    pub model_id: u16,
    pub muted: bool,
    pub last_seen_us: u64,
}

#[derive(Debug, Clone)]
pub struct RdmDiscoverySession {
    pub controller_uid: RdmUid,
    stack: Vec<RdmDiscoveryRange>,
    discovered: BTreeMap<RdmUid, RdmDiscoveredDevice>,
    muted_uids: BTreeSet<RdmUid>,
    pub probes_sent: u64,
    pub collisions_detected: u64,
}

impl RdmDiscoverySession {
    pub fn new(controller_uid: RdmUid) -> Self {
        Self {
            controller_uid,
            stack: vec![RdmDiscoveryRange::full()],
            discovered: BTreeMap::new(),
            muted_uids: BTreeSet::new(),
            probes_sent: 0,
            collisions_detected: 0,
        }
    }

    pub fn next_probe_range(&mut self) -> Option<RdmDiscoveryRange> {
        let range = self.stack.pop()?;
        self.probes_sent = self.probes_sent.saturating_add(1);
        Some(range)
    }

    pub fn record_empty(&mut self) {}

    pub fn record_collision(&mut self, range: RdmDiscoveryRange) -> Result<(), DmxRdmError> {
        self.collisions_detected = self.collisions_detected.saturating_add(1);
        if let Some((left, right)) = range.split()? {
            self.stack.push(right);
            self.stack.push(left);
        }
        Ok(())
    }

    pub fn record_single_device(
        &mut self,
        mut device: RdmDiscoveredDevice,
    ) -> Result<(), DmxRdmError> {
        device.muted = true;
        let uid = device.uid;
        self.muted_uids.insert(uid);
        self.discovered.insert(uid, device);
        Ok(())
    }

    pub fn run_simulated_discovery(
        &mut self,
        bus_devices: &[RdmDiscoveredDevice],
    ) -> Result<BTreeSet<RdmUid>, DmxRdmError> {
        while let Some(range) = self.next_probe_range() {
            let mut responders: Vec<&RdmDiscoveredDevice> = bus_devices
                .iter()
                .filter(|dev| !self.muted_uids.contains(&dev.uid) && range.contains(dev.uid))
                .collect();
            match responders.len() {
                0 => self.record_empty(),
                1 => {
                    if let Some(dev) = responders.pop() {
                        let encoded = encode_discovery_response(dev.uid);
                        let decoded_uid = decode_discovery_response(&encoded)?;
                        let mut record = dev.clone();
                        record.uid = decoded_uid;
                        self.record_single_device(record)?;
                    }
                }
                _ => self.record_collision(range)?,
            }
        }
        Ok(self.muted_uids.clone())
    }

    pub fn devices(&self) -> &BTreeMap<RdmUid, RdmDiscoveredDevice> {
        &self.discovered
    }

    pub fn muted_count(&self) -> usize {
        self.muted_uids.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
    Shutter,
    Strobe,
    Zoom,
    Focus,
    ColorWheel,
    Control,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureProfile {
    pub profile_id: String,
    pub manufacturer: String,
    pub model: String,
    pub footprint: u16,
    pub channels: Vec<ChannelRole>,
}

impl FixtureProfile {
    pub fn validate(&self) -> Result<(), DmxRdmError> {
        if self.profile_id.trim().is_empty() {
            return Err(DmxRdmError::InvalidProfile("模板标识不能为空".to_string()));
        }
        if self.footprint == 0 || self.footprint > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::InvalidPatchFootprint(self.footprint));
        }
        if self.channels.len() != usize::from(self.footprint) {
            return Err(DmxRdmError::InvalidProfile(format!(
                "模板 {} 声明占用 {} 通道，但通道定义数量为 {}",
                self.profile_id,
                self.footprint,
                self.channels.len()
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatch {
    pub fixture_id: String,
    pub label: String,
    pub profile_id: String,
    pub universe: u16,
    pub start_channel: u16,
    pub footprint: u16,
    pub rdm_uid: Option<RdmUid>,
    pub inverted_pan: bool,
    pub inverted_tilt: bool,
    pub enabled: bool,
}

impl FixturePatch {
    pub fn end_channel(&self) -> Result<u16, DmxRdmError> {
        validate_universe(self.universe)?;
        if self.start_channel == 0 || self.start_channel > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::InvalidChannel(self.start_channel));
        }
        if self.footprint == 0 || self.footprint > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::InvalidPatchFootprint(self.footprint));
        }
        let end = self
            .start_channel
            .saturating_add(self.footprint)
            .saturating_sub(1);
        if end > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::PatchChannelOverflow {
                universe: self.universe,
                start_channel: self.start_channel,
                footprint: self.footprint,
            });
        }
        Ok(end)
    }

    pub fn channel_range(&self) -> Result<(u16, u16), DmxRdmError> {
        Ok((self.start_channel, self.end_channel()?))
    }

    pub fn overlaps(&self, other: &Self) -> Result<bool, DmxRdmError> {
        if self.universe != other.universe {
            return Ok(false);
        }
        let (a_start, a_end) = self.channel_range()?;
        let (b_start, b_end) = other.channel_range()?;
        Ok(a_start <= b_end && b_start <= a_end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PatchConflictKind {
    AddressOverlap,
    DuplicateRdmUid,
    OutOfUniverseBounds,
    RdmAddressMismatch,
    ProfileFootprintMismatch,
    OrphanRdmDevice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchConflict {
    pub kind: PatchConflictKind,
    pub severity: ConflictSeverity,
    pub universe: u16,
    pub channel_start: u16,
    pub channel_end: u16,
    pub fixture_ids: Vec<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UniversePatchAudit {
    pub universe: u16,
    pub fixture_count: usize,
    pub used_channels: usize,
    pub free_channels: usize,
    pub overlap_channels: usize,
    pub utilization_ratio: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PatchTable {
    profiles: BTreeMap<String, FixtureProfile>,
    patches: BTreeMap<String, FixturePatch>,
}

impl PatchTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_profile(&mut self, profile: FixtureProfile) -> Result<(), DmxRdmError> {
        profile.validate()?;
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn add_patch(&mut self, patch: FixturePatch) -> Result<(), DmxRdmError> {
        validate_universe(patch.universe)?;
        if patch.fixture_id.trim().is_empty() {
            return Err(DmxRdmError::InvalidProfile("灯具编号不能为空".to_string()));
        }
        if self.patches.contains_key(&patch.fixture_id) {
            return Err(DmxRdmError::DuplicateFixtureId(patch.fixture_id));
        }
        self.patches.insert(patch.fixture_id.clone(), patch);
        Ok(())
    }

    pub fn add_patch_strict(&mut self, patch: FixturePatch) -> Result<(), DmxRdmError> {
        let (new_start, new_end) = patch.channel_range()?;
        if let Some(profile) = self.profiles.get(&patch.profile_id)
            && profile.footprint != patch.footprint
        {
            return Err(DmxRdmError::PatchConflict(format!(
                "灯具 {} 占用 {} 通道，与模板 {} 声明的 {} 通道不一致",
                patch.fixture_id, patch.footprint, profile.profile_id, profile.footprint
            )));
        }
        if self.patches.contains_key(&patch.fixture_id) {
            return Err(DmxRdmError::DuplicateFixtureId(patch.fixture_id));
        }
        for existing in self.patches.values() {
            if !existing.enabled || !patch.enabled {
                continue;
            }
            if let (Some(a), Some(b)) = (existing.rdm_uid, patch.rdm_uid)
                && a == b
            {
                return Err(DmxRdmError::PatchConflict(format!(
                    "灯具 {} 与 {} 绑定了相同的 RDM UID：{a}",
                    patch.fixture_id, existing.fixture_id
                )));
            }
            if existing.universe == patch.universe
                && let Ok((ex_start, ex_end)) = existing.channel_range()
                && new_start <= ex_end
                && ex_start <= new_end
            {
                let overlap_start = new_start.max(ex_start);
                let overlap_end = new_end.min(ex_end);
                return Err(DmxRdmError::PatchConflict(format!(
                    "域 {} 通道 {overlap_start}..={overlap_end} 与灯具 {} 冲突",
                    patch.universe, existing.fixture_id
                )));
            }
        }
        self.patches.insert(patch.fixture_id.clone(), patch);
        Ok(())
    }

    pub fn remove_patch(&mut self, fixture_id: &str) -> Result<FixturePatch, DmxRdmError> {
        self.patches
            .remove(fixture_id)
            .ok_or_else(|| DmxRdmError::FixtureNotFound(fixture_id.to_string()))
    }

    pub fn detect_conflicts(&self) -> Vec<PatchConflict> {
        let mut conflicts = Vec::new();
        let mut uid_owners: BTreeMap<RdmUid, Vec<String>> = BTreeMap::new();
        let items: Vec<&FixturePatch> = self.patches.values().collect();

        for patch in &items {
            if let Some(profile) = self.profiles.get(&patch.profile_id)
                && profile.footprint != patch.footprint
            {
                conflicts.push(PatchConflict {
                    kind: PatchConflictKind::ProfileFootprintMismatch,
                    severity: ConflictSeverity::Warning,
                    universe: patch.universe,
                    channel_start: patch.start_channel,
                    channel_end: patch.start_channel,
                    fixture_ids: vec![patch.fixture_id.clone()],
                    message_zh: format!(
                        "灯具 {} 通道占用数 {} 与模板 {} 声明 {} 不一致",
                        patch.fixture_id, patch.footprint, profile.profile_id, profile.footprint
                    ),
                });
            }
            if patch.end_channel().is_err() {
                conflicts.push(PatchConflict {
                    kind: PatchConflictKind::OutOfUniverseBounds,
                    severity: ConflictSeverity::Error,
                    universe: patch.universe,
                    channel_start: patch.start_channel,
                    channel_end: patch
                        .start_channel
                        .saturating_add(patch.footprint)
                        .saturating_sub(1),
                    fixture_ids: vec![patch.fixture_id.clone()],
                    message_zh: format!(
                        "灯具 {} 地址段超出域 {} 的 1..=512 范围",
                        patch.fixture_id, patch.universe
                    ),
                });
            }
            if let Some(uid) = patch.rdm_uid {
                uid_owners
                    .entry(uid)
                    .or_default()
                    .push(patch.fixture_id.clone());
            }
        }

        for (uid, owners) in uid_owners {
            if owners.len() > 1 {
                conflicts.push(PatchConflict {
                    kind: PatchConflictKind::DuplicateRdmUid,
                    severity: ConflictSeverity::Error,
                    universe: 0,
                    channel_start: 0,
                    channel_end: 0,
                    fixture_ids: owners.clone(),
                    message_zh: format!("RDM UID {uid} 被多个灯具重复绑定：{}", owners.join("、")),
                });
            }
        }

        for i in 0..items.len() {
            let lhs = items[i];
            if !lhs.enabled {
                continue;
            }
            let Ok((ls, le)) = lhs.channel_range() else {
                continue;
            };
            for rhs in &items[i.saturating_add(1)..] {
                if !rhs.enabled || lhs.universe != rhs.universe {
                    continue;
                }
                let Ok((rs, re)) = rhs.channel_range() else {
                    continue;
                };
                if ls <= re && rs <= le {
                    let overlap_start = ls.max(rs);
                    let overlap_end = le.min(re);
                    conflicts.push(PatchConflict {
                        kind: PatchConflictKind::AddressOverlap,
                        severity: ConflictSeverity::Error,
                        universe: lhs.universe,
                        channel_start: overlap_start,
                        channel_end: overlap_end,
                        fixture_ids: vec![lhs.fixture_id.clone(), rhs.fixture_id.clone()],
                        message_zh: format!(
                            "域 {} 通道 {overlap_start}..={overlap_end} 存在配接重叠：{} 与 {}",
                            lhs.universe, lhs.fixture_id, rhs.fixture_id
                        ),
                    });
                }
            }
        }

        conflicts
    }

    pub fn reconcile_with_rdm(
        &self,
        universe: u16,
        discovered: &BTreeMap<RdmUid, RdmDiscoveredDevice>,
    ) -> Vec<PatchConflict> {
        let mut findings = Vec::new();
        let mut patched_uids: BTreeSet<RdmUid> = BTreeSet::new();

        for patch in self.patches.values() {
            if patch.universe != universe {
                continue;
            }
            let Some(uid) = patch.rdm_uid else {
                continue;
            };
            patched_uids.insert(uid);
            if let Some(dev) = discovered.get(&uid)
                && let Some(actual_addr) = dev.dmx_start_address
                && actual_addr != patch.start_channel
            {
                findings.push(PatchConflict {
                    kind: PatchConflictKind::RdmAddressMismatch,
                    severity: ConflictSeverity::Warning,
                    universe,
                    channel_start: patch.start_channel,
                    channel_end: actual_addr,
                    fixture_ids: vec![patch.fixture_id.clone()],
                    message_zh: format!(
                        "灯具 {} 配接起始地址为 {}，但 RDM 设备 {uid} 实际地址为 {actual_addr}",
                        patch.fixture_id, patch.start_channel
                    ),
                });
            }
        }

        for (uid, dev) in discovered {
            if !patched_uids.contains(uid) {
                let start = match dev.dmx_start_address {
                    Some(v) => v,
                    None => 0,
                };
                findings.push(PatchConflict {
                    kind: PatchConflictKind::OrphanRdmDevice,
                    severity: ConflictSeverity::Warning,
                    universe,
                    channel_start: start,
                    channel_end: start.saturating_add(dev.footprint).saturating_sub(1),
                    fixture_ids: Vec::new(),
                    message_zh: format!(
                        "域 {universe} 发现未配接的 RDM 设备：{uid}（{}）",
                        dev.label
                    ),
                });
            }
        }

        findings
    }

    pub fn occupancy_map(&self, universe: u16) -> Result<BTreeMap<u16, Vec<String>>, DmxRdmError> {
        validate_universe(universe)?;
        let mut map: BTreeMap<u16, Vec<String>> = BTreeMap::new();
        for patch in self.patches.values() {
            if !patch.enabled || patch.universe != universe {
                continue;
            }
            if let Ok((start, end)) = patch.channel_range() {
                for ch in start..=end {
                    map.entry(ch).or_default().push(patch.fixture_id.clone());
                }
            }
        }
        Ok(map)
    }

    pub fn suggest_next_free_channel(
        &self,
        universe: u16,
        footprint: u16,
    ) -> Result<Option<u16>, DmxRdmError> {
        validate_universe(universe)?;
        if footprint == 0 || footprint > DMX_MAX_CHANNEL {
            return Err(DmxRdmError::InvalidPatchFootprint(footprint));
        }
        let occupied = self.occupancy_map(universe)?;
        let mut run_start: Option<u16> = None;
        let mut run_len = 0u16;
        for ch in 1..=DMX_MAX_CHANNEL {
            if occupied.contains_key(&ch) {
                run_start = None;
                run_len = 0;
            } else {
                if run_start.is_none() {
                    run_start = Some(ch);
                }
                run_len = run_len.saturating_add(1);
                if run_len >= footprint {
                    return Ok(run_start);
                }
            }
        }
        Ok(None)
    }

    pub fn audit_universe(&self, universe: u16) -> Result<UniversePatchAudit, DmxRdmError> {
        let map = self.occupancy_map(universe)?;
        let fixture_count = self
            .patches
            .values()
            .filter(|p| p.enabled && p.universe == universe)
            .count();
        let used_channels = map.len();
        let free_channels = DMX_CHANNEL_COUNT.saturating_sub(used_channels);
        let overlap_channels = map.values().filter(|ids| ids.len() > 1).count();
        let utilization_ratio = used_channels as f64 / DMX_CHANNEL_COUNT as f64;
        Ok(UniversePatchAudit {
            universe,
            fixture_count,
            used_channels,
            free_channels,
            overlap_channels,
            utilization_ratio,
        })
    }

    pub fn apply_fixture_values(
        &self,
        fixture_id: &str,
        values: &[u8],
        frame: &mut DmxFrame,
    ) -> Result<(), DmxRdmError> {
        let patch = self
            .patches
            .get(fixture_id)
            .ok_or_else(|| DmxRdmError::FixtureNotFound(fixture_id.to_string()))?;
        if patch.universe != frame.universe {
            return Err(DmxRdmError::PatchConflict(format!(
                "灯具 {} 属于域 {}，无法写入域 {} 的 DMX 帧",
                patch.fixture_id, patch.universe, frame.universe
            )));
        }
        let expected = usize::from(patch.footprint);
        if values.len() != expected {
            return Err(DmxRdmError::ValueLengthMismatch {
                expected,
                actual: values.len(),
            });
        }
        let profile = self.profiles.get(&patch.profile_id);
        let mut transformed = values.to_vec();
        if let Some(prof) = profile {
            for (idx, role) in prof.channels.iter().enumerate() {
                if let Some(slot) = transformed.get_mut(idx) {
                    if (*role == ChannelRole::Pan && patch.inverted_pan)
                        || (*role == ChannelRole::Tilt && patch.inverted_tilt)
                    {
                        *slot = u8::MAX.saturating_sub(*slot);
                    }
                }
            }
        }
        frame.set_channel_range(patch.start_channel, &transformed)
    }
}

fn validate_universe(universe: u16) -> Result<(), DmxRdmError> {
    if universe == 0 || universe > 63_999 {
        return Err(DmxRdmError::InvalidUniverse(universe));
    }
    Ok(())
}

fn channel_to_index(channel: u16) -> Result<usize, DmxRdmError> {
    if channel == 0 || channel > DMX_MAX_CHANNEL {
        return Err(DmxRdmError::InvalidChannel(channel));
    }
    Ok(usize::from(channel.saturating_sub(1)))
}

#[cfg(test)]
mod tests;
