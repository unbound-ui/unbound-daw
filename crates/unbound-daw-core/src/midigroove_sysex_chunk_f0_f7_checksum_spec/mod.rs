use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const REALTIME_MIN: u8 = 0xF8;
const DATA_MAX: u8 = 0x7F;
const EXTENDED_MANUFACTURER_PREFIX: u8 = 0x00;
const EDUCATIONAL_MANUFACTURER: u8 = 0x7D;
const UNIVERSAL_NON_REALTIME: u8 = 0x7E;
const UNIVERSAL_REALTIME: u8 = 0x7F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExError {
    EmptyInput,
    MissingStartStatus { actual: u8 },
    MissingEndStatus { actual: u8 },
    UnexpectedNestedStart { index: usize },
    InvalidDataByte { index: usize, value: u8 },
    TruncatedManufacturerId { available: usize },
    ReservedManufacturerZero,
    InvalidManufacturerByte { value: u8 },
    EmptyPayload,
    PayloadTooLarge { size: usize, limit: usize },
    ChecksumMismatch { expected: u8, actual: u8 },
    WireLengthExceeded { size: usize, limit: usize },
    InvalidRealtimeInterleave { byte: u8 },
    InvalidChunkSize { chunk_size: usize },
    RouteTargetEmpty,
    TruncatedPackedData,
}

impl fmt::Display for SysExError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "SysEx 消息输入为空"),
            Self::MissingStartStatus { actual } => {
                write!(f, "缺少起始状态字节 0xF0，实际为 0x{actual:02X}")
            }
            Self::MissingEndStatus { actual } => {
                write!(f, "缺少结束状态字节 0xF7，实际为 0x{actual:02X}")
            }
            Self::UnexpectedNestedStart { index } => {
                write!(f, "第 {index} 字节处检测到未预期的嵌套 0xF0")
            }
            Self::InvalidDataByte { index, value } => {
                write!(f, "第 {index} 字节超出 7-bit 数据范围: 0x{value:02X}")
            }
            Self::TruncatedManufacturerId { available } => {
                write!(f, "厂商 ID 字段被截断，仅剩 {available} 字节")
            }
            Self::ReservedManufacturerZero => {
                write!(f, "扩展厂商 ID 的后续字节不能全为零")
            }
            Self::InvalidManufacturerByte { value } => {
                write!(f, "厂商 ID 字节无效: 0x{value:02X}")
            }
            Self::EmptyPayload => write!(f, "SysEx 负载为空"),
            Self::PayloadTooLarge { size, limit } => {
                write!(f, "SysEx 负载长度 {size} 超出上限 {limit}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "校验和不匹配: 预期 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::WireLengthExceeded { size, limit } => {
                write!(f, "SysEx 原始消息长度 {size} 超出上限 {limit}")
            }
            Self::InvalidRealtimeInterleave { byte } => {
                write!(f, "不允许的系统实时字节交错: 0x{byte:02X}")
            }
            Self::InvalidChunkSize { chunk_size } => {
                write!(f, "分片大小无效，必须大于 0: {chunk_size}")
            }
            Self::RouteTargetEmpty => write!(f, "路由目标名称不能为空"),
            Self::TruncatedPackedData => write!(f, "7-bit 打包数据被截断"),
        }
    }
}

impl std::error::Error for SysExError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManufacturerCategory {
    Standard,
    Educational,
    UniversalNonRealtime,
    UniversalRealtime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManufacturerId {
    OneByte(u8),
    ThreeByte([u8; 3]),
}

impl ManufacturerId {
    pub fn from_one_byte(value: u8) -> Result<Self, SysExError> {
        if value == EXTENDED_MANUFACTURER_PREFIX || value > DATA_MAX {
            return Err(SysExError::InvalidManufacturerByte { value });
        }
        Ok(Self::OneByte(value))
    }

    pub fn from_three_byte(first: u8, second: u8) -> Result<Self, SysExError> {
        if first > DATA_MAX {
            return Err(SysExError::InvalidManufacturerByte { value: first });
        }
        if second > DATA_MAX {
            return Err(SysExError::InvalidManufacturerByte { value: second });
        }
        if first == 0 && second == 0 {
            return Err(SysExError::ReservedManufacturerZero);
        }
        Ok(Self::ThreeByte([
            EXTENDED_MANUFACTURER_PREFIX,
            first,
            second,
        ]))
    }

    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), SysExError> {
        let Some(&head) = bytes.first() else {
            return Err(SysExError::TruncatedManufacturerId { available: 0 });
        };
        if head > DATA_MAX {
            return Err(SysExError::InvalidDataByte {
                index: 0,
                value: head,
            });
        }
        if head == EXTENDED_MANUFACTURER_PREFIX {
            if bytes.len() < 3 {
                return Err(SysExError::TruncatedManufacturerId {
                    available: bytes.len(),
                });
            }
            let b1 = bytes[1];
            let b2 = bytes[2];
            if b1 > DATA_MAX {
                return Err(SysExError::InvalidDataByte {
                    index: 1,
                    value: b1,
                });
            }
            if b2 > DATA_MAX {
                return Err(SysExError::InvalidDataByte {
                    index: 2,
                    value: b2,
                });
            }
            let id = Self::from_three_byte(b1, b2)?;
            Ok((id, 3))
        } else {
            Ok((Self::OneByte(head), 1))
        }
    }

    pub fn write_to(&self, out: &mut Vec<u8>) {
        match *self {
            Self::OneByte(b) => out.push(b),
            Self::ThreeByte(bytes) => out.extend_from_slice(&bytes),
        }
    }

    pub fn encoded_len(&self) -> usize {
        match self {
            Self::OneByte(_) => 1,
            Self::ThreeByte(_) => 3,
        }
    }

    pub fn category(&self) -> ManufacturerCategory {
        match *self {
            Self::OneByte(EDUCATIONAL_MANUFACTURER) => ManufacturerCategory::Educational,
            Self::OneByte(UNIVERSAL_NON_REALTIME) => ManufacturerCategory::UniversalNonRealtime,
            Self::OneByte(UNIVERSAL_REALTIME) => ManufacturerCategory::UniversalRealtime,
            _ => ManufacturerCategory::Standard,
        }
    }

    pub fn is_universal(&self) -> bool {
        matches!(
            self.category(),
            ManufacturerCategory::UniversalNonRealtime | ManufacturerCategory::UniversalRealtime
        )
    }

    pub fn is_educational(&self) -> bool {
        self.category() == ManufacturerCategory::Educational
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumMode {
    Roland7Bit,
    Xor7Bit,
    Sum7Bit,
}

pub fn is_valid_data_byte(byte: u8) -> bool {
    byte <= DATA_MAX
}

pub fn is_realtime_status(byte: u8) -> bool {
    byte >= REALTIME_MIN
}

pub fn validate_7bit_data(bytes: &[u8]) -> Result<(), SysExError> {
    for (index, &value) in bytes.iter().enumerate() {
        if !is_valid_data_byte(value) {
            return Err(SysExError::InvalidDataByte { index, value });
        }
    }
    Ok(())
}

pub fn compute_checksum(payload: &[u8], mode: ChecksumMode) -> u8 {
    match mode {
        ChecksumMode::Roland7Bit => {
            let mut sum: u8 = 0;
            for &b in payload {
                sum = sum.wrapping_add(b & DATA_MAX);
            }
            0u8.wrapping_sub(sum) & DATA_MAX
        }
        ChecksumMode::Xor7Bit => {
            let mut acc: u8 = 0;
            for &b in payload {
                acc ^= b & DATA_MAX;
            }
            acc & DATA_MAX
        }
        ChecksumMode::Sum7Bit => {
            let mut sum: u8 = 0;
            for &b in payload {
                sum = sum.wrapping_add(b & DATA_MAX);
            }
            sum & DATA_MAX
        }
    }
}

pub fn verify_checksum(payload_with_checksum: &[u8], mode: ChecksumMode) -> Result<(), SysExError> {
    let Some((&actual, body)) = payload_with_checksum.split_last() else {
        return Err(SysExError::EmptyPayload);
    };
    if !is_valid_data_byte(actual) {
        return Err(SysExError::InvalidDataByte {
            index: body.len(),
            value: actual,
        });
    }
    validate_7bit_data(body)?;
    let expected = compute_checksum(body, mode);
    if expected != actual {
        return Err(SysExError::ChecksumMismatch { expected, actual });
    }
    Ok(())
}

pub fn pack_8bit_to_7bit(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + raw.len().div_ceil(7));
    for block in raw.chunks(7) {
        let mut msb_byte: u8 = 0;
        for (i, &b) in block.iter().enumerate() {
            if (b & 0x80) != 0 {
                msb_byte |= 1u8 << (6 - i);
            }
        }
        out.push(msb_byte);
        for &b in block {
            out.push(b & DATA_MAX);
        }
    }
    out
}

pub fn unpack_7bit_to_8bit(packed: &[u8]) -> Result<Vec<u8>, SysExError> {
    validate_7bit_data(packed)?;
    let mut out = Vec::with_capacity(packed.len());
    let mut offset = 0usize;
    while offset < packed.len() {
        let msb_byte = packed[offset];
        offset += 1;
        let remaining = packed.len() - offset;
        if remaining == 0 {
            return Err(SysExError::TruncatedPackedData);
        }
        let take = remaining.min(7);
        for i in 0..take {
            let mut value = packed[offset + i] & DATA_MAX;
            if (msb_byte & (1u8 << (6 - i))) != 0 {
                value |= 0x80;
            }
            out.push(value);
        }
        offset += take;
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExMessage {
    pub manufacturer: ManufacturerId,
    pub payload: Vec<u8>,
}

impl SysExMessage {
    pub fn new(manufacturer: ManufacturerId, payload: Vec<u8>) -> Result<Self, SysExError> {
        validate_7bit_data(&payload)?;
        Ok(Self {
            manufacturer,
            payload,
        })
    }

    pub fn decode(raw: &[u8], max_payload_len: usize) -> Result<Self, SysExError> {
        let Some(&first) = raw.first() else {
            return Err(SysExError::EmptyInput);
        };
        if first != SYSEX_START {
            return Err(SysExError::MissingStartStatus { actual: first });
        }
        let Some(&last) = raw.last() else {
            return Err(SysExError::EmptyInput);
        };
        if raw.len() < 2 || last != SYSEX_END {
            return Err(SysExError::MissingEndStatus { actual: last });
        }
        let body = &raw[1..raw.len() - 1];
        for (i, &b) in body.iter().enumerate() {
            if b == SYSEX_START {
                return Err(SysExError::UnexpectedNestedStart { index: i + 1 });
            }
            if !is_valid_data_byte(b) {
                return Err(SysExError::InvalidDataByte {
                    index: i + 1,
                    value: b,
                });
            }
        }
        let (manufacturer, consumed) = ManufacturerId::parse(body)?;
        let payload_slice = &body[consumed..];
        if payload_slice.len() > max_payload_len {
            return Err(SysExError::PayloadTooLarge {
                size: payload_slice.len(),
                limit: max_payload_len,
            });
        }
        Ok(Self {
            manufacturer,
            payload: payload_slice.to_vec(),
        })
    }

    pub fn decode_with_checksum(
        raw: &[u8],
        max_payload_len: usize,
        mode: ChecksumMode,
    ) -> Result<Self, SysExError> {
        let msg = Self::decode(raw, max_payload_len.saturating_add(1))?;
        verify_checksum(&msg.payload, mode)?;
        let body_len = msg.payload.len() - 1;
        if body_len > max_payload_len {
            return Err(SysExError::PayloadTooLarge {
                size: body_len,
                limit: max_payload_len,
            });
        }
        Ok(Self {
            manufacturer: msg.manufacturer,
            payload: msg.payload[..body_len].to_vec(),
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.total_wire_len());
        out.push(SYSEX_START);
        self.manufacturer.write_to(&mut out);
        out.extend_from_slice(&self.payload);
        out.push(SYSEX_END);
        out
    }

    pub fn encode_with_checksum(&self, mode: ChecksumMode) -> Vec<u8> {
        let checksum = compute_checksum(&self.payload, mode);
        let mut out = Vec::with_capacity(self.total_wire_len() + 1);
        out.push(SYSEX_START);
        self.manufacturer.write_to(&mut out);
        out.extend_from_slice(&self.payload);
        out.push(checksum);
        out.push(SYSEX_END);
        out
    }

    pub fn split_chunks(&self, max_chunk_len: usize) -> Result<Vec<Vec<u8>>, SysExError> {
        if max_chunk_len == 0 {
            return Err(SysExError::InvalidChunkSize { chunk_size: 0 });
        }
        let wire = self.encode();
        Ok(wire.chunks(max_chunk_len).map(|c| c.to_vec()).collect())
    }

    pub fn total_wire_len(&self) -> usize {
        2 + self.manufacturer.encoded_len() + self.payload.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealtimePolicy {
    PassThrough,
    Reject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassembleOutcome {
    pub messages: Vec<SysExMessage>,
    pub realtime_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExReassembler {
    max_wire_len: usize,
    realtime_policy: RealtimePolicy,
    buffer: Vec<u8>,
    in_progress: bool,
}

impl SysExReassembler {
    pub fn new(max_wire_len: usize, realtime_policy: RealtimePolicy) -> Self {
        Self {
            max_wire_len,
            realtime_policy,
            buffer: Vec::new(),
            in_progress: false,
        }
    }

    pub fn is_in_progress(&self) -> bool {
        self.in_progress
    }

    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.in_progress = false;
    }

    pub fn push_chunk(&mut self, chunk: &[u8]) -> Result<ReassembleOutcome, SysExError> {
        let mut messages = Vec::new();
        let mut realtime_bytes = Vec::new();
        for (idx, &byte) in chunk.iter().enumerate() {
            if is_realtime_status(byte) {
                match self.realtime_policy {
                    RealtimePolicy::PassThrough => {
                        realtime_bytes.push(byte);
                        continue;
                    }
                    RealtimePolicy::Reject => {
                        return Err(SysExError::InvalidRealtimeInterleave { byte });
                    }
                }
            }
            if !self.in_progress {
                if byte != SYSEX_START {
                    return Err(SysExError::MissingStartStatus { actual: byte });
                }
                self.buffer.clear();
                self.buffer.push(SYSEX_START);
                self.in_progress = true;
                if self.buffer.len() > self.max_wire_len {
                    self.reset();
                    return Err(SysExError::WireLengthExceeded {
                        size: 1,
                        limit: self.max_wire_len,
                    });
                }
                continue;
            }
            if byte == SYSEX_START {
                self.reset();
                return Err(SysExError::UnexpectedNestedStart { index: idx });
            }
            if byte == SYSEX_END {
                if self.buffer.len() + 1 > self.max_wire_len {
                    let size = self.buffer.len() + 1;
                    self.reset();
                    return Err(SysExError::WireLengthExceeded {
                        size,
                        limit: self.max_wire_len,
                    });
                }
                self.buffer.push(SYSEX_END);
                let max_payload = self.max_wire_len.saturating_sub(3);
                let decoded = SysExMessage::decode(&self.buffer, max_payload);
                self.reset();
                messages.push(decoded?);
                continue;
            }
            if !is_valid_data_byte(byte) {
                let err_idx = self.buffer.len();
                self.reset();
                return Err(SysExError::InvalidDataByte {
                    index: err_idx,
                    value: byte,
                });
            }
            if self.buffer.len() + 1 > self.max_wire_len {
                let size = self.buffer.len() + 1;
                self.reset();
                return Err(SysExError::WireLengthExceeded {
                    size,
                    limit: self.max_wire_len,
                });
            }
            self.buffer.push(byte);
        }
        Ok(ReassembleOutcome {
            messages,
            realtime_bytes,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteDecision {
    Matched { target: String, via_category: bool },
    Blocked { manufacturer: ManufacturerId },
    Unmatched { manufacturer: ManufacturerId },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SysExRouter {
    exact_routes: BTreeMap<ManufacturerId, String>,
    category_routes: BTreeMap<ManufacturerCategory, String>,
    blocked: BTreeSet<ManufacturerId>,
}

impl SysExRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_route(
        &mut self,
        manufacturer: ManufacturerId,
        target: &str,
    ) -> Result<(), SysExError> {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err(SysExError::RouteTargetEmpty);
        }
        self.exact_routes.insert(manufacturer, trimmed.to_string());
        Ok(())
    }

    pub fn register_category_route(
        &mut self,
        category: ManufacturerCategory,
        target: &str,
    ) -> Result<(), SysExError> {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err(SysExError::RouteTargetEmpty);
        }
        self.category_routes.insert(category, trimmed.to_string());
        Ok(())
    }

    pub fn block_manufacturer(&mut self, manufacturer: ManufacturerId) {
        self.blocked.insert(manufacturer);
    }

    pub fn unblock_manufacturer(&mut self, manufacturer: ManufacturerId) -> bool {
        self.blocked.remove(&manufacturer)
    }

    pub fn is_blocked(&self, manufacturer: ManufacturerId) -> bool {
        self.blocked.contains(&manufacturer)
    }

    pub fn route(&self, msg: &SysExMessage) -> RouteDecision {
        if self.blocked.contains(&msg.manufacturer) {
            return RouteDecision::Blocked {
                manufacturer: msg.manufacturer,
            };
        }
        if let Some(target) = self.exact_routes.get(&msg.manufacturer) {
            return RouteDecision::Matched {
                target: target.clone(),
                via_category: false,
            };
        }
        let category = msg.manufacturer.category();
        if let Some(target) = self.category_routes.get(&category) {
            return RouteDecision::Matched {
                target: target.clone(),
                via_category: true,
            };
        }
        RouteDecision::Unmatched {
            manufacturer: msg.manufacturer,
        }
    }

    pub fn route_count(&self) -> usize {
        self.exact_routes.len()
    }

    pub fn blocked_count(&self) -> usize {
        self.blocked.len()
    }

    pub fn targets_sorted(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for target in self.exact_routes.values() {
            set.insert(target.clone());
        }
        for target in self.category_routes.values() {
            set.insert(target.clone());
        }
        set
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExBatchReport {
    pub messages: Vec<SysExMessage>,
    pub realtime_count: usize,
    pub total_wire_bytes: usize,
    pub routed_counts: BTreeMap<String, usize>,
    pub blocked_count: usize,
    pub unmatched_count: usize,
}

pub fn process_stream(
    chunks: &[&[u8]],
    max_wire_len: usize,
    realtime_policy: RealtimePolicy,
    router: &SysExRouter,
) -> Result<SysExBatchReport, SysExError> {
    let mut reassembler = SysExReassembler::new(max_wire_len, realtime_policy);
    let mut messages = Vec::new();
    let mut realtime_count = 0usize;
    let mut total_wire_bytes = 0usize;
    let mut routed_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut blocked_count = 0usize;
    let mut unmatched_count = 0usize;

    for chunk in chunks {
        let outcome = reassembler.push_chunk(chunk)?;
        realtime_count += outcome.realtime_bytes.len();
        for msg in outcome.messages {
            total_wire_bytes += msg.total_wire_len();
            match router.route(&msg) {
                RouteDecision::Matched { target, .. } => {
                    let entry = routed_counts.entry(target).or_insert(0);
                    *entry += 1;
                }
                RouteDecision::Blocked { .. } => {
                    blocked_count += 1;
                }
                RouteDecision::Unmatched { .. } => {
                    unmatched_count += 1;
                }
            }
            messages.push(msg);
        }
    }

    Ok(SysExBatchReport {
        messages,
        realtime_count,
        total_wire_bytes,
        routed_counts,
        blocked_count,
        unmatched_count,
    })
}

#[cfg(test)]
mod tests;
