use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_NON_REALTIME_ID: u8 = 0x7E;
const UNIVERSAL_REALTIME_ID: u8 = 0x7F;
const BROADCAST_DEVICE_ID: u8 = 0x7F;
const SUB_ID_GENERAL_INFO: u8 = 0x06;
const SUB_ID_IDENTITY_REQUEST: u8 = 0x01;
const SUB_ID_IDENTITY_REPLY: u8 = 0x02;
const MAX_DATA_BYTE: u8 = 0x7F;
const MAX_U14: u16 = 0x3FFF;
const MAX_SYSEX_FRAME_BYTES: usize = 4096;
const DEFAULT_MAX_PACKET_PAYLOAD: usize = 128;
const DEFAULT_HANDSHAKE_TIMEOUT_MS: u64 = 1500;
const DEFAULT_MAX_PROBE_RETRIES: u8 = 3;
const MAX_IN_FLIGHT_HANDSHAKES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerId {
    Standard(u8),
    Extended([u8; 3]),
    UniversalNonRealtime,
    UniversalRealtime,
}

impl ManufacturerId {
    pub fn from_standard(id: u8) -> Result<Self, SysexRouterError> {
        match id {
            0x01..=0x7D => Ok(Self::Standard(id)),
            UNIVERSAL_NON_REALTIME_ID => Ok(Self::UniversalNonRealtime),
            UNIVERSAL_REALTIME_ID => Ok(Self::UniversalRealtime),
            _ => Err(SysexRouterError::InvalidManufacturerId),
        }
    }

    pub fn from_extended(mid: u8, lsb: u8) -> Result<Self, SysexRouterError> {
        if mid > MAX_DATA_BYTE || lsb > MAX_DATA_BYTE || (mid == 0 && lsb == 0) {
            return Err(SysexRouterError::InvalidManufacturerId);
        }
        Ok(Self::Extended([0x00, mid, lsb]))
    }

    pub fn is_universal(&self) -> bool {
        matches!(self, Self::UniversalNonRealtime | Self::UniversalRealtime)
    }

    pub fn encoded_len(&self) -> usize {
        match self {
            Self::Extended(_) => 3,
            _ => 1,
        }
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        match self {
            Self::Standard(id) => out.push(*id),
            Self::Extended(bytes) => out.extend_from_slice(bytes),
            Self::UniversalNonRealtime => out.push(UNIVERSAL_NON_REALTIME_ID),
            Self::UniversalRealtime => out.push(UNIVERSAL_REALTIME_ID),
        }
    }

    pub fn parse_at(bytes: &[u8]) -> Result<(Self, usize), SysexRouterError> {
        let first = *bytes
            .first()
            .ok_or(SysexRouterError::InvalidManufacturerId)?;
        if first == 0x00 {
            if bytes.len() < 3 {
                return Err(SysexRouterError::InvalidManufacturerId);
            }
            let id = Self::from_extended(bytes[1], bytes[2])?;
            Ok((id, 3))
        } else {
            let id = Self::from_standard(first)?;
            Ok((id, 1))
        }
    }
}

impl fmt::Display for ManufacturerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Standard(id) => write!(f, "{:02X}", id),
            Self::Extended([a, b, c]) => write!(f, "{:02X}:{:02X}:{:02X}", a, b, c),
            Self::UniversalNonRealtime => write!(f, "7E"),
            Self::UniversalRealtime => write!(f, "7F"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandshakeState {
    Idle,
    Probing,
    AwaitingReply,
    Identified,
    TimedOut,
    Failed,
}

impl fmt::Display for HandshakeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Idle => "空闲",
            Self::Probing => "探测中",
            Self::AwaitingReply => "等待应答",
            Self::Identified => "已识别",
            Self::TimedOut => "已超时",
            Self::Failed => "已失败",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexRouterError {
    EmptyFrame,
    InvalidStartByte {
        found: u8,
    },
    InvalidEndByte {
        found: u8,
    },
    NonDataByte {
        index: usize,
        value: u8,
    },
    FrameTooLarge {
        len: usize,
        max: usize,
    },
    InvalidDeviceId {
        value: u8,
    },
    InvalidManufacturerId,
    InvalidU14Value {
        value: u16,
    },
    InvalidVersionByte {
        index: usize,
        value: u8,
    },
    InvalidIdentityRequest,
    InvalidIdentityReply,
    ChecksumMismatch {
        expected: u8,
        actual: u8,
    },
    InvalidPacketConfig,
    EmptyPayload,
    OutOfOrderPacket {
        expected: u16,
        actual: u16,
    },
    DuplicatePacket {
        sequence: u16,
    },
    PacketCountMismatch {
        expected: u16,
        actual: u16,
    },
    UnknownReassemblySession {
        session_id: u32,
    },
    ReassemblySizeOverflow {
        total: usize,
        max: usize,
    },
    HandshakeNotFound {
        port_id: u16,
        device_id: u8,
    },
    HandshakeLimitReached {
        max: usize,
    },
    InvalidStateTransition {
        from: HandshakeState,
        event: &'static str,
    },
    DuplicateRouteRule {
        manufacturer: ManufacturerId,
        device_family: Option<u16>,
    },
    RouteTargetEmpty,
    RouteNotFound {
        manufacturer: ManufacturerId,
    },
}

impl fmt::Display for SysexRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "SysEx 帧为空"),
            Self::InvalidStartByte { found } => {
                write!(f, "SysEx 起始字节非法：期望 0xF0，实际 0x{:02X}", found)
            }
            Self::InvalidEndByte { found } => {
                write!(f, "SysEx 结束字节非法：期望 0xF7，实际 0x{:02X}", found)
            }
            Self::NonDataByte { index, value } => {
                write!(
                    f,
                    "SysEx 载荷第 {} 字节超出 7 位范围：0x{:02X}",
                    index, value
                )
            }
            Self::FrameTooLarge { len, max } => {
                write!(f, "SysEx 帧长度超出上限：{} > {}", len, max)
            }
            Self::InvalidDeviceId { value } => {
                write!(f, "MIDI 设备 ID 非法：0x{:02X}", value)
            }
            Self::InvalidManufacturerId => write!(f, "MIDI 厂商 ID 非法"),
            Self::InvalidU14Value { value } => {
                write!(f, "14 位编码数值超出上限：{}", value)
            }
            Self::InvalidVersionByte { index, value } => {
                write!(f, "固件版本第 {} 字节超出 7 位范围：0x{:02X}", index, value)
            }
            Self::InvalidIdentityRequest => write!(f, "设备身份请求帧格式非法"),
            Self::InvalidIdentityReply => write!(f, "设备身份应答帧格式非法"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "SysEx 分包校验和不匹配：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
            Self::InvalidPacketConfig => write!(f, "SysEx 分包配置非法"),
            Self::EmptyPayload => write!(f, "SysEx 分包载荷为空"),
            Self::OutOfOrderPacket { expected, actual } => {
                write!(f, "SysEx 分包序号乱序：期望 {}，实际 {}", expected, actual)
            }
            Self::DuplicatePacket { sequence } => {
                write!(f, "SysEx 分包序号重复：{}", sequence)
            }
            Self::PacketCountMismatch { expected, actual } => {
                write!(f, "SysEx 总包数不一致：期望 {}，实际 {}", expected, actual)
            }
            Self::UnknownReassemblySession { session_id } => {
                write!(f, "未找到重组会话：{}", session_id)
            }
            Self::ReassemblySizeOverflow { total, max } => {
                write!(f, "SysEx 重组字节数超出上限：{} > {}", total, max)
            }
            Self::HandshakeNotFound { port_id, device_id } => {
                write!(
                    f,
                    "未找到握手会话：端口 {}，设备 0x{:02X}",
                    port_id, device_id
                )
            }
            Self::HandshakeLimitReached { max } => {
                write!(f, "并发握手会话数已达上限：{}", max)
            }
            Self::InvalidStateTransition { from, event } => {
                write!(
                    f,
                    "握手状态迁移非法：当前状态「{}」，事件「{}」",
                    from, event
                )
            }
            Self::DuplicateRouteRule {
                manufacturer,
                device_family,
            } => {
                write!(
                    f,
                    "厂商路由规则重复：厂商 {}，设备族 {:?}",
                    manufacturer, device_family
                )
            }
            Self::RouteTargetEmpty => write!(f, "厂商路由目标处理器名称为空"),
            Self::RouteNotFound { manufacturer } => {
                write!(f, "未匹配到厂商路由规则：{}", manufacturer)
            }
        }
    }
}

impl Error for SysexRouterError {}

pub fn compute_sysex_checksum(payload: &[u8]) -> Result<u8, SysexRouterError> {
    let mut sum: u32 = 0;
    for (index, &byte) in payload.iter().enumerate() {
        if byte > MAX_DATA_BYTE && index != 0 && byte != SYSEX_END {
            return Err(SysexRouterError::NonDataByte { index, value: byte });
        }
        sum = sum.wrapping_add(u32::from(byte));
    }
    let remainder = (sum & 0x7F) as u8;
    Ok((128u8.wrapping_sub(remainder)) & 0x7F)
}

pub fn verify_sysex_checksum(payload: &[u8], checksum: u8) -> Result<(), SysexRouterError> {
    if checksum > MAX_DATA_BYTE {
        return Err(SysexRouterError::ChecksumMismatch {
            expected: compute_sysex_checksum(payload)?,
            actual: checksum,
        });
    }
    let expected = compute_sysex_checksum(payload)?;
    if expected != checksum {
        return Err(SysexRouterError::ChecksumMismatch {
            expected,
            actual: checksum,
        });
    }
    Ok(())
}

pub fn validate_frame_envelope(frame: &[u8], max_bytes: usize) -> Result<&[u8], SysexRouterError> {
    if frame.is_empty() {
        return Err(SysexRouterError::EmptyFrame);
    }
    if frame.len() > max_bytes {
        return Err(SysexRouterError::FrameTooLarge {
            len: frame.len(),
            max: max_bytes,
        });
    }
    if frame[0] != SYSEX_START {
        return Err(SysexRouterError::InvalidStartByte { found: frame[0] });
    }
    let last = frame[frame.len() - 1];
    if last != SYSEX_END {
        return Err(SysexRouterError::InvalidEndByte { found: last });
    }
    let inner = &frame[1..frame.len() - 1];
    for (offset, &byte) in inner.iter().enumerate() {
        if byte > MAX_DATA_BYTE {
            return Err(SysexRouterError::NonDataByte {
                index: offset + 1,
                value: byte,
            });
        }
    }
    Ok(inner)
}

pub fn encode_u14_le(value: u16) -> Result<[u8; 2], SysexRouterError> {
    if value > MAX_U14 {
        return Err(SysexRouterError::InvalidU14Value { value });
    }
    Ok([(value & 0x7F) as u8, ((value >> 7) & 0x7F) as u8])
}

pub fn decode_u14_le(lsb: u8, msb: u8) -> Result<u16, SysexRouterError> {
    if lsb > MAX_DATA_BYTE {
        return Err(SysexRouterError::NonDataByte {
            index: 0,
            value: lsb,
        });
    }
    if msb > MAX_DATA_BYTE {
        return Err(SysexRouterError::NonDataByte {
            index: 1,
            value: msb,
        });
    }
    Ok(u16::from(lsb) | (u16::from(msb) << 7))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceIdentityRequest {
    pub device_id: u8,
}

impl DeviceIdentityRequest {
    pub fn new(device_id: u8) -> Result<Self, SysexRouterError> {
        if device_id > MAX_DATA_BYTE {
            return Err(SysexRouterError::InvalidDeviceId { value: device_id });
        }
        Ok(Self { device_id })
    }

    pub fn broadcast() -> Self {
        Self {
            device_id: BROADCAST_DEVICE_ID,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, SysexRouterError> {
        if self.device_id > MAX_DATA_BYTE {
            return Err(SysexRouterError::InvalidDeviceId {
                value: self.device_id,
            });
        }
        Ok(vec![
            SYSEX_START,
            UNIVERSAL_NON_REALTIME_ID,
            self.device_id,
            SUB_ID_GENERAL_INFO,
            SUB_ID_IDENTITY_REQUEST,
            SYSEX_END,
        ])
    }

    pub fn decode(frame: &[u8]) -> Result<Self, SysexRouterError> {
        let inner = validate_frame_envelope(frame, MAX_SYSEX_FRAME_BYTES)?;
        if inner.len() != 4 {
            return Err(SysexRouterError::InvalidIdentityRequest);
        }
        if inner[0] != UNIVERSAL_NON_REALTIME_ID
            || inner[2] != SUB_ID_GENERAL_INFO
            || inner[3] != SUB_ID_IDENTITY_REQUEST
        {
            return Err(SysexRouterError::InvalidIdentityRequest);
        }
        Self::new(inner[1])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceIdentityReply {
    pub device_id: u8,
    pub manufacturer: ManufacturerId,
    pub family_code: u16,
    pub member_code: u16,
    pub software_revision: [u8; 4],
}

impl DeviceIdentityReply {
    pub fn new(
        device_id: u8,
        manufacturer: ManufacturerId,
        family_code: u16,
        member_code: u16,
        software_revision: [u8; 4],
    ) -> Result<Self, SysexRouterError> {
        if device_id > MAX_DATA_BYTE {
            return Err(SysexRouterError::InvalidDeviceId { value: device_id });
        }
        if manufacturer.is_universal() {
            return Err(SysexRouterError::InvalidManufacturerId);
        }
        if family_code > MAX_U14 {
            return Err(SysexRouterError::InvalidU14Value { value: family_code });
        }
        if member_code > MAX_U14 {
            return Err(SysexRouterError::InvalidU14Value { value: member_code });
        }
        for (index, &byte) in software_revision.iter().enumerate() {
            if byte > MAX_DATA_BYTE {
                return Err(SysexRouterError::InvalidVersionByte { index, value: byte });
            }
        }
        Ok(Self {
            device_id,
            manufacturer,
            family_code,
            member_code,
            software_revision,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, SysexRouterError> {
        let family = encode_u14_le(self.family_code)?;
        let member = encode_u14_le(self.member_code)?;
        if self.device_id > MAX_DATA_BYTE {
            return Err(SysexRouterError::InvalidDeviceId {
                value: self.device_id,
            });
        }
        if self.manufacturer.is_universal() {
            return Err(SysexRouterError::InvalidManufacturerId);
        }
        for (index, &byte) in self.software_revision.iter().enumerate() {
            if byte > MAX_DATA_BYTE {
                return Err(SysexRouterError::InvalidVersionByte { index, value: byte });
            }
        }
        let mut out = Vec::with_capacity(14 + self.manufacturer.encoded_len());
        out.push(SYSEX_START);
        out.push(UNIVERSAL_NON_REALTIME_ID);
        out.push(self.device_id);
        out.push(SUB_ID_GENERAL_INFO);
        out.push(SUB_ID_IDENTITY_REPLY);
        self.manufacturer.encode_into(&mut out);
        out.extend_from_slice(&family);
        out.extend_from_slice(&member);
        out.extend_from_slice(&self.software_revision);
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn decode(frame: &[u8]) -> Result<Self, SysexRouterError> {
        let inner = validate_frame_envelope(frame, MAX_SYSEX_FRAME_BYTES)?;
        if inner.len() < 13 {
            return Err(SysexRouterError::InvalidIdentityReply);
        }
        if inner[0] != UNIVERSAL_NON_REALTIME_ID
            || inner[2] != SUB_ID_GENERAL_INFO
            || inner[3] != SUB_ID_IDENTITY_REPLY
        {
            return Err(SysexRouterError::InvalidIdentityReply);
        }
        let (manufacturer, consumed) = ManufacturerId::parse_at(&inner[4..])?;
        let tail_start = 4 + consumed;
        if inner.len() != tail_start + 8 {
            return Err(SysexRouterError::InvalidIdentityReply);
        }
        let family_code = decode_u14_le(inner[tail_start], inner[tail_start + 1])?;
        let member_code = decode_u14_le(inner[tail_start + 2], inner[tail_start + 3])?;
        let software_revision = [
            inner[tail_start + 4],
            inner[tail_start + 5],
            inner[tail_start + 6],
            inner[tail_start + 7],
        ];
        Self::new(
            inner[1],
            manufacturer,
            family_code,
            member_code,
            software_revision,
        )
    }

    pub fn matches_request(&self, request: &DeviceIdentityRequest) -> bool {
        request.device_id == BROADCAST_DEVICE_ID || request.device_id == self.device_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketConfig {
    pub max_payload_bytes: usize,
    pub max_total_bytes: usize,
}

impl PacketConfig {
    pub fn default_config() -> Self {
        Self {
            max_payload_bytes: DEFAULT_MAX_PACKET_PAYLOAD,
            max_total_bytes: MAX_SYSEX_FRAME_BYTES,
        }
    }

    pub fn new(max_payload_bytes: usize, max_total_bytes: usize) -> Result<Self, SysexRouterError> {
        if max_payload_bytes == 0 || max_total_bytes == 0 || max_payload_bytes > max_total_bytes {
            return Err(SysexRouterError::InvalidPacketConfig);
        }
        Ok(Self {
            max_payload_bytes,
            max_total_bytes,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexPacket {
    pub session_id: u32,
    pub sequence: u16,
    pub total_packets: u16,
    pub payload: Vec<u8>,
    pub checksum: u8,
}

impl SysexPacket {
    pub fn verify_checksum(&self) -> Result<(), SysexRouterError> {
        verify_sysex_checksum(&self.payload, self.checksum)
    }
}

pub fn split_sysex_frame(
    session_id: u32,
    frame: &[u8],
    config: PacketConfig,
) -> Result<Vec<SysexPacket>, SysexRouterError> {
    if config.max_payload_bytes == 0 || config.max_payload_bytes > config.max_total_bytes {
        return Err(SysexRouterError::InvalidPacketConfig);
    }
    validate_frame_envelope(frame, config.max_total_bytes)?;
    let total_chunks = frame.chunks(config.max_payload_bytes).count();
    let total_packets =
        u16::try_from(total_chunks).map_err(|_| SysexRouterError::FrameTooLarge {
            len: frame.len(),
            max: config.max_total_bytes,
        })?;
    let mut packets = Vec::with_capacity(total_chunks);
    for (index, chunk) in frame.chunks(config.max_payload_bytes).enumerate() {
        let sequence = u16::try_from(index).map_err(|_| SysexRouterError::InvalidPacketConfig)?;
        let checksum = compute_sysex_checksum(chunk)?;
        packets.push(SysexPacket {
            session_id,
            sequence,
            total_packets,
            payload: chunk.to_vec(),
            checksum,
        });
    }
    Ok(packets)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReassemblyStatus {
    InProgress { received: u16, total: u16 },
    Completed(Vec<u8>),
}

#[derive(Debug, Clone)]
struct ActiveReassembly {
    total_packets: u16,
    next_sequence: u16,
    last_activity_ms: u64,
    buffer: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ReassemblyBuffer {
    config: PacketConfig,
    sessions: BTreeMap<u32, ActiveReassembly>,
}

impl ReassemblyBuffer {
    pub fn new(config: PacketConfig) -> Result<Self, SysexRouterError> {
        if config.max_payload_bytes == 0 || config.max_payload_bytes > config.max_total_bytes {
            return Err(SysexRouterError::InvalidPacketConfig);
        }
        Ok(Self {
            config,
            sessions: BTreeMap::new(),
        })
    }

    pub fn ingest(
        &mut self,
        packet: SysexPacket,
        now_ms: u64,
    ) -> Result<ReassemblyStatus, SysexRouterError> {
        if packet.total_packets == 0 {
            return Err(SysexRouterError::InvalidPacketConfig);
        }
        if packet.payload.is_empty() {
            return Err(SysexRouterError::EmptyPayload);
        }
        if packet.payload.len() > self.config.max_payload_bytes {
            return Err(SysexRouterError::FrameTooLarge {
                len: packet.payload.len(),
                max: self.config.max_payload_bytes,
            });
        }
        packet.verify_checksum()?;

        let session_id = packet.session_id;
        let is_new = !self.sessions.contains_key(&session_id);
        if is_new {
            if packet.sequence != 0 {
                return Err(SysexRouterError::OutOfOrderPacket {
                    expected: 0,
                    actual: packet.sequence,
                });
            }
            if packet.payload.len() > self.config.max_total_bytes {
                return Err(SysexRouterError::ReassemblySizeOverflow {
                    total: packet.payload.len(),
                    max: self.config.max_total_bytes,
                });
            }
            let entry = ActiveReassembly {
                total_packets: packet.total_packets,
                next_sequence: 1,
                last_activity_ms: now_ms,
                buffer: packet.payload,
            };
            if entry.total_packets == 1 {
                validate_frame_envelope(&entry.buffer, self.config.max_total_bytes)?;
                return Ok(ReassemblyStatus::Completed(entry.buffer));
            }
            self.sessions.insert(session_id, entry);
            return Ok(ReassemblyStatus::InProgress {
                received: 1,
                total: packet.total_packets,
            });
        }

        let entry = match self.sessions.get_mut(&session_id) {
            Some(found) => found,
            None => return Err(SysexRouterError::UnknownReassemblySession { session_id }),
        };
        if packet.total_packets != entry.total_packets {
            return Err(SysexRouterError::PacketCountMismatch {
                expected: entry.total_packets,
                actual: packet.total_packets,
            });
        }
        if packet.sequence < entry.next_sequence {
            return Err(SysexRouterError::DuplicatePacket {
                sequence: packet.sequence,
            });
        }
        if packet.sequence != entry.next_sequence {
            return Err(SysexRouterError::OutOfOrderPacket {
                expected: entry.next_sequence,
                actual: packet.sequence,
            });
        }
        let next_total = entry.buffer.len().checked_add(packet.payload.len()).ok_or(
            SysexRouterError::ReassemblySizeOverflow {
                total: usize::MAX,
                max: self.config.max_total_bytes,
            },
        )?;
        if next_total > self.config.max_total_bytes {
            return Err(SysexRouterError::ReassemblySizeOverflow {
                total: next_total,
                max: self.config.max_total_bytes,
            });
        }
        entry.buffer.extend_from_slice(&packet.payload);
        entry.next_sequence = entry.next_sequence.saturating_add(1);
        entry.last_activity_ms = now_ms;

        if entry.next_sequence == entry.total_packets {
            let finished = match self.sessions.remove(&session_id) {
                Some(removed) => removed.buffer,
                None => return Err(SysexRouterError::UnknownReassemblySession { session_id }),
            };
            validate_frame_envelope(&finished, self.config.max_total_bytes)?;
            return Ok(ReassemblyStatus::Completed(finished));
        }

        Ok(ReassemblyStatus::InProgress {
            received: entry.next_sequence,
            total: entry.total_packets,
        })
    }

    pub fn active_sessions(&self) -> usize {
        self.sessions.len()
    }

    pub fn abort_session(&mut self, session_id: u32) -> Result<(), SysexRouterError> {
        if self.sessions.remove(&session_id).is_none() {
            return Err(SysexRouterError::UnknownReassemblySession { session_id });
        }
        Ok(())
    }

    pub fn prune_expired(&mut self, now_ms: u64, timeout_ms: u64) -> Vec<u32> {
        let expired: Vec<u32> = self
            .sessions
            .iter()
            .filter(|(_, entry)| now_ms.saturating_sub(entry.last_activity_ms) >= timeout_ms)
            .map(|(session_id, _)| *session_id)
            .collect();
        for session_id in &expired {
            self.sessions.remove(session_id);
        }
        expired
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HandshakeKey {
    pub port_id: u16,
    pub device_id: u8,
}

impl HandshakeKey {
    pub fn new(port_id: u16, device_id: u8) -> Result<Self, SysexRouterError> {
        if device_id > MAX_DATA_BYTE {
            return Err(SysexRouterError::InvalidDeviceId { value: device_id });
        }
        Ok(Self { port_id, device_id })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandshakePolicy {
    pub timeout_ms: u64,
    pub max_retries: u8,
    pub max_sessions: usize,
}

impl HandshakePolicy {
    pub fn default_policy() -> Self {
        Self {
            timeout_ms: DEFAULT_HANDSHAKE_TIMEOUT_MS,
            max_retries: DEFAULT_MAX_PROBE_RETRIES,
            max_sessions: MAX_IN_FLIGHT_HANDSHAKES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeRecord {
    pub key: HandshakeKey,
    pub state: HandshakeState,
    pub attempts: u8,
    pub started_at_ms: u64,
    pub deadline_ms: u64,
    pub identity: Option<DeviceIdentityReply>,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeAction {
    Retry {
        key: HandshakeKey,
        request_frame: Vec<u8>,
        attempt: u8,
    },
    Expired {
        key: HandshakeKey,
    },
}

#[derive(Debug, Clone)]
pub struct HandshakeCoordinator {
    policy: HandshakePolicy,
    records: BTreeMap<HandshakeKey, HandshakeRecord>,
}

impl HandshakeCoordinator {
    pub fn new(policy: HandshakePolicy) -> Self {
        Self {
            policy,
            records: BTreeMap::new(),
        }
    }

    pub fn start_probe(
        &mut self,
        key: HandshakeKey,
        now_ms: u64,
    ) -> Result<Vec<u8>, SysexRouterError> {
        if let Some(existing) = self.records.get(&key) {
            if matches!(
                existing.state,
                HandshakeState::Probing | HandshakeState::AwaitingReply
            ) {
                return Err(SysexRouterError::InvalidStateTransition {
                    from: existing.state,
                    event: "发起探测",
                });
            }
        } else if self.records.len() >= self.policy.max_sessions {
            return Err(SysexRouterError::HandshakeLimitReached {
                max: self.policy.max_sessions,
            });
        }
        let req = DeviceIdentityRequest::new(key.device_id)?;
        let frame = req.encode()?;
        let record = HandshakeRecord {
            key,
            state: HandshakeState::AwaitingReply,
            attempts: 1,
            started_at_ms: now_ms,
            deadline_ms: now_ms.saturating_add(self.policy.timeout_ms),
            identity: None,
            failure_reason: None,
        };
        self.records.insert(key, record);
        Ok(frame)
    }

    pub fn handle_reply(
        &mut self,
        port_id: u16,
        frame: &[u8],
        now_ms: u64,
    ) -> Result<(HandshakeKey, DeviceIdentityReply), SysexRouterError> {
        let reply = DeviceIdentityReply::decode(frame)?;
        let exact_key = HandshakeKey::new(port_id, reply.device_id)?;
        let broadcast_key = HandshakeKey::new(port_id, BROADCAST_DEVICE_ID)?;
        let target_key = if self.records.contains_key(&exact_key) {
            exact_key
        } else if self.records.contains_key(&broadcast_key) {
            broadcast_key
        } else {
            return Err(SysexRouterError::HandshakeNotFound {
                port_id,
                device_id: reply.device_id,
            });
        };
        let record = match self.records.get_mut(&target_key) {
            Some(found) => found,
            None => {
                return Err(SysexRouterError::HandshakeNotFound {
                    port_id,
                    device_id: reply.device_id,
                });
            }
        };
        if !matches!(
            record.state,
            HandshakeState::Probing | HandshakeState::AwaitingReply
        ) {
            return Err(SysexRouterError::InvalidStateTransition {
                from: record.state,
                event: "收到身份应答",
            });
        }
        if now_ms > record.deadline_ms {
            record.state = HandshakeState::TimedOut;
            return Err(SysexRouterError::InvalidStateTransition {
                from: HandshakeState::TimedOut,
                event: "收到超时应答",
            });
        }
        record.state = HandshakeState::Identified;
        record.identity = Some(reply);
        record.failure_reason = None;
        Ok((target_key, reply))
    }

    pub fn tick_timeouts(&mut self, now_ms: u64) -> Vec<HandshakeAction> {
        let mut actions = Vec::new();
        for (key, record) in &mut self.records {
            if !matches!(
                record.state,
                HandshakeState::Probing | HandshakeState::AwaitingReply
            ) {
                continue;
            }
            if now_ms < record.deadline_ms {
                continue;
            }
            if record.attempts < self.policy.max_retries {
                if let Ok(req) = DeviceIdentityRequest::new(key.device_id)
                    && let Ok(request_frame) = req.encode()
                {
                    record.attempts = record.attempts.saturating_add(1);
                    record.deadline_ms = now_ms.saturating_add(self.policy.timeout_ms);
                    record.state = HandshakeState::AwaitingReply;
                    actions.push(HandshakeAction::Retry {
                        key: *key,
                        request_frame,
                        attempt: record.attempts,
                    });
                    continue;
                }
            }
            record.state = HandshakeState::TimedOut;
            record.failure_reason = Some("探测应答超时".to_string());
            actions.push(HandshakeAction::Expired { key: *key });
        }
        actions
    }

    pub fn mark_failed(
        &mut self,
        key: HandshakeKey,
        reason: String,
    ) -> Result<(), SysexRouterError> {
        let record = match self.records.get_mut(&key) {
            Some(found) => found,
            None => {
                return Err(SysexRouterError::HandshakeNotFound {
                    port_id: key.port_id,
                    device_id: key.device_id,
                });
            }
        };
        record.state = HandshakeState::Failed;
        record.failure_reason = Some(reason);
        Ok(())
    }

    pub fn record(&self, key: HandshakeKey) -> Option<&HandshakeRecord> {
        self.records.get(&key)
    }

    pub fn identified_devices(&self) -> Vec<&HandshakeRecord> {
        self.records
            .values()
            .filter(|rec| rec.state == HandshakeState::Identified)
            .collect()
    }

    pub fn remove_session(&mut self, key: HandshakeKey) -> Option<HandshakeRecord> {
        self.records.remove(&key)
    }

    pub fn summary_counts(&self) -> BTreeMap<HandshakeState, usize> {
        let mut counts = BTreeMap::new();
        for record in self.records.values() {
            let entry = counts.entry(record.state).or_insert(0);
            *entry += 1;
        }
        counts
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteRule {
    pub manufacturer: ManufacturerId,
    pub device_family: Option<u16>,
    pub target_handler: String,
    pub priority: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteDecision {
    pub target_handler: String,
    pub matched_manufacturer: ManufacturerId,
    pub matched_family: Option<u16>,
    pub priority: u16,
}

#[derive(Debug, Clone, Default)]
pub struct ManufacturerRouter {
    rules: BTreeMap<ManufacturerId, Vec<RouteRule>>,
    handlers: BTreeSet<String>,
}

impl ManufacturerRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_rule(&mut self, rule: RouteRule) -> Result<(), SysexRouterError> {
        if rule.target_handler.trim().is_empty() {
            return Err(SysexRouterError::RouteTargetEmpty);
        }
        if let Some(family) = rule.device_family
            && family > MAX_U14
        {
            return Err(SysexRouterError::InvalidU14Value { value: family });
        }
        let bucket = self.rules.entry(rule.manufacturer).or_default();
        if bucket
            .iter()
            .any(|existing| existing.device_family == rule.device_family)
        {
            return Err(SysexRouterError::DuplicateRouteRule {
                manufacturer: rule.manufacturer,
                device_family: rule.device_family,
            });
        }
        self.handlers.insert(rule.target_handler.clone());
        bucket.push(rule);
        bucket.sort_by(|left, right| {
            right
                .device_family
                .is_some()
                .cmp(&left.device_family.is_some())
                .then_with(|| right.priority.cmp(&left.priority))
        });
        Ok(())
    }

    pub fn set_rule_enabled(
        &mut self,
        manufacturer: ManufacturerId,
        device_family: Option<u16>,
        enabled: bool,
    ) -> Result<(), SysexRouterError> {
        let bucket = self
            .rules
            .get_mut(&manufacturer)
            .ok_or(SysexRouterError::RouteNotFound { manufacturer })?;
        let rule = bucket
            .iter_mut()
            .find(|item| item.device_family == device_family)
            .ok_or(SysexRouterError::RouteNotFound { manufacturer })?;
        rule.enabled = enabled;
        Ok(())
    }

    pub fn remove_rule(
        &mut self,
        manufacturer: ManufacturerId,
        device_family: Option<u16>,
    ) -> bool {
        let mut removed = false;
        let mut empty_bucket = false;
        if let Some(bucket) = self.rules.get_mut(&manufacturer) {
            let before = bucket.len();
            bucket.retain(|item| item.device_family != device_family);
            removed = bucket.len() < before;
            empty_bucket = bucket.is_empty();
        }
        if empty_bucket {
            self.rules.remove(&manufacturer);
        }
        if removed {
            self.rebuild_handlers();
        }
        removed
    }

    pub fn resolve_for_identity(
        &self,
        identity: &DeviceIdentityReply,
    ) -> Result<RouteDecision, SysexRouterError> {
        let bucket =
            self.rules
                .get(&identity.manufacturer)
                .ok_or(SysexRouterError::RouteNotFound {
                    manufacturer: identity.manufacturer,
                })?;
        let exact = bucket
            .iter()
            .find(|rule| rule.enabled && rule.device_family == Some(identity.family_code));
        let wildcard = bucket
            .iter()
            .find(|rule| rule.enabled && rule.device_family.is_none());
        let chosen = exact.or(wildcard).ok_or(SysexRouterError::RouteNotFound {
            manufacturer: identity.manufacturer,
        })?;
        Ok(RouteDecision {
            target_handler: chosen.target_handler.clone(),
            matched_manufacturer: chosen.manufacturer,
            matched_family: chosen.device_family,
            priority: chosen.priority,
        })
    }

    pub fn resolve_for_frame(&self, frame: &[u8]) -> Result<RouteDecision, SysexRouterError> {
        let inner = validate_frame_envelope(frame, MAX_SYSEX_FRAME_BYTES)?;
        let (manufacturer, _) = ManufacturerId::parse_at(inner)?;
        let bucket = self
            .rules
            .get(&manufacturer)
            .ok_or(SysexRouterError::RouteNotFound { manufacturer })?;
        let chosen = bucket
            .iter()
            .find(|rule| rule.enabled && rule.device_family.is_none())
            .or_else(|| bucket.iter().find(|rule| rule.enabled))
            .ok_or(SysexRouterError::RouteNotFound { manufacturer })?;
        Ok(RouteDecision {
            target_handler: chosen.target_handler.clone(),
            matched_manufacturer: chosen.manufacturer,
            matched_family: chosen.device_family,
            priority: chosen.priority,
        })
    }

    pub fn list_handlers(&self) -> BTreeSet<String> {
        self.handlers.clone()
    }

    pub fn rule_count(&self) -> usize {
        self.rules.values().map(Vec::len).sum()
    }

    fn rebuild_handlers(&mut self) {
        self.handlers.clear();
        for bucket in self.rules.values() {
            for rule in bucket {
                self.handlers.insert(rule.target_handler.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests;
