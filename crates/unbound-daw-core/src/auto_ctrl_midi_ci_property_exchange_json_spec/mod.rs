use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MUID_VALUE: u32 = 0x0FFF_FFFF;
const BROADCAST_MUID_VALUE: u32 = 0x0FFF_FFFF;
const MAX_U7: u8 = 0x7F;
const MAX_U14: u16 = 0x3FFF;
const MIN_PE_SYSEX_SIZE: u32 = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiCiPeError {
    MuidOutOfRange { value: u32 },
    InvalidSevenBitByte { field: &'static str, byte: u8 },
    InvalidFourteenBitValue { field: &'static str, value: u16 },
    InvalidDeviceId { device_id: u8 },
    InvalidCiVersion { version: u8 },
    MaxSysExSizeTooSmall { size: u32 },
    InvalidRequestId { request_id: u8 },
    InvalidChunkCount { num_chunks: u16 },
    InvalidChunkNumber { chunk_number: u16, num_chunks: u16 },
    HeaderLengthMismatch { declared: u16, actual: usize },
    BodyLengthMismatch { declared: u16, actual: usize },
    HeaderNotAscii { offset: usize, byte: u8 },
    BodyNotSevenBit { offset: usize, byte: u8 },
    InvalidJson { reason: &'static str, offset: usize },
    DuplicateJsonKey { key: String },
    MissingHeaderField { field: &'static str },
    InvalidHeaderFieldType { field: &'static str },
    InvalidHeaderStatus { status: i64 },
    UnsupportedMutualEncoding { encoding: String },
    EmptyResourceField,
    TooManySimultaneousRequests { active: usize, limit: usize },
    ChunkOrderMismatch { expected: u16, actual: u16 },
    DuplicateChunk { chunk_number: u16 },
    ChunkCountMismatch { expected: u16, actual: u16 },
    AssembledBodyTooLarge { total: usize, limit: usize },
    TransferNotFound,
}

impl fmt::Display for MidiCiPeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MuidOutOfRange { value } => {
                write!(f, "MUID 超出 28 位有效范围：{value:#X}")
            }
            Self::InvalidSevenBitByte { field, byte } => {
                write!(f, "字段 {field} 包含非法非 7 位字节：{byte:#X}")
            }
            Self::InvalidFourteenBitValue { field, value } => {
                write!(f, "字段 {field} 超出 14 位有效范围：{value}")
            }
            Self::InvalidDeviceId { device_id } => {
                write!(f, "MIDI-CI 设备标识超出 7 位范围：{device_id:#X}")
            }
            Self::InvalidCiVersion { version } => {
                write!(f, "MIDI-CI 版本号超出 7 位范围：{version:#X}")
            }
            Self::MaxSysExSizeTooSmall { size } => {
                write!(
                    f,
                    "最大可接收 SysEx 长度过小：{size}，要求至少 {MIN_PE_SYSEX_SIZE} 字节"
                )
            }
            Self::InvalidRequestId { request_id } => {
                write!(f, "属性交换请求编号超出 7 位范围：{request_id:#X}")
            }
            Self::InvalidChunkCount { num_chunks } => {
                write!(f, "分片总数非法：{num_chunks}，必须位于 1..={MAX_U14}")
            }
            Self::InvalidChunkNumber {
                chunk_number,
                num_chunks,
            } => {
                write!(f, "分片序号非法：{chunk_number}，允许范围 1..={num_chunks}")
            }
            Self::HeaderLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "头长度与实际字节数不一致：声明 {declared}，实际 {actual}"
                )
            }
            Self::BodyLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "体长度与实际字节数不一致：声明 {declared}，实际 {actual}"
                )
            }
            Self::HeaderNotAscii { offset, byte } => {
                write!(
                    f,
                    "属性交换头 JSON 含非 ASCII 字节：偏移 {offset}，字节 {byte:#X}"
                )
            }
            Self::BodyNotSevenBit { offset, byte } => {
                write!(
                    f,
                    "属性交换体含非法非 7 位字节：偏移 {offset}，字节 {byte:#X}"
                )
            }
            Self::InvalidJson { reason, offset } => {
                write!(f, "JSON 校验失败：{reason}（偏移 {offset}）")
            }
            Self::DuplicateJsonKey { key } => {
                write!(f, "JSON 对象存在重复键名：{key}")
            }
            Self::MissingHeaderField { field } => {
                write!(f, "属性交换头缺少必填字段：{field}")
            }
            Self::InvalidHeaderFieldType { field } => {
                write!(f, "属性交换头字段类型无效：{field}")
            }
            Self::InvalidHeaderStatus { status } => {
                write!(f, "属性交换响应状态码无效：{status}，允许范围 100..=599")
            }
            Self::UnsupportedMutualEncoding { encoding } => {
                write!(f, "不支持的互惠编码方式：{encoding}")
            }
            Self::EmptyResourceField => {
                write!(f, "属性交换头 resource 字段不能为空")
            }
            Self::TooManySimultaneousRequests { active, limit } => {
                write!(f, "并发属性交换请求超出上限：当前 {active}，上限 {limit}")
            }
            Self::ChunkOrderMismatch { expected, actual } => {
                write!(
                    f,
                    "分片顺序错误：期望第 {expected} 片，实际收到第 {actual} 片"
                )
            }
            Self::DuplicateChunk { chunk_number } => {
                write!(f, "收到重复分片序号：{chunk_number}")
            }
            Self::ChunkCountMismatch { expected, actual } => {
                write!(f, "分片总数不一致：期望 {expected}，实际收到 {actual}")
            }
            Self::AssembledBodyTooLarge { total, limit } => {
                write!(
                    f,
                    "重组后的属性交换体超出大小上限：累计 {total}，上限 {limit}"
                )
            }
            Self::TransferNotFound => {
                write!(f, "未找到对应的分片传输会话")
            }
        }
    }
}

impl Error for MidiCiPeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Muid28(u32);

impl Muid28 {
    pub fn new(value: u32) -> Result<Self, MidiCiPeError> {
        if value > MAX_MUID_VALUE {
            return Err(MidiCiPeError::MuidOutOfRange { value });
        }
        Ok(Self(value))
    }

    pub fn broadcast() -> Self {
        Self(BROADCAST_MUID_VALUE)
    }

    pub fn raw(self) -> u32 {
        self.0
    }

    pub fn is_broadcast(self) -> bool {
        self.0 == BROADCAST_MUID_VALUE
    }

    pub fn is_unicast(self) -> bool {
        self.0 < BROADCAST_MUID_VALUE
    }

    pub fn to_sysex_bytes(self) -> [u8; 4] {
        [
            (self.0 & 0x7F) as u8,
            ((self.0 >> 7) & 0x7F) as u8,
            ((self.0 >> 14) & 0x7F) as u8,
            ((self.0 >> 21) & 0x7F) as u8,
        ]
    }

    pub fn from_sysex_bytes(bytes: [u8; 4]) -> Result<Self, MidiCiPeError> {
        for byte in bytes {
            if byte > MAX_U7 {
                return Err(MidiCiPeError::InvalidSevenBitByte {
                    field: "muid",
                    byte,
                });
            }
        }
        let value = u32::from(bytes[0])
            | (u32::from(bytes[1]) << 7)
            | (u32::from(bytes[2]) << 14)
            | (u32::from(bytes[3]) << 21);
        Self::new(value)
    }
}

pub fn encode_u14_lsb(value: u16, field: &'static str) -> Result<[u8; 2], MidiCiPeError> {
    if value > MAX_U14 {
        return Err(MidiCiPeError::InvalidFourteenBitValue { field, value });
    }
    Ok([(value & 0x7F) as u8, ((value >> 7) & 0x7F) as u8])
}

pub fn decode_u14_lsb(bytes: [u8; 2], field: &'static str) -> Result<u16, MidiCiPeError> {
    if bytes[0] > MAX_U7 {
        return Err(MidiCiPeError::InvalidSevenBitByte {
            field,
            byte: bytes[0],
        });
    }
    if bytes[1] > MAX_U7 {
        return Err(MidiCiPeError::InvalidSevenBitByte {
            field,
            byte: bytes[1],
        });
    }
    Ok(u16::from(bytes[0]) | (u16::from(bytes[1]) << 7))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityInquiry {
    pub device_id: u8,
    pub ci_version: u8,
    pub source_muid: Muid28,
    pub destination_muid: Muid28,
    pub category_support: u8,
    pub receivable_max_sysex_size: u32,
    pub num_simultaneous_requests: u8,
    pub pe_major_version: u8,
    pub pe_minor_version: u8,
}

impl CapabilityInquiry {
    pub fn validate(&self) -> Result<(), MidiCiPeError> {
        if self.device_id > MAX_U7 {
            return Err(MidiCiPeError::InvalidDeviceId {
                device_id: self.device_id,
            });
        }
        if self.ci_version > MAX_U7 {
            return Err(MidiCiPeError::InvalidCiVersion {
                version: self.ci_version,
            });
        }
        if self.category_support > MAX_U7 {
            return Err(MidiCiPeError::InvalidSevenBitByte {
                field: "category_support",
                byte: self.category_support,
            });
        }
        if self.num_simultaneous_requests > MAX_U7 {
            return Err(MidiCiPeError::InvalidSevenBitByte {
                field: "num_simultaneous_requests",
                byte: self.num_simultaneous_requests,
            });
        }
        if self.pe_major_version > MAX_U7 {
            return Err(MidiCiPeError::InvalidSevenBitByte {
                field: "pe_major_version",
                byte: self.pe_major_version,
            });
        }
        if self.pe_minor_version > MAX_U7 {
            return Err(MidiCiPeError::InvalidSevenBitByte {
                field: "pe_minor_version",
                byte: self.pe_minor_version,
            });
        }
        if self.supports_property_exchange() && self.receivable_max_sysex_size < MIN_PE_SYSEX_SIZE {
            return Err(MidiCiPeError::MaxSysExSizeTooSmall {
                size: self.receivable_max_sysex_size,
            });
        }
        Ok(())
    }

    pub fn supports_property_exchange(&self) -> bool {
        (self.category_support & 0x08) != 0 && self.num_simultaneous_requests > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PropertyExchangeKind {
    Get,
    Set,
    Subscribe,
    Notify,
    GetReply,
    SetReply,
    SubscribeReply,
    Capabilities,
    CapabilitiesReply,
}

impl PropertyExchangeKind {
    pub fn sub_id_2(self) -> u8 {
        match self {
            Self::Capabilities => 0x30,
            Self::CapabilitiesReply => 0x31,
            Self::Get => 0x32,
            Self::GetReply => 0x33,
            Self::Set => 0x34,
            Self::SetReply => 0x35,
            Self::Subscribe => 0x36,
            Self::SubscribeReply => 0x37,
            Self::Notify => 0x3F,
        }
    }

    pub fn from_sub_id_2(sub_id_2: u8) -> Option<Self> {
        match sub_id_2 {
            0x30 => Some(Self::Capabilities),
            0x31 => Some(Self::CapabilitiesReply),
            0x32 => Some(Self::Get),
            0x33 => Some(Self::GetReply),
            0x34 => Some(Self::Set),
            0x35 => Some(Self::SetReply),
            0x36 => Some(Self::Subscribe),
            0x37 => Some(Self::SubscribeReply),
            0x3F => Some(Self::Notify),
            _ => None,
        }
    }

    pub fn requires_resource(self) -> bool {
        matches!(self, Self::Get | Self::Set | Self::Subscribe | Self::Notify)
    }

    pub fn requires_status(self) -> bool {
        matches!(self, Self::GetReply | Self::SetReply | Self::SubscribeReply)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonScalar {
    String(String),
    Integer(i64),
    Number(String),
    Bool(bool),
    Null,
    Nested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyExchangeHeader {
    pub fields: BTreeMap<String, JsonScalar>,
}

impl PropertyExchangeHeader {
    pub fn parse_and_validate(
        kind: PropertyExchangeKind,
        raw_header: &str,
    ) -> Result<Self, MidiCiPeError> {
        for (offset, byte) in raw_header.bytes().enumerate() {
            if byte >= 0x80 {
                return Err(MidiCiPeError::HeaderNotAscii { offset, byte });
            }
        }
        let fields = parse_json_object(raw_header)?;
        if kind.requires_resource() {
            match fields.get("resource") {
                Some(JsonScalar::String(val)) if !val.is_empty() => {}
                Some(JsonScalar::String(_)) => return Err(MidiCiPeError::EmptyResourceField),
                Some(_) => {
                    return Err(MidiCiPeError::InvalidHeaderFieldType { field: "resource" });
                }
                None => return Err(MidiCiPeError::MissingHeaderField { field: "resource" }),
            }
        }
        if kind.requires_status() {
            match fields.get("status") {
                Some(JsonScalar::Integer(code)) if (100..=599).contains(code) => {}
                Some(JsonScalar::Integer(code)) => {
                    return Err(MidiCiPeError::InvalidHeaderStatus { status: *code });
                }
                Some(_) => return Err(MidiCiPeError::InvalidHeaderFieldType { field: "status" }),
                None => return Err(MidiCiPeError::MissingHeaderField { field: "status" }),
            }
        }
        if let Some(encoding_val) = fields.get("mutualEncoding") {
            match encoding_val {
                JsonScalar::String(enc)
                    if matches!(enc.as_str(), "ASCII" | "Mcoded7" | "zlib+Mcoded7") => {}
                JsonScalar::String(enc) => {
                    return Err(MidiCiPeError::UnsupportedMutualEncoding {
                        encoding: enc.clone(),
                    });
                }
                _ => {
                    return Err(MidiCiPeError::InvalidHeaderFieldType {
                        field: "mutualEncoding",
                    });
                }
            }
        }
        Ok(Self { fields })
    }

    pub fn mutual_encoding(&self) -> &str {
        match self.fields.get("mutualEncoding") {
            Some(JsonScalar::String(enc)) => enc.as_str(),
            _ => "ASCII",
        }
    }

    pub fn resource(&self) -> Option<&str> {
        match self.fields.get("resource") {
            Some(JsonScalar::String(res)) => Some(res.as_str()),
            _ => None,
        }
    }

    pub fn status(&self) -> Option<i64> {
        match self.fields.get("status") {
            Some(JsonScalar::Integer(code)) => Some(*code),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyExchangeChunk {
    pub kind: PropertyExchangeKind,
    pub source_muid: Muid28,
    pub destination_muid: Muid28,
    pub request_id: u8,
    pub header_length: u16,
    pub header_json: String,
    pub num_chunks: u16,
    pub chunk_number: u16,
    pub data_length: u16,
    pub body_bytes: Vec<u8>,
}

impl PropertyExchangeChunk {
    pub fn validate(&self) -> Result<Option<PropertyExchangeHeader>, MidiCiPeError> {
        if self.request_id > MAX_U7 {
            return Err(MidiCiPeError::InvalidRequestId {
                request_id: self.request_id,
            });
        }
        if self.header_length > MAX_U14 {
            return Err(MidiCiPeError::InvalidFourteenBitValue {
                field: "header_length",
                value: self.header_length,
            });
        }
        if usize::from(self.header_length) != self.header_json.len() {
            return Err(MidiCiPeError::HeaderLengthMismatch {
                declared: self.header_length,
                actual: self.header_json.len(),
            });
        }
        if self.num_chunks == 0 || self.num_chunks > MAX_U14 {
            return Err(MidiCiPeError::InvalidChunkCount {
                num_chunks: self.num_chunks,
            });
        }
        if self.chunk_number == 0 || self.chunk_number > self.num_chunks {
            return Err(MidiCiPeError::InvalidChunkNumber {
                chunk_number: self.chunk_number,
                num_chunks: self.num_chunks,
            });
        }
        if self.data_length > MAX_U14 {
            return Err(MidiCiPeError::InvalidFourteenBitValue {
                field: "data_length",
                value: self.data_length,
            });
        }
        if usize::from(self.data_length) != self.body_bytes.len() {
            return Err(MidiCiPeError::BodyLengthMismatch {
                declared: self.data_length,
                actual: self.body_bytes.len(),
            });
        }
        for (offset, byte) in self.body_bytes.iter().copied().enumerate() {
            if byte > MAX_U7 {
                return Err(MidiCiPeError::BodyNotSevenBit { offset, byte });
            }
        }
        if self.chunk_number == 1 {
            let parsed = PropertyExchangeHeader::parse_and_validate(self.kind, &self.header_json)?;
            Ok(Some(parsed))
        } else if !self.header_json.is_empty() {
            let parsed = PropertyExchangeHeader::parse_and_validate(self.kind, &self.header_json)?;
            Ok(Some(parsed))
        } else {
            Ok(None)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransferKey {
    pub source_muid: Muid28,
    pub destination_muid: Muid28,
    pub request_id: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssembledPropertyMessage {
    pub kind: PropertyExchangeKind,
    pub key: TransferKey,
    pub header: PropertyExchangeHeader,
    pub body_bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
struct PendingTransfer {
    kind: PropertyExchangeKind,
    header: PropertyExchangeHeader,
    num_chunks: u16,
    received_chunks: BTreeSet<u16>,
    next_expected: u16,
    body_bytes: Vec<u8>,
    last_updated_tick: u64,
}

#[derive(Debug, Clone)]
pub struct PropertyExchangeAssembler {
    max_simultaneous_requests: usize,
    max_body_bytes: usize,
    pending: BTreeMap<TransferKey, PendingTransfer>,
}

impl PropertyExchangeAssembler {
    pub fn new(max_simultaneous_requests: usize, max_body_bytes: usize) -> Self {
        Self {
            max_simultaneous_requests: max_simultaneous_requests.max(1),
            max_body_bytes: max_body_bytes.max(1),
            pending: BTreeMap::new(),
        }
    }

    pub fn active_count(&self) -> usize {
        self.pending.len()
    }

    pub fn ingest(
        &mut self,
        chunk: &PropertyExchangeChunk,
        tick: u64,
    ) -> Result<Option<AssembledPropertyMessage>, MidiCiPeError> {
        let parsed_header = chunk.validate()?;
        let key = TransferKey {
            source_muid: chunk.source_muid,
            destination_muid: chunk.destination_muid,
            request_id: chunk.request_id,
        };

        if !self.pending.contains_key(&key) {
            if self.pending.len() >= self.max_simultaneous_requests {
                return Err(MidiCiPeError::TooManySimultaneousRequests {
                    active: self.pending.len(),
                    limit: self.max_simultaneous_requests,
                });
            }
            if chunk.chunk_number != 1 {
                return Err(MidiCiPeError::ChunkOrderMismatch {
                    expected: 1,
                    actual: chunk.chunk_number,
                });
            }
            if chunk.body_bytes.len() > self.max_body_bytes {
                return Err(MidiCiPeError::AssembledBodyTooLarge {
                    total: chunk.body_bytes.len(),
                    limit: self.max_body_bytes,
                });
            }
            let header = match parsed_header {
                Some(h) => h,
                None => {
                    return Err(MidiCiPeError::InvalidJson {
                        reason: "首片缺少头 JSON",
                        offset: 0,
                    });
                }
            };
            if chunk.num_chunks == 1 {
                validate_ascii_body_if_needed(&header, &chunk.body_bytes)?;
                return Ok(Some(AssembledPropertyMessage {
                    kind: chunk.kind,
                    key,
                    header,
                    body_bytes: chunk.body_bytes.clone(),
                }));
            }
            let mut received_chunks = BTreeSet::new();
            received_chunks.insert(1);
            self.pending.insert(
                key,
                PendingTransfer {
                    kind: chunk.kind,
                    header,
                    num_chunks: chunk.num_chunks,
                    received_chunks,
                    next_expected: 2,
                    body_bytes: chunk.body_bytes.clone(),
                    last_updated_tick: tick,
                },
            );
            return Ok(None);
        }

        let transfer = match self.pending.get_mut(&key) {
            Some(item) => item,
            None => return Err(MidiCiPeError::TransferNotFound),
        };
        if chunk.num_chunks != transfer.num_chunks {
            return Err(MidiCiPeError::ChunkCountMismatch {
                expected: transfer.num_chunks,
                actual: chunk.num_chunks,
            });
        }
        if transfer.received_chunks.contains(&chunk.chunk_number) {
            return Err(MidiCiPeError::DuplicateChunk {
                chunk_number: chunk.chunk_number,
            });
        }
        if chunk.chunk_number != transfer.next_expected {
            return Err(MidiCiPeError::ChunkOrderMismatch {
                expected: transfer.next_expected,
                actual: chunk.chunk_number,
            });
        }
        let next_total = transfer
            .body_bytes
            .len()
            .saturating_add(chunk.body_bytes.len());
        if next_total > self.max_body_bytes {
            self.pending.remove(&key);
            return Err(MidiCiPeError::AssembledBodyTooLarge {
                total: next_total,
                limit: self.max_body_bytes,
            });
        }
        transfer.body_bytes.extend_from_slice(&chunk.body_bytes);
        transfer.received_chunks.insert(chunk.chunk_number);
        transfer.next_expected = transfer.next_expected.saturating_add(1);
        transfer.last_updated_tick = tick;

        if chunk.chunk_number == transfer.num_chunks {
            let finished = match self.pending.remove(&key) {
                Some(item) => item,
                None => return Err(MidiCiPeError::TransferNotFound),
            };
            validate_ascii_body_if_needed(&finished.header, &finished.body_bytes)?;
            return Ok(Some(AssembledPropertyMessage {
                kind: finished.kind,
                key,
                header: finished.header,
                body_bytes: finished.body_bytes,
            }));
        }
        Ok(None)
    }

    pub fn evict_stale(&mut self, now_tick: u64, timeout_ticks: u64) -> usize {
        let stale_keys: Vec<TransferKey> = self
            .pending
            .iter()
            .filter(|(_, transfer)| {
                now_tick.saturating_sub(transfer.last_updated_tick) > timeout_ticks
            })
            .map(|(key, _)| *key)
            .collect();
        let removed = stale_keys.len();
        for key in stale_keys {
            self.pending.remove(&key);
        }
        removed
    }
}

fn validate_ascii_body_if_needed(
    header: &PropertyExchangeHeader,
    body_bytes: &[u8],
) -> Result<(), MidiCiPeError> {
    if body_bytes.is_empty() {
        return Ok(());
    }
    if header.mutual_encoding() == "ASCII" {
        let text = match core::str::from_utf8(body_bytes) {
            Ok(s) => s,
            Err(err) => {
                return Err(MidiCiPeError::InvalidJson {
                    reason: "属性体不是有效 UTF-8",
                    offset: err.valid_up_to(),
                });
            }
        };
        let mut parser = JsonParser::new(text);
        parser.skip_ws();
        parser.skip_value()?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(MidiCiPeError::InvalidJson {
                reason: "JSON 末尾存在多余字符",
                offset: parser.pos,
            });
        }
    }
    Ok(())
}

pub fn parse_json_object(input: &str) -> Result<BTreeMap<String, JsonScalar>, MidiCiPeError> {
    let mut parser = JsonParser::new(input);
    parser.skip_ws();
    if parser.peek() != Some(b'{') {
        return Err(MidiCiPeError::InvalidJson {
            reason: "顶层必须为 JSON 对象",
            offset: parser.pos,
        });
    }
    parser.pos += 1;
    let mut map = BTreeMap::new();
    parser.skip_ws();
    if parser.peek() == Some(b'}') {
        parser.pos += 1;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(MidiCiPeError::InvalidJson {
                reason: "JSON 对象后存在多余字符",
                offset: parser.pos,
            });
        }
        return Ok(map);
    }
    loop {
        parser.skip_ws();
        let key = parser.parse_string()?;
        if map.contains_key(&key) {
            return Err(MidiCiPeError::DuplicateJsonKey { key });
        }
        parser.skip_ws();
        if parser.peek() != Some(b':') {
            return Err(MidiCiPeError::InvalidJson {
                reason: "缺少键值分隔符冒号",
                offset: parser.pos,
            });
        }
        parser.pos += 1;
        parser.skip_ws();
        let value = parser.parse_scalar_or_skip()?;
        map.insert(key, value);
        parser.skip_ws();
        match parser.peek() {
            Some(b',') => {
                parser.pos += 1;
            }
            Some(b'}') => {
                parser.pos += 1;
                break;
            }
            _ => {
                return Err(MidiCiPeError::InvalidJson {
                    reason: "期望逗号或右花括号",
                    offset: parser.pos,
                });
            }
        }
    }
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(MidiCiPeError::InvalidJson {
            reason: "JSON 对象后存在多余字符",
            offset: parser.pos,
        });
    }
    Ok(map)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, MidiCiPeError> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return Err(MidiCiPeError::InvalidJson {
                reason: "期望双引号开头的字符串",
                offset: self.pos,
            });
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = match self.peek() {
                        Some(ch) => ch,
                        None => {
                            return Err(MidiCiPeError::InvalidJson {
                                reason: "转义序列未结束",
                                offset: self.pos,
                            });
                        }
                    };
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex_end = self.pos.saturating_add(4);
                            let slice = match self.bytes.get(self.pos..hex_end) {
                                Some(s) => s,
                                None => {
                                    return Err(MidiCiPeError::InvalidJson {
                                        reason: "Unicode 转义长度不足",
                                        offset: self.pos,
                                    });
                                }
                            };
                            let mut code: u32 = 0;
                            for h in slice {
                                let digit = match h {
                                    b'0'..=b'9' => u32::from(h - b'0'),
                                    b'a'..=b'f' => u32::from(h - b'a' + 10),
                                    b'A'..=b'F' => u32::from(h - b'A' + 10),
                                    _ => {
                                        return Err(MidiCiPeError::InvalidJson {
                                            reason: "Unicode 转义含非法十六进制字符",
                                            offset: self.pos,
                                        });
                                    }
                                };
                                code = (code << 4) | digit;
                            }
                            self.pos = hex_end;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            } else {
                                return Err(MidiCiPeError::InvalidJson {
                                    reason: "Unicode 码点无效",
                                    offset: self.pos,
                                });
                            }
                        }
                        _ => {
                            return Err(MidiCiPeError::InvalidJson {
                                reason: "未知的转义字符",
                                offset: self.pos - 1,
                            });
                        }
                    }
                }
                0x00..=0x1F => {
                    return Err(MidiCiPeError::InvalidJson {
                        reason: "字符串含未转义控制字符",
                        offset: self.pos - 1,
                    });
                }
                _ => out.push(b as char),
            }
        }
        Err(MidiCiPeError::InvalidJson {
            reason: "字符串未闭合",
            offset: start,
        })
    }

    fn parse_scalar_or_skip(&mut self) -> Result<JsonScalar, MidiCiPeError> {
        match self.peek() {
            Some(b'"') => Ok(JsonScalar::String(self.parse_string()?)),
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(JsonScalar::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(JsonScalar::Bool(false))
            }
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(JsonScalar::Null)
            }
            Some(b'{') | Some(b'[') => {
                self.skip_value()?;
                Ok(JsonScalar::Nested)
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            _ => Err(MidiCiPeError::InvalidJson {
                reason: "非法 JSON 值",
                offset: self.pos,
            }),
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> Result<(), MidiCiPeError> {
        let end = self.pos.saturating_add(lit.len());
        match self.bytes.get(self.pos..end) {
            Some(slice) if slice == lit => {
                self.pos = end;
                Ok(())
            }
            _ => Err(MidiCiPeError::InvalidJson {
                reason: "非法 JSON 字面量",
                offset: self.pos,
            }),
        }
    }

    fn parse_number(&mut self) -> Result<JsonScalar, MidiCiPeError> {
        let start = self.pos;
        let mut is_float = false;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(MidiCiPeError::InvalidJson {
                    reason: "数字格式错误",
                    offset: self.pos,
                });
            }
        }
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(MidiCiPeError::InvalidJson {
                    reason: "小数点后缺少数字",
                    offset: self.pos,
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(MidiCiPeError::InvalidJson {
                    reason: "指数部分缺少数字",
                    offset: self.pos,
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let raw = match self
            .bytes
            .get(start..self.pos)
            .and_then(|s| core::str::from_utf8(s).ok())
        {
            Some(s) => s,
            None => {
                return Err(MidiCiPeError::InvalidJson {
                    reason: "数字编码异常",
                    offset: start,
                });
            }
        };
        if !is_float && let Ok(v) = raw.parse::<i64>() {
            return Ok(JsonScalar::Integer(v));
        }
        Ok(JsonScalar::Number(raw.to_string()))
    }

    fn skip_value(&mut self) -> Result<(), MidiCiPeError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                let _ = self.parse_string()?;
                Ok(())
            }
            Some(b't') => self.consume_literal(b"true"),
            Some(b'f') => self.consume_literal(b"false"),
            Some(b'n') => self.consume_literal(b"null"),
            Some(b'-') | Some(b'0'..=b'9') => {
                let _ = self.parse_number()?;
                Ok(())
            }
            Some(b'[') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_value()?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.pos += 1;
                        }
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => {
                            return Err(MidiCiPeError::InvalidJson {
                                reason: "数组期望逗号或右方括号",
                                offset: self.pos,
                            });
                        }
                    }
                }
            }
            Some(b'{') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(());
                }
                let mut seen = BTreeSet::new();
                loop {
                    self.skip_ws();
                    let key = self.parse_string()?;
                    if !seen.insert(key.clone()) {
                        return Err(MidiCiPeError::DuplicateJsonKey { key });
                    }
                    self.skip_ws();
                    if self.peek() != Some(b':') {
                        return Err(MidiCiPeError::InvalidJson {
                            reason: "缺少键值分隔符冒号",
                            offset: self.pos,
                        });
                    }
                    self.pos += 1;
                    self.skip_value()?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.pos += 1;
                        }
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => {
                            return Err(MidiCiPeError::InvalidJson {
                                reason: "期望逗号或右花括号",
                                offset: self.pos,
                            });
                        }
                    }
                }
            }
            _ => Err(MidiCiPeError::InvalidJson {
                reason: "非法 JSON 值",
                offset: self.pos,
            }),
        }
    }
}

#[cfg(test)]
mod tests;
