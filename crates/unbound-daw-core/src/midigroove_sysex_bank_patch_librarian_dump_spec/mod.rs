use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const DATA_BYTE_MAX: u8 = 0x7F;
const REALTIME_MIN: u8 = 0xF8;
const MAX_FRAME_BYTES: usize = 65_536;
const DEFAULT_MIDI1_RATE_BPS: u32 = 3_125;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexError {
    FrameTooShort {
        actual: usize,
        min_required: usize,
    },
    FrameTooLarge {
        actual: usize,
        max_allowed: usize,
    },
    MissingStartByte {
        actual: u8,
    },
    MissingEndByte {
        actual: u8,
    },
    InvalidDataByte {
        offset: usize,
        byte: u8,
    },
    NestedStartByte {
        offset: usize,
    },
    UncomputedEndByte {
        offset: usize,
    },
    UnterminatedFrame {
        start_offset: usize,
    },
    TruncatedManufacturerId,
    InvalidChecksumRange {
        start: usize,
        end: usize,
        len: usize,
    },
    ChecksumAlgorithmRequiresNone,
    ChecksumMismatch {
        computed: u8,
        actual: u8,
    },
    InvalidPackedLength {
        actual: usize,
    },
    InvalidThrottleConfig {
        reason: String,
    },
    PatchAddressConflict {
        bank: u8,
        slot: u8,
    },
    PatchNotFound {
        bank: u8,
        slot: u8,
    },
    BankSizeMismatch {
        old_len: usize,
        new_len: usize,
    },
}

impl fmt::Display for SysexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort {
                actual,
                min_required,
            } => write!(
                f,
                "SysEx 帧长度过短：实际 {actual} 字节，至少需要 {min_required} 字节"
            ),
            Self::FrameTooLarge {
                actual,
                max_allowed,
            } => write!(
                f,
                "SysEx 帧长度超出上限：实际 {actual} 字节，允许上限为 {max_allowed} 字节"
            ),
            Self::MissingStartByte { actual } => {
                write!(f, "SysEx 帧缺少起始字节 0xF0，实际为 0x{actual:02X}")
            }
            Self::MissingEndByte { actual } => {
                write!(f, "SysEx 帧缺少结束字节 0xF7，实际为 0x{actual:02X}")
            }
            Self::InvalidDataByte { offset, byte } => {
                write!(
                    f,
                    "SysEx 数据字节越界（偏移 {offset}）：0x{byte:02X} 大于 0x7F"
                )
            }
            Self::NestedStartByte { offset } => {
                write!(f, "SysEx 流在偏移 {offset} 处出现嵌套起始字节 0xF0")
            }
            Self::UncomputedEndByte { offset } => {
                write!(f, "SysEx 流在偏移 {offset} 处出现未配对的结束字节 0xF7")
            }
            Self::UnterminatedFrame { start_offset } => {
                write!(f, "SysEx 帧未正确终止（起始偏移 {start_offset}）")
            }
            Self::TruncatedManufacturerId => {
                write!(f, "厂商 ID 字节不完整，无法完成识别")
            }
            Self::InvalidChecksumRange { start, end, len } => write!(
                f,
                "校验和区间无效：起始 {start}，结束 {end}，有效载荷长度 {len}"
            ),
            Self::ChecksumAlgorithmRequiresNone => {
                write!(f, "当前算法为无校验和模式，不能生成或校验字节")
            }
            Self::ChecksumMismatch { computed, actual } => write!(
                f,
                "校验和验证失败：期望 0x{computed:02X}，实际 0x{actual:02X}"
            ),
            Self::InvalidPackedLength { actual } => {
                write!(f, "7-bit 打包数据长度无效：{actual} 字节")
            }
            Self::InvalidThrottleConfig { reason } => {
                write!(f, "流控节流配置无效：{reason}")
            }
            Self::PatchAddressConflict { bank, slot } => {
                write!(f, "音色槽位已存在冲突：库 {bank} 槽位 {slot}")
            }
            Self::PatchNotFound { bank, slot } => {
                write!(f, "未找到指定音色槽位：库 {bank} 槽位 {slot}")
            }
            Self::BankSizeMismatch { old_len, new_len } => {
                write!(f, "音色库大小不一致：旧 {old_len}，新 {new_len}")
            }
        }
    }
}

impl Error for SysexError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerKind {
    UniversalNonRealtime,
    UniversalRealtime,
    Educational,
    Sequential,
    Moog,
    Kurzweil,
    Ensoniq,
    Oberheim,
    Clavia,
    Waldorf,
    Kawai,
    Roland,
    Korg,
    Yamaha,
    Casio,
    Akai,
    Novation,
    Behringer,
    Access,
    Elektron,
    Arturia,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerId {
    OneByte(u8),
    ThreeByte([u8; 3]),
}

impl ManufacturerId {
    pub fn parse(data: &[u8]) -> Result<(Self, usize), SysexError> {
        let Some(&first) = data.first() else {
            return Err(SysexError::TruncatedManufacturerId);
        };
        if first > DATA_BYTE_MAX {
            return Err(SysexError::InvalidDataByte {
                offset: 0,
                byte: first,
            });
        }
        if first == 0x00 {
            if data.len() < 3 {
                return Err(SysexError::TruncatedManufacturerId);
            }
            let b1 = data[1];
            let b2 = data[2];
            if b1 > DATA_BYTE_MAX {
                return Err(SysexError::InvalidDataByte {
                    offset: 1,
                    byte: b1,
                });
            }
            if b2 > DATA_BYTE_MAX {
                return Err(SysexError::InvalidDataByte {
                    offset: 2,
                    byte: b2,
                });
            }
            Ok((Self::ThreeByte([0x00, b1, b2]), 3))
        } else {
            Ok((Self::OneByte(first), 1))
        }
    }

    pub fn byte_len(self) -> usize {
        match self {
            Self::OneByte(_) => 1,
            Self::ThreeByte(_) => 3,
        }
    }

    pub fn to_vec(self) -> Vec<u8> {
        match self {
            Self::OneByte(b) => vec![b],
            Self::ThreeByte(bytes) => bytes.to_vec(),
        }
    }

    pub fn kind(self) -> ManufacturerKind {
        match self {
            Self::OneByte(0x7E) => ManufacturerKind::UniversalNonRealtime,
            Self::OneByte(0x7F) => ManufacturerKind::UniversalRealtime,
            Self::OneByte(0x7D) => ManufacturerKind::Educational,
            Self::OneByte(0x01) => ManufacturerKind::Sequential,
            Self::OneByte(0x04) => ManufacturerKind::Moog,
            Self::OneByte(0x07) => ManufacturerKind::Kurzweil,
            Self::OneByte(0x0F) => ManufacturerKind::Ensoniq,
            Self::OneByte(0x10) => ManufacturerKind::Oberheim,
            Self::OneByte(0x33) => ManufacturerKind::Clavia,
            Self::OneByte(0x3E) => ManufacturerKind::Waldorf,
            Self::OneByte(0x40) => ManufacturerKind::Kawai,
            Self::OneByte(0x41) => ManufacturerKind::Roland,
            Self::OneByte(0x42) => ManufacturerKind::Korg,
            Self::OneByte(0x43) => ManufacturerKind::Yamaha,
            Self::OneByte(0x44) => ManufacturerKind::Casio,
            Self::OneByte(0x47) => ManufacturerKind::Akai,
            Self::ThreeByte([0x00, 0x20, 0x29]) => ManufacturerKind::Novation,
            Self::ThreeByte([0x00, 0x20, 0x32]) => ManufacturerKind::Behringer,
            Self::ThreeByte([0x00, 0x20, 0x33]) => ManufacturerKind::Access,
            Self::ThreeByte([0x00, 0x20, 0x3C]) => ManufacturerKind::Elektron,
            Self::ThreeByte([0x00, 0x20, 0x6B]) => ManufacturerKind::Arturia,
            _ => ManufacturerKind::Unknown,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self.kind() {
            ManufacturerKind::UniversalNonRealtime => "通用非实时",
            ManufacturerKind::UniversalRealtime => "通用实时",
            ManufacturerKind::Educational => "教育与实验",
            ManufacturerKind::Sequential => "Sequential",
            ManufacturerKind::Moog => "Moog",
            ManufacturerKind::Kurzweil => "Kurzweil",
            ManufacturerKind::Ensoniq => "Ensoniq",
            ManufacturerKind::Oberheim => "Oberheim",
            ManufacturerKind::Clavia => "Clavia Nord",
            ManufacturerKind::Waldorf => "Waldorf",
            ManufacturerKind::Kawai => "Kawai",
            ManufacturerKind::Roland => "Roland",
            ManufacturerKind::Korg => "Korg",
            ManufacturerKind::Yamaha => "Yamaha",
            ManufacturerKind::Casio => "Casio",
            ManufacturerKind::Akai => "Akai",
            ManufacturerKind::Novation => "Novation",
            ManufacturerKind::Behringer => "Behringer",
            ManufacturerKind::Access => "Access",
            ManufacturerKind::Elektron => "Elektron",
            ManufacturerKind::Arturia => "Arturia",
            ManufacturerKind::Unknown => "未知厂商",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexFrame {
    raw: Vec<u8>,
    manufacturer: ManufacturerId,
    payload_start: usize,
    payload_end: usize,
}

impl SysexFrame {
    pub fn parse(raw: &[u8]) -> Result<Self, SysexError> {
        if raw.len() < 3 {
            return Err(SysexError::FrameTooShort {
                actual: raw.len(),
                min_required: 3,
            });
        }
        if raw.len() > MAX_FRAME_BYTES {
            return Err(SysexError::FrameTooLarge {
                actual: raw.len(),
                max_allowed: MAX_FRAME_BYTES,
            });
        }
        if raw[0] != SYSEX_START {
            return Err(SysexError::MissingStartByte { actual: raw[0] });
        }
        let last_idx = raw.len() - 1;
        if raw[last_idx] != SYSEX_END {
            return Err(SysexError::MissingEndByte {
                actual: raw[last_idx],
            });
        }
        for (idx, &byte) in raw[1..last_idx].iter().enumerate() {
            let abs_offset = idx + 1;
            if byte == SYSEX_START {
                return Err(SysexError::NestedStartByte { offset: abs_offset });
            }
            if byte == SYSEX_END {
                return Err(SysexError::UncomputedEndByte { offset: abs_offset });
            }
            if byte > DATA_BYTE_MAX {
                return Err(SysexError::InvalidDataByte {
                    offset: abs_offset,
                    byte,
                });
            }
        }
        let (manufacturer, mfr_len) = ManufacturerId::parse(&raw[1..last_idx])?;
        Ok(Self {
            raw: raw.to_vec(),
            manufacturer,
            payload_start: 1 + mfr_len,
            payload_end: last_idx,
        })
    }

    pub fn parse_stream(stream: &[u8], ignore_realtime: bool) -> Result<Vec<Self>, SysexError> {
        let mut frames = Vec::new();
        let mut active: Option<(usize, Vec<u8>)> = None;

        for (offset, &byte) in stream.iter().enumerate() {
            if ignore_realtime && byte >= REALTIME_MIN {
                continue;
            }
            match byte {
                SYSEX_START => {
                    if active.is_some() {
                        return Err(SysexError::NestedStartByte { offset });
                    }
                    active = Some((offset, vec![SYSEX_START]));
                }
                SYSEX_END => {
                    let Some((_, mut buf)) = active.take() else {
                        return Err(SysexError::UncomputedEndByte { offset });
                    };
                    buf.push(SYSEX_END);
                    frames.push(Self::parse(&buf)?);
                }
                _ => {
                    if let Some((_, ref mut buf)) = active {
                        if byte > DATA_BYTE_MAX {
                            return Err(SysexError::InvalidDataByte { offset, byte });
                        }
                        if buf.len() >= MAX_FRAME_BYTES {
                            return Err(SysexError::FrameTooLarge {
                                actual: buf.len() + 1,
                                max_allowed: MAX_FRAME_BYTES,
                            });
                        }
                        buf.push(byte);
                    } else if byte > DATA_BYTE_MAX {
                        return Err(SysexError::InvalidDataByte { offset, byte });
                    }
                }
            }
        }

        if let Some((start_offset, _)) = active {
            return Err(SysexError::UnterminatedFrame { start_offset });
        }

        Ok(frames)
    }

    pub fn build(manufacturer: ManufacturerId, payload: &[u8]) -> Result<Self, SysexError> {
        for (offset, &byte) in payload.iter().enumerate() {
            if byte > DATA_BYTE_MAX {
                return Err(SysexError::InvalidDataByte { offset, byte });
            }
        }
        let mfr_bytes = manufacturer.to_vec();
        let total_len = 1 + mfr_bytes.len() + payload.len() + 1;
        if total_len > MAX_FRAME_BYTES {
            return Err(SysexError::FrameTooLarge {
                actual: total_len,
                max_allowed: MAX_FRAME_BYTES,
            });
        }
        let mut raw = Vec::with_capacity(total_len);
        raw.push(SYSEX_START);
        raw.extend_from_slice(&mfr_bytes);
        raw.extend_from_slice(payload);
        raw.push(SYSEX_END);
        Self::parse(&raw)
    }

    pub fn raw(&self) -> &[u8] {
        &self.raw
    }

    pub fn payload(&self) -> &[u8] {
        &self.raw[self.payload_start..self.payload_end]
    }

    pub fn manufacturer(&self) -> ManufacturerId {
        self.manufacturer
    }

    pub fn total_bytes(&self) -> usize {
        self.raw.len()
    }

    pub fn is_universal_realtime(&self) -> bool {
        self.manufacturer.kind() == ManufacturerKind::UniversalRealtime
    }

    pub fn is_universal_non_realtime(&self) -> bool {
        self.manufacturer.kind() == ManufacturerKind::UniversalNonRealtime
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumAlgorithm {
    None,
    Roland,
    Yamaha,
    Xor,
}

pub fn compute_roland_checksum(data: &[u8]) -> u8 {
    let mut sum: u32 = 0;
    for &byte in data {
        sum = sum.wrapping_add(u32::from(byte & DATA_BYTE_MAX));
    }
    let rem = (sum & 0x7F) as u8;
    (128u8.wrapping_sub(rem)) & DATA_BYTE_MAX
}

pub fn compute_yamaha_checksum(data: &[u8]) -> u8 {
    let mut sum: u32 = 0;
    for &byte in data {
        sum = sum.wrapping_add(u32::from(byte & DATA_BYTE_MAX));
    }
    (!sum).wrapping_add(1) as u8 & DATA_BYTE_MAX
}

pub fn compute_xor_checksum(data: &[u8]) -> u8 {
    let mut acc: u8 = 0;
    for &byte in data {
        acc ^= byte & DATA_BYTE_MAX;
    }
    acc & DATA_BYTE_MAX
}

pub fn compute_checksum(
    algorithm: ChecksumAlgorithm,
    data: &[u8],
) -> Result<Option<u8>, SysexError> {
    for (offset, &byte) in data.iter().enumerate() {
        if byte > DATA_BYTE_MAX {
            return Err(SysexError::InvalidDataByte { offset, byte });
        }
    }
    let value = match algorithm {
        ChecksumAlgorithm::None => return Ok(None),
        ChecksumAlgorithm::Roland => compute_roland_checksum(data),
        ChecksumAlgorithm::Yamaha => compute_yamaha_checksum(data),
        ChecksumAlgorithm::Xor => compute_xor_checksum(data),
    };
    Ok(Some(value))
}

pub fn verify_frame_checksum(
    frame: &SysexFrame,
    algorithm: ChecksumAlgorithm,
    start_offset: usize,
    checksum_offset_from_end: usize,
) -> Result<bool, SysexError> {
    if algorithm == ChecksumAlgorithm::None {
        return Err(SysexError::ChecksumAlgorithmRequiresNone);
    }
    let payload = frame.payload();
    if checksum_offset_from_end == 0 || checksum_offset_from_end > payload.len() {
        return Err(SysexError::InvalidChecksumRange {
            start: start_offset,
            end: payload.len().saturating_sub(checksum_offset_from_end),
            len: payload.len(),
        });
    }
    let checksum_idx = payload.len() - checksum_offset_from_end;
    if start_offset > checksum_idx {
        return Err(SysexError::InvalidChecksumRange {
            start: start_offset,
            end: checksum_idx,
            len: payload.len(),
        });
    }
    let data = &payload[start_offset..checksum_idx];
    let actual = payload[checksum_idx];
    let computed = match compute_checksum(algorithm, data)? {
        Some(v) => v,
        None => return Err(SysexError::ChecksumAlgorithmRequiresNone),
    };
    if computed != actual {
        return Err(SysexError::ChecksumMismatch { computed, actual });
    }
    Ok(true)
}

pub fn append_checksum(algorithm: ChecksumAlgorithm, data: &[u8]) -> Result<Vec<u8>, SysexError> {
    let mut out = data.to_vec();
    if let Some(cs) = compute_checksum(algorithm, data)? {
        out.push(cs);
    }
    Ok(out)
}

pub fn encode_7bit_packed(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((raw.len() / 7 + 1) * 8);
    let mut idx = 0usize;
    while idx < raw.len() {
        let chunk_end = (idx + 7).min(raw.len());
        let chunk = &raw[idx..chunk_end];
        let mut msb_byte: u8 = 0;
        let mut data_bytes = Vec::with_capacity(chunk.len());
        for (bit_pos, &byte) in chunk.iter().enumerate() {
            if (byte & 0x80) != 0 {
                msb_byte |= 1u8 << (6 - bit_pos);
            }
            data_bytes.push(byte & DATA_BYTE_MAX);
        }
        out.push(msb_byte);
        out.extend_from_slice(&data_bytes);
        idx = chunk_end;
    }
    out
}

pub fn decode_7bit_packed(packed: &[u8]) -> Result<Vec<u8>, SysexError> {
    if packed.is_empty() {
        return Ok(Vec::new());
    }
    let remainder = packed.len() % 8;
    if remainder == 1 {
        return Err(SysexError::InvalidPackedLength {
            actual: packed.len(),
        });
    }
    let mut out = Vec::with_capacity((packed.len() / 8 + 1) * 7);
    let mut idx = 0usize;
    while idx < packed.len() {
        let msb_byte = packed[idx];
        if msb_byte > DATA_BYTE_MAX {
            return Err(SysexError::InvalidDataByte {
                offset: idx,
                byte: msb_byte,
            });
        }
        let chunk_end = (idx + 8).min(packed.len());
        let group = &packed[idx + 1..chunk_end];
        for (bit_pos, &byte) in group.iter().enumerate() {
            if byte > DATA_BYTE_MAX {
                return Err(SysexError::InvalidDataByte {
                    offset: idx + 1 + bit_pos,
                    byte,
                });
            }
            let msb = if (msb_byte & (1u8 << (6 - bit_pos))) != 0 {
                0x80u8
            } else {
                0u8
            };
            out.push(byte | msb);
        }
        idx = chunk_end;
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub max_packet_bytes: usize,
    pub min_inter_packet_delay_us: u64,
    pub hardware_buffer_bytes: usize,
    pub safety_margin_percent: u8,
    pub drain_rate_bytes_per_sec: u32,
    pub high_watermark_percent: u8,
}

impl ThrottleConfig {
    pub fn default_midi1() -> Self {
        Self {
            max_packet_bytes: 256,
            min_inter_packet_delay_us: 20_000,
            hardware_buffer_bytes: 512,
            safety_margin_percent: 20,
            drain_rate_bytes_per_sec: DEFAULT_MIDI1_RATE_BPS,
            high_watermark_percent: 75,
        }
    }

    pub fn validate(&self) -> Result<(), SysexError> {
        if self.max_packet_bytes == 0 {
            return Err(SysexError::InvalidThrottleConfig {
                reason: "单包最大字节数必须大于 0".to_string(),
            });
        }
        if self.hardware_buffer_bytes == 0 {
            return Err(SysexError::InvalidThrottleConfig {
                reason: "硬件缓冲区容量必须大于 0".to_string(),
            });
        }
        if self.drain_rate_bytes_per_sec == 0 {
            return Err(SysexError::InvalidThrottleConfig {
                reason: "传输速率必须大于 0 字节每秒".to_string(),
            });
        }
        if self.safety_margin_percent > 200 {
            return Err(SysexError::InvalidThrottleConfig {
                reason: "安全余量百分比不得超过 200".to_string(),
            });
        }
        if self.high_watermark_percent == 0 || self.high_watermark_percent > 100 {
            return Err(SysexError::InvalidThrottleConfig {
                reason: "高水位百分比必须在 1 到 100 之间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferPacket {
    pub index: usize,
    pub frame_index: usize,
    pub data: Vec<u8>,
    pub send_at_us: u64,
    pub wire_time_us: u64,
    pub delay_after_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferPlan {
    pub packets: Vec<TransferPacket>,
    pub total_bytes: usize,
    pub total_duration_us: u64,
    pub peak_buffer_bytes: usize,
    pub overflow_risk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferSimulationReport {
    pub peak_bytes: usize,
    pub capacity_bytes: usize,
    pub utilization_percent: u8,
    pub overflow_events: usize,
    pub recommended_extra_delay_us: u64,
}

pub fn compute_wire_time_us(
    byte_count: usize,
    drain_rate_bytes_per_sec: u32,
) -> Result<u64, SysexError> {
    if drain_rate_bytes_per_sec == 0 {
        return Err(SysexError::InvalidThrottleConfig {
            reason: "传输速率必须大于 0 字节每秒".to_string(),
        });
    }
    let numerator = u128::from(byte_count as u64) * 1_000_000u128;
    let denom = u128::from(drain_rate_bytes_per_sec);
    let micros = (numerator + denom - 1) / denom;
    Ok(match u64::try_from(micros) {
        Ok(v) => v,
        Err(_) => u64::MAX,
    })
}

pub fn recommend_packet_delay_us(
    packet_bytes: usize,
    config: &ThrottleConfig,
) -> Result<u64, SysexError> {
    config.validate()?;
    let wire_us = compute_wire_time_us(packet_bytes, config.drain_rate_bytes_per_sec)?;
    let margin_us = (u128::from(wire_us) * u128::from(config.safety_margin_percent)) / 100u128;
    let scaled_delay = match u64::try_from(margin_us) {
        Ok(v) => v,
        Err(_) => u64::MAX,
    };
    Ok(scaled_delay.max(config.min_inter_packet_delay_us))
}

pub fn plan_bulk_transfer(
    frames: &[SysexFrame],
    config: &ThrottleConfig,
) -> Result<TransferPlan, SysexError> {
    config.validate()?;
    let mut packets = Vec::new();
    let mut cursor_us: u64 = 0;
    let mut total_bytes: usize = 0;
    let mut packet_index: usize = 0;

    for (frame_index, frame) in frames.iter().enumerate() {
        let raw = frame.raw();
        let mut offset = 0usize;
        while offset < raw.len() {
            let end = (offset + config.max_packet_bytes).min(raw.len());
            let chunk = raw[offset..end].to_vec();
            let wire_time_us = compute_wire_time_us(chunk.len(), config.drain_rate_bytes_per_sec)?;
            let delay_after_us = recommend_packet_delay_us(chunk.len(), config)?;
            total_bytes = total_bytes.saturating_add(chunk.len());
            packets.push(TransferPacket {
                index: packet_index,
                frame_index,
                data: chunk,
                send_at_us: cursor_us,
                wire_time_us,
                delay_after_us,
            });
            cursor_us = cursor_us
                .saturating_add(wire_time_us)
                .saturating_add(delay_after_us);
            packet_index = packet_index.saturating_add(1);
            offset = end;
        }
    }

    let mut plan = TransferPlan {
        packets,
        total_bytes,
        total_duration_us: cursor_us,
        peak_buffer_bytes: 0,
        overflow_risk: false,
    };
    let report = simulate_receiver_buffer(&plan, config)?;
    plan.peak_buffer_bytes = report.peak_bytes;
    plan.overflow_risk =
        report.overflow_events > 0 || report.utilization_percent >= config.high_watermark_percent;
    Ok(plan)
}

pub fn simulate_receiver_buffer(
    plan: &TransferPlan,
    config: &ThrottleConfig,
) -> Result<BufferSimulationReport, SysexError> {
    config.validate()?;
    let mut buffered: usize = 0;
    let mut peak_bytes: usize = 0;
    let mut overflow_events: usize = 0;
    let mut last_time_us: u64 = 0;
    let mut max_overflow_bytes: usize = 0;

    for packet in &plan.packets {
        let elapsed_us = packet.send_at_us.saturating_sub(last_time_us);
        let drained =
            (u128::from(elapsed_us) * u128::from(config.drain_rate_bytes_per_sec)) / 1_000_000u128;
        let drained_bytes = match usize::try_from(drained) {
            Ok(v) => v,
            Err(_) => usize::MAX,
        };
        buffered = buffered.saturating_sub(drained_bytes);
        buffered = buffered.saturating_add(packet.data.len());
        if buffered > peak_bytes {
            peak_bytes = buffered;
        }
        if buffered > config.hardware_buffer_bytes {
            overflow_events = overflow_events.saturating_add(1);
            let excess = buffered.saturating_sub(config.hardware_buffer_bytes);
            if excess > max_overflow_bytes {
                max_overflow_bytes = excess;
            }
        }
        last_time_us = packet.send_at_us;
    }

    let utilization_raw =
        (u128::from(peak_bytes as u64) * 100u128) / u128::from(config.hardware_buffer_bytes as u64);
    let utilization_percent = match u8::try_from(utilization_raw.min(100)) {
        Ok(v) => v,
        Err(_) => 100,
    };
    let recommended_extra_delay_us = if max_overflow_bytes > 0 {
        compute_wire_time_us(max_overflow_bytes, config.drain_rate_bytes_per_sec)?
    } else {
        0
    };

    Ok(BufferSimulationReport {
        peak_bytes,
        capacity_bytes: config.hardware_buffer_bytes,
        utilization_percent,
        overflow_events,
        recommended_extra_delay_us,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PatchAddress {
    pub bank: u8,
    pub slot: u8,
}

impl PatchAddress {
    pub fn new(bank: u8, slot: u8) -> Self {
        Self { bank, slot }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchRecord {
    pub address: PatchAddress,
    pub name: String,
    pub manufacturer: ManufacturerId,
    pub model_id: Vec<u8>,
    pub version: u32,
    pub tags: BTreeSet<String>,
    pub data: Vec<u8>,
    pub checksum_algorithm: ChecksumAlgorithm,
}

impl PatchRecord {
    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01b3;
        let update = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(prime);
            }
        };
        update(&mut hash, &[self.address.bank, self.address.slot]);
        update(&mut hash, self.name.as_bytes());
        update(&mut hash, &self.manufacturer.to_vec());
        update(&mut hash, &self.model_id);
        update(&mut hash, &self.version.to_le_bytes());
        for tag in &self.tags {
            update(&mut hash, tag.as_bytes());
            update(&mut hash, &[0xFF]);
        }
        update(&mut hash, &self.data);
        hash
    }

    pub fn to_sysex_frame(&self) -> Result<SysexFrame, SysexError> {
        let mut body = Vec::with_capacity(self.model_id.len() + 2 + self.data.len());
        body.extend_from_slice(&self.model_id);
        body.push(self.address.bank & DATA_BYTE_MAX);
        body.push(self.address.slot & DATA_BYTE_MAX);
        body.extend_from_slice(&self.data);
        let payload = append_checksum(self.checksum_algorithm, &body)?;
        SysexFrame::build(self.manufacturer, &payload)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteChange {
    pub offset: usize,
    pub old_value: u8,
    pub new_value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSpan {
    pub start_offset: usize,
    pub end_offset: usize,
    pub old_bytes: Vec<u8>,
    pub new_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchDiff {
    pub address: PatchAddress,
    pub name_changed: Option<(String, String)>,
    pub version_changed: Option<(u32, u32)>,
    pub old_len: usize,
    pub new_len: usize,
    pub changes: Vec<ByteChange>,
    pub spans: Vec<DiffSpan>,
    pub tags_added: BTreeSet<String>,
    pub tags_removed: BTreeSet<String>,
    pub old_fingerprint: u64,
    pub new_fingerprint: u64,
}

impl PatchDiff {
    pub fn is_empty(&self) -> bool {
        self.name_changed.is_none()
            && self.version_changed.is_none()
            && self.old_len == self.new_len
            && self.changes.is_empty()
            && self.tags_added.is_empty()
            && self.tags_removed.is_empty()
    }
}

pub fn diff_patches(old_patch: &PatchRecord, new_patch: &PatchRecord) -> PatchDiff {
    let name_changed = if old_patch.name != new_patch.name {
        Some((old_patch.name.clone(), new_patch.name.clone()))
    } else {
        None
    };
    let version_changed = if old_patch.version != new_patch.version {
        Some((old_patch.version, new_patch.version))
    } else {
        None
    };

    let shared_len = old_patch.data.len().min(new_patch.data.len());
    let mut changes = Vec::new();
    let mut spans = Vec::new();
    let mut current_span: Option<DiffSpan> = None;

    for offset in 0..shared_len {
        let old_value = old_patch.data[offset];
        let new_value = new_patch.data[offset];
        if old_value != new_value {
            changes.push(ByteChange {
                offset,
                old_value,
                new_value,
            });
            match current_span {
                Some(ref mut span) if span.end_offset == offset => {
                    span.end_offset = offset + 1;
                    span.old_bytes.push(old_value);
                    span.new_bytes.push(new_value);
                }
                _ => {
                    if let Some(finished) = current_span.take() {
                        spans.push(finished);
                    }
                    current_span = Some(DiffSpan {
                        start_offset: offset,
                        end_offset: offset + 1,
                        old_bytes: vec![old_value],
                        new_bytes: vec![new_value],
                    });
                }
            }
        }
    }
    if let Some(finished) = current_span.take() {
        spans.push(finished);
    }

    if old_patch.data.len() != new_patch.data.len() {
        let tail_start = shared_len;
        let tail_end = old_patch.data.len().max(new_patch.data.len());
        let old_bytes = if tail_start < old_patch.data.len() {
            old_patch.data[tail_start..].to_vec()
        } else {
            Vec::new()
        };
        let new_bytes = if tail_start < new_patch.data.len() {
            new_patch.data[tail_start..].to_vec()
        } else {
            Vec::new()
        };
        spans.push(DiffSpan {
            start_offset: tail_start,
            end_offset: tail_end,
            old_bytes,
            new_bytes,
        });
    }

    let tags_added = new_patch
        .tags
        .difference(&old_patch.tags)
        .cloned()
        .collect();
    let tags_removed = old_patch
        .tags
        .difference(&new_patch.tags)
        .cloned()
        .collect();

    PatchDiff {
        address: new_patch.address,
        name_changed,
        version_changed,
        old_len: old_patch.data.len(),
        new_len: new_patch.data.len(),
        changes,
        spans,
        tags_added,
        tags_removed,
        old_fingerprint: old_patch.fingerprint_fnv1a64(),
        new_fingerprint: new_patch.fingerprint_fnv1a64(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankDiff {
    pub added: BTreeMap<PatchAddress, u64>,
    pub removed: BTreeMap<PatchAddress, u64>,
    pub modified: BTreeMap<PatchAddress, PatchDiff>,
    pub unchanged_count: usize,
}

impl BankDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexBankSnapshot {
    pub bank_name: String,
    pub revision: u64,
    pub patches: BTreeMap<PatchAddress, PatchRecord>,
}

impl SysexBankSnapshot {
    pub fn new(bank_name: String, revision: u64) -> Self {
        Self {
            bank_name,
            revision,
            patches: BTreeMap::new(),
        }
    }

    pub fn insert_patch(&mut self, patch: PatchRecord) -> Result<(), SysexError> {
        if self.patches.contains_key(&patch.address) {
            return Err(SysexError::PatchAddressConflict {
                bank: patch.address.bank,
                slot: patch.address.slot,
            });
        }
        self.patches.insert(patch.address, patch);
        Ok(())
    }

    pub fn upsert_patch(&mut self, patch: PatchRecord) -> Option<PatchRecord> {
        self.patches.insert(patch.address, patch)
    }

    pub fn remove_patch(&mut self, address: PatchAddress) -> Result<PatchRecord, SysexError> {
        self.patches
            .remove(&address)
            .ok_or(SysexError::PatchNotFound {
                bank: address.bank,
                slot: address.slot,
            })
    }

    pub fn get_patch(&self, address: PatchAddress) -> Option<&PatchRecord> {
        self.patches.get(&address)
    }

    pub fn filter_by_manufacturer(&self, kind: ManufacturerKind) -> Vec<&PatchRecord> {
        self.patches
            .values()
            .filter(|patch| patch.manufacturer.kind() == kind)
            .collect()
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<&PatchRecord> {
        self.patches
            .values()
            .filter(|patch| patch.tags.contains(tag))
            .collect()
    }

    pub fn export_frames(&self) -> Result<Vec<SysexFrame>, SysexError> {
        let mut frames = Vec::with_capacity(self.patches.len());
        for patch in self.patches.values() {
            frames.push(patch.to_sysex_frame()?);
        }
        Ok(frames)
    }

    pub fn verify_all_frames(&self) -> Result<usize, SysexError> {
        let frames = self.export_frames()?;
        for (patch, frame) in self.patches.values().zip(frames.iter()) {
            if patch.checksum_algorithm != ChecksumAlgorithm::None {
                verify_frame_checksum(frame, patch.checksum_algorithm, 0, 1)?;
            }
        }
        Ok(frames.len())
    }

    pub fn plan_bulk_dump(&self, config: &ThrottleConfig) -> Result<TransferPlan, SysexError> {
        let frames = self.export_frames()?;
        plan_bulk_transfer(&frames, config)
    }

    pub fn diff_against(&self, newer: &Self) -> BankDiff {
        let mut added = BTreeMap::new();
        let mut removed = BTreeMap::new();
        let mut modified = BTreeMap::new();
        let mut unchanged_count = 0usize;

        for (addr, old_patch) in &self.patches {
            match newer.patches.get(addr) {
                None => {
                    removed.insert(*addr, old_patch.fingerprint_fnv1a64());
                }
                Some(new_patch) => {
                    let patch_diff = diff_patches(old_patch, new_patch);
                    if patch_diff.is_empty() {
                        unchanged_count = unchanged_count.saturating_add(1);
                    } else {
                        modified.insert(*addr, patch_diff);
                    }
                }
            }
        }

        for (addr, new_patch) in &newer.patches {
            if !self.patches.contains_key(addr) {
                added.insert(*addr, new_patch.fingerprint_fnv1a64());
            }
        }

        BankDiff {
            added,
            removed,
            modified,
            unchanged_count,
        }
    }
}

#[cfg(test)]
mod tests;
