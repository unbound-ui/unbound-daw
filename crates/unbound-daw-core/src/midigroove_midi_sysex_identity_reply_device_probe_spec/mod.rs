use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_NON_REALTIME_ID: u8 = 0x7E;
const ALL_CALL_DEVICE_ID: u8 = 0x7F;
const SUB_ID_GENERAL_INFO: u8 = 0x06;
const SUB_ID_IDENTITY_REQUEST: u8 = 0x01;
const SUB_ID_IDENTITY_REPLY: u8 = 0x02;
const REQUEST_FRAME_LEN: usize = 6;
const STANDARD_REPLY_FRAME_LEN: usize = 15;
const EXTENDED_REPLY_FRAME_LEN: usize = 17;
const MAX_DATA_BYTE: u8 = 0x7F;
const EDUCATIONAL_MANUFACTURER_ID: u8 = 0x7D;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeError {
    EmptyFrame,
    MissingStartByte { found: u8 },
    MissingEndByte { found: u8 },
    InvalidLength { expected: usize, found: usize },
    UnexpectedUniversalId { found: u8 },
    UnexpectedSubId1 { found: u8 },
    UnexpectedSubId2 { expected: u8, found: u8 },
    NonSevenBitByte { index: usize, value: u8 },
    InvalidStandardManufacturerId { value: u8 },
    ExtendedManufacturerPrefixMismatch,
    InvalidReplyLength { found: usize },
    DuplicateDeviceReply { device_id: u8 },
    UnexpectedReplyDeviceId { expected: u8, actual: u8 },
    EmptyVendorName,
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "SysEx 数据帧为空"),
            Self::MissingStartByte { found } => {
                write!(f, "缺少 SysEx 起始字节 0xF0，实际为 0x{found:02X}")
            }
            Self::MissingEndByte { found } => {
                write!(f, "缺少 SysEx 结束字节 0xF7，实际为 0x{found:02X}")
            }
            Self::InvalidLength { expected, found } => {
                write!(
                    f,
                    "SysEx 数据帧长度非法，期望 {expected} 字节，实际 {found} 字节"
                )
            }
            Self::UnexpectedUniversalId { found } => {
                write!(f, "通用非实时标识错误，期望 0x7E，实际为 0x{found:02X}")
            }
            Self::UnexpectedSubId1 { found } => {
                write!(f, "Sub-ID1 错误，期望 0x06，实际为 0x{found:02X}")
            }
            Self::UnexpectedSubId2 { expected, found } => {
                write!(
                    f,
                    "Sub-ID2 错误，期望 0x{expected:02X}，实际为 0x{found:02X}"
                )
            }
            Self::NonSevenBitByte { index, value } => {
                write!(
                    f,
                    "第 {index} 字节超出 7 位数据范围（<= 0x7F），实际为 0x{value:02X}"
                )
            }
            Self::InvalidStandardManufacturerId { value } => {
                write!(
                    f,
                    "单字节厂商 ID 非法（需在 0x01..=0x7F 之间），实际为 0x{value:02X}"
                )
            }
            Self::ExtendedManufacturerPrefixMismatch => {
                write!(f, "扩展厂商 ID 首字节必须为 0x00")
            }
            Self::InvalidReplyLength { found } => {
                write!(
                    f,
                    "设备身份应答帧长度非法，期望 15 或 17 字节，实际 {found} 字节"
                )
            }
            Self::DuplicateDeviceReply { device_id } => {
                write!(f, "设备 ID 0x{device_id:02X} 的身份应答已存在")
            }
            Self::UnexpectedReplyDeviceId { expected, actual } => {
                write!(
                    f,
                    "应答设备 ID 不匹配，期望 0x{expected:02X}，实际为 0x{actual:02X}"
                )
            }
            Self::EmptyVendorName => write!(f, "厂商名称不能为空"),
        }
    }
}

impl std::error::Error for ProbeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManufacturerId {
    Standard(u8),
    Extended([u8; 3]),
}

impl ManufacturerId {
    pub fn standard(id: u8) -> Result<Self, ProbeError> {
        if id == 0 || id > MAX_DATA_BYTE {
            return Err(ProbeError::InvalidStandardManufacturerId { value: id });
        }
        Ok(Self::Standard(id))
    }

    pub fn extended(first: u8, second: u8, third: u8) -> Result<Self, ProbeError> {
        if first != 0 {
            return Err(ProbeError::ExtendedManufacturerPrefixMismatch);
        }
        ensure_seven_bit(1, second)?;
        ensure_seven_bit(2, third)?;
        Ok(Self::Extended([first, second, third]))
    }

    pub fn wire_len(&self) -> usize {
        match self {
            Self::Standard(_) => 1,
            Self::Extended(_) => 3,
        }
    }

    pub fn is_extended(&self) -> bool {
        matches!(self, Self::Extended(_))
    }

    pub fn is_educational(&self) -> bool {
        matches!(self, Self::Standard(EDUCATIONAL_MANUFACTURER_ID))
    }

    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Standard(id) => vec![*id],
            Self::Extended(bytes) => bytes.to_vec(),
        }
    }

    pub fn canonical_code(&self) -> String {
        match self {
            Self::Standard(id) => format!("0x{id:02X}"),
            Self::Extended([a, b, c]) => format!("0x{a:02X}-0x{b:02X}-0x{c:02X}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceFamilyCode {
    pub family_lsb: u8,
    pub family_msb: u8,
    pub member_lsb: u8,
    pub member_msb: u8,
}

impl DeviceFamilyCode {
    pub fn new(
        family_lsb: u8,
        family_msb: u8,
        member_lsb: u8,
        member_msb: u8,
    ) -> Result<Self, ProbeError> {
        ensure_seven_bit(0, family_lsb)?;
        ensure_seven_bit(1, family_msb)?;
        ensure_seven_bit(2, member_lsb)?;
        ensure_seven_bit(3, member_msb)?;
        Ok(Self {
            family_lsb,
            family_msb,
            member_lsb,
            member_msb,
        })
    }

    pub fn family_u14(&self) -> u16 {
        ((self.family_msb as u16) << 7) | (self.family_lsb as u16)
    }

    pub fn member_u14(&self) -> u16 {
        ((self.member_msb as u16) << 7) | (self.member_lsb as u16)
    }

    pub fn to_bytes(&self) -> [u8; 4] {
        [
            self.family_lsb,
            self.family_msb,
            self.member_lsb,
            self.member_msb,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FirmwareVersion {
    raw: [u8; 4],
}

impl FirmwareVersion {
    pub fn new(raw: [u8; 4]) -> Result<Self, ProbeError> {
        for (idx, byte) in raw.iter().enumerate() {
            ensure_seven_bit(idx, *byte)?;
        }
        Ok(Self { raw })
    }

    pub fn as_bytes(&self) -> [u8; 4] {
        self.raw
    }

    pub fn as_numeric_dotted(&self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.raw[0], self.raw[1], self.raw[2], self.raw[3]
        )
    }

    pub fn as_ascii_lossy(&self) -> String {
        let mut out = String::with_capacity(4);
        for byte in self.raw {
            if (0x20..=0x7E).contains(&byte) {
                out.push(byte as char);
            } else {
                out.push('.');
            }
        }
        out
    }

    pub fn packed_u28(&self) -> u32 {
        ((self.raw[0] as u32) << 21)
            | ((self.raw[1] as u32) << 14)
            | ((self.raw[2] as u32) << 7)
            | (self.raw[3] as u32)
    }

    pub fn compare_numeric(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }

    pub fn is_at_least(&self, minimum: &Self) -> bool {
        self.compare_numeric(minimum) != Ordering::Less
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentityRequest {
    pub device_id: u8,
}

impl IdentityRequest {
    pub fn all_call() -> Self {
        Self {
            device_id: ALL_CALL_DEVICE_ID,
        }
    }

    pub fn for_device(device_id: u8) -> Result<Self, ProbeError> {
        ensure_seven_bit(2, device_id)?;
        Ok(Self { device_id })
    }

    pub fn is_all_call(&self) -> bool {
        self.device_id == ALL_CALL_DEVICE_ID
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityReply {
    pub device_id: u8,
    pub manufacturer: ManufacturerId,
    pub family_code: DeviceFamilyCode,
    pub firmware: FirmwareVersion,
}

impl IdentityReply {
    pub fn new(
        device_id: u8,
        manufacturer: ManufacturerId,
        family_code: DeviceFamilyCode,
        firmware: FirmwareVersion,
    ) -> Result<Self, ProbeError> {
        ensure_seven_bit(2, device_id)?;
        Ok(Self {
            device_id,
            manufacturer,
            family_code,
            firmware,
        })
    }
}

fn ensure_seven_bit(index: usize, value: u8) -> Result<(), ProbeError> {
    if value > MAX_DATA_BYTE {
        return Err(ProbeError::NonSevenBitByte { index, value });
    }
    Ok(())
}

fn validate_envelope(frame: &[u8]) -> Result<(), ProbeError> {
    let Some(&first) = frame.first() else {
        return Err(ProbeError::EmptyFrame);
    };
    if first != SYSEX_START {
        return Err(ProbeError::MissingStartByte { found: first });
    }
    let Some(&last) = frame.last() else {
        return Err(ProbeError::EmptyFrame);
    };
    if last != SYSEX_END {
        return Err(ProbeError::MissingEndByte { found: last });
    }
    if frame.len() < REQUEST_FRAME_LEN {
        return Err(ProbeError::InvalidLength {
            expected: REQUEST_FRAME_LEN,
            found: frame.len(),
        });
    }
    if frame[1] != UNIVERSAL_NON_REALTIME_ID {
        return Err(ProbeError::UnexpectedUniversalId { found: frame[1] });
    }
    ensure_seven_bit(2, frame[2])?;
    if frame[3] != SUB_ID_GENERAL_INFO {
        return Err(ProbeError::UnexpectedSubId1 { found: frame[3] });
    }
    Ok(())
}

pub fn encode_identity_request(request: &IdentityRequest) -> Result<Vec<u8>, ProbeError> {
    ensure_seven_bit(2, request.device_id)?;
    Ok(vec![
        SYSEX_START,
        UNIVERSAL_NON_REALTIME_ID,
        request.device_id,
        SUB_ID_GENERAL_INFO,
        SUB_ID_IDENTITY_REQUEST,
        SYSEX_END,
    ])
}

pub fn parse_identity_request(frame: &[u8]) -> Result<IdentityRequest, ProbeError> {
    validate_envelope(frame)?;
    if frame.len() != REQUEST_FRAME_LEN {
        return Err(ProbeError::InvalidLength {
            expected: REQUEST_FRAME_LEN,
            found: frame.len(),
        });
    }
    if frame[4] != SUB_ID_IDENTITY_REQUEST {
        return Err(ProbeError::UnexpectedSubId2 {
            expected: SUB_ID_IDENTITY_REQUEST,
            found: frame[4],
        });
    }
    Ok(IdentityRequest {
        device_id: frame[2],
    })
}

pub fn encode_identity_reply(reply: &IdentityReply) -> Result<Vec<u8>, ProbeError> {
    ensure_seven_bit(2, reply.device_id)?;
    let family = reply.family_code.to_bytes();
    let firmware = reply.firmware.as_bytes();
    for (idx, byte) in family.iter().enumerate() {
        ensure_seven_bit(idx, *byte)?;
    }
    for (idx, byte) in firmware.iter().enumerate() {
        ensure_seven_bit(idx, *byte)?;
    }
    let mfr_bytes = reply.manufacturer.encode();
    let mut frame = Vec::with_capacity(6 + mfr_bytes.len() + 8);
    frame.push(SYSEX_START);
    frame.push(UNIVERSAL_NON_REALTIME_ID);
    frame.push(reply.device_id);
    frame.push(SUB_ID_GENERAL_INFO);
    frame.push(SUB_ID_IDENTITY_REPLY);
    frame.extend_from_slice(&mfr_bytes);
    frame.extend_from_slice(&family);
    frame.extend_from_slice(&firmware);
    frame.push(SYSEX_END);
    Ok(frame)
}

pub fn parse_identity_reply(frame: &[u8]) -> Result<IdentityReply, ProbeError> {
    validate_envelope(frame)?;
    if frame[4] != SUB_ID_IDENTITY_REPLY {
        return Err(ProbeError::UnexpectedSubId2 {
            expected: SUB_ID_IDENTITY_REPLY,
            found: frame[4],
        });
    }
    for (idx, &byte) in frame[5..frame.len() - 1].iter().enumerate() {
        ensure_seven_bit(idx + 5, byte)?;
    }
    let (manufacturer, offset) = if frame[5] == 0 {
        if frame.len() != EXTENDED_REPLY_FRAME_LEN {
            return Err(ProbeError::InvalidReplyLength { found: frame.len() });
        }
        (ManufacturerId::extended(frame[5], frame[6], frame[7])?, 8)
    } else {
        if frame.len() != STANDARD_REPLY_FRAME_LEN {
            return Err(ProbeError::InvalidReplyLength { found: frame.len() });
        }
        (ManufacturerId::standard(frame[5])?, 6)
    };
    let family_code = DeviceFamilyCode::new(
        frame[offset],
        frame[offset + 1],
        frame[offset + 2],
        frame[offset + 3],
    )?;
    let firmware = FirmwareVersion::new([
        frame[offset + 4],
        frame[offset + 5],
        frame[offset + 6],
        frame[offset + 7],
    ])?;
    Ok(IdentityReply {
        device_id: frame[2],
        manufacturer,
        family_code,
        firmware,
    })
}

#[derive(Debug, Clone, Default)]
pub struct ManufacturerRegistry {
    entries: BTreeMap<ManufacturerId, String>,
}

impl ManufacturerRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        let _ = reg.register(ManufacturerId::Standard(0x41), "Roland");
        let _ = reg.register(ManufacturerId::Standard(0x42), "Korg");
        let _ = reg.register(ManufacturerId::Standard(0x43), "Yamaha");
        let _ = reg.register(ManufacturerId::Standard(0x7D), "Educational");
        let _ = reg.register(ManufacturerId::Extended([0x00, 0x20, 0x29]), "Novation");
        let _ = reg.register(ManufacturerId::Extended([0x00, 0x20, 0x32]), "Behringer");
        let _ = reg.register(ManufacturerId::Extended([0x00, 0x20, 0x6B]), "Arturia");
        let _ = reg.register(
            ManufacturerId::Extended([0x00, 0x21, 0x09]),
            "Native Instruments",
        );
        reg
    }

    pub fn register(&mut self, id: ManufacturerId, vendor_name: &str) -> Result<(), ProbeError> {
        let trimmed = vendor_name.trim();
        if trimmed.is_empty() {
            return Err(ProbeError::EmptyVendorName);
        }
        self.entries.insert(id, trimmed.to_string());
        Ok(())
    }

    pub fn lookup(&self, id: &ManufacturerId) -> Option<&str> {
        self.entries.get(id).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeSummary {
    pub pending_device_ids: Vec<u8>,
    pub discovered_count: usize,
    pub extended_vendor_count: usize,
    pub unknown_vendor_count: usize,
}

#[derive(Debug, Clone)]
pub struct DeviceProbeTracker {
    pending: BTreeSet<u8>,
    replies: BTreeMap<u8, IdentityReply>,
    registry: ManufacturerRegistry,
}

impl DeviceProbeTracker {
    pub fn new(registry: ManufacturerRegistry) -> Self {
        Self {
            pending: BTreeSet::new(),
            replies: BTreeMap::new(),
            registry,
        }
    }

    pub fn queue_probe(&mut self, request: &IdentityRequest) -> Result<Vec<u8>, ProbeError> {
        let frame = encode_identity_request(request)?;
        self.pending.insert(request.device_id);
        Ok(frame)
    }

    pub fn ingest_reply_frame(
        &mut self,
        frame: &[u8],
        expected_device_id: Option<u8>,
    ) -> Result<IdentityReply, ProbeError> {
        let reply = parse_identity_reply(frame)?;
        if let Some(expected) = expected_device_id
            && expected != ALL_CALL_DEVICE_ID
            && reply.device_id != expected
        {
            return Err(ProbeError::UnexpectedReplyDeviceId {
                expected,
                actual: reply.device_id,
            });
        }
        if self.replies.contains_key(&reply.device_id) {
            return Err(ProbeError::DuplicateDeviceReply {
                device_id: reply.device_id,
            });
        }
        self.pending.remove(&reply.device_id);
        self.pending.remove(&ALL_CALL_DEVICE_ID);
        self.replies.insert(reply.device_id, reply.clone());
        Ok(reply)
    }

    pub fn get_reply(&self, device_id: u8) -> Option<&IdentityReply> {
        self.replies.get(&device_id)
    }

    pub fn resolve_vendor_name(&self, device_id: u8) -> Option<&str> {
        let reply = self.replies.get(&device_id)?;
        self.registry.lookup(&reply.manufacturer)
    }

    pub fn devices_meeting_firmware(&self, minimum: &FirmwareVersion) -> Vec<u8> {
        self.replies
            .iter()
            .filter(|(_, reply)| reply.firmware.is_at_least(minimum))
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn summary(&self) -> ProbeSummary {
        let mut extended_vendor_count = 0usize;
        let mut unknown_vendor_count = 0usize;
        for reply in self.replies.values() {
            if reply.manufacturer.is_extended() {
                extended_vendor_count += 1;
            }
            if self.registry.lookup(&reply.manufacturer).is_none() {
                unknown_vendor_count += 1;
            }
        }
        ProbeSummary {
            pending_device_ids: self.pending.iter().copied().collect(),
            discovered_count: self.replies.len(),
            extended_vendor_count,
            unknown_vendor_count,
        }
    }
}

#[cfg(test)]
mod tests;
