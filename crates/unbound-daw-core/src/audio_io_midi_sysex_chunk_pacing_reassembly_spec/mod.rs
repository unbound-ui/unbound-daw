use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UMP_SYSEX7_MAX: usize = 6;
const UMP_SYSEX8_MAX: usize = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SysexTransport {
    Din5,
    UsbMidi1,
    Midi2UmpSysEx7,
    Midi2UmpSysEx8,
}

impl SysexTransport {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Din5 => "经典 DIN-5（31.25 kbps）",
            Self::UsbMidi1 => "USB-MIDI 1.0 分包传输",
            Self::Midi2UmpSysEx7 => "MIDI 2.0 UMP SysEx7（64 位）",
            Self::Midi2UmpSysEx8 => "MIDI 2.0 UMP SysEx8（128 位）",
        }
    }
    pub fn nominal_byte_rate_bps(self) -> u32 {
        match self {
            Self::Din5 => 3125,
            Self::UsbMidi1 => 64_000,
            Self::Midi2UmpSysEx7 => 256_000,
            Self::Midi2UmpSysEx8 => 512_000,
        }
    }
    pub fn allows_eight_bit_payload(self) -> bool {
        matches!(self, Self::Midi2UmpSysEx8)
    }
    pub fn default_chunk_payload_bytes(self) -> usize {
        match self {
            Self::Din5 => 32,
            Self::UsbMidi1 => 3,
            Self::Midi2UmpSysEx7 => UMP_SYSEX7_MAX,
            Self::Midi2UmpSysEx8 => UMP_SYSEX8_MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RealtimeByte {
    TimingClock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    SystemReset,
}

impl RealtimeByte {
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0xF8 => Some(Self::TimingClock),
            0xFA => Some(Self::Start),
            0xFB => Some(Self::Continue),
            0xFC => Some(Self::Stop),
            0xFE => Some(Self::ActiveSensing),
            0xFF => Some(Self::SystemReset),
            _ => None,
        }
    }
    pub fn to_byte(self) -> u8 {
        match self {
            Self::TimingClock => 0xF8,
            Self::Start => 0xFA,
            Self::Continue => 0xFB,
            Self::Stop => 0xFC,
            Self::ActiveSensing => 0xFE,
            Self::SystemReset => 0xFF,
        }
    }
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimingClock => "时钟脉冲（0xF8）",
            Self::Start => "播放启动（0xFA）",
            Self::Continue => "播放继续（0xFB）",
            Self::Stop => "播放停止（0xFC）",
            Self::ActiveSensing => "活动感测（0xFE）",
            Self::SystemReset => "系统复位（0xFF）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerId {
    Single(u8),
    Extended(u8, u8, u8),
}

impl ManufacturerId {
    pub fn validate(&self) -> Result<(), SysexError> {
        match *self {
            Self::Single(id) if id == 0 || id >= 0x80 => Err(SysexError::InvalidManufacturerId {
                detail: format!("单字节厂商 ID 非法：0x{id:02X}"),
            }),
            Self::Extended(a, b, c) if a != 0 || b >= 0x80 || c >= 0x80 => {
                Err(SysexError::InvalidManufacturerId {
                    detail: format!("三字节厂商 ID 非法：[0x{a:02X}, 0x{b:02X}, 0x{c:02X}]"),
                })
            }
            Self::Extended(0, 0, 0) => Err(SysexError::InvalidManufacturerId {
                detail: "三字节扩展厂商 ID 不允许为全零".to_string(),
            }),
            _ => Ok(()),
        }
    }
    pub fn parse(payload: &[u8]) -> Result<(Self, usize), SysexError> {
        let Some(&first) = payload.first() else {
            return Err(SysexError::EmptyPayload);
        };
        if first == 0 {
            if payload.len() < 3 {
                return Err(SysexError::InvalidManufacturerId {
                    detail: "扩展厂商 ID 需要至少 3 个字节".to_string(),
                });
            }
            let id = Self::Extended(first, payload[1], payload[2]);
            id.validate()?;
            Ok((id, 3))
        } else {
            let id = Self::Single(first);
            id.validate()?;
            Ok((id, 1))
        }
    }
    pub fn byte_len(&self) -> usize {
        match *self {
            Self::Single(_) => 1,
            Self::Extended(_, _, _) => 3,
        }
    }
    pub fn is_universal_non_realtime(&self) -> bool {
        matches!(*self, Self::Single(0x7E))
    }
    pub fn is_universal_realtime(&self) -> bool {
        matches!(*self, Self::Single(0x7F))
    }
    pub fn vendor_name_zh(&self) -> &'static str {
        match *self {
            Self::Single(0x41) => "Roland（罗兰）",
            Self::Single(0x42) => "Korg（科音）",
            Self::Single(0x43) => "Yamaha（雅马哈）",
            Self::Single(0x7E) => "通用非实时系统消息",
            Self::Single(0x7F) => "通用实时系统消息",
            Self::Extended(0x00, 0x20, 0x29) => "Novation",
            Self::Extended(0x00, 0x21, 0x09) => "Native Instruments",
            _ => "未登记厂商",
        }
    }
}

impl fmt::Display for ManufacturerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Single(id) => write!(f, "0x{id:02X}"),
            Self::Extended(a, b, c) => write!(f, "0x{a:02X} 0x{b:02X} 0x{c:02X}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumMode {
    None,
    Roland7Bit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecksumWindow {
    pub start_offset: usize,
    pub end_offset: usize,
}

impl ChecksumWindow {
    pub fn validate(&self, payload_len: usize) -> Result<(), SysexError> {
        if self.start_offset >= self.end_offset || self.end_offset > payload_len {
            return Err(SysexError::InvalidConfig {
                detail: format!(
                    "校验和区间 [{}, {}) 相对于载荷长度 {} 无效",
                    self.start_offset, self.end_offset, payload_len
                ),
            });
        }
        Ok(())
    }
}

pub fn compute_roland_checksum(data: &[u8]) -> Result<u8, SysexError> {
    let mut sum: u32 = 0;
    for (index, &byte) in data.iter().enumerate() {
        if byte >= 0x80 {
            return Err(SysexError::NonSevenBitDataByte { index, byte });
        }
        sum = sum.wrapping_add(u32::from(byte));
    }
    Ok(((128u32.wrapping_sub(sum & 0x7F)) & 0x7F) as u8)
}

pub fn verify_roland_checksum(data: &[u8], expected: u8) -> Result<(), SysexError> {
    let actual = if expected < 0x80 {
        compute_roland_checksum(data)?
    } else {
        0
    };
    if expected >= 0x80 || actual != expected {
        return Err(SysexError::ChecksumMismatch { expected, actual });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexError {
    InvalidConfig { detail: String },
    EmptyPayload,
    NonSevenBitDataByte { index: usize, byte: u8 },
    InvalidManufacturerId { detail: String },
    DisallowedManufacturer { id: ManufacturerId },
    ChecksumMismatch { expected: u8, actual: u8 },
    BufferOverflow { limit: usize, attempted: usize },
    ReassemblyTimeout { elapsed_us: u64, timeout_us: u64 },
    UnexpectedEndOfFrame,
    TruncatedPacket { expected: usize, actual: usize },
    InvalidUmpMessageType { expected: u8, actual: u8 },
    InvalidStreamId { expected: u8, actual: u8 },
    FramingError { detail: String },
    RealtimeInterleaveDisallowed { byte: u8 },
    SequenceMismatch { expected: u32, actual: u32 },
    InvalidChunkStatus { detail: String },
}

impl SysexError {
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::InvalidConfig { .. } => "SYSEX_INVALID_CONFIG",
            Self::EmptyPayload => "SYSEX_EMPTY_PAYLOAD",
            Self::NonSevenBitDataByte { .. } => "SYSEX_NON_7BIT_DATA",
            Self::InvalidManufacturerId { .. } => "SYSEX_INVALID_MANUFACTURER_ID",
            Self::DisallowedManufacturer { .. } => "SYSEX_DISALLOWED_MANUFACTURER",
            Self::ChecksumMismatch { .. } => "SYSEX_CHECKSUM_MISMATCH",
            Self::BufferOverflow { .. } => "SYSEX_BUFFER_OVERFLOW",
            Self::ReassemblyTimeout { .. } => "SYSEX_REASSEMBLY_TIMEOUT",
            Self::UnexpectedEndOfFrame => "SYSEX_UNEXPECTED_EOX",
            Self::TruncatedPacket { .. } => "SYSEX_TRUNCATED_PACKET",
            Self::InvalidUmpMessageType { .. } => "SYSEX_INVALID_UMP_MT",
            Self::InvalidStreamId { .. } => "SYSEX_INVALID_STREAM_ID",
            Self::FramingError { .. } => "SYSEX_FRAMING_ERROR",
            Self::RealtimeInterleaveDisallowed { .. } => "SYSEX_REALTIME_DISALLOWED",
            Self::SequenceMismatch { .. } => "SYSEX_SEQUENCE_MISMATCH",
            Self::InvalidChunkStatus { .. } => "SYSEX_INVALID_CHUNK_STATUS",
        }
    }
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig { detail } => format!("配置参数无效：{detail}"),
            Self::EmptyPayload => "SysEx 载荷为空，无法打包或校验".to_string(),
            Self::NonSevenBitDataByte { index, byte } => {
                format!("第 {index} 字节 0x{byte:02X} 超出 7-bit 数据范围")
            }
            Self::InvalidManufacturerId { detail } => format!("厂商 ID 校验失败：{detail}"),
            Self::DisallowedManufacturer { id } => format!("厂商 ID {id} 不在允许列表中"),
            Self::ChecksumMismatch { expected, actual } => {
                format!("Roland 7-bit 校验和不匹配：期望 0x{expected:02X}，实际 0x{actual:02X}")
            }
            Self::BufferOverflow { limit, attempted } => {
                format!("重组缓冲超出上限：上限 {limit}，尝试 {attempted}")
            }
            Self::ReassemblyTimeout {
                elapsed_us,
                timeout_us,
            } => format!("分片重组超时：已等待 {elapsed_us} 微秒，上限 {timeout_us} 微秒"),
            Self::UnexpectedEndOfFrame => "在空闲状态下收到意外的 SysEx 终帧标记 0xF7".to_string(),
            Self::TruncatedPacket { expected, actual } => {
                format!("数据包长度不足：期望至少 {expected}，实际 {actual}")
            }
            Self::InvalidUmpMessageType { expected, actual } => {
                format!("UMP 消息类型不匹配：期望 0x{expected:X}，实际 0x{actual:X}")
            }
            Self::InvalidStreamId { expected, actual } => {
                format!("UMP SysEx8 流标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::FramingError { detail } => format!("帧边界错误：{detail}"),
            Self::RealtimeInterleaveDisallowed { byte } => {
                format!("当前配置不允许穿插实时消息字节 0x{byte:02X}")
            }
            Self::SequenceMismatch { expected, actual } => {
                format!("分片序号不连续：期望 {expected}，实际 {actual}")
            }
            Self::InvalidChunkStatus { detail } => format!("分片状态非法：{detail}"),
        }
    }
}

impl fmt::Display for SysexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.error_code(), self.message_zh())
    }
}

impl Error for SysexError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingConfig {
    pub transport: SysexTransport,
    pub max_chunk_payload_bytes: usize,
    pub inter_chunk_delay_us: u64,
    pub target_byte_rate_bps: u32,
    pub max_frame_bytes: usize,
    pub reassembly_timeout_us: u64,
    pub allow_realtime_interleave: bool,
    pub checksum_mode: ChecksumMode,
    pub group: u8,
    pub stream_id: u8,
}

impl PacingConfig {
    pub fn default_for_transport(transport: SysexTransport) -> Self {
        let inter_chunk_delay_us = match transport {
            SysexTransport::Din5 => 20_000,
            SysexTransport::UsbMidi1 => 250,
            SysexTransport::Midi2UmpSysEx7 | SysexTransport::Midi2UmpSysEx8 => 100,
        };
        Self {
            transport,
            max_chunk_payload_bytes: transport.default_chunk_payload_bytes(),
            inter_chunk_delay_us,
            target_byte_rate_bps: transport.nominal_byte_rate_bps(),
            max_frame_bytes: 65536,
            reassembly_timeout_us: 500_000,
            allow_realtime_interleave: true,
            checksum_mode: ChecksumMode::None,
            group: 0,
            stream_id: 0,
        }
    }
    pub fn validate(&self) -> Result<(), SysexError> {
        let bad = |d: String| Err(SysexError::InvalidConfig { detail: d });
        if self.max_chunk_payload_bytes == 0 || self.target_byte_rate_bps == 0 {
            return bad("分片载荷与目标字节速率必须大于 0".to_string());
        }
        if self.max_frame_bytes < 4 || self.reassembly_timeout_us == 0 || self.group > 0x0F {
            return bad("帧上限、超时时间或 UMP 分组号无效".to_string());
        }
        let ump_cap = match self.transport {
            SysexTransport::Midi2UmpSysEx7 => Some(UMP_SYSEX7_MAX),
            SysexTransport::Midi2UmpSysEx8 => Some(UMP_SYSEX8_MAX),
            _ => None,
        };
        if let Some(cap) = ump_cap {
            if self.max_chunk_payload_bytes > cap {
                return bad(format!(
                    "单分片载荷 {} 超过协议上限 {}",
                    self.max_chunk_payload_bytes, cap
                ));
            }
        }
        Ok(())
    }
    pub fn effective_chunk_size(&self) -> usize {
        let cap = match self.transport {
            SysexTransport::Din5 => usize::MAX,
            SysexTransport::UsbMidi1 => 3,
            SysexTransport::Midi2UmpSysEx7 => UMP_SYSEX7_MAX,
            SysexTransport::Midi2UmpSysEx8 => UMP_SYSEX8_MAX,
        };
        self.max_chunk_payload_bytes.clamp(1, cap)
    }
    pub fn wire_byte_time_us(&self, n: usize) -> u64 {
        ((n as u128) * 1_000_000).div_ceil(u128::from(self.target_byte_rate_bps.max(1))) as u64
    }
    pub fn recommended_delay_us(&self, n: usize) -> u64 {
        self.wire_byte_time_us(n).max(self.inter_chunk_delay_us)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysexChunkStatus {
    CompleteInOne,
    Start,
    Continue,
    End,
}

impl SysexChunkStatus {
    fn from_index(seq: usize, total: usize) -> Self {
        match (seq, total) {
            (_, 1) => Self::CompleteInOne,
            (0, _) => Self::Start,
            (s, t) if s + 1 == t => Self::End,
            _ => Self::Continue,
        }
    }
    pub fn to_ump_code(self) -> u8 {
        match self {
            Self::CompleteInOne => 0,
            Self::Start => 1,
            Self::Continue => 2,
            Self::End => 3,
        }
    }
    pub fn from_ump_code(code: u8) -> Result<Self, SysexError> {
        match code {
            0 => Ok(Self::CompleteInOne),
            1 => Ok(Self::Start),
            2 => Ok(Self::Continue),
            3 => Ok(Self::End),
            _ => Err(SysexError::InvalidChunkStatus {
                detail: format!("未知 UMP 状态码 0x{code:X}"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexChunk {
    pub sequence: u32,
    pub transport: SysexTransport,
    pub status: SysexChunkStatus,
    pub group: u8,
    pub wire_bytes: Vec<u8>,
    pub payload_bytes: usize,
    pub scheduled_time_us: u64,
    pub estimated_duration_us: u64,
    pub interleaved_realtime: Vec<RealtimeByte>,
}

impl SysexChunk {
    pub fn validate(&self) -> Result<(), SysexError> {
        let len = self.wire_bytes.len();
        if len == 0 {
            return Err(SysexError::TruncatedPacket {
                expected: 1,
                actual: 0,
            });
        }
        match self.transport {
            SysexTransport::Midi2UmpSysEx7 if len != 8 => Err(SysexError::TruncatedPacket {
                expected: 8,
                actual: len,
            }),
            SysexTransport::Midi2UmpSysEx8 if len != 16 => Err(SysexError::TruncatedPacket {
                expected: 16,
                actual: len,
            }),
            SysexTransport::UsbMidi1 if len % 4 != 0 => Err(SysexError::FramingError {
                detail: format!("USB-MIDI 1.0 长度 {len} 不是 4 的整数倍"),
            }),
            _ => Ok(()),
        }
    }
}

fn ensure_7bit(data: &[u8]) -> Result<(), SysexError> {
    for (index, &byte) in data.iter().enumerate() {
        if byte >= 0x80 {
            return Err(SysexError::NonSevenBitDataByte { index, byte });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UmpSysEx7Word {
    pub words: [u32; 2],
}

impl UmpSysEx7Word {
    pub fn encode(group: u8, status: SysexChunkStatus, data: &[u8]) -> Result<Self, SysexError> {
        if group > 0x0F || data.len() > UMP_SYSEX7_MAX {
            return Err(SysexError::InvalidConfig {
                detail: format!("UMP SysEx7 参数非法：分组 {group}，长度 {}", data.len()),
            });
        }
        ensure_7bit(data)?;
        let mut bytes = [0u8; 8];
        bytes[0] = (0x3 << 4) | group;
        bytes[1] = (status.to_ump_code() << 4) | (data.len() as u8);
        bytes[2..2 + data.len()].copy_from_slice(data);
        Self::from_bytes(&bytes)
    }
    pub fn to_bytes(self) -> [u8; 8] {
        let mut out = [0u8; 8];
        out[0..4].copy_from_slice(&self.words[0].to_be_bytes());
        out[4..8].copy_from_slice(&self.words[1].to_be_bytes());
        out
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SysexError> {
        if bytes.len() != 8 {
            return Err(SysexError::TruncatedPacket {
                expected: 8,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            words: [
                u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
                u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            ],
        })
    }
    pub fn decode(self) -> Result<(u8, SysexChunkStatus, Vec<u8>), SysexError> {
        let b = self.to_bytes();
        let mt = b[0] >> 4;
        if mt != 0x3 {
            return Err(SysexError::InvalidUmpMessageType {
                expected: 0x3,
                actual: mt,
            });
        }
        let status = SysexChunkStatus::from_ump_code(b[1] >> 4)?;
        let count = (b[1] & 0x0F) as usize;
        if count > UMP_SYSEX7_MAX {
            return Err(SysexError::InvalidChunkStatus {
                detail: format!("UMP SysEx7 计数 {count} 超过 6"),
            });
        }
        let data = b[2..2 + count].to_vec();
        ensure_7bit(&data)?;
        Ok((b[0] & 0x0F, status, data))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UmpSysEx8Word {
    pub words: [u32; 4],
}

impl UmpSysEx8Word {
    pub fn encode(
        group: u8,
        stream_id: u8,
        status: SysexChunkStatus,
        data: &[u8],
    ) -> Result<Self, SysexError> {
        if group > 0x0F || data.len() > UMP_SYSEX8_MAX {
            return Err(SysexError::InvalidConfig {
                detail: format!("UMP SysEx8 参数非法：分组 {group}，长度 {}", data.len()),
            });
        }
        let mut bytes = [0u8; 16];
        bytes[0] = (0x5 << 4) | group;
        bytes[1] = (status.to_ump_code() << 4) | ((data.len() + 1) as u8);
        bytes[2] = stream_id;
        bytes[3..3 + data.len()].copy_from_slice(data);
        Self::from_bytes(&bytes)
    }
    pub fn to_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        for (i, w) in self.words.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
        }
        out
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SysexError> {
        if bytes.len() != 16 {
            return Err(SysexError::TruncatedPacket {
                expected: 16,
                actual: bytes.len(),
            });
        }
        let w = |o: usize| u32::from_be_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let words = [w(0), w(4), w(8), w(12)];
        Ok(Self { words })
    }
    pub fn decode(self) -> Result<(u8, u8, SysexChunkStatus, Vec<u8>), SysexError> {
        let b = self.to_bytes();
        let mt = b[0] >> 4;
        if mt != 0x5 {
            return Err(SysexError::InvalidUmpMessageType {
                expected: 0x5,
                actual: mt,
            });
        }
        let status = SysexChunkStatus::from_ump_code(b[1] >> 4)?;
        let n = (b[1] & 0x0F) as usize;
        if n == 0 || n > UMP_SYSEX8_MAX + 1 {
            return Err(SysexError::InvalidChunkStatus {
                detail: format!("UMP SysEx8 计数 {n} 超出 1..=14"),
            });
        }
        Ok((b[0] & 0x0F, b[2], status, b[3..3 + n - 1].to_vec()))
    }
}

pub struct SysexPacketizer {
    config: PacingConfig,
}

impl SysexPacketizer {
    pub fn new(config: PacingConfig) -> Result<Self, SysexError> {
        config.validate()?;
        Ok(Self { config })
    }
    pub fn packetize(&self, payload: &[u8], start_us: u64) -> Result<Vec<SysexChunk>, SysexError> {
        self.packetize_with_realtime(payload, start_us, &BTreeMap::new())
    }
    pub fn packetize_framed(
        &self,
        full_frame: &[u8],
        start_us: u64,
    ) -> Result<Vec<SysexChunk>, SysexError> {
        if full_frame.len() < 2 {
            return Err(SysexError::TruncatedPacket {
                expected: 2,
                actual: full_frame.len(),
            });
        }
        if full_frame[0] != SYSEX_START || full_frame[full_frame.len() - 1] != SYSEX_END {
            return Err(SysexError::FramingError {
                detail: "完整帧必须以 0xF0 起始并以 0xF7 结束".to_string(),
            });
        }
        self.packetize(&full_frame[1..full_frame.len() - 1], start_us)
    }
    pub fn packetize_with_realtime(
        &self,
        payload: &[u8],
        start_us: u64,
        rt_map: &BTreeMap<usize, Vec<RealtimeByte>>,
    ) -> Result<Vec<SysexChunk>, SysexError> {
        if payload.is_empty() {
            return Err(SysexError::EmptyPayload);
        }
        if !self.config.transport.allows_eight_bit_payload() {
            ensure_7bit(payload)?;
        }
        let _ = ManufacturerId::parse(payload)?;
        if !self.config.allow_realtime_interleave {
            if let Some(rt) = rt_map.values().find_map(|v| v.first()) {
                return Err(SysexError::RealtimeInterleaveDisallowed { byte: rt.to_byte() });
            }
        }
        let mut framed = Vec::new();
        let source = match self.config.transport {
            SysexTransport::Din5 | SysexTransport::UsbMidi1 => {
                framed.push(SYSEX_START);
                framed.extend_from_slice(payload);
                framed.push(SYSEX_END);
                framed.as_slice()
            }
            _ => payload,
        };
        let step = self.config.effective_chunk_size();
        let total = source.len().div_ceil(step);
        let mut cursor = start_us;
        let mut out = Vec::with_capacity(total);
        for (seq, slice) in source.chunks(step).enumerate() {
            let status = SysexChunkStatus::from_index(seq, total);
            let rt_list = rt_map.get(&seq).cloned().unwrap_or_default();
            let (wire_bytes, basis) = self.encode_wire(seq, total, status, slice, &rt_list)?;
            let estimated_duration_us = self.config.wire_byte_time_us(wire_bytes.len());
            out.push(SysexChunk {
                sequence: seq as u32,
                transport: self.config.transport,
                status,
                group: self.config.group,
                payload_bytes: slice.len(),
                wire_bytes,
                scheduled_time_us: cursor,
                estimated_duration_us,
                interleaved_realtime: rt_list,
            });
            cursor = cursor.saturating_add(self.config.recommended_delay_us(basis));
        }
        Ok(out)
    }
    fn encode_wire(
        &self,
        seq: usize,
        total: usize,
        status: SysexChunkStatus,
        slice: &[u8],
        rt_list: &[RealtimeByte],
    ) -> Result<(Vec<u8>, usize), SysexError> {
        let mut wire = Vec::new();
        let basis = match self.config.transport {
            SysexTransport::Din5 => {
                if !rt_list.is_empty() && slice.len() > 1 {
                    wire.push(slice[0]);
                    wire.extend(rt_list.iter().map(|r| r.to_byte()));
                    wire.extend_from_slice(&slice[1..]);
                } else {
                    wire.extend_from_slice(slice);
                    wire.extend(rt_list.iter().map(|r| r.to_byte()));
                }
                slice.len()
            }
            SysexTransport::UsbMidi1 => {
                let cable = self.config.group & 0x0F;
                for &rt in rt_list {
                    wire.extend_from_slice(&[(cable << 4) | 0xF, rt.to_byte(), 0, 0]);
                }
                let cin = if seq + 1 == total {
                    match slice.len() {
                        1 => 0x5,
                        2 => 0x6,
                        _ => 0x7,
                    }
                } else {
                    0x4
                };
                let mut pkt = [(cable << 4) | cin, 0, 0, 0];
                pkt[1..1 + slice.len()].copy_from_slice(slice);
                wire.extend_from_slice(&pkt);
                4
            }
            SysexTransport::Midi2UmpSysEx7 => {
                wire.extend_from_slice(
                    &UmpSysEx7Word::encode(self.config.group, status, slice)?.to_bytes(),
                );
                8
            }
            SysexTransport::Midi2UmpSysEx8 => {
                wire.extend_from_slice(
                    &UmpSysEx8Word::encode(
                        self.config.group,
                        self.config.stream_id,
                        status,
                        slice,
                    )?
                    .to_bytes(),
                );
                16
            }
        };
        Ok((wire, basis))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReassemblyState {
    Idle,
    Receiving,
    Completed,
    Aborted,
}

impl ReassemblyState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲等待起帧",
            Self::Receiving => "分片重组接收中",
            Self::Completed => "已完成重组",
            Self::Aborted => "已中止丢包",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassembledMessage {
    pub transport: SysexTransport,
    pub manufacturer: ManufacturerId,
    pub raw_payload: Vec<u8>,
    pub body: Vec<u8>,
    pub checksum_verified: bool,
    pub checksum_value: Option<u8>,
    pub started_at_us: u64,
    pub completed_at_us: u64,
    pub chunk_count: u32,
    pub realtime_passed_through: Vec<RealtimeByte>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedOutcome {
    Pending,
    RealtimePassed(RealtimeByte),
    Completed(ReassembledMessage),
    IgnoredNoise(u8),
}

pub struct SysexReassembler {
    config: PacingConfig,
    state: ReassemblyState,
    buffer: Vec<u8>,
    started_at_us: u64,
    last_activity_us: u64,
    current_chunk_count: u32,
    expected_sequence: Option<u32>,
    current_realtime: Vec<RealtimeByte>,
    realtime_breakdown: BTreeMap<String, u64>,
    error_breakdown: BTreeMap<String, u64>,
    total_bytes_received: u64,
    total_chunks_received: u64,
    completed_frames: u64,
    dropped_frames: u64,
    dropped_bytes: u64,
    checksum_pass_count: u64,
    checksum_fail_count: u64,
    allowed_manufacturers: BTreeSet<ManufacturerId>,
    checksum_window: Option<ChecksumWindow>,
    expected_stream_id: Option<u8>,
    first_seen_us: Option<u64>,
}

impl SysexReassembler {
    pub fn new(config: PacingConfig) -> Result<Self, SysexError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ReassemblyState::Idle,
            buffer: Vec::new(),
            started_at_us: 0,
            last_activity_us: 0,
            current_chunk_count: 0,
            expected_sequence: None,
            current_realtime: Vec::new(),
            realtime_breakdown: BTreeMap::new(),
            error_breakdown: BTreeMap::new(),
            total_bytes_received: 0,
            total_chunks_received: 0,
            completed_frames: 0,
            dropped_frames: 0,
            dropped_bytes: 0,
            checksum_pass_count: 0,
            checksum_fail_count: 0,
            allowed_manufacturers: BTreeSet::new(),
            checksum_window: None,
            expected_stream_id: None,
            first_seen_us: None,
        })
    }
    pub fn set_allowed_manufacturers(&mut self, allowed: BTreeSet<ManufacturerId>) {
        self.allowed_manufacturers = allowed;
    }
    pub fn set_checksum_window(&mut self, window: Option<ChecksumWindow>) {
        self.checksum_window = window;
    }
    pub fn set_expected_stream_id(&mut self, stream_id: Option<u8>) {
        self.expected_stream_id = stream_id;
    }
    pub fn state(&self) -> ReassemblyState {
        self.state
    }
    pub fn reset(&mut self) {
        self.state = ReassemblyState::Idle;
        self.buffer.clear();
        self.started_at_us = 0;
        self.last_activity_us = 0;
        self.current_chunk_count = 0;
        self.expected_sequence = None;
        self.current_realtime.clear();
    }
    fn record_error(&mut self, err: &SysexError) {
        *self
            .error_breakdown
            .entry(err.error_code().to_string())
            .or_insert(0) += 1;
    }
    fn emit_realtime(&mut self, rt: RealtimeByte) -> Result<FeedOutcome, SysexError> {
        if !self.config.allow_realtime_interleave {
            let err = SysexError::RealtimeInterleaveDisallowed { byte: rt.to_byte() };
            self.record_error(&err);
            return Err(err);
        }
        *self
            .realtime_breakdown
            .entry(rt.label_zh().to_string())
            .or_insert(0) += 1;
        if self.state == ReassemblyState::Receiving {
            self.current_realtime.push(rt);
        }
        Ok(FeedOutcome::RealtimePassed(rt))
    }
    fn fail_and_abort<T>(&mut self, err: SysexError) -> Result<T, SysexError> {
        self.record_error(&err);
        if self.state == ReassemblyState::Receiving {
            self.dropped_frames += 1;
            self.dropped_bytes += self.buffer.len() as u64;
        }
        self.reset();
        self.state = ReassemblyState::Aborted;
        Err(err)
    }
    fn mark_activity(&mut self, ts: u64) {
        if self.first_seen_us.is_none() {
            self.first_seen_us = Some(ts);
        }
        self.last_activity_us = ts;
    }
    pub fn check_timeout(&mut self, now_us: u64) -> Result<(), SysexError> {
        if self.state == ReassemblyState::Receiving {
            let elapsed_us = now_us.saturating_sub(self.last_activity_us);
            if elapsed_us > self.config.reassembly_timeout_us {
                return self.fail_and_abort(SysexError::ReassemblyTimeout {
                    elapsed_us,
                    timeout_us: self.config.reassembly_timeout_us,
                });
            }
        }
        Ok(())
    }
    fn push_byte(&mut self, byte: u8) -> Result<(), SysexError> {
        if !self.config.transport.allows_eight_bit_payload() && byte >= 0x80 {
            let index = self.buffer.len();
            return self.fail_and_abort(SysexError::NonSevenBitDataByte { index, byte });
        }
        if self.buffer.len() >= self.config.max_frame_bytes {
            let (limit, attempted) = (self.config.max_frame_bytes, self.buffer.len() + 1);
            return self.fail_and_abort(SysexError::BufferOverflow { limit, attempted });
        }
        self.buffer.push(byte);
        Ok(())
    }
    fn start_frame(&mut self, ts: u64) {
        if self.state == ReassemblyState::Receiving {
            self.dropped_frames += 1;
            self.dropped_bytes += self.buffer.len() as u64;
        }
        self.buffer.clear();
        self.current_realtime.clear();
        self.started_at_us = ts;
        self.current_chunk_count = 1;
        self.state = ReassemblyState::Receiving;
        self.mark_activity(ts);
    }
    fn finalize_frame(&mut self, ts: u64) -> Result<ReassembledMessage, SysexError> {
        let (manufacturer, mfr_len) = match ManufacturerId::parse(&self.buffer) {
            Ok(v) => v,
            Err(e) => return self.fail_and_abort(e),
        };
        if !self.allowed_manufacturers.is_empty()
            && !self.allowed_manufacturers.contains(&manufacturer)
        {
            return self.fail_and_abort(SysexError::DisallowedManufacturer { id: manufacturer });
        }
        let (mut checksum_verified, mut checksum_value, mut body_end) =
            (false, None, self.buffer.len());
        if self.config.checksum_mode == ChecksumMode::Roland7Bit {
            if self.buffer.len() <= mfr_len {
                self.checksum_fail_count += 1;
                let actual = self.buffer.len();
                return self.fail_and_abort(SysexError::TruncatedPacket {
                    expected: mfr_len + 1,
                    actual,
                });
            }
            let chk_idx = self.buffer.len() - 1;
            let expected_chk = self.buffer[chk_idx];
            let slice = if let Some(win) = self.checksum_window {
                if let Err(e) = win.validate(chk_idx) {
                    self.checksum_fail_count += 1;
                    return self.fail_and_abort(e);
                }
                &self.buffer[win.start_offset..win.end_offset]
            } else {
                &self.buffer[mfr_len..chk_idx]
            };
            if let Err(e) = verify_roland_checksum(slice, expected_chk) {
                self.checksum_fail_count += 1;
                return self.fail_and_abort(e);
            }
            checksum_verified = true;
            checksum_value = Some(expected_chk);
            body_end = chk_idx;
            self.checksum_pass_count += 1;
        }
        let raw_payload = std::mem::take(&mut self.buffer);
        let body = raw_payload[mfr_len..body_end].to_vec();
        let realtime_passed_through = std::mem::take(&mut self.current_realtime);
        let msg = ReassembledMessage {
            transport: self.config.transport,
            manufacturer,
            raw_payload,
            body,
            checksum_verified,
            checksum_value,
            started_at_us: self.started_at_us,
            completed_at_us: ts,
            chunk_count: self.current_chunk_count.max(1),
            realtime_passed_through,
        };
        self.completed_frames += 1;
        self.current_chunk_count = 0;
        self.expected_sequence = None;
        self.state = ReassemblyState::Completed;
        Ok(msg)
    }
    pub fn feed_byte(&mut self, byte: u8, ts: u64) -> Result<FeedOutcome, SysexError> {
        self.total_bytes_received += 1;
        if let Some(rt) = RealtimeByte::from_byte(byte) {
            return self.emit_realtime(rt);
        }
        if self.state == ReassemblyState::Receiving {
            self.check_timeout(ts)?;
        }
        if byte == SYSEX_START {
            self.start_frame(ts);
            return Ok(FeedOutcome::Pending);
        }
        if byte == SYSEX_END {
            if self.state != ReassemblyState::Receiving {
                let err = SysexError::UnexpectedEndOfFrame;
                self.record_error(&err);
                return Err(err);
            }
            self.mark_activity(ts);
            return Ok(FeedOutcome::Completed(self.finalize_frame(ts)?));
        }
        if self.state != ReassemblyState::Receiving {
            return Ok(FeedOutcome::IgnoredNoise(byte));
        }
        self.mark_activity(ts);
        self.push_byte(byte)?;
        Ok(FeedOutcome::Pending)
    }
    pub fn feed_stream(&mut self, bytes: &[u8], ts: u64) -> Result<Vec<FeedOutcome>, SysexError> {
        let mut out = Vec::new();
        for &b in bytes {
            let res = self.feed_byte(b, ts)?;
            if res != FeedOutcome::Pending {
                out.push(res);
            }
        }
        Ok(out)
    }
    pub fn feed_chunk(&mut self, chunk: &SysexChunk) -> Result<Vec<FeedOutcome>, SysexError> {
        chunk.validate()?;
        if let Some(expected) = self.expected_sequence {
            if chunk.sequence != expected {
                return self.fail_and_abort(SysexError::SequenceMismatch {
                    expected,
                    actual: chunk.sequence,
                });
            }
        }
        self.total_chunks_received += 1;
        let mut out = Vec::new();
        match chunk.transport {
            SysexTransport::Din5 => {
                if self.state == ReassemblyState::Receiving {
                    self.current_chunk_count += 1;
                }
                out.extend(self.feed_stream(&chunk.wire_bytes, chunk.scheduled_time_us)?);
            }
            SysexTransport::UsbMidi1 => {
                if self.state == ReassemblyState::Receiving {
                    self.current_chunk_count += 1;
                }
                for pkt in chunk.wire_bytes.chunks_exact(4) {
                    let slice = match pkt[0] & 0x0F {
                        0xF | 0x5 => &pkt[1..2],
                        0x6 => &pkt[1..3],
                        0x4 | 0x7 => &pkt[1..4],
                        cin => {
                            let err = SysexError::FramingError {
                                detail: format!("USB-MIDI 1.0 非法 CIN 0x{cin:X}"),
                            };
                            self.record_error(&err);
                            return Err(err);
                        }
                    };
                    out.extend(self.feed_stream(slice, chunk.scheduled_time_us)?);
                }
            }
            SysexTransport::Midi2UmpSysEx7 | SysexTransport::Midi2UmpSysEx8 => {
                for &rt in &chunk.interleaved_realtime {
                    out.push(self.emit_realtime(rt)?);
                }
                let (status, data) = if chunk.transport == SysexTransport::Midi2UmpSysEx7 {
                    let (_, st, d) = UmpSysEx7Word::from_bytes(&chunk.wire_bytes)?.decode()?;
                    (st, d)
                } else {
                    let (_, sid, st, d) = UmpSysEx8Word::from_bytes(&chunk.wire_bytes)?.decode()?;
                    if let Some(exp) = self.expected_stream_id {
                        if sid != exp {
                            return self.fail_and_abort(SysexError::InvalidStreamId {
                                expected: exp,
                                actual: sid,
                            });
                        }
                    }
                    (st, d)
                };
                self.total_bytes_received += chunk.wire_bytes.len() as u64;
                self.handle_ump_segment(status, &data, chunk.scheduled_time_us, &mut out)?;
            }
        }
        self.expected_sequence =
            (self.state == ReassemblyState::Receiving).then_some(chunk.sequence.saturating_add(1));
        Ok(out)
    }
    fn handle_ump_segment(
        &mut self,
        status: SysexChunkStatus,
        data: &[u8],
        ts: u64,
        out: &mut Vec<FeedOutcome>,
    ) -> Result<(), SysexError> {
        match status {
            SysexChunkStatus::CompleteInOne | SysexChunkStatus::Start => self.start_frame(ts),
            SysexChunkStatus::Continue | SysexChunkStatus::End => {
                if self.state != ReassemblyState::Receiving {
                    let err = SysexError::InvalidChunkStatus {
                        detail: "未收到起始分片即收到续传或终止分片".to_string(),
                    };
                    self.record_error(&err);
                    return Err(err);
                }
                self.check_timeout(ts)?;
                self.current_chunk_count += 1;
                self.mark_activity(ts);
            }
        }
        for &b in data {
            self.push_byte(b)?;
        }
        if matches!(
            status,
            SysexChunkStatus::CompleteInOne | SysexChunkStatus::End
        ) {
            out.push(FeedOutcome::Completed(self.finalize_frame(ts)?));
        }
        Ok(())
    }
    pub fn audit_report(&self, now_us: u64) -> TransferAuditReport {
        let elapsed = self.first_seen_us.map_or(0, |s| now_us.saturating_sub(s));
        let effective_throughput_bps = if elapsed > 0 {
            self.total_bytes_received as f64 * 1e6 / elapsed as f64
        } else {
            0.0
        };
        let nominal = f64::from(self.config.transport.nominal_byte_rate_bps().max(1));
        TransferAuditReport {
            transport: self.config.transport,
            state: self.state,
            total_bytes_received: self.total_bytes_received,
            total_chunks_received: self.total_chunks_received,
            completed_frames: self.completed_frames,
            dropped_frames: self.dropped_frames,
            dropped_bytes: self.dropped_bytes,
            realtime_total: self.realtime_breakdown.values().copied().sum(),
            realtime_breakdown: self.realtime_breakdown.clone(),
            error_breakdown: self.error_breakdown.clone(),
            effective_throughput_bps,
            bus_utilization_ratio: (effective_throughput_bps / nominal).clamp(0.0, 1.0),
            checksum_pass_count: self.checksum_pass_count,
            checksum_fail_count: self.checksum_fail_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressSnapshot {
    pub bytes_processed: u64,
    pub total_bytes_expected: u64,
    pub chunks_processed: u64,
    pub total_chunks_expected: u64,
    pub percent_complete: f64,
    pub elapsed_us: u64,
    pub estimated_remaining_us: u64,
}

impl ProgressSnapshot {
    pub fn summary_zh(&self) -> String {
        format!(
            "传输进度：{:.1}%（{}/{} 字节，{}/{} 分片），耗时 {} 微秒，剩余 {} 微秒",
            self.percent_complete,
            self.bytes_processed,
            self.total_bytes_expected,
            self.chunks_processed,
            self.total_chunks_expected,
            self.elapsed_us,
            self.estimated_remaining_us
        )
    }
}

pub fn compute_progress(
    bytes_processed: u64,
    total_bytes_expected: u64,
    chunks_processed: u64,
    total_chunks_expected: u64,
    elapsed_us: u64,
) -> ProgressSnapshot {
    let ratio = if total_bytes_expected > 0 {
        (bytes_processed as f64 / total_bytes_expected as f64).clamp(0.0, 1.0)
    } else if total_chunks_expected > 0 {
        (chunks_processed as f64 / total_chunks_expected as f64).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let estimated_remaining_us = if ratio > 0.0 && ratio < 1.0 && elapsed_us > 0 {
        (((elapsed_us as f64) / ratio) - (elapsed_us as f64)).max(0.0) as u64
    } else {
        0
    };
    ProgressSnapshot {
        bytes_processed,
        total_bytes_expected,
        chunks_processed,
        total_chunks_expected,
        percent_complete: ratio * 100.0,
        elapsed_us,
        estimated_remaining_us,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacingPlanReport {
    pub transport: SysexTransport,
    pub chunk_count: usize,
    pub total_wire_bytes: usize,
    pub total_payload_bytes: usize,
    pub total_scheduled_span_us: u64,
    pub total_realtime_bytes: usize,
    pub effective_rate_bps: f64,
}

impl PacingPlanReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "限速规划[{}]：{} 分片，载荷 {} 字节 / 线上 {} 字节，实时字节 {} 个，跨度 {} 微秒，速率 {:.1} B/s",
            self.transport.label_zh(),
            self.chunk_count,
            self.total_payload_bytes,
            self.total_wire_bytes,
            self.total_realtime_bytes,
            self.total_scheduled_span_us,
            self.effective_rate_bps
        )
    }
}

pub fn build_pacing_plan_report(chunks: &[SysexChunk], config: &PacingConfig) -> PacingPlanReport {
    let total_wire_bytes: usize = chunks.iter().map(|c| c.wire_bytes.len()).sum();
    let total_payload_bytes: usize = chunks.iter().map(|c| c.payload_bytes).sum();
    let total_realtime_bytes: usize = chunks.iter().map(|c| c.interleaved_realtime.len()).sum();
    let total_scheduled_span_us = chunks.first().zip(chunks.last()).map_or(0, |(f, l)| {
        l.scheduled_time_us
            .saturating_add(l.estimated_duration_us)
            .saturating_sub(f.scheduled_time_us)
    });
    let effective_rate_bps = if total_scheduled_span_us > 0 {
        (total_wire_bytes as f64) * 1_000_000.0 / (total_scheduled_span_us as f64)
    } else {
        0.0
    };
    PacingPlanReport {
        transport: config.transport,
        chunk_count: chunks.len(),
        total_wire_bytes,
        total_payload_bytes,
        total_scheduled_span_us,
        total_realtime_bytes,
        effective_rate_bps,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransferAuditReport {
    pub transport: SysexTransport,
    pub state: ReassemblyState,
    pub total_bytes_received: u64,
    pub total_chunks_received: u64,
    pub completed_frames: u64,
    pub dropped_frames: u64,
    pub dropped_bytes: u64,
    pub realtime_total: u64,
    pub realtime_breakdown: BTreeMap<String, u64>,
    pub error_breakdown: BTreeMap<String, u64>,
    pub effective_throughput_bps: f64,
    pub bus_utilization_ratio: f64,
    pub checksum_pass_count: u64,
    pub checksum_fail_count: u64,
}

impl TransferAuditReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "审计报告[{}]：状态={}，接收 {} 字节/{} 分片，完成 {} 帧，丢弃 {} 帧（{} 字节），实时 {} 次，校验 {} / {}，吞吐 {:.1} B/s，利用率 {:.1}%",
            self.transport.label_zh(),
            self.state.label_zh(),
            self.total_bytes_received,
            self.total_chunks_received,
            self.completed_frames,
            self.dropped_frames,
            self.dropped_bytes,
            self.realtime_total,
            self.checksum_pass_count,
            self.checksum_fail_count,
            self.effective_throughput_bps,
            self.bus_utilization_ratio * 100.0
        )
    }
}

#[cfg(test)]
mod tests;
