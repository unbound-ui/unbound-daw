use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const SYSEX_NON_REALTIME: u8 = 0x7E;
const SYSEX_EXTENDED_ID_PREFIX: u8 = 0x00;
const HANDSHAKE_ACK: u8 = 0x7F;
const HANDSHAKE_NAK: u8 = 0x7E;
const HANDSHAKE_CANCEL: u8 = 0x7D;
const HANDSHAKE_WAIT: u8 = 0x7C;
const HANDSHAKE_EOF: u8 = 0x7B;
const MAX_DATA_BYTE: u8 = 0x7F;
const MAX_PACKET_NUMBER_COUNT: usize = 128;
const MIDI_BYTE_DURATION_US: u64 = 320;
const DEFAULT_ROLAND_ID: u8 = 0x41;
const DEFAULT_YAMAHA_ID: u8 = 0x43;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexBulkDumpError {
    EmptyFrame,
    MissingStartByte { found: u8 },
    MissingEndByte { found: u8 },
    PrematureEndByte { index: usize },
    InvalidDataByte { index: usize, value: u8 },
    TruncatedManufacturerId,
    InvalidManufacturerIdByte { index: usize, value: u8 },
    FrameTooShort { actual: usize, minimum: usize },
    ChecksumMismatch { target: u8, actual: u8 },
    ChecksumRangeEmpty,
    InvalidPacketSize { size: usize },
    InvalidDelayMs { delay_ms: u64 },
    InvalidDeviceId { value: u8 },
    InvalidPacketNumber { value: u8 },
    TooManyPackets { count: usize, maximum: usize },
    EmptyDumpPayload,
    InvalidHandshakeOpcode { value: u8 },
    MismatchedDeviceId { target: u8, actual: u8 },
    MismatchedPacketNumber { target: u8, actual: u8 },
    InvalidStateTransition { state: String, event: String },
}

impl fmt::Display for SysexBulkDumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "SysEx 帧为空"),
            Self::MissingStartByte { found } => {
                write!(f, "SysEx 帧缺少起始字节 0xF0，实际为 0x{found:02X}")
            }
            Self::MissingEndByte { found } => {
                write!(f, "SysEx 帧缺少结束字节 0xF7，实际为 0x{found:02X}")
            }
            Self::PrematureEndByte { index } => {
                write!(f, "SysEx 帧在偏移 {index} 处提前出现结束字节 0xF7")
            }
            Self::InvalidDataByte { index, value } => {
                write!(
                    f,
                    "SysEx 载荷在偏移 {index} 处存在非法非 7-bit 字节 0x{value:02X}"
                )
            }
            Self::TruncatedManufacturerId => write!(f, "扩展厂商 ID 长度不足 3 字节"),
            Self::InvalidManufacturerIdByte { index, value } => {
                write!(f, "厂商 ID 在偏移 {index} 处存在非法字节 0x{value:02X}")
            }
            Self::FrameTooShort { actual, minimum } => {
                write!(
                    f,
                    "SysEx 帧长度过短：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::ChecksumMismatch { target, actual } => {
                write!(f, "校验和不匹配：应为 0x{target:02X}，实际 0x{actual:02X}")
            }
            Self::ChecksumRangeEmpty => write!(f, "校验和计算区间为空"),
            Self::InvalidPacketSize { size } => {
                write!(f, "无效的分包大小：{size} 字节")
            }
            Self::InvalidDelayMs { delay_ms } => {
                write!(f, "无效的包间延时：{delay_ms} 毫秒")
            }
            Self::InvalidDeviceId { value } => {
                write!(f, "无效的设备 ID：0x{value:02X}，必须为 7-bit 数值")
            }
            Self::InvalidPacketNumber { value } => {
                write!(f, "无效的包序号：0x{value:02X}，必须为 0..=127")
            }
            Self::TooManyPackets { count, maximum } => {
                write!(f, "分包数量超出上限：{count} 个，最多允许 {maximum} 个")
            }
            Self::EmptyDumpPayload => write!(f, "批量转储载荷不能为空"),
            Self::InvalidHandshakeOpcode { value } => {
                write!(f, "无效的握手指令字节：0x{value:02X}")
            }
            Self::MismatchedDeviceId { target, actual } => {
                write!(
                    f,
                    "握手设备 ID 不匹配：应为 0x{target:02X}，实际 0x{actual:02X}"
                )
            }
            Self::MismatchedPacketNumber { target, actual } => {
                write!(f, "握手包序号不匹配：应为 {target}，实际 {actual}")
            }
            Self::InvalidStateTransition { state, event } => {
                write!(f, "当前状态「{state}」无法处理事件「{event}」")
            }
        }
    }
}

impl Error for SysexBulkDumpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManufacturerId {
    Short(u8),
    Extended([u8; 3]),
}

impl ManufacturerId {
    pub fn roland() -> Self {
        Self::Short(DEFAULT_ROLAND_ID)
    }

    pub fn yamaha() -> Self {
        Self::Short(DEFAULT_YAMAHA_ID)
    }

    pub fn non_realtime() -> Self {
        Self::Short(SYSEX_NON_REALTIME)
    }

    pub fn parse(payload_after_f0: &[u8]) -> Result<(Self, usize), SysexBulkDumpError> {
        let first = match payload_after_f0.first() {
            Some(byte) => *byte,
            None => return Err(SysexBulkDumpError::TruncatedManufacturerId),
        };
        if first > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                index: 0,
                value: first,
            });
        }
        if first == SYSEX_EXTENDED_ID_PREFIX {
            if payload_after_f0.len() < 3 {
                return Err(SysexBulkDumpError::TruncatedManufacturerId);
            }
            let second = payload_after_f0[1];
            let third = payload_after_f0[2];
            if second > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                    index: 1,
                    value: second,
                });
            }
            if third > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                    index: 2,
                    value: third,
                });
            }
            if second == 0 && third == 0 {
                return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                    index: 2,
                    value: third,
                });
            }
            Ok((Self::Extended([first, second, third]), 3))
        } else {
            Ok((Self::Short(first), 1))
        }
    }

    pub fn validate(self) -> Result<(), SysexBulkDumpError> {
        match self {
            Self::Short(id) => {
                if id == 0 || id > MAX_DATA_BYTE {
                    return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                        index: 0,
                        value: id,
                    });
                }
                Ok(())
            }
            Self::Extended([b0, b1, b2]) => {
                if b0 != SYSEX_EXTENDED_ID_PREFIX {
                    return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                        index: 0,
                        value: b0,
                    });
                }
                if b1 > MAX_DATA_BYTE {
                    return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                        index: 1,
                        value: b1,
                    });
                }
                if b2 > MAX_DATA_BYTE || (b1 == 0 && b2 == 0) {
                    return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                        index: 2,
                        value: b2,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn to_bytes(self) -> Vec<u8> {
        match self {
            Self::Short(id) => vec![id],
            Self::Extended(bytes) => bytes.to_vec(),
        }
    }

    pub fn byte_len(self) -> usize {
        match self {
            Self::Short(_) => 1,
            Self::Extended(_) => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChecksumAlgorithm {
    RolandTwosComplement,
    YamahaSum7Bit,
    YamahaTwosComplement,
}

impl ChecksumAlgorithm {
    pub fn compute(self, bytes: &[u8]) -> Result<u8, SysexBulkDumpError> {
        if bytes.is_empty() {
            return Err(SysexBulkDumpError::ChecksumRangeEmpty);
        }
        let mut sum: u32 = 0;
        for (index, byte) in bytes.iter().enumerate() {
            if *byte > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidDataByte {
                    index,
                    value: *byte,
                });
            }
            sum = sum.wrapping_add(u32::from(*byte));
        }
        let mod_sum = (sum & 0x7F) as u8;
        match self {
            Self::RolandTwosComplement | Self::YamahaTwosComplement => {
                Ok((128u8.wrapping_sub(mod_sum)) & MAX_DATA_BYTE)
            }
            Self::YamahaSum7Bit => Ok(mod_sum),
        }
    }

    pub fn verify(self, bytes: &[u8], target_checksum: u8) -> Result<(), SysexBulkDumpError> {
        if target_checksum > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidDataByte {
                index: bytes.len(),
                value: target_checksum,
            });
        }
        let computed = self.compute(bytes)?;
        if computed != target_checksum {
            return Err(SysexBulkDumpError::ChecksumMismatch {
                target: computed,
                actual: target_checksum,
            });
        }
        Ok(())
    }

    pub fn verify_roland_zero_sum(bytes: &[u8], checksum: u8) -> Result<(), SysexBulkDumpError> {
        if bytes.is_empty() {
            return Err(SysexBulkDumpError::ChecksumRangeEmpty);
        }
        if checksum > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidDataByte {
                index: bytes.len(),
                value: checksum,
            });
        }
        let mut sum: u32 = 0;
        for (index, byte) in bytes.iter().enumerate() {
            if *byte > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidDataByte {
                    index,
                    value: *byte,
                });
            }
            sum = sum.wrapping_add(u32::from(*byte));
        }
        let total = sum.wrapping_add(u32::from(checksum)) & 0x7F;
        if total != 0 {
            let target = (128u8.wrapping_sub((sum & 0x7F) as u8)) & MAX_DATA_BYTE;
            return Err(SysexBulkDumpError::ChecksumMismatch {
                target,
                actual: checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexFrame {
    manufacturer_id: ManufacturerId,
    payload: Vec<u8>,
}

impl SysexFrame {
    pub fn new(
        manufacturer_id: ManufacturerId,
        payload: Vec<u8>,
    ) -> Result<Self, SysexBulkDumpError> {
        manufacturer_id.validate()?;
        for (index, byte) in payload.iter().enumerate() {
            if *byte > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidDataByte {
                    index,
                    value: *byte,
                });
            }
        }
        Ok(Self {
            manufacturer_id,
            payload,
        })
    }

    pub fn parse(raw: &[u8]) -> Result<Self, SysexBulkDumpError> {
        if raw.is_empty() {
            return Err(SysexBulkDumpError::EmptyFrame);
        }
        let first = raw[0];
        if first != SYSEX_START {
            return Err(SysexBulkDumpError::MissingStartByte { found: first });
        }
        let last_index = raw.len() - 1;
        let last = raw[last_index];
        if last != SYSEX_END {
            return Err(SysexBulkDumpError::MissingEndByte { found: last });
        }
        if raw.len() < 3 {
            return Err(SysexBulkDumpError::FrameTooShort {
                actual: raw.len(),
                minimum: 3,
            });
        }
        for (offset, byte) in raw[1..last_index].iter().enumerate() {
            if *byte == SYSEX_END {
                return Err(SysexBulkDumpError::PrematureEndByte { index: offset + 1 });
            }
            if *byte > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidDataByte {
                    index: offset + 1,
                    value: *byte,
                });
            }
        }
        let body = &raw[1..last_index];
        let (manufacturer_id, id_len) = ManufacturerId::parse(body)?;
        manufacturer_id.validate()?;
        let payload = body[id_len..].to_vec();
        Ok(Self {
            manufacturer_id,
            payload,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, SysexBulkDumpError> {
        self.manufacturer_id.validate()?;
        let mut out = Vec::with_capacity(self.wire_len());
        out.push(SYSEX_START);
        out.extend_from_slice(&self.manufacturer_id.to_bytes());
        for (index, byte) in self.payload.iter().enumerate() {
            if *byte > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidDataByte {
                    index,
                    value: *byte,
                });
            }
            out.push(*byte);
        }
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn manufacturer_id(&self) -> ManufacturerId {
        self.manufacturer_id
    }

    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn wire_len(&self) -> usize {
        2 + self.manufacturer_id.byte_len() + self.payload.len()
    }

    pub fn estimated_wire_time_us(&self) -> u64 {
        (self.wire_len() as u64).saturating_mul(MIDI_BYTE_DURATION_US)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareThrottleProfile {
    name: String,
    max_packet_payload_bytes: usize,
    inter_packet_delay_ms: u64,
    ack_timeout_ms: u64,
    max_retries: u8,
}

impl HardwareThrottleProfile {
    pub fn new(
        name: String,
        max_packet_payload_bytes: usize,
        inter_packet_delay_ms: u64,
        ack_timeout_ms: u64,
        max_retries: u8,
    ) -> Result<Self, SysexBulkDumpError> {
        if max_packet_payload_bytes == 0 || max_packet_payload_bytes > 1024 {
            return Err(SysexBulkDumpError::InvalidPacketSize {
                size: max_packet_payload_bytes,
            });
        }
        if ack_timeout_ms == 0 {
            return Err(SysexBulkDumpError::InvalidDelayMs {
                delay_ms: ack_timeout_ms,
            });
        }
        Ok(Self {
            name,
            max_packet_payload_bytes,
            inter_packet_delay_ms,
            ack_timeout_ms,
            max_retries,
        })
    }

    pub fn vintage_synth() -> Self {
        Self {
            name: String::from("老式合成器防溢出配置"),
            max_packet_payload_bytes: 64,
            inter_packet_delay_ms: 50,
            ack_timeout_ms: 1000,
            max_retries: 3,
        }
    }

    pub fn standard_midi_1() -> Self {
        Self {
            name: String::from("标准 MIDI 1.0 配置"),
            max_packet_payload_bytes: 120,
            inter_packet_delay_ms: 20,
            ack_timeout_ms: 500,
            max_retries: 3,
        }
    }

    pub fn fast_usb_midi() -> Self {
        Self {
            name: String::from("高速 USB-MIDI 配置"),
            max_packet_payload_bytes: 256,
            inter_packet_delay_ms: 2,
            ack_timeout_ms: 250,
            max_retries: 2,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn max_packet_payload_bytes(&self) -> usize {
        self.max_packet_payload_bytes
    }

    pub fn inter_packet_delay_ms(&self) -> u64 {
        self.inter_packet_delay_ms
    }

    pub fn ack_timeout_ms(&self) -> u64 {
        self.ack_timeout_ms
    }

    pub fn max_retries(&self) -> u8 {
        self.max_retries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkDumpPacket {
    packet_number: u8,
    payload_offset: usize,
    data: Vec<u8>,
    checksum: u8,
    frame_bytes: Vec<u8>,
    scheduled_delay_ms: u64,
    wire_time_us: u64,
}

impl BulkDumpPacket {
    pub fn packet_number(&self) -> u8 {
        self.packet_number
    }

    pub fn payload_offset(&self) -> usize {
        self.payload_offset
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn checksum(&self) -> u8 {
        self.checksum
    }

    pub fn frame_bytes(&self) -> &[u8] {
        &self.frame_bytes
    }

    pub fn scheduled_delay_ms(&self) -> u64 {
        self.scheduled_delay_ms
    }

    pub fn wire_time_us(&self) -> u64 {
        self.wire_time_us
    }

    pub fn verify_frame(&self, algorithm: ChecksumAlgorithm) -> Result<(), SysexBulkDumpError> {
        let frame = SysexFrame::parse(&self.frame_bytes)?;
        let payload = frame.payload();
        if payload.len() < 3 {
            return Err(SysexBulkDumpError::FrameTooShort {
                actual: self.frame_bytes.len(),
                minimum: 3 + 2 + frame.manufacturer_id().byte_len(),
            });
        }
        let body = &payload[..payload.len() - 1];
        let checksum = payload[payload.len() - 1];
        algorithm.verify(body, checksum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkDumpPlan {
    manufacturer_id: ManufacturerId,
    device_id: u8,
    algorithm: ChecksumAlgorithm,
    packets: Vec<BulkDumpPacket>,
    total_payload_bytes: usize,
    total_wire_bytes: usize,
    total_estimated_duration_ms: u64,
}

impl BulkDumpPlan {
    pub fn build(
        manufacturer_id: ManufacturerId,
        device_id: u8,
        algorithm: ChecksumAlgorithm,
        raw_payload: &[u8],
        profile: &HardwareThrottleProfile,
    ) -> Result<Self, SysexBulkDumpError> {
        manufacturer_id.validate()?;
        if device_id > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidDeviceId { value: device_id });
        }
        if raw_payload.is_empty() {
            return Err(SysexBulkDumpError::EmptyDumpPayload);
        }
        if profile.max_packet_payload_bytes == 0 || profile.max_packet_payload_bytes > 1024 {
            return Err(SysexBulkDumpError::InvalidPacketSize {
                size: profile.max_packet_payload_bytes,
            });
        }
        for (index, byte) in raw_payload.iter().enumerate() {
            if *byte > MAX_DATA_BYTE {
                return Err(SysexBulkDumpError::InvalidDataByte {
                    index,
                    value: *byte,
                });
            }
        }
        let chunk_size = profile.max_packet_payload_bytes;
        let packet_count = raw_payload.len().div_ceil(chunk_size);
        if packet_count > MAX_PACKET_NUMBER_COUNT {
            return Err(SysexBulkDumpError::TooManyPackets {
                count: packet_count,
                maximum: MAX_PACKET_NUMBER_COUNT,
            });
        }

        let mut packets = Vec::with_capacity(packet_count);
        let mut total_wire_bytes: usize = 0;
        let mut total_wire_us: u64 = 0;
        let mut total_delay_ms: u64 = 0;

        for (index, chunk) in raw_payload.chunks(chunk_size).enumerate() {
            let packet_number = index as u8;
            let payload_offset = index * chunk_size;
            let mut body = Vec::with_capacity(2 + chunk.len());
            body.push(device_id);
            body.push(packet_number);
            body.extend_from_slice(chunk);

            let checksum = algorithm.compute(&body)?;
            let mut frame_payload = Vec::with_capacity(body.len() + 1);
            frame_payload.extend_from_slice(&body);
            frame_payload.push(checksum);

            let frame = SysexFrame::new(manufacturer_id, frame_payload)?;
            let frame_bytes = frame.encode()?;
            let wire_time_us = frame.estimated_wire_time_us();
            let scheduled_delay_ms = if index + 1 < packet_count {
                profile.inter_packet_delay_ms
            } else {
                0
            };

            total_wire_bytes = total_wire_bytes.saturating_add(frame_bytes.len());
            total_wire_us = total_wire_us.saturating_add(wire_time_us);
            total_delay_ms = total_delay_ms.saturating_add(scheduled_delay_ms);

            packets.push(BulkDumpPacket {
                packet_number,
                payload_offset,
                data: chunk.to_vec(),
                checksum,
                frame_bytes,
                scheduled_delay_ms,
                wire_time_us,
            });
        }

        let wire_ms = total_wire_us.div_ceil(1000);
        let total_estimated_duration_ms = wire_ms.saturating_add(total_delay_ms);

        Ok(Self {
            manufacturer_id,
            device_id,
            algorithm,
            packets,
            total_payload_bytes: raw_payload.len(),
            total_wire_bytes,
            total_estimated_duration_ms,
        })
    }

    pub fn verify_all(&self) -> Result<(), SysexBulkDumpError> {
        for packet in &self.packets {
            packet.verify_frame(self.algorithm)?;
        }
        Ok(())
    }

    pub fn manufacturer_id(&self) -> ManufacturerId {
        self.manufacturer_id
    }

    pub fn device_id(&self) -> u8 {
        self.device_id
    }

    pub fn algorithm(&self) -> ChecksumAlgorithm {
        self.algorithm
    }

    pub fn packets(&self) -> &[BulkDumpPacket] {
        &self.packets
    }

    pub fn packet_count(&self) -> usize {
        self.packets.len()
    }

    pub fn packet(&self, index: usize) -> Option<&BulkDumpPacket> {
        self.packets.get(index)
    }

    pub fn total_payload_bytes(&self) -> usize {
        self.total_payload_bytes
    }

    pub fn total_wire_bytes(&self) -> usize {
        self.total_wire_bytes
    }

    pub fn total_estimated_duration_ms(&self) -> u64 {
        self.total_estimated_duration_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeSignal {
    Ack { device_id: u8, packet_number: u8 },
    Nak { device_id: u8, packet_number: u8 },
    Cancel { device_id: u8, packet_number: u8 },
    Wait { device_id: u8, packet_number: u8 },
    Eof { device_id: u8, packet_number: u8 },
}

impl HandshakeSignal {
    pub fn device_id(self) -> u8 {
        match self {
            Self::Ack { device_id, .. }
            | Self::Nak { device_id, .. }
            | Self::Cancel { device_id, .. }
            | Self::Wait { device_id, .. }
            | Self::Eof { device_id, .. } => device_id,
        }
    }

    pub fn packet_number(self) -> u8 {
        match self {
            Self::Ack { packet_number, .. }
            | Self::Nak { packet_number, .. }
            | Self::Cancel { packet_number, .. }
            | Self::Wait { packet_number, .. }
            | Self::Eof { packet_number, .. } => packet_number,
        }
    }

    pub fn encode(self) -> Result<Vec<u8>, SysexBulkDumpError> {
        let device_id = self.device_id();
        let packet_number = self.packet_number();
        if device_id > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidDeviceId { value: device_id });
        }
        if packet_number > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidPacketNumber {
                value: packet_number,
            });
        }
        let opcode = match self {
            Self::Ack { .. } => HANDSHAKE_ACK,
            Self::Nak { .. } => HANDSHAKE_NAK,
            Self::Cancel { .. } => HANDSHAKE_CANCEL,
            Self::Wait { .. } => HANDSHAKE_WAIT,
            Self::Eof { .. } => HANDSHAKE_EOF,
        };
        let frame = SysexFrame::new(
            ManufacturerId::non_realtime(),
            vec![device_id, opcode, packet_number],
        )?;
        frame.encode()
    }

    pub fn parse(raw: &[u8]) -> Result<Self, SysexBulkDumpError> {
        let frame = SysexFrame::parse(raw)?;
        if frame.manufacturer_id() != ManufacturerId::non_realtime() {
            return Err(SysexBulkDumpError::InvalidManufacturerIdByte {
                index: 1,
                value: match frame.manufacturer_id() {
                    ManufacturerId::Short(id) => id,
                    ManufacturerId::Extended(bytes) => bytes[0],
                },
            });
        }
        let payload = frame.payload();
        if payload.len() != 3 {
            return Err(SysexBulkDumpError::FrameTooShort {
                actual: raw.len(),
                minimum: 6,
            });
        }
        let device_id = payload[0];
        let opcode = payload[1];
        let packet_number = payload[2];
        match opcode {
            HANDSHAKE_ACK => Ok(Self::Ack {
                device_id,
                packet_number,
            }),
            HANDSHAKE_NAK => Ok(Self::Nak {
                device_id,
                packet_number,
            }),
            HANDSHAKE_CANCEL => Ok(Self::Cancel {
                device_id,
                packet_number,
            }),
            HANDSHAKE_WAIT => Ok(Self::Wait {
                device_id,
                packet_number,
            }),
            HANDSHAKE_EOF => Ok(Self::Eof {
                device_id,
                packet_number,
            }),
            other => Err(SysexBulkDumpError::InvalidHandshakeOpcode { value: other }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferState {
    Idle,
    AwaitingAck {
        packet_index: usize,
        packet_number: u8,
        attempt: u8,
    },
    Waiting {
        packet_index: usize,
        packet_number: u8,
        wait_count: u8,
    },
    Completed {
        packets_acknowledged: usize,
    },
    Cancelled {
        at_packet_number: u8,
        reason: String,
    },
    Failed {
        at_packet_number: u8,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferAction {
    SendPacket {
        packet_index: usize,
        packet_number: u8,
        attempt: u8,
        delay_before_ms: u64,
    },
    HoldForWait {
        packet_number: u8,
        extra_delay_ms: u64,
    },
    Complete {
        packets_acknowledged: usize,
    },
    Abort {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkDumpSession {
    device_id: u8,
    total_packets: usize,
    max_retries: u8,
    inter_packet_delay_ms: u64,
    wait_delay_ms: u64,
    state: TransferState,
    packet_retries: BTreeMap<u8, u8>,
    acknowledged_packets: BTreeSet<u8>,
}

impl BulkDumpSession {
    pub fn new(
        device_id: u8,
        total_packets: usize,
        profile: &HardwareThrottleProfile,
    ) -> Result<Self, SysexBulkDumpError> {
        if device_id > MAX_DATA_BYTE {
            return Err(SysexBulkDumpError::InvalidDeviceId { value: device_id });
        }
        if total_packets == 0 {
            return Err(SysexBulkDumpError::EmptyDumpPayload);
        }
        if total_packets > MAX_PACKET_NUMBER_COUNT {
            return Err(SysexBulkDumpError::TooManyPackets {
                count: total_packets,
                maximum: MAX_PACKET_NUMBER_COUNT,
            });
        }
        Ok(Self {
            device_id,
            total_packets,
            max_retries: profile.max_retries,
            inter_packet_delay_ms: profile.inter_packet_delay_ms,
            wait_delay_ms: profile.ack_timeout_ms / 2,
            state: TransferState::Idle,
            packet_retries: BTreeMap::new(),
            acknowledged_packets: BTreeSet::new(),
        })
    }

    pub fn start(&mut self) -> Result<TransferAction, SysexBulkDumpError> {
        match &self.state {
            TransferState::Idle => {
                self.state = TransferState::AwaitingAck {
                    packet_index: 0,
                    packet_number: 0,
                    attempt: 1,
                };
                Ok(TransferAction::SendPacket {
                    packet_index: 0,
                    packet_number: 0,
                    attempt: 1,
                    delay_before_ms: 0,
                })
            }
            _ => Err(SysexBulkDumpError::InvalidStateTransition {
                state: self.state_label(),
                event: String::from("启动传输"),
            }),
        }
    }

    pub fn on_signal(
        &mut self,
        signal: HandshakeSignal,
    ) -> Result<TransferAction, SysexBulkDumpError> {
        if signal.device_id() != self.device_id {
            return Err(SysexBulkDumpError::MismatchedDeviceId {
                target: self.device_id,
                actual: signal.device_id(),
            });
        }
        let (packet_index, packet_number, current_attempt) = match &self.state {
            TransferState::AwaitingAck {
                packet_index,
                packet_number,
                attempt,
            } => (*packet_index, *packet_number, *attempt),
            TransferState::Waiting {
                packet_index,
                packet_number,
                ..
            } => {
                let retries = match self.packet_retries.get(packet_number) {
                    Some(v) => *v,
                    None => 0,
                };
                (*packet_index, *packet_number, retries.saturating_add(1))
            }
            _ => {
                return Err(SysexBulkDumpError::InvalidStateTransition {
                    state: self.state_label(),
                    event: String::from("收到握手信号"),
                });
            }
        };

        if signal.packet_number() != packet_number {
            return Err(SysexBulkDumpError::MismatchedPacketNumber {
                target: packet_number,
                actual: signal.packet_number(),
            });
        }

        match signal {
            HandshakeSignal::Ack { .. } | HandshakeSignal::Eof { .. } => {
                self.acknowledged_packets.insert(packet_number);
                let next_index = packet_index + 1;
                if next_index >= self.total_packets {
                    let count = self.acknowledged_packets.len();
                    self.state = TransferState::Completed {
                        packets_acknowledged: count,
                    };
                    Ok(TransferAction::Complete {
                        packets_acknowledged: count,
                    })
                } else {
                    let next_packet_number = next_index as u8;
                    self.state = TransferState::AwaitingAck {
                        packet_index: next_index,
                        packet_number: next_packet_number,
                        attempt: 1,
                    };
                    Ok(TransferAction::SendPacket {
                        packet_index: next_index,
                        packet_number: next_packet_number,
                        attempt: 1,
                        delay_before_ms: self.inter_packet_delay_ms,
                    })
                }
            }
            HandshakeSignal::Nak { .. } => self.handle_retry(
                packet_index,
                packet_number,
                current_attempt,
                "收到 NAK 否定应答",
            ),
            HandshakeSignal::Wait { .. } => {
                let next_wait_count = match &self.state {
                    TransferState::Waiting { wait_count, .. } => wait_count.saturating_add(1),
                    _ => 1,
                };
                self.state = TransferState::Waiting {
                    packet_index,
                    packet_number,
                    wait_count: next_wait_count,
                };
                Ok(TransferAction::HoldForWait {
                    packet_number,
                    extra_delay_ms: self.wait_delay_ms,
                })
            }
            HandshakeSignal::Cancel { .. } => {
                let reason = String::from("远端设备发送 CANCEL 终止传输");
                self.state = TransferState::Cancelled {
                    at_packet_number: packet_number,
                    reason: reason.clone(),
                };
                Ok(TransferAction::Abort { reason })
            }
        }
    }

    pub fn on_timeout(&mut self) -> Result<TransferAction, SysexBulkDumpError> {
        let (packet_index, packet_number, current_attempt) = match &self.state {
            TransferState::AwaitingAck {
                packet_index,
                packet_number,
                attempt,
            } => (*packet_index, *packet_number, *attempt),
            TransferState::Waiting {
                packet_index,
                packet_number,
                ..
            } => {
                let retries = match self.packet_retries.get(packet_number) {
                    Some(v) => *v,
                    None => 0,
                };
                (*packet_index, *packet_number, retries.saturating_add(1))
            }
            _ => {
                return Err(SysexBulkDumpError::InvalidStateTransition {
                    state: self.state_label(),
                    event: String::from("等待应答超时"),
                });
            }
        };
        self.handle_retry(packet_index, packet_number, current_attempt, "等待应答超时")
    }

    fn handle_retry(
        &mut self,
        packet_index: usize,
        packet_number: u8,
        current_attempt: u8,
        cause: &str,
    ) -> Result<TransferAction, SysexBulkDumpError> {
        let retries_used = match self.packet_retries.get(&packet_number) {
            Some(v) => *v,
            None => 0,
        };
        if retries_used >= self.max_retries {
            let reason = format!(
                "包序号 {packet_number} {cause}，已达最大重试次数 {}",
                self.max_retries
            );
            self.state = TransferState::Failed {
                at_packet_number: packet_number,
                reason: reason.clone(),
            };
            return Ok(TransferAction::Abort { reason });
        }
        let next_retries = retries_used.saturating_add(1);
        self.packet_retries.insert(packet_number, next_retries);
        let next_attempt = current_attempt.saturating_add(1);
        self.state = TransferState::AwaitingAck {
            packet_index,
            packet_number,
            attempt: next_attempt,
        };
        Ok(TransferAction::SendPacket {
            packet_index,
            packet_number,
            attempt: next_attempt,
            delay_before_ms: self.inter_packet_delay_ms,
        })
    }

    fn state_label(&self) -> String {
        match &self.state {
            TransferState::Idle => String::from("空闲"),
            TransferState::AwaitingAck { .. } => String::from("等待应答"),
            TransferState::Waiting { .. } => String::from("远端请求等待"),
            TransferState::Completed { .. } => String::from("已完成"),
            TransferState::Cancelled { .. } => String::from("已取消"),
            TransferState::Failed { .. } => String::from("已失败"),
        }
    }

    pub fn state(&self) -> &TransferState {
        &self.state
    }

    pub fn retry_count(&self, packet_number: u8) -> u8 {
        match self.packet_retries.get(&packet_number) {
            Some(count) => *count,
            None => 0,
        }
    }

    pub fn acknowledged_count(&self) -> usize {
        self.acknowledged_packets.len()
    }

    pub fn is_finished(&self) -> bool {
        matches!(
            self.state,
            TransferState::Completed { .. }
                | TransferState::Cancelled { .. }
                | TransferState::Failed { .. }
        )
    }
}

#[cfg(test)]
mod tests;
