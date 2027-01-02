use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const DATA_BYTE_MAX: u8 = 0x7F;
const EXTENDED_MFR_PREFIX: u8 = 0x00;
const MAX_FRAME_BYTES: usize = 65_536;
const MIN_FRAME_BYTES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManufacturerId {
    OneByte(u8),
    ThreeByte([u8; 3]),
}

impl ManufacturerId {
    pub fn from_single(id: u8) -> Result<Self, SysexSpecError> {
        if id == EXTENDED_MFR_PREFIX {
            return Err(SysexSpecError::InvalidManufacturerId {
                reason: String::from("单字节制造商标识不能为 0x00 扩展前缀"),
            });
        }
        if id > DATA_BYTE_MAX {
            return Err(SysexSpecError::NonSevenBitByte {
                index: 0,
                value: id,
            });
        }
        Ok(Self::OneByte(id))
    }

    pub fn from_extended(high: u8, low: u8) -> Result<Self, SysexSpecError> {
        if high > DATA_BYTE_MAX {
            return Err(SysexSpecError::NonSevenBitByte {
                index: 1,
                value: high,
            });
        }
        if low > DATA_BYTE_MAX {
            return Err(SysexSpecError::NonSevenBitByte {
                index: 2,
                value: low,
            });
        }
        if high == 0 && low == 0 {
            return Err(SysexSpecError::InvalidManufacturerId {
                reason: String::from("三字节扩展制造商标识不能全为 0x00"),
            });
        }
        Ok(Self::ThreeByte([EXTENDED_MFR_PREFIX, high, low]))
    }

    pub fn encoded_len(self) -> usize {
        match self {
            Self::OneByte(_) => 1,
            Self::ThreeByte(_) => 3,
        }
    }

    pub fn write_to(self, out: &mut Vec<u8>) {
        match self {
            Self::OneByte(id) => out.push(id),
            Self::ThreeByte(bytes) => out.extend_from_slice(&bytes),
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), SysexSpecError> {
        let Some(&first) = bytes.first() else {
            return Err(SysexSpecError::FrameTooShort {
                actual: bytes.len(),
                minimum: 1,
            });
        };
        if first > DATA_BYTE_MAX {
            return Err(SysexSpecError::NonSevenBitByte {
                index: 0,
                value: first,
            });
        }
        if first == EXTENDED_MFR_PREFIX {
            if bytes.len() < 3 {
                return Err(SysexSpecError::InvalidManufacturerId {
                    reason: String::from("三字节扩展制造商标识数据不足"),
                });
            }
            let id = Self::from_extended(bytes[1], bytes[2])?;
            Ok((id, 3))
        } else {
            Ok((Self::OneByte(first), 1))
        }
    }

    pub fn as_key(self) -> u32 {
        match self {
            Self::OneByte(a) => u32::from(a),
            Self::ThreeByte([a, b, c]) => {
                0x0100_0000 | (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c)
            }
        }
    }

    pub fn is_universal(self) -> bool {
        matches!(self, Self::OneByte(0x7E | 0x7F))
    }

    pub fn known_name(self) -> Option<&'static str> {
        match self {
            Self::OneByte(0x41) => Some("Roland"),
            Self::OneByte(0x42) => Some("Korg"),
            Self::OneByte(0x43) => Some("Yamaha"),
            Self::OneByte(0x47) => Some("Akai"),
            Self::OneByte(0x7E) => Some("Universal Non-Realtime"),
            Self::OneByte(0x7F) => Some("Universal Realtime"),
            Self::ThreeByte([0x00, 0x20, 0x29]) => Some("Focusrite Novation"),
            Self::ThreeByte([0x00, 0x20, 0x6B]) => Some("Arturia"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NibbleOrder {
    HighFirst,
    LowFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumKind {
    None,
    Roland,
    Yamaha,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexFrame {
    pub manufacturer: ManufacturerId,
    pub payload: Vec<u8>,
    pub checksum_kind: ChecksumKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexAuditSummary {
    pub total_frames: usize,
    pub manufacturer_counts: BTreeMap<u32, usize>,
    pub checksum_kinds_seen: BTreeSet<u8>,
    pub total_payload_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexSpecError {
    FrameTooShort { actual: usize, minimum: usize },
    FrameTooLong { actual: usize, limit: usize },
    MissingStartByte { actual: u8 },
    MissingEndByte { actual: u8 },
    NonSevenBitByte { index: usize, value: u8 },
    InvalidManufacturerId { reason: String },
    OddNibbleLength { actual: usize },
    InvalidNibbleValue { index: usize, value: u8 },
    InvalidPackedGroupTail { remaining: usize },
    ChecksumMismatch { expected: u8, actual: u8 },
    MissingChecksumByte,
}

impl fmt::Display for SysexSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort { actual, minimum } => {
                write!(
                    f,
                    "SysEx 帧长度不足：当前 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::FrameTooLong { actual, limit } => {
                write!(
                    f,
                    "SysEx 帧长度超出上限：当前 {actual} 字节，上限 {limit} 字节"
                )
            }
            Self::MissingStartByte { actual } => {
                write!(f, "SysEx 起始字节无效：期望 0xF0，实际 0x{actual:02X}")
            }
            Self::MissingEndByte { actual } => {
                write!(f, "SysEx 结束字节无效：期望 0xF7，实际 0x{actual:02X}")
            }
            Self::NonSevenBitByte { index, value } => {
                write!(
                    f,
                    "SysEx 数据字节越界：索引 {index} 的值 0x{value:02X} 超过 0x7F"
                )
            }
            Self::InvalidManufacturerId { reason } => {
                write!(f, "制造商标识非法：{reason}")
            }
            Self::OddNibbleLength { actual } => {
                write!(f, "半字节流长度必须为偶数：当前 {actual} 字节")
            }
            Self::InvalidNibbleValue { index, value } => {
                write!(f, "半字节值越界：索引 {index} 的值 0x{value:02X} 超过 0x0F")
            }
            Self::InvalidPackedGroupTail { remaining } => {
                write!(f, "7-bit 紧凑打包分组长度无效：剩余 {remaining} 字节")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "SysEx 校验和不匹配：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::MissingChecksumByte => write!(f, "SysEx 帧缺少校验和字节"),
        }
    }
}

impl std::error::Error for SysexSpecError {}

pub fn sysex_start_byte() -> u8 {
    SYSEX_START
}

pub fn sysex_end_byte() -> u8 {
    SYSEX_END
}

pub fn max_sysex_frame_bytes() -> usize {
    MAX_FRAME_BYTES
}

pub fn validate_seven_bit_slice(bytes: &[u8]) -> Result<(), SysexSpecError> {
    for (index, &value) in bytes.iter().enumerate() {
        if value > DATA_BYTE_MAX {
            return Err(SysexSpecError::NonSevenBitByte { index, value });
        }
    }
    Ok(())
}

pub fn compute_roland_checksum(data: &[u8]) -> Result<u8, SysexSpecError> {
    validate_seven_bit_slice(data)?;
    let sum = data.iter().fold(0_u8, |acc, &byte| acc.wrapping_add(byte)) & DATA_BYTE_MAX;
    Ok((128_u8.wrapping_sub(sum)) & DATA_BYTE_MAX)
}

pub fn compute_yamaha_checksum(data: &[u8]) -> Result<u8, SysexSpecError> {
    validate_seven_bit_slice(data)?;
    let sum = data.iter().fold(0_u8, |acc, &byte| acc.wrapping_add(byte)) & DATA_BYTE_MAX;
    Ok((0_u8.wrapping_sub(sum)) & DATA_BYTE_MAX)
}

pub fn compute_checksum(data: &[u8], kind: ChecksumKind) -> Result<Option<u8>, SysexSpecError> {
    match kind {
        ChecksumKind::None => {
            validate_seven_bit_slice(data)?;
            Ok(None)
        }
        ChecksumKind::Roland => compute_roland_checksum(data).map(Some),
        ChecksumKind::Yamaha => compute_yamaha_checksum(data).map(Some),
    }
}

pub fn verify_checksum(
    data: &[u8],
    checksum: u8,
    kind: ChecksumKind,
) -> Result<(), SysexSpecError> {
    if checksum > DATA_BYTE_MAX {
        return Err(SysexSpecError::NonSevenBitByte {
            index: data.len(),
            value: checksum,
        });
    }
    let Some(expected) = compute_checksum(data, kind)? else {
        return Ok(());
    };
    if expected != checksum {
        return Err(SysexSpecError::ChecksumMismatch {
            expected,
            actual: checksum,
        });
    }
    Ok(())
}

pub fn nibblize_bytes(raw: &[u8], order: NibbleOrder) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() * 2);
    for &byte in raw {
        let high = (byte >> 4) & 0x0F;
        let low = byte & 0x0F;
        match order {
            NibbleOrder::HighFirst => {
                out.push(high);
                out.push(low);
            }
            NibbleOrder::LowFirst => {
                out.push(low);
                out.push(high);
            }
        }
    }
    out
}

pub fn denibblize_bytes(nibbles: &[u8], order: NibbleOrder) -> Result<Vec<u8>, SysexSpecError> {
    if nibbles.len() % 2 != 0 {
        return Err(SysexSpecError::OddNibbleLength {
            actual: nibbles.len(),
        });
    }
    let mut out = Vec::with_capacity(nibbles.len() / 2);
    for (pair_idx, pair) in nibbles.chunks_exact(2).enumerate() {
        let first = pair[0];
        let second = pair[1];
        if first > 0x0F {
            return Err(SysexSpecError::InvalidNibbleValue {
                index: pair_idx * 2,
                value: first,
            });
        }
        if second > 0x0F {
            return Err(SysexSpecError::InvalidNibbleValue {
                index: pair_idx * 2 + 1,
                value: second,
            });
        }
        let byte = match order {
            NibbleOrder::HighFirst => (first << 4) | second,
            NibbleOrder::LowFirst => (second << 4) | first,
        };
        out.push(byte);
    }
    Ok(out)
}

pub fn pack_8bit_to_7bit(raw: &[u8]) -> Vec<u8> {
    let full_groups = raw.len() / 7;
    let rem = raw.len() % 7;
    let capacity = full_groups * 8 + if rem > 0 { rem + 1 } else { 0 };
    let mut out = Vec::with_capacity(capacity);
    for chunk in raw.chunks(7) {
        let mut msbs = 0_u8;
        for (i, &byte) in chunk.iter().enumerate() {
            if (byte & 0x80) != 0 {
                msbs |= 1_u8 << (6 - i);
            }
        }
        out.push(msbs & DATA_BYTE_MAX);
        for &byte in chunk {
            out.push(byte & DATA_BYTE_MAX);
        }
    }
    out
}

pub fn unpack_7bit_to_8bit(packed: &[u8]) -> Result<Vec<u8>, SysexSpecError> {
    validate_seven_bit_slice(packed)?;
    let mut out = Vec::with_capacity((packed.len() / 8) * 7 + (packed.len() % 8));
    let mut offset = 0_usize;
    while offset < packed.len() {
        let remaining = packed.len() - offset;
        if remaining == 1 {
            return Err(SysexSpecError::InvalidPackedGroupTail { remaining });
        }
        let group_len = remaining.min(8);
        let msbs = packed[offset];
        for i in 0..(group_len - 1) {
            let bit = (msbs >> (6 - i)) & 0x01;
            let low = packed[offset + 1 + i];
            out.push(low | (bit << 7));
        }
        offset += group_len;
    }
    Ok(out)
}

pub fn encode_sysex_frame(frame: &SysexFrame) -> Result<Vec<u8>, SysexSpecError> {
    let checksum = compute_checksum(&frame.payload, frame.checksum_kind)?;
    let mfr_len = frame.manufacturer.encoded_len();
    let checksum_len = usize::from(checksum.is_some());
    let total_len = 2 + mfr_len + frame.payload.len() + checksum_len;
    if total_len > MAX_FRAME_BYTES {
        return Err(SysexSpecError::FrameTooLong {
            actual: total_len,
            limit: MAX_FRAME_BYTES,
        });
    }
    let mut out = Vec::with_capacity(total_len);
    out.push(SYSEX_START);
    frame.manufacturer.write_to(&mut out);
    out.extend_from_slice(&frame.payload);
    if let Some(byte) = checksum {
        out.push(byte);
    }
    out.push(SYSEX_END);
    Ok(out)
}

pub fn decode_sysex_frame(
    raw: &[u8],
    checksum_kind: ChecksumKind,
) -> Result<SysexFrame, SysexSpecError> {
    if raw.len() < MIN_FRAME_BYTES {
        return Err(SysexSpecError::FrameTooShort {
            actual: raw.len(),
            minimum: MIN_FRAME_BYTES,
        });
    }
    if raw.len() > MAX_FRAME_BYTES {
        return Err(SysexSpecError::FrameTooLong {
            actual: raw.len(),
            limit: MAX_FRAME_BYTES,
        });
    }
    let first = raw[0];
    if first != SYSEX_START {
        return Err(SysexSpecError::MissingStartByte { actual: first });
    }
    let last = raw[raw.len() - 1];
    if last != SYSEX_END {
        return Err(SysexSpecError::MissingEndByte { actual: last });
    }
    let body = &raw[1..raw.len() - 1];
    let (manufacturer, mfr_len) = ManufacturerId::parse(body)?;
    let after_mfr = &body[mfr_len..];
    let payload = match checksum_kind {
        ChecksumKind::None => {
            validate_seven_bit_slice(after_mfr)?;
            after_mfr.to_vec()
        }
        ChecksumKind::Roland | ChecksumKind::Yamaha => {
            if after_mfr.is_empty() {
                return Err(SysexSpecError::MissingChecksumByte);
            }
            let split = after_mfr.len() - 1;
            let data = &after_mfr[..split];
            let actual_checksum = after_mfr[split];
            verify_checksum(data, actual_checksum, checksum_kind)?;
            data.to_vec()
        }
    };
    Ok(SysexFrame {
        manufacturer,
        payload,
        checksum_kind,
    })
}

pub fn known_manufacturer_catalog() -> BTreeMap<u32, &'static str> {
    let entries = [
        ManufacturerId::OneByte(0x41),
        ManufacturerId::OneByte(0x42),
        ManufacturerId::OneByte(0x43),
        ManufacturerId::OneByte(0x47),
        ManufacturerId::OneByte(0x7E),
        ManufacturerId::OneByte(0x7F),
        ManufacturerId::ThreeByte([0x00, 0x20, 0x29]),
        ManufacturerId::ThreeByte([0x00, 0x20, 0x6B]),
    ];
    let mut map = BTreeMap::new();
    for id in entries {
        if let Some(name) = id.known_name() {
            map.insert(id.as_key(), name);
        }
    }
    map
}

fn checksum_kind_tag(kind: ChecksumKind) -> u8 {
    match kind {
        ChecksumKind::None => 0,
        ChecksumKind::Roland => 1,
        ChecksumKind::Yamaha => 2,
    }
}

pub fn audit_sysex_frames(frames: &[SysexFrame]) -> SysexAuditSummary {
    let mut manufacturer_counts = BTreeMap::new();
    let mut checksum_kinds_seen = BTreeSet::new();
    let mut total_payload_bytes = 0_usize;
    for frame in frames {
        let key = frame.manufacturer.as_key();
        let entry = manufacturer_counts.entry(key).or_insert(0);
        *entry += 1;
        checksum_kinds_seen.insert(checksum_kind_tag(frame.checksum_kind));
        total_payload_bytes += frame.payload.len();
    }
    SysexAuditSummary {
        total_frames: frames.len(),
        manufacturer_counts,
        checksum_kinds_seen,
        total_payload_bytes,
    }
}

#[cfg(test)]
mod tests;
